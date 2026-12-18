use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header::{AUTHORIZATION, RANGE};
use symphonia::core::io::MediaSource;
use tonedeaf_core::traits::CoreError;

pub const CLOUD_BLOCK_SIZE: usize = 64 * 1024;
pub const PREWARM_HEAD_BYTES: usize = 2 * 1024 * 1024;
const METADATA_FLUSH_INTERVAL_BLOCKS: usize = 16; // 1 MB

static CLOUD_HTTP_CLIENT: OnceLock<Client> = OnceLock::new();

fn shared_http_client() -> Result<&'static Client, CoreError> {
    if let Some(client) = CLOUD_HTTP_CLIENT.get() {
        return Ok(client);
    }
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .tcp_nodelay(true)
        .tcp_keepalive(Duration::from_secs(30))
        .pool_idle_timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| CoreError::Audio(format!("failed to build cloud HTTP client: {e}")))?;
    let _ = CLOUD_HTTP_CLIENT.set(client);
    Ok(CLOUD_HTTP_CLIENT.get().expect("client initialized"))
}

#[derive(Debug, Clone)]
pub struct CloudStreamSpec {
    pub remote_id: String,
    pub url: String,
    pub file_size: u64,
    pub extension: String,
    pub cache_dir: PathBuf,
    pub offline_mode: bool,
    pub access_token: String,
}

pub trait CloudMediaResolver: Send + Sync {
    fn resolve(&self, uri: &str) -> Result<CloudStreamSpec, CoreError>;
    fn access_token(&self, force_refresh: bool) -> Result<String, CoreError>;
    fn record_bytes(&self, bytes: u64);
    fn on_cache_progress(&self, remote_id: &str, cached_bytes: u64, local_path: &Path);
    fn on_cache_complete(&self, remote_id: &str, file_size: u64, local_path: &Path);
}

struct BlockState {
    downloaded: Vec<bool>,
    urgent_block: Option<usize>,
    last_error: Option<String>,
    closed: bool,
    promoted: bool,
}

struct SharedStreamState {
    part_path: PathBuf,
    map_path: PathBuf,
    complete_path: PathBuf,
    file_size: u64,
    total_blocks: usize,
    url: String,
    remote_id: String,
    offline_mode: bool,
    resolver: Arc<dyn CloudMediaResolver>,
    token: Mutex<String>,
    blocks: Mutex<BlockState>,
    cv: Condvar,
    file_lock: Mutex<()>,
    prefetch_cursor: AtomicU64,
    buffering_flag: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    cached_bytes: AtomicU64,
}

pub struct RangeCachedMediaSource {
    shared: Arc<SharedStreamState>,
    read_file: Option<File>,
    pos: u64,
}

pub fn complete_cache_path(cache_dir: &Path, remote_id: &str, extension: &str) -> PathBuf {
    let ext = extension.trim().trim_start_matches('.');
    let ext = if ext.is_empty() { "flac" } else { ext };
    cache_dir.join(format!("{remote_id}.{ext}"))
}

pub fn part_cache_path(cache_dir: &Path, remote_id: &str) -> PathBuf {
    cache_dir.join(format!("{remote_id}.part"))
}

pub fn map_cache_path(cache_dir: &Path, remote_id: &str) -> PathBuf {
    cache_dir.join(format!("{remote_id}.map"))
}

fn load_block_bitmap(map_path: &Path, total_blocks: usize) -> Vec<bool> {
    if let Ok(bytes) = fs::read(map_path) {
        if bytes.len() == total_blocks {
            return bytes.into_iter().map(|b| b == 1).collect();
        }
    }
    vec![false; total_blocks]
}

fn save_block_bitmap(map_path: &Path, bitmap: &[bool]) {
    let raw: Vec<u8> = bitmap.iter().map(|b| u8::from(*b)).collect();
    let tmp = map_path.with_extension("map.tmp");
    if fs::write(&tmp, &raw).is_ok() {
        let _ = fs::rename(&tmp, map_path);
    }
}

fn count_cached_bytes(bitmap: &[bool], file_size: u64) -> u64 {
    let mut sum = 0u64;
    for (idx, present) in bitmap.iter().enumerate() {
        if *present {
            let start = (idx as u64) * (CLOUD_BLOCK_SIZE as u64);
            let end = (start + CLOUD_BLOCK_SIZE as u64).min(file_size);
            sum += end.saturating_sub(start);
        }
    }
    sum
}

fn ensure_part_file(part_path: &Path, file_size: u64) -> io::Result<()> {
    if let Some(parent) = part_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(part_path)?;
    if file.metadata()?.len() != file_size {
        file.set_len(file_size)?;
    }
    Ok(())
}

fn open_range_response(
    shared: &SharedStreamState,
    byte_start: u64,
    byte_end: u64,
) -> Result<(reqwest::blocking::Response, u16), String> {
    let client = shared_http_client().map_err(|e| e.to_string())?;
    let range_header = format!("bytes={byte_start}-{byte_end}");
    let mut refreshed_auth = false;
    let backoff_ms = [200u64, 500, 1200];

    for attempt in 0..=backoff_ms.len() {
        if shared.cancel.load(Ordering::Acquire) {
            return Err("stream cancelled".to_string());
        }

        let token = shared
            .token
            .lock()
            .map_err(|_| "token lock poisoned".to_string())?
            .clone();

        let resp = client
            .get(&shared.url)
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .header(RANGE, &range_header)
            .send();

        match resp {
            Ok(r) => {
                let status = r.status().as_u16();
                if status == 401 && !refreshed_auth {
                    refreshed_auth = true;
                    match shared.resolver.access_token(true) {
                        Ok(new_tok) => {
                            if let Ok(mut guard) = shared.token.lock() {
                                *guard = new_tok;
                            }
                            continue;
                        }
                        Err(e) => return Err(format!("Google Drive authentication failed: {e}")),
                    }
                }
                if (status == 429 || status == 503 || status == 500 || status == 502 || status == 504)
                    && attempt < backoff_ms.len()
                {
                    thread::sleep(Duration::from_millis(backoff_ms[attempt]));
                    continue;
                }
                if status != 206 && status != 200 {
                    return Err(format!(
                        "Google Drive HTTP {status} while opening range {byte_start}-{byte_end}"
                    ));
                }
                return Ok((r, status));
            }
            Err(e) => {
                if attempt < backoff_ms.len() {
                    thread::sleep(Duration::from_millis(backoff_ms[attempt]));
                    continue;
                }
                return Err(format!("Google Drive network error: {e}"));
            }
        }
    }

    Err("exhausted retries opening Google Drive range stream".to_string())
}

fn try_promote_complete(shared: &SharedStreamState) {
    let should_promote = {
        let mut guard = match shared.blocks.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if guard.promoted || guard.downloaded.iter().any(|b| !*b) {
            return;
        }
        guard.promoted = true;
        true
    };

    if !should_promote || shared.complete_path.exists() {
        return;
    }

    let tmp_path = shared.complete_path.with_extension("audio.tmp");
    let copy_ok = {
        let _file_guard = match shared.file_lock.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        fs::copy(&shared.part_path, &tmp_path).is_ok()
            && fs::rename(&tmp_path, &shared.complete_path).is_ok()
    };

    if copy_ok {
        shared
            .resolver
            .on_cache_complete(&shared.remote_id, shared.file_size, &shared.complete_path);
    } else {
        let _ = fs::remove_file(&tmp_path);
        if let Ok(mut guard) = shared.blocks.lock() {
            guard.promoted = false;
        }
    }
}

fn read_exact_or_eof(
    reader: &mut impl Read,
    buf: &mut [u8],
    cancel: &AtomicBool,
) -> Result<usize, String> {
    let mut filled = 0usize;
    while filled < buf.len() {
        if cancel.load(Ordering::Acquire) {
            return Err("stream cancelled".to_string());
        }
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("stream read error: {e}")),
        }
    }
    Ok(filled)
}

fn stream_worker(shared: Arc<SharedStreamState>) {
    let mut write_file = match OpenOptions::new()
        .read(true)
        .write(true)
        .open(&shared.part_path)
    {
        Ok(f) => f,
        Err(e) => {
            if let Ok(mut guard) = shared.blocks.lock() {
                guard.last_error = Some(format!("failed opening part file: {e}"));
                shared.cv.notify_all();
            }
            return;
        }
    };

    let mut chunk_buf = vec![0u8; CLOUD_BLOCK_SIZE];
    let mut blocks_since_flush = 0usize;

    loop {
        if shared.cancel.load(Ordering::Acquire) {
            break;
        }

        let range_blocks = {
            let guard = match shared.blocks.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            if guard.closed {
                break;
            }
            let cursor_block = ((shared.prefetch_cursor.load(Ordering::Acquire) as usize)
                / CLOUD_BLOCK_SIZE)
                .min(shared.total_blocks.saturating_sub(1));

            let start_block = guard
                .urgent_block
                .filter(|&u| u < shared.total_blocks && !guard.downloaded[u])
                .or_else(|| (cursor_block..shared.total_blocks).find(|&i| !guard.downloaded[i]))
                .or_else(|| (0..cursor_block).find(|&i| !guard.downloaded[i]));

            let Some(start) = start_block else {
                break;
            };
            let end_exclusive = (start..shared.total_blocks)
                .find(|&i| guard.downloaded[i])
                .unwrap_or(shared.total_blocks);
            (start, end_exclusive)
        };

        let (start_block, end_block) = range_blocks;
        let byte_start = (start_block as u64) * (CLOUD_BLOCK_SIZE as u64);
        let byte_end =
            ((end_block as u64) * (CLOUD_BLOCK_SIZE as u64) - 1).min(shared.file_size - 1);

        let (mut resp, status) = match open_range_response(&shared, byte_start, byte_end) {
            Ok(res) => res,
            Err(err) => {
                if let Ok(mut guard) = shared.blocks.lock() {
                    guard.last_error = Some(err);
                    shared.cv.notify_all();
                }
                break;
            }
        };

        // If server ignored Range and returned 200 OK from byte 0, skip up to byte_start.
        if status == 200 && byte_start > 0 {
            let mut remaining_skip = byte_start;
            while remaining_skip > 0 {
                if shared.cancel.load(Ordering::Acquire) {
                    break;
                }
                let to_skip = (remaining_skip as usize).min(chunk_buf.len());
                match resp.read(&mut chunk_buf[..to_skip]) {
                    Ok(0) => break,
                    Ok(n) => remaining_skip -= n as u64,
                    Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        }

        for block_idx in start_block..end_block {
            if shared.cancel.load(Ordering::Acquire) {
                break;
            }

            let retarget = {
                let guard = match shared.blocks.lock() {
                    Ok(g) => g,
                    Err(_) => break,
                };
                if guard.closed {
                    break;
                }
                guard
                    .urgent_block
                    .is_some_and(|u| u < block_idx || u > block_idx.saturating_add(4))
            };
            if retarget {
                break;
            }

            let block_offset = (block_idx as u64) * (CLOUD_BLOCK_SIZE as u64);
            let expected_len =
                ((block_offset + CLOUD_BLOCK_SIZE as u64).min(shared.file_size) - block_offset)
                    as usize;

            let got = match read_exact_or_eof(&mut resp, &mut chunk_buf[..expected_len], &shared.cancel) {
                Ok(n) => n,
                Err(err) => {
                    if let Ok(mut guard) = shared.blocks.lock() {
                        if !shared.cancel.load(Ordering::Acquire) {
                            guard.last_error = Some(err);
                            shared.cv.notify_all();
                        }
                    }
                    break;
                }
            };

            if got < expected_len {
                if let Ok(mut guard) = shared.blocks.lock() {
                    guard.last_error = Some(format!(
                        "short Google Drive read on block {block_idx}: got {got}, expected {expected_len}"
                    ));
                    shared.cv.notify_all();
                }
                break;
            }

            let write_res = {
                let _file_guard = match shared.file_lock.lock() {
                    Ok(g) => g,
                    Err(_) => break,
                };
                write_file
                    .seek(SeekFrom::Start(block_offset))
                    .and_then(|_| write_file.write_all(&chunk_buf[..expected_len]))
            };

            if let Err(e) = write_res {
                if let Ok(mut guard) = shared.blocks.lock() {
                    guard.last_error = Some(format!("failed writing cache block {block_idx}: {e}"));
                    shared.cv.notify_all();
                }
                break;
            }

            shared.resolver.record_bytes(expected_len as u64);
            blocks_since_flush += 1;

            let flush_snapshot = {
                let mut guard = match shared.blocks.lock() {
                    Ok(g) => g,
                    Err(_) => break,
                };
                guard.downloaded[block_idx] = true;
                if guard.urgent_block == Some(block_idx) {
                    guard.urgent_block = None;
                }
                guard.last_error = None;
                let cached = count_cached_bytes(&guard.downloaded, shared.file_size);
                shared.cached_bytes.store(cached, Ordering::Release);
                shared.cv.notify_all();

                if blocks_since_flush >= METADATA_FLUSH_INTERVAL_BLOCKS {
                    blocks_since_flush = 0;
                    Some((guard.downloaded.clone(), cached))
                } else {
                    None
                }
            };

            if let Some((bitmap, cached)) = flush_snapshot {
                save_block_bitmap(&shared.map_path, &bitmap);
                shared
                    .resolver
                    .on_cache_progress(&shared.remote_id, cached, &shared.part_path);
            }
        }
    }

    {
        let _file_guard = shared.file_lock.lock();
        let _ = write_file.flush();
    }
    drop(write_file);

    let final_snapshot = {
        if let Ok(guard) = shared.blocks.lock() {
            let all_done = guard.downloaded.iter().all(|b| *b);
            let cached = count_cached_bytes(&guard.downloaded, shared.file_size);
            (all_done, guard.downloaded.clone(), cached)
        } else {
            (false, Vec::new(), 0)
        }
    };

    if final_snapshot.0 {
        try_promote_complete(&shared);
        if shared.complete_path.exists() {
            let _ = fs::remove_file(&shared.part_path);
            let _ = fs::remove_file(&shared.map_path);
        }
    } else if !final_snapshot.1.is_empty() {
        save_block_bitmap(&shared.map_path, &final_snapshot.1);
        shared
            .resolver
            .on_cache_progress(&shared.remote_id, final_snapshot.2, &shared.part_path);
    }
}

impl RangeCachedMediaSource {
    pub fn open(
        spec: CloudStreamSpec,
        resolver: Arc<dyn CloudMediaResolver>,
        buffering_flag: Arc<AtomicBool>,
        cancel: Arc<AtomicBool>,
    ) -> Result<Self, CoreError> {
        if spec.file_size == 0 {
            return Err(CoreError::Audio(format!(
                "Google Drive track '{}' has unknown or zero file size",
                spec.remote_id
            )));
        }

        let complete_path = complete_cache_path(&spec.cache_dir, &spec.remote_id, &spec.extension);
        let part_path = part_cache_path(&spec.cache_dir, &spec.remote_id);
        let map_path = map_cache_path(&spec.cache_dir, &spec.remote_id);

        ensure_part_file(&part_path, spec.file_size).map_err(|e| {
            CoreError::Audio(format!(
                "failed preparing cloud cache file '{}': {e}",
                part_path.display()
            ))
        })?;

        let total_blocks = (spec.file_size as usize).div_ceil(CLOUD_BLOCK_SIZE);
        let bitmap = load_block_bitmap(&map_path, total_blocks);
        let cached = count_cached_bytes(&bitmap, spec.file_size);

        let shared = Arc::new(SharedStreamState {
            part_path: part_path.clone(),
            map_path,
            complete_path,
            file_size: spec.file_size,
            total_blocks,
            url: spec.url,
            remote_id: spec.remote_id,
            offline_mode: spec.offline_mode,
            resolver,
            token: Mutex::new(spec.access_token),
            blocks: Mutex::new(BlockState {
                downloaded: bitmap,
                urgent_block: None,
                last_error: None,
                closed: false,
                promoted: false,
            }),
            cv: Condvar::new(),
            file_lock: Mutex::new(()),
            prefetch_cursor: AtomicU64::new(0),
            buffering_flag,
            cancel,
            cached_bytes: AtomicU64::new(cached),
        });

        let read_file = File::open(&part_path).map_err(|e| {
            CoreError::Audio(format!(
                "failed opening cloud cache file '{}': {e}",
                part_path.display()
            ))
        })?;

        if !spec.offline_mode {
            let bg = Arc::clone(&shared);
            let _ = thread::Builder::new()
                .name("tonedeaf-cloud-stream".to_string())
                .spawn(move || stream_worker(bg));
        }

        Ok(Self {
            shared,
            read_file: Some(read_file),
            pos: 0,
        })
    }

    pub fn cached_bytes(&self) -> u64 {
        self.shared.cached_bytes.load(Ordering::Acquire)
    }
}

impl Read for RangeCachedMediaSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() || self.pos >= self.shared.file_size {
            return Ok(0);
        }

        let block_idx = (self.pos as usize) / CLOUD_BLOCK_SIZE;
        if block_idx >= self.shared.total_blocks {
            return Ok(0);
        }

        {
            let mut guard = self
                .shared
                .blocks
                .lock()
                .map_err(|_| io::Error::other("block state lock poisoned"))?;
            if !guard.downloaded[block_idx] {
                if self.shared.offline_mode {
                    return Err(io::Error::other(
                        "Offline mode is enabled and this section is not cached",
                    ));
                }
                self.shared.buffering_flag.store(true, Ordering::Release);
                guard.urgent_block = Some(block_idx);
                self.shared.cv.notify_all();

                while !guard.downloaded[block_idx] {
                    if guard.closed || self.shared.cancel.load(Ordering::Acquire) {
                        self.shared.buffering_flag.store(false, Ordering::Release);
                        return Err(io::Error::other("stream cancelled"));
                    }
                    if let Some(ref err) = guard.last_error {
                        let msg = err.clone();
                        self.shared.buffering_flag.store(false, Ordering::Release);
                        return Err(io::Error::other(msg));
                    }
                    guard = self
                        .shared
                        .cv
                        .wait(guard)
                        .map_err(|_| io::Error::other("block condvar poisoned"))?;
                }
                self.shared.buffering_flag.store(false, Ordering::Release);
            }
        }

        let block_end =
            ((block_idx as u64 + 1) * (CLOUD_BLOCK_SIZE as u64)).min(self.shared.file_size);
        let available_in_block = (block_end - self.pos) as usize;
        let to_read = buf.len().min(available_in_block);

        let bytes_read = {
            let _file_guard = self
                .shared
                .file_lock
                .lock()
                .map_err(|_| io::Error::other("file lock poisoned"))?;
            let file = self
                .read_file
                .as_mut()
                .ok_or_else(|| io::Error::other("cloud read handle closed"))?;
            file.seek(SeekFrom::Start(self.pos))?;
            file.read(&mut buf[..to_read])?
        };

        self.pos += bytes_read as u64;
        self.shared
            .prefetch_cursor
            .store(self.pos, Ordering::Release);

        Ok(bytes_read)
    }
}

impl Seek for RangeCachedMediaSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let new_pos: i64 = match pos {
            SeekFrom::Start(offset) => offset as i64,
            SeekFrom::Current(delta) => (self.pos as i64).saturating_add(delta),
            SeekFrom::End(delta) => (self.shared.file_size as i64).saturating_add(delta),
        };
        if new_pos < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot seek before start of cloud stream",
            ));
        }
        self.pos = (new_pos as u64).min(self.shared.file_size);
        self.shared
            .prefetch_cursor
            .store(self.pos, Ordering::Release);
        Ok(self.pos)
    }
}

impl MediaSource for RangeCachedMediaSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.shared.file_size)
    }
}

impl Drop for RangeCachedMediaSource {
    fn drop(&mut self) {
        self.read_file.take();
        self.shared.cancel.store(true, Ordering::Release);
        if let Ok(mut guard) = self.shared.blocks.lock() {
            guard.closed = true;
            self.shared.cv.notify_all();
        }
        self.shared.buffering_flag.store(false, Ordering::Release);
        if self.shared.complete_path.exists() {
            let _ = fs::remove_file(&self.shared.part_path);
            let _ = fs::remove_file(&self.shared.map_path);
        }
    }
}

pub fn prewarm_cloud_head(
    resolver: &Arc<dyn CloudMediaResolver>,
    uri: &str,
    cancel: Arc<AtomicBool>,
) -> Result<(), CoreError> {
    let spec = resolver.resolve(uri)?;
    if spec.offline_mode || spec.file_size == 0 {
        return Ok(());
    }
    let complete_path = complete_cache_path(&spec.cache_dir, &spec.remote_id, &spec.extension);
    if complete_path.exists() {
        return Ok(());
    }

    let part_path = part_cache_path(&spec.cache_dir, &spec.remote_id);
    let map_path = map_cache_path(&spec.cache_dir, &spec.remote_id);
    ensure_part_file(&part_path, spec.file_size)
        .map_err(|e| CoreError::Audio(format!("failed preparing prewarm part file: {e}")))?;

    let total_blocks = (spec.file_size as usize).div_ceil(CLOUD_BLOCK_SIZE);
    let mut bitmap = load_block_bitmap(&map_path, total_blocks);
    let warm_blocks = (PREWARM_HEAD_BYTES / CLOUD_BLOCK_SIZE).min(total_blocks);
    let first_missing = (0..warm_blocks).find(|&i| !bitmap[i]);
    let Some(start_block) = first_missing else {
        return Ok(());
    };
    let end_block = (start_block..warm_blocks)
        .find(|&i| bitmap[i])
        .unwrap_or(warm_blocks);

    let shared = Arc::new(SharedStreamState {
        part_path: part_path.clone(),
        map_path: map_path.clone(),
        complete_path,
        file_size: spec.file_size,
        total_blocks,
        url: spec.url,
        remote_id: spec.remote_id,
        offline_mode: false,
        resolver: Arc::clone(resolver),
        token: Mutex::new(spec.access_token),
        blocks: Mutex::new(BlockState {
            downloaded: bitmap.clone(),
            urgent_block: None,
            last_error: None,
            closed: false,
            promoted: false,
        }),
        cv: Condvar::new(),
        file_lock: Mutex::new(()),
        prefetch_cursor: AtomicU64::new(0),
        buffering_flag: Arc::new(AtomicBool::new(false)),
        cancel: Arc::clone(&cancel),
        cached_bytes: AtomicU64::new(0),
    });

    let byte_start = (start_block as u64) * (CLOUD_BLOCK_SIZE as u64);
    let byte_end =
        ((end_block as u64) * (CLOUD_BLOCK_SIZE as u64) - 1).min(spec.file_size - 1);
    let (mut resp, status) = open_range_response(&shared, byte_start, byte_end)
        .map_err(CoreError::Audio)?;

    let mut chunk_buf = vec![0u8; CLOUD_BLOCK_SIZE];
    if status == 200 && byte_start > 0 {
        let mut remaining_skip = byte_start;
        while remaining_skip > 0 {
            if cancel.load(Ordering::Acquire) {
                return Ok(());
            }
            let to_skip = (remaining_skip as usize).min(chunk_buf.len());
            match resp.read(&mut chunk_buf[..to_skip]) {
                Ok(0) => break,
                Ok(n) => remaining_skip -= n as u64,
                Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(CoreError::Audio(format!("prewarm skip failed: {e}"))),
            }
        }
    }

    let mut write_file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&part_path)
        .map_err(|e| CoreError::Audio(format!("prewarm open part failed: {e}")))?;

    for (idx, flag) in bitmap
        .iter_mut()
        .enumerate()
        .take(end_block)
        .skip(start_block)
    {
        if cancel.load(Ordering::Acquire) {
            break;
        }
        let block_offset = (idx as u64) * (CLOUD_BLOCK_SIZE as u64);
        let expected_len =
            ((block_offset + CLOUD_BLOCK_SIZE as u64).min(spec.file_size) - block_offset) as usize;
        let got = read_exact_or_eof(&mut resp, &mut chunk_buf[..expected_len], &cancel)
            .map_err(CoreError::Audio)?;
        if got < expected_len {
            break;
        }
        write_file
            .seek(SeekFrom::Start(block_offset))
            .and_then(|_| write_file.write_all(&chunk_buf[..expected_len]))
            .map_err(|e| CoreError::Audio(format!("prewarm write failed: {e}")))?;
        *flag = true;
        resolver.record_bytes(expected_len as u64);
    }

    let _ = write_file.flush();
    drop(write_file);

    save_block_bitmap(&map_path, &bitmap);
    let cached = count_cached_bytes(&bitmap, spec.file_size);
    resolver.on_cache_progress(&shared.remote_id, cached, &part_path);

    if bitmap.iter().all(|b| *b) {
        if let Ok(mut guard) = shared.blocks.lock() {
            guard.downloaded = bitmap;
        }
        try_promote_complete(&shared);
        if shared.complete_path.exists() {
            let _ = fs::remove_file(&part_path);
            let _ = fs::remove_file(&map_path);
        }
    }

    Ok(())
}

pub fn download_cloud_track_complete(
    resolver: &Arc<dyn CloudMediaResolver>,
    uri: &str,
    cancel: Arc<AtomicBool>,
) -> Result<PathBuf, CoreError> {
    let spec = resolver.resolve(uri)?;
    if spec.file_size == 0 {
        return Err(CoreError::Audio(format!(
            "Google Drive track '{}' has unknown or zero file size",
            spec.remote_id
        )));
    }

    let complete_path = complete_cache_path(&spec.cache_dir, &spec.remote_id, &spec.extension);
    if complete_path.exists() {
        let size_ok = complete_path
            .metadata()
            .map(|m| spec.file_size == 0 || m.len() == spec.file_size)
            .unwrap_or(false);
        if size_ok {
            resolver.on_cache_complete(&spec.remote_id, spec.file_size, &complete_path);
            return Ok(complete_path);
        }
    }

    if spec.offline_mode {
        return Err(CoreError::Audio("Offline mode is enabled.".to_string()));
    }

    let part_path = part_cache_path(&spec.cache_dir, &spec.remote_id);
    let map_path = map_cache_path(&spec.cache_dir, &spec.remote_id);
    ensure_part_file(&part_path, spec.file_size)
        .map_err(|e| CoreError::Audio(format!("failed preparing cache part file: {e}")))?;

    let total_blocks = (spec.file_size as usize).div_ceil(CLOUD_BLOCK_SIZE);
    let mut bitmap = load_block_bitmap(&map_path, total_blocks);

    let shared = Arc::new(SharedStreamState {
        part_path: part_path.clone(),
        map_path: map_path.clone(),
        complete_path: complete_path.clone(),
        file_size: spec.file_size,
        total_blocks,
        url: spec.url,
        remote_id: spec.remote_id.clone(),
        offline_mode: false,
        resolver: Arc::clone(resolver),
        token: Mutex::new(spec.access_token),
        blocks: Mutex::new(BlockState {
            downloaded: bitmap.clone(),
            urgent_block: None,
            last_error: None,
            closed: false,
            promoted: false,
        }),
        cv: Condvar::new(),
        file_lock: Mutex::new(()),
        prefetch_cursor: AtomicU64::new(0),
        buffering_flag: Arc::new(AtomicBool::new(false)),
        cancel: Arc::clone(&cancel),
        cached_bytes: AtomicU64::new(0),
    });

    let mut write_file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&part_path)
        .map_err(|e| CoreError::Audio(format!("failed opening cache part file: {e}")))?;
    let mut chunk_buf = vec![0u8; CLOUD_BLOCK_SIZE];

    while let Some(start_block) = (0..total_blocks).find(|&i| !bitmap[i]) {
        if cancel.load(Ordering::Acquire) {
            return Err(CoreError::Audio("download cancelled".to_string()));
        }
        let end_block = (start_block..total_blocks)
            .find(|&i| bitmap[i])
            .unwrap_or(total_blocks);

        let byte_start = (start_block as u64) * (CLOUD_BLOCK_SIZE as u64);
        let byte_end =
            ((end_block as u64) * (CLOUD_BLOCK_SIZE as u64) - 1).min(spec.file_size - 1);
        let (mut resp, status) = open_range_response(&shared, byte_start, byte_end)
            .map_err(CoreError::Audio)?;

        if status == 200 && byte_start > 0 {
            let mut remaining_skip = byte_start;
            while remaining_skip > 0 {
                if cancel.load(Ordering::Acquire) {
                    return Err(CoreError::Audio("download cancelled".to_string()));
                }
                let to_skip = (remaining_skip as usize).min(chunk_buf.len());
                match resp.read(&mut chunk_buf[..to_skip]) {
                    Ok(0) => break,
                    Ok(n) => remaining_skip -= n as u64,
                    Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(CoreError::Audio(format!("download skip failed: {e}"))),
                }
            }
        }

        for (idx, flag) in bitmap
            .iter_mut()
            .enumerate()
            .take(end_block)
            .skip(start_block)
        {
            if cancel.load(Ordering::Acquire) {
                return Err(CoreError::Audio("download cancelled".to_string()));
            }
            let block_offset = (idx as u64) * (CLOUD_BLOCK_SIZE as u64);
            let expected_len = ((block_offset + CLOUD_BLOCK_SIZE as u64).min(spec.file_size)
                - block_offset) as usize;
            let got = read_exact_or_eof(&mut resp, &mut chunk_buf[..expected_len], &cancel)
                .map_err(CoreError::Audio)?;
            if got < expected_len {
                return Err(CoreError::Audio(format!(
                    "short read downloading block {idx}: got {got}, expected {expected_len}"
                )));
            }
            write_file
                .seek(SeekFrom::Start(block_offset))
                .and_then(|_| write_file.write_all(&chunk_buf[..expected_len]))
                .map_err(|e| CoreError::Audio(format!("cache write failed: {e}")))?;
            *flag = true;
            resolver.record_bytes(expected_len as u64);
        }
    }

    write_file
        .flush()
        .map_err(|e| CoreError::Audio(format!("cache flush failed: {e}")))?;
    drop(write_file);

    save_block_bitmap(&map_path, &bitmap);
    if bitmap.iter().any(|b| !*b) {
        return Err(CoreError::Audio("download incomplete".to_string()));
    }

    if !complete_path.exists() {
        let tmp_path = complete_path.with_extension("audio.tmp");
        fs::copy(&part_path, &tmp_path)
            .and_then(|_| fs::rename(&tmp_path, &complete_path))
            .map_err(|e| {
                let _ = fs::remove_file(&tmp_path);
                CoreError::Audio(format!("failed promoting complete cloud file: {e}"))
            })?;
    }

    let _ = fs::remove_file(&part_path);
    let _ = fs::remove_file(&map_path);
    resolver.on_cache_complete(&spec.remote_id, spec.file_size, &complete_path);
    Ok(complete_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::atomic::AtomicUsize;

    struct MockResolver {
        base_url: String,
        cache_dir: PathBuf,
        remote_id: String,
        file_size: u64,
        token: Mutex<String>,
        completed_path: Mutex<Option<PathBuf>>,
    }

    impl CloudMediaResolver for MockResolver {
        fn resolve(&self, _uri: &str) -> Result<CloudStreamSpec, CoreError> {
            Ok(CloudStreamSpec {
                remote_id: self.remote_id.clone(),
                url: format!("{}/files/{}?alt=media", self.base_url, self.remote_id),
                file_size: self.file_size,
                extension: "flac".to_string(),
                cache_dir: self.cache_dir.clone(),
                offline_mode: false,
                access_token: self.token.lock().unwrap().clone(),
            })
        }

        fn access_token(&self, force_refresh: bool) -> Result<String, CoreError> {
            let mut guard = self.token.lock().unwrap();
            if force_refresh {
                *guard = "new-token".to_string();
            }
            Ok(guard.clone())
        }

        fn record_bytes(&self, _bytes: u64) {}

        fn on_cache_progress(&self, _remote_id: &str, _cached_bytes: u64, _local_path: &Path) {}

        fn on_cache_complete(&self, _remote_id: &str, _file_size: u64, local_path: &Path) {
            *self.completed_path.lock().unwrap() = Some(local_path.to_path_buf());
        }
    }

    fn spawn_mock_range_server(
        payload: Vec<u8>,
        require_new_token_after_401: bool,
    ) -> (String, Arc<AtomicUsize>, Arc<AtomicBool>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let req_count = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let req_count_bg = Arc::clone(&req_count);
        let stop_bg = Arc::clone(&stop);

        let handle = thread::spawn(move || {
            while !stop_bg.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let mut reader = BufReader::new(stream.try_clone().unwrap());
                        let mut request_line = String::new();
                        let _ = reader.read_line(&mut request_line);
                        let mut auth = String::new();
                        let mut range = String::new();
                        loop {
                            let mut line = String::new();
                            if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                                break;
                            }
                            let lower = line.to_ascii_lowercase();
                            if lower.starts_with("authorization:") {
                                auth = line.trim().to_string();
                            } else if lower.starts_with("range:") {
                                range = line.trim().to_string();
                            }
                        }

                        req_count_bg.fetch_add(1, Ordering::AcqRel);
                        if require_new_token_after_401 && auth.contains("old-token") {
                            let resp = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                            let _ = stream.write_all(resp.as_bytes());
                            continue;
                        }

                        let (start, end) = if let Some(spec) = range.split("bytes=").nth(1) {
                            let mut parts = spec.split('-');
                            let s = parts.next().unwrap().trim().parse::<usize>().unwrap();
                            let e_str = parts.next().unwrap_or("").trim();
                            let e = if e_str.is_empty() {
                                payload.len() - 1
                            } else {
                                e_str.parse::<usize>().unwrap().min(payload.len() - 1)
                            };
                            (s, e)
                        } else {
                            (0, payload.len() - 1)
                        };
                        let slice = &payload[start..=end];
                        let header = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            payload.len(),
                            slice.len()
                        );
                        let _ = stream.write_all(header.as_bytes());
                        let _ = stream.write_all(slice);
                    }
                    Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        (format!("http://{addr}"), req_count, stop, handle)
    }

    #[test]
    fn range_cached_media_source_streams_seeks_recovers_from_401_and_promotes_complete() {
        let temp_dir =
            std::env::temp_dir().join(format!("tonedeaf_stream_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let total_size = CLOUD_BLOCK_SIZE * 10 + 12_345;
        let payload: Vec<u8> = (0..total_size).map(|i| (i % 251) as u8).collect();
        let (base_url, _reqs, stop, srv) = spawn_mock_range_server(payload.clone(), true);

        let resolver: Arc<dyn CloudMediaResolver> = Arc::new(MockResolver {
            base_url,
            cache_dir: temp_dir.clone(),
            remote_id: "track_401".to_string(),
            file_size: total_size as u64,
            token: Mutex::new("old-token".to_string()),
            completed_path: Mutex::new(None),
        });

        let buffering = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(AtomicBool::new(false));
        let spec = resolver.resolve("gdrive://track_401").unwrap();
        let mut src =
            RangeCachedMediaSource::open(spec, Arc::clone(&resolver), buffering, cancel).unwrap();

        // Seek into block 8 first, then seek back to 0 and read the whole stream.
        src.seek(SeekFrom::Start((CLOUD_BLOCK_SIZE * 8 + 100) as u64))
            .unwrap();
        let mut tail = [0u8; 64];
        src.read_exact(&mut tail).unwrap();
        assert_eq!(
            &tail[..],
            &payload[CLOUD_BLOCK_SIZE * 8 + 100..CLOUD_BLOCK_SIZE * 8 + 164]
        );

        src.seek(SeekFrom::Start(0)).unwrap();
        let mut full = Vec::new();
        src.read_to_end(&mut full).unwrap();
        assert_eq!(full, payload);

        let complete = complete_cache_path(&temp_dir, "track_401", "flac");
        for _ in 0..50 {
            if complete.exists() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(complete.exists(), "complete file should be promoted");
        drop(src);
        for _ in 0..50 {
            if !part_cache_path(&temp_dir, "track_401").exists()
                && !map_cache_path(&temp_dir, "track_401").exists()
            {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(!part_cache_path(&temp_dir, "track_401").exists());
        assert!(!map_cache_path(&temp_dir, "track_401").exists());

        stop.store(true, Ordering::Release);
        let _ = srv.join();
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn prewarm_cloud_head_eliminates_network_wait_on_open() {
        let temp_dir =
            std::env::temp_dir().join(format!("tonedeaf_prewarm_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let total_size = PREWARM_HEAD_BYTES + CLOUD_BLOCK_SIZE * 4;
        let payload: Vec<u8> = (0..total_size).map(|i| ((i * 7) % 253) as u8).collect();
        let (base_url, req_count, stop, srv) = spawn_mock_range_server(payload.clone(), false);

        let resolver: Arc<dyn CloudMediaResolver> = Arc::new(MockResolver {
            base_url,
            cache_dir: temp_dir.clone(),
            remote_id: "track_warm".to_string(),
            file_size: total_size as u64,
            token: Mutex::new("good-token".to_string()),
            completed_path: Mutex::new(None),
        });

        let cancel = Arc::new(AtomicBool::new(false));
        prewarm_cloud_head(&resolver, "gdrive://track_warm", Arc::clone(&cancel)).unwrap();
        let count_after_prewarm = req_count.load(Ordering::Acquire);
        assert_eq!(count_after_prewarm, 1);

        let mut spec = resolver.resolve("gdrive://track_warm").unwrap();
        spec.offline_mode = true; // Verify prewarmed head reads succeed with zero network calls.
        let buffering = Arc::new(AtomicBool::new(false));
        let mut src = RangeCachedMediaSource::open(spec, resolver, buffering, cancel).unwrap();
        let mut head = vec![0u8; PREWARM_HEAD_BYTES];
        src.read_exact(&mut head).unwrap();
        assert_eq!(head, payload[..PREWARM_HEAD_BYTES]);
        assert_eq!(req_count.load(Ordering::Acquire), count_after_prewarm);

        drop(src);
        stop.store(true, Ordering::Release);
        let _ = srv.join();
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn download_cloud_track_complete_downloads_and_promotes_once() {
        let temp_dir =
            std::env::temp_dir().join(format!("tonedeaf_dl_complete_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let total_size = CLOUD_BLOCK_SIZE * 5 + 321;
        let payload: Vec<u8> = (0..total_size).map(|i| ((i * 11) % 241) as u8).collect();
        let (base_url, req_count, stop, srv) = spawn_mock_range_server(payload.clone(), false);

        let resolver: Arc<dyn CloudMediaResolver> = Arc::new(MockResolver {
            base_url,
            cache_dir: temp_dir.clone(),
            remote_id: "track_pin".to_string(),
            file_size: total_size as u64,
            token: Mutex::new("good-token".to_string()),
            completed_path: Mutex::new(None),
        });

        let cancel = Arc::new(AtomicBool::new(false));
        let path1 =
            download_cloud_track_complete(&resolver, "gdrive://track_pin", Arc::clone(&cancel))
                .unwrap();
        assert!(path1.exists());
        assert_eq!(fs::read(&path1).unwrap(), payload);
        assert!(!part_cache_path(&temp_dir, "track_pin").exists());
        assert!(!map_cache_path(&temp_dir, "track_pin").exists());
        let reqs_first = req_count.load(Ordering::Acquire);
        assert_eq!(reqs_first, 1);

        let path2 = download_cloud_track_complete(&resolver, "gdrive://track_pin", cancel).unwrap();
        assert_eq!(path2, path1);
        assert_eq!(req_count.load(Ordering::Acquire), reqs_first);

        stop.store(true, Ordering::Release);
        let _ = srv.join();
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
