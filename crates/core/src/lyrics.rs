use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricLine {
    pub time_ms: Option<u64>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsResult {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
    pub source: String,
    #[serde(default)]
    pub offset_ms: i64,
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (min_str, sec_part) = tag.split_once(':')?;
    let mins: u64 = min_str.trim().parse().ok()?;
    let (sec_str, frac_ms) = if let Some((s, f)) = sec_part.split_once('.') {
        let secs: u64 = s.trim().parse().ok()?;
        let f_trim = f.trim();
        let ms = match f_trim.len() {
            0 => 0,
            1 => f_trim.parse::<u64>().ok()? * 100,
            2 => f_trim.parse::<u64>().ok()? * 10,
            _ => f_trim[..3].parse::<u64>().ok()?,
        };
        (secs, ms)
    } else {
        (sec_part.trim().parse().ok()?, 0)
    };
    Some(mins * 60_000 + sec_str * 1000 + frac_ms)
}

pub fn parse_lrc(raw: &str, source: &str) -> LyricsResult {
    let mut timed_lines: Vec<LyricLine> = Vec::new();
    let mut plain_lines: Vec<LyricLine> = Vec::new();

    for line in raw.lines() {
        let mut rest = line.trim();
        if rest.is_empty() {
            continue;
        }

        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let inner = &rest[1..end];
                if let Some(ms) = parse_lrc_timestamp(inner) {
                    timestamps.push(ms);
                    rest = rest[end + 1..].trim_start();
                } else {
                    // Metadata tag like [ar:...] or [ti:...]
                    if timestamps.is_empty() && inner.contains(':') {
                        rest = "";
                    }
                    break;
                }
            } else {
                break;
            }
        }

        if !timestamps.is_empty() {
            let text = rest.trim().to_string();
            for ts in timestamps {
                timed_lines.push(LyricLine {
                    time_ms: Some(ts),
                    text: text.clone(),
                });
            }
        } else if !rest.is_empty() {
            plain_lines.push(LyricLine {
                time_ms: None,
                text: rest.to_string(),
            });
        }
    }

    if !timed_lines.is_empty() {
        timed_lines.sort_by_key(|l| l.time_ms.unwrap_or(0));
        LyricsResult {
            synced: true,
            lines: timed_lines,
            source: source.to_string(),
            offset_ms: 0,
        }
    } else {
        LyricsResult {
            synced: false,
            lines: plain_lines,
            source: source.to_string(),
            offset_ms: 0,
        }
    }
}

pub fn cached_lyrics_path(lyrics_cache_dir: &Path, track_id: i64) -> std::path::PathBuf {
    lyrics_cache_dir.join(format!("{track_id}.lrc"))
}

pub fn save_cached_lyrics(
    lyrics_cache_dir: &Path,
    track_id: i64,
    raw_lrc: &str,
) -> std::io::Result<()> {
    fs::create_dir_all(lyrics_cache_dir)?;
    fs::write(cached_lyrics_path(lyrics_cache_dir, track_id), raw_lrc)
}

pub fn resolve_local_lyrics(
    track_path: &Path,
    lyrics_cache_dir: &Path,
    track_id: i64,
) -> Option<LyricsResult> {
    // 1. Local .lrc sidecar file next to audio file
    let sidecar = track_path.with_extension("lrc");
    if sidecar.is_file() {
        if let Ok(content) = fs::read_to_string(&sidecar) {
            let parsed = parse_lrc(&content, "Local .lrc");
            if !parsed.lines.is_empty() {
                return Some(parsed);
            }
        }
    }

    // 2. Cached online lyrics
    let cached = cached_lyrics_path(lyrics_cache_dir, track_id);
    if cached.is_file() {
        if let Ok(content) = fs::read_to_string(&cached) {
            let parsed = parse_lrc(&content, "LRCLIB (Cached)");
            if !parsed.lines.is_empty() {
                return Some(parsed);
            }
        }
    }

    // 3. Embedded lyrics tag via lofty
    let probe = Probe::open(track_path)
        .ok()?
        .options(ParseOptions::new().read_properties(false));
    let tagged = probe.read().ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    if let Some(raw) = tag.get_string(&ItemKey::Lyrics) {
        let parsed = parse_lrc(raw, "Embedded Tag");
        if !parsed.lines.is_empty() {
            return Some(parsed);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synced_and_multi_timestamp_lrc() {
        let raw = "
[ti:Test Song]
[00:10.50][00:30.250]Chorus line
[00:05.00]First verse
";
        let res = parse_lrc(raw, "Test");
        assert!(res.synced);
        assert_eq!(res.lines.len(), 3);
        assert_eq!(res.lines[0].time_ms, Some(5000));
        assert_eq!(res.lines[0].text, "First verse");
        assert_eq!(res.lines[1].time_ms, Some(10_500));
        assert_eq!(res.lines[2].time_ms, Some(30_250));
    }

    #[test]
    fn falls_back_to_plain_lyrics_when_untimed() {
        let res = parse_lrc("Line one\nLine two", "Embedded");
        assert!(!res.synced);
        assert_eq!(res.lines.len(), 2);
        assert_eq!(res.lines[0].time_ms, None);
    }
}
