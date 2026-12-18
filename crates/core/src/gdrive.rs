use crate::gdrive_auth::sanitize_drive_folder_id;
use crate::library::{
    ensure_album_cached, ensure_artist_cached, extract_main_artist,
    extract_track_metadata_from_reader, match_artist_dir_name, normalize_loose_name,
    now_unix_secs, upsert_fts_track, CoverCacheContext, ExtractedTrack, ScanProgress, ScanSummary,
};
use crate::network::NetworkGovernor;
use crate::plugins::GOOGLE_DRIVE_PLUGIN_ID;
use crate::traits::CoreError;
use rusqlite::{params, Connection};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
const PROBE_BLOCK_SIZE: u64 = 131_072; // 128 KB
const PROBE_MAX_BYTES: u64 = 4 * 1024 * 1024; // 4 MB safety cap per track probe
const MAX_IMAGE_BYTES: u64 = 10 * 1024 * 1024; // 10 MB

const AUDIO_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "m4a", "aac", "ogg", "opus", "wav", "alac", "aiff", "aif", "wma",
];

const ALBUM_COVER_NAMES: &[&str] = &[
    "cover.jpg",
    "cover.jpeg",
    "cover.png",
    "cover.webp",
    "folder.jpg",
    "folder.jpeg",
    "folder.png",
    "front.jpg",
];

const ARTIST_COVER_NAMES: &[&str] = &[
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
];

fn is_supported_audio_name(name: &str) -> bool {
    let Some(ext) = Path::new(name).extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    AUDIO_EXTENSIONS.contains(&lower.as_str())
}

fn deserialize_opt_u64<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StringOrNum {
        Str(String),
        Num(u64),
    }
    let opt = Option::<StringOrNum>::deserialize(deserializer)?;
    match opt {
        None => Ok(None),
        Some(StringOrNum::Num(n)) => Ok(Some(n)),
        Some(StringOrNum::Str(s)) => Ok(s.trim().parse::<u64>().ok()),
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveFileEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub mime_type: String,
    #[serde(default, deserialize_with = "deserialize_opt_u64")]
    pub size: Option<u64>,
    #[serde(default)]
    pub md5_checksum: Option<String>,
    #[serde(default)]
    pub modified_time: Option<String>,
    #[serde(default)]
    pub parents: Vec<String>,
    #[serde(default)]
    pub trashed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveFilesPage {
    next_page_token: Option<String>,
    #[serde(default)]
    files: Vec<DriveFileEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartPageTokenResponse {
    start_page_token: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveChangeItem {
    #[serde(default)]
    pub removed: bool,
    #[serde(default)]
    pub file: Option<DriveFileEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveChangesPage {
    next_page_token: Option<String>,
    new_start_page_token: Option<String>,
    #[serde(default)]
    changes: Vec<DriveChangeItem>,
}

#[derive(Debug, Default)]
pub struct DriveSubtree {
    pub folders: HashMap<String, (String, Option<String>)>,
    pub audio_files: Vec<DriveFileEntry>,
    pub images_by_parent: HashMap<String, Vec<DriveFileEntry>>,
}

fn build_drive_http_client() -> Result<reqwest::blocking::Client, CoreError> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| CoreError::Storage(format!("Drive HTTP client init failed: {e}")))
}

fn send_with_backoff(
    make_req: impl Fn() -> reqwest::blocking::RequestBuilder,
) -> Result<reqwest::blocking::Response, CoreError> {
    for attempt in 0..4u32 {
        let resp = make_req()
            .send()
            .map_err(|e| CoreError::Storage(format!("Drive HTTP request failed: {e}")))?;
        let code = resp.status().as_u16();
        if (code == 429 || code == 503) && attempt < 3 {
            let delay_ms = 250u64 * (1u64 << attempt);
            std::thread::sleep(Duration::from_millis(delay_ms));
            continue;
        }
        return Ok(resp);
    }
    Err(CoreError::Storage(
        "Google Drive API rate limit exceeded after retries".into(),
    ))
}

/// Seekable HTTP Range reader capped at `PROBE_MAX_BYTES` for header-only tag extraction.
pub struct HttpRangeReader {
    client: reqwest::blocking::Client,
    url: String,
    access_token: String,
    file_size: u64,
    pos: u64,
    block_size: u64,
    max_total_bytes: u64,
    total_fetched: u64,
    blocks: HashMap<u64, Vec<u8>>,
    governor: Arc<NetworkGovernor>,
}

impl HttpRangeReader {
    pub fn new(
        client: reqwest::blocking::Client,
        url: String,
        access_token: String,
        file_size: u64,
        governor: Arc<NetworkGovernor>,
    ) -> Self {
        Self {
            client,
            url,
            access_token,
            file_size,
            pos: 0,
            block_size: PROBE_BLOCK_SIZE,
            max_total_bytes: PROBE_MAX_BYTES,
            total_fetched: 0,
            blocks: HashMap::new(),
            governor,
        }
    }

    pub fn bytes_fetched(&self) -> u64 {
        self.total_fetched
    }

    fn fetch_block(&mut self, block_idx: u64) -> io::Result<()> {
        if self.blocks.contains_key(&block_idx) {
            return Ok(());
        }
        if self.total_fetched >= self.max_total_bytes {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "probe byte limit reached",
            ));
        }

        let start = block_idx * self.block_size;
        if start >= self.file_size {
            return Ok(());
        }
        let end = (start + self.block_size - 1).min(self.file_size.saturating_sub(1));
        let range_header = format!("bytes={start}-{end}");

        let host = self
            .governor
            .authorize_url(Some(GOOGLE_DRIVE_PLUGIN_ID), &self.url, "gdrive tag probe")
            .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e.to_string()))?;

        let resp = send_with_backoff(|| {
            self.client
                .get(&self.url)
                .bearer_auth(&self.access_token)
                .header(reqwest::header::RANGE, &range_header)
        })
        .map_err(|e| io::Error::other(e.to_string()))?;

        let status = resp.status();
        if status.as_u16() == 401 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Google Drive access token rejected (401)",
            ));
        }
        if !status.is_success() && status.as_u16() != 206 {
            return Err(io::Error::other(format!(
                "Drive probe HTTP error ({status})"
            )));
        }

        if status.as_u16() == 200 {
            // Server ignored Range: read up to remaining budget from offset 0 into blocks.
            let budget = self.max_total_bytes.saturating_sub(self.total_fetched) as usize;
            let mut limited = resp.take(budget as u64);
            let mut buf = Vec::new();
            limited.read_to_end(&mut buf)?;
            self.total_fetched += buf.len() as u64;
            self.governor
                .record_transfer(&host, "gdrive tag probe", buf.len() as u64);
            for (idx, chunk) in buf.chunks(self.block_size as usize).enumerate() {
                self.blocks.insert(idx as u64, chunk.to_vec());
            }
            return Ok(());
        }

        let bytes = resp
            .bytes()
            .map_err(|e| io::Error::other(format!("Drive probe body read failed: {e}")))?
            .to_vec();
        self.total_fetched += bytes.len() as u64;
        self.governor
            .record_transfer(&host, "gdrive tag probe", bytes.len() as u64);
        self.blocks.insert(block_idx, bytes);
        Ok(())
    }
}

impl Read for HttpRangeReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() || self.file_size == 0 || self.pos >= self.file_size {
            return Ok(0);
        }
        let block_idx = self.pos / self.block_size;
        self.fetch_block(block_idx)?;
        let Some(block) = self.blocks.get(&block_idx) else {
            return Ok(0);
        };
        let offset_in_block = (self.pos % self.block_size) as usize;
        if offset_in_block >= block.len() {
            return Ok(0);
        }
        let avail = block.len() - offset_in_block;
        let to_copy = avail.min(out.len());
        out[..to_copy].copy_from_slice(&block[offset_in_block..offset_in_block + to_copy]);
        self.pos += to_copy as u64;
        Ok(to_copy)
    }
}

impl Seek for HttpRangeReader {
    fn seek(&mut self, style: SeekFrom) -> io::Result<u64> {
        let next: i128 = match style {
            SeekFrom::Start(offset) => offset as i128,
            SeekFrom::Current(delta) => self.pos as i128 + delta as i128,
            SeekFrom::End(delta) => self.file_size as i128 + delta as i128,
        };
        if next < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot seek before start of stream",
            ));
        }
        self.pos = next as u64;
        Ok(self.pos)
    }
}

pub fn get_start_page_token(
    client: &reqwest::blocking::Client,
    access_token: &str,
    api_base: &str,
    governor: &NetworkGovernor,
) -> Result<String, CoreError> {
    let url = format!("{api_base}/changes/startPageToken");
    let host = governor.authorize_url(
        Some(GOOGLE_DRIVE_PLUGIN_ID),
        &url,
        "gdrive start page token",
    )?;
    let resp = send_with_backoff(|| {
        client
            .get(&url)
            .bearer_auth(access_token)
            .query(&[("supportsAllDrives", "true")])
    })?;
    let status = resp.status();
    let text = resp
        .text()
        .map_err(|e| CoreError::Storage(format!("startPageToken read failed: {e}")))?;
    governor.record_transfer(&host, "gdrive start page token", text.len() as u64);
    if !status.is_success() {
        return Err(CoreError::Storage(format!(
            "Drive startPageToken error ({status}): {text}"
        )));
    }
    let parsed: StartPageTokenResponse = serde_json::from_str(&text)
        .map_err(|e| CoreError::Storage(format!("invalid startPageToken JSON: {e}")))?;
    Ok(parsed.start_page_token)
}

pub fn list_drive_changes(
    client: &reqwest::blocking::Client,
    access_token: &str,
    start_page_token: &str,
    api_base: &str,
    governor: &NetworkGovernor,
) -> Result<(Vec<DriveChangeItem>, String), CoreError> {
    let mut all_changes = Vec::new();
    let mut page_token = start_page_token.to_string();
    let url = format!("{api_base}/changes");

    loop {
        let host =
            governor.authorize_url(Some(GOOGLE_DRIVE_PLUGIN_ID), &url, "gdrive delta changes")?;
        let resp = send_with_backoff(|| {
            client.get(&url).bearer_auth(access_token).query(&[
                ("pageToken", page_token.as_str()),
                ("pageSize", "1000"),
                ("supportsAllDrives", "true"),
                ("includeItemsFromAllDrives", "true"),
                (
                    "fields",
                    "nextPageToken,newStartPageToken,changes(removed,file(id,name,mimeType,size,md5Checksum,modifiedTime,parents,trashed))",
                ),
            ])
        })?;
        let status = resp.status();
        let text = resp
            .text()
            .map_err(|e| CoreError::Storage(format!("changes.list read failed: {e}")))?;
        governor.record_transfer(&host, "gdrive delta changes", text.len() as u64);
        if !status.is_success() {
            return Err(CoreError::Storage(format!(
                "Drive changes.list error ({status}): {text}"
            )));
        }
        let page: DriveChangesPage = serde_json::from_str(&text)
            .map_err(|e| CoreError::Storage(format!("invalid changes.list JSON: {e}")))?;
        all_changes.extend(page.changes);

        if let Some(new_start) = page.new_start_page_token {
            return Ok((all_changes, new_start));
        }
        if let Some(next_page) = page.next_page_token {
            page_token = next_page;
        } else {
            return Ok((all_changes, page_token));
        }
    }
}

pub fn crawl_drive_subtree(
    client: &reqwest::blocking::Client,
    access_token: &str,
    root_folder_id: &str,
    api_base: &str,
    governor: &NetworkGovernor,
) -> Result<DriveSubtree, CoreError> {
    let clean_root = sanitize_drive_folder_id(root_folder_id)?;
    let mut subtree = DriveSubtree::default();
    let mut queue = vec![clean_root.clone()];
    let mut visited = HashSet::new();
    visited.insert(clean_root);

    let url = format!("{api_base}/files");

    while !queue.is_empty() {
        let batch_len = queue.len().min(12);
        let batch: Vec<String> = queue.drain(..batch_len).collect();
        let parent_clauses: Vec<String> =
            batch.iter().map(|id| format!("'{id}' in parents")).collect();
        let q = format!("({}) and trashed = false", parent_clauses.join(" or "));
        let mut page_token: Option<String> = None;

        loop {
            let host = governor.authorize_url(
                Some(GOOGLE_DRIVE_PLUGIN_ID),
                &url,
                "gdrive list subtree",
            )?;
            let resp = send_with_backoff(|| {
                let mut req = client.get(&url).bearer_auth(access_token).query(&[
                    ("q", q.as_str()),
                    ("pageSize", "1000"),
                    ("supportsAllDrives", "true"),
                    ("includeItemsFromAllDrives", "true"),
                    (
                        "fields",
                        "nextPageToken,files(id,name,mimeType,size,md5Checksum,modifiedTime,parents,trashed)",
                    ),
                ]);
                if let Some(ref pt) = page_token {
                    req = req.query(&[("pageToken", pt.as_str())]);
                }
                req
            })?;
            let status = resp.status();
            let text = resp
                .text()
                .map_err(|e| CoreError::Storage(format!("Drive files.list read failed: {e}")))?;
            governor.record_transfer(&host, "gdrive list subtree", text.len() as u64);

            if !status.is_success() {
                return Err(CoreError::Storage(format!(
                    "Drive files.list error ({status}): {text}"
                )));
            }

            let page: DriveFilesPage = serde_json::from_str(&text)
                .map_err(|e| CoreError::Storage(format!("invalid Drive files.list JSON: {e}")))?;

            for entry in page.files {
                if entry.trashed {
                    continue;
                }
                let parent_id = entry.parents.first().cloned();
                if entry.mime_type == FOLDER_MIME {
                    if let Ok(safe_id) = sanitize_drive_folder_id(&entry.id) {
                        subtree
                            .folders
                            .insert(safe_id.clone(), (entry.name, parent_id));
                        if visited.insert(safe_id.clone()) {
                            queue.push(safe_id);
                        }
                    }
                    continue;
                }

                if is_supported_audio_name(&entry.name) {
                    subtree.audio_files.push(entry);
                } else if let Some(pid) = parent_id {
                    let lower = entry.name.to_ascii_lowercase();
                    if ALBUM_COVER_NAMES.contains(&lower.as_str())
                        || ARTIST_COVER_NAMES.contains(&lower.as_str())
                    {
                        subtree.images_by_parent.entry(pid).or_default().push(entry);
                    }
                }
            }

            match page.next_page_token {
                Some(pt) if !pt.is_empty() => page_token = Some(pt),
                _ => break,
            }
        }
    }

    Ok(subtree)
}

pub fn download_drive_image(
    client: &reqwest::blocking::Client,
    access_token: &str,
    file_id: &str,
    api_base: &str,
    governor: &NetworkGovernor,
) -> Result<Vec<u8>, CoreError> {
    let safe_id = sanitize_drive_folder_id(file_id)?;
    let url = format!("{api_base}/files/{safe_id}?alt=media&supportsAllDrives=true");
    let host = governor.authorize_url(
        Some(GOOGLE_DRIVE_PLUGIN_ID),
        &url,
        "gdrive download cover",
    )?;
    let resp = send_with_backoff(|| client.get(&url).bearer_auth(access_token))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(CoreError::Storage(format!(
            "Drive cover download error ({status})"
        )));
    }
    let mut limited = resp.take(MAX_IMAGE_BYTES + 1);
    let mut bytes = Vec::new();
    limited
        .read_to_end(&mut bytes)
        .map_err(|e| CoreError::Storage(format!("Drive cover read failed: {e}")))?;
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err(CoreError::Storage("Drive cover exceeds 10 MB limit".into()));
    }
    governor.record_transfer(&host, "gdrive download cover", bytes.len() as u64);
    Ok(bytes)
}

fn parse_rfc3339_unix(raw: Option<&str>) -> i64 {
    let Some(s) = raw else {
        return 0;
    };
    // Parse "YYYY-MM-DDTHH:MM:SS..." into an approximate monotonic unix key for mtime comparison.
    let bytes = s.as_bytes();
    if bytes.len() < 19 {
        return 0;
    }
    let year: i64 = s[0..4].parse().unwrap_or(1970);
    let month: i64 = s[5..7].parse().unwrap_or(1);
    let day: i64 = s[8..10].parse().unwrap_or(1);
    let hour: i64 = s[11..13].parse().unwrap_or(0);
    let min: i64 = s[14..16].parse().unwrap_or(0);
    let sec: i64 = s[17..19].parse().unwrap_or(0);
    ((year - 1970) * 31_557_600)
        + ((month - 1) * 2_629_800)
        + ((day - 1) * 86_400)
        + (hour * 3_600)
        + (min * 60)
        + sec
}

fn pick_priority_image<'a>(
    images: &'a [DriveFileEntry],
    priority: &[&str],
) -> Option<&'a DriveFileEntry> {
    for target in priority {
        if let Some(found) = images
            .iter()
            .find(|img| img.name.eq_ignore_ascii_case(target))
        {
            return Some(found);
        }
    }
    None
}

struct ExistingDriveTrack {
    id: i64,
    remote_md5: Option<String>,
    file_size: i64,
    mtime: i64,
    is_missing: bool,
}

enum DriveWorkItem {
    Unchanged {
        file_name: String,
    },
    RestoreMissing {
        file_name: String,
        track_id: i64,
    },
    Upsert {
        entry: DriveFileEntry,
        existing_id: Option<i64>,
        mtime: i64,
        extracted: ExtractedTrack,
        cover_hash: Option<String>,
        parse_error: Option<String>,
    },
}

fn resolve_drive_artist_dirs(
    tx: &Connection,
    root_folder_id: &str,
    subtree: &DriveSubtree,
    album_to_artist_id: &HashMap<String, i64>,
    client: &reqwest::blocking::Client,
    access_token: &str,
    api_base: &str,
    cover_ctx: &CoverCacheContext,
    governor: &NetworkGovernor,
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

    let mut candidate_dirs: HashMap<i64, Vec<String>> = HashMap::new();
    let mut push_dir = |artist_id: i64, dir_id: String| {
        let entry = candidate_dirs.entry(artist_id).or_default();
        if !entry.contains(&dir_id) {
            entry.push(dir_id);
        }
    };

    // Priority 1: Direct child folders of root_folder_id matching artist names.
    for (folder_id, (folder_name, parent_id)) in &subtree.folders {
        if parent_id.as_deref() == Some(root_folder_id) {
            if let Some(artist_id) = match_artist_dir_name(
                folder_name,
                &exact_name_to_artist,
                &loose_name_to_artists,
                false,
            ) {
                push_dir(artist_id, folder_id.clone());
            }
        }
    }

    // Priority 2: Single-owner top-level folder under root (<Root>/<ArtistDir>/<AlbumDir>/<track>).
    let mut top_dir_owners: HashMap<String, HashSet<i64>> = HashMap::new();
    for file in &subtree.audio_files {
        let Some(album_dir_id) = file.parents.first() else {
            continue;
        };
        let Some(&artist_id) = album_to_artist_id.get(album_dir_id) else {
            continue;
        };
        // Walk up parent chain to find direct child of root_folder_id.
        let mut chain = Vec::new();
        let mut cur = Some(album_dir_id.as_str());
        let mut guard = 0;
        while let Some(cid) = cur {
            if cid == root_folder_id || guard > 32 {
                break;
            }
            chain.push(cid.to_string());
            cur = subtree
                .folders
                .get(cid)
                .and_then(|(_, p)| p.as_deref());
            guard += 1;
        }
        if cur == Some(root_folder_id) && chain.len() >= 2 {
            if let Some(top_dir_id) = chain.last() {
                top_dir_owners
                    .entry(top_dir_id.clone())
                    .or_default()
                    .insert(artist_id);
            }
        }
    }
    for (top_dir_id, owners) in top_dir_owners {
        if owners.len() == 1 {
            if let Some(&sole_id) = owners.iter().next() {
                push_dir(sole_id, top_dir_id);
            }
        }
    }

    let mut upd = tx.prepare_cached("UPDATE artists SET cover_hash = ?1 WHERE id = ?2")?;
    for (artist_id, _name_norm, current_hash) in artists {
        let Some(dirs) = candidate_dirs.get(&artist_id) else {
            continue;
        };
        let mut found_hash: Option<String> = None;
        for dir_id in dirs {
            if let Some(images) = subtree.images_by_parent.get(dir_id) {
                if let Some(img) = pick_priority_image(images, ARTIST_COVER_NAMES) {
                    if let Ok(bytes) =
                        download_drive_image(client, access_token, &img.id, api_base, governor)
                    {
                        if let Some(hash) = cover_ctx.ensure_cached(&bytes) {
                            found_hash = Some(hash);
                            break;
                        }
                    }
                }
            }
        }
        // Only update when a Drive artist folder image is found (preserve existing local/other cover).
        if let Some(new_hash) = found_hash {
            if current_hash.as_deref() != Some(new_hash.as_str()) {
                upd.execute(params![new_hash, artist_id])?;
            }
        }
    }

    Ok(())
}

/// Synchronizes all linked Google Drive music folders (`files.list` + header-only `lofty` probing + `changes.list` delta sync).
pub fn sync_gdrive_libraries<F>(
    conn: &mut Connection,
    access_token: &str,
    api_base: &str,
    cover_cache_dir: &Path,
    governor: Arc<NetworkGovernor>,
    force_full: bool,
    mut on_progress: F,
) -> Result<ScanSummary, CoreError>
where
    F: FnMut(ScanProgress),
{
    let gdrive_folders: Vec<(i64, String, Option<String>)> = {
        let mut stmt = conn.prepare(
            "SELECT id, remote_id, changes_page_token
             FROM music_folders
             WHERE source_kind = 'gdrive' AND remote_id IS NOT NULL
             ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    let mut summary = ScanSummary {
        total_files: 0,
        added: 0,
        updated: 0,
        unchanged: 0,
        relinked: 0,
        marked_missing: 0,
        errors: 0,
    };
    if gdrive_folders.is_empty() {
        return Ok(summary);
    }

    let client = build_drive_http_client()?;
    let cover_ctx = CoverCacheContext::new(cover_cache_dir);
    let now = now_unix_secs();

    for (folder_id, remote_root_id, stored_token) in gdrive_folders {
        let next_token = if !force_full {
            if let Some(ref tok) = stored_token {
                let (changes, new_tok) =
                    list_drive_changes(&client, access_token, tok, api_base, &governor)?;
                if changes.is_empty() {
                    let active_count: usize = conn
                        .query_row(
                            "SELECT COUNT(*) FROM tracks WHERE folder_id = ?1 AND is_missing = 0",
                            [folder_id],
                            |r| r.get::<_, i64>(0),
                        )
                        .unwrap_or(0)
                        .max(0) as usize;
                    conn.execute(
                        "UPDATE music_folders SET changes_page_token = ?1, last_scanned_at = ?2 WHERE id = ?3",
                        params![new_tok, now, folder_id],
                    )?;
                    summary.total_files += active_count;
                    summary.unchanged += active_count;
                    continue;
                }
                new_tok
            } else {
                get_start_page_token(&client, access_token, api_base, &governor)?
            }
        } else {
            get_start_page_token(&client, access_token, api_base, &governor)?
        };

        let subtree =
            crawl_drive_subtree(&client, access_token, &remote_root_id, api_base, &governor)?;
        let total_in_folder = subtree.audio_files.len();
        summary.total_files += total_in_folder;

        let mut existing_by_remote: HashMap<String, ExistingDriveTrack> = HashMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, remote_id, remote_md5, file_size, mtime, is_missing
                 FROM tracks
                 WHERE source_kind = 'gdrive' AND folder_id = ?1 AND remote_id IS NOT NULL",
            )?;
            let rows = stmt.query_map([folder_id], |r| {
                Ok((
                    r.get::<_, String>(1)?,
                    ExistingDriveTrack {
                        id: r.get(0)?,
                        remote_md5: r.get(2)?,
                        file_size: r.get(3)?,
                        mtime: r.get(4)?,
                        is_missing: r.get::<_, i64>(5)? != 0,
                    },
                ))
            })?;
            for row in rows {
                let (rid, entry) = row?;
                existing_by_remote.insert(rid, entry);
            }
        }

        let seen_remote_ids: HashSet<String> =
            subtree.audio_files.iter().map(|f| f.id.clone()).collect();

        // Pre-cache album folder cover images (1 download per album folder).
        let album_folder_covers: Mutex<HashMap<String, String>> = Mutex::new(HashMap::new());
        {
            let unique_parents: HashSet<&str> = subtree
                .audio_files
                .iter()
                .filter_map(|f| f.parents.first().map(String::as_str))
                .collect();
            for pid in unique_parents {
                if let Some(imgs) = subtree.images_by_parent.get(pid) {
                    if let Some(img) = pick_priority_image(imgs, ALBUM_COVER_NAMES) {
                        if let Ok(bytes) = download_drive_image(
                            &client,
                            access_token,
                            &img.id,
                            api_base,
                            &governor,
                        ) {
                            if let Some(hash) = cover_ctx.ensure_cached(&bytes) {
                                if let Ok(mut map) = album_folder_covers.lock() {
                                    map.insert(pid.to_string(), hash);
                                }
                            }
                        }
                    }
                }
            }
        }

        let probed_embedded_folders: Mutex<HashSet<String>> = Mutex::new(HashSet::new());
        let next_idx = AtomicUsize::new(0);
        let worker_count = if total_in_folder < 4 { 1 } else { 3 };
        let audio_files = &subtree.audio_files;
        let folders_map = &subtree.folders;

        let mut album_to_artist_id: HashMap<String, i64> = HashMap::new();

        std::thread::scope(|scope| -> Result<(), CoreError> {
            let (tx_chan, rx_chan) = mpsc::sync_channel::<DriveWorkItem>(worker_count * 8);

            for _ in 0..worker_count {
                let sender = tx_chan.clone();
                let next_ref = &next_idx;
                let existing_ref = &existing_by_remote;
                let cover_ctx_ref = &cover_ctx;
                let folder_covers_ref = &album_folder_covers;
                let embedded_ref = &probed_embedded_folders;
                let client_ref = &client;
                let governor_ref = Arc::clone(&governor);

                scope.spawn(move || loop {
                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                    if i >= audio_files.len() {
                        break;
                    }
                    let entry = &audio_files[i];
                    let file_size = entry.size.unwrap_or(0) as i64;
                    let mtime = parse_rfc3339_unix(entry.modified_time.as_deref());

                    if let Some(existing) = existing_ref.get(&entry.id) {
                        let same_md5 = match (existing.remote_md5.as_deref(), entry.md5_checksum.as_deref()) {
                            (Some(a), Some(b)) => a == b,
                            _ => existing.file_size == file_size && existing.mtime == mtime,
                        };
                        if same_md5 {
                            let item = if existing.is_missing {
                                DriveWorkItem::RestoreMissing {
                                    file_name: entry.name.clone(),
                                    track_id: existing.id,
                                }
                            } else {
                                DriveWorkItem::Unchanged {
                                    file_name: entry.name.clone(),
                                }
                            };
                            if sender.send(item).is_err() {
                                break;
                            }
                            continue;
                        }
                    }

                    let parent_id = entry.parents.first().cloned().unwrap_or_default();
                    let parent_name = folders_map
                        .get(&parent_id)
                        .map(|(n, _)| n.as_str())
                        .unwrap_or("Unknown Album");

                    let folder_cover_hash = folder_covers_ref
                        .lock()
                        .ok()
                        .and_then(|m| m.get(&parent_id).cloned());
                    let should_read_embedded = if folder_cover_hash.is_some() {
                        false
                    } else {
                        embedded_ref
                            .lock()
                            .map(|mut set| set.insert(parent_id.clone()))
                            .unwrap_or(false)
                    };

                    let media_url = format!(
                        "{api_base}/files/{}?alt=media&supportsAllDrives=true",
                        entry.id
                    );
                    let reader = HttpRangeReader::new(
                        client_ref.clone(),
                        media_url,
                        access_token.to_string(),
                        entry.size.unwrap_or(0),
                        Arc::clone(&governor_ref),
                    );
                    let (extracted, parse_error) = extract_track_metadata_from_reader(
                        reader,
                        &entry.name,
                        parent_name,
                        should_read_embedded,
                    );

                    let cover_hash = if folder_cover_hash.is_some() {
                        folder_cover_hash
                    } else if let Some(ref bytes) = extracted.cover_bytes {
                        let cached = cover_ctx_ref.ensure_cached(bytes);
                        if let Some(ref h) = cached {
                            if let Ok(mut map) = folder_covers_ref.lock() {
                                map.entry(parent_id.clone()).or_insert_with(|| h.clone());
                            }
                        }
                        cached
                    } else {
                        None
                    };

                    let item = DriveWorkItem::Upsert {
                        entry: entry.clone(),
                        existing_id: existing_ref.get(&entry.id).map(|e| e.id),
                        mtime,
                        extracted,
                        cover_hash,
                        parse_error,
                    };
                    if sender.send(item).is_err() {
                        break;
                    }
                });
            }
            drop(tx_chan);

            let tx = conn.transaction()?;

            for (rid, row) in &existing_by_remote {
                if !seen_remote_ids.contains(rid) && !row.is_missing {
                    let mut stmt = tx.prepare_cached(
                        "UPDATE tracks SET is_missing = 1, missing_since = ?1 WHERE id = ?2",
                    )?;
                    stmt.execute(params![now, row.id])?;
                    summary.marked_missing += 1;
                }
            }

            let mut artist_cache: HashMap<String, i64> = {
                let mut stmt = tx.prepare("SELECT name_norm, id FROM artists")?;
                let rows =
                    stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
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

            for (idx, item) in rx_chan.into_iter().enumerate() {
                match item {
                    DriveWorkItem::Unchanged { file_name } => {
                        if idx % 20 == 0 || idx + 1 == total_in_folder {
                            on_progress(ScanProgress {
                                scanned: idx + 1,
                                total: total_in_folder,
                                current_file: file_name,
                            });
                        }
                        summary.unchanged += 1;
                    }
                    DriveWorkItem::RestoreMissing {
                        file_name,
                        track_id,
                    } => {
                        if idx % 20 == 0 || idx + 1 == total_in_folder {
                            on_progress(ScanProgress {
                                scanned: idx + 1,
                                total: total_in_folder,
                                current_file: file_name,
                            });
                        }
                        let mut stmt = tx.prepare_cached(
                            "UPDATE tracks SET is_missing = 0, missing_since = NULL WHERE id = ?1",
                        )?;
                        stmt.execute([track_id])?;
                        summary.unchanged += 1;
                    }
                    DriveWorkItem::Upsert {
                        entry,
                        existing_id,
                        mtime,
                        extracted,
                        cover_hash,
                        parse_error,
                    } => {
                        if idx % 20 == 0 || idx + 1 == total_in_folder {
                            on_progress(ScanProgress {
                                scanned: idx + 1,
                                total: total_in_folder,
                                current_file: entry.name.clone(),
                            });
                        }
                        if parse_error.is_some() {
                            summary.errors += 1;
                        }

                        let virtual_path = format!("gdrive://{}", entry.id);
                        let file_size = entry.size.unwrap_or(0) as i64;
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
                        if let Some(pid) = entry.parents.first() {
                            album_to_artist_id.insert(pid.clone(), album_artist_id);
                        }

                        let album_id = ensure_album_cached(
                            &tx,
                            &mut album_cache,
                            &extracted.album,
                            album_artist_id,
                            extracted.year,
                            cover_hash.as_deref(),
                            extracted.is_compilation,
                        )?;

                        if let Some(id) = existing_id {
                            let mut stmt = tx.prepare_cached(
                                "UPDATE tracks SET
                                    folder_id = ?1, album_id = ?2, artist_id = ?3, path = ?4,
                                    file_size = ?5, mtime = ?6, is_missing = 0, missing_since = NULL,
                                    title = ?7, genre = ?8, codec = ?9, bitrate_kbps = ?10,
                                    sample_rate = ?11, channels = ?12, track_number = ?13, disc_number = ?14,
                                    duration_ms = ?15, replaygain_track_db = ?16, replaygain_track_peak = ?17,
                                    replaygain_album_db = ?18, replaygain_album_peak = ?19,
                                    source_kind = 'gdrive', remote_id = ?20, remote_md5 = ?21
                                 WHERE id = ?22",
                            )?;
                            stmt.execute(params![
                                folder_id,
                                album_id,
                                track_artist_id,
                                virtual_path,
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
                                entry.id,
                                entry.md5_checksum,
                                id,
                            ])?;
                            upsert_fts_track(
                                &tx,
                                id,
                                &extracted.title,
                                &extracted.artist,
                                &extracted.album,
                                extracted.genre.as_deref(),
                                true,
                            )?;
                            summary.updated += 1;
                        } else {
                            let mut stmt = tx.prepare_cached(
                                "INSERT INTO tracks (
                                    folder_id, album_id, artist_id, path, path_norm, file_size, mtime,
                                    is_missing, missing_since, title, genre, codec, bitrate_kbps,
                                    sample_rate, channels, track_number, disc_number, duration_ms,
                                    replaygain_track_db, replaygain_track_peak, replaygain_album_db,
                                    replaygain_album_peak, play_count, is_favourite, added_at,
                                    source_kind, remote_id, remote_md5
                                ) VALUES (
                                    ?1, ?2, ?3, ?4, ?4, ?5, ?6,
                                    0, NULL, ?7, ?8, ?9, ?10,
                                    ?11, ?12, ?13, ?14, ?15,
                                    ?16, ?17, ?18, ?19, 0, 0, ?20,
                                    'gdrive', ?21, ?22
                                )",
                            )?;
                            stmt.execute(params![
                                folder_id,
                                album_id,
                                track_artist_id,
                                virtual_path,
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
                                entry.id,
                                entry.md5_checksum,
                            ])?;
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
            }

            // Ensure album_to_artist_id also covers unchanged tracks for artist PFP resolution.
            for file in &subtree.audio_files {
                if let Some(pid) = file.parents.first() {
                    if !album_to_artist_id.contains_key(pid) {
                        if let Ok(aid) = tx.query_row(
                            "SELECT al.artist_id FROM tracks t JOIN albums al ON al.id = t.album_id WHERE t.remote_id = ?1",
                            [&file.id],
                            |r| r.get::<_, i64>(0),
                        ) {
                            album_to_artist_id.insert(pid.clone(), aid);
                        }
                    }
                }
            }

            resolve_drive_artist_dirs(
                &tx,
                &remote_root_id,
                &subtree,
                &album_to_artist_id,
                &client,
                access_token,
                api_base,
                &cover_ctx,
                &governor,
            )?;

            tx.execute(
                "UPDATE music_folders SET changes_page_token = ?1, last_scanned_at = ?2 WHERE id = ?3",
                params![next_token, now, folder_id],
            )?;
            tx.commit()?;
            Ok(())
        })?;
    }

    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{
        add_gdrive_folder, get_albums, get_artist_detail, get_artists, get_tracks, open_database,
        search_library,
    };
    use crate::plugins::default_plugin_allowlists;
    use std::io::Write;
    use std::net::TcpListener;
    use std::time::UNIX_EPOCH;

    fn build_large_wav_with_info(payload_bytes: usize) -> Vec<u8> {
        // Build a valid RIFF WAVE file with PCM audio followed by a LIST/INFO chunk so
        // we verify Range probing without downloading the entire file. Wait: placing
        // LIST/INFO *before* `data` tests header-only reads!
        let mut info = Vec::new();
        info.extend_from_slice(b"INFO");
        let add_tag = |dst: &mut Vec<u8>, fourcc: &[u8; 4], val: &str| {
            let mut txt = val.as_bytes().to_vec();
            txt.push(0);
            if txt.len() % 2 == 1 {
                txt.push(0);
            }
            dst.extend_from_slice(fourcc);
            dst.extend_from_slice(&(txt.len() as u32).to_le_bytes());
            dst.extend_from_slice(&txt);
        };
        add_tag(&mut info, b"INAM", "Airbag");
        add_tag(&mut info, b"IART", "Radiohead");
        add_tag(&mut info, b"IPRD", "OK Computer");

        let fmt_chunk: Vec<u8> = vec![
            1, 0, // PCM
            2, 0, // stereo
            0x44, 0xAC, 0, 0, // 44100 Hz
            0x10, 0xB1, 2, 0, // byte rate
            4, 0, // block align
            16, 0, // bits per sample
        ];

        let data_len = payload_bytes as u32;
        let riff_size = 4 + (8 + fmt_chunk.len() as u32) + (8 + info.len() as u32) + (8 + data_len);

        let mut wav = Vec::with_capacity(riff_size as usize + 8);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&riff_size.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&(fmt_chunk.len() as u32).to_le_bytes());
        wav.extend_from_slice(&fmt_chunk);
        wav.extend_from_slice(b"LIST");
        wav.extend_from_slice(&(info.len() as u32).to_le_bytes());
        wav.extend_from_slice(&info);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        wav.resize(wav.len() + payload_bytes, 0);
        wav
    }

    fn make_solid_jpg(rgb: [u8; 3]) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(8, 8, image::Rgb(rgb));
        let mut cursor = std::io::Cursor::new(Vec::new());
        img.write_to(&mut cursor, image::ImageFormat::Jpeg).unwrap();
        cursor.into_inner()
    }

    #[test]
    fn http_range_reader_fetches_only_header_blocks_and_extracts_wav_tags() {
        let wav = Arc::new(build_large_wav_with_info(600_000));
        let wav_len = wav.len() as u64;
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let wav_srv = Arc::clone(&wav);

        std::thread::spawn(move || {
            for stream in server.incoming().flatten() {
                let mut s = stream;
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let range_line = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                    .unwrap_or("");
                let (start, end) = if let Some(spec) = range_line.split("bytes=").nth(1) {
                    let parts: Vec<&str> = spec.trim().split('-').collect();
                    let st = parts[0].parse::<usize>().unwrap_or(0);
                    let en = parts
                        .get(1)
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(wav_srv.len() - 1)
                        .min(wav_srv.len() - 1);
                    (st, en)
                } else {
                    (0, wav_srv.len() - 1)
                };
                let slice = &wav_srv[start..=end];
                let header = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    wav_srv.len(),
                    slice.len()
                );
                let _ = s.write_all(header.as_bytes());
                let _ = s.write_all(slice);
                let _ = s.flush();
            }
        });

        let mut allowlists = default_plugin_allowlists();
        allowlists.insert(
            GOOGLE_DRIVE_PLUGIN_ID.to_string(),
            vec!["127.0.0.1".to_string()],
        );
        let governor = Arc::new(NetworkGovernor::new(false, allowlists));
        let client = build_drive_http_client().unwrap();
        let mut reader = HttpRangeReader::new(
            client,
            format!("http://127.0.0.1:{port}/files/wav1?alt=media"),
            "tok".into(),
            wav_len,
            governor,
        );

        let (extracted, err) =
            extract_track_metadata_from_reader(&mut reader, "01 - Airbag.wav", "OK Computer", false);
        assert!(err.is_none(), "unexpected probe error: {err:?}");
        assert_eq!(extracted.title, "Airbag");
        assert_eq!(extracted.artist, "Radiohead");
        assert_eq!(extracted.album, "OK Computer");
        assert!(
            reader.bytes_fetched() < wav_len,
            "expected header-only probe (< {wav_len}), fetched {}",
            reader.bytes_fetched()
        );
    }

    #[test]
    fn sync_gdrive_libraries_full_scan_artist_cover_and_delta_sync_against_mock_server() {
        let wav = Arc::new(build_large_wav_with_info(200_000));
        let artist_jpg = Arc::new(make_solid_jpg([220, 40, 40]));
        let album_jpg = Arc::new(make_solid_jpg([40, 40, 220]));

        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let base_url = format!("http://127.0.0.1:{port}");
        let delta_mode = Arc::new(Mutex::new(0usize)); // 0=empty, 1=trashed
        let probe_hits = Arc::new(AtomicUsize::new(0));

        let wav_srv = Arc::clone(&wav);
        let artist_srv = Arc::clone(&artist_jpg);
        let album_srv = Arc::clone(&album_jpg);
        let delta_srv = Arc::clone(&delta_mode);
        let hits_srv = Arc::clone(&probe_hits);

        std::thread::spawn(move || {
            for stream in server.incoming().flatten() {
                let mut s = stream;
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let first = req.lines().next().unwrap_or("");
                let target = first.split_whitespace().nth(1).unwrap_or("/");

                if target.starts_with("/changes/startPageToken") {
                    let body = r#"{"startPageToken":"tok_1"}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(resp.as_bytes());
                } else if target.starts_with("/changes?") {
                    let mode = *delta_srv.lock().unwrap();
                    let body = if mode == 0 {
                        r#"{"newStartPageToken":"tok_2","changes":[]}"#
                    } else {
                        r#"{"newStartPageToken":"tok_3","changes":[{"removed":true,"file":{"id":"trk_1","name":"01.wav"}}]}"#
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(resp.as_bytes());
                } else if target.starts_with("/files?") {
                    let mode = *delta_srv.lock().unwrap();
                    let body = if req.contains("root_music") {
                        r#"{"files":[{"id":"art_rh","name":"Radiohead","mimeType":"application/vnd.google-apps.folder","parents":["root_music"]}]}"#.to_string()
                    } else if req.contains("art_rh") {
                        r#"{"files":[{"id":"alb_okc","name":"OK Computer","mimeType":"application/vnd.google-apps.folder","parents":["art_rh"]},{"id":"img_rh","name":"cover.jpg","mimeType":"image/jpeg","size":"100","parents":["art_rh"]}]}"#.to_string()
                    } else if req.contains("alb_okc") {
                        if mode == 0 {
                            format!(
                                r#"{{"files":[{{"id":"img_okc","name":"cover.jpg","mimeType":"image/jpeg","size":"100","parents":["alb_okc"]}},{{"id":"trk_1","name":"01 - Airbag.wav","mimeType":"audio/wav","size":"{}","md5Checksum":"abc123","parents":["alb_okc"]}}]}}"#,
                                wav_srv.len()
                            )
                        } else {
                            r#"{"files":[{"id":"img_okc","name":"cover.jpg","mimeType":"image/jpeg","size":"100","parents":["alb_okc"]}]}"#.to_string()
                        }
                    } else {
                        r#"{"files":[]}"#.to_string()
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(resp.as_bytes());
                } else if target.starts_with("/files/img_rh") {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        artist_srv.len()
                    );
                    let _ = s.write_all(header.as_bytes());
                    let _ = s.write_all(&artist_srv);
                } else if target.starts_with("/files/img_okc") {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        album_srv.len()
                    );
                    let _ = s.write_all(header.as_bytes());
                    let _ = s.write_all(&album_srv);
                } else if target.starts_with("/files/trk_1") {
                    hits_srv.fetch_add(1, Ordering::Relaxed);
                    let header = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        wav_srv.len() - 1,
                        wav_srv.len(),
                        wav_srv.len()
                    );
                    let _ = s.write_all(header.as_bytes());
                    let _ = s.write_all(&wav_srv);
                } else {
                    let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                }
                let _ = s.flush();
            }
        });

        let temp_dir = std::env::temp_dir().join(format!(
            "tonedeaf_gdrive_sync_test_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let mut conn = open_database(&temp_dir.join("library.db")).unwrap();
        let cover_dir = temp_dir.join("covers");
        add_gdrive_folder(&conn, "root_music", "My Drive / Music").unwrap();

        let mut allowlists = default_plugin_allowlists();
        allowlists.insert(
            GOOGLE_DRIVE_PLUGIN_ID.to_string(),
            vec!["127.0.0.1".to_string()],
        );
        let governor = Arc::new(NetworkGovernor::new(false, allowlists));

        let artist_hash =
            crate::library::ensure_cover_cached(&artist_jpg, &cover_dir).unwrap();
        let album_hash = crate::library::ensure_cover_cached(&album_jpg, &cover_dir).unwrap();

        // 1. Full scan
        let s1 = sync_gdrive_libraries(
            &mut conn,
            "tok",
            &base_url,
            &cover_dir,
            Arc::clone(&governor),
            false,
            |_| {},
        )
        .unwrap();
        assert_eq!(s1.added, 1);

        let albums = get_albums(&conn, 0, 10, "title").unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].title, "OK Computer");
        assert_eq!(albums[0].source_kind, "gdrive");
        assert_eq!(albums[0].cover_hash.as_deref(), Some(album_hash.as_str()));

        let artists = get_artists(&conn, 0, 10).unwrap();
        assert_eq!(artists.len(), 1);
        assert_eq!(artists[0].name, "Radiohead");
        assert_eq!(artists[0].cover_hash.as_deref(), Some(artist_hash.as_str()));
        let detail = get_artist_detail(&conn, artists[0].id).unwrap().unwrap();
        assert_eq!(detail.artist.cover_hash.as_deref(), Some(artist_hash.as_str()));

        let tracks = get_tracks(&conn, 0, 10, false, "title", "asc").unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].source_kind, "gdrive");
        assert_eq!(tracks[0].remote_id.as_deref(), Some("trk_1"));
        assert_eq!(tracks[0].cache_state, "remote");
        assert_eq!(tracks[0].path, "gdrive://trk_1");

        let search = search_library(&conn, "Air", 10).unwrap();
        assert_eq!(search.tracks.len(), 1);

        // 2. Empty delta sync -> zero track probe hits!
        let hits_before_delta = probe_hits.load(Ordering::Relaxed);
        let s2 = sync_gdrive_libraries(
            &mut conn,
            "tok",
            &base_url,
            &cover_dir,
            Arc::clone(&governor),
            false,
            |_| {},
        )
        .unwrap();
        assert_eq!(s2.unchanged, 1);
        assert_eq!(probe_hits.load(Ordering::Relaxed), hits_before_delta);

        // 3. Delta with removed file -> marks track missing.
        *delta_mode.lock().unwrap() = 1;
        let s3 = sync_gdrive_libraries(
            &mut conn,
            "tok",
            &base_url,
            &cover_dir,
            Arc::clone(&governor),
            false,
            |_| {},
        )
        .unwrap();
        assert_eq!(s3.marked_missing, 1);
        assert!(get_tracks(&conn, 0, 10, false, "title", "asc")
            .unwrap()
            .is_empty());

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
