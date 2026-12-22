use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tonedeaf_audio_rust::{
    analyze_track_loudness, download_cloud_track_complete, CloudMediaResolver, CloudStreamSpec,
    RustAudioEngine,
};
use tonedeaf_core::autoeq::{
    builtin_autoeq_presets, default_parametric_bands, fetch_autoeq_profile, parse_autoeq_text,
    sync_and_search_autoeq_index, AutoEqIndexEntry, AutoEqPresetDescriptor, AutoEqSearchResponse,
    ParsedAutoEqProfile,
};
use tonedeaf_core::db::{
    add_folder, add_tracks_to_playlist, clear_cloud_cache_entries, create_playlist,
    delete_playlist,
    dismiss_unparsable_file, evict_cloud_cache_lru, get_album_detail, get_albums,
    get_artist_detail, get_artists, get_cloud_cache_entry, get_cloud_cache_stats,
    get_gdrive_track_stream_meta, get_history, get_home_feed, get_listening_stats,
    get_lyrics_offset_ms, get_or_compute_album_accent, get_playlist_detail,
    get_random_tracks_excluding, get_setting, get_track_by_id, get_track_by_path_norm,
    get_tracks, get_tracks_by_ids, clear_radio_history, list_album_gdrive_remote_ids,
    list_folders, list_playlists,
    list_radio_favourites, list_radio_history, list_tracks_missing_replaygain,
    list_unparsable_files, load_queue_state, mark_radio_favourite_unavailable, move_playlist_track,
    open_database, record_play, record_radio_history, remove_all_gdrive_folders, remove_folder,
    remove_playlist_track, remove_radio_favourite, rename_playlist, save_playback_position,
    save_queue_state, search_library, set_cloud_cache_pinned, set_lyrics_offset_ms, set_playlist_cover, set_setting,
    toggle_favourite,
    touch_cloud_cache_entry, update_track_replaygain, upsert_cloud_cache_entry,
    upsert_radio_favourite, add_gdrive_folder, AlbumDetail, AlbumSummary, ArtistDetail,
    ArtistSummary, HistoryEntry, HomeFeed, LibraryTrack, ListeningStats, MusicFolder,
    PlaylistDetail, PlaylistSummary, RadioFavourite, RadioHistoryEntry, SearchResults,
    UnparsableFile,
};
use tonedeaf_core::gdrive::sync_gdrive_libraries;
use tonedeaf_core::gdrive_auth::{
    connect_with_loopback, disconnect_account, get_valid_access_token,
    get_valid_access_token_with_force, list_drive_folders, GdriveFolderItem, GdriveStatus,
    KeyringTokenStore, TokenStore, DEFAULT_CLOUD_CACHE_LIMIT_BYTES, GDRIVE_API_BASE,
    GDRIVE_REVOKE_ENDPOINT, GDRIVE_SESSION_EXPIRED_PREFIX, GDRIVE_TOKEN_ENDPOINT,
};
use tonedeaf_core::library::{
    ensure_cover_cached, extract_track_metadata, normalize_path, scan_library, ArtworkAccent,
    ScanSummary,
};
use tonedeaf_core::lyrics::{parse_lrc, resolve_local_lyrics, save_cached_lyrics, LyricsResult};
use tonedeaf_core::marketplace::{
    download_and_verify_marketplace_plugin, download_and_verify_marketplace_skin,
    fetch_marketplace_catalog, resolve_github_repo_skin, validate_https_url, GithubRepoResolution,
    MarketplaceCatalogResponse, MarketplaceEntry, DEFAULT_MARKETPLACE_INDEX_URL,
};
use tonedeaf_core::metadata_edit::{
    apply_album_metadata_with_deferral, apply_track_metadata_db_only,
    update_album_metadata_and_sync, update_track_metadata_and_sync,
    write_deferred_album_track_tags, write_deferred_track_tags, AlbumMetadataUpdate,
    MusicBrainzMatch, TrackMetadataUpdate,
};
use tonedeaf_core::network::{
    NetworkGovernor, NetworkLogEntry, NetworkSettingsSnapshot,
};
use tonedeaf_core::playback::{
    select_replaygain, QueueManager, QueueSnapshot, RepeatMode, ReplayGainMode,
};
use tonedeaf_core::playlist_io::{export_playlist_m3u8, import_playlist_m3u8, M3uImportSummary};
use tonedeaf_core::plugins::{
    default_plugin_allowlists, ingest_plugin_zip, inspect_plugin_zip, list_all_plugins,
    load_installed_plugins, InstalledPluginRecord, LocalPluginInspection, PluginDescriptor,
    GOOGLE_DRIVE_PLUGIN_ID, ONLINE_RADIO_PLUGIN_ID,
};
use tonedeaf_core::skins::{
    build_skin_css_with_placeholders, builtin_clean_skin_summary, ingest_skin_zip,
    inspect_skin_zip, load_all_skins, summary_from_record, CachedSkinRecord, LocalSkinInspection,
    SkinSummary,
};
use tonedeaf_core::traits::{
    AudioDeviceInfo, EqMode, MediaMetadataSnapshot, ParametricBand, PlaybackStatus,
    SignalPathSnapshot,
};
use tonedeaf_core::{AudioBackend, MediaSessionBridge};
use tonedeaf_platform_windows::{
    MediaControlAction, WindowsSmtcBridge, WindowsStorageScanner, WindowsTaskbarBridge,
};

pub enum PendingTagWriteKind {
    Track(TrackMetadataUpdate),
    Album(AlbumMetadataUpdate),
}

pub struct PendingTagWrite {
    pub track_id: i64,
    pub path: String,
    pub kind: PendingTagWriteKind,
}

pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub db_path: PathBuf,
    pub cover_dir: PathBuf,
    pub lyrics_dir: PathBuf,
    pub skins_dir: PathBuf,
    pub skins_cache_dir: PathBuf,
    pub plugins_dir: PathBuf,
    pub marketplace_cache_dir: PathBuf,
    pub autoeq_cache_dir: PathBuf,
    pub skins_registry: Arc<Mutex<Vec<CachedSkinRecord>>>,
    pub plugins_registry: Arc<Mutex<Vec<InstalledPluginRecord>>>,
    pub scanning: Arc<AtomicBool>,
    pub analyzing_loudness: Arc<AtomicBool>,
    pub audio: Arc<dyn AudioBackend>,
    pub smtc: Arc<dyn MediaSessionBridge>,
    pub taskbar: Arc<WindowsTaskbarBridge>,
    pub queue: Arc<Mutex<QueueManager>>,
    pub current_track: Arc<Mutex<Option<LibraryTrack>>>,
    pub replaygain_mode: Arc<Mutex<ReplayGainMode>>,
    pub selected_device_id: Arc<Mutex<Option<String>>>,
    pub auto_mix_enabled: Arc<AtomicBool>,
    pub restored_position_ms: Arc<AtomicU64>,
    pub explicit_stop: Arc<AtomicBool>,
    pub last_recorded_track_id: Arc<AtomicI64>,
    pub auto_watch_folders: Arc<AtomicBool>,
    pub(crate) watch_tx: mpsc::Sender<WatcherControl>,
    pub ignored_watch_paths: Arc<Mutex<HashMap<String, Instant>>>,
    pub pending_tag_writes: Arc<Mutex<Vec<PendingTagWrite>>>,
    pub pending_open_files: Arc<Mutex<Vec<String>>>,
    pub mb_rate_gate: Arc<tokio::sync::Mutex<Option<Instant>>>,
    pub network_governor: Arc<NetworkGovernor>,
    pub radio_session: Arc<Mutex<RadioSessionState>>,
    pub gdrive_refresh_lock: Arc<Mutex<()>>,
    pub gdrive_session_expired: Arc<AtomicBool>,
    pub gdrive_syncing: Arc<AtomicBool>,
    pub gdrive_cached_token: Arc<Mutex<Option<(String, Instant)>>>,
    pub cloud_cache_dir: PathBuf,
    pub cloud_resolver: Arc<dyn CloudMediaResolver>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadioStation {
    pub stationuuid: String,
    pub name: String,
    pub url_resolved: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub tags: String,
    #[serde(default)]
    pub favicon: String,
    #[serde(default)]
    pub bitrate: i64,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub votes: i64,
    #[serde(default)]
    pub clickcount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalResumeSnapshot {
    pub track_id: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub position_ms: u64,
}

#[derive(Debug, Default)]
pub struct RadioSessionState {
    pub active_station: Option<RadioStation>,
    pub last_logged_bytes: u64,
    pub last_emitted_title: Option<String>,
    pub last_emitted_state: String,
    pub last_emitted_attempt: u32,
    pub saved_local: Option<LocalResumeSnapshot>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RadioStatePayload {
    pub active: bool,
    pub stream_state: String,
    pub station: Option<RadioStation>,
    pub stream_title: Option<String>,
    pub error: Option<String>,
    pub reconnect_attempt: u32,
    pub resume_snapshot: Option<LocalResumeSnapshot>,
}

enum WatcherControl {
    SyncRoots(Vec<String>),
    SetEnabled(bool),
}

#[derive(Clone, Deserialize)]
pub struct DesktopSettingsPayload {
    pub auto_rescan_on_launch: bool,
    pub auto_watch_folders: bool,
    pub musicbrainz_enabled: bool,
}

#[derive(Serialize)]
pub struct FetchedCoverPreview {
    pub cover_hash: String,
    pub image_path: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct StoredParametricPreset {
    pub preamp_db: f32,
    pub bands: Vec<ParametricBand>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct StoredEqProfile {
    pub enabled: bool,
    pub gains_db: [f32; 10],
    pub preset: String,
    #[serde(default)]
    pub mode: EqMode,
    #[serde(default)]
    pub preamp_db: f32,
    #[serde(default)]
    pub parametric_bands: Vec<ParametricBand>,
    #[serde(default)]
    pub parametric_preset: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct EqSettingsPayload {
    pub enabled: bool,
    pub gains_db: [f32; 10],
    pub preset: String,
    pub device_key: String,
    pub device_label: String,
    pub custom_presets: HashMap<String, [f32; 10]>,
    #[serde(default)]
    pub mode: EqMode,
    #[serde(default)]
    pub preamp_db: f32,
    #[serde(default)]
    pub parametric_bands: Vec<ParametricBand>,
    #[serde(default)]
    pub parametric_preset: String,
    #[serde(default)]
    pub custom_parametric_presets: HashMap<String, StoredParametricPreset>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct AudioPrefsPayload {
    pub playback_speed: f32,
    pub crossfade_ms: u32,
    pub exponential_volume: bool,
    pub auto_mix_enabled: bool,
    #[serde(default)]
    pub audiophile_mode: bool,
    #[serde(default)]
    pub exclusive_mode: bool,
}

#[derive(Clone, Serialize)]
pub struct MetadataUpdateResult {
    pub deferred: bool,
}

#[derive(Clone, Serialize)]
pub struct LoudnessProgress {
    pub analyzed: usize,
    pub total: usize,
    pub current_title: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ThemeSettingsPayload {
    pub mode: String,
    pub palette: String,
    pub density: String,
    pub artwork_accent: bool,
}

#[derive(Serialize)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub cover_dir: String,
    pub auto_rescan_on_launch: bool,
    pub auto_watch_folders: bool,
    pub musicbrainz_enabled: bool,
}

#[derive(Clone, Serialize)]
pub struct PlaybackStatePayload {
    pub status: PlaybackStatus,
    pub track: Option<LibraryTrack>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
}

#[derive(Clone, Serialize)]
pub struct PlaybackPositionPayload {
    pub position_ms: u64,
    pub duration_ms: u64,
}

fn cover_300_path(cover_dir: &Path, cover_hash: Option<&str>) -> Option<String> {
    let hash = cover_hash?;
    let path = cover_dir.join("300").join(format!("{hash}.webp"));
    if path.is_file() {
        Some(path.to_string_lossy().into_owned())
    } else {
        None
    }
}

fn sync_smtc_for_track(
    smtc: &dyn MediaSessionBridge,
    cover_dir: &Path,
    track: &LibraryTrack,
    duration_ms: u64,
    position_ms: u64,
    status: PlaybackStatus,
) {
    let _ = smtc.update_metadata(&MediaMetadataSnapshot {
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        duration_ms,
        cover_uri: cover_300_path(cover_dir, track.cover_hash.as_deref()),
    });
    let _ = smtc.set_playback_status(status);
    let _ = smtc.update_timeline(position_ms, duration_ms);
}

fn sync_window_taskbar_title(
    app: &AppHandle,
    taskbar: &WindowsTaskbarBridge,
    track: Option<&LibraryTrack>,
    status: PlaybackStatus,
) {
    let title = match (status, track) {
        (PlaybackStatus::Playing, Some(t)) => format!("{} – {}", t.artist, t.title),
        (PlaybackStatus::Paused, Some(t)) => format!("{} – {} (Paused)", t.artist, t.title),
        _ => "tonedeaf".to_string(),
    };
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_title(&title);
    }
    taskbar.set_tooltip(&title);
}

fn build_playback_payload(
    audio: &dyn AudioBackend,
    current_track: &Mutex<Option<LibraryTrack>>,
    restored_position_ms: &AtomicU64,
) -> PlaybackStatePayload {
    let snap = audio.state();
    let track = current_track.lock().ok().and_then(|g| g.clone());
    let duration_ms = if snap.duration_ms > 0 {
        snap.duration_ms
    } else {
        track.as_ref().map(|t| t.duration_ms).unwrap_or(0)
    };
    let position_ms = if snap.status == PlaybackStatus::Stopped {
        let restored = restored_position_ms.load(Ordering::Acquire);
        if restored > 0 {
            restored.min(if duration_ms > 0 { duration_ms } else { restored })
        } else {
            snap.position_ms
        }
    } else {
        snap.position_ms
    };

    PlaybackStatePayload {
        status: snap.status,
        track,
        position_ms,
        duration_ms,
        volume: snap.volume,
    }
}

fn mark_watch_ignored(ignored: &Mutex<HashMap<String, Instant>>, path: &Path) {
    if let Ok(mut map) = ignored.lock() {
        let now = Instant::now();
        map.retain(|_, exp| *exp > now);
        map.insert(normalize_path(&path.to_string_lossy()), now + Duration::from_secs(6));
    }
}

fn is_event_fully_ignored(ignored: &Mutex<HashMap<String, Instant>>, event: &Event) -> bool {
    if !matches!(event.kind, EventKind::Modify(_)) || event.paths.is_empty() {
        return false;
    }
    let Ok(mut map) = ignored.lock() else {
        return false;
    };
    let now = Instant::now();
    map.retain(|_, exp| *exp > now);
    event
        .paths
        .iter()
        .all(|p| map.contains_key(&normalize_path(&p.to_string_lossy())))
}

fn flush_pending_tag_writes_inner(
    db: &Mutex<Connection>,
    pending: &Mutex<Vec<PendingTagWrite>>,
    ignored: &Mutex<HashMap<String, Instant>>,
    audio: &dyn AudioBackend,
    force_all: bool,
) {
    let active_uri = if force_all {
        None
    } else {
        audio.state().current_uri.map(|u| normalize_path(&u))
    };

    let to_flush: Vec<PendingTagWrite> = {
        let Ok(mut guard) = pending.lock() else {
            return;
        };
        let mut ready = Vec::new();
        let mut keep = Vec::new();
        for item in guard.drain(..) {
            let item_norm = normalize_path(&item.path);
            if force_all || active_uri.as_deref() != Some(item_norm.as_str()) {
                ready.push(item);
            } else {
                keep.push(item);
            }
        }
        *guard = keep;
        ready
    };

    for item in to_flush {
        let p = PathBuf::from(&item.path);
        mark_watch_ignored(ignored, &p);
        for attempt in 0..3 {
            let res = if let Ok(conn) = db.lock() {
                match &item.kind {
                    PendingTagWriteKind::Track(u) => {
                        write_deferred_track_tags(&conn, item.track_id, &p, u)
                    }
                    PendingTagWriteKind::Album(u) => {
                        write_deferred_album_track_tags(&conn, item.track_id, &p, u)
                    }
                }
            } else {
                break;
            };
            if res.is_ok() {
                break;
            }
            if attempt < 2 {
                std::thread::sleep(Duration::from_millis(80));
            }
        }
    }
}

fn device_profile_key(device_id: Option<&str>) -> String {
    match device_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => id.to_string(),
        None => "__default__".to_string(),
    }
}

fn device_profile_label(device_id: Option<&str>) -> String {
    match device_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => id.to_string(),
        None => "Windows Default".to_string(),
    }
}

fn load_custom_presets(conn: &Connection) -> HashMap<String, [f32; 10]> {
    get_setting(conn, "eq_custom_presets_json")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str::<HashMap<String, [f32; 10]>>(&s).ok())
        .unwrap_or_default()
}

fn load_custom_parametric_presets(conn: &Connection) -> HashMap<String, StoredParametricPreset> {
    get_setting(conn, "eq_custom_parametric_presets_json")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn apply_eq_payload_to_audio(audio: &dyn AudioBackend, eq: &EqSettingsPayload) {
    if eq.mode == EqMode::Parametric {
        let _ = audio.set_parametric_eq(eq.enabled, eq.preamp_db, &eq.parametric_bands);
    } else {
        let _ = audio.set_eq_enabled(eq.enabled);
        let _ = audio.set_eq_bands(&eq.gains_db);
    }
}

fn load_eq_for_device(conn: &Connection, device_id: Option<&str>) -> EqSettingsPayload {
    let key = device_profile_key(device_id);
    let label = device_profile_label(device_id);
    let custom_presets = load_custom_presets(conn);
    let custom_parametric_presets = load_custom_parametric_presets(conn);
    let profiles: HashMap<String, StoredEqProfile> = get_setting(conn, "eq_device_profiles_json")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    if let Some(p) = profiles.get(&key) {
        let parametric_bands = if p.parametric_bands.is_empty() {
            default_parametric_bands()
        } else {
            p.parametric_bands.clone()
        };
        let parametric_preset = if p.parametric_preset.trim().is_empty() {
            "Custom".to_string()
        } else {
            p.parametric_preset.clone()
        };
        return EqSettingsPayload {
            enabled: p.enabled,
            gains_db: p.gains_db,
            preset: p.preset.clone(),
            device_key: key,
            device_label: label,
            custom_presets,
            mode: p.mode,
            preamp_db: p.preamp_db,
            parametric_bands,
            parametric_preset,
            custom_parametric_presets,
        };
    }

    let enabled = get_setting(conn, "eq_enabled")
        .ok()
        .flatten()
        .map(|v| v == "true")
        .unwrap_or(false);
    let gains_db = get_setting(conn, "eq_gains_json")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str::<[f32; 10]>(&s).ok())
        .unwrap_or([0.0; 10]);
    let preset = get_setting(conn, "eq_preset")
        .ok()
        .flatten()
        .unwrap_or_else(|| "Flat".to_string());

    EqSettingsPayload {
        enabled,
        gains_db,
        preset,
        device_key: key,
        device_label: label,
        custom_presets,
        mode: EqMode::Graphic,
        preamp_db: 0.0,
        parametric_bands: default_parametric_bands(),
        parametric_preset: "Custom".to_string(),
        custom_parametric_presets,
    }
}

fn read_audio_prefs(conn: &Connection) -> AudioPrefsPayload {
    let playback_speed = get_setting(conn, "playback_speed")
        .ok()
        .flatten()
        .and_then(|s| s.parse::<f32>().ok())
        .map(|v| v.clamp(0.5, 2.0))
        .unwrap_or(1.0);
    let crossfade_ms = get_setting(conn, "crossfade_ms")
        .ok()
        .flatten()
        .and_then(|s| s.parse::<u32>().ok())
        .map(|v| v.min(12_000))
        .unwrap_or(0);
    let exponential_volume = read_bool_setting(conn, "exponential_volume", false);
    let auto_mix_enabled = read_bool_setting(conn, "auto_mix_enabled", false);
    let audiophile_mode = read_bool_setting(conn, "audiophile_mode", false);
    let exclusive_mode = read_bool_setting(conn, "exclusive_mode", false);
    AudioPrefsPayload {
        playback_speed,
        crossfade_ms,
        exponential_volume,
        auto_mix_enabled,
        audiophile_mode,
        exclusive_mode,
    }
}

fn maybe_extend_auto_mix_inner(
    app: &AppHandle,
    db: &Mutex<Connection>,
    queue: &Mutex<QueueManager>,
    audio: &dyn AudioBackend,
    replaygain_mode: &Mutex<ReplayGainMode>,
    auto_mix_enabled: &AtomicBool,
) {
    if !auto_mix_enabled.load(Ordering::Acquire) {
        return;
    }
    let exclude_ids: Vec<i64> = {
        let Ok(q) = queue.lock() else {
            return;
        };
        if q.items.is_empty() || q.repeat_mode != RepeatMode::Off {
            return;
        }
        let cur = q.cursor.unwrap_or(0);
        let remaining = q.items.len().saturating_sub(cur + 1);
        if remaining > 1 {
            return;
        }
        q.items.iter().map(|t| t.id).collect()
    };

    let mix_tracks = {
        let Ok(conn) = db.lock() else {
            return;
        };
        get_random_tracks_excluding(&conn, &exclude_ids, 15).unwrap_or_default()
    };
    if mix_tracks.is_empty() {
        return;
    }

    {
        let Ok(mut q) = queue.lock() else {
            return;
        };
        q.append_mix_tracks(mix_tracks);
    }
    persist_queue(db, queue);
    emit_queue(app, queue);
    sync_next_gapless_uri(audio, queue, replaygain_mode);
}

fn start_track_playback(
    app: &AppHandle,
    audio: &dyn AudioBackend,
    smtc: &dyn MediaSessionBridge,
    taskbar: &WindowsTaskbarBridge,
    cover_dir: &Path,
    current_track_slot: &Mutex<Option<LibraryTrack>>,
    replaygain_mode: &Mutex<ReplayGainMode>,
    restored_pos: &AtomicU64,
    explicit_stop: &AtomicBool,
    last_recorded_id: &AtomicI64,
    track: LibraryTrack,
    seek_after_load_ms: Option<u64>,
) -> Result<PlaybackStatePayload, String> {
    explicit_stop.store(false, Ordering::Release);
    restored_pos.store(0, Ordering::Release);
    last_recorded_id.store(-1, Ordering::Release);

    let rg_mode = replaygain_mode
        .lock()
        .map(|m| *m)
        .unwrap_or(ReplayGainMode::Off);
    let (rg_db, rg_peak) = select_replaygain(&track, rg_mode);
    let _ = audio.set_replaygain_db(rg_db, rg_peak);

    audio.play_uri(&track.path).map_err(|e| e.to_string())?;
    if let Some(pos) = seek_after_load_ms {
        if pos > 0 {
            let _ = audio.seek_ms(pos);
        }
    }

    if let Ok(mut guard) = current_track_slot.lock() {
        *guard = Some(track.clone());
    }

    let payload = build_playback_payload(audio, current_track_slot, restored_pos);
    sync_smtc_for_track(
        smtc,
        cover_dir,
        &track,
        payload.duration_ms,
        payload.position_ms,
        payload.status,
    );
    taskbar.set_status(payload.status);
    taskbar.set_progress(payload.position_ms, payload.duration_ms);
    sync_window_taskbar_title(app, taskbar, Some(&track), payload.status);
    let _ = app.emit("playback:state", payload.clone());
    Ok(payload)
}

fn persist_queue(db: &Mutex<Connection>, queue: &Mutex<QueueManager>) {
    if let (Ok(mut conn), Ok(q)) = (db.lock(), queue.lock()) {
        let _ = save_queue_state(&mut conn, &q);
    }
}

fn emit_queue(app: &AppHandle, queue: &Mutex<QueueManager>) {
    if let Ok(q) = queue.lock() {
        let _ = app.emit("queue:updated", q.snapshot());
    }
}

fn sync_next_gapless_uri(
    audio: &dyn AudioBackend,
    queue: &Mutex<QueueManager>,
    replaygain_mode: &Mutex<ReplayGainMode>,
) {
    let next_track = queue.lock().ok().and_then(|q| q.peek_next());
    let rg_mode = replaygain_mode
        .lock()
        .map(|m| *m)
        .unwrap_or(ReplayGainMode::Off);
    if let Some(ref next) = next_track {
        let (rg_db, rg_peak) = select_replaygain(next, rg_mode);
        let _ = audio.set_next_replaygain_db(rg_db, rg_peak);
    } else {
        let _ = audio.set_next_replaygain_db(0.0, None);
    }
    let _ = audio.queue_next_uri(next_track.as_ref().map(|t| t.path.as_str()));
}

fn do_pause(app: &AppHandle, state: &AppState) -> Result<PlaybackStatePayload, String> {
    state.audio.pause().map_err(|e| e.to_string())?;
    let snap = state.audio.state();
    if let Ok(conn) = state.db.lock() {
        let _ = save_playback_position(&conn, snap.position_ms);
    }
    let payload = build_playback_payload(
        state.audio.as_ref(),
        &state.current_track,
        &state.restored_position_ms,
    );
    let _ = state.smtc.set_playback_status(payload.status);
    let _ = state
        .smtc
        .update_timeline(payload.position_ms, payload.duration_ms);
    state.taskbar.set_status(payload.status);
    state.taskbar.set_progress(payload.position_ms, payload.duration_ms);
    sync_window_taskbar_title(
        app,
        state.taskbar.as_ref(),
        payload.track.as_ref(),
        payload.status,
    );
    let _ = app.emit("playback:state", payload.clone());
    Ok(payload)
}

fn do_resume(app: &AppHandle, state: &AppState) -> Result<PlaybackStatePayload, String> {
    let snap = state.audio.state();
    if snap.status == PlaybackStatus::Stopped {
        let track_opt = state
            .current_track
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .or_else(|| {
                state
                    .queue
                    .lock()
                    .ok()
                    .and_then(|q| q.current_track().cloned())
            });
        if let Some(track) = track_opt {
            let restored = state.restored_position_ms.swap(0, Ordering::AcqRel);
            return start_track_playback(
                app,
                state.audio.as_ref(),
                state.smtc.as_ref(),
                state.taskbar.as_ref(),
                &state.cover_dir,
                &state.current_track,
                &state.replaygain_mode,
                &state.restored_position_ms,
                &state.explicit_stop,
                &state.last_recorded_track_id,
                track,
                if restored > 0 { Some(restored) } else { None },
            );
        }
    }

    state.explicit_stop.store(false, Ordering::Release);
    state.audio.resume().map_err(|e| e.to_string())?;
    let payload = build_playback_payload(
        state.audio.as_ref(),
        &state.current_track,
        &state.restored_position_ms,
    );
    let _ = state.smtc.set_playback_status(payload.status);
    let _ = state
        .smtc
        .update_timeline(payload.position_ms, payload.duration_ms);
    state.taskbar.set_status(payload.status);
    state.taskbar.set_progress(payload.position_ms, payload.duration_ms);
    sync_window_taskbar_title(
        app,
        state.taskbar.as_ref(),
        payload.track.as_ref(),
        payload.status,
    );
    let _ = app.emit("playback:state", payload.clone());
    Ok(payload)
}

fn do_stop(app: &AppHandle, state: &AppState) -> Result<PlaybackStatePayload, String> {
    state.explicit_stop.store(true, Ordering::Release);
    state.audio.stop().map_err(|e| e.to_string())?;
    flush_pending_tag_writes_inner(
        &state.db,
        &state.pending_tag_writes,
        &state.ignored_watch_paths,
        state.audio.as_ref(),
        true,
    );
    if let Ok(mut guard) = state.current_track.lock() {
        *guard = None;
    }
    let payload = build_playback_payload(
        state.audio.as_ref(),
        &state.current_track,
        &state.restored_position_ms,
    );
    let _ = state.smtc.set_playback_status(PlaybackStatus::Stopped);
    state.taskbar.set_status(PlaybackStatus::Stopped);
    sync_window_taskbar_title(app, state.taskbar.as_ref(), None, PlaybackStatus::Stopped);
    let _ = app.emit("playback:state", payload.clone());
    Ok(payload)
}

fn do_next(app: &AppHandle, state: &AppState) -> Result<PlaybackStatePayload, String> {
    let next_track = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.advance(false)
    };
    persist_queue(&state.db, &state.queue);
    emit_queue(app, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);
    maybe_extend_auto_mix_inner(
        app,
        &state.db,
        &state.queue,
        state.audio.as_ref(),
        &state.replaygain_mode,
        &state.auto_mix_enabled,
    );

    match next_track {
        Some(track) => {
            let res = start_track_playback(
                app,
                state.audio.as_ref(),
                state.smtc.as_ref(),
                state.taskbar.as_ref(),
                &state.cover_dir,
                &state.current_track,
                &state.replaygain_mode,
                &state.restored_position_ms,
                &state.explicit_stop,
                &state.last_recorded_track_id,
                track,
                None,
            );
            flush_pending_tag_writes_inner(
                &state.db,
                &state.pending_tag_writes,
                &state.ignored_watch_paths,
                state.audio.as_ref(),
                false,
            );
            res
        }
        None => do_stop(app, state),
    }
}

fn do_prev(app: &AppHandle, state: &AppState) -> Result<PlaybackStatePayload, String> {
    let snap = state.audio.state();
    if snap.status != PlaybackStatus::Stopped && snap.position_ms > 3000 {
        state.audio.seek_ms(0).map_err(|e| e.to_string())?;
        let payload = build_playback_payload(
            state.audio.as_ref(),
            &state.current_track,
            &state.restored_position_ms,
        );
        let _ = state.smtc.update_timeline(0, payload.duration_ms);
        state.taskbar.set_progress(0, payload.duration_ms);
        let _ = app.emit("playback:state", payload.clone());
        return Ok(payload);
    }

    let prev_track = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.previous()
    };
    persist_queue(&state.db, &state.queue);
    emit_queue(app, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);

    match prev_track {
        Some(track) => {
            let res = start_track_playback(
                app,
                state.audio.as_ref(),
                state.smtc.as_ref(),
                state.taskbar.as_ref(),
                &state.cover_dir,
                &state.current_track,
                &state.replaygain_mode,
                &state.restored_position_ms,
                &state.explicit_stop,
                &state.last_recorded_track_id,
                track,
                None,
            );
            flush_pending_tag_writes_inner(
                &state.db,
                &state.pending_tag_writes,
                &state.ignored_watch_paths,
                state.audio.as_ref(),
                false,
            );
            res
        }
        None => Ok(build_playback_payload(
            state.audio.as_ref(),
            &state.current_track,
            &state.restored_position_ms,
        )),
    }
}

fn read_bool_setting(conn: &Connection, key: &str, default: bool) -> bool {
    get_setting(conn, key)
        .ok()
        .flatten()
        .map(|v| v == "true")
        .unwrap_or(default)
}

fn is_supported_audio_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("mp3" | "flac" | "m4a" | "aac" | "wav" | "opus" | "alac")
    )
}

fn is_watch_relevant_event(event: &Event) -> bool {
    match event.kind {
        EventKind::Create(_) | EventKind::Remove(_) => true,
        EventKind::Modify(_) => event.paths.iter().any(|p| {
            is_supported_audio_path(p)
                || matches!(
                    p.file_name().and_then(|n| n.to_str()).map(|s| s.to_ascii_lowercase()).as_deref(),
                    Some(
                        "cover.jpg"
                            | "cover.jpeg"
                            | "cover.png"
                            | "cover.webp"
                            | "artist.jpg"
                            | "artist.jpeg"
                            | "artist.png"
                            | "artist.webp"
                            | "folder.jpg"
                            | "folder.jpeg"
                            | "folder.png"
                            | "front.jpg",
                    )
                )
        }),
        _ => false,
    }
}

fn spawn_background_scan(app: &AppHandle, state: &AppState) -> bool {
    if state
        .scanning
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return false;
    }

    let handle = app.clone();
    let db_path = state.db_path.clone();
    let cover_dir = state.cover_dir.clone();
    let scanning_flag = Arc::clone(&state.scanning);

    std::thread::spawn(move || {
        let result: Result<ScanSummary, String> = (|| {
            let mut conn = open_database(&db_path).map_err(|e| e.to_string())?;
            let scanner = WindowsStorageScanner;
            scan_library(&mut conn, &scanner, &cover_dir, |progress| {
                let _ = handle.emit("library:scan_progress", progress);
            })
            .map_err(|e| e.to_string())
        })();

        scanning_flag.store(false, Ordering::SeqCst);
        match result {
            Ok(summary) => {
                let _ = handle.emit("library:updated", summary);
            }
            Err(err) => {
                let _ = handle.emit("library:scan_error", err);
            }
        }
    });

    true
}

fn sync_folder_watcher(state: &AppState) {
    if let Ok(conn) = state.db.lock() {
        if let Ok(folders) = list_folders(&conn) {
            let roots = folders
                .into_iter()
                .filter(|f| f.source_kind == "local")
                .map(|f| f.path)
                .collect();
            let _ = state.watch_tx.send(WatcherControl::SyncRoots(roots));
        }
    }
}

fn open_external_audio_files(app: &AppHandle, raw_paths: &[String]) -> Result<(), String> {
    let valid_paths: Vec<String> = raw_paths
        .iter()
        .filter(|p| {
            let path = Path::new(p);
            path.is_file() && is_supported_audio_path(path)
        })
        .cloned()
        .collect();
    if valid_paths.is_empty() {
        return Ok(());
    }

    let state = app.state::<AppState>();
    let mut tracks = Vec::with_capacity(valid_paths.len());
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        for (idx, raw_path) in valid_paths.iter().enumerate() {
            let p_norm = normalize_path(raw_path);
            if let Some(found) = get_track_by_path_norm(&conn, &p_norm).map_err(|e| e.to_string())? {
                tracks.push(found);
            } else {
                let path = Path::new(raw_path);
                let extracted = extract_track_metadata(path);
                let cover_hash = extracted
                    .cover_bytes
                    .as_deref()
                    .and_then(|b| ensure_cover_cached(b, &state.cover_dir));
                let temp_id = -((idx as i64) + 1);
                tracks.push(LibraryTrack {
                    id: temp_id,
                    album_id: temp_id,
                    artist_id: temp_id,
                    path: raw_path.clone(),
                    title: extracted.title,
                    artist: extracted.artist,
                    album: extracted.album,
                    genre: extracted.genre,
                    codec: extracted.codec,
                    bitrate_kbps: extracted.bitrate_kbps,
                    sample_rate: extracted.sample_rate,
                    channels: extracted.channels,
                    track_number: extracted.track_number,
                    disc_number: extracted.disc_number,
                    duration_ms: extracted.duration_ms,
                    cover_hash,
                    play_count: 0,
                    is_favourite: false,
                    replaygain_track_db: extracted.replaygain_track_db,
                    replaygain_track_peak: extracted.replaygain_track_peak,
                    replaygain_album_db: extracted.replaygain_album_db,
                    replaygain_album_peak: extracted.replaygain_album_peak,
                    source_kind: "local".to_string(),
                    remote_id: None,
                    cache_state: "local".to_string(),
                });
            }
        }
    }

    let first_track = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.set_queue(tracks, 0, Some("Open With".to_string()), None)
    };
    persist_queue(&state.db, &state.queue);
    emit_queue(app, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);

    if let Some(track) = first_track {
        let _ = start_track_playback(
            app,
            state.audio.as_ref(),
            state.smtc.as_ref(),
            state.taskbar.as_ref(),
            &state.cover_dir,
            &state.current_track,
            &state.replaygain_mode,
            &state.restored_position_ms,
            &state.explicit_stop,
            &state.last_recorded_track_id,
            track,
            None,
        )?;
    }
    Ok(())
}

#[tauri::command]
fn get_app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let auto_rescan = read_bool_setting(&conn, "auto_rescan_on_launch", true);
    let auto_watch = read_bool_setting(&conn, "auto_watch_folders", true);
    let musicbrainz_enabled = read_bool_setting(&conn, "musicbrainz_enabled", false);

    Ok(AppInfo {
        name: "tonedeaf",
        version: env!("CARGO_PKG_VERSION"),
        cover_dir: state.cover_dir.to_string_lossy().into_owned(),
        auto_rescan_on_launch: auto_rescan,
        auto_watch_folders: auto_watch,
        musicbrainz_enabled,
    })
}

#[tauri::command]
fn set_auto_rescan(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    set_setting(
        &conn,
        "auto_rescan_on_launch",
        if enabled { "true" } else { "false" },
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_set_desktop_settings(
    state: State<'_, AppState>,
    settings: DesktopSettingsPayload,
) -> Result<(), String> {
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        set_setting(
            &conn,
            "auto_rescan_on_launch",
            if settings.auto_rescan_on_launch { "true" } else { "false" },
        )
        .map_err(|e| e.to_string())?;
        set_setting(
            &conn,
            "auto_watch_folders",
            if settings.auto_watch_folders { "true" } else { "false" },
        )
        .map_err(|e| e.to_string())?;
        set_setting(
            &conn,
            "musicbrainz_enabled",
            if settings.musicbrainz_enabled { "true" } else { "false" },
        )
        .map_err(|e| e.to_string())?;
    }

    state
        .auto_watch_folders
        .store(settings.auto_watch_folders, Ordering::Release);
    let _ = state
        .watch_tx
        .send(WatcherControl::SetEnabled(settings.auto_watch_folders));
    if settings.auto_watch_folders {
        sync_folder_watcher(&state);
    }

    Ok(())
}

#[tauri::command]
fn cmd_consume_pending_open_files(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let files = {
        let mut guard = state.pending_open_files.lock().map_err(|e| e.to_string())?;
        std::mem::take(&mut *guard)
    };
    if !files.is_empty() {
        open_external_audio_files(&app, &files)?;
    }
    Ok(())
}

#[tauri::command]
fn cmd_get_theme_settings(state: State<'_, AppState>) -> Result<ThemeSettingsPayload, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    Ok(ThemeSettingsPayload {
        mode: get_setting(&conn, "theme_mode")
            .map_err(|e| e.to_string())?
            .unwrap_or_else(|| "system".to_string()),
        palette: get_setting(&conn, "theme_palette")
            .map_err(|e| e.to_string())?
            .unwrap_or_else(|| "clean".to_string()),
        density: get_setting(&conn, "grid_density")
            .map_err(|e| e.to_string())?
            .unwrap_or_else(|| "comfortable".to_string()),
        artwork_accent: get_setting(&conn, "artwork_accent")
            .map_err(|e| e.to_string())?
            .map(|v| v == "true")
            .unwrap_or(true),
    })
}

#[tauri::command]
fn cmd_set_theme_settings(
    state: State<'_, AppState>,
    settings: ThemeSettingsPayload,
) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    set_setting(&conn, "theme_mode", &settings.mode).map_err(|e| e.to_string())?;
    set_setting(&conn, "theme_palette", &settings.palette).map_err(|e| e.to_string())?;
    set_setting(&conn, "grid_density", &settings.density).map_err(|e| e.to_string())?;
    set_setting(
        &conn,
        "artwork_accent",
        if settings.artwork_accent { "true" } else { "false" },
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ActiveSkinPayload {
    skin_id: String,
    scheme_id: String,
    scheme_modes: Vec<String>,
    base_layout: String,
    params: std::collections::HashMap<String, serde_json::Value>,
    css_template: String,
    asset_files: std::collections::HashMap<String, String>,
    warnings: Vec<String>,
}

fn read_str_setting(conn: &rusqlite::Connection, key: &str, default: &str) -> String {
    get_setting(conn, key)
        .ok()
        .flatten()
        .unwrap_or_else(|| default.to_string())
}

fn write_str_setting(conn: &rusqlite::Connection, key: &str, value: &str) -> Result<(), String> {
    set_setting(conn, key, value).map_err(|e| e.to_string())
}

fn build_active_skin_payload(
    conn: &rusqlite::Connection,
    registry: &[CachedSkinRecord],
    warnings: Vec<String>,
) -> ActiveSkinPayload {
    let requested_skin = read_str_setting(conn, "active_skin_id", "clean");
    let requested_scheme = read_str_setting(conn, "active_skin_scheme", "default");
    let params_json = read_str_setting(conn, "active_skin_params", "{}");
    let mut params: std::collections::HashMap<String, serde_json::Value> =
        serde_json::from_str(&params_json).unwrap_or_default();

    if requested_skin == "clean" {
        let builtin = builtin_clean_skin_summary();
        let scheme = builtin
            .schemes
            .iter()
            .find(|s| s.id == requested_scheme)
            .unwrap_or(&builtin.schemes[0]);
        return ActiveSkinPayload {
            skin_id: "clean".to_string(),
            scheme_id: scheme.id.clone(),
            scheme_modes: scheme.modes.clone(),
            base_layout: "clean".to_string(),
            params,
            css_template: String::new(),
            asset_files: std::collections::HashMap::new(),
            warnings,
        };
    }

    if let Some(record) = registry.iter().find(|r| r.manifest.id == requested_skin) {
        for spec in &record.manifest.parameters {
            params
                .entry(spec.id.clone())
                .or_insert_with(|| spec.default.clone());
        }
        let scheme = record
            .manifest
            .schemes
            .iter()
            .find(|s| s.id == requested_scheme)
            .or_else(|| record.manifest.schemes.first());
        let (scheme_id, scheme_modes) = match scheme {
            Some(s) => (s.id.clone(), s.modes.clone()),
            None => (
                "default".to_string(),
                vec!["light".to_string(), "dark".to_string()],
            ),
        };
        let (css_template, _scheme_modes) =
            build_skin_css_with_placeholders(record, &scheme_id);
        let asset_files = record
            .asset_files
            .iter()
            .map(|(rel, abs)| (rel.clone(), abs.to_string_lossy().to_string()))
            .collect();
        return ActiveSkinPayload {
            skin_id: record.manifest.id.clone(),
            scheme_id,
            scheme_modes,
            base_layout: record.manifest.base_layout.clone(),
            params,
            css_template,
            asset_files,
            warnings,
        };
    }

    let builtin = builtin_clean_skin_summary();
    ActiveSkinPayload {
        skin_id: "clean".to_string(),
        scheme_id: builtin.schemes[0].id.clone(),
        scheme_modes: builtin.schemes[0].modes.clone(),
        base_layout: "clean".to_string(),
        params: std::collections::HashMap::new(),
        css_template: String::new(),
        asset_files: std::collections::HashMap::new(),
        warnings,
    }
}

#[tauri::command]
fn cmd_list_skins(state: State<'_, AppState>) -> Result<Vec<SkinSummary>, String> {
    let (records, _warnings) = load_all_skins(&state.skins_dir, &state.skins_cache_dir);
    let mut reg = state.skins_registry.lock().map_err(|e| e.to_string())?;
    *reg = records;
    let mut list = vec![builtin_clean_skin_summary()];
    list.extend(reg.iter().map(summary_from_record));
    Ok(list)
}

#[tauri::command]
fn cmd_get_active_skin(state: State<'_, AppState>) -> Result<ActiveSkinPayload, String> {
    let (records, warnings) = load_all_skins(&state.skins_dir, &state.skins_cache_dir);
    let mut reg = state.skins_registry.lock().map_err(|e| e.to_string())?;
    *reg = records;
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    Ok(build_active_skin_payload(&conn, &reg, warnings))
}

#[tauri::command]
fn cmd_set_active_skin(
    state: State<'_, AppState>,
    skin_id: String,
    scheme_id: Option<String>,
    params: Option<std::collections::HashMap<String, serde_json::Value>>,
) -> Result<ActiveSkinPayload, String> {
    let reg = state.skins_registry.lock().map_err(|e| e.to_string())?;
    if skin_id != "clean" && !reg.iter().any(|r| r.manifest.id == skin_id) {
        return Err(format!("Unknown skin '{}'", skin_id));
    }
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let prev_skin = read_str_setting(&conn, "active_skin_id", "clean");
    write_str_setting(&conn, "active_skin_id", &skin_id)?;
    if let Some(scheme) = scheme_id {
        write_str_setting(&conn, "active_skin_scheme", &scheme)?;
    } else if skin_id == "clean" {
        write_str_setting(&conn, "active_skin_scheme", "default")?;
    } else if let Some(record) = reg.iter().find(|r| r.manifest.id == skin_id) {
        if let Some(first_scheme) = record.manifest.schemes.first() {
            write_str_setting(&conn, "active_skin_scheme", &first_scheme.id)?;
        }
    }
    if let Some(p) = params {
        let json = serde_json::to_string(&p).map_err(|e| e.to_string())?;
        write_str_setting(&conn, "active_skin_params", &json)?;
    } else if prev_skin != skin_id {
        write_str_setting(&conn, "active_skin_params", "{}")?;
    }
    Ok(build_active_skin_payload(&conn, &reg, Vec::new()))
}

#[tauri::command]
fn cmd_inspect_local_skin(zip_path: String) -> Result<LocalSkinInspection, String> {
    inspect_skin_zip(std::path::Path::new(&zip_path)).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_import_local_skin(
    state: State<'_, AppState>,
    zip_path: String,
) -> Result<SkinSummary, String> {
    let src_path = std::path::Path::new(&zip_path);
    let record = ingest_skin_zip(src_path, &state.skins_cache_dir)
        .map_err(|e| e.to_string())?;

    std::fs::create_dir_all(&state.skins_dir).map_err(|e| e.to_string())?;
    let conflicting_folder = state.skins_dir.join(&record.manifest.id);
    if conflicting_folder.is_dir() {
        let _ = std::fs::remove_dir_all(&conflicting_folder);
    }
    let dest_zip = state
        .skins_dir
        .join(format!("{}.tdskin", record.manifest.id));
    let same_file = match (
        std::fs::canonicalize(src_path),
        std::fs::canonicalize(&dest_zip),
    ) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !same_file {
        std::fs::copy(src_path, &dest_zip).map_err(|e| e.to_string())?;
    }

    let summary = summary_from_record(&record);
    let mut reg = state.skins_registry.lock().map_err(|e| e.to_string())?;
    reg.retain(|r| r.manifest.id != record.manifest.id);
    reg.push(record);
    Ok(summary)
}

#[tauri::command]
fn cmd_remove_skin(state: State<'_, AppState>, skin_id: String) -> Result<(), String> {
    if !tonedeaf_core::skins::is_valid_skin_id(&skin_id) {
        return Err(format!("Invalid skin id '{skin_id}'."));
    }
    if skin_id == "clean" {
        return Err("Cannot remove built-in skin".to_string());
    }
    let cache_subdir = state.skins_cache_dir.join(&skin_id);
    if cache_subdir.exists() {
        let _ = std::fs::remove_dir_all(&cache_subdir);
    }
    let zip_file = state.skins_dir.join(format!("{}.tdskin", skin_id));
    if zip_file.exists() {
        let _ = std::fs::remove_file(&zip_file);
    }
    let folder_dir = state.skins_dir.join(&skin_id);
    if folder_dir.exists() {
        let _ = std::fs::remove_dir_all(&folder_dir);
    }
    {
        let mut reg = state.skins_registry.lock().map_err(|e| e.to_string())?;
        reg.retain(|r| r.manifest.id != skin_id);
    }
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    if read_str_setting(&conn, "active_skin_id", "clean") == skin_id {
        write_str_setting(&conn, "active_skin_id", "clean")?;
        write_str_setting(&conn, "active_skin_scheme", "default")?;
    }
    Ok(())
}

#[tauri::command]
fn cmd_open_skins_folder(state: State<'_, AppState>) -> Result<(), String> {
    std::fs::create_dir_all(&state.skins_dir).map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&state.skins_dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = &state.skins_dir;
    }
    Ok(())
}

fn finalize_staged_skin_install(
    skins_dir: &Path,
    skins_registry: &Arc<Mutex<Vec<CachedSkinRecord>>>,
    staged_file: &Path,
    record: CachedSkinRecord,
) -> Result<SkinSummary, String> {
    std::fs::create_dir_all(skins_dir).map_err(|e| e.to_string())?;
    let conflicting_folder = skins_dir.join(&record.manifest.id);
    if conflicting_folder.is_dir() {
        let _ = std::fs::remove_dir_all(&conflicting_folder);
    }
    let dest_zip = skins_dir.join(format!("{}.tdskin", record.manifest.id));
    std::fs::copy(staged_file, &dest_zip).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(staged_file);

    let summary = summary_from_record(&record);
    let mut reg = skins_registry.lock().map_err(|e| e.to_string())?;
    reg.retain(|r| r.manifest.id != record.manifest.id);
    reg.push(record);
    Ok(summary)
}

fn marketplace_staging_dir(marketplace_cache_dir: &Path) -> PathBuf {
    marketplace_cache_dir.join("staging")
}

#[tauri::command]
async fn cmd_marketplace_fetch_catalog(
    state: State<'_, AppState>,
    force_refresh: bool,
) -> Result<MarketplaceCatalogResponse, String> {
    let index_url = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let raw = read_str_setting(&conn, "marketplace_index_url", "");
        if raw.trim().is_empty() {
            DEFAULT_MARKETPLACE_INDEX_URL.to_string()
        } else {
            raw.trim().to_string()
        }
    };

    let mut installed_skins = HashMap::new();
    let clean = builtin_clean_skin_summary();
    installed_skins.insert(clean.id, clean.version);
    {
        let reg = state.skins_registry.lock().map_err(|e| e.to_string())?;
        for rec in reg.iter() {
            installed_skins.insert(rec.manifest.id.clone(), rec.manifest.version.clone());
        }
    }

    let mut installed_plugins = HashMap::new();
    installed_plugins.insert(GOOGLE_DRIVE_PLUGIN_ID.to_string(), "1.4.0".to_string());
    {
        let reg = state.plugins_registry.lock().map_err(|e| e.to_string())?;
        for rec in reg.iter() {
            installed_plugins.insert(rec.manifest.id.clone(), rec.manifest.version.clone());
        }
    }

    let cache_dir = state.marketplace_cache_dir.clone();
    let gov = state.network_governor.clone();
    let app_version = env!("CARGO_PKG_VERSION").to_string();

    tauri::async_runtime::spawn_blocking(move || {
        fetch_marketplace_catalog(
            &gov,
            &cache_dir,
            &index_url,
            &app_version,
            &installed_skins,
            &installed_plugins,
            force_refresh,
            false,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Marketplace task failed: {e}"))?
}

fn finalize_staged_plugin_install(
    state: &AppState,
    staged_file: &Path,
    mut record: InstalledPluginRecord,
) -> Result<Vec<PluginDescriptor>, String> {
    std::fs::create_dir_all(&state.plugins_dir).map_err(|e| e.to_string())?;
    let dest_zip = state
        .plugins_dir
        .join(format!("{}.tdplugin", record.manifest.id));
    let same_file = match (
        std::fs::canonicalize(staged_file),
        std::fs::canonicalize(&dest_zip),
    ) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !same_file {
        std::fs::copy(staged_file, &dest_zip).map_err(|e| e.to_string())?;
    }
    record.archive_path = dest_zip;

    let plugin_id = record.manifest.id.clone();
    let default_hosts = record.manifest.default_allowed_hosts.clone();
    let all_records = {
        let mut reg = state.plugins_registry.lock().map_err(|e| e.to_string())?;
        reg.retain(|r| r.manifest.id != plugin_id);
        reg.push(record);
        reg.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
        reg.clone()
    };

    if !default_hosts.is_empty() {
        let snap = state.network_governor.snapshot();
        if !snap.plugin_allowlists.contains_key(&plugin_id) {
            state
                .network_governor
                .set_plugin_allowlist(&plugin_id, default_hosts);
            let updated_snap = state.network_governor.snapshot();
            if let Ok(json) = serde_json::to_string(&updated_snap.plugin_allowlists) {
                if let Ok(conn) = state.db.lock() {
                    let _ = set_setting(&conn, "plugin_host_allowlists", &json);
                }
            }
        }
    }

    let mut map = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        read_plugin_enabled_map(&conn)
    };
    map.insert(plugin_id, true);
    let json = serde_json::to_string(&map).map_err(|e| e.to_string())?;
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        set_setting(&conn, "plugin_enabled_map", &json).map_err(|e| e.to_string())?;
    }
    Ok(list_all_plugins(&all_records, &map))
}

#[tauri::command]
fn cmd_inspect_local_plugin(zip_path: String) -> Result<LocalPluginInspection, String> {
    inspect_plugin_zip(Path::new(&zip_path)).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_import_local_plugin(
    state: State<'_, AppState>,
    zip_path: String,
) -> Result<Vec<PluginDescriptor>, String> {
    let src_path = Path::new(&zip_path);
    let record = ingest_plugin_zip(src_path).map_err(|e| e.to_string())?;
    finalize_staged_plugin_install(&state, src_path, record)
}

#[tauri::command]
fn cmd_remove_plugin(
    app: AppHandle,
    state: State<'_, AppState>,
    plugin_id: String,
) -> Result<Vec<PluginDescriptor>, String> {
    if !tonedeaf_core::plugins::is_valid_plugin_id(&plugin_id) {
        return Err(format!("Invalid plugin id '{plugin_id}'."));
    }
    if plugin_id == GOOGLE_DRIVE_PLUGIN_ID {
        return Err("Cannot uninstall built-in integration.".to_string());
    }
    if plugin_id == ONLINE_RADIO_PLUGIN_ID {
        let radio_running = state
            .radio_session
            .lock()
            .map(|r| r.active_station.is_some())
            .unwrap_or(false)
            || state.audio.live_stream_state().active;
        if radio_running {
            stop_radio_session_inner(&app, &state);
        }
    }
    let archive_paths: Vec<std::path::PathBuf> = state
        .plugins_registry
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .filter(|r| r.manifest.id == plugin_id)
        .map(|r| r.archive_path.clone())
        .collect();
    if let Ok(canon_dir) = std::fs::canonicalize(&state.plugins_dir) {
        for p in archive_paths {
            if let Ok(canon_file) = std::fs::canonicalize(&p) {
                if canon_file.parent() == Some(canon_dir.as_path()) && canon_file.is_file() {
                    let _ = std::fs::remove_file(&canon_file);
                }
            }
        }
    }
    let plugin_file = state.plugins_dir.join(format!("{plugin_id}.tdplugin"));
    if plugin_file.exists() {
        let _ = std::fs::remove_file(&plugin_file);
    }
    let zip_file = state.plugins_dir.join(format!("{plugin_id}.zip"));
    if zip_file.exists() {
        let _ = std::fs::remove_file(&zip_file);
    }
    let all_records = {
        let mut reg = state.plugins_registry.lock().map_err(|e| e.to_string())?;
        reg.retain(|r| r.manifest.id != plugin_id);
        reg.clone()
    };
    let mut map = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        read_plugin_enabled_map(&conn)
    };
    map.remove(&plugin_id);
    let json = serde_json::to_string(&map).map_err(|e| e.to_string())?;
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        set_setting(&conn, "plugin_enabled_map", &json).map_err(|e| e.to_string())?;
    }
    Ok(list_all_plugins(&all_records, &map))
}

#[tauri::command]
async fn cmd_marketplace_install_plugin(
    state: State<'_, AppState>,
    entry: MarketplaceEntry,
) -> Result<Vec<PluginDescriptor>, String> {
    let gov = state.network_governor.clone();
    let staging_dir = marketplace_staging_dir(&state.marketplace_cache_dir);
    let app_version = env!("CARGO_PKG_VERSION").to_string();

    let (record, staged_file) = tauri::async_runtime::spawn_blocking(move || {
        download_and_verify_marketplace_plugin(&gov, &entry, &staging_dir, &app_version, false)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Marketplace plugin install failed: {e}"))??;

    let res = finalize_staged_plugin_install(&state, &staged_file, record);
    let _ = std::fs::remove_file(&staged_file);
    res
}

#[tauri::command]
async fn cmd_marketplace_install_skin(
    state: State<'_, AppState>,
    entry: MarketplaceEntry,
) -> Result<SkinSummary, String> {
    let gov = state.network_governor.clone();
    let staging_dir = marketplace_staging_dir(&state.marketplace_cache_dir);
    let skins_cache_dir = state.skins_cache_dir.clone();
    let skins_dir = state.skins_dir.clone();
    let skins_registry = Arc::clone(&state.skins_registry);
    let app_version = env!("CARGO_PKG_VERSION").to_string();

    let (record, staged_file) = tauri::async_runtime::spawn_blocking(move || {
        download_and_verify_marketplace_skin(
            &gov,
            &entry,
            &staging_dir,
            &skins_cache_dir,
            &app_version,
            false,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Marketplace install failed: {e}"))??;

    finalize_staged_skin_install(&skins_dir, &skins_registry, &staged_file, record)
}

#[tauri::command]
async fn cmd_marketplace_resolve_github_repo(
    state: State<'_, AppState>,
    repo_url: String,
) -> Result<GithubRepoResolution, String> {
    let gov = state.network_governor.clone();
    let staging_dir = marketplace_staging_dir(&state.marketplace_cache_dir);
    let app_version = env!("CARGO_PKG_VERSION").to_string();

    tauri::async_runtime::spawn_blocking(move || {
        resolve_github_repo_skin(&gov, &repo_url, &staging_dir, &app_version, None, false)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("GitHub lookup failed: {e}"))?
}

fn validate_staged_path_in_dir(staging_dir: &Path, raw_path: &str) -> Result<PathBuf, String> {
    let canonical_staging = std::fs::canonicalize(staging_dir)
        .map_err(|e| format!("Marketplace staging folder unavailable: {e}"))?;
    let canonical_target = std::fs::canonicalize(Path::new(raw_path))
        .map_err(|e| format!("Staged skin file not found: {e}"))?;
    if !canonical_target.starts_with(&canonical_staging) || !canonical_target.is_file() {
        return Err("Refusing to access file outside marketplace staging folder.".to_string());
    }
    Ok(canonical_target)
}

#[tauri::command]
fn cmd_marketplace_confirm_staged_skin(
    state: State<'_, AppState>,
    staged_path: String,
) -> Result<SkinSummary, String> {
    let staging_dir = marketplace_staging_dir(&state.marketplace_cache_dir);
    let canonical_file = validate_staged_path_in_dir(&staging_dir, &staged_path)?;
    let record = ingest_skin_zip(&canonical_file, &state.skins_cache_dir)
        .map_err(|e| e.to_string())?;
    finalize_staged_skin_install(&state.skins_dir, &state.skins_registry, &canonical_file, record)
}

#[tauri::command]
fn cmd_marketplace_discard_staged_skin(
    state: State<'_, AppState>,
    staged_path: String,
) -> Result<(), String> {
    let staging_dir = marketplace_staging_dir(&state.marketplace_cache_dir);
    if !staging_dir.exists() {
        return Ok(());
    }
    let canonical_file = validate_staged_path_in_dir(&staging_dir, &staged_path)?;
    let _ = std::fs::remove_file(canonical_file);
    Ok(())
}

#[tauri::command]
fn cmd_marketplace_set_index_url(
    state: State<'_, AppState>,
    url: String,
) -> Result<String, String> {
    let trimmed = url.trim();
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    if trimmed.is_empty() {
        write_str_setting(&conn, "marketplace_index_url", "")?;
        return Ok(DEFAULT_MARKETPLACE_INDEX_URL.to_string());
    }
    validate_https_url(trimmed, false).map_err(|e| e.to_string())?;
    write_str_setting(&conn, "marketplace_index_url", trimmed)?;
    Ok(trimmed.to_string())
}

#[tauri::command]
fn cmd_get_developer_mode(state: State<'_, AppState>) -> Result<bool, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    Ok(read_bool_setting(&conn, "developer_mode", false))
}

#[tauri::command]
fn cmd_set_developer_mode(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    write_str_setting(
        &conn,
        "developer_mode",
        if enabled { "true" } else { "false" },
    )
}

#[tauri::command]
fn cmd_get_album_accent(
    state: State<'_, AppState>,
    album_id: i64,
) -> Result<Option<ArtworkAccent>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    get_or_compute_album_accent(&conn, album_id, &state.cover_dir).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_list_folders(state: State<'_, AppState>) -> Result<Vec<MusicFolder>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    list_folders(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_add_folder(state: State<'_, AppState>, path: String) -> Result<MusicFolder, String> {
    let folder = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        add_folder(&conn, &path).map_err(|e| e.to_string())?
    };
    sync_folder_watcher(&state);
    Ok(folder)
}

#[tauri::command]
fn cmd_remove_folder(state: State<'_, AppState>, folder_id: i64) -> Result<(), String> {
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        remove_folder(&conn, folder_id).map_err(|e| e.to_string())?;
    }
    sync_folder_watcher(&state);
    Ok(())
}

#[tauri::command]
fn cmd_start_scan(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    let local_started = spawn_background_scan(&app, &state);
    let gdrive_started = if !state.network_governor.is_offline() {
        spawn_gdrive_sync(&app, &state, false)
    } else {
        false
    };
    Ok(local_started || gdrive_started)
}

#[tauri::command]
fn cmd_get_albums(
    state: State<'_, AppState>,
    offset: i64,
    limit: i64,
    sort: String,
) -> Result<Vec<AlbumSummary>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    get_albums(&conn, offset, limit, &sort).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_get_album_detail(
    state: State<'_, AppState>,
    album_id: i64,
) -> Result<Option<AlbumDetail>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    get_album_detail(&conn, album_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_get_artists(
    state: State<'_, AppState>,
    offset: i64,
    limit: i64,
) -> Result<Vec<ArtistSummary>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    get_artists(&conn, offset, limit).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_get_artist_detail(
    state: State<'_, AppState>,
    artist_id: i64,
) -> Result<Option<ArtistDetail>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    get_artist_detail(&conn, artist_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_get_tracks(
    state: State<'_, AppState>,
    offset: i64,
    limit: i64,
    only_favourites: bool,
    sort_by: String,
    sort_dir: String,
) -> Result<Vec<LibraryTrack>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    get_tracks(&conn, offset, limit, only_favourites, &sort_by, &sort_dir)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_get_home_feed(state: State<'_, AppState>) -> Result<HomeFeed, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    get_home_feed(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_get_lyrics(
    state: State<'_, AppState>,
    track_id: i64,
) -> Result<Option<LyricsResult>, String> {
    let (track, offset_ms) = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let t = get_track_by_id(&conn, track_id).map_err(|e| e.to_string())?;
        let offset = get_lyrics_offset_ms(&conn, track_id).unwrap_or(0);
        (t, offset)
    };
    let Some(track) = track else {
        return Ok(None);
    };
    let mut res = resolve_local_lyrics(Path::new(&track.path), &state.lyrics_dir, track_id);
    if let Some(ref mut r) = res {
        r.offset_ms = offset_ms;
    }
    Ok(res)
}

#[derive(Deserialize)]
struct LrcLibResponse {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

#[tauri::command]
async fn cmd_fetch_online_lyrics(
    state: State<'_, AppState>,
    track_id: i64,
) -> Result<Option<LyricsResult>, String> {
    let lrclib_host = state
        .network_governor
        .authorize_url(None, "https://lrclib.net/api/get", "lyrics lookup")
        .map_err(|e| e.to_string())?;

    let (track, lyrics_dir) = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let t = get_track_by_id(&conn, track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "track not found".to_string())?;
        (t, state.lyrics_dir.clone())
    };

    let duration_secs = (track.duration_ms / 1000).max(1);
    let client = reqwest::Client::builder()
        .user_agent("tonedeaf/1.3.0 (https://github.com/somewherefm/tonedeaf)")
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let mut raw: Option<String> = None;

    if let Ok(resp) = client
        .get("https://lrclib.net/api/get")
        .query(&[
            ("track_name", track.title.as_str()),
            ("artist_name", track.artist.as_str()),
            ("album_name", track.album.as_str()),
            ("duration", &duration_secs.to_string()),
        ])
        .send()
        .await
    {
        let approx_bytes = resp.content_length().unwrap_or(512);
        state
            .network_governor
            .record_transfer(&lrclib_host, "lyrics lookup", approx_bytes);
        if resp.status().is_success() {
            if let Ok(body) = resp.json::<LrcLibResponse>().await {
                raw = body
                    .synced_lyrics
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| body.plain_lyrics.filter(|s| !s.trim().is_empty()));
            }
        }
    }

    // Fallback to LRCLIB search endpoint when exact duration/album match fails
    if raw.is_none() {
        let unknown_artist = track.artist.trim().is_empty()
            || track.artist.eq_ignore_ascii_case("unknown artist");
        let search_req = if unknown_artist {
            client
                .get("https://lrclib.net/api/search")
                .query(&[("q", track.title.as_str())])
        } else {
            client
                .get("https://lrclib.net/api/search")
                .query(&[
                    ("track_name", track.title.as_str()),
                    ("artist_name", track.artist.as_str()),
                ])
        };

        let resp = search_req
            .send()
            .await
            .map_err(|e| format!("LRCLIB search failed: {e}"))?;
        let approx_bytes = resp.content_length().unwrap_or(512);
        state
            .network_governor
            .record_transfer(&lrclib_host, "lyrics lookup", approx_bytes);
        if resp.status().is_success() {
            if let Ok(results) = resp.json::<Vec<LrcLibResponse>>().await {
                raw = results
                    .iter()
                    .find_map(|item| {
                        item.synced_lyrics
                            .as_ref()
                            .filter(|s| !s.trim().is_empty())
                            .cloned()
                    })
                    .or_else(|| {
                        results.into_iter().find_map(|item| {
                            item.plain_lyrics.filter(|s| !s.trim().is_empty())
                        })
                    });
            }
        }
    }

    let Some(raw_text) = raw else {
        return Ok(None);
    };

    let _ = save_cached_lyrics(&lyrics_dir, track_id, &raw_text);
    let offset_ms = state
        .db
        .lock()
        .ok()
        .and_then(|conn| get_lyrics_offset_ms(&conn, track_id).ok())
        .unwrap_or(0);
    let mut parsed = parse_lrc(&raw_text, "LRCLIB");
    parsed.offset_ms = offset_ms;
    Ok(Some(parsed))
}

#[tauri::command]
fn cmd_set_lyrics_offset(
    state: State<'_, AppState>,
    track_id: i64,
    offset_ms: i64,
) -> Result<i64, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    set_lyrics_offset_ms(&conn, track_id, offset_ms).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_toggle_favourite(state: State<'_, AppState>, track_id: i64) -> Result<bool, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    toggle_favourite(&conn, track_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_search_library(
    state: State<'_, AppState>,
    query: String,
    limit: i64,
) -> Result<SearchResults, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    search_library(&conn, &query, limit).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_get_history(state: State<'_, AppState>, limit: i64) -> Result<Vec<HistoryEntry>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    get_history(&conn, limit).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_list_playlists(state: State<'_, AppState>) -> Result<Vec<PlaylistSummary>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    list_playlists(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_create_playlist(
    state: State<'_, AppState>,
    name: String,
) -> Result<PlaylistSummary, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    create_playlist(&conn, &name).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_rename_playlist(
    state: State<'_, AppState>,
    playlist_id: i64,
    name: String,
) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    rename_playlist(&conn, playlist_id, &name).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_set_playlist_cover(
    state: State<'_, AppState>,
    playlist_id: i64,
    image_path: Option<String>,
) -> Result<Option<String>, String> {
    let cover_hash = match image_path {
        Some(path) => {
            let bytes = std::fs::read(&path)
                .map_err(|e| format!("Failed to read cover image '{path}': {e}"))?;
            let hash = ensure_cover_cached(&bytes, &state.cover_dir)
                .ok_or_else(|| "Unsupported or invalid cover image.".to_string())?;
            Some(hash)
        }
        None => None,
    };
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    set_playlist_cover(&conn, playlist_id, cover_hash.as_deref()).map_err(|e| e.to_string())?;
    Ok(cover_hash)
}

#[tauri::command]
fn cmd_delete_playlist(state: State<'_, AppState>, playlist_id: i64) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    delete_playlist(&conn, playlist_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_get_playlist_detail(
    state: State<'_, AppState>,
    playlist_id: i64,
) -> Result<Option<PlaylistDetail>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    get_playlist_detail(&conn, playlist_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_add_tracks_to_playlist(
    state: State<'_, AppState>,
    playlist_id: i64,
    track_ids: Vec<i64>,
) -> Result<(), String> {
    let mut conn = state.db.lock().map_err(|e| e.to_string())?;
    add_tracks_to_playlist(&mut conn, playlist_id, &track_ids).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_remove_playlist_track(
    state: State<'_, AppState>,
    playlist_id: i64,
    position: usize,
) -> Result<(), String> {
    let mut conn = state.db.lock().map_err(|e| e.to_string())?;
    remove_playlist_track(&mut conn, playlist_id, position).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_move_playlist_track(
    state: State<'_, AppState>,
    playlist_id: i64,
    from_pos: usize,
    to_pos: usize,
) -> Result<(), String> {
    let mut conn = state.db.lock().map_err(|e| e.to_string())?;
    move_playlist_track(&mut conn, playlist_id, from_pos, to_pos).map_err(|e| e.to_string())
}

fn reload_updated_tracks_in_player(
    app: &AppHandle,
    state: &AppState,
    edited_track_ids: &[i64],
    was_playing: bool,
    resume_pos_ms: Option<u64>,
) {
    let updated_map: std::collections::HashMap<i64, LibraryTrack> = {
        let Ok(conn) = state.db.lock() else {
            return;
        };
        edited_track_ids
            .iter()
            .filter_map(|&id| get_track_by_id(&conn, id).ok().flatten().map(|t| (id, t)))
            .collect()
    };

    if let Ok(mut q) = state.queue.lock() {
        for item in &mut q.items {
            if let Some(fresh) = updated_map.get(&item.id) {
                *item = fresh.clone();
            }
        }
    }
    emit_queue(app, &state.queue);
    persist_queue(&state.db, &state.queue);

    let active_fresh = {
        let mut guard = state.current_track.lock().ok();
        if let Some(ref mut slot) = guard {
            if let Some(cur) = slot.as_ref() {
                if let Some(fresh) = updated_map.get(&cur.id) {
                    **slot = Some(fresh.clone());
                    Some(fresh.clone())
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    };

    if let Some(fresh_track) = active_fresh {
        if let Some(pos_ms) = resume_pos_ms {
            if start_track_playback(
                app,
                state.audio.as_ref(),
                state.smtc.as_ref(),
                state.taskbar.as_ref(),
                &state.cover_dir,
                &state.current_track,
                &state.replaygain_mode,
                &state.restored_position_ms,
                &state.explicit_stop,
                &state.last_recorded_track_id,
                fresh_track.clone(),
                Some(pos_ms),
            )
            .is_ok()
                && !was_playing
            {
                let _ = do_pause(app, state);
            }
        } else {
            let payload = build_playback_payload(
                state.audio.as_ref(),
                &state.current_track,
                &state.restored_position_ms,
            );
            sync_window_taskbar_title(
                app,
                state.taskbar.as_ref(),
                payload.track.as_ref(),
                payload.status,
            );
            let _ = app.emit("playback:state", payload);
        }
    }

    let _ = app.emit(
        "library:updated",
        ScanSummary {
            total_files: edited_track_ids.len(),
            added: 0,
            updated: edited_track_ids.len(),
            unchanged: 0,
            relinked: 0,
            marked_missing: 0,
            errors: 0,
        },
    );
}

#[tauri::command]
fn cmd_update_track_metadata(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: i64,
    update: TrackMetadataUpdate,
) -> Result<MetadataUpdateResult, String> {
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        if let Some(track) = get_track_by_id(&conn, track_id).map_err(|e| e.to_string())? {
            if track.source_kind != "local" {
                return Err("Metadata editing is disabled for Google Drive tracks.".to_string());
            }
        }
    }
    let audio_snap = state.audio.state();
    let is_active_loaded = audio_snap.status != PlaybackStatus::Stopped
        && state
            .current_track
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|t| t.id == track_id))
            .unwrap_or(false);

    if is_active_loaded {
        let path = {
            let mut conn = state.db.lock().map_err(|e| e.to_string())?;
            apply_track_metadata_db_only(&mut conn, track_id, &state.cover_dir, &update)
                .map_err(|e| e.to_string())?
        };
        if let Ok(mut pending) = state.pending_tag_writes.lock() {
            pending.retain(|p| p.track_id != track_id);
            pending.push(PendingTagWrite {
                track_id,
                path,
                kind: PendingTagWriteKind::Track(update),
            });
        }
        reload_updated_tracks_in_player(&app, &state, &[track_id], false, None);
        return Ok(MetadataUpdateResult { deferred: true });
    }

    if let Ok(conn) = state.db.lock() {
        if let Ok(Some(t)) = get_track_by_id(&conn, track_id) {
            mark_watch_ignored(&state.ignored_watch_paths, Path::new(&t.path));
        }
    }
    {
        let mut conn = state.db.lock().map_err(|e| e.to_string())?;
        update_track_metadata_and_sync(&mut conn, track_id, &state.cover_dir, &update)
            .map_err(|e| e.to_string())?;
    }

    reload_updated_tracks_in_player(&app, &state, &[track_id], false, None);
    Ok(MetadataUpdateResult { deferred: false })
}

#[tauri::command]
fn cmd_update_album_metadata(
    app: AppHandle,
    state: State<'_, AppState>,
    album_id: i64,
    update: AlbumMetadataUpdate,
) -> Result<MetadataUpdateResult, String> {
    let tracks_info: Vec<(i64, String)> = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let detail = get_album_detail(&conn, album_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "album not found".to_string())?;
        let local_tracks: Vec<(i64, String)> = detail
            .tracks
            .into_iter()
            .filter(|t| t.source_kind == "local")
            .map(|t| (t.id, t.path))
            .collect();
        if local_tracks.is_empty() {
            return Err("Metadata editing is disabled for Google Drive albums.".to_string());
        }
        local_tracks
    };
    let track_ids: Vec<i64> = tracks_info.iter().map(|(id, _)| *id).collect();

    let audio_snap = state.audio.state();
    let active_track_id = if audio_snap.status != PlaybackStatus::Stopped {
        state
            .current_track
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|t| t.id))
            .filter(|id| track_ids.contains(id))
    } else {
        None
    };

    for (_, raw_path) in &tracks_info {
        mark_watch_ignored(&state.ignored_watch_paths, Path::new(raw_path));
    }

    if let Some(locked_id) = active_track_id {
        let deferred_paths = {
            let mut conn = state.db.lock().map_err(|e| e.to_string())?;
            apply_album_metadata_with_deferral(
                &mut conn,
                album_id,
                &state.cover_dir,
                &update,
                Some(locked_id),
            )
            .map_err(|e| e.to_string())?
        };
        if let Ok(mut pending) = state.pending_tag_writes.lock() {
            for (tid, path) in &deferred_paths {
                pending.retain(|p| p.track_id != *tid);
                pending.push(PendingTagWrite {
                    track_id: *tid,
                    path: path.clone(),
                    kind: PendingTagWriteKind::Album(update.clone()),
                });
            }
        }
        reload_updated_tracks_in_player(&app, &state, &track_ids, false, None);
        return Ok(MetadataUpdateResult {
            deferred: !deferred_paths.is_empty(),
        });
    }

    {
        let mut conn = state.db.lock().map_err(|e| e.to_string())?;
        update_album_metadata_and_sync(&mut conn, album_id, &state.cover_dir, &update)
            .map_err(|e| e.to_string())?;
    }

    reload_updated_tracks_in_player(&app, &state, &track_ids, false, None);
    Ok(MetadataUpdateResult { deferred: false })
}

#[derive(Deserialize)]
struct MbRecordingSearchResponse {
    #[serde(default)]
    recordings: Vec<MbRecordingItem>,
}

#[derive(Deserialize)]
struct MbRecordingItem {
    id: String,
    #[serde(default)]
    score: i32,
    title: String,
    #[serde(rename = "artist-credit", default)]
    artist_credit: Vec<MbArtistCredit>,
    #[serde(default)]
    releases: Vec<MbReleaseItem>,
}

#[derive(Deserialize)]
struct MbArtistCredit {
    #[serde(default)]
    name: String,
    #[serde(default)]
    joinphrase: String,
}

#[derive(Deserialize)]
struct MbReleaseItem {
    id: String,
    title: String,
    date: Option<String>,
    status: Option<String>,
    #[serde(rename = "release-group")]
    release_group: Option<MbReleaseGroup>,
    #[serde(default)]
    media: Vec<MbMediaItem>,
}

#[derive(Deserialize)]
struct MbReleaseGroup {
    id: String,
    #[serde(rename = "primary-type")]
    primary_type: Option<String>,
}

#[derive(Deserialize)]
struct MbMediaItem {
    #[serde(default)]
    track: Vec<MbTrackItem>,
}

#[derive(Deserialize)]
struct MbTrackItem {
    number: Option<String>,
    position: Option<u32>,
}

fn sanitize_mb_lucene(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(
            ch,
            '+' | '-' | '&' | '|' | '!' | '(' | ')' | '{' | '}' | '[' | ']' | '^' | '"' | '~' | '*' | '?' | ':' | '\\' | '/'
        ) {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_generic_folder_album(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "" | "unknown" | "unknown album" | "music" | "downloads" | "songs" | "audio" | "mp3" | "flac" | "tracks" | "new folder"
    )
}

async fn run_mb_recording_query(
    client: &reqwest::Client,
    rate_gate: &tokio::sync::Mutex<Option<Instant>>,
    query: &str,
) -> Result<Vec<MusicBrainzMatch>, String> {
    let resp = {
        let mut last_guard = rate_gate.lock().await;
        if let Some(prev) = *last_guard {
            let min_gap = Duration::from_millis(1150);
            let elapsed = prev.elapsed();
            if elapsed < min_gap {
                tokio::time::sleep(min_gap - elapsed).await;
            }
        }
        let r = client
            .get("https://musicbrainz.org/ws/2/recording")
            .header(reqwest::header::ACCEPT, "application/json")
            .query(&[("query", query), ("fmt", "json"), ("limit", "8")])
            .send()
            .await
            .map_err(|e| format!("MusicBrainz request failed: {e}"))?;
        *last_guard = Some(Instant::now());
        r
    };

    if !resp.status().is_success() {
        return Err(format!("MusicBrainz returned HTTP {}", resp.status()));
    }

    let body: MbRecordingSearchResponse = resp
        .json()
        .await
        .map_err(|e| format!("MusicBrainz parse error: {e}"))?;

    let matches = body
        .recordings
        .into_iter()
        .map(|rec| {
            let mut artist_str = String::new();
            for credit in &rec.artist_credit {
                artist_str.push_str(&credit.name);
                artist_str.push_str(&credit.joinphrase);
            }
            if artist_str.trim().is_empty() {
                artist_str = "Unknown Artist".to_string();
            }

            let chosen_rel = rec
                .releases
                .iter()
                .find(|r| {
                    r.status.as_deref() == Some("Official")
                        && r.date.is_some()
                        && r.release_group
                            .as_ref()
                            .and_then(|rg| rg.primary_type.as_deref())
                            == Some("Album")
                })
                .or_else(|| {
                    rec.releases
                        .iter()
                        .find(|r| r.status.as_deref() == Some("Official") && r.date.is_some())
                })
                .or_else(|| rec.releases.iter().find(|r| r.date.is_some()))
                .or_else(|| rec.releases.first());

            let year = chosen_rel
                .and_then(|r| r.date.as_deref())
                .and_then(|d| d.get(..4))
                .and_then(|y| y.parse::<i32>().ok());
            let track_number = chosen_rel
                .and_then(|r| r.media.first())
                .and_then(|m| m.track.first())
                .and_then(|t| {
                    t.position
                        .or_else(|| t.number.as_deref().and_then(|n| n.parse::<u32>().ok()))
                });

            MusicBrainzMatch {
                recording_mbid: rec.id,
                release_mbid: chosen_rel.map(|r| r.id.clone()),
                release_group_mbid: chosen_rel
                    .and_then(|r| r.release_group.as_ref().map(|rg| rg.id.clone())),
                title: rec.title,
                artist: artist_str.trim().to_string(),
                album: chosen_rel
                    .map(|r| r.title.clone())
                    .unwrap_or_else(|| "Unknown Album".to_string()),
                genre: None,
                year,
                track_number,
                score: rec.score,
                direct_cover_url: None,
                source: "MusicBrainz".to_string(),
            }
        })
        .collect();

    Ok(matches)
}

#[derive(Deserialize)]
struct ItunesSearchResponse {
    #[serde(default)]
    results: Vec<ItunesTrackItem>,
}

#[derive(Deserialize)]
struct ItunesTrackItem {
    #[serde(rename = "trackId")]
    track_id: Option<i64>,
    #[serde(rename = "trackName")]
    track_name: Option<String>,
    #[serde(rename = "artistName")]
    artist_name: Option<String>,
    #[serde(rename = "collectionName")]
    collection_name: Option<String>,
    #[serde(rename = "primaryGenreName")]
    primary_genre_name: Option<String>,
    #[serde(rename = "releaseDate")]
    release_date: Option<String>,
    #[serde(rename = "trackNumber")]
    track_number: Option<u32>,
    #[serde(rename = "artworkUrl100")]
    artwork_url_100: Option<String>,
}

async fn run_itunes_fallback_query(
    client: &reqwest::Client,
    term: &str,
) -> Result<Vec<MusicBrainzMatch>, String> {
    let resp = client
        .get("https://itunes.apple.com/search")
        .query(&[("term", term), ("entity", "song"), ("limit", "8")])
        .send()
        .await
        .map_err(|e| format!("iTunes fallback request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("iTunes returned HTTP {}", resp.status()));
    }

    let body: ItunesSearchResponse = resp
        .json()
        .await
        .map_err(|e| format!("iTunes parse error: {e}"))?;

    let matches = body
        .results
        .into_iter()
        .enumerate()
        .filter_map(|(idx, item)| {
            let title = item.track_name?.trim().to_string();
            if title.is_empty() {
                return None;
            }
            let artist = item
                .artist_name
                .unwrap_or_else(|| "Unknown Artist".to_string());
            let album = item
                .collection_name
                .unwrap_or_else(|| "Unknown Album".to_string());
            let year = item
                .release_date
                .as_deref()
                .and_then(|d| d.get(..4))
                .and_then(|y| y.parse::<i32>().ok());
            let direct_cover_url = item
                .artwork_url_100
                .map(|u| u.replace("100x100bb", "600x600bb"));

            Some(MusicBrainzMatch {
                recording_mbid: format!(
                    "itunes-{}",
                    item.track_id.unwrap_or(idx as i64)
                ),
                release_mbid: None,
                release_group_mbid: None,
                title,
                artist,
                album,
                genre: item.primary_genre_name,
                year,
                track_number: item.track_number,
                score: (98 - (idx as i32 * 4)).max(70),
                direct_cover_url,
                source: "iTunes".to_string(),
            })
        })
        .collect();

    Ok(matches)
}

#[derive(Deserialize)]
struct DeezerSearchResponse {
    #[serde(default)]
    data: Vec<DeezerTrackItem>,
}

#[derive(Deserialize)]
struct DeezerTrackItem {
    id: i64,
    title: String,
    artist: DeezerArtist,
    album: DeezerAlbum,
}

#[derive(Deserialize)]
struct DeezerArtist {
    name: String,
}

#[derive(Deserialize)]
struct DeezerAlbum {
    title: String,
    cover_big: Option<String>,
    cover_xl: Option<String>,
}

async fn run_deezer_fallback_query(
    client: &reqwest::Client,
    term: &str,
) -> Result<Vec<MusicBrainzMatch>, String> {
    let resp = client
        .get("https://api.deezer.com/search")
        .query(&[("q", term), ("limit", "8")])
        .send()
        .await
        .map_err(|e| format!("Deezer fallback request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Deezer returned HTTP {}", resp.status()));
    }

    let body: DeezerSearchResponse = resp
        .json()
        .await
        .map_err(|e| format!("Deezer parse error: {e}"))?;

    let matches = body
        .data
        .into_iter()
        .enumerate()
        .map(|(idx, item)| MusicBrainzMatch {
            recording_mbid: format!("deezer-{}", item.id),
            release_mbid: None,
            release_group_mbid: None,
            title: item.title,
            artist: item.artist.name,
            album: item.album.title,
            genre: None,
            year: None,
            track_number: None,
            score: (96 - (idx as i32 * 4)).max(68),
            direct_cover_url: item.album.cover_xl.or(item.album.cover_big),
            source: "Deezer".to_string(),
        })
        .collect();

    Ok(matches)
}

#[tauri::command]
async fn cmd_search_musicbrainz(
    state: State<'_, AppState>,
    title: String,
    artist: String,
    album: String,
) -> Result<Vec<MusicBrainzMatch>, String> {
    let enabled = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        read_bool_setting(&conn, "musicbrainz_enabled", false)
    };
    if !enabled {
        return Err("MusicBrainz lookup is disabled in Settings.".to_string());
    }
    let mb_host = state
        .network_governor
        .authorize_url(None, "https://musicbrainz.org/ws/2/recording", "tag lookup")
        .map_err(|e| e.to_string())?;

    let mut raw_title = title.trim().to_string();
    let mut raw_artist = artist.trim().to_string();
    let raw_album = album.trim();

    if raw_artist.eq_ignore_ascii_case("unknown artist") || raw_artist.eq_ignore_ascii_case("unknown") {
        raw_artist.clear();
    }
    if raw_title.eq_ignore_ascii_case("unknown") || raw_title.eq_ignore_ascii_case("unknown track") {
        raw_title.clear();
    }
    if raw_artist.is_empty() {
        if let Some((left, right)) = raw_title.split_once(" - ") {
            if !left.trim().is_empty() && !right.trim().is_empty() {
                raw_artist = left.trim().to_string();
                raw_title = right.trim().to_string();
            }
        }
    }

    let t_terms = sanitize_mb_lucene(&raw_title);
    let a_terms = sanitize_mb_lucene(&raw_artist);
    let al_terms = if is_generic_folder_album(raw_album) {
        String::new()
    } else {
        sanitize_mb_lucene(raw_album)
    };

    if t_terms.is_empty() && a_terms.is_empty() && al_terms.is_empty() {
        return Err("Enter at least a title, artist, or album to search MusicBrainz.".to_string());
    }

    let client = reqwest::Client::builder()
        .user_agent("tonedeaf/1.0.0 ( https://github.com/somewherefm/tonedeaf; mailto:dev@tonedeaf.app )")
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let combined_free = [t_terms.as_str(), a_terms.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let free_query = if combined_free.is_empty() {
        al_terms.clone()
    } else {
        combined_free
    };

    // Pass 1: Structured MusicBrainz query when artist/album are known.
    let mut mb_error: Option<String> = None;
    if !a_terms.is_empty() || !al_terms.is_empty() {
        let mut clauses = Vec::new();
        if !t_terms.is_empty() {
            clauses.push(format!("recording:({t_terms})"));
        }
        if !a_terms.is_empty() {
            clauses.push(format!("artist:({a_terms})"));
        }
        if !al_terms.is_empty() {
            clauses.push(format!("release:({al_terms})"));
        }
        let structured = clauses.join(" AND ");
        match run_mb_recording_query(&client, &state.mb_rate_gate, &structured).await {
            Ok(hits) => {
                state
                    .network_governor
                    .record_transfer(&mb_host, "tag lookup", 1024);
                if !hits.is_empty() {
                    return Ok(hits);
                }
            }
            Err(e) => mb_error = Some(e),
        }
    }

    // Pass 2: Free-text MusicBrainz query if MusicBrainz wasn't returning 503.
    if mb_error.is_none() {
        match run_mb_recording_query(&client, &state.mb_rate_gate, &free_query).await {
            Ok(hits) => {
                state
                    .network_governor
                    .record_transfer(&mb_host, "tag lookup", 1024);
                if !hits.is_empty() {
                    return Ok(hits);
                }
            }
            Err(e) => mb_error = Some(e),
        }
    }

    // Fallback: When MusicBrainz is overloaded (HTTP 503) or returns zero hits, query iTunes -> Deezer.
    if state
        .network_governor
        .authorize_url(None, "https://itunes.apple.com/search", "tag lookup")
        .is_ok()
    {
        if let Ok(itunes_hits) = run_itunes_fallback_query(&client, &free_query).await {
            state
                .network_governor
                .record_transfer("itunes.apple.com", "tag lookup", 1024);
            if !itunes_hits.is_empty() {
                return Ok(itunes_hits);
            }
        }
    }
    if state
        .network_governor
        .authorize_url(None, "https://api.deezer.com/search", "tag lookup")
        .is_ok()
    {
        if let Ok(deezer_hits) = run_deezer_fallback_query(&client, &free_query).await {
            state
                .network_governor
                .record_transfer("api.deezer.com", "tag lookup", 1024);
            if !deezer_hits.is_empty() {
                return Ok(deezer_hits);
            }
        }
    }

    if let Some(err) = mb_error {
        return Err(err);
    }
    Ok(Vec::new())
}

#[tauri::command]
async fn cmd_fetch_musicbrainz_cover(
    state: State<'_, AppState>,
    release_mbid: Option<String>,
    release_group_mbid: Option<String>,
    direct_cover_url: Option<String>,
) -> Result<Option<FetchedCoverPreview>, String> {
    let cover_dir = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        if !read_bool_setting(&conn, "musicbrainz_enabled", false) {
            return Err("MusicBrainz lookup is disabled in Settings.".to_string());
        }
        state.cover_dir.clone()
    };

    let mut urls = Vec::new();
    if let Some(direct) = direct_cover_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        urls.push(direct.to_string());
    }
    if let Some(mbid) = release_mbid.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        urls.push(format!("https://coverartarchive.org/release/{mbid}/front-500"));
        urls.push(format!("https://coverartarchive.org/release/{mbid}/front"));
    }
    if let Some(rgid) = release_group_mbid.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        urls.push(format!("https://coverartarchive.org/release-group/{rgid}/front-500"));
        urls.push(format!("https://coverartarchive.org/release-group/{rgid}/front"));
    }
    if urls.is_empty() {
        return Ok(None);
    }

    let client = reqwest::Client::builder()
        .user_agent("tonedeaf/1.0.0 (https://github.com/somewherefm/tonedeaf)")
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let mut found_bytes: Option<Vec<u8>> = None;
    for url in urls {
        let Ok(host) = state
            .network_governor
            .authorize_url(None, &url, "cover lookup")
        else {
            continue;
        };
        let Ok(resp) = client.get(&url).send().await else {
            continue;
        };
        if resp.status().is_success() {
            if let Ok(bytes) = resp.bytes().await {
                if !bytes.is_empty() {
                    state
                        .network_governor
                        .record_transfer(&host, "cover lookup", bytes.len() as u64);
                    found_bytes = Some(bytes.to_vec());
                    break;
                }
            }
        }
    }

    let Some(bytes) = found_bytes else {
        return Ok(None);
    };

    let Some(cover_hash) = ensure_cover_cached(&bytes, &cover_dir) else {
        return Ok(None);
    };

    let staging_dir = cover_dir.join("staging");
    let _ = std::fs::create_dir_all(&staging_dir);
    let ext = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "png"
    } else if bytes.starts_with(b"RIFF") {
        "webp"
    } else {
        "jpg"
    };
    let staging_path = staging_dir.join(format!("{cover_hash}.{ext}"));
    std::fs::write(&staging_path, &bytes)
        .map_err(|e| format!("Failed to stage cover image: {e}"))?;

    Ok(Some(FetchedCoverPreview {
        cover_hash,
        image_path: staging_path.to_string_lossy().into_owned(),
    }))
}

const RADIO_USER_AGENT: &str = "tonedeaf/1.3.0 (https://github.com/somewherefm/tonedeaf)";

fn read_plugin_enabled_map(conn: &Connection) -> HashMap<String, bool> {
    get_setting(conn, "plugin_enabled_map")
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<HashMap<String, bool>>(&raw).ok())
        .unwrap_or_default()
}

fn is_plugin_enabled(conn: &Connection, plugin_id: &str) -> bool {
    *read_plugin_enabled_map(conn)
        .get(plugin_id)
        .unwrap_or(&false)
}

fn build_radio_payload(state: &AppState) -> RadioStatePayload {
    let live = state.audio.live_stream_state();
    let rs = state.radio_session.lock().ok();
    match rs {
        Some(g) => RadioStatePayload {
            active: g.active_station.is_some() || live.active,
            stream_state: live.state,
            station: g.active_station.clone(),
            stream_title: live.stream_title,
            error: live.error,
            reconnect_attempt: live.reconnect_attempt,
            resume_snapshot: g.saved_local.clone(),
        },
        None => RadioStatePayload {
            active: live.active,
            stream_state: live.state,
            station: None,
            stream_title: live.stream_title,
            error: live.error,
            reconnect_attempt: live.reconnect_attempt,
            resume_snapshot: None,
        },
    }
}

fn stop_radio_session_inner(app: &AppHandle, state: &AppState) {
    let _ = state.audio.stop();
    if let Ok(mut rs) = state.radio_session.lock() {
        rs.active_station = None;
        rs.last_logged_bytes = 0;
        rs.last_emitted_title = None;
        rs.last_emitted_state = "idle".to_string();
        rs.last_emitted_attempt = 0;
    }
    let _ = state.smtc.set_playback_status(PlaybackStatus::Stopped);
    state.taskbar.set_status(PlaybackStatus::Stopped);
    let _ = app.emit("radio:state", build_radio_payload(state));
}

async fn resolve_radio_browser_mirrors(state: &AppState) -> Vec<String> {
    let mut mirrors = Vec::new();
    // Try resolving all.api.radio-browser.info mirrors via the Radio-Browser servers endpoint,
    // falling back to known public Radio-Browser mirrors.
    if state
        .network_governor
        .authorize_url(
            Some(ONLINE_RADIO_PLUGIN_ID),
            "https://all.api.radio-browser.info/json/servers",
            "radio mirror lookup",
        )
        .is_ok()
    {
        if let Ok(client) = reqwest::Client::builder()
            .user_agent(RADIO_USER_AGENT)
            .timeout(Duration::from_secs(5))
            .build()
        {
            if let Ok(resp) = client
                .get("https://all.api.radio-browser.info/json/servers")
                .send()
                .await
            {
                let bytes = resp.content_length().unwrap_or(512);
                state.network_governor.record_transfer(
                    "all.api.radio-browser.info",
                    "radio mirror lookup",
                    bytes,
                );
                if resp.status().is_success() {
                    if let Ok(list) = resp.json::<Vec<serde_json::Value>>().await {
                        for item in list.into_iter().take(6) {
                            if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                                let clean = name.trim();
                                if !clean.is_empty() {
                                    mirrors.push(format!("https://{clean}"));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    for fallback in [
        "https://de1.api.radio-browser.info",
        "https://nl1.api.radio-browser.info",
        "https://at1.api.radio-browser.info",
    ] {
        let s = fallback.to_string();
        if !mirrors.contains(&s) {
            mirrors.push(s);
        }
    }
    mirrors
}

#[tauri::command]
fn cmd_get_network_settings(state: State<'_, AppState>) -> NetworkSettingsSnapshot {
    state.network_governor.snapshot()
}

#[tauri::command]
fn cmd_set_offline_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<NetworkSettingsSnapshot, String> {
    state.network_governor.set_offline(enabled);
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        set_setting(&conn, "offline_mode", if enabled { "true" } else { "false" })
            .map_err(|e| e.to_string())?;
    }
    if enabled {
        let radio_running = state
            .radio_session
            .lock()
            .map(|r| r.active_station.is_some())
            .unwrap_or(false)
            || state.audio.live_stream_state().active;
        if radio_running {
            stop_radio_session_inner(&app, &state);
        }
    }
    Ok(state.network_governor.snapshot())
}

#[tauri::command]
fn cmd_set_plugin_host_allowlist(
    state: State<'_, AppState>,
    plugin_id: String,
    hosts: Vec<String>,
) -> Result<NetworkSettingsSnapshot, String> {
    state.network_governor.set_plugin_allowlist(&plugin_id, hosts);
    let snap = state.network_governor.snapshot();
    let json = serde_json::to_string(&snap.plugin_allowlists).map_err(|e| e.to_string())?;
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    set_setting(&conn, "plugin_host_allowlists", &json).map_err(|e| e.to_string())?;
    Ok(snap)
}

#[tauri::command]
fn cmd_get_network_log(state: State<'_, AppState>) -> Vec<NetworkLogEntry> {
    state.network_governor.list_log()
}

#[tauri::command]
fn cmd_clear_network_log(state: State<'_, AppState>) {
    state.network_governor.clear_log();
}

fn is_plugin_installed_and_enabled(state: &AppState, plugin_id: &str) -> bool {
    if plugin_id != GOOGLE_DRIVE_PLUGIN_ID {
        let installed = state
            .plugins_registry
            .lock()
            .map(|r| r.iter().any(|p| p.manifest.id == plugin_id))
            .unwrap_or(false);
        if !installed {
            return false;
        }
    }
    state
        .db
        .lock()
        .map(|conn| is_plugin_enabled(&conn, plugin_id))
        .unwrap_or(false)
}

#[tauri::command]
fn cmd_list_plugins(state: State<'_, AppState>) -> Result<Vec<PluginDescriptor>, String> {
    let reg = state.plugins_registry.lock().map_err(|e| e.to_string())?;
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let map = read_plugin_enabled_map(&conn);
    Ok(list_all_plugins(&reg, &map))
}

#[tauri::command]
fn cmd_set_plugin_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    plugin_id: String,
    enabled: bool,
) -> Result<Vec<PluginDescriptor>, String> {
    let mut map = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        read_plugin_enabled_map(&conn)
    };
    map.insert(plugin_id.clone(), enabled);
    let json = serde_json::to_string(&map).map_err(|e| e.to_string())?;
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        set_setting(&conn, "plugin_enabled_map", &json).map_err(|e| e.to_string())?;
    }
    if plugin_id == ONLINE_RADIO_PLUGIN_ID && !enabled {
        let radio_running = state
            .radio_session
            .lock()
            .map(|r| r.active_station.is_some())
            .unwrap_or(false)
            || state.audio.live_stream_state().active;
        if radio_running {
            stop_radio_session_inner(&app, &state);
        }
    }
    let reg = state.plugins_registry.lock().map_err(|e| e.to_string())?;
    Ok(list_all_plugins(&reg, &map))
}

fn build_gdrive_status(state: &AppState) -> Result<GdriveStatus, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let enabled = is_plugin_enabled(&conn, GOOGLE_DRIVE_PLUGIN_ID);
    let client_id = get_setting(&conn, "gdrive_client_id")
        .ok()
        .flatten()
        .unwrap_or_default();
    let cache_limit_bytes = get_setting(&conn, "gdrive_cache_limit_bytes")
        .ok()
        .flatten()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(DEFAULT_CLOUD_CACHE_LIMIT_BYTES);
    let (cache_bytes_used, cache_pinned_bytes) =
        get_cloud_cache_stats(&conn).unwrap_or((0, 0));
    drop(conn);

    let store = KeyringTokenStore;
    let tokens = store.load_tokens().ok().flatten();
    let has_client_secret = store
        .load_client_secret()
        .ok()
        .flatten()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    Ok(GdriveStatus {
        enabled,
        client_id_configured: !client_id.trim().is_empty(),
        client_id,
        has_client_secret,
        connected: tokens.is_some(),
        session_expired: state.gdrive_session_expired.load(Ordering::Acquire),
        account_email: tokens.and_then(|t| t.account_email),
        cache_bytes_used,
        cache_pinned_bytes,
        cache_limit_bytes,
    })
}

#[tauri::command]
fn cmd_gdrive_get_status(state: State<'_, AppState>) -> Result<GdriveStatus, String> {
    build_gdrive_status(&state)
}

#[tauri::command]
fn cmd_gdrive_save_credentials(
    state: State<'_, AppState>,
    client_id: String,
    client_secret: Option<String>,
    clear_secret: Option<bool>,
) -> Result<GdriveStatus, String> {
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        set_setting(&conn, "gdrive_client_id", client_id.trim()).map_err(|e| e.to_string())?;
    }
    let store = KeyringTokenStore;
    if clear_secret.unwrap_or(false) {
        store.delete_client_secret().map_err(|e| e.to_string())?;
    } else if let Some(secret) = client_secret {
        let trimmed = secret.trim();
        if !trimmed.is_empty() {
            store
                .save_client_secret(trimmed)
                .map_err(|e| e.to_string())?;
        }
    }
    build_gdrive_status(&state)
}

#[tauri::command]
async fn cmd_gdrive_connect(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<GdriveStatus, String> {
    let client_id = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        if !is_plugin_enabled(&conn, GOOGLE_DRIVE_PLUGIN_ID) {
            return Err("Google Drive plugin is disabled in Settings -> Plugins.".to_string());
        }
        get_setting(&conn, "gdrive_client_id")
            .ok()
            .flatten()
            .unwrap_or_default()
    };

    let governor = Arc::clone(&state.network_governor);
    let session_expired = Arc::clone(&state.gdrive_session_expired);

    tokio::task::spawn_blocking(move || {
        let store = KeyringTokenStore;
        let client_secret = store.load_client_secret().map_err(|e| e.to_string())?;
        connect_with_loopback(
            &client_id,
            client_secret.as_deref(),
            |url| {
                open::that(url).map_err(|e| {
                    tonedeaf_core::traits::CoreError::Storage(format!(
                        "failed to open browser: {e}"
                    ))
                })
            },
            GDRIVE_TOKEN_ENDPOINT,
            GDRIVE_API_BASE,
            &governor,
            &store,
        )
        .map_err(|e| e.to_string())?;
        session_expired.store(false, Ordering::Release);
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| e.to_string())??;

    let status = build_gdrive_status(&state)?;
    if let Ok(mut guard) = state.gdrive_cached_token.lock() {
        *guard = None;
    }
    let _ = app.emit("gdrive:auth-changed", &status);
    Ok(status)
}

#[tauri::command]
async fn cmd_gdrive_disconnect(
    app: AppHandle,
    state: State<'_, AppState>,
    remove_folders: bool,
) -> Result<GdriveStatus, String> {
    let governor = Arc::clone(&state.network_governor);
    tokio::task::spawn_blocking(move || {
        let store = KeyringTokenStore;
        disconnect_account(GDRIVE_REVOKE_ENDPOINT, &governor, &store).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    state.gdrive_session_expired.store(false, Ordering::Release);
    if let Ok(mut guard) = state.gdrive_cached_token.lock() {
        *guard = None;
    }
    if remove_folders {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let _ = remove_all_gdrive_folders(&conn).map_err(|e| e.to_string())?;
    }

    let status = build_gdrive_status(&state)?;
    if let Ok(mut guard) = state.gdrive_cached_token.lock() {
        *guard = None;
    }
    let _ = app.emit("gdrive:auth-changed", &status);
    Ok(status)
}

#[tauri::command]
async fn cmd_gdrive_list_folders(
    app: AppHandle,
    state: State<'_, AppState>,
    parent_id: Option<String>,
) -> Result<Vec<GdriveFolderItem>, String> {
    let client_id = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        if !is_plugin_enabled(&conn, GOOGLE_DRIVE_PLUGIN_ID) {
            return Err("Google Drive plugin is disabled in Settings -> Plugins.".to_string());
        }
        get_setting(&conn, "gdrive_client_id")
            .ok()
            .flatten()
            .unwrap_or_default()
    };

    let parent = parent_id.unwrap_or_else(|| "root".to_string());
    let governor = Arc::clone(&state.network_governor);
    let refresh_lock = Arc::clone(&state.gdrive_refresh_lock);
    let session_expired = Arc::clone(&state.gdrive_session_expired);

    let res = tokio::task::spawn_blocking(move || {
        let store = KeyringTokenStore;
        let client_secret = store.load_client_secret().map_err(|e| e.to_string())?;
        let access_token = get_valid_access_token(
            &client_id,
            client_secret.as_deref(),
            GDRIVE_TOKEN_ENDPOINT,
            &refresh_lock,
            &governor,
            &store,
        )
        .map_err(|e| e.to_string())?;
        list_drive_folders(&access_token, &parent, GDRIVE_API_BASE, &governor)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?;

    if let Err(ref err_msg) = res {
        if err_msg.contains(GDRIVE_SESSION_EXPIRED_PREFIX) {
            session_expired.store(true, Ordering::Release);
            if let Ok(status) = build_gdrive_status(&state) {
                let _ = app.emit("gdrive:auth-changed", &status);
            }
        }
    }

    res
}

#[tauri::command]
fn cmd_gdrive_add_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    remote_id: String,
    display_name: String,
) -> Result<MusicFolder, String> {
    let folder = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        if !is_plugin_enabled(&conn, GOOGLE_DRIVE_PLUGIN_ID) {
            return Err("Google Drive plugin is disabled in Settings -> Plugins.".to_string());
        }
        add_gdrive_folder(&conn, &remote_id, &display_name).map_err(|e| e.to_string())?
    };
    let _ = spawn_gdrive_sync(&app, &state, true);
    Ok(folder)
}

fn spawn_gdrive_sync(app: &AppHandle, state: &AppState, force_full: bool) -> bool {
    let (enabled, client_id) = match state.db.lock() {
        Ok(conn) => (
            is_plugin_enabled(&conn, GOOGLE_DRIVE_PLUGIN_ID),
            get_setting(&conn, "gdrive_client_id")
                .ok()
                .flatten()
                .unwrap_or_default(),
        ),
        Err(_) => return false,
    };
    if !enabled || client_id.trim().is_empty() || state.network_governor.is_offline() {
        return false;
    }
    let store = KeyringTokenStore;
    if store.load_tokens().ok().flatten().is_none() {
        return false;
    }
    if state
        .gdrive_syncing
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return false;
    }

    let handle = app.clone();
    let db_path = state.db_path.clone();
    let cover_dir = state.cover_dir.clone();
    let governor = Arc::clone(&state.network_governor);
    let refresh_lock = Arc::clone(&state.gdrive_refresh_lock);
    let session_expired = Arc::clone(&state.gdrive_session_expired);
    let syncing_flag = Arc::clone(&state.gdrive_syncing);

    std::thread::Builder::new()
        .name("tonedeaf-gdrive-sync".into())
        .spawn(move || {
            let _ = handle.emit("gdrive:sync-state", true);
            let result: Result<ScanSummary, String> = (|| {
                let store = KeyringTokenStore;
                let client_secret = store.load_client_secret().map_err(|e| e.to_string())?;
                let access_token = get_valid_access_token(
                    &client_id,
                    client_secret.as_deref(),
                    GDRIVE_TOKEN_ENDPOINT,
                    &refresh_lock,
                    &governor,
                    &store,
                )
                .map_err(|e| e.to_string())?;
                let mut conn = open_database(&db_path).map_err(|e| e.to_string())?;
                sync_gdrive_libraries(
                    &mut conn,
                    &access_token,
                    GDRIVE_API_BASE,
                    &cover_dir,
                    Arc::clone(&governor),
                    force_full,
                    |progress| {
                        let _ = handle.emit("library:scan_progress", progress);
                    },
                )
                .map_err(|e| e.to_string())
            })();

            syncing_flag.store(false, Ordering::SeqCst);
            let _ = handle.emit("gdrive:sync-state", false);
            match result {
                Ok(summary) => {
                    let _ = handle.emit("library:updated", summary);
                }
                Err(err) => {
                    if err.contains(GDRIVE_SESSION_EXPIRED_PREFIX) {
                        session_expired.store(true, Ordering::Release);
                    }
                    let _ = handle.emit("library:scan_error", err);
                }
            }
        })
        .ok();

    true
}

#[tauri::command]
fn cmd_gdrive_sync_now(
    app: AppHandle,
    state: State<'_, AppState>,
    force_full: Option<bool>,
) -> Result<bool, String> {
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        if !is_plugin_enabled(&conn, GOOGLE_DRIVE_PLUGIN_ID) {
            return Err("Google Drive plugin is disabled in Settings -> Plugins.".to_string());
        }
    }
    if state.network_governor.is_offline() {
        return Err("Offline Mode is enabled. Disable Offline Mode to sync Google Drive.".to_string());
    }
    Ok(spawn_gdrive_sync(&app, &state, force_full.unwrap_or(false)))
}

#[derive(Debug, Clone, Serialize)]
struct GdrivePinProgressPayload {
    active: bool,
    completed: usize,
    total: usize,
    label: String,
    album_id: Option<i64>,
    track_id: Option<i64>,
}

fn remove_cache_files(cache_dir: &Path, paths: Vec<String>) {
    for path in paths {
        let _ = std::fs::remove_file(&path);
        let p = Path::new(&path);
        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            let _ = std::fs::remove_file(cache_dir.join(format!("{stem}.part")));
            let _ = std::fs::remove_file(cache_dir.join(format!("{stem}.map")));
        }
    }
}

fn active_playing_remote_id(state: &AppState) -> Option<String> {
    state
        .current_track
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|t| t.remote_id.clone()))
}

fn validate_track_playable(state: &AppState, track: &LibraryTrack) -> Result<(), String> {
    if track.source_kind != "gdrive" && !track.path.starts_with("gdrive://") {
        return Ok(());
    }
    let remote_id = track
        .remote_id
        .as_deref()
        .or_else(|| track.path.strip_prefix("gdrive://"))
        .unwrap_or("");
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    if !is_plugin_enabled(&conn, GOOGLE_DRIVE_PLUGIN_ID) {
        return Err("Google Drive plugin is disabled. Enable it in Settings -> Plugins.".into());
    }
    if state.network_governor.is_offline() {
        let cached_ok = get_cloud_cache_entry(&conn, remote_id)
            .ok()
            .flatten()
            .is_some_and(|e| e.is_complete && Path::new(&e.local_path).exists());
        if !cached_ok {
            return Err(
                "Offline Mode is enabled and this Google Drive track is not downloaded for offline playback."
                    .into(),
            );
        }
    }
    Ok(())
}

#[tauri::command]
fn cmd_gdrive_set_cache_limit(
    app: AppHandle,
    state: State<'_, AppState>,
    limit_bytes: u64,
) -> Result<GdriveStatus, String> {
    let evicted = {
        let active_remote = active_playing_remote_id(&state);
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        set_setting(&conn, "gdrive_cache_limit_bytes", &limit_bytes.to_string())
            .map_err(|e| e.to_string())?;
        if limit_bytes > 0 {
            let keep: Vec<&str> = active_remote.as_deref().into_iter().collect();
            evict_cloud_cache_lru(&conn, limit_bytes, &keep).map_err(|e| e.to_string())?
        } else {
            Vec::new()
        }
    };
    if !evicted.is_empty() {
        remove_cache_files(&state.cloud_cache_dir, evicted);
        let _ = app.emit("gdrive:cache-updated", ());
        let _ = app.emit("library:updated", ());
    }
    build_gdrive_status(&state)
}

#[tauri::command]
async fn cmd_gdrive_pin_track(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: i64,
    pinned: bool,
) -> Result<GdriveStatus, String> {
    let (remote_id, title, album_id) = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let track = get_track_by_id(&conn, track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Track not found".to_string())?;
        if track.source_kind != "gdrive" {
            return Err("Only Google Drive tracks can be pinned for offline playback.".into());
        }
        let remote_id = track
            .remote_id
            .ok_or_else(|| "Track is missing Google Drive file ID.".to_string())?;
        if pinned && !is_plugin_enabled(&conn, GOOGLE_DRIVE_PLUGIN_ID) {
            return Err("Google Drive plugin is disabled in Settings -> Plugins.".into());
        }
        (remote_id, track.title, track.album_id)
    };

    if pinned {
        let _ = app.emit(
            "gdrive:pin-progress",
            GdrivePinProgressPayload {
                active: true,
                completed: 0,
                total: 1,
                label: title,
                album_id: Some(album_id),
                track_id: Some(track_id),
            },
        );
        let resolver = Arc::clone(&state.cloud_resolver);
        let uri = format!("gdrive://{remote_id}");
        let dl_res = tokio::task::spawn_blocking(move || {
            let cancel = Arc::new(AtomicBool::new(false));
            download_cloud_track_complete(&resolver, &uri, cancel)
        })
        .await
        .map_err(|e| e.to_string())?;
        let _ = app.emit(
            "gdrive:pin-progress",
            GdrivePinProgressPayload {
                active: false,
                completed: 1,
                total: 1,
                label: String::new(),
                album_id: Some(album_id),
                track_id: Some(track_id),
            },
        );
        dl_res.map_err(|e| e.to_string())?;
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        set_cloud_cache_pinned(&conn, &remote_id, true).map_err(|e| e.to_string())?;
    } else {
        let active_remote = active_playing_remote_id(&state);
        let evicted = {
            let conn = state.db.lock().map_err(|e| e.to_string())?;
            set_cloud_cache_pinned(&conn, &remote_id, false).map_err(|e| e.to_string())?;
            let limit_bytes = get_setting(&conn, "gdrive_cache_limit_bytes")
                .ok()
                .flatten()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(DEFAULT_CLOUD_CACHE_LIMIT_BYTES);
            if limit_bytes > 0 {
                let keep: Vec<&str> = active_remote.as_deref().into_iter().collect();
                evict_cloud_cache_lru(&conn, limit_bytes, &keep).map_err(|e| e.to_string())?
            } else {
                Vec::new()
            }
        };
        if !evicted.is_empty() {
            remove_cache_files(&state.cloud_cache_dir, evicted);
        }
    }

    let _ = app.emit("gdrive:cache-updated", ());
    let _ = app.emit("library:updated", ());
    build_gdrive_status(&state)
}

#[tauri::command]
async fn cmd_gdrive_pin_album(
    app: AppHandle,
    state: State<'_, AppState>,
    album_id: i64,
    pinned: bool,
) -> Result<GdriveStatus, String> {
    let tracks = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        if pinned && !is_plugin_enabled(&conn, GOOGLE_DRIVE_PLUGIN_ID) {
            return Err("Google Drive plugin is disabled in Settings -> Plugins.".into());
        }
        list_album_gdrive_remote_ids(&conn, album_id).map_err(|e| e.to_string())?
    };

    if tracks.is_empty() {
        return build_gdrive_status(&state);
    }

    if pinned {
        let total = tracks.len();
        let resolver = Arc::clone(&state.cloud_resolver);
        let db = Arc::clone(&state.db);
        let app_bg = app.clone();
        let dl_res = tokio::task::spawn_blocking(move || -> Result<(), String> {
            let cancel = Arc::new(AtomicBool::new(false));
            for (idx, (remote_id, title)) in tracks.into_iter().enumerate() {
                let _ = app_bg.emit(
                    "gdrive:pin-progress",
                    GdrivePinProgressPayload {
                        active: true,
                        completed: idx,
                        total,
                        label: title,
                        album_id: Some(album_id),
                        track_id: None,
                    },
                );
                let uri = format!("gdrive://{remote_id}");
                download_cloud_track_complete(&resolver, &uri, Arc::clone(&cancel))
                    .map_err(|e| e.to_string())?;
                let conn = db.lock().map_err(|e| e.to_string())?;
                set_cloud_cache_pinned(&conn, &remote_id, true).map_err(|e| e.to_string())?;
            }
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())?;
        let _ = app.emit(
            "gdrive:pin-progress",
            GdrivePinProgressPayload {
                active: false,
                completed: total,
                total,
                label: String::new(),
                album_id: Some(album_id),
                track_id: None,
            },
        );
        dl_res?;
    } else {
        let active_remote = active_playing_remote_id(&state);
        let evicted = {
            let conn = state.db.lock().map_err(|e| e.to_string())?;
            for (remote_id, _) in &tracks {
                set_cloud_cache_pinned(&conn, remote_id, false).map_err(|e| e.to_string())?;
            }
            let limit_bytes = get_setting(&conn, "gdrive_cache_limit_bytes")
                .ok()
                .flatten()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(DEFAULT_CLOUD_CACHE_LIMIT_BYTES);
            if limit_bytes > 0 {
                let keep: Vec<&str> = active_remote.as_deref().into_iter().collect();
                evict_cloud_cache_lru(&conn, limit_bytes, &keep).map_err(|e| e.to_string())?
            } else {
                Vec::new()
            }
        };
        if !evicted.is_empty() {
            remove_cache_files(&state.cloud_cache_dir, evicted);
        }
    }

    let _ = app.emit("gdrive:cache-updated", ());
    let _ = app.emit("library:updated", ());
    build_gdrive_status(&state)
}

#[tauri::command]
fn cmd_gdrive_clear_cache(
    app: AppHandle,
    state: State<'_, AppState>,
    include_pinned: bool,
) -> Result<GdriveStatus, String> {
    let active_remote = active_playing_remote_id(&state);
    let removed = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let keep: Vec<&str> = active_remote.as_deref().into_iter().collect();
        clear_cloud_cache_entries(&conn, include_pinned, &keep).map_err(|e| e.to_string())?
    };
    remove_cache_files(&state.cloud_cache_dir, removed);
    let _ = app.emit("gdrive:cache-updated", ());
    let _ = app.emit("library:updated", ());
    build_gdrive_status(&state)
}

#[tauri::command]
async fn cmd_radio_search(
    state: State<'_, AppState>,
    query: Option<String>,
    tag: Option<String>,
    country: Option<String>,
    mode: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<RadioStation>, String> {
    if !is_plugin_installed_and_enabled(&state, ONLINE_RADIO_PLUGIN_ID) {
        return Err("Online Radio plugin is not installed or is disabled. Install it from Settings -> Marketplace.".to_string());
    }

    let mirrors = resolve_radio_browser_mirrors(&state).await;
    let client = reqwest::Client::builder()
        .user_agent(RADIO_USER_AGENT)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let q_str = query.unwrap_or_default().trim().to_string();
    let tag_str = tag.unwrap_or_default().trim().to_string();
    let country_str = country.unwrap_or_default().trim().to_string();
    let limit_str = limit.unwrap_or(60).clamp(1, 100).to_string();
    let mode_str = mode.unwrap_or_else(|| "topvote".to_string());

    let has_filter = !q_str.is_empty() || !tag_str.is_empty() || !country_str.is_empty();
    let endpoint_path = if has_filter {
        "/json/stations/search"
    } else if mode_str == "topclick" {
        "/json/stations/topclick"
    } else {
        "/json/stations/topvote"
    };

    let mut last_err = "No Radio-Browser mirrors reachable".to_string();
    for base in mirrors {
        let url = format!("{base}{endpoint_path}");
        let host = match state.network_governor.authorize_url(
            Some(ONLINE_RADIO_PLUGIN_ID),
            &url,
            "radio search",
        ) {
            Ok(h) => h,
            Err(e) => return Err(e.to_string()),
        };

        let mut req = client.get(&url).query(&[
            ("hidebroken", "true"),
            ("lastcheckok", "1"),
            ("limit", limit_str.as_str()),
        ]);
        if has_filter {
            req = req.query(&[("order", "votes"), ("reverse", "true")]);
            if !q_str.is_empty() {
                req = req.query(&[("name", q_str.as_str())]);
            }
            if !tag_str.is_empty() {
                req = req.query(&[("tag", tag_str.as_str())]);
            }
            if !country_str.is_empty() {
                req = req.query(&[("country", country_str.as_str())]);
            }
        }

        match req.send().await {
            Ok(resp) if resp.status().is_success() => {
                let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
                state
                    .network_governor
                    .record_transfer(&host, "radio search", bytes.len() as u64);
                let stations: Vec<RadioStation> =
                    serde_json::from_slice::<Vec<RadioStation>>(&bytes)
                        .map_err(|e| e.to_string())?
                        .into_iter()
                        .filter(|s| {
                            let u = s.url_resolved.to_ascii_lowercase();
                            let c = s.codec.to_ascii_lowercase();
                            !u.contains(".m3u8") && !c.contains("hls")
                        })
                        .collect();
                return Ok(stations);
            }
            Ok(resp) => {
                last_err = format!("Radio-Browser returned HTTP {}", resp.status());
            }
            Err(e) => {
                last_err = format!("Radio-Browser error: {e}");
            }
        }
    }

    Err(last_err)
}

#[derive(Deserialize)]
struct RadioClickUrlResponse {
    ok: Option<bool>,
    url: Option<String>,
}

#[tauri::command]
async fn cmd_radio_play_station(
    app: AppHandle,
    state: State<'_, AppState>,
    station: RadioStation,
) -> Result<RadioStatePayload, String> {
    if !is_plugin_installed_and_enabled(&state, ONLINE_RADIO_PLUGIN_ID) {
        return Err("Online Radio plugin is not installed or is disabled. Install it from Settings -> Marketplace.".to_string());
    }
    if state.network_governor.is_offline() {
        return Err("Offline Mode is enabled in Settings -> Network.".to_string());
    }

    // Re-resolve stream URL at play time via /json/url/{stationuuid} (also registers click).
    let mirrors = resolve_radio_browser_mirrors(&state).await;
    let client = reqwest::Client::builder()
        .user_agent(RADIO_USER_AGENT)
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;

    let mut resolved_url: Option<String> = None;
    let mut explicitly_unavailable = false;
    for base in mirrors {
        let click_url = format!("{base}/json/url/{}", station.stationuuid);
        let Ok(host) = state.network_governor.authorize_url(
            Some(ONLINE_RADIO_PLUGIN_ID),
            &click_url,
            "radio stream resolve",
        ) else {
            return Err("Offline Mode or host allowlist blocked station lookup.".to_string());
        };
        if let Ok(resp) = client.get(&click_url).send().await {
            let approx = resp.content_length().unwrap_or(256);
            state
                .network_governor
                .record_transfer(&host, "radio stream resolve", approx);
            if resp.status().as_u16() == 404 {
                explicitly_unavailable = true;
                break;
            }
            if resp.status().is_success() {
                if let Ok(body) = resp.json::<RadioClickUrlResponse>().await {
                    if body.ok == Some(false) {
                        explicitly_unavailable = true;
                        break;
                    }
                    if let Some(u) = body.url.filter(|s| !s.trim().is_empty()) {
                        resolved_url = Some(u);
                        break;
                    }
                }
            }
        }
    }

    let final_url = match resolved_url {
        Some(u) => u,
        None if explicitly_unavailable => {
            if let Ok(conn) = state.db.lock() {
                let _ = mark_radio_favourite_unavailable(&conn, &station.stationuuid, true);
            }
            return Err("Station is no longer available on Radio-Browser.".to_string());
        }
        None => {
            if station.url_resolved.trim().is_empty() {
                if let Ok(conn) = state.db.lock() {
                    let _ = mark_radio_favourite_unavailable(&conn, &station.stationuuid, true);
                }
                return Err("Station stream URL could not be resolved.".to_string());
            }
            station.url_resolved.clone()
        }
    };

    let stream_host = state
        .network_governor
        .authorize_url(Some(ONLINE_RADIO_PLUGIN_ID), &final_url, "radio stream")
        .map_err(|e| e.to_string())?;

    // Save local playback resume snapshot if a local track is loaded and not already in radio mode
    let already_in_radio = state
        .radio_session
        .lock()
        .map(|r| r.active_station.is_some())
        .unwrap_or(false);
    if !already_in_radio {
        let local_snap = state.audio.state();
        let current = state
            .current_track
            .lock()
            .ok()
            .and_then(|g| g.clone());
        if let Some(track) = current {
            let pos = if local_snap.status == PlaybackStatus::Stopped {
                state.restored_position_ms.load(Ordering::Acquire)
            } else {
                local_snap.position_ms
            };
            if let Ok(conn) = state.db.lock() {
                let _ = save_playback_position(&conn, pos);
            }
            if let Ok(mut rs) = state.radio_session.lock() {
                rs.saved_local = Some(LocalResumeSnapshot {
                    track_id: track.id,
                    title: track.title,
                    artist: track.artist,
                    album: track.album,
                    position_ms: pos,
                });
            }
        }
    }

    // Re-check after awaited HTTP calls in case the user disabled/uninstalled the plugin in flight.
    if !is_plugin_installed_and_enabled(&state, ONLINE_RADIO_PLUGIN_ID) {
        return Err("Online Radio plugin was disabled.".to_string());
    }

    state.explicit_stop.store(true, Ordering::Release);
    state
        .audio
        .play_live_stream(&final_url, RADIO_USER_AGENT)
        .map_err(|e| e.to_string())?;
    state.network_governor.record_transfer(&stream_host, "radio stream", 0);

    if let Ok(conn) = state.db.lock() {
        let _ = mark_radio_favourite_unavailable(&conn, &station.stationuuid, false);
        let _ = record_radio_history(
            &conn,
            &station.stationuuid,
            &station.name,
            &station.country,
            &station.tags,
            None,
        );
    }

    if let Ok(mut rs) = state.radio_session.lock() {
        rs.active_station = Some(station.clone());
        rs.last_logged_bytes = 0;
        rs.last_emitted_title = None;
        rs.last_emitted_state = "connecting".to_string();
        rs.last_emitted_attempt = 0;
    }

    let _ = state.smtc.update_metadata(&MediaMetadataSnapshot {
        title: station.name.clone(),
        artist: "Live Radio".to_string(),
        album: if station.country.is_empty() {
            "Radio-Browser.info".to_string()
        } else {
            station.country.clone()
        },
        duration_ms: 0,
        cover_uri: None,
    });
    let _ = state.smtc.set_playback_status(PlaybackStatus::Playing);
    state.taskbar.set_status(PlaybackStatus::Playing);

    let payload = build_radio_payload(&state);
    let _ = app.emit("radio:state", payload.clone());
    Ok(payload)
}

#[tauri::command]
fn cmd_radio_stop(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RadioStatePayload, String> {
    stop_radio_session_inner(&app, &state);
    Ok(build_radio_payload(&state))
}

#[tauri::command]
fn cmd_radio_dismiss_resume(state: State<'_, AppState>) {
    if let Ok(mut rs) = state.radio_session.lock() {
        rs.saved_local = None;
    }
}

#[tauri::command]
fn cmd_radio_get_state(state: State<'_, AppState>) -> RadioStatePayload {
    build_radio_payload(&state)
}

#[tauri::command]
fn cmd_radio_list_favourites(state: State<'_, AppState>) -> Result<Vec<RadioFavourite>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    list_radio_favourites(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_radio_toggle_favourite(
    state: State<'_, AppState>,
    station: RadioStation,
) -> Result<bool, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let existing = list_radio_favourites(&conn)
        .map_err(|e| e.to_string())?
        .into_iter()
        .any(|f| f.stationuuid == station.stationuuid);
    if existing {
        remove_radio_favourite(&conn, &station.stationuuid).map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        upsert_radio_favourite(
            &conn,
            &RadioFavourite {
                stationuuid: station.stationuuid,
                name: station.name,
                country: station.country,
                tags: station.tags,
                favicon: station.favicon,
                last_url: station.url_resolved,
                bitrate: station.bitrate,
                codec: station.codec,
                unavailable: false,
                added_at: 0,
            },
        )
        .map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[tauri::command]
fn cmd_radio_list_history(state: State<'_, AppState>) -> Result<Vec<RadioHistoryEntry>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    list_radio_history(&conn, 100).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_radio_clear_history(state: State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    clear_radio_history(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_stage_cover_preview(
    state: State<'_, AppState>,
    file_path: String,
) -> Result<Option<FetchedCoverPreview>, String> {
    let bytes = std::fs::read(&file_path)
        .map_err(|e| format!("Failed to read cover image '{file_path}': {e}"))?;
    let Some(cover_hash) = ensure_cover_cached(&bytes, &state.cover_dir) else {
        return Ok(None);
    };
    Ok(Some(FetchedCoverPreview {
        cover_hash,
        image_path: file_path,
    }))
}

#[tauri::command]
fn cmd_player_get_state(state: State<'_, AppState>) -> PlaybackStatePayload {
    build_playback_payload(
        state.audio.as_ref(),
        &state.current_track,
        &state.restored_position_ms,
    )
}

#[tauri::command]
fn cmd_player_play_track(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: i64,
) -> Result<PlaybackStatePayload, String> {
    let track = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        get_track_by_id(&conn, track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "track not found".to_string())?
    };
    validate_track_playable(&state, &track)?;

    if let Ok(mut rs) = state.radio_session.lock() {
        let was_active = rs.active_station.is_some() || rs.saved_local.is_some();
        rs.active_station = None;
        rs.saved_local = None;
        if was_active {
            drop(rs);
            let _ = app.emit("radio:state", build_radio_payload(&state));
        }
    }

    {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.set_queue(vec![track.clone()], 0, Some("Single".into()), None);
    }
    persist_queue(&state.db, &state.queue);
    emit_queue(&app, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);

    let res = start_track_playback(
        &app,
        state.audio.as_ref(),
        state.smtc.as_ref(),
        state.taskbar.as_ref(),
        &state.cover_dir,
        &state.current_track,
        &state.replaygain_mode,
        &state.restored_position_ms,
        &state.explicit_stop,
        &state.last_recorded_track_id,
        track,
        None,
    );
    flush_pending_tag_writes_inner(
        &state.db,
        &state.pending_tag_writes,
        &state.ignored_watch_paths,
        state.audio.as_ref(),
        false,
    );
    maybe_extend_auto_mix_inner(
        &app,
        &state.db,
        &state.queue,
        state.audio.as_ref(),
        &state.replaygain_mode,
        &state.auto_mix_enabled,
    );
    res
}

#[tauri::command]
fn cmd_player_play_tracks(
    app: AppHandle,
    state: State<'_, AppState>,
    track_ids: Vec<i64>,
    start_index: usize,
    source: Option<String>,
    force_shuffle: Option<bool>,
) -> Result<PlaybackStatePayload, String> {
    let tracks = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        get_tracks_by_ids(&conn, &track_ids).map_err(|e| e.to_string())?
    };
    if tracks.is_empty() {
        return Err("no playable tracks provided".into());
    }
    if !force_shuffle.unwrap_or(false) {
        if let Some(target) = tracks.get(start_index.min(tracks.len() - 1)) {
            validate_track_playable(&state, target)?;
        }
    }

    if let Ok(mut rs) = state.radio_session.lock() {
        let was_active = rs.active_station.is_some() || rs.saved_local.is_some();
        rs.active_station = None;
        rs.saved_local = None;
        if was_active {
            drop(rs);
            let _ = app.emit("radio:state", build_radio_payload(&state));
        }
    }

    let first = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.set_queue(tracks, start_index, source, force_shuffle)
            .ok_or_else(|| "empty queue".to_string())?
    };
    validate_track_playable(&state, &first)?;
    persist_queue(&state.db, &state.queue);
    emit_queue(&app, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);

    let res = start_track_playback(
        &app,
        state.audio.as_ref(),
        state.smtc.as_ref(),
        state.taskbar.as_ref(),
        &state.cover_dir,
        &state.current_track,
        &state.replaygain_mode,
        &state.restored_position_ms,
        &state.explicit_stop,
        &state.last_recorded_track_id,
        first,
        None,
    );
    flush_pending_tag_writes_inner(
        &state.db,
        &state.pending_tag_writes,
        &state.ignored_watch_paths,
        state.audio.as_ref(),
        false,
    );
    maybe_extend_auto_mix_inner(
        &app,
        &state.db,
        &state.queue,
        state.audio.as_ref(),
        &state.replaygain_mode,
        &state.auto_mix_enabled,
    );
    res
}

#[tauri::command]
fn cmd_player_next(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackStatePayload, String> {
    do_next(&app, &state)
}

#[tauri::command]
fn cmd_player_prev(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackStatePayload, String> {
    do_prev(&app, &state)
}

#[tauri::command]
fn cmd_player_pause(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackStatePayload, String> {
    do_pause(&app, &state)
}

#[tauri::command]
fn cmd_player_resume(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackStatePayload, String> {
    do_resume(&app, &state)
}

#[tauri::command]
fn cmd_player_stop(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaybackStatePayload, String> {
    do_stop(&app, &state)
}

#[tauri::command]
fn cmd_player_seek_ms(
    app: AppHandle,
    state: State<'_, AppState>,
    position_ms: u64,
) -> Result<(), String> {
    if state.audio.state().status == PlaybackStatus::Stopped {
        state
            .restored_position_ms
            .store(position_ms, Ordering::Release);
        if let Ok(conn) = state.db.lock() {
            let _ = save_playback_position(&conn, position_ms);
        }
        let duration_ms = state
            .current_track
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|t| t.duration_ms))
            .unwrap_or(0);
        let _ = state.smtc.update_timeline(position_ms, duration_ms);
        let _ = app.emit(
            "playback:position",
            PlaybackPositionPayload {
                position_ms,
                duration_ms,
            },
        );
        return Ok(());
    }

    state.audio.seek_ms(position_ms).map_err(|e| e.to_string())?;
    let snap = state.audio.state();
    let duration_ms = if snap.duration_ms > 0 {
        snap.duration_ms
    } else {
        state
            .current_track
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|t| t.duration_ms))
            .unwrap_or(0)
    };
    let _ = state.smtc.update_timeline(snap.position_ms, duration_ms);
    let _ = app.emit(
        "playback:position",
        PlaybackPositionPayload {
            position_ms: snap.position_ms,
            duration_ms,
        },
    );
    Ok(())
}

#[tauri::command]
fn cmd_player_set_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    state.audio.set_volume(volume).map_err(|e| e.to_string())?;
    if let Ok(conn) = state.db.lock() {
        let _ = set_setting(&conn, "volume", &volume.clamp(0.0, 1.0).to_string());
    }
    Ok(())
}

#[tauri::command]
fn cmd_player_list_devices(state: State<'_, AppState>) -> Result<Vec<AudioDeviceInfo>, String> {
    state.audio.list_output_devices().map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_player_select_device(
    app: AppHandle,
    state: State<'_, AppState>,
    device_id: Option<String>,
) -> Result<(), String> {
    state
        .audio
        .select_output_device(device_id.as_deref())
        .map_err(|e| e.to_string())?;
    if let Ok(mut guard) = state.selected_device_id.lock() {
        *guard = device_id.clone();
    }
    let eq_payload = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let _ = set_setting(&conn, "output_device_id", device_id.as_deref().unwrap_or(""));
        load_eq_for_device(&conn, device_id.as_deref())
    };
    apply_eq_payload_to_audio(state.audio.as_ref(), &eq_payload);
    let _ = app.emit("eq:updated", eq_payload);
    Ok(())
}

#[tauri::command]
fn cmd_player_set_shuffle(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<QueueSnapshot, String> {
    let snap = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.set_shuffle(enabled);
        q.snapshot()
    };
    persist_queue(&state.db, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);
    let _ = app.emit("queue:updated", snap.clone());
    Ok(snap)
}

#[tauri::command]
fn cmd_player_set_repeat(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: RepeatMode,
) -> Result<QueueSnapshot, String> {
    let snap = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.set_repeat(mode);
        q.snapshot()
    };
    persist_queue(&state.db, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);
    let _ = app.emit("queue:updated", snap.clone());
    Ok(snap)
}

#[tauri::command]
fn cmd_player_get_eq(state: State<'_, AppState>) -> Result<EqSettingsPayload, String> {
    let dev = state
        .selected_device_id
        .lock()
        .ok()
        .and_then(|g| g.clone());
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    Ok(load_eq_for_device(&conn, dev.as_deref()))
}

#[tauri::command]
fn cmd_player_set_eq(
    state: State<'_, AppState>,
    enabled: bool,
    gains_db: [f32; 10],
    preset: String,
) -> Result<(), String> {
    state.audio.set_eq_enabled(enabled).map_err(|e| e.to_string())?;
    state.audio.set_eq_bands(&gains_db).map_err(|e| e.to_string())?;
    let dev = state
        .selected_device_id
        .lock()
        .ok()
        .and_then(|g| g.clone());
    let key = device_profile_key(dev.as_deref());
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_enabled", if enabled { "true" } else { "false" })
        .map_err(|e| e.to_string())?;
    let json = serde_json::to_string(&gains_db).map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_gains_json", &json).map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_preset", &preset).map_err(|e| e.to_string())?;

    let mut profiles: HashMap<String, StoredEqProfile> = get_setting(&conn, "eq_device_profiles_json")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let existing = profiles.get(&key).cloned();
    profiles.insert(
        key,
        StoredEqProfile {
            enabled,
            gains_db,
            preset,
            mode: EqMode::Graphic,
            preamp_db: existing.as_ref().map(|e| e.preamp_db).unwrap_or(0.0),
            parametric_bands: existing
                .as_ref()
                .map(|e| e.parametric_bands.clone())
                .unwrap_or_else(default_parametric_bands),
            parametric_preset: existing
                .as_ref()
                .map(|e| e.parametric_preset.clone())
                .unwrap_or_else(|| "Custom".to_string()),
        },
    );
    if let Ok(p_json) = serde_json::to_string(&profiles) {
        let _ = set_setting(&conn, "eq_device_profiles_json", &p_json);
    }
    Ok(())
}

#[tauri::command]
fn cmd_player_set_eq_mode(
    state: State<'_, AppState>,
    mode: EqMode,
) -> Result<EqSettingsPayload, String> {
    let dev = state
        .selected_device_id
        .lock()
        .ok()
        .and_then(|g| g.clone());
    let key = device_profile_key(dev.as_deref());
    let payload = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let current = load_eq_for_device(&conn, dev.as_deref());
        let mut profiles: HashMap<String, StoredEqProfile> =
            get_setting(&conn, "eq_device_profiles_json")
                .ok()
                .flatten()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
        profiles.insert(
            key,
            StoredEqProfile {
                enabled: current.enabled,
                gains_db: current.gains_db,
                preset: current.preset.clone(),
                mode,
                preamp_db: current.preamp_db,
                parametric_bands: current.parametric_bands.clone(),
                parametric_preset: current.parametric_preset.clone(),
            },
        );
        if let Ok(p_json) = serde_json::to_string(&profiles) {
            let _ = set_setting(&conn, "eq_device_profiles_json", &p_json);
        }
        EqSettingsPayload { mode, ..current }
    };
    apply_eq_payload_to_audio(state.audio.as_ref(), &payload);
    Ok(payload)
}

#[tauri::command]
fn cmd_player_set_parametric_eq(
    state: State<'_, AppState>,
    enabled: bool,
    preamp_db: f32,
    bands: Vec<ParametricBand>,
    preset: String,
) -> Result<(), String> {
    let clamped_pre = preamp_db.clamp(-24.0, 12.0);
    let limited: Vec<ParametricBand> = bands
        .into_iter()
        .take(tonedeaf_core::traits::MAX_PARAMETRIC_BANDS)
        .collect();
    state
        .audio
        .set_parametric_eq(enabled, clamped_pre, &limited)
        .map_err(|e| e.to_string())?;

    let dev = state
        .selected_device_id
        .lock()
        .ok()
        .and_then(|g| g.clone());
    let key = device_profile_key(dev.as_deref());
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_enabled", if enabled { "true" } else { "false" })
        .map_err(|e| e.to_string())?;
    let mut profiles: HashMap<String, StoredEqProfile> = get_setting(&conn, "eq_device_profiles_json")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let existing = profiles.get(&key).cloned();
    profiles.insert(
        key,
        StoredEqProfile {
            enabled,
            gains_db: existing.as_ref().map(|e| e.gains_db).unwrap_or([0.0; 10]),
            preset: existing
                .as_ref()
                .map(|e| e.preset.clone())
                .unwrap_or_else(|| "Flat".to_string()),
            mode: EqMode::Parametric,
            preamp_db: clamped_pre,
            parametric_bands: limited,
            parametric_preset: preset,
        },
    );
    if let Ok(p_json) = serde_json::to_string(&profiles) {
        let _ = set_setting(&conn, "eq_device_profiles_json", &p_json);
    }
    Ok(())
}

#[tauri::command]
fn cmd_player_save_parametric_preset(
    state: State<'_, AppState>,
    name: String,
    preamp_db: f32,
    bands: Vec<ParametricBand>,
) -> Result<HashMap<String, StoredParametricPreset>, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Preset name cannot be empty.".into());
    }
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let mut presets = load_custom_parametric_presets(&conn);
    presets.insert(
        trimmed.to_string(),
        StoredParametricPreset {
            preamp_db: preamp_db.clamp(-24.0, 12.0),
            bands: bands
                .into_iter()
                .take(tonedeaf_core::traits::MAX_PARAMETRIC_BANDS)
                .collect(),
        },
    );
    let json = serde_json::to_string(&presets).map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_custom_parametric_presets_json", &json).map_err(|e| e.to_string())?;
    Ok(presets)
}

#[tauri::command]
fn cmd_player_delete_parametric_preset(
    state: State<'_, AppState>,
    name: String,
) -> Result<HashMap<String, StoredParametricPreset>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let mut presets = load_custom_parametric_presets(&conn);
    presets.remove(name.trim());
    let json = serde_json::to_string(&presets).map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_custom_parametric_presets_json", &json).map_err(|e| e.to_string())?;
    Ok(presets)
}

#[tauri::command]
fn cmd_player_import_autoeq(
    file_path: Option<String>,
    raw_text: Option<String>,
    name: Option<String>,
) -> Result<ParsedAutoEqProfile, String> {
    const MAX_AUTOEQ_BYTES: u64 = 256 * 1024;
    if let Some(path_str) = file_path {
        use std::io::Read;
        let path = Path::new(&path_str);
        let file = std::fs::File::open(path)
            .map_err(|e| format!("Failed opening AutoEq file: {e}"))?;
        let mut buf = Vec::new();
        file.take(MAX_AUTOEQ_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|e| format!("Failed reading AutoEq file: {e}"))?;
        if buf.len() as u64 > MAX_AUTOEQ_BYTES {
            return Err("AutoEq file is too large (max 256 KB).".into());
        }
        let text = String::from_utf8(buf)
            .map_err(|_| "AutoEq file must be valid UTF-8 text.".to_string())?;
        let fallback = name
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_default();
        return parse_autoeq_text(&text, &fallback).map_err(|e| e.to_string());
    }
    let text = raw_text.ok_or_else(|| "Provide either a file or AutoEq text.".to_string())?;
    parse_autoeq_text(&text, name.as_deref().unwrap_or("")).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_player_list_autoeq_presets() -> Result<Vec<AutoEqPresetDescriptor>, String> {
    Ok(builtin_autoeq_presets())
}

#[tauri::command]
fn cmd_player_get_signal_path(state: State<'_, AppState>) -> Result<SignalPathSnapshot, String> {
    Ok(state.audio.signal_path())
}

#[tauri::command]
fn cmd_player_get_spectrum(state: State<'_, AppState>, bands: Option<usize>) -> Vec<f32> {
    state.audio.spectrum_bands(bands.unwrap_or(36).clamp(8, 64))
}

#[tauri::command]
async fn cmd_player_search_autoeq_db(
    state: State<'_, AppState>,
    query: String,
    force_refresh: bool,
) -> Result<AutoEqSearchResponse, String> {
    let gov = state.network_governor.clone();
    let cache_dir = state.autoeq_cache_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        sync_and_search_autoeq_index(&gov, &cache_dir, &query, 40, force_refresh, None, false)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("AutoEq search task failed: {e}"))?
}

#[tauri::command]
async fn cmd_player_fetch_autoeq_profile(
    state: State<'_, AppState>,
    entry: AutoEqIndexEntry,
) -> Result<ParsedAutoEqProfile, String> {
    let gov = state.network_governor.clone();
    let cache_dir = state.autoeq_cache_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        fetch_autoeq_profile(&gov, &cache_dir, &entry, None, false).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("AutoEq profile download failed: {e}"))?
}

#[tauri::command]
fn cmd_player_save_eq_preset(
    state: State<'_, AppState>,
    name: String,
    gains_db: [f32; 10],
) -> Result<HashMap<String, [f32; 10]>, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Preset name cannot be empty.".into());
    }
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let mut presets = load_custom_presets(&conn);
    presets.insert(trimmed.to_string(), gains_db);
    let json = serde_json::to_string(&presets).map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_custom_presets_json", &json).map_err(|e| e.to_string())?;
    Ok(presets)
}

#[tauri::command]
fn cmd_player_delete_eq_preset(
    state: State<'_, AppState>,
    name: String,
) -> Result<HashMap<String, [f32; 10]>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let mut presets = load_custom_presets(&conn);
    presets.remove(name.trim());
    let json = serde_json::to_string(&presets).map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_custom_presets_json", &json).map_err(|e| e.to_string())?;
    Ok(presets)
}

#[tauri::command]
fn cmd_player_get_audio_prefs(state: State<'_, AppState>) -> Result<AudioPrefsPayload, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    Ok(read_audio_prefs(&conn))
}

#[tauri::command]
fn cmd_player_set_audio_prefs(
    app: AppHandle,
    state: State<'_, AppState>,
    prefs: AudioPrefsPayload,
) -> Result<AudioPrefsPayload, String> {
    let clean = AudioPrefsPayload {
        playback_speed: prefs.playback_speed.clamp(0.5, 2.0),
        crossfade_ms: prefs.crossfade_ms.min(12_000),
        exponential_volume: prefs.exponential_volume,
        auto_mix_enabled: prefs.auto_mix_enabled,
        audiophile_mode: prefs.audiophile_mode,
        exclusive_mode: if prefs.audiophile_mode {
            prefs.exclusive_mode
        } else {
            false
        },
    };

    let prev_exclusive = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        read_audio_prefs(&conn).exclusive_mode
    };

    state
        .audio
        .set_playback_speed(clean.playback_speed)
        .map_err(|e| e.to_string())?;
    state
        .audio
        .set_crossfade_ms(clean.crossfade_ms)
        .map_err(|e| e.to_string())?;
    state
        .audio
        .set_volume_curve_exponential(clean.exponential_volume)
        .map_err(|e| e.to_string())?;
    if clean.exclusive_mode != prev_exclusive {
        state
            .audio
            .set_exclusive_mode(clean.exclusive_mode)
            .map_err(|e| e.to_string())?;
    }
    state
        .auto_mix_enabled
        .store(clean.auto_mix_enabled, Ordering::Release);

    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let _ = set_setting(&conn, "playback_speed", &clean.playback_speed.to_string());
        let _ = set_setting(&conn, "crossfade_ms", &clean.crossfade_ms.to_string());
        let _ = set_setting(
            &conn,
            "exponential_volume",
            if clean.exponential_volume { "true" } else { "false" },
        );
        let _ = set_setting(
            &conn,
            "auto_mix_enabled",
            if clean.auto_mix_enabled { "true" } else { "false" },
        );
        let _ = set_setting(
            &conn,
            "audiophile_mode",
            if clean.audiophile_mode { "true" } else { "false" },
        );
        let _ = set_setting(
            &conn,
            "exclusive_mode",
            if clean.exclusive_mode { "true" } else { "false" },
        );
    }

    if clean.auto_mix_enabled {
        maybe_extend_auto_mix_inner(
            &app,
            &state.db,
            &state.queue,
            state.audio.as_ref(),
            &state.replaygain_mode,
            &state.auto_mix_enabled,
        );
    }
    Ok(clean)
}

#[tauri::command]
fn cmd_player_set_playback_speed(state: State<'_, AppState>, speed: f32) -> Result<f32, String> {
    let clamped = speed.clamp(0.5, 2.0);
    state
        .audio
        .set_playback_speed(clamped)
        .map_err(|e| e.to_string())?;
    if let Ok(conn) = state.db.lock() {
        let _ = set_setting(&conn, "playback_speed", &clamped.to_string());
    }
    Ok(clamped)
}

#[tauri::command]
fn cmd_list_unparsable_files(state: State<'_, AppState>) -> Result<Vec<UnparsableFile>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    list_unparsable_files(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_dismiss_unparsable_file(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    dismiss_unparsable_file(&conn, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_retry_unparsable_files(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    Ok(spawn_background_scan(&app, &state))
}

#[tauri::command]
fn cmd_reveal_in_explorer(path: String) -> Result<(), String> {
    let arg = format!("/select,{path}");
    std::process::Command::new("explorer")
        .arg(arg)
        .spawn()
        .map_err(|e| format!("failed to launch Explorer: {e}"))?;
    Ok(())
}

#[tauri::command]
fn cmd_export_playlist_m3u8(
    state: State<'_, AppState>,
    playlist_id: i64,
    out_path: String,
) -> Result<usize, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    export_playlist_m3u8(&conn, playlist_id, Path::new(&out_path)).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_import_playlist_m3u8(
    state: State<'_, AppState>,
    m3u_path: String,
) -> Result<M3uImportSummary, String> {
    let mut conn = state.db.lock().map_err(|e| e.to_string())?;
    import_playlist_m3u8(&mut conn, Path::new(&m3u_path)).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_get_listening_stats(state: State<'_, AppState>) -> Result<ListeningStats, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    get_listening_stats(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_analyze_library_loudness(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    if state
        .analyzing_loudness
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(false);
    }

    let handle = app.clone();
    let db_path = state.db_path.clone();
    let flag = Arc::clone(&state.analyzing_loudness);

    std::thread::Builder::new()
        .name("tonedeaf-loudness-scan".into())
        .spawn(move || {
            let jobs: Vec<(i64, String)> = open_database(&db_path)
                .ok()
                .and_then(|c| list_tracks_missing_replaygain(&c).ok())
                .unwrap_or_default();
            let total = jobs.len();
            if let Ok(conn) = open_database(&db_path) {
                for (idx, (track_id, path_str)) in jobs.into_iter().enumerate() {
                    let title = Path::new(&path_str)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Track")
                        .to_string();
                    let _ = handle.emit(
                        "loudness:progress",
                        LoudnessProgress {
                            analyzed: idx + 1,
                            total,
                            current_title: title,
                        },
                    );
                    if let Ok((gain_db, peak)) = analyze_track_loudness(&path_str) {
                        let _ = update_track_replaygain(&conn, track_id, gain_db, peak);
                    }
                }
            }
            flag.store(false, Ordering::SeqCst);
            let _ = handle.emit("loudness:done", total);
            let _ = handle.emit(
                "library:updated",
                ScanSummary {
                    total_files: total,
                    added: 0,
                    updated: total,
                    unchanged: 0,
                    relinked: 0,
                    marked_missing: 0,
                    errors: 0,
                },
            );
        })
        .map_err(|e| e.to_string())?;

    Ok(true)
}

#[tauri::command]
fn cmd_player_get_replaygain_mode(state: State<'_, AppState>) -> Result<ReplayGainMode, String> {
    let mode = state.replaygain_mode.lock().map_err(|e| e.to_string())?;
    Ok(*mode)
}

#[tauri::command]
fn cmd_player_set_replaygain_mode(
    state: State<'_, AppState>,
    mode: ReplayGainMode,
) -> Result<(), String> {
    {
        let mut guard = state.replaygain_mode.lock().map_err(|e| e.to_string())?;
        *guard = mode;
    }
    if let Ok(conn) = state.db.lock() {
        let _ = set_setting(&conn, "replaygain_mode", mode.as_str());
    }
    if let Some(ref track) = state.current_track.lock().ok().and_then(|g| g.clone()) {
        let (rg_db, rg_peak) = select_replaygain(track, mode);
        let _ = state.audio.set_replaygain_db(rg_db, rg_peak);
    }
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);
    Ok(())
}

#[tauri::command]
fn cmd_queue_get(state: State<'_, AppState>) -> Result<QueueSnapshot, String> {
    let q = state.queue.lock().map_err(|e| e.to_string())?;
    Ok(q.snapshot())
}

#[tauri::command]
fn cmd_queue_play_next(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: i64,
) -> Result<QueueSnapshot, String> {
    let track = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        get_track_by_id(&conn, track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "track not found".to_string())?
    };
    validate_track_playable(&state, &track)?;

    if let Ok(mut rs) = state.radio_session.lock() {
        let was_active = rs.active_station.is_some() || rs.saved_local.is_some();
        rs.active_station = None;
        rs.saved_local = None;
        if was_active {
            drop(rs);
            let _ = app.emit("radio:state", build_radio_payload(&state));
        }
    }

    let should_autoplay = {
        let q = state.queue.lock().map_err(|e| e.to_string())?;
        q.items.is_empty()
    };

    let snap = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.play_next(track.clone());
        q.snapshot()
    };
    persist_queue(&state.db, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);
    let _ = app.emit("queue:updated", snap.clone());

    if should_autoplay {
        let _ = start_track_playback(
            &app,
            state.audio.as_ref(),
            state.smtc.as_ref(),
            state.taskbar.as_ref(),
            &state.cover_dir,
            &state.current_track,
            &state.replaygain_mode,
            &state.restored_position_ms,
            &state.explicit_stop,
            &state.last_recorded_track_id,
            track,
            None,
        );
    }

    Ok(snap)
}

#[tauri::command]
fn cmd_queue_add(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: i64,
) -> Result<QueueSnapshot, String> {
    let track = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        get_track_by_id(&conn, track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "track not found".to_string())?
    };
    validate_track_playable(&state, &track)?;

    if let Ok(mut rs) = state.radio_session.lock() {
        let was_active = rs.active_station.is_some() || rs.saved_local.is_some();
        rs.active_station = None;
        rs.saved_local = None;
        if was_active {
            drop(rs);
            let _ = app.emit("radio:state", build_radio_payload(&state));
        }
    }

    let should_autoplay = {
        let q = state.queue.lock().map_err(|e| e.to_string())?;
        q.items.is_empty()
    };

    let snap = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.add_to_queue(track.clone());
        q.snapshot()
    };
    persist_queue(&state.db, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);
    let _ = app.emit("queue:updated", snap.clone());

    if should_autoplay {
        let _ = start_track_playback(
            &app,
            state.audio.as_ref(),
            state.smtc.as_ref(),
            state.taskbar.as_ref(),
            &state.cover_dir,
            &state.current_track,
            &state.replaygain_mode,
            &state.restored_position_ms,
            &state.explicit_stop,
            &state.last_recorded_track_id,
            track,
            None,
        );
    }

    Ok(snap)
}

#[tauri::command]
fn cmd_queue_play_at(
    app: AppHandle,
    state: State<'_, AppState>,
    active_pos: usize,
) -> Result<PlaybackStatePayload, String> {
    let track = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.jump_to_active(active_pos)
            .ok_or_else(|| "queue index out of bounds".to_string())?
    };
    persist_queue(&state.db, &state.queue);
    emit_queue(&app, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);

    let res = start_track_playback(
        &app,
        state.audio.as_ref(),
        state.smtc.as_ref(),
        state.taskbar.as_ref(),
        &state.cover_dir,
        &state.current_track,
        &state.replaygain_mode,
        &state.restored_position_ms,
        &state.explicit_stop,
        &state.last_recorded_track_id,
        track,
        None,
    );
    flush_pending_tag_writes_inner(
        &state.db,
        &state.pending_tag_writes,
        &state.ignored_watch_paths,
        state.audio.as_ref(),
        false,
    );
    maybe_extend_auto_mix_inner(
        &app,
        &state.db,
        &state.queue,
        state.audio.as_ref(),
        &state.replaygain_mode,
        &state.auto_mix_enabled,
    );
    res
}

#[tauri::command]
fn cmd_queue_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    active_pos: usize,
) -> Result<QueueSnapshot, String> {
    let snap = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.remove_active(active_pos);
        q.snapshot()
    };
    persist_queue(&state.db, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);
    let _ = app.emit("queue:updated", snap.clone());
    Ok(snap)
}

#[tauri::command]
fn cmd_queue_move(
    app: AppHandle,
    state: State<'_, AppState>,
    from_pos: usize,
    to_pos: usize,
) -> Result<QueueSnapshot, String> {
    let snap = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.move_active(from_pos, to_pos);
        q.snapshot()
    };
    persist_queue(&state.db, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);
    let _ = app.emit("queue:updated", snap.clone());
    Ok(snap)
}

#[tauri::command]
fn cmd_queue_clear(app: AppHandle, state: State<'_, AppState>) -> Result<QueueSnapshot, String> {
    state.explicit_stop.store(true, Ordering::Release);
    let _ = state.audio.stop();
    if let Ok(mut guard) = state.current_track.lock() {
        *guard = None;
    }
    let snap = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.clear();
        q.snapshot()
    };
    persist_queue(&state.db, &state.queue);
    let _ = app.emit("queue:updated", snap.clone());
    let payload = build_playback_payload(
        state.audio.as_ref(),
        &state.current_track,
        &state.restored_position_ms,
    );
    let _ = state.smtc.set_playback_status(PlaybackStatus::Stopped);
    state.taskbar.set_status(PlaybackStatus::Stopped);
    sync_window_taskbar_title(&app, state.taskbar.as_ref(), None, PlaybackStatus::Stopped);
    let _ = app.emit("playback:state", payload);
    Ok(snap)
}

struct DesktopCloudResolver {
    db: Arc<Mutex<Connection>>,
    cache_dir: PathBuf,
    network_governor: Arc<NetworkGovernor>,
    refresh_lock: Arc<Mutex<()>>,
    session_expired: Arc<AtomicBool>,
    app_handle: AppHandle,
    current_track: Arc<Mutex<Option<LibraryTrack>>>,
    cached_token: Arc<Mutex<Option<(String, Instant)>>>,
}

impl CloudMediaResolver for DesktopCloudResolver {
    fn resolve(&self, uri: &str) -> Result<CloudStreamSpec, tonedeaf_core::traits::CoreError> {
        let remote_id = uri.strip_prefix("gdrive://").ok_or_else(|| {
            tonedeaf_core::traits::CoreError::Audio(format!("invalid gdrive URI: {uri}"))
        })?;
        let offline_mode = self.network_governor.is_offline();

        let (file_size, extension, is_complete_on_disk) = {
            let conn = self.db.lock().map_err(|e| {
                tonedeaf_core::traits::CoreError::Storage(format!("db lock failed: {e}"))
            })?;
            if !is_plugin_enabled(&conn, GOOGLE_DRIVE_PLUGIN_ID) {
                return Err(tonedeaf_core::traits::CoreError::Audio(
                    "Google Drive plugin is disabled".to_string(),
                ));
            }
            let (size, ext) = get_gdrive_track_stream_meta(&conn, remote_id)?
                .ok_or_else(|| {
                    tonedeaf_core::traits::CoreError::Audio(format!(
                        "Google Drive track '{remote_id}' not found in library"
                    ))
                })?;
            let entry = get_cloud_cache_entry(&conn, remote_id)?;
            let complete = entry
                .as_ref()
                .is_some_and(|e| e.is_complete && Path::new(&e.local_path).exists());
            if entry.is_some() {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                let _ = touch_cloud_cache_entry(&conn, remote_id, now);
            }
            (size, ext, complete)
        };

        if offline_mode && !is_complete_on_disk {
            return Err(tonedeaf_core::traits::CoreError::Audio(
                "Offline mode is enabled and this Google Drive track is not cached locally"
                    .to_string(),
            ));
        }

        let access_token = if is_complete_on_disk {
            String::new()
        } else {
            self.access_token(false)?
        };

        Ok(CloudStreamSpec {
            remote_id: remote_id.to_string(),
            url: format!("{GDRIVE_API_BASE}/files/{remote_id}?alt=media"),
            file_size,
            extension,
            cache_dir: self.cache_dir.clone(),
            offline_mode,
            access_token,
        })
    }

    fn access_token(&self, force_refresh: bool) -> Result<String, tonedeaf_core::traits::CoreError> {
        if !force_refresh {
            if let Ok(guard) = self.cached_token.lock() {
                if let Some((ref tok, fetched_at)) = *guard {
                    if fetched_at.elapsed() < Duration::from_secs(300) {
                        return Ok(tok.clone());
                    }
                }
            }
        }
        let client_id = {
            let conn = self.db.lock().map_err(|e| {
                tonedeaf_core::traits::CoreError::Storage(format!("db lock failed: {e}"))
            })?;
            get_setting(&conn, "gdrive_client_id")
                .ok()
                .flatten()
                .unwrap_or_default()
        };
        if client_id.trim().is_empty() {
            return Err(tonedeaf_core::traits::CoreError::Audio(
                "Google Drive Client ID is not configured".to_string(),
            ));
        }
        let store = KeyringTokenStore;
        let client_secret = store.load_client_secret()?;
        match get_valid_access_token_with_force(
            &client_id,
            client_secret.as_deref(),
            GDRIVE_TOKEN_ENDPOINT,
            &self.refresh_lock,
            &self.network_governor,
            &store,
            force_refresh,
        ) {
            Ok(tok) => {
                self.session_expired.store(false, Ordering::Release);
                if let Ok(mut guard) = self.cached_token.lock() {
                    *guard = Some((tok.clone(), Instant::now()));
                }
                Ok(tok)
            }
            Err(e) => {
                if let Ok(mut guard) = self.cached_token.lock() {
                    *guard = None;
                }
                if e.to_string().contains(GDRIVE_SESSION_EXPIRED_PREFIX) {
                    self.session_expired.store(true, Ordering::Release);
                }
                Err(e)
            }
        }
    }

    fn record_bytes(&self, bytes: u64) {
        self.network_governor
            .record_transfer("www.googleapis.com", "gdrive stream", bytes);
    }

    fn on_cache_progress(&self, remote_id: &str, cached_bytes: u64, local_path: &Path) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        if let Ok(conn) = self.db.lock() {
            let file_size = get_gdrive_track_stream_meta(&conn, remote_id)
                .ok()
                .flatten()
                .map(|(s, _)| s)
                .unwrap_or(cached_bytes);
            let _ = upsert_cloud_cache_entry(
                &conn,
                remote_id,
                "gdrive",
                file_size,
                cached_bytes,
                false,
                &local_path.to_string_lossy(),
                now,
            );
        }
    }

    fn on_cache_complete(&self, remote_id: &str, file_size: u64, local_path: &Path) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let active_remote = self
            .current_track
            .lock()
            .ok()
            .and_then(|g| g.as_ref().and_then(|t| t.remote_id.clone()));

        let evicted = if let Ok(conn) = self.db.lock() {
            let _ = upsert_cloud_cache_entry(
                &conn,
                remote_id,
                "gdrive",
                file_size,
                file_size,
                true,
                &local_path.to_string_lossy(),
                now,
            );
            let limit_bytes = get_setting(&conn, "gdrive_cache_limit_bytes")
                .ok()
                .flatten()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(DEFAULT_CLOUD_CACHE_LIMIT_BYTES);
            let mut keep = vec![remote_id];
            if let Some(ref active) = active_remote {
                if active != remote_id {
                    keep.push(active.as_str());
                }
            }
            evict_cloud_cache_lru(&conn, limit_bytes, &keep).unwrap_or_default()
        } else {
            Vec::new()
        };

        for path in evicted {
            let _ = std::fs::remove_file(&path);
            let p = Path::new(&path);
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                let _ = std::fs::remove_file(self.cache_dir.join(format!("{stem}.part")));
                let _ = std::fs::remove_file(self.cache_dir.join(format!("{stem}.map")));
            }
        }
        let _ = self.app_handle.emit("gdrive:cache-updated", ());
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
            let file_args: Vec<String> = args.into_iter().skip(1).collect();
            if !file_args.is_empty() {
                let _ = open_external_audio_files(app, &file_args);
            }
        }))
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let db_path = data_dir.join("library.db");
            let cover_dir = data_dir.join("covers");
            let lyrics_dir = data_dir.join("lyrics");
            let skins_dir = data_dir.join("skins");
            let skins_cache_dir = data_dir.join("skins-cache");
            let plugins_dir = data_dir.join("plugins");
            let marketplace_cache_dir = data_dir.join("marketplace-cache");
            let autoeq_cache_dir = data_dir.join("autoeq-cache");
            let cloud_cache_dir = data_dir.join("cloud_cache");
            std::fs::create_dir_all(&cover_dir)?;
            std::fs::create_dir_all(&lyrics_dir)?;
            std::fs::create_dir_all(&skins_dir)?;
            std::fs::create_dir_all(&skins_cache_dir)?;
            std::fs::create_dir_all(&plugins_dir)?;
            std::fs::create_dir_all(&marketplace_cache_dir)?;
            std::fs::create_dir_all(&autoeq_cache_dir)?;
            std::fs::create_dir_all(&cloud_cache_dir)?;
            let conn = open_database(&db_path).map_err(|e| e.to_string())?;

            let (initial_skins, _skin_warnings) = load_all_skins(&skins_dir, &skins_cache_dir);
            let skins_registry = Arc::new(Mutex::new(initial_skins));
            let (initial_plugins, _plugin_warnings) = load_installed_plugins(&plugins_dir);
            let plugins_registry = Arc::new(Mutex::new(initial_plugins.clone()));

            let auto_rescan = read_bool_setting(&conn, "auto_rescan_on_launch", true);
            let auto_watch = read_bool_setting(&conn, "auto_watch_folders", true);
            let initial_folders: Vec<String> = list_folders(&conn)
                .unwrap_or_default()
                .into_iter()
                .filter(|f| f.source_kind == "local")
                .map(|f| f.path)
                .collect();

            let (loaded_queue, restored_pos, volume, device_id) =
                load_queue_state(&conn).unwrap_or_else(|_| (QueueManager::default(), 0, 0.8, None));
            let restored_track = loaded_queue.current_track().cloned();

            let eq_payload = load_eq_for_device(&conn, device_id.as_deref());
            let audio_prefs = read_audio_prefs(&conn);
            let rg_mode = get_setting(&conn, "replaygain_mode")
                .ok()
                .flatten()
                .map(|s| ReplayGainMode::from_str(&s))
                .unwrap_or(ReplayGainMode::Track);

            let offline_mode = read_bool_setting(&conn, "offline_mode", false);
            let allowlists = {
                let mut map = default_plugin_allowlists();
                for rec in &initial_plugins {
                    if !rec.manifest.default_allowed_hosts.is_empty() {
                        map.entry(rec.manifest.id.clone())
                            .or_insert_with(|| rec.manifest.default_allowed_hosts.clone());
                    }
                }
                if let Ok(Some(raw)) = get_setting(&conn, "plugin_host_allowlists") {
                    if let Ok(saved) = serde_json::from_str::<HashMap<String, Vec<String>>>(&raw) {
                        for (k, v) in saved {
                            map.insert(k, v);
                        }
                    }
                }
                map
            };
            let network_governor = Arc::new(NetworkGovernor::new(offline_mode, allowlists));
            let db_arc = Arc::new(Mutex::new(conn));
            let current_track = Arc::new(Mutex::new(restored_track.clone()));
            let gdrive_refresh_lock = Arc::new(Mutex::new(()));
            let gdrive_session_expired = Arc::new(AtomicBool::new(false));
            let gdrive_cached_token = Arc::new(Mutex::new(None));
            let cloud_resolver: Arc<dyn CloudMediaResolver> = Arc::new(DesktopCloudResolver {
                db: Arc::clone(&db_arc),
                cache_dir: cloud_cache_dir.clone(),
                network_governor: Arc::clone(&network_governor),
                refresh_lock: Arc::clone(&gdrive_refresh_lock),
                session_expired: Arc::clone(&gdrive_session_expired),
                app_handle: app.handle().clone(),
                current_track: Arc::clone(&current_track),
                cached_token: Arc::clone(&gdrive_cached_token),
            });

            let audio: Arc<dyn AudioBackend> =
                Arc::new(RustAudioEngine::new_with_cloud(Some(Arc::clone(&cloud_resolver))));
            let _ = audio.set_volume(volume);
            apply_eq_payload_to_audio(audio.as_ref(), &eq_payload);
            let _ = audio.set_volume_curve_exponential(audio_prefs.exponential_volume);
            let _ = audio.set_playback_speed(audio_prefs.playback_speed);
            let _ = audio.set_crossfade_ms(audio_prefs.crossfade_ms);
            if let Some(ref dev) = device_id {
                let _ = audio.select_output_device(Some(dev));
            }
            let effective_exclusive = audio_prefs.audiophile_mode && audio_prefs.exclusive_mode;
            let _ = audio.set_exclusive_mode(effective_exclusive);

            // Attach Windows SMTC and Taskbar thumbnail buttons to the main window HWND
            let (smtc_tx, smtc_rx) = mpsc::channel::<MediaControlAction>();
            let (smtc, taskbar): (Arc<dyn MediaSessionBridge>, Arc<WindowsTaskbarBridge>) =
                if let Some(win) = app.get_webview_window("main") {
                    if let Ok(icon) = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png")) {
                        let _ = win.set_icon(icon);
                    }
                    if let Ok(handle) = win.window_handle() {
                        match handle.as_raw() {
                            RawWindowHandle::Win32(h) => {
                                let hwnd_val = h.hwnd.get();
                                let tx1 = smtc_tx.clone();
                                let smtc_bridge = Arc::new(WindowsSmtcBridge::attach(
                                    hwnd_val,
                                    move |action| {
                                        let _ = tx1.send(action);
                                    },
                                ));
                                let tx2 = smtc_tx.clone();
                                let tb_bridge = Arc::new(WindowsTaskbarBridge::attach(
                                    hwnd_val,
                                    move |action| {
                                        let _ = tx2.send(action);
                                    },
                                ));
                                (smtc_bridge, tb_bridge)
                            }
                            _ => (
                                Arc::new(WindowsSmtcBridge::default()),
                                Arc::new(WindowsTaskbarBridge::default()),
                            ),
                        }
                    } else {
                        (
                            Arc::new(WindowsSmtcBridge::default()),
                            Arc::new(WindowsTaskbarBridge::default()),
                        )
                    }
                } else {
                    (
                        Arc::new(WindowsSmtcBridge::default()),
                        Arc::new(WindowsTaskbarBridge::default()),
                    )
                };

            if let Some(ref track) = restored_track {
                sync_smtc_for_track(
                    smtc.as_ref(),
                    &cover_dir,
                    track,
                    track.duration_ms,
                    restored_pos,
                    PlaybackStatus::Stopped,
                );
            }

            let queue_arc = Arc::new(Mutex::new(loaded_queue));
            let rg_mode_arc = Arc::new(Mutex::new(rg_mode));
            sync_next_gapless_uri(audio.as_ref(), &queue_arc, &rg_mode_arc);
            let restored_position_ms = Arc::new(AtomicU64::new(restored_pos));
            let explicit_stop = Arc::new(AtomicBool::new(false));
            let last_recorded_track_id = Arc::new(AtomicI64::new(-1));
            let auto_watch_folders = Arc::new(AtomicBool::new(auto_watch));
            let auto_mix_enabled = Arc::new(AtomicBool::new(audio_prefs.auto_mix_enabled));
            let (watch_tx, watch_rx) = mpsc::channel::<WatcherControl>();
            let ignored_watch_paths = Arc::new(Mutex::new(HashMap::new()));
            let pending_tag_writes = Arc::new(Mutex::new(Vec::new()));
            let cold_open_files: Vec<String> = std::env::args().skip(1).collect();
            let pending_open_files = Arc::new(Mutex::new(cold_open_files));
            let mb_rate_gate = Arc::new(tokio::sync::Mutex::new(None));
            let radio_session = Arc::new(Mutex::new(RadioSessionState::default()));

            let state = AppState {
                db: Arc::clone(&db_arc),
                db_path: db_path.clone(),
                cover_dir: cover_dir.clone(),
                lyrics_dir: lyrics_dir.clone(),
                skins_dir: skins_dir.clone(),
                skins_cache_dir: skins_cache_dir.clone(),
                plugins_dir: plugins_dir.clone(),
                marketplace_cache_dir: marketplace_cache_dir.clone(),
                autoeq_cache_dir: autoeq_cache_dir.clone(),
                skins_registry: skins_registry.clone(),
                plugins_registry: plugins_registry.clone(),
                scanning: Arc::new(AtomicBool::new(false)),
                analyzing_loudness: Arc::new(AtomicBool::new(false)),
                audio: Arc::clone(&audio),
                smtc: Arc::clone(&smtc),
                taskbar: Arc::clone(&taskbar),
                queue: Arc::clone(&queue_arc),
                current_track: Arc::clone(&current_track),
                replaygain_mode: Arc::clone(&rg_mode_arc),
                selected_device_id: Arc::new(Mutex::new(device_id)),
                auto_mix_enabled: Arc::clone(&auto_mix_enabled),
                restored_position_ms: Arc::clone(&restored_position_ms),
                explicit_stop: Arc::clone(&explicit_stop),
                last_recorded_track_id: Arc::clone(&last_recorded_track_id),
                auto_watch_folders: Arc::clone(&auto_watch_folders),
                watch_tx,
                ignored_watch_paths: Arc::clone(&ignored_watch_paths),
                pending_tag_writes: Arc::clone(&pending_tag_writes),
                pending_open_files,
                mb_rate_gate,
                network_governor: Arc::clone(&network_governor),
                radio_session: Arc::clone(&radio_session),
                gdrive_refresh_lock: Arc::clone(&gdrive_refresh_lock),
                gdrive_session_expired: Arc::clone(&gdrive_session_expired),
                gdrive_syncing: Arc::new(AtomicBool::new(false)),
                gdrive_cached_token: Arc::clone(&gdrive_cached_token),
                cloud_cache_dir,
                cloud_resolver,
            };
            app.manage(state);

            // Debounced skin hot-reload watcher (dev builds or Developer Mode only)
            {
                let skin_handle = app.handle().clone();
                let watch_skins_dir = skins_dir.clone();
                let watch_skins_cache_dir = skins_cache_dir.clone();
                let watch_registry = skins_registry.clone();
                std::thread::Builder::new()
                    .name("tonedeaf-skin-watcher".into())
                    .spawn(move || {
                        use notify::{RecursiveMode, Watcher};
                        let (tx, rx) = std::sync::mpsc::channel();
                        let Ok(mut watcher) = notify::recommended_watcher(move |res| {
                            if let Ok(event) = res {
                                let _ = tx.send(event);
                            }
                        }) else {
                            return;
                        };
                        let _ = watcher.watch(&watch_skins_dir, RecursiveMode::Recursive);
                        let mut last_event: Option<std::time::Instant> = None;
                        loop {
                            match rx.recv_timeout(std::time::Duration::from_millis(500)) {
                                Ok(_) => {
                                    last_event = Some(std::time::Instant::now());
                                }
                                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                                    if let Some(t) = last_event {
                                        if t.elapsed() >= std::time::Duration::from_millis(750) {
                                            last_event = None;
                                            let dev_mode = {
                                                let state = skin_handle.state::<AppState>();
                                                let res = state
                                                    .db
                                                    .lock()
                                                    .map(|c| read_bool_setting(&c, "developer_mode", false))
                                                    .unwrap_or(false);
                                                cfg!(debug_assertions) || res
                                            };
                                            if dev_mode {
                                                let (records, _warnings) = load_all_skins(
                                                    &watch_skins_dir,
                                                    &watch_skins_cache_dir,
                                                );
                                                if let Ok(mut reg) = watch_registry.lock() {
                                                    *reg = records;
                                                }
                                                let _ = skin_handle.emit("skins:reloaded", ());
                                            }
                                        }
                                    }
                                }
                                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                            }
                        }
                    })
                    .ok();
            }

            // Debounced background folder watcher
            let watcher_app = app.handle().clone();
            let watcher_ignored = Arc::clone(&ignored_watch_paths);
            std::thread::Builder::new()
                .name("tonedeaf-folder-watcher".into())
                .spawn(move || {
                    let (fs_tx, fs_rx) = mpsc::channel::<notify::Result<Event>>();
                    let Ok(mut watcher) = RecommendedWatcher::new(
                        move |res| {
                            let _ = fs_tx.send(res);
                        },
                        notify::Config::default(),
                    ) else {
                        return;
                    };

                    let mut enabled = auto_watch;
                    let mut watched_roots: Vec<PathBuf> = Vec::new();

                    let apply_watches =
                        |w: &mut RecommendedWatcher, current: &mut Vec<PathBuf>, roots: Vec<PathBuf>, active: bool| {
                            for p in current.drain(..) {
                                let _ = w.unwatch(&p);
                            }
                            if active {
                                for r in roots {
                                    if r.is_dir() && w.watch(&r, RecursiveMode::Recursive).is_ok() {
                                        current.push(r);
                                    }
                                }
                            }
                        };

                    let mut current_roots: Vec<PathBuf> =
                        initial_folders.into_iter().map(PathBuf::from).collect();
                    apply_watches(&mut watcher, &mut watched_roots, current_roots.clone(), enabled);

                    let mut pending_deadline: Option<Instant> = None;
                    loop {
                        while let Ok(ctrl) = watch_rx.try_recv() {
                            match ctrl {
                                WatcherControl::SyncRoots(new_roots) => {
                                    current_roots = new_roots.into_iter().map(PathBuf::from).collect();
                                    apply_watches(
                                        &mut watcher,
                                        &mut watched_roots,
                                        current_roots.clone(),
                                        enabled,
                                    );
                                }
                                WatcherControl::SetEnabled(next_enabled) => {
                                    enabled = next_enabled;
                                    apply_watches(
                                        &mut watcher,
                                        &mut watched_roots,
                                        current_roots.clone(),
                                        enabled,
                                    );
                                    if !enabled {
                                        pending_deadline = None;
                                    }
                                }
                            }
                        }

                        match fs_rx.recv_timeout(Duration::from_millis(500)) {
                            Ok(Ok(ev)) => {
                                if enabled
                                    && is_watch_relevant_event(&ev)
                                    && !is_event_fully_ignored(&watcher_ignored, &ev)
                                {
                                    pending_deadline = Some(Instant::now() + Duration::from_secs(2));
                                }
                            }
                            Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }

                        if let Some(deadline) = pending_deadline {
                            if Instant::now() >= deadline {
                                pending_deadline = None;
                                let st = watcher_app.state::<AppState>();
                                let _ = spawn_background_scan(&watcher_app, &st);
                            }
                        }
                    }
                })?;

            // Handle hardware media keys / SMTC / Taskbar button presses off the WinRT/UI callback thread
            let smtc_app = app.handle().clone();
            std::thread::Builder::new()
                .name("tonedeaf-smtc-actions".into())
                .spawn(move || {
                    while let Ok(action) = smtc_rx.recv() {
                        let st = smtc_app.state::<AppState>();
                        let _ = match action {
                            MediaControlAction::Play => do_resume(&smtc_app, &st),
                            MediaControlAction::Pause => do_pause(&smtc_app, &st),
                            MediaControlAction::TogglePlayPause => {
                                if st.audio.state().status == PlaybackStatus::Playing {
                                    do_pause(&smtc_app, &st)
                                } else {
                                    do_resume(&smtc_app, &st)
                                }
                            }
                            MediaControlAction::Next => do_next(&smtc_app, &st),
                            MediaControlAction::Previous => do_prev(&smtc_app, &st),
                            MediaControlAction::Stop => do_stop(&smtc_app, &st),
                        };
                    }
                })?;

            // Playback event loop: 5 Hz position, natural EOF auto-advance, play history, periodic persistence
            let playback_handle = app.handle().clone();
            let smtc_loop = Arc::clone(&smtc);
            let taskbar_loop = Arc::clone(&taskbar);
            let cover_dir_loop = cover_dir.clone();
            let rg_mode_loop = Arc::clone(&rg_mode_arc);
            let auto_mix_loop = Arc::clone(&auto_mix_enabled);
            let pending_loop = Arc::clone(&pending_tag_writes);
            let ignored_loop = Arc::clone(&ignored_watch_paths);
            std::thread::Builder::new()
                .name("tonedeaf-playback-events".into())
                .spawn(move || {
                    let mut last_status = PlaybackStatus::Stopped;
                    let mut last_gapless_count = audio.gapless_transition_count();
                    let mut last_cloud_buffering = false;
                    let mut ticks_since_persist = 0u32;
                    let mut ticks_since_taskbar = 0u32;

                    loop {
                        std::thread::sleep(Duration::from_millis(200));
                        let new_gapless = audio.gapless_transition_count();
                        if new_gapless > last_gapless_count {
                            let steps = new_gapless - last_gapless_count;
                            last_gapless_count = new_gapless;
                            let mut transitioned: Option<LibraryTrack> = None;
                            if let Ok(mut q) = queue_arc.lock() {
                                for _ in 0..steps {
                                    transitioned = q.advance(true);
                                }
                            }
                            if let Some(next_track) = transitioned {
                                last_recorded_track_id.store(-1, Ordering::Release);
                                if let Ok(mut guard) = current_track.lock() {
                                    *guard = Some(next_track.clone());
                                }
                                persist_queue(&db_arc, &queue_arc);
                                emit_queue(&playback_handle, &queue_arc);
                                sync_next_gapless_uri(audio.as_ref(), &queue_arc, &rg_mode_loop);
                                maybe_extend_auto_mix_inner(
                                    &playback_handle,
                                    &db_arc,
                                    &queue_arc,
                                    audio.as_ref(),
                                    &rg_mode_loop,
                                    &auto_mix_loop,
                                );
                                flush_pending_tag_writes_inner(
                                    &db_arc,
                                    &pending_loop,
                                    &ignored_loop,
                                    audio.as_ref(),
                                    false,
                                );
                                let payload = build_playback_payload(
                                    audio.as_ref(),
                                    &current_track,
                                    &restored_position_ms,
                                );
                                sync_smtc_for_track(
                                    smtc_loop.as_ref(),
                                    &cover_dir_loop,
                                    &next_track,
                                    payload.duration_ms,
                                    payload.position_ms,
                                    payload.status,
                                );
                                taskbar_loop.set_status(payload.status);
                                taskbar_loop.set_progress(payload.position_ms, payload.duration_ms);
                                sync_window_taskbar_title(
                                    &playback_handle,
                                    taskbar_loop.as_ref(),
                                    Some(&next_track),
                                    payload.status,
                                );
                                let _ = playback_handle.emit("playback:state", payload);
                            }
                        }

                        let snap = audio.state();
                        let live_snap = audio.live_stream_state();
                        let radio_active = radio_session
                            .lock()
                            .map(|r| r.active_station.is_some())
                            .unwrap_or(false)
                            || live_snap.active;

                        let cloud_buffering = !radio_active && audio.is_buffering();
                        if cloud_buffering != last_cloud_buffering {
                            last_cloud_buffering = cloud_buffering;
                            let _ = playback_handle.emit("gdrive:buffering", cloud_buffering);
                        }

                        if radio_active {
                            let mut emit_radio = false;
                            if let Ok(mut rs) = radio_session.lock() {
                                if live_snap.bytes_read > rs.last_logged_bytes {
                                    let delta = live_snap.bytes_read - rs.last_logged_bytes;
                                    rs.last_logged_bytes = live_snap.bytes_read;
                                    if let Some(ref host) = live_snap.host {
                                        network_governor.record_transfer(
                                            host,
                                            "radio stream",
                                            delta,
                                        );
                                    }
                                }
                                if live_snap.stream_title != rs.last_emitted_title {
                                    rs.last_emitted_title = live_snap.stream_title.clone();
                                    emit_radio = true;
                                    if let Some(ref stn) = rs.active_station {
                                        let meta = MediaMetadataSnapshot {
                                            title: live_snap
                                                .stream_title
                                                .clone()
                                                .unwrap_or_else(|| stn.name.clone()),
                                            artist: stn.name.clone(),
                                            album: if stn.country.is_empty() {
                                                "Live Radio".to_string()
                                            } else {
                                                stn.country.clone()
                                            },
                                            duration_ms: 0,
                                            cover_uri: None,
                                        };
                                        let _ = smtc_loop.update_metadata(&meta);
                                    }
                                }
                                if live_snap.state != rs.last_emitted_state
                                    || live_snap.reconnect_attempt != rs.last_emitted_attempt
                                {
                                    rs.last_emitted_state = live_snap.state.clone();
                                    rs.last_emitted_attempt = live_snap.reconnect_attempt;
                                    emit_radio = true;
                                }
                                if live_snap.state == "error" && rs.active_station.is_some() {
                                    emit_radio = true;
                                }
                            }
                            if snap.status != last_status {
                                last_status = snap.status;
                                let _ = smtc_loop.set_playback_status(snap.status);
                                taskbar_loop.set_status(snap.status);
                                emit_radio = true;
                            }
                            if emit_radio {
                                if let Ok(rs) = radio_session.lock() {
                                    let _ = playback_handle.emit(
                                        "radio:state",
                                        RadioStatePayload {
                                            active: rs.active_station.is_some() || live_snap.active,
                                            stream_state: live_snap.state.clone(),
                                            station: rs.active_station.clone(),
                                            stream_title: live_snap.stream_title.clone(),
                                            error: live_snap.error.clone(),
                                            reconnect_attempt: live_snap.reconnect_attempt,
                                            resume_snapshot: rs.saved_local.clone(),
                                        },
                                    );
                                }
                            }
                            continue;
                        }

                        if last_status == PlaybackStatus::Playing
                            && snap.status == PlaybackStatus::Stopped
                            && !explicit_stop.load(Ordering::Acquire)
                        {
                            let next_track = queue_arc
                                .lock()
                                .ok()
                                .and_then(|mut q| q.advance(true));
                            persist_queue(&db_arc, &queue_arc);
                            emit_queue(&playback_handle, &queue_arc);
                            sync_next_gapless_uri(audio.as_ref(), &queue_arc, &rg_mode_loop);

                            if let Some(next) = next_track {
                                if start_track_playback(
                                    &playback_handle,
                                    audio.as_ref(),
                                    smtc_loop.as_ref(),
                                    taskbar_loop.as_ref(),
                                    &cover_dir_loop,
                                    &current_track,
                                    &rg_mode_loop,
                                    &restored_position_ms,
                                    &explicit_stop,
                                    &last_recorded_track_id,
                                    next,
                                    None,
                                )
                                .is_ok()
                                {
                                    last_status = PlaybackStatus::Playing;
                                    continue;
                                }
                            } else {
                                if let Ok(conn) = db_arc.lock() {
                                    let _ = save_playback_position(&conn, 0);
                                }
                                let _ = smtc_loop.set_playback_status(PlaybackStatus::Stopped);
                                taskbar_loop.set_status(PlaybackStatus::Stopped);
                                sync_window_taskbar_title(
                                    &playback_handle,
                                    taskbar_loop.as_ref(),
                                    None,
                                    PlaybackStatus::Stopped,
                                );
                            }
                        }

                        if snap.status != last_status {
                            last_status = snap.status;
                            let payload = build_playback_payload(
                                audio.as_ref(),
                                &current_track,
                                &restored_position_ms,
                            );
                            let _ = smtc_loop.set_playback_status(payload.status);
                            taskbar_loop.set_status(payload.status);
                            sync_window_taskbar_title(
                                &playback_handle,
                                taskbar_loop.as_ref(),
                                payload.track.as_ref(),
                                payload.status,
                            );
                            let _ = playback_handle.emit("playback:state", payload);
                        } else if snap.status == PlaybackStatus::Playing {
                            let duration_ms = if snap.duration_ms > 0 {
                                snap.duration_ms
                            } else {
                                current_track
                                    .lock()
                                    .ok()
                                    .and_then(|g| g.as_ref().map(|t| t.duration_ms))
                                    .unwrap_or(0)
                            };
                            let _ = playback_handle.emit(
                                "playback:position",
                                PlaybackPositionPayload {
                                    position_ms: snap.position_ms,
                                    duration_ms,
                                },
                            );

                            ticks_since_taskbar += 1;
                            if ticks_since_taskbar >= 5 {
                                ticks_since_taskbar = 0;
                                taskbar_loop.set_progress(snap.position_ms, duration_ms);
                            }

                            if snap.position_ms >= 3000
                                || (duration_ms > 0 && duration_ms < 4000 && snap.position_ms >= 1000)
                            {
                                if let Some(tid) = current_track
                                    .lock()
                                    .ok()
                                    .and_then(|g| g.as_ref().map(|t| t.id))
                                {
                                    if last_recorded_track_id.load(Ordering::Acquire) != tid {
                                        last_recorded_track_id.store(tid, Ordering::Release);
                                        if let Ok(conn) = db_arc.lock() {
                                            let _ = record_play(&conn, tid);
                                        }
                                        let _ = playback_handle.emit("history:updated", tid);
                                    }
                                }
                            }

                            ticks_since_persist += 1;
                            if ticks_since_persist >= 25 {
                                ticks_since_persist = 0;
                                if let Ok(conn) = db_arc.lock() {
                                    let _ = save_playback_position(&conn, snap.position_ms);
                                }
                            }
                        }
                    }
                })?;

            if auto_rescan {
                let st = app.state::<AppState>();
                let _ = spawn_background_scan(app.handle(), &st);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                let state = window.state::<AppState>();
                state.explicit_stop.store(true, Ordering::Release);
                let pos = if state.audio.state().status == PlaybackStatus::Stopped {
                    state.restored_position_ms.load(Ordering::Acquire)
                } else {
                    state.audio.state().position_ms
                };
                if let Ok(conn) = state.db.lock() {
                    let _ = save_playback_position(&conn, pos);
                }
                let _ = state.smtc.set_playback_status(PlaybackStatus::Stopped);
                state.taskbar.set_status(PlaybackStatus::Stopped);
                let _ = state.audio.stop();
                flush_pending_tag_writes_inner(
                    &state.db,
                    &state.pending_tag_writes,
                    &state.ignored_watch_paths,
                    state.audio.as_ref(),
                    true,
                );
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            set_auto_rescan,
            cmd_set_desktop_settings,
            cmd_consume_pending_open_files,
            cmd_get_theme_settings,
            cmd_set_theme_settings,
            cmd_list_skins,
            cmd_get_active_skin,
            cmd_set_active_skin,
            cmd_inspect_local_skin,
            cmd_import_local_skin,
            cmd_remove_skin,
            cmd_open_skins_folder,
            cmd_get_developer_mode,
            cmd_set_developer_mode,
            cmd_get_album_accent,
            cmd_list_folders,
            cmd_add_folder,
            cmd_remove_folder,
            cmd_start_scan,
            cmd_list_unparsable_files,
            cmd_dismiss_unparsable_file,
            cmd_retry_unparsable_files,
            cmd_reveal_in_explorer,
            cmd_get_albums,
            cmd_get_album_detail,
            cmd_get_artists,
            cmd_get_artist_detail,
            cmd_get_tracks,
            cmd_get_home_feed,
            cmd_get_lyrics,
            cmd_fetch_online_lyrics,
            cmd_set_lyrics_offset,
            cmd_update_track_metadata,
            cmd_update_album_metadata,
            cmd_search_musicbrainz,
            cmd_fetch_musicbrainz_cover,
            cmd_stage_cover_preview,
            cmd_toggle_favourite,
            cmd_search_library,
            cmd_get_history,
            cmd_get_listening_stats,
            cmd_list_playlists,
            cmd_create_playlist,
            cmd_rename_playlist,
            cmd_set_playlist_cover,
            cmd_delete_playlist,
            cmd_get_playlist_detail,
            cmd_add_tracks_to_playlist,
            cmd_remove_playlist_track,
            cmd_move_playlist_track,
            cmd_export_playlist_m3u8,
            cmd_import_playlist_m3u8,
            cmd_player_get_state,
            cmd_player_play_track,
            cmd_player_play_tracks,
            cmd_player_next,
            cmd_player_prev,
            cmd_player_pause,
            cmd_player_resume,
            cmd_player_stop,
            cmd_player_seek_ms,
            cmd_player_set_volume,
            cmd_player_list_devices,
            cmd_player_select_device,
            cmd_player_set_shuffle,
            cmd_player_set_repeat,
            cmd_player_get_eq,
            cmd_player_set_eq,
            cmd_player_save_eq_preset,
            cmd_player_delete_eq_preset,
            cmd_player_set_eq_mode,
            cmd_player_set_parametric_eq,
            cmd_player_save_parametric_preset,
            cmd_player_delete_parametric_preset,
            cmd_player_import_autoeq,
            cmd_player_list_autoeq_presets,
            cmd_player_get_signal_path,
            cmd_player_get_spectrum,
            cmd_player_search_autoeq_db,
            cmd_player_fetch_autoeq_profile,
            cmd_player_get_audio_prefs,
            cmd_player_set_audio_prefs,
            cmd_player_set_playback_speed,
            cmd_player_get_replaygain_mode,
            cmd_player_set_replaygain_mode,
            cmd_analyze_library_loudness,
            cmd_queue_get,
            cmd_queue_play_next,
            cmd_queue_add,
            cmd_queue_play_at,
            cmd_queue_remove,
            cmd_queue_move,
            cmd_queue_clear,
            cmd_get_network_settings,
            cmd_set_offline_mode,
            cmd_set_plugin_host_allowlist,
            cmd_get_network_log,
            cmd_clear_network_log,
            cmd_list_plugins,
            cmd_set_plugin_enabled,
            cmd_inspect_local_plugin,
            cmd_import_local_plugin,
            cmd_remove_plugin,
            cmd_radio_search,
            cmd_radio_play_station,
            cmd_radio_stop,
            cmd_radio_dismiss_resume,
            cmd_radio_get_state,
            cmd_radio_list_favourites,
            cmd_radio_toggle_favourite,
            cmd_radio_list_history,
            cmd_radio_clear_history,
            cmd_gdrive_get_status,
            cmd_gdrive_save_credentials,
            cmd_gdrive_connect,
            cmd_gdrive_disconnect,
            cmd_gdrive_list_folders,
            cmd_gdrive_add_folder,
            cmd_gdrive_sync_now,
            cmd_gdrive_set_cache_limit,
            cmd_gdrive_pin_track,
            cmd_gdrive_pin_album,
            cmd_gdrive_clear_cache,
            cmd_marketplace_fetch_catalog,
            cmd_marketplace_install_skin,
            cmd_marketplace_install_plugin,
            cmd_marketplace_resolve_github_repo,
            cmd_marketplace_confirm_staged_skin,
            cmd_marketplace_discard_staged_skin,
            cmd_marketplace_set_index_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
