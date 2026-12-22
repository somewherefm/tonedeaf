use crate::css_sanitizer::{generate_font_face_css, sanitize_skin_css};
use crate::traits::CoreError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

#[cfg(windows)]
use std::os::windows::fs::MetadataExt;

pub const MAX_SKIN_FILES: usize = 32;
pub const MAX_SKIN_FILE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_SKIN_TOTAL_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_REL_PATH_LEN: usize = 180;
pub const SKIN_API_VERSION: u32 = 1;

const ALLOWED_ASSET_EXTS: &[&str] = &["woff2", "png", "webp", "jpg"];

const ALLOWED_TOKEN_KEYS: &[&str] = &[
    "bg-canvas",
    "bg-sidebar",
    "bg-surface",
    "bg-surface-hover",
    "border-subtle",
    "text-primary",
    "text-secondary",
    "accent",
    "accent-foreground",
    "accent-soft",
    "border-width",
    "radius-card",
    "radius-control",
    "shadow-card",
    "font-sans",
    "font-mono",
    "grain-opacity",
    "rw-desktop",
    "rw-bar",
    "rw-bar-ink",
    "rw-bar-muted",
    "rw-bar-elevated",
    "rw-bar-border",
    "rw-win-bg",
    "rw-win-card",
    "rw-win-border",
    "rw-win-inner-border",
    "rw-win-highlight",
    "rw-win-shadow",
    "rw-titlebar-from",
    "rw-titlebar-to",
    "rw-titlebar-ink",
    "rw-star",
    "rw-dot",
];

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkinManifest {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
    pub api_version: u32,
    pub base_layout: String,
    #[serde(default)]
    pub custom_css: Option<String>,
    pub schemes: Vec<SkinScheme>,
    #[serde(default)]
    pub parameters: Vec<SkinParameterSpec>,
    #[serde(default)]
    pub sfx: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkinScheme {
    pub id: String,
    pub name: String,
    pub modes: Vec<String>,
    #[serde(default)]
    pub dark: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub light: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkinParameterSpec {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub param_type: String,
    pub default: serde_json::Value,
    #[serde(default)]
    pub options: Option<Vec<String>>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub step: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinSummary {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: Option<String>,
    pub base_layout: String,
    pub builtin: bool,
    pub sha256: String,
    pub cache_dir: Option<String>,
    pub schemes: Vec<SkinSchemeInfo>,
    pub parameters: Vec<SkinParameterSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinSchemeInfo {
    pub id: String,
    pub name: String,
    pub modes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalSkinInspection {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: Option<String>,
    pub base_layout: String,
    pub sha256: String,
    pub asset_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedSkinRecord {
    pub manifest: SkinManifest,
    pub sha256: String,
    pub cache_dir: PathBuf,
    pub sanitized_css: String,
    pub font_assets: Vec<(String, String)>,
    pub asset_files: HashMap<String, PathBuf>,
}

fn is_valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 48
        && bytes[0].is_ascii_alphanumeric()
        && bytes[0].is_ascii_lowercase().then_some(()).is_some()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

pub fn validate_relative_path(raw: &str) -> Result<String, CoreError> {
    if raw.is_empty() || raw.len() > MAX_REL_PATH_LEN {
        return Err(CoreError::Storage(format!(
            "invalid skin entry path length: '{raw}'"
        )));
    }
    if raw.contains('\\') || raw.contains(':') || raw.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(CoreError::Storage(format!(
            "forbidden characters in skin path '{raw}'"
        )));
    }
    if raw.starts_with('/') || raw.ends_with('/') {
        return Err(CoreError::Storage(format!(
            "skin path must be a relative file path: '{raw}'"
        )));
    }

    let mut clean_parts = Vec::new();
    for seg in raw.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(CoreError::Storage(format!(
                "path traversal or empty segment in '{raw}'"
            )));
        }
        let stem = seg.split('.').next().unwrap_or(seg).to_ascii_uppercase();
        if WINDOWS_RESERVED_NAMES.contains(&stem.as_str()) {
            return Err(CoreError::Storage(format!(
                "reserved Windows device name in skin path '{raw}'"
            )));
        }
        clean_parts.push(seg);
    }

    Ok(clean_parts.join("/"))
}

fn validate_asset_magic(ext: &str, bytes: &[u8]) -> Result<(), CoreError> {
    let ok = match ext {
        "woff2" => bytes.len() >= 4 && &bytes[0..4] == b"wOF2",
        "png" => bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n",
        "webp" => bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "jpg" => bytes.len() >= 3 && &bytes[0..3] == b"\xFF\xD8\xFF",
        _ => false,
    };
    if !ok {
        return Err(CoreError::Storage(format!(
            "asset magic bytes do not match extension '.{ext}'"
        )));
    }
    Ok(())
}

fn validate_token_map(tokens: &BTreeMap<String, String>) -> Result<(), CoreError> {
    for (k, v) in tokens {
        if !ALLOWED_TOKEN_KEYS.contains(&k.as_str()) {
            return Err(CoreError::Storage(format!(
                "unknown skin token key '{k}' (rejected by schema)"
            )));
        }
        if v.len() > 128
            || v.contains(';')
            || v.contains('{')
            || v.contains('}')
            || v.to_ascii_lowercase().contains("url(")
            || v.to_ascii_lowercase().contains("expression(")
            || v.to_ascii_lowercase().contains("@import")
        {
            return Err(CoreError::Storage(format!(
                "unsafe value in skin token '{k}'"
            )));
        }
    }
    Ok(())
}

pub fn is_valid_skin_id(id: &str) -> bool {
    is_valid_id(id)
}

fn validate_manifest(manifest: &SkinManifest) -> Result<(), CoreError> {
    if !is_valid_id(&manifest.id) || manifest.id == "clean" {
        return Err(CoreError::Storage(format!(
            "invalid or reserved skin id '{}'",
            manifest.id
        )));
    }
    if manifest.name.trim().is_empty()
        || manifest.author.trim().is_empty()
        || manifest.version.trim().is_empty()
    {
        return Err(CoreError::Storage(
            "skin name, author, and version are required".into(),
        ));
    }
    if manifest.api_version != SKIN_API_VERSION {
        return Err(CoreError::Storage(format!(
            "unsupported skin api_version {} (expected {})",
            manifest.api_version, SKIN_API_VERSION
        )));
    }
    if manifest.base_layout != "clean"
        && manifest.base_layout != "tui"
        && manifest.base_layout != "retro-window"
    {
        return Err(CoreError::Storage(format!(
            "unknown base_layout '{}'",
            manifest.base_layout
        )));
    }
    if manifest.schemes.is_empty() || manifest.schemes.len() > 32 {
        return Err(CoreError::Storage(
            "skin must declare between 1 and 32 schemes".into(),
        ));
    }

    let mut scheme_ids = HashSet::new();
    for s in &manifest.schemes {
        if !is_valid_id(&s.id) || !scheme_ids.insert(s.id.clone()) {
            return Err(CoreError::Storage(format!(
                "invalid or duplicate scheme id '{}'",
                s.id
            )));
        }
        if s.modes.is_empty() || s.modes.len() > 2 {
            return Err(CoreError::Storage(format!(
                "scheme '{}' has invalid modes list",
                s.id
            )));
        }
        for m in &s.modes {
            if m != "dark" && m != "light" {
                return Err(CoreError::Storage(format!(
                    "scheme '{}' has invalid mode '{m}'",
                    s.id
                )));
            }
        }
        if let Some(ref dark) = s.dark {
            validate_token_map(dark)?;
        }
        if let Some(ref light) = s.light {
            validate_token_map(light)?;
        }
    }

    Ok(())
}

fn check_no_symlink_or_reparse(path: &Path) -> Result<fs::Metadata, CoreError> {
    let meta = fs::symlink_metadata(path).map_err(|e| {
        CoreError::Storage(format!("failed to stat '{}': {e}", path.display()))
    })?;
    if meta.file_type().is_symlink() {
        return Err(CoreError::Storage(format!(
            "symlinks are forbidden in skin folders: '{}'",
            path.display()
        )));
    }
    #[cfg(windows)]
    {
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return Err(CoreError::Storage(format!(
                "reparse points/junctions are forbidden in skin folders: '{}'",
                path.display()
            )));
        }
    }
    Ok(meta)
}

fn collect_zip_entries(zip_path: &Path) -> Result<(BTreeMap<String, Vec<u8>>, String), CoreError> {
    let meta = fs::metadata(zip_path).map_err(|e| {
        CoreError::Storage(format!("failed to stat '{}': {e}", zip_path.display()))
    })?;
    if meta.len() > MAX_SKIN_TOTAL_BYTES as u64 {
        return Err(CoreError::Storage(format!(
            "skin archive '{}' exceeds maximum allowed size ({MAX_SKIN_TOTAL_BYTES} bytes)",
            zip_path.display()
        )));
    }
    let raw_zip = fs::read(zip_path).map_err(|e| {
        CoreError::Storage(format!("failed to read '{}': {e}", zip_path.display()))
    })?;
    let mut hasher = Sha256::new();
    hasher.update(&raw_zip);
    let sha256 = format!("{:x}", hasher.finalize());

    let cursor = std::io::Cursor::new(raw_zip);
    let mut archive = ZipArchive::new(cursor)
        .map_err(|e| CoreError::Storage(format!("invalid .tdskin zip archive: {e}")))?;

    if archive.len() > MAX_SKIN_FILES * 2 {
        return Err(CoreError::Storage(format!(
            "skin archive exceeds maximum entry count ({MAX_SKIN_FILES})"
        )));
    }

    let mut entries = BTreeMap::new();
    let mut lower_seen = HashSet::new();
    let mut total_bytes = 0usize;

    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| CoreError::Storage(format!("zip entry error: {e}")))?;
        if let Some(mode) = entry.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                return Err(CoreError::Storage(
                    "symlinks are forbidden inside .tdskin archives".into(),
                ));
            }
        }
        if entry.is_dir() {
            continue;
        }
        if entries.len() >= MAX_SKIN_FILES {
            return Err(CoreError::Storage(format!(
                "skin exceeds maximum file count ({MAX_SKIN_FILES})"
            )));
        }
        let rel = validate_relative_path(entry.name())?;
        let rel_lower = rel.to_ascii_lowercase();
        if !lower_seen.insert(rel_lower) {
            return Err(CoreError::Storage(format!(
                "case-insensitive path collision in skin archive: '{rel}'"
            )));
        }

        let mut buf = Vec::new();
        entry
            .take((MAX_SKIN_FILE_BYTES + 1) as u64)
            .read_to_end(&mut buf)
            .map_err(|e| CoreError::Storage(format!("failed reading '{rel}': {e}")))?;
        if buf.len() > MAX_SKIN_FILE_BYTES {
            return Err(CoreError::Storage(format!(
                "skin entry '{rel}' exceeds {MAX_SKIN_FILE_BYTES} bytes"
            )));
        }
        total_bytes = total_bytes.saturating_add(buf.len());
        if total_bytes > MAX_SKIN_TOTAL_BYTES {
            return Err(CoreError::Storage(format!(
                "skin archive exceeds total uncompressed limit ({MAX_SKIN_TOTAL_BYTES} bytes)"
            )));
        }
        entries.insert(rel, buf);
    }

    if !entries.contains_key("manifest.json") && !entries.is_empty() {
        if let Some((first_seg, _)) = entries.keys().next().and_then(|k| k.split_once('/')) {
            let prefix = format!("{first_seg}/");
            if entries.keys().all(|k| k.starts_with(&prefix))
                && entries.contains_key(&format!("{prefix}manifest.json"))
            {
                entries = entries
                    .into_iter()
                    .filter_map(|(k, v)| {
                        k.strip_prefix(&prefix).map(|stripped| (stripped.to_string(), v))
                    })
                    .collect();
            }
        }
    }

    Ok((entries, sha256))
}

fn collect_folder_entries(
    folder_path: &Path,
) -> Result<(BTreeMap<String, Vec<u8>>, String), CoreError> {
    check_no_symlink_or_reparse(folder_path)?;
    let canonical_root = fs::canonicalize(folder_path).map_err(|e| {
        CoreError::Storage(format!(
            "failed to canonicalize '{}': {e}",
            folder_path.display()
        ))
    })?;

    let mut entries = BTreeMap::new();
    let mut lower_seen = HashSet::new();
    let mut total_bytes = 0usize;
    let mut stack = vec![(folder_path.to_path_buf(), String::new())];

    while let Some((dir, prefix)) = stack.pop() {
        let read_dir = fs::read_dir(&dir)
            .map_err(|e| CoreError::Storage(format!("failed to read '{}': {e}", dir.display())))?;
        for item in read_dir {
            let item = item.map_err(|e| CoreError::Storage(format!("dir entry error: {e}")))?;
            let path = item.path();
            let meta = check_no_symlink_or_reparse(&path)?;
            let canonical = fs::canonicalize(&path).map_err(|e| {
                CoreError::Storage(format!("failed to canonicalize '{}': {e}", path.display()))
            })?;
            if !canonical.starts_with(&canonical_root) {
                return Err(CoreError::Storage(format!(
                    "path escapes skin root: '{}'",
                    path.display()
                )));
            }

            let name = item.file_name().to_string_lossy().into_owned();
            let rel_raw = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };

            if meta.is_dir() {
                stack.push((path, rel_raw));
                continue;
            }
            if !meta.is_file() {
                return Err(CoreError::Storage(format!(
                    "non-regular file forbidden in skin folder: '{rel_raw}'"
                )));
            }
            if entries.len() >= MAX_SKIN_FILES {
                return Err(CoreError::Storage(format!(
                    "skin exceeds maximum file count ({MAX_SKIN_FILES})"
                )));
            }

            let rel = validate_relative_path(&rel_raw)?;
            let rel_lower = rel.to_ascii_lowercase();
            if !lower_seen.insert(rel_lower) {
                return Err(CoreError::Storage(format!(
                    "case-insensitive path collision in skin folder: '{rel}'"
                )));
            }

            let mut buf = Vec::new();
            File::open(&canonical)
                .map_err(|e| CoreError::Storage(format!("failed opening '{rel}': {e}")))?
                .take((MAX_SKIN_FILE_BYTES + 1) as u64)
                .read_to_end(&mut buf)
                .map_err(|e| CoreError::Storage(format!("failed reading '{rel}': {e}")))?;
            if buf.len() > MAX_SKIN_FILE_BYTES {
                return Err(CoreError::Storage(format!(
                    "skin file '{rel}' exceeds {MAX_SKIN_FILE_BYTES} bytes"
                )));
            }
            total_bytes = total_bytes.saturating_add(buf.len());
            if total_bytes > MAX_SKIN_TOTAL_BYTES {
                return Err(CoreError::Storage(format!(
                    "skin folder exceeds total size limit ({MAX_SKIN_TOTAL_BYTES} bytes)"
                )));
            }
            entries.insert(rel, buf);
        }
    }

    let mut hasher = Sha256::new();
    for (k, v) in &entries {
        hasher.update(k.as_bytes());
        hasher.update([0]);
        hasher.update(v);
    }
    let sha256 = format!("{:x}", hasher.finalize());
    Ok((entries, sha256))
}

struct ValidatedSkinBundle {
    manifest: SkinManifest,
    sha256: String,
    sanitized_css: String,
    font_families: Vec<(String, String)>,
    assets: BTreeMap<String, Vec<u8>>,
}

fn validate_entries(
    mut entries: BTreeMap<String, Vec<u8>>,
    sha256: String,
) -> Result<ValidatedSkinBundle, CoreError> {
    let manifest_bytes = entries
        .remove("manifest.json")
        .ok_or_else(|| CoreError::Storage("missing manifest.json in skin".into()))?;
    let manifest: SkinManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| CoreError::Storage(format!("invalid manifest.json: {e}")))?;
    validate_manifest(&manifest)?;

    let custom_css_rel = manifest
        .custom_css
        .as_deref()
        .map(validate_relative_path)
        .transpose()?;

    let raw_css = if let Some(ref css_rel) = custom_css_rel {
        let bytes = entries
            .remove(css_rel)
            .ok_or_else(|| CoreError::Storage(format!("missing declared custom_css '{css_rel}'")))?;
        Some(
            String::from_utf8(bytes)
                .map_err(|_| CoreError::Storage("custom_css must be valid UTF-8".into()))?,
        )
    } else {
        None
    };

    let mut validated_assets = BTreeMap::new();
    let mut allowed_asset_map = HashMap::new();
    let mut font_families = Vec::new();

    for (rel, bytes) in entries {
        if !rel.starts_with("assets/") {
            return Err(CoreError::Storage(format!(
                "unexpected top-level file '{rel}' (only manifest.json, declared custom_css, and assets/* are allowed)"
            )));
        }
        let ext = Path::new(&rel)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .ok_or_else(|| CoreError::Storage(format!("asset '{rel}' missing extension")))?;

        if !ALLOWED_ASSET_EXTS.contains(&ext.as_str()) {
            return Err(CoreError::Storage(format!(
                "forbidden skin asset extension '.{ext}' on '{rel}'"
            )));
        }
        validate_asset_magic(&ext, &bytes)?;

        let placeholder = format!("__TONEDEAF_SKIN_ASSET__/{rel}");
        if ext == "woff2" {
            let family = Path::new(&rel)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("SkinFont")
                .to_string();
            font_families.push((family, placeholder.clone()));
        } else {
            allowed_asset_map.insert(rel.clone(), placeholder);
        }
        validated_assets.insert(rel, bytes);
    }

    let mut sanitized_css = generate_font_face_css(&font_families);
    if let Some(css) = raw_css {
        let body = sanitize_skin_css(&css, &allowed_asset_map)?;
        sanitized_css.push_str(&body);
    }

    Ok(ValidatedSkinBundle {
        manifest,
        sha256,
        sanitized_css,
        font_families,
        assets: validated_assets,
    })
}

pub fn inspect_skin_zip(zip_path: &Path) -> Result<LocalSkinInspection, CoreError> {
    let (entries, sha256) = collect_zip_entries(zip_path)?;
    let validated = validate_entries(entries, sha256)?;
    Ok(LocalSkinInspection {
        id: validated.manifest.id,
        name: validated.manifest.name,
        author: validated.manifest.author,
        version: validated.manifest.version,
        description: validated.manifest.description,
        base_layout: validated.manifest.base_layout,
        sha256: validated.sha256,
        asset_count: validated.assets.len(),
    })
}

pub fn ingest_skin_zip(zip_path: &Path, cache_root: &Path) -> Result<CachedSkinRecord, CoreError> {
    let (entries, sha256) = collect_zip_entries(zip_path)?;
    let validated = validate_entries(entries, sha256)?;
    write_validated_to_cache(validated, cache_root)
}

pub fn ingest_skin_folder(
    folder_path: &Path,
    cache_root: &Path,
) -> Result<CachedSkinRecord, CoreError> {
    let (entries, sha256) = collect_folder_entries(folder_path)?;
    let validated = validate_entries(entries, sha256)?;
    write_validated_to_cache(validated, cache_root)
}

fn write_validated_to_cache(
    validated: ValidatedSkinBundle,
    cache_root: &Path,
) -> Result<CachedSkinRecord, CoreError> {
    let short_hash = &validated.sha256[..16.min(validated.sha256.len())];
    let skin_cache_dir = cache_root.join(&validated.manifest.id).join(short_hash);
    let tmp_dir = cache_root
        .join(&validated.manifest.id)
        .join(format!(".tmp-{short_hash}"));

    let cache_complete = skin_cache_dir.join("sanitized.css").is_file()
        && validated.assets.keys().all(|rel| skin_cache_dir.join(rel).is_file());
    if cache_complete {
        let mut asset_files = HashMap::new();
        for rel in validated.assets.keys() {
            asset_files.insert(rel.clone(), skin_cache_dir.join(rel));
        }
        return Ok(CachedSkinRecord {
            manifest: validated.manifest,
            sha256: validated.sha256,
            cache_dir: skin_cache_dir,
            sanitized_css: validated.sanitized_css,
            font_assets: validated.font_families,
            asset_files,
        });
    }

    if tmp_dir.exists() {
        let _ = fs::remove_dir_all(&tmp_dir);
    }
    fs::create_dir_all(&tmp_dir).map_err(|e| {
        CoreError::Storage(format!("failed creating skin cache dir: {e}"))
    })?;

    let mut asset_files = HashMap::new();
    for (rel, bytes) in &validated.assets {
        let dst = tmp_dir.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                CoreError::Storage(format!("failed creating cached asset dir: {e}"))
            })?;
        }
        fs::write(&dst, bytes).map_err(|e| {
            CoreError::Storage(format!("failed writing cached asset '{rel}': {e}"))
        })?;
        asset_files.insert(rel.clone(), skin_cache_dir.join(rel));
    }

    fs::write(tmp_dir.join("sanitized.css"), &validated.sanitized_css).map_err(|e| {
        CoreError::Storage(format!("failed writing sanitized.css: {e}"))
    })?;

    if skin_cache_dir.exists() {
        let _ = fs::remove_dir_all(&skin_cache_dir);
    }
    fs::rename(&tmp_dir, &skin_cache_dir).map_err(|e| {
        CoreError::Storage(format!("failed finalizing skin cache dir: {e}"))
    })?;

    Ok(CachedSkinRecord {
        manifest: validated.manifest,
        sha256: validated.sha256,
        cache_dir: skin_cache_dir,
        sanitized_css: validated.sanitized_css,
        font_assets: validated.font_families,
        asset_files,
    })
}

pub fn load_all_skins(
    skins_dir: &Path,
    cache_root: &Path,
) -> (Vec<CachedSkinRecord>, Vec<String>) {
    let mut records = Vec::new();
    let mut errors = Vec::new();

    if !skins_dir.exists() {
        return (records, errors);
    }
    let Ok(entries) = fs::read_dir(skins_dir) else {
        return (records, errors);
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with('.')
        {
            continue;
        }
        let res = if path.is_dir() {
            ingest_skin_folder(&path, cache_root)
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("tdskin") || e.eq_ignore_ascii_case("zip"))
            .unwrap_or(false)
        {
            ingest_skin_zip(&path, cache_root)
        } else {
            continue;
        };

        match res {
            Ok(rec) => records.push(rec),
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }

    records.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
    (records, errors)
}

pub fn builtin_clean_skin_summary() -> SkinSummary {
    SkinSummary {
        id: "clean".into(),
        name: "Default Clean".into(),
        author: "tonedeaf".into(),
        version: "1.0.0".into(),
        description: Some("Minimal native desktop layout with paired Light & Dark palettes.".into()),
        base_layout: "clean".into(),
        builtin: true,
        sha256: "builtin".into(),
        cache_dir: None,
        schemes: vec![
            SkinSchemeInfo {
                id: "clean".into(),
                name: "Default Clean".into(),
                modes: vec!["dark".into(), "light".into()],
            },
            SkinSchemeInfo {
                id: "rose-pine".into(),
                name: "Rose Pine".into(),
                modes: vec!["dark".into(), "light".into()],
            },
            SkinSchemeInfo {
                id: "catppuccin".into(),
                name: "Catppuccin".into(),
                modes: vec!["dark".into(), "light".into()],
            },
            SkinSchemeInfo {
                id: "gruvbox".into(),
                name: "Gruvbox".into(),
                modes: vec!["dark".into(), "light".into()],
            },
            SkinSchemeInfo {
                id: "tokyo-night".into(),
                name: "Tokyo Night".into(),
                modes: vec!["dark".into(), "light".into()],
            },
        ],
        parameters: Vec::new(),
    }
}

pub fn summary_from_record(rec: &CachedSkinRecord) -> SkinSummary {
    SkinSummary {
        id: rec.manifest.id.clone(),
        name: rec.manifest.name.clone(),
        author: rec.manifest.author.clone(),
        version: rec.manifest.version.clone(),
        description: rec.manifest.description.clone(),
        base_layout: rec.manifest.base_layout.clone(),
        builtin: false,
        sha256: rec.sha256.clone(),
        cache_dir: Some(rec.cache_dir.to_string_lossy().into_owned()),
        schemes: rec
            .manifest
            .schemes
            .iter()
            .map(|s| SkinSchemeInfo {
                id: s.id.clone(),
                name: s.name.clone(),
                modes: s.modes.clone(),
            })
            .collect(),
        parameters: rec.manifest.parameters.clone(),
    }
}

pub fn build_skin_css_with_placeholders(
    rec: &CachedSkinRecord,
    scheme_id: &str,
) -> (String, Vec<String>) {
    let scheme = rec
        .manifest
        .schemes
        .iter()
        .find(|s| s.id == scheme_id)
        .unwrap_or(&rec.manifest.schemes[0]);

    let mut css = String::new();
    match (&scheme.dark, &scheme.light) {
        (Some(dark_map), Some(light_map)) => {
            css.push_str(&format!(
                ":root[data-skin=\"{}\"][data-mode=\"dark\"] {{\n",
                rec.manifest.id
            ));
            for (k, v) in dark_map {
                css.push_str(&format!("  --{k}: {v};\n"));
            }
            css.push_str("}\n");

            css.push_str(&format!(
                ":root[data-skin=\"{}\"][data-mode=\"light\"] {{\n",
                rec.manifest.id
            ));
            for (k, v) in light_map {
                css.push_str(&format!("  --{k}: {v};\n"));
            }
            css.push_str("}\n");
        }
        (Some(single_map), None) | (None, Some(single_map)) => {
            css.push_str(&format!(":root[data-skin=\"{}\"] {{\n", rec.manifest.id));
            for (k, v) in single_map {
                css.push_str(&format!("  --{k}: {v};\n"));
            }
            css.push_str("}\n");
        }
        (None, None) => {}
    }
    css.push_str(&rec.sanitized_css);
    (css, scheme.modes.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "tonedeaf_skin_test_{}_{}",
            name,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn valid_manifest_json() -> String {
        serde_json::json!({
            "id": "test-skin",
            "name": "Test Skin",
            "author": "Tester",
            "version": "1.0.0",
            "api_version": 1,
            "base_layout": "clean",
            "custom_css": "skin.css",
            "schemes": [{
                "id": "default",
                "name": "Default",
                "modes": ["dark", "light"],
                "dark": {
                    "bg-canvas": "#111111",
                    "accent": "#e11d48"
                },
                "light": {
                    "bg-canvas": "#f5f5f5",
                    "accent": "#e11d48"
                }
            }]
        })
        .to_string()
    }

    fn build_zip(path: &Path, files: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut zw = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in files {
            zw.start_file(*name, opts).unwrap();
            zw.write_all(bytes).unwrap();
        }
        zw.finish().unwrap();
    }

    #[test]
    fn rejects_zip_slip_and_bad_paths() {
        let dir = temp_dir("zip_slip");
        let cache = dir.join("cache");
        let bad_paths = [
            "../evil.txt",
            "/etc/passwd",
            "assets\\evil.png",
            "C:/evil.png",
            &format!("assets/{}.png", "a".repeat(185)),
        ];
        for p in bad_paths {
            let z = dir.join("bad.tdskin");
            build_zip(&z, &[("manifest.json", valid_manifest_json().as_bytes()), (p, b"\x89PNG\r\n\x1a\n")]);
            assert!(ingest_skin_zip(&z, &cache).is_err(), "path '{p}' should be rejected");
        }

        // Case-insensitive collision
        let z_case = dir.join("case.tdskin");
        build_zip(
            &z_case,
            &[
                ("manifest.json", valid_manifest_json().as_bytes()),
                ("assets/Bg.png", b"\x89PNG\r\n\x1a\n"),
                ("assets/bg.png", b"\x89PNG\r\n\x1a\n"),
            ],
        );
        assert!(ingest_skin_zip(&z_case, &cache).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_zip_bomb_and_forbidden_assets() {
        let dir = temp_dir("bomb");
        let cache = dir.join("cache");
        let z_bomb = dir.join("bomb.tdskin");
        let big = vec![b'A'; MAX_SKIN_FILE_BYTES + 64];
        build_zip(
            &z_bomb,
            &[
                ("manifest.json", valid_manifest_json().as_bytes()),
                ("assets/huge.png", &big),
            ],
        );
        assert!(ingest_skin_zip(&z_bomb, &cache).is_err());

        let z_svg = dir.join("svg.tdskin");
        build_zip(
            &z_svg,
            &[
                ("manifest.json", valid_manifest_json().as_bytes()),
                ("assets/icon.svg", b"<svg onload=alert(1)/>"),
            ],
        );
        assert!(ingest_skin_zip(&z_svg, &cache).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_unknown_token_keys() {
        let dir = temp_dir("unknown_token");
        let cache = dir.join("cache");
        let bad_manifest = serde_json::json!({
            "id": "bad-tok",
            "name": "Bad Token",
            "author": "Tester",
            "version": "1.0.0",
            "api_version": 1,
            "base_layout": "clean",
            "schemes": [{
                "id": "default",
                "name": "Default",
                "modes": ["dark"],
                "dark": {
                    "unknown-key": "#000"
                }
            }]
        })
        .to_string();
        let z = dir.join("badtok.tdskin");
        build_zip(&z, &[("manifest.json", bad_manifest.as_bytes())]);
        assert!(ingest_skin_zip(&z, &cache).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn css_sanitizer_corpus() {
        let mut assets = HashMap::new();
        assets.insert(
            "assets/bg.png".to_string(),
            "__TONEDEAF_SKIN_ASSET__/assets/bg.png".to_string(),
        );

        let bad_css = [
            "@import url('https://evil.com/x.css');",
            "@font-face { font-family: X; src: url('https://evil.com/x.woff2'); }",
            "[data-slot=\"sidebar\"] { background-image: url('https://evil.com/x.png'); }",
            "[data-slot=\"sidebar\"] { background-image: url('data:image/png;base64,AAA'); }",
            "[data-slot=\"sidebar\"] { position: fixed; }",
            "[data-slot=\"sidebar\"] { width: expression(alert(1)); }",
            "@media screen { body { color: red; } }",
            "@supports (display: grid) { [data-slot=\"sidebar\"], body { color: red; } }",
            "body { color: red; }",
            "div:not([data-slot=\"x\"]) { color: red; }",
        ];
        for css in bad_css {
            assert!(
                sanitize_skin_css(css, &assets).is_err(),
                "CSS should be rejected: {css}"
            );
        }

        // Valid scoped CSS + z-index clamp + relative asset rewrite + loader @font-face
        let good = r#"
            @media (min-width: 900px) {
                [data-slot="sidebar"] {
                    background-image: url("assets/bg.png");
                    z-index: 999999;
                    border-radius: 0px;
                }
            }
        "#;
        let sanitized = sanitize_skin_css(good, &assets).expect("valid scoped CSS");
        assert!(sanitized.contains("z-index: 20;"));
        assert!(sanitized.contains("__TONEDEAF_SKIN_ASSET__/assets/bg.png"));

        let font_css = generate_font_face_css(&[(
            "PixelMono".into(),
            "__TONEDEAF_SKIN_ASSET__/assets/PixelMono.woff2".into(),
        )]);
        assert!(font_css.contains("@font-face"));
        assert!(font_css.contains("format(\"woff2\")"));
    }

    #[test]
    fn valid_tdskin_ingests_to_cache_and_generates_font_face() {
        let dir = temp_dir("valid_ingest");
        let cache = dir.join("cache");
        let z = dir.join("ok.tdskin");
        let skin_css = br#"[data-slot="playerbar"] { border-top: 2px solid var(--accent); }"#;
        build_zip(
            &z,
            &[
                ("manifest.json", valid_manifest_json().as_bytes()),
                ("skin.css", skin_css),
                ("assets/JetBrains.woff2", b"wOF2dummyfont"),
                ("assets/bg.png", b"\x89PNG\r\n\x1a\ndummypng"),
            ],
        );

        let rec = ingest_skin_zip(&z, &cache).expect("valid tdskin");
        assert!(rec.cache_dir.join("sanitized.css").exists());
        assert!(rec.cache_dir.join("assets/JetBrains.woff2").exists());
        assert!(rec.sanitized_css.contains("@font-face"));
        assert!(rec.sanitized_css.contains("JetBrains"));

        let (built_css, modes) = build_skin_css_with_placeholders(&rec, "default");
        assert_eq!(modes, vec!["dark".to_string(), "light".to_string()]);
        assert!(built_css.contains(":root[data-skin=\"test-skin\"]"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn example_spotify_tui_tdskin_ingests_cleanly() {
        let dir = temp_dir("example_spotify_tui");
        let cache = dir.join("cache");
        let tdskin_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("examples")
            .join("skins")
            .join("spotify-tui.tdskin");
        let rec = ingest_skin_zip(&tdskin_path, &cache).expect("spotify-tui.tdskin ingests cleanly");
        assert_eq!(rec.manifest.id, "spotify-tui");
        assert_eq!(rec.manifest.base_layout, "tui");
        assert_eq!(rec.manifest.schemes.len(), 7);
        assert_eq!(rec.manifest.schemes[0].id, "rose-pine");

        for dark_only in ["nord", "dracula", "spotify"] {
            let s = rec
                .manifest
                .schemes
                .iter()
                .find(|x| x.id == dark_only)
                .expect("dark-only scheme exists");
            assert_eq!(s.modes, vec!["dark".to_string()]);
        }

        let cover_param = rec
            .manifest
            .parameters
            .iter()
            .find(|p| p.id == "cover")
            .expect("cover parameter exists");
        assert_eq!(cover_param.default, serde_json::json!("off"));
        assert_eq!(
            cover_param.options.as_ref().unwrap(),
            &vec!["off".to_string(), "ascii".to_string(), "normal".to_string()]
        );

        let (rose_css, rose_modes) = build_skin_css_with_placeholders(&rec, "rose-pine");
        assert_eq!(rose_modes, vec!["dark".to_string(), "light".to_string()]);
        assert!(rose_css.contains(":root[data-skin=\"spotify-tui\"][data-mode=\"dark\"]"));
        assert!(rose_css.contains(":root[data-skin=\"spotify-tui\"][data-mode=\"light\"]"));

        let (nord_css, nord_modes) = build_skin_css_with_placeholders(&rec, "nord");
        assert_eq!(nord_modes, vec!["dark".to_string()]);
        assert!(nord_css.contains(":root[data-skin=\"spotify-tui\"]"));
        assert!(!nord_css.contains("[data-mode=\"light\"]"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn example_solarized_tui_skin_ingests_cleanly() {
        let dir = temp_dir("example_solarized");
        let cache = dir.join("cache");
        let example_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("examples")
            .join("skins")
            .join("solarized-tui");
        let rec = ingest_skin_folder(&example_dir, &cache).expect("solarized-tui ingests cleanly");
        assert_eq!(rec.manifest.id, "solarized-tui");
        assert_eq!(rec.manifest.base_layout, "tui");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn valid_tdskin_with_single_wrapper_folder_ingests_cleanly() {
        let dir = temp_dir("wrapper_folder");
        let cache = dir.join("cache");
        let z = dir.join("wrapped.zip");
        let skin_css = br#"[data-slot="playerbar"] { border-top: 1px solid var(--accent); }"#;
        build_zip(
            &z,
            &[
                ("solarized-tui/manifest.json", valid_manifest_json().as_bytes()),
                ("solarized-tui/skin.css", skin_css),
            ],
        );

        let inspected = inspect_skin_zip(&z).expect("wrapped zip inspects cleanly");
        assert_eq!(inspected.id, "test-skin");
        let rec = ingest_skin_zip(&z, &cache).expect("wrapped zip ingests cleanly");
        assert_eq!(rec.manifest.id, "test-skin");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn example_cupid_retro_tdskin_ingests_cleanly() {
        let dir = temp_dir("example_cupid_retro");
        let cache = dir.join("cache");
        let tdskin_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("examples")
            .join("skins")
            .join("cupid-retro.tdskin");
        let rec = ingest_skin_zip(&tdskin_path, &cache).expect("cupid-retro.tdskin ingests cleanly");
        assert_eq!(rec.manifest.id, "cupid-retro");
        assert_eq!(rec.manifest.base_layout, "retro-window");
        assert_eq!(rec.manifest.schemes.len(), 4);
        assert_eq!(rec.manifest.parameters.len(), 2);

        let (cupid_css, cupid_modes) = build_skin_css_with_placeholders(&rec, "cupid");
        assert_eq!(cupid_modes, vec!["dark".to_string(), "light".to_string()]);
        assert!(cupid_css.contains("#261221"));
        assert!(cupid_css.contains("#f6dc78"));

        let (amber_css, amber_modes) = build_skin_css_with_placeholders(&rec, "amber-crt");
        assert_eq!(amber_modes, vec!["dark".to_string()]);
        assert!(amber_css.contains("#ffb000"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn accepts_retro_window_base_layout_in_tdskin() {
        let dir = temp_dir("retro_window_tdskin");
        let cache = dir.join("cache");
        let z = dir.join("retro.tdskin");
        let manifest = serde_json::json!({
            "id": "custom-retro",
            "name": "Custom Retro",
            "author": "tester",
            "version": "1.0.0",
            "api_version": 1,
            "base_layout": "retro-window",
            "schemes": [{
                "id": "default",
                "name": "Default",
                "modes": ["dark"],
                "dark": {
                    "bg-canvas": "#1d2b24",
                    "bg-surface": "#f3f7ef",
                    "text-primary": "#21362b",
                    "accent": "#4d8b5b"
                }
            }]
        })
        .to_string();
        build_zip(&z, &[("manifest.json", manifest.as_bytes())]);
        let rec = ingest_skin_zip(&z, &cache).expect("retro-window tdskin ingests cleanly");
        assert_eq!(rec.manifest.base_layout, "retro-window");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn example_matcha_retro_skin_ingests_cleanly() {
        let dir = temp_dir("example_matcha_retro");
        let cache = dir.join("cache");
        let example_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("examples")
            .join("skins")
            .join("matcha-retro");
        let rec = ingest_skin_folder(&example_dir, &cache).expect("matcha-retro ingests cleanly");
        assert_eq!(rec.manifest.id, "matcha-retro");
        assert_eq!(rec.manifest.base_layout, "retro-window");
        let _ = fs::remove_dir_all(&dir);
    }
}
