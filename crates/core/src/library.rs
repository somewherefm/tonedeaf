use crate::traits::{CoreError, StorageScanner};
use image::imageops::FilterType;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey, Tag};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgress {
    pub scanned: usize,
    pub total: usize,
    pub current_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSummary {
    pub total_files: usize,
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub relinked: usize,
    pub marked_missing: usize,
    pub errors: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtworkAccent {
    pub light_hex: String,
    pub dark_hex: String,
    #[serde(default)]
    pub mesh_hexes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ExtractedTrack {
    pub title: String,
    pub artist: String,
    pub album_artist: Option<String>,
    pub album: String,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub duration_ms: u64,
    pub codec: String,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub replaygain_track_db: Option<f64>,
    pub replaygain_track_peak: Option<f64>,
    pub replaygain_album_db: Option<f64>,
    pub replaygain_album_peak: Option<f64>,
    pub is_compilation: bool,
    pub cover_bytes: Option<Vec<u8>>,
}

/// Normalizes a filesystem path into a canonical lookup key.
/// On Windows, strips `\\?\` prefix, normalizes separators, and lowercases for case-insensitivity.
pub fn normalize_path(path: &str) -> String {
    let trimmed = path.trim();
    let stripped = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
    #[cfg(windows)]
    {
        stripped.replace('/', "\\").to_lowercase()
    }
    #[cfg(not(windows))]
    {
        stripped.to_string()
    }
}

pub fn normalize_key(value: &str) -> String {
    value.trim().to_lowercase()
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn codec_from_path(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| "AUDIO".to_string())
}

fn fallback_metadata(path: &Path) -> ExtractedTrack {
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Unknown Track")
        .to_string();

    let album = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Unknown Album")
        .to_string();

    ExtractedTrack {
        title,
        artist: "Unknown Artist".to_string(),
        album_artist: None,
        album,
        genre: None,
        year: None,
        track_number: None,
        disc_number: None,
        duration_ms: 0,
        codec: codec_from_path(path),
        bitrate_kbps: None,
        sample_rate: None,
        channels: None,
        replaygain_track_db: None,
        replaygain_track_peak: None,
        replaygain_album_db: None,
        replaygain_album_peak: None,
        is_compilation: false,
        cover_bytes: None,
    }
}

fn read_first_existing_image(dir: &Path, candidates: &[&str]) -> Option<Vec<u8>> {
    for name in candidates {
        let candidate = dir.join(name);
        if candidate.is_file() {
            if let Ok(bytes) = fs::read(&candidate) {
                if !bytes.is_empty() {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

fn find_folder_cover_bytes(dir: &Path) -> Option<Vec<u8>> {
    read_first_existing_image(
        dir,
        &[
            "cover.jpg",
            "cover.jpeg",
            "cover.png",
            "cover.webp",
            "folder.jpg",
            "folder.jpeg",
            "folder.png",
            "front.jpg",
        ],
    )
}

fn find_artist_cover_bytes(dir: &Path) -> Option<Vec<u8>> {
    read_first_existing_image(
        dir,
        &[
            "cover.jpg",
            "cover.jpeg",
            "cover.png",
            "cover.webp",
            "artist.jpg",
            "artist.jpeg",
            "artist.png",
            "artist.webp",
            "folder.jpg",
            "folder.jpeg",
            "folder.png",
        ],
    )
}

pub(crate) fn normalize_loose_name(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn strip_extended_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

fn components_match(a: &std::path::Component<'_>, b: &std::path::Component<'_>) -> bool {
    #[cfg(windows)]
    {
        a.as_os_str().to_string_lossy().to_lowercase()
            == b.as_os_str().to_string_lossy().to_lowercase()
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

fn relative_components_under(root: &Path, path: &Path) -> Option<Vec<std::ffi::OsString>> {
    let clean_root = strip_extended_prefix(root);
    let clean_path = strip_extended_prefix(path);
    let root_comps: Vec<_> = clean_root.components().collect();
    let path_comps: Vec<_> = clean_path.components().collect();
    if path_comps.len() <= root_comps.len() {
        return None;
    }
    for (rc, pc) in root_comps.iter().zip(path_comps.iter()) {
        if !components_match(rc, pc) {
            return None;
        }
    }
    let mut rest = Vec::with_capacity(path_comps.len() - root_comps.len());
    for comp in &path_comps[root_comps.len()..] {
        if let std::path::Component::Normal(seg) = comp {
            rest.push(seg.to_os_string());
        }
    }
    if rest.is_empty() {
        None
    } else {
        Some(rest)
    }
}

fn find_folder_cover(audio_path: &Path) -> Option<Vec<u8>> {
    find_folder_cover_bytes(audio_path.parent()?)
}

fn parse_replaygain_db(tag: &Tag, key: ItemKey) -> Option<f64> {
    let raw = tag.get_string(&key)?;
    let cleaned = raw
        .trim()
        .trim_end_matches("dB")
        .trim_end_matches("db")
        .trim();
    cleaned.parse::<f64>().ok()
}

fn parse_replaygain_peak(tag: &Tag, key: ItemKey) -> Option<f64> {
    tag.get_string(&key)?.trim().parse::<f64>().ok()
}

fn apply_tagged_file(
    track: &mut ExtractedTrack,
    tagged_file: &lofty::file::TaggedFile,
    read_cover_art: bool,
) {
    let props = tagged_file.properties();
    track.duration_ms = props.duration().as_millis() as u64;
    track.bitrate_kbps = props.audio_bitrate();
    track.sample_rate = props.sample_rate();
    track.channels = props.channels();

    let tag = tagged_file.primary_tag().or_else(|| tagged_file.first_tag());
    if let Some(tag) = tag {
        if let Some(t) = tag.title().filter(|s| !s.trim().is_empty()) {
            track.title = t.trim().to_string();
        }
        if let Some(a) = tag.artist().filter(|s| !s.trim().is_empty()) {
            track.artist = a.trim().to_string();
        }
        if let Some(aa) = tag
            .get_string(&ItemKey::AlbumArtist)
            .filter(|s| !s.trim().is_empty())
        {
            track.album_artist = Some(aa.trim().to_string());
        }
        if let Some(al) = tag.album().filter(|s| !s.trim().is_empty()) {
            track.album = al.trim().to_string();
        }
        if let Some(g) = tag.genre().filter(|s| !s.trim().is_empty()) {
            track.genre = Some(g.trim().to_string());
        }
        track.year = tag.year().map(|y| y as i32);
        track.track_number = tag.track();
        track.disc_number = tag.disk();

        track.replaygain_track_db = parse_replaygain_db(tag, ItemKey::ReplayGainTrackGain);
        track.replaygain_track_peak = parse_replaygain_peak(tag, ItemKey::ReplayGainTrackPeak);
        track.replaygain_album_db = parse_replaygain_db(tag, ItemKey::ReplayGainAlbumGain);
        track.replaygain_album_peak = parse_replaygain_peak(tag, ItemKey::ReplayGainAlbumPeak);

        if let Some(comp) = tag.get_string(&ItemKey::FlagCompilation) {
            track.is_compilation = matches!(comp.trim(), "1" | "true" | "True" | "yes");
        }

        if read_cover_art {
            track.cover_bytes = tag
                .pictures()
                .iter()
                .find(|p| p.pic_type() == PictureType::CoverFront)
                .or_else(|| tag.pictures().first())
                .map(|p| p.data().to_vec());
        }
    }
}

pub(crate) fn extract_track_metadata_from_reader<R: std::io::Read + std::io::Seek>(
    reader: R,
    file_name: &str,
    parent_folder_name: &str,
    read_cover_art: bool,
) -> (ExtractedTrack, Option<String>) {
    let p = Path::new(file_name);
    let title = p
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Unknown Track")
        .to_string();
    let album = if parent_folder_name.trim().is_empty() {
        "Unknown Album".to_string()
    } else {
        parent_folder_name.trim().to_string()
    };
    let mut track = ExtractedTrack {
        title,
        artist: "Unknown Artist".to_string(),
        album_artist: None,
        album,
        genre: None,
        year: None,
        track_number: None,
        disc_number: None,
        duration_ms: 0,
        codec: codec_from_path(p),
        bitrate_kbps: None,
        sample_rate: None,
        channels: None,
        replaygain_track_db: None,
        replaygain_track_peak: None,
        replaygain_album_db: None,
        replaygain_album_peak: None,
        is_compilation: false,
        cover_bytes: None,
    };

    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
    let file_type = lofty::file::FileType::from_ext(ext);
    let probe = match file_type {
        Some(ft) => Probe::with_file_type(reader, ft),
        None => match Probe::new(reader).guess_file_type() {
            Ok(guessed) => guessed,
            Err(e) => return (track, Some(format!("format guess failed: {e}"))),
        },
    };
    let probe = probe.options(
        ParseOptions::new()
            .read_properties(true)
            .read_cover_art(read_cover_art),
    );
    let tagged_file = match probe.read() {
        Ok(tf) => tf,
        Err(e) => return (track, Some(format!("unreadable audio tags/container: {e}"))),
    };
    apply_tagged_file(&mut track, &tagged_file, read_cover_art);
    (track, None)
}

fn extract_track_metadata_inner(
    path: &Path,
    include_folder_cover: bool,
) -> (ExtractedTrack, Option<String>) {
    let mut track = fallback_metadata(path);

    let probe = match Probe::open(path) {
        Ok(p) => p.options(ParseOptions::new().read_properties(true)),
        Err(e) => {
            if include_folder_cover {
                track.cover_bytes = find_folder_cover(path);
            }
            return (track, Some(format!("open failed: {e}")));
        }
    };

    let tagged_file = match probe.read() {
        Ok(tf) => tf,
        Err(e) => {
            if include_folder_cover {
                track.cover_bytes = find_folder_cover(path);
            }
            return (track, Some(format!("unreadable audio tags/container: {e}")));
        }
    };

    apply_tagged_file(&mut track, &tagged_file, true);
    if track.cover_bytes.is_none() && include_folder_cover {
        track.cover_bytes = find_folder_cover(path);
    }

    (track, None)
}

/// Reads tags, stream properties, and cover art via `lofty`, falling back cleanly on malformed/missing tags.
pub fn extract_track_metadata(path: &Path) -> ExtractedTrack {
    extract_track_metadata_inner(path, true).0
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn write_cover_thumbnails(bytes: &[u8], hash: &str, dir_300: &Path, dir_800: &Path) -> Option<()> {
    let path_300 = dir_300.join(format!("{hash}.webp"));
    let path_800 = dir_800.join(format!("{hash}.webp"));
    let has_300 = path_300.exists();
    let has_800 = path_800.exists();
    if has_300 && has_800 {
        return Some(());
    }

    let img = image::load_from_memory(bytes).ok()?;
    let base_800 = if img.width() > 800 || img.height() > 800 {
        img.resize(800, 800, FilterType::CatmullRom)
    } else {
        img
    };

    if !has_800 {
        base_800.save(&path_800).ok()?;
    }

    if !has_300 {
        // Downsample from the already-bounded 800px image instead of re-scaling from raw multi-megapixel source.
        let resized_300 = if base_800.width() > 300 || base_800.height() > 300 {
            base_800.resize(300, 300, FilterType::Triangle)
        } else {
            base_800
        };
        resized_300.save(&path_300).ok()?;
    }

    Some(())
}

/// Thread-safe scan-wide cover deduplication cache (both SHA-256 hash cache and per-folder image cache).
pub(crate) struct CoverCacheContext {
    dir_300: PathBuf,
    dir_800: PathBuf,
    known_hashes: Mutex<HashSet<String>>,
    in_flight: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    folder_covers: Mutex<HashMap<PathBuf, Option<String>>>,
}

impl CoverCacheContext {
    pub(crate) fn new(cache_dir: &Path) -> Self {
        let dir_300 = cache_dir.join("300");
        let dir_800 = cache_dir.join("800");
        let _ = fs::create_dir_all(&dir_300);
        let _ = fs::create_dir_all(&dir_800);

        let mut known = HashSet::new();
        if let Ok(entries) = fs::read_dir(&dir_300) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("webp") {
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        if dir_800.join(format!("{stem}.webp")).exists() {
                            known.insert(stem.to_string());
                        }
                    }
                }
            }
        }

        Self {
            dir_300,
            dir_800,
            known_hashes: Mutex::new(known),
            in_flight: Mutex::new(HashMap::new()),
            folder_covers: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn ensure_cached(&self, bytes: &[u8]) -> Option<String> {
        if bytes.is_empty() {
            return None;
        }
        let hash = to_hex(&Sha256::digest(bytes));

        if self.known_hashes.lock().ok()?.contains(&hash) {
            return Some(hash);
        }

        let lock = {
            let mut map = self.in_flight.lock().ok()?;
            map.entry(hash.clone())
                .or_insert_with(|| Arc::new(Mutex::new(())))
                .clone()
        };

        let _guard = lock.lock().ok()?;
        if self.known_hashes.lock().ok()?.contains(&hash) {
            return Some(hash);
        }

        let ok = write_cover_thumbnails(bytes, &hash, &self.dir_300, &self.dir_800).is_some();
        if ok {
            if let Ok(mut known) = self.known_hashes.lock() {
                known.insert(hash.clone());
            }
        }
        if let Ok(mut map) = self.in_flight.lock() {
            map.remove(&hash);
        }

        if ok {
            Some(hash)
        } else {
            None
        }
    }

    fn get_or_cache_folder_cover(&self, audio_path: &Path) -> Option<String> {
        let dir = audio_path.parent()?.to_path_buf();
        if let Ok(cache) = self.folder_covers.lock() {
            if let Some(cached) = cache.get(&dir) {
                return cached.clone();
            }
        }

        let computed = find_folder_cover_bytes(&dir).and_then(|bytes| self.ensure_cached(&bytes));
        if let Ok(mut cache) = self.folder_covers.lock() {
            cache.insert(dir, computed.clone());
        }
        computed
    }
}

/// Content-addresses cover art by SHA-256 and writes 300px & 800px WebP thumbnails on cache miss.
pub fn ensure_cover_cached(bytes: &[u8], cache_dir: &Path) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }

    let hash = to_hex(&Sha256::digest(bytes));
    let dir_300 = cache_dir.join("300");
    let dir_800 = cache_dir.join("800");
    let _ = fs::create_dir_all(&dir_300);
    let _ = fs::create_dir_all(&dir_800);

    write_cover_thumbnails(bytes, &hash, &dir_300, &dir_800)?;
    Some(hash)
}

fn srgb_channel_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(rgb: [f32; 3]) -> f32 {
    0.2126 * srgb_channel_to_linear(rgb[0])
        + 0.7152 * srgb_channel_to_linear(rgb[1])
        + 0.0722 * srgb_channel_to_linear(rgb[2])
}

fn clamp_luminance_for_dark_bg(mut rgb: [f32; 3]) -> [f32; 3] {
    // Ensure >= 4.5:1 contrast against dark #18181b surface (L ~ 0.009) -> target L >= 0.25
    for _ in 0..24 {
        if relative_luminance(rgb) >= 0.25 {
            break;
        }
        rgb = [
            (rgb[0] + 0.08).min(1.0),
            (rgb[1] + 0.08).min(1.0),
            (rgb[2] + 0.08).min(1.0),
        ];
    }
    rgb
}

fn clamp_luminance_for_light_bg(mut rgb: [f32; 3]) -> [f32; 3] {
    // Ensure >= 4.5:1 contrast against light #f3f3f6 surface (L ~ 0.89) -> target L <= 0.16
    for _ in 0..24 {
        if relative_luminance(rgb) <= 0.16 {
            break;
        }
        rgb = [rgb[0] * 0.88, rgb[1] * 0.88, rgb[2] * 0.88];
    }
    rgb
}

fn rgb_to_hex(rgb: [f32; 3]) -> String {
    let r = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Extracts a dominant saturation-weighted accent from a cached cover image,
/// clamped to WCAG AA contrast floors for both light and dark UI modes.
pub fn extract_artwork_accent(cover_path: &Path) -> Option<ArtworkAccent> {
    let img = image::open(cover_path).ok()?.thumbnail(48, 48).to_rgb8();
    let mut sum_r = 0.0f64;
    let mut sum_g = 0.0f64;
    let mut sum_b = 0.0f64;
    let mut total_weight = 0.0f64;

    let mut fallback_r = 0.0f64;
    let mut fallback_g = 0.0f64;
    let mut fallback_b = 0.0f64;
    let mut fallback_count = 0.0f64;

    let mut quad_sum = [[0.0f64; 3]; 4];
    let mut quad_wt = [0.0f64; 4];
    let half_w = (img.width() / 2).max(1);
    let half_h = (img.height() / 2).max(1);

    for (x, y, px) in img.enumerate_pixels() {
        let r = px[0] as f64 / 255.0;
        let g = px[1] as f64 / 255.0;
        let b = px[2] as f64 / 255.0;
        fallback_r += r;
        fallback_g += g;
        fallback_b += b;
        fallback_count += 1.0;

        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = if max_c > 0.0 { (max_c - min_c) / max_c } else { 0.0 };
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        let q_idx = (if x >= half_w { 1 } else { 0 }) + (if y >= half_h { 2 } else { 0 });
        let q_weight = if luma > 0.05 && luma < 0.96 {
            sat * sat + 0.06
        } else {
            0.02
        };
        quad_sum[q_idx][0] += r * q_weight;
        quad_sum[q_idx][1] += g * q_weight;
        quad_sum[q_idx][2] += b * q_weight;
        quad_wt[q_idx] += q_weight;

        if luma < 0.08 || luma > 0.94 || sat < 0.15 {
            continue;
        }
        let weight = sat * sat + 0.1;
        sum_r += r * weight;
        sum_g += g * weight;
        sum_b += b * weight;
        total_weight += weight;
    }

    let base = if total_weight > 0.0 {
        [
            (sum_r / total_weight) as f32,
            (sum_g / total_weight) as f32,
            (sum_b / total_weight) as f32,
        ]
    } else if fallback_count > 0.0 {
        [
            (fallback_r / fallback_count) as f32,
            (fallback_g / fallback_count) as f32,
            (fallback_b / fallback_count) as f32,
        ]
    } else {
        return None;
    };

    let mut mesh_hexes = Vec::with_capacity(4);
    for q in 0..4 {
        let mut rgb = if quad_wt[q] > 0.0 {
            [
                (quad_sum[q][0] / quad_wt[q]) as f32,
                (quad_sum[q][1] / quad_wt[q]) as f32,
                (quad_sum[q][2] / quad_wt[q]) as f32,
            ]
        } else {
            base
        };
        // Keep ambient mesh stops atmospheric & rich without washing out UI text.
        for _ in 0..16 {
            let lum = relative_luminance(rgb);
            if lum < 0.10 {
                rgb = [
                    (rgb[0] + 0.04).min(1.0),
                    (rgb[1] + 0.04).min(1.0),
                    (rgb[2] + 0.04).min(1.0),
                ];
            } else if lum > 0.34 {
                rgb = [rgb[0] * 0.85, rgb[1] * 0.85, rgb[2] * 0.85];
            } else {
                break;
            }
        }
        mesh_hexes.push(rgb_to_hex(rgb));
    }

    Some(ArtworkAccent {
        light_hex: rgb_to_hex(clamp_luminance_for_light_bg(base)),
        dark_hex: rgb_to_hex(clamp_luminance_for_dark_bg(base)),
        mesh_hexes,
    })
}

#[cfg(test)]
mod accent_tests {
    use super::*;

    #[test]
    fn contrast_floor_enforced_for_extreme_colors() {
        let dark_from_black = clamp_luminance_for_dark_bg([0.02, 0.02, 0.05]);
        assert!(relative_luminance(dark_from_black) >= 0.25);

        let light_from_yellow = clamp_luminance_for_light_bg([1.0, 0.98, 0.35]);
        assert!(relative_luminance(light_from_yellow) <= 0.16);
    }
}

#[derive(Debug)]
struct ExistingTrackRow {
    id: i64,
    folder_id: i64,
    file_size: i64,
    mtime: i64,
    is_missing: bool,
}

#[derive(Debug)]
struct MissingCandidate {
    id: i64,
    file_size: i64,
    duration_ms: i64,
    title_norm: String,
    artist_norm: String,
    album_norm: String,
}

pub fn extract_main_artist(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return "Unknown Artist".to_string();
    }

    // Remove parenthesized/bracketed feature clauses like "(feat. X)" or "[ft. X]".
    let mut cleaned = trimmed.to_string();
    loop {
        let lower = cleaned.to_lowercase();
        let parens_idx = ["(feat.", "(feat ", "(ft.", "(ft ", "(featuring "]
            .iter()
            .filter_map(|pat| lower.find(pat).map(|idx| (idx, ')')))
            .chain(
                ["[feat.", "[feat ", "[ft.", "[ft ", "[featuring "]
                    .iter()
                    .filter_map(|pat| lower.find(pat).map(|idx| (idx, ']'))),
            )
            .min_by_key(|(idx, _)| *idx);

        let Some((start, close_ch)) = parens_idx else {
            break;
        };

        let after = if let Some(rel_end) = cleaned[start..].find(close_ch) {
            &cleaned[start + rel_end + close_ch.len_utf8()..]
        } else {
            ""
        };
        cleaned = format!("{}{}", cleaned[..start].trim_end(), after);
    }

    // Cut at explicit feature/multi-artist delimiters while preserving bands like
    // "Tyler, The Creator", "Simon & Garfunkel", and "AC/DC".
    let lower = cleaned.to_lowercase();
    let cut_idx = [";", " / "]
        .iter()
        .filter_map(|pat| cleaned.find(pat))
        .chain(
            [" feat. ", " feat ", " ft. ", " ft ", " featuring "]
                .iter()
                .filter_map(|pat| lower.find(pat)),
        )
        .min();

    let sliced = match cut_idx {
        Some(idx) => &cleaned[..idx],
        None => &cleaned,
    };

    let result = sliced.trim().trim_end_matches([',', '-', '&']).trim();
    if result.is_empty() {
        trimmed.to_string()
    } else {
        result.to_string()
    }
}

pub(crate) fn ensure_artist(conn: &Connection, name: &str) -> Result<i64, CoreError> {
    let trimmed = if name.trim().is_empty() {
        "Unknown Artist"
    } else {
        name.trim()
    };
    let name_norm = normalize_key(trimmed);

    if let Some(id) = conn
        .query_row(
            "SELECT id FROM artists WHERE name_norm = ?1",
            [&name_norm],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
    {
        return Ok(id);
    }

    conn.execute(
        "INSERT INTO artists (name, name_norm, sort_name) VALUES (?1, ?2, ?2)",
        params![trimmed, name_norm],
    )?;
    Ok(conn.last_insert_rowid())
}

pub(crate) fn ensure_artist_cached(
    conn: &Connection,
    cache: &mut HashMap<String, i64>,
    name: &str,
) -> Result<i64, CoreError> {
    let trimmed = if name.trim().is_empty() {
        "Unknown Artist"
    } else {
        name.trim()
    };
    let name_norm = normalize_key(trimmed);

    if let Some(&id) = cache.get(&name_norm) {
        return Ok(id);
    }

    let mut insert_stmt = conn.prepare_cached(
        "INSERT INTO artists (name, name_norm, sort_name) VALUES (?1, ?2, ?2)",
    )?;
    insert_stmt.execute(params![trimmed, name_norm])?;
    let id = conn.last_insert_rowid();
    cache.insert(name_norm, id);
    Ok(id)
}

pub(crate) fn ensure_album_cached(
    conn: &Connection,
    cache: &mut HashMap<(String, i64), (i64, Option<String>)>,
    title: &str,
    artist_id: i64,
    year: Option<i32>,
    cover_hash: Option<&str>,
    is_compilation: bool,
) -> Result<i64, CoreError> {
    let trimmed = if title.trim().is_empty() {
        "Unknown Album"
    } else {
        title.trim()
    };
    let title_norm = normalize_key(trimmed);
    let key = (title_norm.clone(), artist_id);

    if let Some((id, existing_cover)) = cache.get_mut(&key) {
        if existing_cover.is_none() && cover_hash.is_some() {
            let mut upd = conn.prepare_cached("UPDATE albums SET cover_hash = ?1 WHERE id = ?2")?;
            upd.execute(params![cover_hash, *id])?;
            *existing_cover = cover_hash.map(str::to_string);
        }
        return Ok(*id);
    }

    let mut insert_stmt = conn.prepare_cached(
        "INSERT INTO albums (title, title_norm, artist_id, year, cover_hash, is_compilation)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    insert_stmt.execute(params![
        trimmed,
        title_norm,
        artist_id,
        year,
        cover_hash,
        if is_compilation { 1 } else { 0 }
    ])?;
    let id = conn.last_insert_rowid();
    cache.insert(key, (id, cover_hash.map(str::to_string)));
    Ok(id)
}

pub(crate) fn upsert_fts_track(
    conn: &Connection,
    track_id: i64,
    title: &str,
    artist_name: &str,
    album_title: &str,
    genre: Option<&str>,
    delete_existing: bool,
) -> Result<(), CoreError> {
    if delete_existing {
        let mut del = conn.prepare_cached("DELETE FROM tracks_fts WHERE rowid = ?1")?;
        del.execute([track_id])?;
    }
    let mut ins = conn.prepare_cached(
        "INSERT INTO tracks_fts (rowid, title, artist_name, album_title, genre)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    ins.execute(params![
        track_id,
        title,
        artist_name,
        album_title,
        genre.unwrap_or("")
    ])?;
    Ok(())
}

enum ScanWorkItem {
    Unchanged {
        raw_path: String,
    },
    RestoreMissing {
        raw_path: String,
        track_id: i64,
    },
    UpdateExisting {
        raw_path: String,
        path_norm: String,
        existing_id: i64,
        folder_id: i64,
        file_size: i64,
        mtime: i64,
        extracted: ExtractedTrack,
        cover_hash: Option<String>,
        parse_error: Option<String>,
    },
    NewOrMoved {
        raw_path: String,
        path_norm: String,
        folder_id: i64,
        file_size: i64,
        mtime: i64,
        extracted: ExtractedTrack,
        cover_hash: Option<String>,
        parse_error: Option<String>,
    },
    Error {
        raw_path: String,
        reason: String,
    },
}

/// Runs an incremental parallelized scan across all registered music folders with
/// missing-file grace period, move/rename re-matching, and deduplicated cover caching.
pub fn scan_library<F>(
    conn: &mut Connection,
    scanner: &dyn StorageScanner,
    cover_cache_dir: &Path,
    mut on_progress: F,
) -> Result<ScanSummary, CoreError>
where
    F: FnMut(ScanProgress),
{
    let mut folder_stmt = conn.prepare(
        "SELECT id, path FROM music_folders WHERE source_kind = 'local' ORDER BY id ASC",
    )?;
    let folders: Vec<(i64, String)> = folder_stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(folder_stmt);

    let mut discovered: Vec<(i64, String)> = Vec::new();
    for (folder_id, folder_path) in &folders {
        let paths = scanner.scan_roots(&[folder_path.clone()])?;
        for p in paths {
            discovered.push((*folder_id, p));
        }
    }

    let total_files = discovered.len();
    let mut existing_by_path: HashMap<String, ExistingTrackRow> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, folder_id, path_norm, file_size, mtime, is_missing FROM tracks WHERE source_kind = 'local'",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(2)?,
                ExistingTrackRow {
                    id: r.get(0)?,
                    folder_id: r.get(1)?,
                    file_size: r.get(3)?,
                    mtime: r.get(4)?,
                    is_missing: r.get::<_, i64>(5)? != 0,
                },
            ))
        })?;
        for row in rows {
            let (p_norm, entry) = row?;
            existing_by_path.insert(p_norm, entry);
        }
    }

    let mut seen_paths: HashSet<String> = HashSet::with_capacity(total_files);
    for (_, path) in &discovered {
        seen_paths.insert(normalize_path(path));
    }

    let now = now_unix_secs();
    let active_folder_ids: HashSet<i64> = folders.iter().map(|(id, _)| *id).collect();
    let mut summary = ScanSummary {
        total_files,
        added: 0,
        updated: 0,
        unchanged: 0,
        relinked: 0,
        marked_missing: 0,
        errors: 0,
    };

    let cover_ctx = CoverCacheContext::new(cover_cache_dir);
    let worker_count = if total_files < 8 {
        1
    } else {
        std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 8))
            .unwrap_or(4)
    };
    let next_idx = AtomicUsize::new(0);

    std::thread::scope(|scope| -> Result<(), CoreError> {
        let (sender, receiver) = mpsc::sync_channel::<ScanWorkItem>(worker_count * 16);

        for _ in 0..worker_count {
            let tx_chan = sender.clone();
            let discovered_ref = &discovered;
            let existing_ref = &existing_by_path;
            let cover_ref = &cover_ctx;
            let next_ref = &next_idx;

            scope.spawn(move || {
                loop {
                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                    if i >= discovered_ref.len() {
                        break;
                    }
                    let (folder_id, raw_path) = &discovered_ref[i];
                    let path_obj = PathBuf::from(raw_path);
                    let meta = match fs::metadata(&path_obj) {
                        Ok(m) => m,
                        Err(e) => {
                            if tx_chan
                                .send(ScanWorkItem::Error {
                                    raw_path: raw_path.clone(),
                                    reason: format!("stat failed: {e}"),
                                })
                                .is_err()
                            {
                                break;
                            }
                            continue;
                        }
                    };

                    let file_size = meta.len() as i64;
                    let mtime = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    let path_norm = normalize_path(raw_path);

                    let item = if let Some(existing) = existing_ref.get(&path_norm) {
                        if existing.file_size == file_size && existing.mtime == mtime {
                            if existing.is_missing {
                                ScanWorkItem::RestoreMissing {
                                    raw_path: raw_path.clone(),
                                    track_id: existing.id,
                                }
                            } else {
                                ScanWorkItem::Unchanged {
                                    raw_path: raw_path.clone(),
                                }
                            }
                        } else {
                            let (extracted, parse_error) = extract_track_metadata_inner(&path_obj, false);
                            let cover_hash = match extracted.cover_bytes.as_deref() {
                                Some(b) => cover_ref.ensure_cached(b),
                                None => cover_ref.get_or_cache_folder_cover(&path_obj),
                            };
                            ScanWorkItem::UpdateExisting {
                                raw_path: raw_path.clone(),
                                path_norm,
                                existing_id: existing.id,
                                folder_id: *folder_id,
                                file_size,
                                mtime,
                                extracted,
                                cover_hash,
                                parse_error,
                            }
                        }
                    } else {
                        let (extracted, parse_error) = extract_track_metadata_inner(&path_obj, false);
                        let cover_hash = match extracted.cover_bytes.as_deref() {
                            Some(b) => cover_ref.ensure_cached(b),
                            None => cover_ref.get_or_cache_folder_cover(&path_obj),
                        };
                        ScanWorkItem::NewOrMoved {
                            raw_path: raw_path.clone(),
                            path_norm,
                            folder_id: *folder_id,
                            file_size,
                            mtime,
                            extracted,
                            cover_hash,
                            parse_error,
                        }
                    };

                    if tx_chan.send(item).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);

        let tx = conn.transaction()?;

        // Mark tracks absent from disk as missing (grace period: preserve favourites, playlists, history).
        for (p_norm, row) in &existing_by_path {
            if active_folder_ids.contains(&row.folder_id)
                && !seen_paths.contains(p_norm)
                && !row.is_missing
            {
                let mut stmt = tx.prepare_cached(
                    "UPDATE tracks SET is_missing = 1, missing_since = ?1 WHERE id = ?2",
                )?;
                stmt.execute(params![now, row.id])?;
                summary.marked_missing += 1;
            }
        }

        // Load missing tracks available for move/rename re-matching.
        let mut missing_pool: Vec<MissingCandidate> = {
            let mut stmt = tx.prepare(
                "SELECT t.id, t.file_size, t.duration_ms, t.title, ar.name, al.title
                 FROM tracks t
                 JOIN artists ar ON ar.id = t.artist_id
                 JOIN albums al ON al.id = t.album_id
                 WHERE t.is_missing = 1",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(MissingCandidate {
                    id: r.get(0)?,
                    file_size: r.get(1)?,
                    duration_ms: r.get(2)?,
                    title_norm: normalize_key(&r.get::<_, String>(3)?),
                    artist_norm: normalize_key(&r.get::<_, String>(4)?),
                    album_norm: normalize_key(&r.get::<_, String>(5)?),
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        // Preload artist & album lookup maps so inserts/updates need zero per-track SELECTs.
        let mut artist_cache: HashMap<String, i64> = {
            let mut stmt = tx.prepare("SELECT name_norm, id FROM artists")?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
            let mut map = HashMap::new();
            for row in rows {
                let (k, id) = row?;
                map.insert(k, id);
            }
            map
        };
        let mut album_cache: HashMap<(String, i64), (i64, Option<String>)> = {
            let mut stmt =
                tx.prepare("SELECT title_norm, artist_id, id, cover_hash FROM albums")?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    (r.get::<_, String>(0)?, r.get::<_, i64>(1)?),
                    (r.get::<_, i64>(2)?, r.get::<_, Option<String>>(3)?),
                ))
            })?;
            let mut map = HashMap::new();
            for row in rows {
                let (k, v) = row?;
                map.insert(k, v);
            }
            map
        };

        for (processed_idx, item) in receiver.into_iter().enumerate() {
            match item {
                ScanWorkItem::Error { raw_path, reason } => {
                    let _ = crate::db::upsert_unparsable_file(&tx, &raw_path, &reason);
                    if processed_idx % 25 == 0 || processed_idx + 1 == total_files {
                        on_progress(ScanProgress {
                            scanned: processed_idx + 1,
                            total: total_files,
                            current_file: raw_path,
                        });
                    }
                    summary.errors += 1;
                }
                ScanWorkItem::Unchanged { raw_path } => {
                    if processed_idx % 25 == 0 || processed_idx + 1 == total_files {
                        on_progress(ScanProgress {
                            scanned: processed_idx + 1,
                            total: total_files,
                            current_file: raw_path,
                        });
                    }
                    summary.unchanged += 1;
                }
                ScanWorkItem::RestoreMissing { raw_path, track_id } => {
                    if processed_idx % 25 == 0 || processed_idx + 1 == total_files {
                        on_progress(ScanProgress {
                            scanned: processed_idx + 1,
                            total: total_files,
                            current_file: raw_path,
                        });
                    }
                    let mut stmt = tx.prepare_cached(
                        "UPDATE tracks SET is_missing = 0, missing_since = NULL WHERE id = ?1",
                    )?;
                    stmt.execute([track_id])?;
                    summary.unchanged += 1;
                }
                ScanWorkItem::UpdateExisting {
                    raw_path,
                    path_norm,
                    existing_id,
                    folder_id,
                    file_size,
                    mtime,
                    extracted,
                    cover_hash,
                    parse_error,
                } => {
                    if let Some(ref reason) = parse_error {
                        let _ = crate::db::upsert_unparsable_file(&tx, &raw_path, reason);
                    } else {
                        let _ = crate::db::clear_unparsable_path(&tx, &path_norm);
                    }
                    if processed_idx % 25 == 0 || processed_idx + 1 == total_files {
                        on_progress(ScanProgress {
                            scanned: processed_idx + 1,
                            total: total_files,
                            current_file: raw_path.clone(),
                        });
                    }

                    let track_artist_id =
                        ensure_artist_cached(&tx, &mut artist_cache, &extracted.artist)?;
                    let raw_album_artist = if extracted.is_compilation {
                        extracted.album_artist.as_deref().unwrap_or("Various Artists")
                    } else {
                        extracted
                            .album_artist
                            .as_deref()
                            .unwrap_or(&extracted.artist)
                    };
                    let album_artist_name = extract_main_artist(raw_album_artist);
                    let album_artist_id =
                        ensure_artist_cached(&tx, &mut artist_cache, &album_artist_name)?;
                    let album_id = ensure_album_cached(
                        &tx,
                        &mut album_cache,
                        &extracted.album,
                        album_artist_id,
                        extracted.year,
                        cover_hash.as_deref(),
                        extracted.is_compilation,
                    )?;

                    {
                        let mut stmt = tx.prepare_cached(
                            "UPDATE tracks SET
                                folder_id = ?1, album_id = ?2, artist_id = ?3, path = ?4,
                                file_size = ?5, mtime = ?6, is_missing = 0, missing_since = NULL,
                                title = ?7, genre = ?8, codec = ?9, bitrate_kbps = ?10,
                                sample_rate = ?11, channels = ?12, track_number = ?13, disc_number = ?14,
                                duration_ms = ?15, replaygain_track_db = ?16, replaygain_track_peak = ?17,
                                replaygain_album_db = ?18, replaygain_album_peak = ?19
                             WHERE id = ?20",
                        )?;
                        stmt.execute(params![
                            folder_id,
                            album_id,
                            track_artist_id,
                            raw_path,
                            file_size,
                            mtime,
                            extracted.title,
                            extracted.genre,
                            extracted.codec,
                            extracted.bitrate_kbps,
                            extracted.sample_rate,
                            extracted.channels,
                            extracted.track_number,
                            extracted.disc_number,
                            extracted.duration_ms as i64,
                            extracted.replaygain_track_db,
                            extracted.replaygain_track_peak,
                            extracted.replaygain_album_db,
                            extracted.replaygain_album_peak,
                            existing_id,
                        ])?;
                    }
                    upsert_fts_track(
                        &tx,
                        existing_id,
                        &extracted.title,
                        &extracted.artist,
                        &extracted.album,
                        extracted.genre.as_deref(),
                        true,
                    )?;
                    summary.updated += 1;
                }
                ScanWorkItem::NewOrMoved {
                    raw_path,
                    path_norm,
                    folder_id,
                    file_size,
                    mtime,
                    extracted,
                    cover_hash,
                    parse_error,
                } => {
                    if let Some(ref reason) = parse_error {
                        let _ = crate::db::upsert_unparsable_file(&tx, &raw_path, reason);
                    } else {
                        let _ = crate::db::clear_unparsable_path(&tx, &path_norm);
                    }
                    if processed_idx % 25 == 0 || processed_idx + 1 == total_files {
                        on_progress(ScanProgress {
                            scanned: processed_idx + 1,
                            total: total_files,
                            current_file: raw_path.clone(),
                        });
                    }

                    let title_norm = normalize_key(&extracted.title);
                    let artist_norm = normalize_key(&extracted.artist);
                    let album_norm = normalize_key(&extracted.album);

                    if let Some(pos) = missing_pool.iter().position(|cand| {
                        cand.file_size == file_size
                            && cand.duration_ms == extracted.duration_ms as i64
                            && cand.title_norm == title_norm
                            && cand.artist_norm == artist_norm
                            && cand.album_norm == album_norm
                    }) {
                        let matched = missing_pool.swap_remove(pos);
                        let mut stmt = tx.prepare_cached(
                            "UPDATE tracks
                             SET folder_id = ?1, path = ?2, path_norm = ?3, mtime = ?4, is_missing = 0, missing_since = NULL
                             WHERE id = ?5",
                        )?;
                        stmt.execute(params![folder_id, raw_path, path_norm, mtime, matched.id])?;
                        summary.relinked += 1;
                        continue;
                    }

                    let track_artist_id =
                        ensure_artist_cached(&tx, &mut artist_cache, &extracted.artist)?;
                    let raw_album_artist = if extracted.is_compilation {
                        extracted.album_artist.as_deref().unwrap_or("Various Artists")
                    } else {
                        extracted
                            .album_artist
                            .as_deref()
                            .unwrap_or(&extracted.artist)
                    };
                    let album_artist_name = extract_main_artist(raw_album_artist);
                    let album_artist_id =
                        ensure_artist_cached(&tx, &mut artist_cache, &album_artist_name)?;
                    let album_id = ensure_album_cached(
                        &tx,
                        &mut album_cache,
                        &extracted.album,
                        album_artist_id,
                        extracted.year,
                        cover_hash.as_deref(),
                        extracted.is_compilation,
                    )?;

                    {
                        let mut stmt = tx.prepare_cached(
                            "INSERT INTO tracks (
                                folder_id, album_id, artist_id, path, path_norm, file_size, mtime,
                                is_missing, missing_since, title, genre, codec, bitrate_kbps,
                                sample_rate, channels, track_number, disc_number, duration_ms,
                                replaygain_track_db, replaygain_track_peak, replaygain_album_db,
                                replaygain_album_peak, play_count, is_favourite, added_at
                            ) VALUES (
                                ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                                0, NULL, ?8, ?9, ?10, ?11,
                                ?12, ?13, ?14, ?15, ?16,
                                ?17, ?18, ?19, ?20, 0, 0, ?21
                            )",
                        )?;
                        stmt.execute(params![
                            folder_id,
                            album_id,
                            track_artist_id,
                            raw_path,
                            path_norm,
                            file_size,
                            mtime,
                            extracted.title,
                            extracted.genre,
                            extracted.codec,
                            extracted.bitrate_kbps,
                            extracted.sample_rate,
                            extracted.channels,
                            extracted.track_number,
                            extracted.disc_number,
                            extracted.duration_ms as i64,
                            extracted.replaygain_track_db,
                            extracted.replaygain_track_peak,
                            extracted.replaygain_album_db,
                            extracted.replaygain_album_peak,
                            now,
                        ])?;
                    }
                    let track_id = tx.last_insert_rowid();
                    upsert_fts_track(
                        &tx,
                        track_id,
                        &extracted.title,
                        &extracted.artist,
                        &extracted.album,
                        extracted.genre.as_deref(),
                        false,
                    )?;
                    summary.added += 1;
                }
            }
        }

        refresh_artist_covers(&tx, &folders, &cover_ctx)?;

        for (folder_id, _) in &folders {
            let mut stmt =
                tx.prepare_cached("UPDATE music_folders SET last_scanned_at = ?1 WHERE id = ?2")?;
            stmt.execute(params![now, folder_id])?;
        }

        tx.commit()?;
        Ok(())
    })?;

    Ok(summary)
}

fn push_candidate_dir(
    candidates: &mut HashMap<i64, Vec<PathBuf>>,
    artist_id: i64,
    dir: PathBuf,
) {
    let entry = candidates.entry(artist_id).or_default();
    if !entry.contains(&dir) {
        entry.push(dir);
    }
}

pub(crate) fn match_artist_dir_name(
    dir_name: &str,
    exact_name_to_artist: &HashMap<String, i64>,
    loose_name_to_artists: &HashMap<String, Vec<i64>>,
    allow_leading_dot_loose: bool,
) -> Option<i64> {
    let exact = normalize_key(dir_name);
    if let Some(&id) = exact_name_to_artist.get(&exact) {
        return Some(id);
    }
    if !allow_leading_dot_loose && dir_name.starts_with('.') {
        return None;
    }
    let loose = normalize_loose_name(dir_name);
    if loose.is_empty() {
        return None;
    }
    if let Some(ids) = loose_name_to_artists.get(&loose) {
        if ids.len() == 1 {
            return Some(ids[0]);
        }
    }
    None
}

fn refresh_artist_covers(
    tx: &Connection,
    folders: &[(i64, String)],
    cover_ctx: &CoverCacheContext,
) -> Result<(), CoreError> {
    let artists: Vec<(i64, String, Option<String>)> = {
        let mut stmt = tx.prepare("SELECT id, name_norm, cover_hash FROM artists")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    if artists.is_empty() {
        return Ok(());
    }

    let mut exact_name_to_artist: HashMap<String, i64> = HashMap::with_capacity(artists.len());
    let mut loose_name_to_artists: HashMap<String, Vec<i64>> = HashMap::with_capacity(artists.len());
    for (id, name_norm, _) in &artists {
        exact_name_to_artist.insert(name_norm.clone(), *id);
        let loose = normalize_loose_name(name_norm);
        if !loose.is_empty() {
            loose_name_to_artists.entry(loose).or_default().push(*id);
        }
    }

    let mut candidates: HashMap<i64, Vec<PathBuf>> = HashMap::new();

    // Priority 1: Direct subdirectories of each registered music folder matching an artist name.
    for (_, folder_path) in folders {
        let root = Path::new(folder_path);
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(dir_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if let Some(artist_id) = match_artist_dir_name(
                dir_name,
                &exact_name_to_artist,
                &loose_name_to_artists,
                false,
            ) {
                push_candidate_dir(&mut candidates, artist_id, path);
            }
        }
    }

    // Priority 2: Single-owner top-level artist directories inferred from track paths.
    let folder_roots: HashMap<i64, PathBuf> = folders
        .iter()
        .map(|(id, p)| (*id, PathBuf::from(p)))
        .collect();
    let mut deep_top_dir_owners: HashMap<PathBuf, HashSet<i64>> = HashMap::new();

    {
        let mut stmt = tx.prepare(
            "SELECT t.folder_id, t.path, al.artist_id
             FROM tracks t
             JOIN albums al ON al.id = t.album_id
             WHERE t.is_missing = 0 AND t.source_kind = 'local'",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (folder_id, track_path, album_artist_id) = row?;
            let Some(root) = folder_roots.get(&folder_id) else {
                continue;
            };
            let track_p = Path::new(&track_path);
            let Some(rel) = relative_components_under(root, track_p) else {
                continue;
            };
            if rel.len() >= 3 {
                let top_dir = root.join(&rel[0]);
                deep_top_dir_owners
                    .entry(top_dir)
                    .or_default()
                    .insert(album_artist_id);
            }
            if rel.len() >= 4 {
                if let Some(album_parent) = track_p.parent().and_then(Path::parent) {
                    if let Some(dir_name) = album_parent.file_name().and_then(|n| n.to_str()) {
                        if let Some(matched_id) = match_artist_dir_name(
                            dir_name,
                            &exact_name_to_artist,
                            &loose_name_to_artists,
                            false,
                        ) {
                            push_candidate_dir(
                                &mut candidates,
                                matched_id,
                                album_parent.to_path_buf(),
                            );
                        }
                    }
                }
            }
        }
    }

    for (top_dir, owners) in deep_top_dir_owners {
        if owners.len() == 1 {
            if let Some(&sole_artist_id) = owners.iter().next() {
                push_candidate_dir(&mut candidates, sole_artist_id, top_dir);
            }
        }
    }

    let mut upd_stmt = tx.prepare_cached("UPDATE artists SET cover_hash = ?1 WHERE id = ?2")?;
    for (artist_id, _name_norm, current_hash) in artists {
        let new_hash = candidates.get(&artist_id).and_then(|dirs| {
            dirs.iter().find_map(|dir| {
                find_artist_cover_bytes(dir).and_then(|bytes| cover_ctx.ensure_cached(&bytes))
            })
        });
        if new_hash != current_hash {
            upd_stmt.execute(params![new_hash, artist_id])?;
        }
    }

    Ok(())
}
