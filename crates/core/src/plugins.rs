use crate::skins::validate_relative_path;
use crate::traits::CoreError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

pub const PLUGIN_API_VERSION: u32 = 1;
pub const MAX_PLUGIN_FILES: usize = 16;
pub const MAX_PLUGIN_TOTAL_BYTES: usize = 1024 * 1024;

pub const ONLINE_RADIO_PLUGIN_ID: &str = "online-radio";
pub const GOOGLE_DRIVE_PLUGIN_ID: &str = "google-drive";
pub const CD_EXPERIENCE_PLUGIN_ID: &str = "cd-experience";

pub const KNOWN_PLUGIN_MODULES: &[&str] = &[ONLINE_RADIO_PLUGIN_ID, CD_EXPERIENCE_PLUGIN_ID];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidebarItemContribution {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub section: String,
    pub shortcut_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewContribution {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsSectionContribution {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextMenuActionContribution {
    pub id: String,
    pub label: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NowPlayingBadgeContribution {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginContributions {
    #[serde(default)]
    pub sidebar_items: Vec<SidebarItemContribution>,
    #[serde(default)]
    pub views: Vec<ViewContribution>,
    #[serde(default)]
    pub settings_sections: Vec<SettingsSectionContribution>,
    #[serde(default)]
    pub context_menu_actions: Vec<ContextMenuActionContribution>,
    #[serde(default)]
    pub now_playing_badges: Vec<NowPlayingBadgeContribution>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub api_version: u32,
    pub module: String,
    #[serde(default)]
    pub default_allowed_hosts: Vec<String>,
    #[serde(default)]
    pub contributions: PluginContributions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalPluginInspection {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub module: String,
    pub sha256: String,
    pub default_allowed_hosts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledPluginRecord {
    pub manifest: PluginManifest,
    pub sha256: String,
    pub archive_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginDescriptor {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub module: String,
    pub builtin: bool,
    pub enabled: bool,
    pub default_allowed_hosts: Vec<String>,
    pub contributions: PluginContributions,
}

pub fn default_plugin_allowlists() -> HashMap<String, Vec<String>> {
    let mut map = HashMap::new();
    map.insert(
        GOOGLE_DRIVE_PLUGIN_ID.to_string(),
        vec![
            "www.googleapis.com".to_string(),
            "oauth2.googleapis.com".to_string(),
        ],
    );
    map
}

/// Returns built-in plugin descriptors. Only Google Drive is built in;
/// Online Radio and CD Shelf & Visualizer are installable `.tdplugin` packages.
pub fn builtin_plugins(enabled_map: &HashMap<String, bool>) -> Vec<PluginDescriptor> {
    vec![PluginDescriptor {
        id: GOOGLE_DRIVE_PLUGIN_ID.to_string(),
        name: "Google Drive Cloud Library".to_string(),
        version: "1.4.0".to_string(),
        author: "tonedeaf".to_string(),
        description: "Connect your personal Google Drive (read-only) to index, stream, and cache lossless music alongside local folders with zero external server.".to_string(),
        module: GOOGLE_DRIVE_PLUGIN_ID.to_string(),
        builtin: true,
        enabled: *enabled_map.get(GOOGLE_DRIVE_PLUGIN_ID).unwrap_or(&false),
        default_allowed_hosts: vec![
            "www.googleapis.com".to_string(),
            "oauth2.googleapis.com".to_string(),
        ],
        contributions: PluginContributions {
            sidebar_items: vec![SidebarItemContribution {
                id: "gdrive-nav".to_string(),
                label: "Google Drive".to_string(),
                icon: "cloud".to_string(),
                section: "gdrive".to_string(),
                shortcut_hint: Some("8".to_string()),
            }],
            views: vec![ViewContribution {
                id: "gdrive".to_string(),
                title: "Google Drive".to_string(),
            }],
            settings_sections: vec![SettingsSectionContribution {
                id: "gdrive".to_string(),
                label: "Google Drive".to_string(),
            }],
            context_menu_actions: vec![],
            now_playing_badges: vec![],
        },
    }]
}

pub fn list_all_plugins(
    installed: &[InstalledPluginRecord],
    enabled_map: &HashMap<String, bool>,
) -> Vec<PluginDescriptor> {
    let mut list = builtin_plugins(enabled_map);
    for rec in installed {
        let m = &rec.manifest;
        list.push(PluginDescriptor {
            id: m.id.clone(),
            name: m.name.clone(),
            version: m.version.clone(),
            author: m.author.clone(),
            description: m.description.clone(),
            module: m.module.clone(),
            builtin: false,
            enabled: *enabled_map.get(&m.id).unwrap_or(&true),
            default_allowed_hosts: m.default_allowed_hosts.clone(),
            contributions: m.contributions.clone(),
        });
    }
    list
}

pub fn is_valid_plugin_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 48
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

fn validate_plugin_manifest(manifest: &PluginManifest) -> Result<(), CoreError> {
    if !is_valid_plugin_id(&manifest.id) || manifest.id == GOOGLE_DRIVE_PLUGIN_ID {
        return Err(CoreError::Storage(format!(
            "invalid or reserved plugin id '{}'",
            manifest.id
        )));
    }
    if manifest.name.trim().is_empty()
        || manifest.author.trim().is_empty()
        || manifest.version.trim().is_empty()
    {
        return Err(CoreError::Storage(
            "plugin name, author, and version are required".into(),
        ));
    }
    if manifest.api_version != PLUGIN_API_VERSION {
        return Err(CoreError::Storage(format!(
            "unsupported plugin api_version {} (expected {PLUGIN_API_VERSION})",
            manifest.api_version
        )));
    }
    if !KNOWN_PLUGIN_MODULES.contains(&manifest.module.as_str()) {
        return Err(CoreError::Storage(format!(
            "unknown plugin module '{}' (not supported by this version of tonedeaf)",
            manifest.module
        )));
    }
    if manifest.default_allowed_hosts.len() > 32 {
        return Err(CoreError::Storage(
            "plugin declares too many default_allowed_hosts".into(),
        ));
    }
    for host in &manifest.default_allowed_hosts {
        let trimmed = host.trim();
        let valid_wildcard = trimmed == "*"
            || (trimmed.starts_with("*.")
                && trimmed.len() > 2
                && !trimmed[2..].contains('*')
                && trimmed[2..]
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
                && !trimmed[2..].contains(".."));
        let valid_bare = !trimmed.is_empty()
            && trimmed.len() <= 128
            && !trimmed.contains('*')
            && !trimmed.contains("..")
            && trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
        if trimmed.is_empty() || trimmed.len() > 128 || !(valid_wildcard || valid_bare) {
            return Err(CoreError::Storage(format!(
                "invalid host pattern '{host}' in plugin manifest"
            )));
        }
    }
    Ok(())
}

fn read_plugin_zip_manifest(zip_path: &Path) -> Result<(PluginManifest, String), CoreError> {
    let meta = fs::metadata(zip_path).map_err(|e| {
        CoreError::Storage(format!("failed to stat '{}': {e}", zip_path.display()))
    })?;
    if meta.len() > MAX_PLUGIN_TOTAL_BYTES as u64 {
        return Err(CoreError::Storage(format!(
            "plugin archive '{}' exceeds maximum allowed size ({MAX_PLUGIN_TOTAL_BYTES} bytes)",
            zip_path.display()
        )));
    }
    let raw_zip = fs::read(zip_path).map_err(|e| {
        CoreError::Storage(format!("failed to read '{}': {e}", zip_path.display()))
    })?;
    let mut hasher = Sha256::new();
    hasher.update(&raw_zip);
    let sha256 = format!("{:x}", hasher.finalize());

    let file = File::open(zip_path).map_err(|e| {
        CoreError::Storage(format!("failed to open '{}': {e}", zip_path.display()))
    })?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| CoreError::Storage(format!("invalid plugin archive: {e}")))?;

    if archive.len() > MAX_PLUGIN_FILES * 2 {
        return Err(CoreError::Storage(format!(
            "plugin archive exceeds maximum entry count ({MAX_PLUGIN_FILES})"
        )));
    }

    let mut entries: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut seen_lower = HashSet::new();
    let mut total_bytes: usize = 0;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| CoreError::Storage(format!("failed reading plugin zip entry: {e}")))?;

        if let Some(mode) = entry.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                return Err(CoreError::Storage(
                    "symlinks are forbidden inside .tdplugin archives".into(),
                ));
            }
        }

        let raw_name = entry.name().to_string();
        if raw_name.ends_with('/') {
            continue;
        }
        let rel = validate_relative_path(&raw_name)?;
        let lower = rel.to_ascii_lowercase();
        if !seen_lower.insert(lower) {
            return Err(CoreError::Storage(format!(
                "case-colliding path in plugin archive: '{rel}'"
            )));
        }
        if entries.len() >= MAX_PLUGIN_FILES {
            return Err(CoreError::Storage(format!(
                "plugin archive exceeds maximum file count ({MAX_PLUGIN_FILES})"
            )));
        }

        let remaining = MAX_PLUGIN_TOTAL_BYTES.saturating_sub(total_bytes);
        let mut buf = Vec::new();
        entry
            .by_ref()
            .take((remaining + 1) as u64)
            .read_to_end(&mut buf)
            .map_err(|e| CoreError::Storage(format!("failed reading '{rel}': {e}")))?;
        if buf.len() > remaining {
            return Err(CoreError::Storage(format!(
                "plugin archive exceeds maximum uncompressed size ({MAX_PLUGIN_TOTAL_BYTES} bytes)"
            )));
        }
        total_bytes += buf.len();
        entries.insert(rel, buf);
    }

    // Locate plugin.json at root or inside a single top-level wrapper directory.
    let manifest_bytes = if let Some(b) = entries.get("plugin.json") {
        b
    } else {
        let mut wrapper_matches = entries
            .iter()
            .filter(|(k, _)| {
                let parts: Vec<&str> = k.split('/').collect();
                parts.len() == 2 && parts[1] == "plugin.json"
            });
        let Some((manifest_key, b)) = wrapper_matches.next() else {
            return Err(CoreError::Storage("missing plugin.json in plugin".into()));
        };
        if wrapper_matches.next().is_some() {
            return Err(CoreError::Storage(
                "multiple plugin.json files found in plugin archive".into(),
            ));
        }
        let prefix = manifest_key
            .split('/')
            .next()
            .unwrap_or_default();
        if entries.keys().any(|k| !k.starts_with(&format!("{prefix}/"))) {
            return Err(CoreError::Storage(
                "plugin.json must be at archive root or inside a single wrapper folder".into(),
            ));
        }
        b
    };

    let manifest: PluginManifest = serde_json::from_slice(manifest_bytes)
        .map_err(|e| CoreError::Storage(format!("invalid plugin.json: {e}")))?;
    validate_plugin_manifest(&manifest)?;
    Ok((manifest, sha256))
}

pub fn inspect_plugin_zip(zip_path: &Path) -> Result<LocalPluginInspection, CoreError> {
    let (manifest, sha256) = read_plugin_zip_manifest(zip_path)?;
    Ok(LocalPluginInspection {
        id: manifest.id,
        name: manifest.name,
        author: manifest.author,
        version: manifest.version,
        description: manifest.description,
        module: manifest.module,
        sha256,
        default_allowed_hosts: manifest.default_allowed_hosts,
    })
}

pub fn ingest_plugin_zip(zip_path: &Path) -> Result<InstalledPluginRecord, CoreError> {
    let (manifest, sha256) = read_plugin_zip_manifest(zip_path)?;
    Ok(InstalledPluginRecord {
        manifest,
        sha256,
        archive_path: zip_path.to_path_buf(),
    })
}

pub fn load_installed_plugins(plugins_dir: &Path) -> (Vec<InstalledPluginRecord>, Vec<String>) {
    let mut records = Vec::new();
    let mut errors = Vec::new();
    if !plugins_dir.is_dir() {
        return (records, errors);
    }
    let Ok(rd) = fs::read_dir(plugins_dir) else {
        return (records, errors);
    };
    let mut seen_ids = HashSet::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_plugin = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("tdplugin") || e.eq_ignore_ascii_case("zip"))
            .unwrap_or(false);
        if !is_plugin {
            continue;
        }
        match ingest_plugin_zip(&path) {
            Ok(rec) => {
                if seen_ids.insert(rec.manifest.id.clone()) {
                    records.push(rec);
                } else {
                    errors.push(format!(
                        "{}: duplicate plugin id '{}'",
                        path.display(),
                        rec.manifest.id
                    ));
                }
            }
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    records.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
    (records, errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "tonedeaf_plugin_test_{}_{}",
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
    fn builtin_plugins_only_includes_google_drive() {
        let list = builtin_plugins(&HashMap::new());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, GOOGLE_DRIVE_PLUGIN_ID);
        assert!(list[0].builtin);
    }

    #[test]
    fn example_plugins_ingest_cleanly_and_merge_with_builtin() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("examples")
            .join("plugins");
        let radio = ingest_plugin_zip(&root.join("online-radio.tdplugin"))
            .expect("online-radio.tdplugin ingests cleanly");
        assert_eq!(radio.manifest.id, "online-radio");
        assert_eq!(radio.manifest.module, "online-radio");
        assert_eq!(radio.manifest.contributions.sidebar_items.len(), 1);

        let cd = ingest_plugin_zip(&root.join("cd-experience.tdplugin"))
            .expect("cd-experience.tdplugin ingests cleanly");
        assert_eq!(cd.manifest.id, "cd-experience");
        assert_eq!(cd.manifest.module, "cd-experience");

        let all = list_all_plugins(&[radio, cd], &HashMap::new());
        assert_eq!(all.len(), 3);
        assert!(all.iter().any(|p| p.id == GOOGLE_DRIVE_PLUGIN_ID && p.builtin));
        assert!(all.iter().any(|p| p.id == ONLINE_RADIO_PLUGIN_ID && !p.builtin && p.enabled));
        assert!(all.iter().any(|p| p.id == CD_EXPERIENCE_PLUGIN_ID && !p.builtin && p.enabled));
    }

    #[test]
    fn rejects_unknown_module_reserved_id_and_zip_slip() {
        let dir = temp_dir("invalid");

        let unknown_mod = dir.join("bad-mod.tdplugin");
        let m1 = serde_json::json!({
            "id": "bad-mod",
            "name": "Bad Mod",
            "author": "tester",
            "version": "1.0.0",
            "description": "bad module",
            "api_version": 1,
            "module": "evil-runtime"
        });
        build_zip(&unknown_mod, &[("plugin.json", m1.to_string().as_bytes())]);
        assert!(inspect_plugin_zip(&unknown_mod).is_err());

        let reserved = dir.join("gdrive.tdplugin");
        let m2 = serde_json::json!({
            "id": "google-drive",
            "name": "Fake GDrive",
            "author": "tester",
            "version": "1.0.0",
            "description": "reserved id",
            "api_version": 1,
            "module": "online-radio"
        });
        build_zip(&reserved, &[("plugin.json", m2.to_string().as_bytes())]);
        assert!(inspect_plugin_zip(&reserved).is_err());

        let slip = dir.join("slip.tdplugin");
        let m3 = serde_json::json!({
            "id": "slip-plugin",
            "name": "Slip",
            "author": "tester",
            "version": "1.0.0",
            "description": "zip slip",
            "api_version": 1,
            "module": "cd-experience"
        });
        build_zip(
            &slip,
            &[
                ("plugin.json", m3.to_string().as_bytes()),
                ("../escape.txt", b"nope"),
            ],
        );
        assert!(inspect_plugin_zip(&slip).is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
