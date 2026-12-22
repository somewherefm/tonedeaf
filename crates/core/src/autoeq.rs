use crate::network::NetworkGovernor;
use crate::traits::{CoreError, EqChannel, EqFilterType, ParametricBand, MAX_PARAMETRIC_BANDS};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const AUTOEQ_INDEX_URL: &str =
    "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results/INDEX.md";
pub const AUTOEQ_RESULTS_BASE_URL: &str =
    "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results";
pub const MAX_AUTOEQ_INDEX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_AUTOEQ_PROFILE_BYTES: usize = 256 * 1024;
const INDEX_MAX_AGE_SECS: i64 = 7 * 24 * 60 * 60;
const AUTOEQ_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const AUTOEQ_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AutoEqIndexEntry {
    pub name: String,
    pub source: String,
    pub rig: String,
    pub form_factor: String,
    pub rel_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoEqIndexCacheFile {
    pub etag: Option<String>,
    pub last_fetched_unix: i64,
    pub entries: Vec<AutoEqIndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoEqSearchResponse {
    pub entries: Vec<AutoEqIndexEntry>,
    pub total_indexed: usize,
    pub from_cache: bool,
    pub stale_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedAutoEqProfile {
    pub name: String,
    pub preamp_db: f32,
    pub bands: Vec<ParametricBand>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoEqPresetDescriptor {
    pub id: String,
    pub name: String,
    pub category: String,
    pub target: String,
    pub preamp_db: f32,
    pub bands: Vec<ParametricBand>,
}

fn band(filter_type: EqFilterType, freq_hz: f32, gain_db: f32, q: f32) -> ParametricBand {
    ParametricBand {
        enabled: true,
        filter_type,
        freq_hz,
        gain_db,
        q,
        channel: EqChannel::Stereo,
    }
}

pub fn default_parametric_bands() -> Vec<ParametricBand> {
    vec![
        band(EqFilterType::Peaking, 60.0, 0.0, 1.0),
        band(EqFilterType::Peaking, 250.0, 0.0, 1.0),
        band(EqFilterType::Peaking, 1000.0, 0.0, 1.0),
        band(EqFilterType::Peaking, 4000.0, 0.0, 1.0),
        band(EqFilterType::Peaking, 12000.0, 0.0, 1.0),
    ]
}

fn parse_filter_type(token: &str) -> Option<EqFilterType> {
    match token.to_ascii_uppercase().as_str() {
        "PK" | "PEQ" => Some(EqFilterType::Peaking),
        "LSC" | "LS" | "LSQ" => Some(EqFilterType::LowShelf),
        "HSC" | "HS" | "HSQ" => Some(EqFilterType::HighShelf),
        "LP" | "LPQ" => Some(EqFilterType::LowPass),
        "HP" | "HPQ" => Some(EqFilterType::HighPass),
        "BP" => Some(EqFilterType::BandPass),
        _ => None,
    }
}

fn filter_type_token(ft: EqFilterType) -> &'static str {
    match ft {
        EqFilterType::Peaking => "PK",
        EqFilterType::LowShelf => "LSC",
        EqFilterType::HighShelf => "HSC",
        EqFilterType::LowPass => "LP",
        EqFilterType::HighPass => "HP",
        EqFilterType::BandPass => "BP",
    }
}

/// Parses Equalizer APO / AutoEq / squig.link `.txt` parametric EQ files.
pub fn parse_autoeq_text(raw: &str, fallback_name: &str) -> Result<ParsedAutoEqProfile, CoreError> {
    let mut preamp_db = 0.0f32;
    let mut bands = Vec::new();
    let mut warnings = Vec::new();
    let mut name = fallback_name.trim().to_string();

    let raw = raw.trim_start_matches('\u{feff}');
    for (line_idx, raw_line) in raw.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            let trimmed_comment = comment.trim();
            if name.is_empty() && !trimmed_comment.is_empty() {
                name = trimmed_comment.chars().take(64).collect();
            }
            continue;
        }

        let lower = line.to_ascii_lowercase();
        if lower.starts_with("preamp:") {
            if let Some(rest) = line.split_once(':').map(|(_, r)| r) {
                let raw_tok = rest.split_whitespace().next().unwrap_or("");
                let num_tok = if raw_tok.len() >= 2
                    && raw_tok[raw_tok.len() - 2..].eq_ignore_ascii_case("db")
                {
                    &raw_tok[..raw_tok.len() - 2]
                } else {
                    raw_tok
                };
                if let Ok(val) = num_tok.parse::<f32>() {
                    if val.is_finite() {
                        preamp_db = val.clamp(-24.0, 12.0);
                    }
                } else {
                    warnings.push(format!("Line {}: could not parse Preamp value.", line_idx + 1));
                }
            }
            continue;
        }

        if !lower.starts_with("filter") {
            continue;
        }
        let Some((_, after_colon)) = line.split_once(':') else {
            warnings.push(format!("Line {}: missing ':' in filter definition.", line_idx + 1));
            continue;
        };
        let tokens: Vec<&str> = after_colon.split_whitespace().collect();
        if tokens.len() < 4 {
            warnings.push(format!("Line {}: incomplete filter definition.", line_idx + 1));
            continue;
        }

        let enabled = match tokens[0].to_ascii_uppercase().as_str() {
            "ON" => true,
            "OFF" => false,
            _ => {
                warnings.push(format!(
                    "Line {}: expected ON or OFF, got '{}'.",
                    line_idx + 1,
                    tokens[0]
                ));
                continue;
            }
        };

        let Some(filter_type) = parse_filter_type(tokens[1]) else {
            warnings.push(format!(
                "Line {}: unsupported filter type '{}'.",
                line_idx + 1,
                tokens[1]
            ));
            continue;
        };

        let mut freq_hz: Option<f32> = None;
        let mut gain_db = 0.0f32;
        let mut q = 0.707f32;

        let mut i = 2usize;
        while i + 1 < tokens.len() {
            match tokens[i].to_ascii_lowercase().as_str() {
                "fc" => {
                    if let Ok(v) = tokens[i + 1].parse::<f32>() {
                        if v.is_finite() {
                            freq_hz = Some(v.clamp(10.0, 22_000.0));
                        }
                    }
                    i += 2;
                }
                "gain" => {
                    if let Ok(v) = tokens[i + 1].parse::<f32>() {
                        if v.is_finite() {
                            gain_db = v.clamp(-24.0, 24.0);
                        }
                    }
                    i += 2;
                }
                "q" => {
                    if let Ok(v) = tokens[i + 1].parse::<f32>() {
                        if v.is_finite() {
                            q = v.clamp(0.1, 18.0);
                        }
                    }
                    i += 2;
                }
                _ => {
                    i += 1;
                }
            }
        }

        let Some(fc) = freq_hz else {
            warnings.push(format!("Line {}: missing Fc frequency.", line_idx + 1));
            continue;
        };

        if bands.len() >= MAX_PARAMETRIC_BANDS {
            warnings.push(format!(
                "Profile has more than {MAX_PARAMETRIC_BANDS} filters; extra bands were truncated."
            ));
            break;
        }

        bands.push(ParametricBand {
            enabled,
            filter_type,
            freq_hz: fc,
            gain_db,
            q,
            channel: EqChannel::Stereo,
        });
    }

    if bands.is_empty() {
        return Err(CoreError::Storage(
            "No valid AutoEq filters found. Expected lines like 'Filter 1: ON PK Fc 100 Hz Gain 2.0 dB Q 1.4'."
                .into(),
        ));
    }

    if name.is_empty() {
        name = "Imported AutoEq".to_string();
    }

    Ok(ParsedAutoEqProfile {
        name,
        preamp_db,
        bands,
        warnings,
    })
}

/// Formats a parametric EQ profile in standard Equalizer APO / AutoEq `.txt` format.
pub fn format_autoeq_text(name: &str, preamp_db: f32, bands: &[ParametricBand]) -> String {
    let mut out = String::new();
    let trimmed = name.trim();
    if !trimmed.is_empty() {
        out.push_str(&format!("# {trimmed}\n"));
    }
    out.push_str(&format!("Preamp: {preamp_db:.1} dB\n"));
    for (idx, b) in bands.iter().enumerate() {
        let state = if b.enabled { "ON" } else { "OFF" };
        let ft = filter_type_token(b.filter_type);
        match b.filter_type {
            EqFilterType::LowPass | EqFilterType::HighPass | EqFilterType::BandPass => {
                out.push_str(&format!(
                    "Filter {}: {state} {ft} Fc {:.1} Hz Q {:.2}\n",
                    idx + 1,
                    b.freq_hz,
                    b.q
                ));
            }
            _ => {
                out.push_str(&format!(
                    "Filter {}: {state} {ft} Fc {:.1} Hz Gain {:.1} dB Q {:.2}\n",
                    idx + 1,
                    b.freq_hz,
                    b.gain_db,
                    b.q
                ));
            }
        }
    }
    out
}

/// Curated starter IEM & headphone AutoEq-style target profiles.
pub fn builtin_autoeq_presets() -> Vec<AutoEqPresetDescriptor> {
    vec![
        AutoEqPresetDescriptor {
            id: "harman-ie-2019-shelf".into(),
            name: "Harman IE 2019 Bass Shelf".into(),
            category: "Target Curve".into(),
            target: "Harman IE 2019".into(),
            preamp_db: -4.5,
            bands: vec![
                band(EqFilterType::LowShelf, 105.0, 4.5, 0.70),
                band(EqFilterType::Peaking, 220.0, -1.5, 1.20),
                band(EqFilterType::Peaking, 1400.0, 1.0, 1.40),
                band(EqFilterType::Peaking, 3100.0, 2.2, 2.00),
                band(EqFilterType::HighShelf, 9000.0, -1.0, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "ief-neutral-sub".into(),
            name: "IEF Neutral + Sub-Bass".into(),
            category: "Target Curve".into(),
            target: "IEF Neutral 2023".into(),
            preamp_db: -4.0,
            bands: vec![
                band(EqFilterType::LowShelf, 80.0, 4.0, 0.71),
                band(EqFilterType::Peaking, 300.0, -0.8, 1.00),
                band(EqFilterType::Peaking, 2800.0, 1.2, 1.80),
                band(EqFilterType::Peaking, 6000.0, -1.0, 3.00),
                band(EqFilterType::HighShelf, 12000.0, 1.0, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "moondrop-chu-ii".into(),
            name: "Moondrop Chu II (Harman IE)".into(),
            category: "IEM".into(),
            target: "Harman IE 2019".into(),
            preamp_db: -3.8,
            bands: vec![
                band(EqFilterType::LowShelf, 105.0, 3.5, 0.70),
                band(EqFilterType::Peaking, 180.0, -2.0, 1.10),
                band(EqFilterType::Peaking, 1100.0, 0.8, 1.50),
                band(EqFilterType::Peaking, 3000.0, 1.5, 2.00),
                band(EqFilterType::Peaking, 5800.0, -2.2, 3.50),
                band(EqFilterType::HighShelf, 10000.0, 1.8, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "truthear-zero-red".into(),
            name: "Truthear x Crinacle ZERO:RED (IEF)".into(),
            category: "IEM".into(),
            target: "IEF Neutral 2023".into(),
            preamp_db: -3.2,
            bands: vec![
                band(EqFilterType::LowShelf, 90.0, 2.8, 0.71),
                band(EqFilterType::Peaking, 200.0, -1.2, 1.00),
                band(EqFilterType::Peaking, 2600.0, 1.4, 1.80),
                band(EqFilterType::Peaking, 4800.0, -1.2, 2.80),
                band(EqFilterType::Peaking, 8000.0, -1.8, 4.00),
                band(EqFilterType::HighShelf, 11500.0, 2.0, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "7hz-salnotes-zero".into(),
            name: "7Hz Salnotes Zero (Harman IE)".into(),
            category: "IEM".into(),
            target: "Harman IE 2019".into(),
            preamp_db: -5.0,
            bands: vec![
                band(EqFilterType::LowShelf, 105.0, 5.0, 0.70),
                band(EqFilterType::Peaking, 240.0, -1.2, 1.20),
                band(EqFilterType::Peaking, 2900.0, 1.0, 2.20),
                band(EqFilterType::Peaking, 5500.0, -2.5, 4.00),
                band(EqFilterType::Peaking, 7800.0, -1.6, 3.80),
                band(EqFilterType::HighShelf, 12000.0, 1.5, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "moondrop-blessing-3".into(),
            name: "Moondrop Blessing 3 (Harman IE)".into(),
            category: "IEM".into(),
            target: "Harman IE 2019".into(),
            preamp_db: -4.2,
            bands: vec![
                band(EqFilterType::LowShelf, 105.0, 4.2, 0.70),
                band(EqFilterType::Peaking, 260.0, -0.8, 1.40),
                band(EqFilterType::Peaking, 1900.0, -0.9, 1.80),
                band(EqFilterType::Peaking, 3600.0, 1.2, 2.10),
                band(EqFilterType::Peaking, 6200.0, -1.4, 3.60),
                band(EqFilterType::HighShelf, 10500.0, -0.8, 0.71),
            ],
        },
        AutoEqPresetDescriptor {
            id: "sennheiser-hd600".into(),
            name: "Sennheiser HD 600 (Harman OE)".into(),
            category: "Over-Ear".into(),
            target: "Harman OE 2018".into(),
            preamp_db: -6.0,
            bands: vec![
                band(EqFilterType::LowShelf, 105.0, 5.8, 0.70),
                band(EqFilterType::Peaking, 175.0, -1.4, 1.00),
                band(EqFilterType::Peaking, 1500.0, 0.8, 1.60),
                band(EqFilterType::Peaking, 3200.0, -2.0, 2.40),
                band(EqFilterType::HighShelf, 10000.0, 1.8, 0.71),
            ],
        },
    ]
}

/// Parses `jaakkopasanen/AutoEq` `results/INDEX.md` into structured entries,
/// handling headphone names that contain parentheses (e.g. `(ANC Off)`, `(2021)`).
pub fn parse_autoeq_index_markdown(md: &str) -> Vec<AutoEqIndexEntry> {
    let mut out = Vec::new();
    for raw_line in md.lines() {
        let line = raw_line.trim();
        let Some(after_bullet) = line.strip_prefix("- [") else {
            continue;
        };
        let Some((name_raw, rest)) = after_bullet.split_once("](") else {
            continue;
        };
        let (path_raw, rig_raw) = if let Some((p, r)) = rest.split_once(") by ") {
            (p, r.trim())
        } else if let Some(idx) = rest.find(')') {
            let mut depth = 0i32;
            let mut close_idx = idx;
            for (bi, ch) in rest.char_indices() {
                if ch == '(' {
                    depth += 1;
                } else if ch == ')' {
                    if depth == 0 {
                        close_idx = bi;
                        break;
                    }
                    depth -= 1;
                }
            }
            (&rest[..close_idx], rest[close_idx + 1..].trim())
        } else {
            continue;
        };

        let rel_path = path_raw.trim().trim_start_matches("./").trim_start_matches('/');
        if rel_path.is_empty() || rel_path.contains("..") || rel_path.contains('\\') {
            continue;
        }
        let mut segs = rel_path.split('/');
        let source = segs.next().unwrap_or("AutoEq").replace("%20", " ");
        let form_seg = segs.next().unwrap_or("").to_ascii_lowercase();
        let form_factor = if form_seg.contains("in-ear") {
            "In-Ear"
        } else if form_seg.contains("over-ear") {
            "Over-Ear"
        } else if form_seg.contains("earbud") {
            "Earbud"
        } else {
            "Headphone"
        };

        out.push(AutoEqIndexEntry {
            name: name_raw.trim().to_string(),
            source,
            rig: rig_raw.to_string(),
            form_factor: form_factor.to_string(),
            rel_path: rel_path.to_string(),
        });
    }
    out
}

pub fn autoeq_profile_url(rel_path: &str, base_url: &str) -> Result<String, CoreError> {
    let cleaned = rel_path.trim().trim_start_matches("./").trim_start_matches('/');
    let lower = cleaned.to_ascii_lowercase();
    if cleaned.is_empty()
        || cleaned.contains("..")
        || cleaned.contains('\\')
        || cleaned.contains('?')
        || cleaned.contains('#')
        || cleaned.contains('@')
        || lower.contains("%2e%2e")
        || lower.contains("%2f")
        || lower.contains("%5c")
        || cleaned.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return Err(CoreError::Storage(format!(
            "Invalid AutoEq profile path '{rel_path}'."
        )));
    }
    let last_seg = cleaned
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| CoreError::Storage("AutoEq profile path is missing model name.".into()))?;
    Ok(format!(
        "{}/{cleaned}/{last_seg}%20ParametricEQ.txt",
        base_url.trim_end_matches('/')
    ))
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn index_cache_path(cache_dir: &Path) -> PathBuf {
    cache_dir.join("index.json")
}

fn read_index_cache(cache_dir: &Path) -> Option<AutoEqIndexCacheFile> {
    let bytes = fs::read(index_cache_path(cache_dir)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_index_cache_atomic(
    cache_dir: &Path,
    cache: &AutoEqIndexCacheFile,
) -> Result<(), CoreError> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| CoreError::Storage(format!("Failed creating AutoEq cache dir: {e}")))?;
    let target = index_cache_path(cache_dir);
    let tmp = cache_dir.join("index.json.tmp");
    let data = serde_json::to_vec(cache)
        .map_err(|e| CoreError::Storage(format!("Failed serializing AutoEq index cache: {e}")))?;
    fs::write(&tmp, data)
        .map_err(|e| CoreError::Storage(format!("Failed writing AutoEq index cache: {e}")))?;
    fs::rename(&tmp, &target)
        .map_err(|e| CoreError::Storage(format!("Failed committing AutoEq index cache: {e}")))?;
    Ok(())
}

fn build_autoeq_client(allow_loopback: bool) -> Result<reqwest::blocking::Client, CoreError> {
    let policy = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.error("too many redirects");
        }
        if crate::marketplace::validate_https_url(attempt.url().as_str(), allow_loopback).is_err() {
            return attempt.error("redirect blocked: target must use HTTPS");
        }
        attempt.follow()
    });
    reqwest::blocking::Client::builder()
        .redirect(policy)
        .connect_timeout(AUTOEQ_CONNECT_TIMEOUT)
        .timeout(AUTOEQ_REQUEST_TIMEOUT)
        .user_agent(format!("tonedeaf/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| CoreError::Storage(format!("Failed building AutoEq HTTP client: {e}")))
}

fn read_bounded(
    mut resp: reqwest::blocking::Response,
    max_bytes: usize,
) -> Result<Vec<u8>, CoreError> {
    let mut buf = Vec::new();
    resp.by_ref()
        .take((max_bytes + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| CoreError::Storage(format!("Failed reading AutoEq response: {e}")))?;
    if buf.len() > max_bytes {
        return Err(CoreError::Storage(format!(
            "AutoEq response exceeded max size ({max_bytes} bytes)."
        )));
    }
    Ok(buf)
}

fn filter_and_rank_entries(
    entries: &[AutoEqIndexEntry],
    query: &str,
    limit: usize,
) -> Vec<AutoEqIndexEntry> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.is_empty() {
        return entries.iter().take(limit).cloned().collect();
    }

    let joined_query = tokens.join(" ");
    let mut scored: Vec<(u8, &AutoEqIndexEntry)> = Vec::new();
    for entry in entries {
        let name_lc = entry.name.to_ascii_lowercase();
        let hay = format!(
            "{name_lc} {} {} {}",
            entry.source.to_ascii_lowercase(),
            entry.form_factor.to_ascii_lowercase(),
            entry.rig.to_ascii_lowercase()
        );
        if !tokens.iter().all(|t| hay.contains(t)) {
            continue;
        }
        let rank = if name_lc == joined_query {
            0
        } else if name_lc.starts_with(&joined_query) {
            1
        } else if name_lc.contains(&joined_query) {
            2
        } else {
            3
        };
        scored.push((rank, entry));
    }
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().take(limit).map(|(_, e)| e.clone()).collect()
}

pub fn sync_and_search_autoeq_index(
    governor: &NetworkGovernor,
    cache_dir: &Path,
    query: &str,
    limit: usize,
    force_refresh: bool,
    index_url_override: Option<&str>,
    allow_loopback: bool,
) -> Result<AutoEqSearchResponse, CoreError> {
    let url = index_url_override.unwrap_or(AUTOEQ_INDEX_URL);
    let cached = read_index_cache(cache_dir);
    let now = now_unix_secs();
    let max_results = if limit == 0 { 40 } else { limit.min(200) };

    if let Some(ref c) = cached {
        let fresh = (now - c.last_fetched_unix) < INDEX_MAX_AGE_SECS;
        if (!force_refresh && fresh) || governor.is_offline() {
            return Ok(AutoEqSearchResponse {
                entries: filter_and_rank_entries(&c.entries, query, max_results),
                total_indexed: c.entries.len(),
                from_cache: true,
                stale_warning: if governor.is_offline() {
                    Some("Offline Mode is enabled — searching cached AutoEq database.".into())
                } else {
                    None
                },
            });
        }
    }

    let fallback = |warning: String| -> Result<AutoEqSearchResponse, CoreError> {
        if let Some(ref c) = cached {
            Ok(AutoEqSearchResponse {
                entries: filter_and_rank_entries(&c.entries, query, max_results),
                total_indexed: c.entries.len(),
                from_cache: true,
                stale_warning: Some(warning),
            })
        } else {
            Err(CoreError::Storage(warning))
        }
    };

    let host = match governor.authorize_url(None, url, "autoeq catalog") {
        Ok(h) => h,
        Err(e) => return fallback(e.to_string()),
    };
    if let Err(e) = crate::marketplace::validate_https_url(url, allow_loopback) {
        return fallback(e.to_string());
    }
    let client = match build_autoeq_client(allow_loopback) {
        Ok(c) => c,
        Err(e) => return fallback(e.to_string()),
    };
    let mut req = client.get(url);
    if let Some(ref c) = cached {
        if let Some(ref etag) = c.etag {
            req = req.header("If-None-Match", etag);
        }
    }

    let resp = match req.send() {
        Ok(r) => r,
        Err(e) => return fallback(format!("Could not fetch AutoEq index ({e}).")),
    };
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_MODIFIED {
        governor.record_transfer(&host, "autoeq catalog", 0);
        if let Some(mut c) = cached {
            c.last_fetched_unix = now;
            let _ = write_index_cache_atomic(cache_dir, &c);
            return Ok(AutoEqSearchResponse {
                entries: filter_and_rank_entries(&c.entries, query, max_results),
                total_indexed: c.entries.len(),
                from_cache: true,
                stale_warning: None,
            });
        }
        return Err(CoreError::Storage(
            "AutoEq returned 304 Not Modified without a local cache.".into(),
        ));
    }
    if !status.is_success() {
        governor.record_transfer(&host, "autoeq catalog", 0);
        return fallback(format!("AutoEq catalog returned HTTP {status}."));
    }

    let etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let bytes = match read_bounded(resp, MAX_AUTOEQ_INDEX_BYTES) {
        Ok(b) => b,
        Err(e) => return fallback(e.to_string()),
    };
    governor.record_transfer(&host, "autoeq catalog", bytes.len() as u64);

    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return fallback("AutoEq index was not valid UTF-8.".into()),
    };
    let entries = parse_autoeq_index_markdown(&text);
    if entries.is_empty() {
        return fallback("AutoEq index parsed with 0 entries.".into());
    }

    let updated = AutoEqIndexCacheFile {
        etag,
        last_fetched_unix: now,
        entries,
    };
    let _ = write_index_cache_atomic(cache_dir, &updated);

    Ok(AutoEqSearchResponse {
        entries: filter_and_rank_entries(&updated.entries, query, max_results),
        total_indexed: updated.entries.len(),
        from_cache: false,
        stale_warning: None,
    })
}

fn profile_cache_path(cache_dir: &Path, rel_path: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(rel_path.as_bytes());
    let hex = format!("{:x}", hasher.finalize());
    cache_dir.join("profiles").join(format!("{}.txt", &hex[..16]))
}

pub fn fetch_autoeq_profile(
    governor: &NetworkGovernor,
    cache_dir: &Path,
    entry: &AutoEqIndexEntry,
    results_base_override: Option<&str>,
    allow_loopback: bool,
) -> Result<ParsedAutoEqProfile, CoreError> {
    let fallback_name = format!("{} ({})", entry.name, entry.source);
    let cached_path = profile_cache_path(cache_dir, &entry.rel_path);
    if cached_path.exists() {
        if let Ok(text) = fs::read_to_string(&cached_path) {
            if let Ok(parsed) = parse_autoeq_text(&text, &fallback_name) {
                return Ok(parsed);
            }
        }
    }

    let url = autoeq_profile_url(
        &entry.rel_path,
        results_base_override.unwrap_or(AUTOEQ_RESULTS_BASE_URL),
    )?;
    crate::marketplace::validate_https_url(&url, allow_loopback)?;
    let host = governor.authorize_url(None, &url, "autoeq preset")?;
    let client = build_autoeq_client(allow_loopback)?;
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| CoreError::Storage(format!("Failed downloading AutoEq preset: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        governor.record_transfer(&host, "autoeq preset", 0);
        return Err(CoreError::Storage(format!(
            "AutoEq preset returned HTTP {status} for '{}'.",
            entry.name
        )));
    }
    let bytes = read_bounded(resp, MAX_AUTOEQ_PROFILE_BYTES)?;
    governor.record_transfer(&host, "autoeq preset", bytes.len() as u64);

    let text = String::from_utf8(bytes)
        .map_err(|_| CoreError::Storage("AutoEq preset was not valid UTF-8.".into()))?;
    let parsed = parse_autoeq_text(&text, &fallback_name)?;
    if let Some(parent) = cached_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp_path = cached_path.with_extension("txt.tmp");
    if fs::write(&tmp_path, &text).is_ok() {
        let _ = fs::rename(&tmp_path, &cached_path);
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;

    #[test]
    fn parses_autoeq_text_with_all_filter_types_and_comments() {
        let txt = "\
# Moondrop Aria test
Preamp: -4.2 dB
Filter 1: ON LSC Fc 105.0 Hz Gain 4.0 dB Q 0.70
Filter 2: ON PK Fc 250 Hz Gain -1.5 dB Q 1.41
Filter 3: OFF HSC Fc 8000 Hz Gain 2.0 dB Q 0.71
Filter 4: ON LP Fc 18000 Hz Q 0.71
Filter 5: ON HP Fc 25 Hz Q 0.71
Filter 6: ON BP Fc 1000 Hz Q 2.00
";
        let parsed = parse_autoeq_text(txt, "").expect("valid autoeq");
        assert_eq!(parsed.name, "Moondrop Aria test");
        assert!((parsed.preamp_db + 4.2).abs() < 1e-4);
        assert_eq!(parsed.bands.len(), 6);
        assert_eq!(parsed.bands[0].filter_type, EqFilterType::LowShelf);
        assert!(parsed.bands[0].enabled);
        assert_eq!(parsed.bands[1].filter_type, EqFilterType::Peaking);
        assert_eq!(parsed.bands[2].filter_type, EqFilterType::HighShelf);
        assert!(!parsed.bands[2].enabled);
        assert_eq!(parsed.bands[3].filter_type, EqFilterType::LowPass);
        assert_eq!(parsed.bands[4].filter_type, EqFilterType::HighPass);
        assert_eq!(parsed.bands[5].filter_type, EqFilterType::BandPass);
        assert!(parsed.warnings.is_empty());
    }

    #[test]
    fn format_and_parse_roundtrip() {
        let presets = builtin_autoeq_presets();
        let src = &presets[0];
        let text = format_autoeq_text(&src.name, src.preamp_db, &src.bands);
        let parsed = parse_autoeq_text(&text, "").expect("roundtrip parses");
        assert_eq!(parsed.name, src.name);
        assert!((parsed.preamp_db - src.preamp_db).abs() < 0.05);
        assert_eq!(parsed.bands.len(), src.bands.len());
    }

    #[test]
    fn rejects_empty_and_caps_at_max_bands() {
        assert!(parse_autoeq_text("Preamp: -2.0 dB\n# nothing", "empty").is_err());

        let mut many = String::from("Preamp: -3.0 dB\n");
        for i in 1..=40 {
            many.push_str(&format!(
                "Filter {i}: ON PK Fc {} Hz Gain 1.0 dB Q 1.0\n",
                100 + i * 50
            ));
        }
        let parsed = parse_autoeq_text(&many, "many").expect("truncates cleanly");
        assert_eq!(parsed.bands.len(), MAX_PARAMETRIC_BANDS);
        assert!(!parsed.warnings.is_empty());
    }

    fn temp_autoeq_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tonedeaf-autoeq-test-{label}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn spawn_mock_http(
        responses: Vec<(&'static str, Vec<(&'static str, &'static str)>, Vec<u8>)>,
    ) -> (String, Arc<Mutex<Vec<String>>>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen_clone = Arc::clone(&seen);
        let handle = thread::spawn(move || {
            for (status, headers, body) in responses {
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
                let mut hdr = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n",
                    body.len()
                );
                for (k, v) in headers {
                    hdr.push_str(&format!("{k}: {v}\r\n"));
                }
                hdr.push_str("\r\n");
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(&body);
                let _ = stream.flush();
            }
        });
        (format!("http://127.0.0.1:{}", addr.port()), seen, handle)
    }

    #[test]
    fn parses_autoeq_index_markdown_including_parentheses() {
        let md = "\
# Index
- [1MORE Aero (ANC Off)](./HypetheSonics/GRAS%20RA0045%20in-ear/1MORE%20Aero%20(ANC%20Off)) by HypetheSonics on GRAS RA0045
- [1MORE Quad Driver](./oratory1990/in-ear/1MORE%20Quad%20Driver) by oratory1990
- [Sennheiser HD 600](./oratory1990/over-ear/Sennheiser%20HD%20600) by oratory1990
";
        let entries = parse_autoeq_index_markdown(md);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "1MORE Aero (ANC Off)");
        assert_eq!(entries[0].source, "HypetheSonics");
        assert_eq!(entries[0].form_factor, "In-Ear");
        assert_eq!(entries[0].rig, "HypetheSonics on GRAS RA0045");
        assert_eq!(entries[1].name, "1MORE Quad Driver");
        assert_eq!(entries[2].form_factor, "Over-Ear");

        let url = autoeq_profile_url(&entries[1].rel_path, "https://example.com/results").unwrap();
        assert_eq!(
            url,
            "https://example.com/results/oratory1990/in-ear/1MORE%20Quad%20Driver/1MORE%20Quad%20Driver%20ParametricEQ.txt"
        );
        assert!(autoeq_profile_url("../escape", "https://example.com/results").is_err());
    }

    #[test]
    fn sync_and_search_autoeq_index_caches_with_etag_and_offline_fallback() {
        let tmp = temp_autoeq_dir("index");
        let gov = NetworkGovernor::new(false, HashMap::new());
        let md = "\
# Index
- [Moondrop Chu II](./crinacle/711%20in-ear/Moondrop%20Chu%20II) by crinacle on 711
- [Truthear ZERO:RED](./crinacle/711%20in-ear/Truthear%20ZERO:RED) by crinacle on 711
";
        let (base, seen, handle) = spawn_mock_http(vec![
            ("200 OK", vec![("ETag", "\"aeq-v1\"")], md.as_bytes().to_vec()),
            ("304 Not Modified", vec![], Vec::new()),
        ]);
        let url = format!("{base}/INDEX.md");

        let first = sync_and_search_autoeq_index(&gov, &tmp, "chu", 20, true, Some(&url), true)
            .expect("first fetch");
        assert!(!first.from_cache);
        assert_eq!(first.total_indexed, 2);
        assert_eq!(first.entries.len(), 1);
        assert_eq!(first.entries[0].name, "Moondrop Chu II");

        let second = sync_and_search_autoeq_index(&gov, &tmp, "zero", 20, true, Some(&url), true)
            .expect("etag 304");
        assert!(second.from_cache);
        assert!(second.stale_warning.is_none());
        assert_eq!(second.entries[0].name, "Truthear ZERO:RED");

        handle.join().unwrap();
        let reqs = seen.lock().unwrap();
        assert!(reqs[1].to_ascii_lowercase().contains("if-none-match: \"aeq-v1\""));

        gov.set_offline(true);
        let offline = sync_and_search_autoeq_index(&gov, &tmp, "chu", 20, true, Some(&url), true)
            .expect("offline fallback");
        assert!(offline.from_cache);
        assert!(offline.stale_warning.is_some());
        assert_eq!(offline.entries.len(), 1);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn fetch_autoeq_profile_downloads_and_caches_for_offline_reuse() {
        let tmp = temp_autoeq_dir("profile");
        let gov = NetworkGovernor::new(false, HashMap::new());
        let txt = "Preamp: -5.0 dB\nFilter 1: ON LSC Fc 105 Hz Gain 5.0 dB Q 0.70\n";
        let (base, _seen, handle) = spawn_mock_http(vec![(
            "200 OK",
            vec![("Content-Type", "text/plain")],
            txt.as_bytes().to_vec(),
        )]);
        let entry = AutoEqIndexEntry {
            name: "1MORE Quad Driver".into(),
            source: "oratory1990".into(),
            rig: "oratory1990".into(),
            form_factor: "In-Ear".into(),
            rel_path: "oratory1990/in-ear/1MORE%20Quad%20Driver".into(),
        };

        let first = fetch_autoeq_profile(&gov, &tmp, &entry, Some(&base), true).unwrap();
        handle.join().unwrap();
        assert_eq!(first.bands.len(), 1);
        assert!((first.preamp_db + 5.0).abs() < 1e-4);

        gov.set_offline(true);
        let second = fetch_autoeq_profile(&gov, &tmp, &entry, Some(&base), true).unwrap();
        assert_eq!(second.name, first.name);
        assert_eq!(second.bands.len(), 1);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn parses_utf8_bom_and_compact_preamp_and_rejects_encoded_traversal() {
        let txt = "\u{feff}Preamp: -4.2dB\nFilter 1: ON PK Fc 100 Hz Gain 2.0 dB Q 1.4\n";
        let parsed = parse_autoeq_text(txt, "BOM test").expect("BOM + compact preamp");
        assert!((parsed.preamp_db + 4.2).abs() < 1e-4);
        assert_eq!(parsed.bands.len(), 1);

        assert!(autoeq_profile_url("a/%2e%2e/secret", "https://example.com").is_err());
        assert!(autoeq_profile_url("a/b?x=1", "https://example.com").is_err());
        assert!(autoeq_profile_url("a/b#frag", "https://example.com").is_err());
        assert!(autoeq_profile_url("user@evil/b", "https://example.com").is_err());
        assert!(autoeq_profile_url("a%2fb/c", "https://example.com").is_err());
    }
}
