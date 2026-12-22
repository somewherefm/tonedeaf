use crate::network::NetworkGovernor;
use crate::plugins::{
    ingest_plugin_zip, InstalledPluginRecord, KNOWN_PLUGIN_MODULES, MAX_PLUGIN_TOTAL_BYTES,
    PLUGIN_API_VERSION,
};
use crate::skins::{
    ingest_skin_zip, inspect_skin_zip, CachedSkinRecord, LocalSkinInspection, MAX_SKIN_TOTAL_BYTES,
    SKIN_API_VERSION,
};
use crate::traits::CoreError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const DEFAULT_MARKETPLACE_INDEX_URL: &str =
    "https://raw.githubusercontent.com/somewherefm/tonedeaf-marketplace/main/index.json";
pub const MAX_INDEX_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_MARKETPLACE_ASSET_BYTES: usize = MAX_SKIN_TOTAL_BYTES;
pub const MARKETPLACE_SCHEMA_VERSION: u32 = 1;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const INDEX_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_REDIRECTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarketplaceItemType {
    Skin,
    Plugin,
    Snippet,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceEntry {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    #[serde(rename = "type")]
    pub item_type: MarketplaceItemType,
    pub download_url: String,
    pub sha256: String,
    pub size: u64,
    pub min_app_version: String,
    pub api_version: u32,
    #[serde(default)]
    pub base_layout: Option<String>,
    #[serde(default)]
    pub module: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub repo_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceIndex {
    pub schema_version: u32,
    pub updated_at: String,
    pub items: Vec<MarketplaceEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceCacheFile {
    pub index_url: String,
    pub etag: Option<String>,
    pub last_fetched_unix: i64,
    pub index: MarketplaceIndex,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceCatalogItem {
    pub entry: MarketplaceEntry,
    pub compatible: bool,
    pub incompatibility_reason: Option<String>,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub update_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceCatalogResponse {
    pub items: Vec<MarketplaceCatalogItem>,
    pub last_updated_unix: Option<i64>,
    pub from_cache: bool,
    pub stale_warning: Option<String>,
    pub etag: Option<String>,
    pub index_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GithubRepoResolution {
    pub repo_full_name: String,
    pub release_tag: String,
    pub asset_name: String,
    pub download_url: String,
    pub size: u64,
    pub sha256: String,
    pub inspection: LocalSkinInspection,
    pub staged_path: String,
}

#[derive(Debug, Deserialize)]
struct GithubReleaseResponse {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GithubReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubReleaseAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn is_valid_entry_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 48
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

pub fn validate_https_url(url: &str, allow_loopback: bool) -> Result<(), CoreError> {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(CoreError::Storage("Invalid URL: empty or contains control characters.".into()));
    }

    let (scheme, rest) = trimmed
        .split_once("://")
        .ok_or_else(|| CoreError::Storage(format!("Invalid URL '{trimmed}': missing scheme.")))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return Err(CoreError::Storage(format!("Invalid URL '{trimmed}': missing host.")));
    }
    if authority.contains('@') {
        return Err(CoreError::Storage(
            "Invalid URL: embedded credentials are not allowed.".into(),
        ));
    }

    let scheme_lc = scheme.to_ascii_lowercase();
    if scheme_lc == "https" {
        return Ok(());
    }
    if allow_loopback && scheme_lc == "http" {
        let host = if authority.starts_with('[') {
            authority
                .split_once(']')
                .map(|(h, _)| h.trim_start_matches('['))
                .unwrap_or(authority)
        } else {
            authority.split(':').next().unwrap_or(authority)
        };
        let host_lc = host.to_ascii_lowercase();
        if host_lc == "127.0.0.1" || host_lc == "localhost" {
            return Ok(());
        }
    }

    Err(CoreError::Storage(format!(
        "URL must use https:// (got '{scheme_lc}://')."
    )))
}

pub fn validate_sha256_hex(hex: &str) -> Result<String, CoreError> {
    let trimmed = hex.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(CoreError::Storage(format!(
            "Invalid SHA-256 checksum '{trimmed}': expected 64 hex characters."
        )));
    }
    Ok(trimmed.to_ascii_lowercase())
}

pub fn validate_index(index: &MarketplaceIndex, allow_loopback: bool) -> Result<(), CoreError> {
    if index.schema_version != MARKETPLACE_SCHEMA_VERSION {
        return Err(CoreError::Storage(format!(
            "Unsupported marketplace index schema_version {} (expected {MARKETPLACE_SCHEMA_VERSION}).",
            index.schema_version
        )));
    }
    for entry in &index.items {
        if !is_valid_entry_id(&entry.id) {
            return Err(CoreError::Storage(format!(
                "Invalid marketplace entry id '{}'.",
                entry.id
            )));
        }
        if entry.name.trim().is_empty()
            || entry.author.trim().is_empty()
            || entry.version.trim().is_empty()
        {
            return Err(CoreError::Storage(format!(
                "Marketplace entry '{}' is missing required name, author, or version.",
                entry.id
            )));
        }
        validate_https_url(&entry.download_url, allow_loopback)?;
        validate_sha256_hex(&entry.sha256)?;
        let max_size = match entry.item_type {
            MarketplaceItemType::Plugin => MAX_PLUGIN_TOTAL_BYTES as u64,
            MarketplaceItemType::Skin | MarketplaceItemType::Snippet => MAX_MARKETPLACE_ASSET_BYTES as u64,
        };
        if entry.size == 0 || entry.size > max_size {
            return Err(CoreError::Storage(format!(
                "Marketplace entry '{}' has invalid size {} (must be 1..={max_size}).",
                entry.id, entry.size
            )));
        }
        if entry.api_version == 0 {
            return Err(CoreError::Storage(format!(
                "Marketplace entry '{}' has invalid api_version 0.",
                entry.id
            )));
        }
    }
    Ok(())
}

pub fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let cleaned = v.trim().trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn version_satisfies_min(app_ver: &str, min_ver: &str) -> bool {
    match (parse_semver(app_ver), parse_semver(min_ver)) {
        (Some(app), Some(min)) => app >= min,
        _ => false,
    }
}

pub fn is_newer_version(candidate: &str, installed: &str) -> bool {
    match (parse_semver(candidate), parse_semver(installed)) {
        (Some(cand), Some(inst)) => cand > inst,
        _ => candidate.trim() != installed.trim(),
    }
}

pub fn parse_github_repo_url(raw: &str) -> Result<(String, String), CoreError> {
    let trimmed = raw.trim();
    validate_https_url(trimmed, false)?;
    let without_scheme = trimmed
        .split_once("://")
        .map(|(_, r)| r)
        .unwrap_or(trimmed);
    let path_only = without_scheme.split(['?', '#']).next().unwrap_or("");
    let mut segments = path_only.split('/').filter(|s| !s.is_empty());
    let host = segments
        .next()
        .ok_or_else(|| CoreError::Storage("Invalid GitHub repository URL.".into()))?;
    if !host.eq_ignore_ascii_case("github.com") {
        return Err(CoreError::Storage(
            "URL must point to https://github.com/<owner>/<repo>.".into(),
        ));
    }
    let owner = segments
        .next()
        .ok_or_else(|| CoreError::Storage("GitHub URL is missing repository owner.".into()))?;
    let raw_repo = segments
        .next()
        .ok_or_else(|| CoreError::Storage("GitHub URL is missing repository name.".into()))?;
    let repo = raw_repo.strip_suffix(".git").unwrap_or(raw_repo);

    // Allow optional trailing `/releases...` paths; reject unrelated extra segments.
    if let Some(next_seg) = segments.next() {
        if !next_seg.eq_ignore_ascii_case("releases") {
            return Err(CoreError::Storage(
                "Please provide a GitHub repository URL like https://github.com/owner/repo."
                    .into(),
            ));
        }
    }

    for (label, part) in [("owner", owner), ("repo", repo)] {
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.contains("..")
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
        {
            return Err(CoreError::Storage(format!(
                "Invalid GitHub repository {label} '{part}'."
            )));
        }
    }

    Ok((owner.to_string(), repo.to_string()))
}

fn build_http_client(
    app_version: &str,
    timeout: Duration,
    allow_loopback: bool,
) -> Result<reqwest::blocking::Client, CoreError> {
    let policy = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS {
            return attempt.error("too many redirects");
        }
        let url_str = attempt.url().as_str();
        if validate_https_url(url_str, allow_loopback).is_err() {
            return attempt.error("redirect blocked: target must use HTTPS");
        }
        attempt.follow()
    });
    reqwest::blocking::Client::builder()
        .redirect(policy)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(timeout)
        .user_agent(format!("tonedeaf/{app_version}"))
        .build()
        .map_err(|e| CoreError::Storage(format!("Failed to initialize HTTP client: {e}")))
}

fn read_bounded(mut resp: reqwest::blocking::Response, max_bytes: usize) -> Result<Vec<u8>, CoreError> {
    let mut buf = Vec::new();
    resp.by_ref()
        .take((max_bytes + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| CoreError::Storage(format!("Failed reading response body: {e}")))?;
    if buf.len() > max_bytes {
        return Err(CoreError::Storage(format!(
            "Response exceeds maximum allowed size ({max_bytes} bytes)."
        )));
    }
    Ok(buf)
}

fn cache_file_path(cache_dir: &Path) -> PathBuf {
    cache_dir.join("cache.json")
}

fn read_cache_file(cache_dir: &Path, expected_index_url: &str) -> Option<MarketplaceCacheFile> {
    let bytes = fs::read(cache_file_path(cache_dir)).ok()?;
    let cached: MarketplaceCacheFile = serde_json::from_slice(&bytes).ok()?;
    if cached.index_url == expected_index_url {
        Some(cached)
    } else {
        None
    }
}

fn write_cache_file_atomic(cache_dir: &Path, cache: &MarketplaceCacheFile) -> Result<(), CoreError> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| CoreError::Storage(format!("Failed creating marketplace cache dir: {e}")))?;
    let target = cache_file_path(cache_dir);
    let tmp = cache_dir.join("cache.json.tmp");
    let serialized = serde_json::to_vec_pretty(cache)
        .map_err(|e| CoreError::Storage(format!("Failed serializing marketplace cache: {e}")))?;
    fs::write(&tmp, serialized)
        .map_err(|e| CoreError::Storage(format!("Failed writing marketplace cache: {e}")))?;
    fs::rename(&tmp, &target)
        .map_err(|e| CoreError::Storage(format!("Failed committing marketplace cache: {e}")))?;
    Ok(())
}

fn enrich_catalog_items(
    index: &MarketplaceIndex,
    app_version: &str,
    installed_skins: &HashMap<String, String>,
    installed_plugins: &HashMap<String, String>,
) -> Vec<MarketplaceCatalogItem> {
    index
        .items
        .iter()
        .cloned()
        .map(|entry| match entry.item_type {
            MarketplaceItemType::Skin => {
                let (compatible, incompatibility_reason) = if entry.api_version != SKIN_API_VERSION {
                    (
                        false,
                        Some(format!(
                            "Requires skin API v{} (this app supports v{SKIN_API_VERSION}).",
                            entry.api_version
                        )),
                    )
                } else if !version_satisfies_min(app_version, &entry.min_app_version) {
                    (
                        false,
                        Some(format!(
                            "Requires tonedeaf v{} or newer (installed: v{app_version}).",
                            entry.min_app_version
                        )),
                    )
                } else {
                    (true, None)
                };
                let installed_version = installed_skins.get(&entry.id).cloned();
                let installed = installed_version.is_some();
                let update_available = installed_version
                    .as_deref()
                    .map(|ver| is_newer_version(&entry.version, ver))
                    .unwrap_or(false);
                MarketplaceCatalogItem {
                    entry,
                    compatible,
                    incompatibility_reason,
                    installed,
                    installed_version,
                    update_available,
                }
            }
            MarketplaceItemType::Plugin => {
                let installed_version = installed_plugins.get(&entry.id).cloned();
                let installed = installed_version.is_some();
                let (compatible, incompatibility_reason) = if entry.api_version != PLUGIN_API_VERSION
                {
                    (
                        false,
                        Some(format!(
                            "Requires plugin API v{} (this app supports v{PLUGIN_API_VERSION}).",
                            entry.api_version
                        )),
                    )
                } else if !version_satisfies_min(app_version, &entry.min_app_version) {
                    (
                        false,
                        Some(format!(
                            "Requires tonedeaf v{} or newer (installed: v{app_version}).",
                            entry.min_app_version
                        )),
                    )
                } else if let Some(ref module) = entry.module {
                    if KNOWN_PLUGIN_MODULES.contains(&module.as_str()) {
                        (true, None)
                    } else {
                        (
                            false,
                            Some(format!(
                                "Plugin module '{module}' is not supported by this version."
                            )),
                        )
                    }
                } else {
                    (
                        false,
                        Some("Plugin entry is missing its module identifier.".into()),
                    )
                };
                let update_available = installed_version
                    .as_deref()
                    .map(|ver| is_newer_version(&entry.version, ver))
                    .unwrap_or(false);
                MarketplaceCatalogItem {
                    entry,
                    compatible,
                    incompatibility_reason,
                    installed,
                    installed_version,
                    update_available,
                }
            }
            MarketplaceItemType::Snippet => MarketplaceCatalogItem {
                entry,
                compatible: false,
                incompatibility_reason: Some("CSS snippets are reserved for a future release.".into()),
                installed: false,
                installed_version: None,
                update_available: false,
            },
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn fetch_marketplace_catalog(
    governor: &NetworkGovernor,
    cache_dir: &Path,
    index_url: &str,
    app_version: &str,
    installed_skins: &HashMap<String, String>,
    installed_plugins: &HashMap<String, String>,
    _force_refresh: bool,
    allow_loopback: bool,
) -> Result<MarketplaceCatalogResponse, CoreError> {
    let trimmed_url = index_url.trim();
    validate_https_url(trimmed_url, allow_loopback)?;

    let cached = read_cache_file(cache_dir, trimmed_url);
    let fallback_from_cache = |warning: String| -> Result<MarketplaceCatalogResponse, CoreError> {
        if let Some(ref c) = cached {
            Ok(MarketplaceCatalogResponse {
                items: enrich_catalog_items(&c.index, app_version, installed_skins, installed_plugins),
                last_updated_unix: Some(c.last_fetched_unix),
                from_cache: true,
                stale_warning: Some(warning),
                etag: c.etag.clone(),
                index_url: trimmed_url.to_string(),
            })
        } else {
            Err(CoreError::Storage(warning))
        }
    };

    let host = match governor.authorize_url(None, trimmed_url, "marketplace catalog") {
        Ok(h) => h,
        Err(e) => return fallback_from_cache(e.to_string()),
    };

    let client = match build_http_client(app_version, INDEX_TIMEOUT, allow_loopback) {
        Ok(c) => c,
        Err(e) => return fallback_from_cache(e.to_string()),
    };

    let mut req = client.get(trimmed_url);
    if let Some(ref c) = cached {
        if let Some(ref etag) = c.etag {
            req = req.header("If-None-Match", etag);
        }
    }

    let resp = match req.send() {
        Ok(r) => r,
        Err(e) => {
            return fallback_from_cache(format!(
                "Could not reach the Marketplace catalog ({e})."
            ));
        }
    };

    let status = resp.status();
    if status == reqwest::StatusCode::NOT_MODIFIED {
        governor.record_transfer(&host, "marketplace catalog", 0);
        if let Some(mut c) = cached {
            c.last_fetched_unix = now_unix_secs();
            let _ = write_cache_file_atomic(cache_dir, &c);
            return Ok(MarketplaceCatalogResponse {
                items: enrich_catalog_items(&c.index, app_version, installed_skins, installed_plugins),
                last_updated_unix: Some(c.last_fetched_unix),
                from_cache: true,
                stale_warning: None,
                etag: c.etag,
                index_url: trimmed_url.to_string(),
            });
        }
        return Err(CoreError::Storage(
            "Marketplace returned 304 Not Modified without a local cache.".into(),
        ));
    }

    if !status.is_success() {
        governor.record_transfer(&host, "marketplace catalog", 0);
        return fallback_from_cache(format!("Marketplace catalog returned HTTP {status}."));
    }

    let etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let bytes = match read_bounded(resp, MAX_INDEX_BYTES) {
        Ok(b) => b,
        Err(e) => return fallback_from_cache(e.to_string()),
    };
    governor.record_transfer(&host, "marketplace catalog", bytes.len() as u64);

    let index: MarketplaceIndex = match serde_json::from_slice(&bytes) {
        Ok(idx) => idx,
        Err(e) => {
            return fallback_from_cache(format!("Invalid marketplace catalog JSON: {e}"));
        }
    };
    if let Err(e) = validate_index(&index, allow_loopback) {
        return fallback_from_cache(e.to_string());
    }

    let updated_cache = MarketplaceCacheFile {
        index_url: trimmed_url.to_string(),
        etag: etag.clone(),
        last_fetched_unix: now_unix_secs(),
        index,
    };
    write_cache_file_atomic(cache_dir, &updated_cache)?;

    Ok(MarketplaceCatalogResponse {
        items: enrich_catalog_items(
            &updated_cache.index,
            app_version,
            installed_skins,
            installed_plugins,
        ),
        last_updated_unix: Some(updated_cache.last_fetched_unix),
        from_cache: false,
        stale_warning: None,
        etag,
        index_url: trimmed_url.to_string(),
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn sanitize_filename_component(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(48)
        .collect()
}

pub fn download_and_verify_marketplace_skin(
    governor: &NetworkGovernor,
    entry: &MarketplaceEntry,
    staging_dir: &Path,
    skins_cache_dir: &Path,
    app_version: &str,
    allow_loopback: bool,
) -> Result<(CachedSkinRecord, PathBuf), CoreError> {
    if entry.item_type != MarketplaceItemType::Skin {
        return Err(CoreError::Storage(
            "Only skin packages can be installed from the Marketplace in this version.".into(),
        ));
    }
    if !is_valid_entry_id(&entry.id) {
        return Err(CoreError::Storage(format!(
            "Invalid marketplace skin id '{}'.",
            entry.id
        )));
    }
    if entry.api_version != SKIN_API_VERSION {
        return Err(CoreError::Storage(format!(
            "Skin '{}' requires skin API v{} (this app supports v{SKIN_API_VERSION}).",
            entry.name, entry.api_version
        )));
    }
    if !version_satisfies_min(app_version, &entry.min_app_version) {
        return Err(CoreError::Storage(format!(
            "Skin '{}' requires tonedeaf v{} or newer (installed: v{app_version}).",
            entry.name, entry.min_app_version
        )));
    }
    validate_https_url(&entry.download_url, allow_loopback)?;
    let expected_sha = validate_sha256_hex(&entry.sha256)?;
    if entry.size == 0 || entry.size > MAX_MARKETPLACE_ASSET_BYTES as u64 {
        return Err(CoreError::Storage(format!(
            "Skin '{}' exceeds maximum allowed package size.",
            entry.name
        )));
    }

    let host = governor.authorize_url(None, &entry.download_url, "marketplace download")?;
    let client = build_http_client(app_version, DOWNLOAD_TIMEOUT, allow_loopback)?;
    let resp = client
        .get(&entry.download_url)
        .send()
        .map_err(|e| CoreError::Storage(format!("Failed downloading skin '{}': {e}", entry.name)))?;
    let status = resp.status();
    if !status.is_success() {
        governor.record_transfer(&host, "marketplace download", 0);
        return Err(CoreError::Storage(format!(
            "Download returned HTTP {status} for skin '{}'.",
            entry.name
        )));
    }

    let bytes = read_bounded(resp, MAX_MARKETPLACE_ASSET_BYTES)?;
    governor.record_transfer(&host, "marketplace download", bytes.len() as u64);

    // Authoritative SHA-256 verification BEFORE touching disk or extracting.
    let actual_sha = sha256_hex(&bytes);
    if actual_sha != expected_sha {
        return Err(CoreError::Storage(format!(
            "SHA-256 verification failed for '{}'. Expected {expected_sha}, got {actual_sha}. Download rejected before extraction.",
            entry.name
        )));
    }

    fs::create_dir_all(staging_dir)
        .map_err(|e| CoreError::Storage(format!("Failed creating marketplace staging dir: {e}")))?;
    let hash16 = &actual_sha[..16];
    let staged_file = staging_dir.join(format!("{}-{hash16}.tdskin", entry.id));
    fs::write(&staged_file, &bytes)
        .map_err(|e| CoreError::Storage(format!("Failed staging verified skin archive: {e}")))?;

    let record = match ingest_skin_zip(&staged_file, skins_cache_dir) {
        Ok(rec) => rec,
        Err(e) => {
            let _ = fs::remove_file(&staged_file);
            return Err(e);
        }
    };

    if record.manifest.id != entry.id {
        let _ = fs::remove_file(&staged_file);
        return Err(CoreError::Storage(format!(
            "Marketplace entry id '{}' does not match skin manifest id '{}'.",
            entry.id, record.manifest.id
        )));
    }
    if record.manifest.version != entry.version {
        let _ = fs::remove_file(&staged_file);
        return Err(CoreError::Storage(format!(
            "Marketplace entry version '{}' does not match skin manifest version '{}'.",
            entry.version, record.manifest.version
        )));
    }
    if let Some(ref expected_layout) = entry.base_layout {
        if record.manifest.base_layout != *expected_layout {
            let _ = fs::remove_file(&staged_file);
            return Err(CoreError::Storage(format!(
                "Marketplace entry base_layout '{}' does not match skin manifest base_layout '{}'.",
                expected_layout, record.manifest.base_layout
            )));
        }
    }

    Ok((record, staged_file))
}

pub fn download_and_verify_marketplace_plugin(
    governor: &NetworkGovernor,
    entry: &MarketplaceEntry,
    staging_dir: &Path,
    app_version: &str,
    allow_loopback: bool,
) -> Result<(InstalledPluginRecord, PathBuf), CoreError> {
    if entry.item_type != MarketplaceItemType::Plugin {
        return Err(CoreError::Storage(
            "Expected a plugin marketplace entry.".into(),
        ));
    }
    if !is_valid_entry_id(&entry.id) {
        return Err(CoreError::Storage(format!(
            "Invalid marketplace plugin id '{}'.",
            entry.id
        )));
    }
    if entry.api_version != PLUGIN_API_VERSION {
        return Err(CoreError::Storage(format!(
            "Plugin '{}' requires plugin API v{} (this app supports v{PLUGIN_API_VERSION}).",
            entry.name, entry.api_version
        )));
    }
    if !version_satisfies_min(app_version, &entry.min_app_version) {
        return Err(CoreError::Storage(format!(
            "Plugin '{}' requires tonedeaf v{} or newer (installed: v{app_version}).",
            entry.name, entry.min_app_version
        )));
    }
    let Some(expected_module) = entry.module.as_deref() else {
        return Err(CoreError::Storage(format!(
            "Plugin '{}' is missing required module metadata.",
            entry.name
        )));
    };
    if !KNOWN_PLUGIN_MODULES.contains(&expected_module) {
        return Err(CoreError::Storage(format!(
            "Plugin '{}' uses unsupported module '{expected_module}'.",
            entry.name
        )));
    }
    validate_https_url(&entry.download_url, allow_loopback)?;
    let expected_sha = validate_sha256_hex(&entry.sha256)?;
    if entry.size == 0 || entry.size > MAX_PLUGIN_TOTAL_BYTES as u64 {
        return Err(CoreError::Storage(format!(
            "Plugin '{}' exceeds maximum allowed package size.",
            entry.name
        )));
    }

    let host = governor.authorize_url(None, &entry.download_url, "marketplace download")?;
    let client = build_http_client(app_version, DOWNLOAD_TIMEOUT, allow_loopback)?;
    let resp = client.get(&entry.download_url).send().map_err(|e| {
        CoreError::Storage(format!("Failed downloading plugin '{}': {e}", entry.name))
    })?;
    let status = resp.status();
    if !status.is_success() {
        governor.record_transfer(&host, "marketplace download", 0);
        return Err(CoreError::Storage(format!(
            "Download returned HTTP {status} for plugin '{}'.",
            entry.name
        )));
    }

    let bytes = read_bounded(resp, MAX_PLUGIN_TOTAL_BYTES)?;
    governor.record_transfer(&host, "marketplace download", bytes.len() as u64);

    // Authoritative SHA-256 verification BEFORE touching disk or extracting.
    let actual_sha = sha256_hex(&bytes);
    if actual_sha != expected_sha {
        return Err(CoreError::Storage(format!(
            "SHA-256 verification failed for '{}'. Expected {expected_sha}, got {actual_sha}. Download rejected before extraction.",
            entry.name
        )));
    }

    fs::create_dir_all(staging_dir)
        .map_err(|e| CoreError::Storage(format!("Failed creating marketplace staging dir: {e}")))?;
    let hash16 = &actual_sha[..16];
    let staged_file = staging_dir.join(format!("{}-{hash16}.tdplugin", entry.id));
    fs::write(&staged_file, &bytes)
        .map_err(|e| CoreError::Storage(format!("Failed staging verified plugin archive: {e}")))?;

    let record = match ingest_plugin_zip(&staged_file) {
        Ok(rec) => rec,
        Err(e) => {
            let _ = fs::remove_file(&staged_file);
            return Err(e);
        }
    };

    if record.manifest.id != entry.id {
        let _ = fs::remove_file(&staged_file);
        return Err(CoreError::Storage(format!(
            "Marketplace entry id '{}' does not match plugin manifest id '{}'.",
            entry.id, record.manifest.id
        )));
    }
    if record.manifest.module != expected_module {
        let _ = fs::remove_file(&staged_file);
        return Err(CoreError::Storage(format!(
            "Marketplace entry module '{}' does not match plugin manifest module '{}'.",
            expected_module, record.manifest.module
        )));
    }
    if record.manifest.version != entry.version {
        let _ = fs::remove_file(&staged_file);
        return Err(CoreError::Storage(format!(
            "Marketplace entry version '{}' does not match plugin manifest version '{}'.",
            entry.version, record.manifest.version
        )));
    }

    Ok((record, staged_file))
}

pub fn resolve_github_repo_skin(
    governor: &NetworkGovernor,
    repo_url: &str,
    staging_dir: &Path,
    app_version: &str,
    api_base_override: Option<&str>,
    allow_loopback: bool,
) -> Result<GithubRepoResolution, CoreError> {
    let (owner, repo) = parse_github_repo_url(repo_url)?;
    let api_base = api_base_override
        .unwrap_or("https://api.github.com")
        .trim_end_matches('/');
    let release_url = format!("{api_base}/repos/{owner}/{repo}/releases/latest");
    validate_https_url(&release_url, allow_loopback)?;

    let api_host = governor.authorize_url(None, &release_url, "marketplace github lookup")?;
    let client = build_http_client(app_version, INDEX_TIMEOUT, allow_loopback)?;
    let resp = client
        .get(&release_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| CoreError::Storage(format!("Failed querying GitHub release: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        governor.record_transfer(&api_host, "marketplace github lookup", 0);
        return Err(CoreError::Storage(format!(
            "GitHub release lookup returned HTTP {status} for {owner}/{repo}."
        )));
    }

    let api_bytes = read_bounded(resp, MAX_INDEX_BYTES)?;
    governor.record_transfer(&api_host, "marketplace github lookup", api_bytes.len() as u64);

    let release: GithubReleaseResponse = serde_json::from_slice(&api_bytes)
        .map_err(|e| CoreError::Storage(format!("Invalid GitHub release response: {e}")))?;

    let asset = release
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".tdskin"))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
        })
        .ok_or_else(|| {
            CoreError::Storage(format!(
                "Latest release '{}' for {owner}/{repo} has no .tdskin or .zip asset.",
                release.tag_name
            ))
        })?;

    if asset.size == 0 || asset.size > MAX_MARKETPLACE_ASSET_BYTES as u64 {
        return Err(CoreError::Storage(format!(
            "Release asset '{}' exceeds maximum allowed size ({MAX_MARKETPLACE_ASSET_BYTES} bytes).",
            asset.name
        )));
    }
    validate_https_url(&asset.browser_download_url, allow_loopback)?;

    let dl_host =
        governor.authorize_url(None, &asset.browser_download_url, "marketplace github download")?;
    let dl_client = build_http_client(app_version, DOWNLOAD_TIMEOUT, allow_loopback)?;
    let dl_resp = dl_client
        .get(&asset.browser_download_url)
        .send()
        .map_err(|e| CoreError::Storage(format!("Failed downloading release asset: {e}")))?;
    let dl_status = dl_resp.status();
    if !dl_status.is_success() {
        governor.record_transfer(&dl_host, "marketplace github download", 0);
        return Err(CoreError::Storage(format!(
            "Release asset download returned HTTP {dl_status}."
        )));
    }

    let bytes = read_bounded(dl_resp, MAX_MARKETPLACE_ASSET_BYTES)?;
    governor.record_transfer(&dl_host, "marketplace github download", bytes.len() as u64);

    let sha256 = sha256_hex(&bytes);
    let hash16 = &sha256[..16];
    let safe_owner = sanitize_filename_component(&owner);
    let safe_repo = sanitize_filename_component(&repo);
    fs::create_dir_all(staging_dir)
        .map_err(|e| CoreError::Storage(format!("Failed creating marketplace staging dir: {e}")))?;
    let staged_file = staging_dir.join(format!("gh-{safe_owner}-{safe_repo}-{hash16}.tdskin"));
    fs::write(&staged_file, &bytes)
        .map_err(|e| CoreError::Storage(format!("Failed staging downloaded skin: {e}")))?;

    let inspection = match inspect_skin_zip(&staged_file) {
        Ok(insp) => insp,
        Err(e) => {
            let _ = fs::remove_file(&staged_file);
            return Err(e);
        }
    };

    Ok(GithubRepoResolution {
        repo_full_name: format!("{owner}/{repo}"),
        release_tag: release.tag_name,
        asset_name: asset.name.clone(),
        download_url: asset.browser_download_url.clone(),
        size: bytes.len() as u64,
        sha256,
        inspection,
        staged_path: staged_file.to_string_lossy().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use zip::write::SimpleFileOptions;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tonedeaf-marketplace-test-{label}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn build_test_skin_zip(id: &str, version: &str) -> Vec<u8> {
        let manifest = serde_json::json!({
            "id": id,
            "name": "Test Skin",
            "author": "tester",
            "version": version,
            "description": "Unit test skin",
            "api_version": 1,
            "base_layout": "tui",
            "schemes": [{
                "id": "default",
                "name": "Default",
                "modes": ["dark"],
                "dark": {
                    "bg-canvas": "#111111",
                    "bg-surface": "#222222",
                    "text-primary": "#eeeeee",
                    "accent": "#88aa00"
                }
            }]
        });
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut cursor);
            zip.start_file("manifest.json", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(manifest.to_string().as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        cursor.into_inner()
    }

    fn spawn_mock_server(
        responses: Vec<MockResponse>,
    ) -> (String, Arc<Mutex<Vec<String>>>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen_clone = Arc::clone(&seen);
        let handle = thread::spawn(move || {
            for r in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut req_text = String::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap() == 0 {
                        break;
                    }
                    let done = line == "\r\n" || line == "\n";
                    req_text.push_str(&line);
                    if done {
                        break;
                    }
                }
                seen_clone.lock().unwrap().push(req_text);
                let mut header = format!(
                    "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                    r.status,
                    r.body.len()
                );
                for (k, v) in r.headers {
                    header.push_str(&format!("{k}: {v}\r\n"));
                }
                header.push_str("\r\n");
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&r.body);
                let _ = stream.flush();
            }
        });
        (format!("http://127.0.0.1:{}", addr.port()), seen, handle)
    }

    struct MockResponse {
        status: &'static str,
        headers: Vec<(&'static str, String)>,
        body: Vec<u8>,
    }

    #[test]
    fn etag_conditional_get_returns_304_and_uses_cache() {
        let tmp = temp_dir("etag");
        let gov = NetworkGovernor::new(false, HashMap::new());
        let index_json = serde_json::json!({
            "schema_version": 1,
            "updated_at": "2026-12-22T00:00:00Z",
            "items": [{
                "id": "mock-skin",
                "name": "Mock Skin",
                "author": "tester",
                "version": "1.0.0",
                "description": "A test skin",
                "type": "skin",
                "download_url": "https://example.com/mock-skin.tdskin",
                "sha256": "a".repeat(64),
                "size": 1234,
                "min_app_version": "1.2.0",
                "api_version": 1,
                "base_layout": "tui"
            }]
        })
        .to_string();

        let (base, seen, handle) = spawn_mock_server(vec![
            MockResponse {
                status: "200 OK",
                headers: vec![("ETag", "\"v1-etag\"".into()), ("Content-Type", "application/json".into())],
                body: index_json.into_bytes(),
            },
            MockResponse {
                status: "304 Not Modified",
                headers: vec![],
                body: Vec::new(),
            },
        ]);
        let url = format!("{base}/index.json");

        let first = fetch_marketplace_catalog(
            &gov,
            &tmp,
            &url,
            "1.3.0",
            &HashMap::new(),
            &HashMap::new(),
            false,
            true,
        )
        .unwrap();
        assert!(!first.from_cache);
        assert_eq!(first.etag.as_deref(), Some("\"v1-etag\""));
        assert_eq!(first.items.len(), 1);
        assert!(first.items[0].compatible);

        let second = fetch_marketplace_catalog(
            &gov,
            &tmp,
            &url,
            "1.3.0",
            &HashMap::new(),
            &HashMap::new(),
            false,
            true,
        )
        .unwrap();
        assert!(second.from_cache);
        assert!(second.stale_warning.is_none());
        assert_eq!(second.items.len(), 1);

        handle.join().unwrap();
        let reqs = seen.lock().unwrap();
        assert!(reqs[1].to_ascii_lowercase().contains("if-none-match: \"v1-etag\""));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn offline_mode_blocks_fetch_and_falls_back_to_cached_catalog() {
        let tmp = temp_dir("offline");
        let gov = NetworkGovernor::new(false, HashMap::new());
        let index_json = serde_json::json!({
            "schema_version": 1,
            "updated_at": "2026-12-22T00:00:00Z",
            "items": [{
                "id": "cached-skin",
                "name": "Cached Skin",
                "author": "tester",
                "version": "2.0.0",
                "description": "Cached item",
                "type": "skin",
                "download_url": "https://example.com/cached-skin.tdskin",
                "sha256": "b".repeat(64),
                "size": 500,
                "min_app_version": "1.2.0",
                "api_version": 1
            }]
        })
        .to_string();

        let (base, _seen, handle) = spawn_mock_server(vec![MockResponse {
            status: "200 OK",
            headers: vec![("Content-Type", "application/json".into())],
            body: index_json.into_bytes(),
        }]);
        let url = format!("{base}/index.json");

        let _ = fetch_marketplace_catalog(
            &gov,
            &tmp,
            &url,
            "1.3.0",
            &HashMap::new(),
            &HashMap::new(),
            false,
            true,
        )
        .unwrap();
        handle.join().unwrap();

        gov.set_offline(true);
        let offline = fetch_marketplace_catalog(
            &gov,
            &tmp,
            &url,
            "1.3.0",
            &HashMap::new(),
            &HashMap::new(),
            true,
            true,
        )
        .unwrap();
        assert!(offline.from_cache);
        assert!(offline.stale_warning.is_some());
        assert_eq!(offline.items.len(), 1);
        assert_eq!(offline.items[0].entry.id, "cached-skin");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn install_verifies_sha256_before_extraction_and_rejects_mismatch() {
        let tmp = temp_dir("bad-sha");
        let staging = tmp.join("staging");
        let skins_cache = tmp.join("skins-cache");
        let gov = NetworkGovernor::new(false, HashMap::new());
        let zip_bytes = build_test_skin_zip("bad-sha-skin", "1.0.0");

        let (base, _seen, handle) = spawn_mock_server(vec![MockResponse {
            status: "200 OK",
            headers: vec![],
            body: zip_bytes.clone(),
        }]);
        let entry = MarketplaceEntry {
            id: "bad-sha-skin".into(),
            name: "Bad SHA Skin".into(),
            author: "tester".into(),
            version: "1.0.0".into(),
            description: "Corrupted hash".into(),
            item_type: MarketplaceItemType::Skin,
            download_url: format!("{base}/bad-sha-skin.tdskin"),
            sha256: "0".repeat(64),
            size: zip_bytes.len() as u64,
            min_app_version: "1.2.0".into(),
            api_version: 1,
            base_layout: Some("tui".into()),
            module: None,
            tags: vec![],
            repo_url: None,
        };

        let err = download_and_verify_marketplace_skin(
            &gov,
            &entry,
            &staging,
            &skins_cache,
            "1.3.0",
            true,
        )
        .unwrap_err()
        .to_string();
        handle.join().unwrap();
        assert!(err.contains("SHA-256 verification failed"));
        assert!(!staging.exists());
        assert!(!skins_cache.exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn install_valid_marketplace_skin_extracts_and_caches_cleanly() {
        let tmp = temp_dir("good-install");
        let staging = tmp.join("staging");
        let skins_cache = tmp.join("skins-cache");
        let gov = NetworkGovernor::new(false, HashMap::new());
        let zip_bytes = build_test_skin_zip("good-skin", "1.0.0");
        let digest = sha256_hex(&zip_bytes);

        let (base, _seen, handle) = spawn_mock_server(vec![MockResponse {
            status: "200 OK",
            headers: vec![],
            body: zip_bytes.clone(),
        }]);
        let entry = MarketplaceEntry {
            id: "good-skin".into(),
            name: "Good Skin".into(),
            author: "tester".into(),
            version: "1.0.0".into(),
            description: "Valid skin".into(),
            item_type: MarketplaceItemType::Skin,
            download_url: format!("{base}/good-skin.tdskin"),
            sha256: digest,
            size: zip_bytes.len() as u64,
            min_app_version: "1.2.0".into(),
            api_version: 1,
            base_layout: Some("tui".into()),
            module: None,
            tags: vec![],
            repo_url: None,
        };

        let (record, staged_file) = download_and_verify_marketplace_skin(
            &gov,
            &entry,
            &staging,
            &skins_cache,
            "1.3.0",
            true,
        )
        .unwrap();
        handle.join().unwrap();
        assert_eq!(record.manifest.id, "good-skin");
        assert!(staged_file.exists());
        assert!(record.cache_dir.exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn install_rejects_manifest_id_mismatch_and_oversized_asset() {
        let tmp = temp_dir("id-mismatch");
        let staging = tmp.join("staging");
        let skins_cache = tmp.join("skins-cache");
        let gov = NetworkGovernor::new(false, HashMap::new());
        let zip_bytes = build_test_skin_zip("actual-id", "1.0.0");
        let digest = sha256_hex(&zip_bytes);

        let (base, _seen, handle) = spawn_mock_server(vec![MockResponse {
            status: "200 OK",
            headers: vec![],
            body: zip_bytes.clone(),
        }]);
        let entry = MarketplaceEntry {
            id: "expected-id".into(),
            name: "Mismatched".into(),
            author: "tester".into(),
            version: "1.0.0".into(),
            description: "ID mismatch".into(),
            item_type: MarketplaceItemType::Skin,
            download_url: format!("{base}/mismatched.tdskin"),
            sha256: digest.clone(),
            size: zip_bytes.len() as u64,
            min_app_version: "1.2.0".into(),
            api_version: 1,
            base_layout: None,
            module: None,
            tags: vec![],
            repo_url: None,
        };
        let err = download_and_verify_marketplace_skin(
            &gov,
            &entry,
            &staging,
            &skins_cache,
            "1.3.0",
            true,
        )
        .unwrap_err()
        .to_string();
        handle.join().unwrap();
        assert!(err.contains("does not match skin manifest id"));

        let oversized = MarketplaceEntry {
            size: (MAX_MARKETPLACE_ASSET_BYTES as u64) + 1,
            ..entry
        };
        let size_err = download_and_verify_marketplace_skin(
            &gov,
            &oversized,
            &staging,
            &skins_cache,
            "1.3.0",
            true,
        )
        .unwrap_err()
        .to_string();
        assert!(size_err.contains("maximum allowed package size"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn parse_github_repo_url_and_semver_compatibility() {
        assert_eq!(
            parse_github_repo_url("https://github.com/somewherefm/cool-skin").unwrap(),
            ("somewherefm".into(), "cool-skin".into())
        );
        assert_eq!(
            parse_github_repo_url("https://github.com/somewherefm/cool-skin.git").unwrap(),
            ("somewherefm".into(), "cool-skin".into())
        );
        assert_eq!(
            parse_github_repo_url("https://github.com/somewherefm/cool-skin/releases/latest")
                .unwrap(),
            ("somewherefm".into(), "cool-skin".into())
        );
        assert!(parse_github_repo_url("http://github.com/somewherefm/cool-skin").is_err());
        assert!(parse_github_repo_url("https://evil.com/somewherefm/cool-skin").is_err());
        assert!(parse_github_repo_url("https://github.com/somewherefm/..").is_err());

        assert!(version_satisfies_min("1.3.0", "1.2.0"));
        assert!(version_satisfies_min("1.3.0", "1.3.0"));
        assert!(!version_satisfies_min("1.2.9", "1.3.0"));
        assert!(is_newer_version("1.4.0", "1.3.0"));
        assert!(!is_newer_version("1.3.0", "1.3.0"));
    }

    #[test]
    fn resolve_github_release_asset_against_mock_api() {
        let tmp = temp_dir("gh-resolve");
        let staging = tmp.join("staging");
        let gov = NetworkGovernor::new(false, HashMap::new());
        let zip_bytes = build_test_skin_zip("gh-skin", "1.2.3");
        let expected_sha = sha256_hex(&zip_bytes);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let base = format!("http://127.0.0.1:{port}");
        let release_json = serde_json::json!({
            "tag_name": "v1.2.3",
            "assets": [{
                "name": "gh-skin.tdskin",
                "browser_download_url": format!("{base}/download/gh-skin.tdskin"),
                "size": zip_bytes.len()
            }]
        })
        .to_string();
        let zip_clone = zip_bytes.clone();
        let handle = thread::spawn(move || {
            for (content_type, body) in [
                ("application/json", release_json.into_bytes()),
                ("application/octet-stream", zip_clone),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" || line == "\n" {
                        break;
                    }
                }
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
                let _ = stream.flush();
            }
        });

        let resolved = resolve_github_repo_skin(
            &gov,
            "https://github.com/somewherefm/gh-skin",
            &staging,
            "1.3.0",
            Some(&base),
            true,
        )
        .unwrap();
        handle.join().unwrap();

        assert_eq!(resolved.repo_full_name, "somewherefm/gh-skin");
        assert_eq!(resolved.release_tag, "v1.2.3");
        assert_eq!(resolved.asset_name, "gh-skin.tdskin");
        assert_eq!(resolved.sha256, expected_sha);
        assert_eq!(resolved.inspection.id, "gh-skin");
        assert!(Path::new(&resolved.staged_path).exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn install_valid_marketplace_plugin_and_reject_sha_mismatch() {
        let tmp = temp_dir("plugin_install");
        let staging = tmp.join("staging");
        let gov = NetworkGovernor::new(false, HashMap::new());
        let plugin_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("examples")
            .join("plugins")
            .join("cd-experience.tdplugin");
        let plugin_bytes = fs::read(&plugin_path).unwrap();
        let good_sha = sha256_hex(&plugin_bytes);

        let (base, _seen, handle) = spawn_mock_server(vec![
            MockResponse {
                status: "200 OK",
                headers: vec![("Content-Type", "application/octet-stream".into())],
                body: plugin_bytes.clone(),
            },
            MockResponse {
                status: "200 OK",
                headers: vec![("Content-Type", "application/octet-stream".into())],
                body: plugin_bytes.clone(),
            },
        ]);

        let good_entry = MarketplaceEntry {
            id: "cd-experience".into(),
            name: "CD Shelf & Visualizer".into(),
            author: "tonedeaf".into(),
            version: "1.0.0".into(),
            description: "CD experience plugin".into(),
            item_type: MarketplaceItemType::Plugin,
            download_url: format!("{base}/cd-experience.tdplugin"),
            sha256: good_sha,
            size: plugin_bytes.len() as u64,
            min_app_version: "1.4.0".into(),
            api_version: 1,
            base_layout: None,
            module: Some("cd-experience".into()),
            tags: vec![],
            repo_url: None,
        };

        let (rec, staged) =
            download_and_verify_marketplace_plugin(&gov, &good_entry, &staging, "1.4.0", true)
                .expect("valid plugin installs cleanly");
        assert_eq!(rec.manifest.id, "cd-experience");
        assert_eq!(rec.manifest.module, "cd-experience");
        assert!(staged.exists());

        let mut bad_entry = good_entry;
        bad_entry.sha256 = "0".repeat(64);
        let err = download_and_verify_marketplace_plugin(&gov, &bad_entry, &staging, "1.4.0", true)
            .expect_err("bad sha256 must fail");
        assert!(err.to_string().contains("SHA-256 verification failed"));

        handle.join().unwrap();
        let _ = fs::remove_dir_all(&tmp);
    }
}
