use crate::traits::CoreError;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_ENTRIES: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkLogEntry {
    pub id: u64,
    pub timestamp: i64,
    pub host: String,
    pub purpose: String,
    pub bytes: u64,
    pub blocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkSettingsSnapshot {
    pub offline_mode: bool,
    pub plugin_allowlists: HashMap<String, Vec<String>>,
}

/// Extracts ONLY the hostname from a URL, stripping credentials, ports, paths, query strings,
/// and auth tokens so the Network Activity Log never retains sensitive URL components.
pub fn extract_safe_host(url: &str) -> String {
    let trimmed = url.trim();
    let without_scheme = trimmed
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);
    let host = if host_port.starts_with('[') {
        host_port
            .split_once(']')
            .map(|(h, _)| h.trim_start_matches('['))
            .unwrap_or(host_port)
    } else {
        host_port.split(':').next().unwrap_or(host_port)
    };
    let clean = host.trim().to_ascii_lowercase();
    if clean.is_empty() {
        "unknown".to_string()
    } else {
        clean
    }
}

pub fn host_matches_pattern(host: &str, pattern: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    let p = pattern.trim().to_ascii_lowercase();
    if p.is_empty() {
        return false;
    }
    if p == "*" {
        return true;
    }
    if let Some(suffix) = p.strip_prefix("*.") {
        return h == suffix || h.ends_with(&format!(".{suffix}"));
    }
    h == p
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub struct NetworkGovernor {
    offline_mode: AtomicBool,
    next_id: AtomicU64,
    allowlists: Mutex<HashMap<String, Vec<String>>>,
    log: Mutex<VecDeque<NetworkLogEntry>>,
}

impl NetworkGovernor {
    pub fn new(offline_mode: bool, allowlists: HashMap<String, Vec<String>>) -> Self {
        Self {
            offline_mode: AtomicBool::new(offline_mode),
            next_id: AtomicU64::new(1),
            allowlists: Mutex::new(allowlists),
            log: Mutex::new(VecDeque::with_capacity(MAX_LOG_ENTRIES)),
        }
    }

    pub fn is_offline(&self) -> bool {
        self.offline_mode.load(Ordering::Acquire)
    }

    pub fn set_offline(&self, offline: bool) {
        self.offline_mode.store(offline, Ordering::Release);
    }

    pub fn set_plugin_allowlist(&self, plugin_id: &str, hosts: Vec<String>) {
        if let Ok(mut map) = self.allowlists.lock() {
            let clean: Vec<String> = hosts
                .into_iter()
                .map(|h| h.trim().to_ascii_lowercase())
                .filter(|h| !h.is_empty())
                .collect();
            map.insert(plugin_id.to_string(), clean);
        }
    }

    pub fn snapshot(&self) -> NetworkSettingsSnapshot {
        let plugin_allowlists = self
            .allowlists
            .lock()
            .map(|m| m.clone())
            .unwrap_or_default();
        NetworkSettingsSnapshot {
            offline_mode: self.is_offline(),
            plugin_allowlists,
        }
    }

    /// Checks Offline Mode and (when `plugin_id` is Some) the per-plugin host allowlist.
    /// Logs blocked attempts (host + purpose only) and returns the sanitized hostname if allowed.
    pub fn authorize_url(
        &self,
        plugin_id: Option<&str>,
        url: &str,
        purpose: &str,
    ) -> Result<String, CoreError> {
        let host = extract_safe_host(url);
        if self.is_offline() {
            self.push_entry(host.clone(), purpose.to_string(), 0, true);
            return Err(CoreError::Storage(
                "Offline Mode is enabled. Disable Offline Mode in Settings -> Network to allow network requests."
                    .into(),
            ));
        }

        if let Some(pid) = plugin_id {
            let allowed = self
                .allowlists
                .lock()
                .ok()
                .and_then(|m| m.get(pid).cloned())
                .unwrap_or_default();
            if !allowed.iter().any(|pat| host_matches_pattern(&host, pat)) {
                self.push_entry(host.clone(), purpose.to_string(), 0, true);
                return Err(CoreError::Storage(format!(
                    "Host '{host}' is blocked by plugin '{pid}' allowlist in Settings -> Network."
                )));
            }
        }

        Ok(host)
    }

    pub fn record_transfer(&self, host: &str, purpose: &str, bytes: u64) {
        let safe_host = extract_safe_host(host);
        self.push_entry(safe_host, purpose.to_string(), bytes, false);
    }

    pub fn list_log(&self) -> Vec<NetworkLogEntry> {
        self.log
            .lock()
            .map(|q| q.iter().rev().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear_log(&self) {
        if let Ok(mut q) = self.log.lock() {
            q.clear();
        }
    }

    fn push_entry(&self, host: String, purpose: String, bytes: u64, blocked: bool) {
        let id = self.next_id.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut q) = self.log.lock() {
            if q.len() >= MAX_LOG_ENTRIES {
                q.pop_front();
            }
            q.push_back(NetworkLogEntry {
                id,
                timestamp: now_unix_secs(),
                host,
                purpose,
                bytes,
                blocked,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_safe_host_strips_credentials_query_and_tokens() {
        assert_eq!(
            extract_safe_host("https://user:secret@stream.example.org:8443/live.mp3?token=abc123#frag"),
            "stream.example.org"
        );
        assert_eq!(
            extract_safe_host("http://DE1.API.RADIO-BROWSER.INFO/json/stations/search?name=jazz"),
            "de1.api.radio-browser.info"
        );
    }

    #[test]
    fn governor_enforces_offline_mode_and_allowlists_without_logging_urls() {
        let mut allowlists = HashMap::new();
        allowlists.insert(
            "online-radio".into(),
            vec!["*.api.radio-browser.info".into()],
        );
        let gov = NetworkGovernor::new(false, allowlists);

        let host = gov
            .authorize_url(
                Some("online-radio"),
                "https://de1.api.radio-browser.info/json/url/abc?secret=1",
                "radio search",
            )
            .expect("allowed host");
        assert_eq!(host, "de1.api.radio-browser.info");
        gov.record_transfer(&host, "radio search", 1024);

        assert!(gov
            .authorize_url(
                Some("online-radio"),
                "https://evil.example.com/stream?auth=tok",
                "radio stream",
            )
            .is_err());

        gov.set_offline(true);
        assert!(gov
            .authorize_url(None, "https://lrclib.net/api/get?track=foo", "lyrics lookup")
            .is_err());

        let log = gov.list_log();
        assert_eq!(log.len(), 3);
        for entry in &log {
            assert!(!entry.host.contains('/'));
            assert!(!entry.host.contains('?'));
            assert!(!entry.host.contains("secret"));
            assert!(!entry.host.contains("auth"));
        }
    }
}
