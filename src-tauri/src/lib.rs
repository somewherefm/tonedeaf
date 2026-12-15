use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tonedeaf_audio_rust::RustAudioEngine;
use tonedeaf_core::db::{
    add_folder, add_tracks_to_playlist, create_playlist, delete_playlist, get_album_detail,
    get_albums, get_artist_detail, get_artists, get_history, get_home_feed,
    get_or_compute_album_accent, get_playlist_detail, get_setting, get_track_by_id, get_tracks,
    get_tracks_by_ids, list_folders, list_playlists, load_queue_state, open_database, record_play,
    remove_folder, remove_playlist_track, rename_playlist, save_playback_position,
    save_queue_state, search_library, set_setting, toggle_favourite, AlbumDetail, AlbumSummary,
    ArtistDetail, ArtistSummary, HistoryEntry, HomeFeed, LibraryTrack, MusicFolder, PlaylistDetail,
    PlaylistSummary, SearchResults,
};
use tonedeaf_core::library::{scan_library, ArtworkAccent, ScanSummary};
use tonedeaf_core::lyrics::{parse_lrc, resolve_local_lyrics, save_cached_lyrics, LyricsResult};
use tonedeaf_core::playback::{
    select_replaygain, QueueManager, QueueSnapshot, RepeatMode, ReplayGainMode,
};
use tonedeaf_core::traits::{
    AudioDeviceInfo, MediaMetadataSnapshot, PlaybackStatus,
};
use tonedeaf_core::{AudioBackend, MediaSessionBridge};
use tonedeaf_platform_windows::{MediaControlAction, WindowsSmtcBridge, WindowsStorageScanner};

pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub db_path: PathBuf,
    pub cover_dir: PathBuf,
    pub lyrics_dir: PathBuf,
    pub scanning: Arc<AtomicBool>,
    pub audio: Arc<dyn AudioBackend>,
    pub smtc: Arc<dyn MediaSessionBridge>,
    pub queue: Arc<Mutex<QueueManager>>,
    pub current_track: Arc<Mutex<Option<LibraryTrack>>>,
    pub replaygain_mode: Arc<Mutex<ReplayGainMode>>,
    pub restored_position_ms: Arc<AtomicU64>,
    pub explicit_stop: Arc<AtomicBool>,
    pub last_recorded_track_id: Arc<AtomicI64>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct EqSettingsPayload {
    pub enabled: bool,
    pub gains_db: [f32; 10],
    pub preset: String,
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

fn start_track_playback(
    app: &AppHandle,
    audio: &dyn AudioBackend,
    smtc: &dyn MediaSessionBridge,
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
    let _ = app.emit("playback:state", payload.clone());
    Ok(payload)
}

fn do_stop(app: &AppHandle, state: &AppState) -> Result<PlaybackStatePayload, String> {
    state.explicit_stop.store(true, Ordering::Release);
    state.audio.stop().map_err(|e| e.to_string())?;
    if let Ok(mut guard) = state.current_track.lock() {
        *guard = None;
    }
    let payload = build_playback_payload(
        state.audio.as_ref(),
        &state.current_track,
        &state.restored_position_ms,
    );
    let _ = state.smtc.set_playback_status(PlaybackStatus::Stopped);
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

    match next_track {
        Some(track) => start_track_playback(
            app,
            state.audio.as_ref(),
            state.smtc.as_ref(),
            &state.cover_dir,
            &state.current_track,
            &state.replaygain_mode,
            &state.restored_position_ms,
            &state.explicit_stop,
            &state.last_recorded_track_id,
            track,
            None,
        ),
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
        Some(track) => start_track_playback(
            app,
            state.audio.as_ref(),
            state.smtc.as_ref(),
            &state.cover_dir,
            &state.current_track,
            &state.replaygain_mode,
            &state.restored_position_ms,
            &state.explicit_stop,
            &state.last_recorded_track_id,
            track,
            None,
        ),
        None => Ok(build_playback_payload(
            state.audio.as_ref(),
            &state.current_track,
            &state.restored_position_ms,
        )),
    }
}

#[tauri::command]
fn get_app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let auto_rescan = get_setting(&conn, "auto_rescan_on_launch")
        .map_err(|e| e.to_string())?
        .map(|v| v == "true")
        .unwrap_or(true);

    Ok(AppInfo {
        name: "Tonedeaf",
        version: env!("CARGO_PKG_VERSION"),
        cover_dir: state.cover_dir.to_string_lossy().into_owned(),
        auto_rescan_on_launch: auto_rescan,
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
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    add_folder(&conn, &path).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_remove_folder(state: State<'_, AppState>, folder_id: i64) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    remove_folder(&conn, folder_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_start_scan(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    if state
        .scanning
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(false);
    }

    let db_path = state.db_path.clone();
    let cover_dir = state.cover_dir.clone();
    let scanning_flag = Arc::clone(&state.scanning);

    std::thread::spawn(move || {
        let result: Result<ScanSummary, String> = (|| {
            let mut conn = open_database(&db_path).map_err(|e| e.to_string())?;
            let scanner = WindowsStorageScanner;
            scan_library(&mut conn, &scanner, &cover_dir, |progress| {
                let _ = app.emit("library:scan_progress", progress);
            })
            .map_err(|e| e.to_string())
        })();

        scanning_flag.store(false, Ordering::SeqCst);
        match result {
            Ok(summary) => {
                let _ = app.emit("library:updated", summary);
            }
            Err(err) => {
                let _ = app.emit("library:scan_error", err);
            }
        }
    });

    Ok(true)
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
    let track = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        get_track_by_id(&conn, track_id).map_err(|e| e.to_string())?
    };
    let Some(track) = track else {
        return Ok(None);
    };
    Ok(resolve_local_lyrics(
        Path::new(&track.path),
        &state.lyrics_dir,
        track_id,
    ))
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
    let (track, lyrics_dir) = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let t = get_track_by_id(&conn, track_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "track not found".to_string())?;
        (t, state.lyrics_dir.clone())
    };

    let duration_secs = (track.duration_ms / 1000).max(1);
    let client = reqwest::Client::builder()
        .user_agent("Tonedeaf/0.1.0 (https://github.com/tonedeaf)")
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get("https://lrclib.net/api/get")
        .query(&[
            ("track_name", track.title.as_str()),
            ("artist_name", track.artist.as_str()),
            ("album_name", track.album.as_str()),
            ("duration", &duration_secs.to_string()),
        ])
        .send()
        .await
        .map_err(|e| format!("LRCLIB request failed: {e}"))?;

    if !resp.status().is_success() {
        return Ok(None);
    }

    let body: LrcLibResponse = resp
        .json()
        .await
        .map_err(|e| format!("LRCLIB parse error: {e}"))?;

    let raw = body
        .synced_lyrics
        .filter(|s| !s.trim().is_empty())
        .or_else(|| body.plain_lyrics.filter(|s| !s.trim().is_empty()));

    let Some(raw_text) = raw else {
        return Ok(None);
    };

    let _ = save_cached_lyrics(&lyrics_dir, track_id, &raw_text);
    Ok(Some(parse_lrc(&raw_text, "LRCLIB")))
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

    {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.set_queue(vec![track.clone()], 0, Some("Single".into()), None);
    }
    persist_queue(&state.db, &state.queue);
    emit_queue(&app, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);

    start_track_playback(
        &app,
        state.audio.as_ref(),
        state.smtc.as_ref(),
        &state.cover_dir,
        &state.current_track,
        &state.replaygain_mode,
        &state.restored_position_ms,
        &state.explicit_stop,
        &state.last_recorded_track_id,
        track,
        None,
    )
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

    let first = {
        let mut q = state.queue.lock().map_err(|e| e.to_string())?;
        q.set_queue(tracks, start_index, source, force_shuffle)
            .ok_or_else(|| "empty queue".to_string())?
    };
    persist_queue(&state.db, &state.queue);
    emit_queue(&app, &state.queue);
    sync_next_gapless_uri(state.audio.as_ref(), &state.queue, &state.replaygain_mode);

    start_track_playback(
        &app,
        state.audio.as_ref(),
        state.smtc.as_ref(),
        &state.cover_dir,
        &state.current_track,
        &state.replaygain_mode,
        &state.restored_position_ms,
        &state.explicit_stop,
        &state.last_recorded_track_id,
        first,
        None,
    )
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
    state: State<'_, AppState>,
    device_id: Option<String>,
) -> Result<(), String> {
    state
        .audio
        .select_output_device(device_id.as_deref())
        .map_err(|e| e.to_string())?;
    if let Ok(conn) = state.db.lock() {
        let _ = set_setting(&conn, "output_device_id", device_id.as_deref().unwrap_or(""));
    }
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
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let enabled = get_setting(&conn, "eq_enabled")
        .map_err(|e| e.to_string())?
        .map(|v| v == "true")
        .unwrap_or(false);
    let gains_db = get_setting(&conn, "eq_gains_json")
        .map_err(|e| e.to_string())?
        .and_then(|s| serde_json::from_str::<[f32; 10]>(&s).ok())
        .unwrap_or([0.0; 10]);
    let preset = get_setting(&conn, "eq_preset")
        .map_err(|e| e.to_string())?
        .unwrap_or_else(|| "Flat".to_string());
    Ok(EqSettingsPayload {
        enabled,
        gains_db,
        preset,
    })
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
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_enabled", if enabled { "true" } else { "false" })
        .map_err(|e| e.to_string())?;
    let json = serde_json::to_string(&gains_db).map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_gains_json", &json).map_err(|e| e.to_string())?;
    set_setting(&conn, "eq_preset", &preset).map_err(|e| e.to_string())?;
    Ok(())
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

    start_track_playback(
        &app,
        state.audio.as_ref(),
        state.smtc.as_ref(),
        &state.cover_dir,
        &state.current_track,
        &state.replaygain_mode,
        &state.restored_position_ms,
        &state.explicit_stop,
        &state.last_recorded_track_id,
        track,
        None,
    )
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
    let _ = app.emit("playback:state", payload);
    Ok(snap)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let db_path = data_dir.join("library.db");
            let cover_dir = data_dir.join("covers");
            let lyrics_dir = data_dir.join("lyrics");
            std::fs::create_dir_all(&cover_dir)?;
            std::fs::create_dir_all(&lyrics_dir)?;
            let conn = open_database(&db_path).map_err(|e| e.to_string())?;

            let auto_rescan = get_setting(&conn, "auto_rescan_on_launch")
                .ok()
                .flatten()
                .map(|v| v == "true")
                .unwrap_or(true);

            let (loaded_queue, restored_pos, volume, device_id) =
                load_queue_state(&conn).unwrap_or_else(|_| (QueueManager::default(), 0, 0.8, None));
            let restored_track = loaded_queue.current_track().cloned();

            let eq_enabled = get_setting(&conn, "eq_enabled")
                .ok()
                .flatten()
                .map(|v| v == "true")
                .unwrap_or(false);
            let eq_gains = get_setting(&conn, "eq_gains_json")
                .ok()
                .flatten()
                .and_then(|s| serde_json::from_str::<[f32; 10]>(&s).ok())
                .unwrap_or([0.0; 10]);
            let rg_mode = get_setting(&conn, "replaygain_mode")
                .ok()
                .flatten()
                .map(|s| ReplayGainMode::from_str(&s))
                .unwrap_or(ReplayGainMode::Track);

            let audio: Arc<dyn AudioBackend> = Arc::new(RustAudioEngine::new());
            let _ = audio.set_volume(volume);
            let _ = audio.set_eq_enabled(eq_enabled);
            let _ = audio.set_eq_bands(&eq_gains);
            if let Some(ref dev) = device_id {
                let _ = audio.select_output_device(Some(dev));
            }

            // Attach Windows SMTC to the main window HWND
            let (smtc_tx, smtc_rx) = mpsc::channel::<MediaControlAction>();
            let smtc: Arc<dyn MediaSessionBridge> =
                if let Some(win) = app.get_webview_window("main") {
                    if let Ok(handle) = win.window_handle() {
                        match handle.as_raw() {
                            RawWindowHandle::Win32(h) => {
                                let tx = smtc_tx.clone();
                                Arc::new(WindowsSmtcBridge::attach(
                                    h.hwnd.get() as isize,
                                    move |action| {
                                        let _ = tx.send(action);
                                    },
                                ))
                            }
                            _ => Arc::new(WindowsSmtcBridge::default()),
                        }
                    } else {
                        Arc::new(WindowsSmtcBridge::default())
                    }
                } else {
                    Arc::new(WindowsSmtcBridge::default())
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

            let db_arc = Arc::new(Mutex::new(conn));
            let queue_arc = Arc::new(Mutex::new(loaded_queue));
            let rg_mode_arc = Arc::new(Mutex::new(rg_mode));
            sync_next_gapless_uri(audio.as_ref(), &queue_arc, &rg_mode_arc);
            let current_track = Arc::new(Mutex::new(restored_track));
            let restored_position_ms = Arc::new(AtomicU64::new(restored_pos));
            let explicit_stop = Arc::new(AtomicBool::new(false));
            let last_recorded_track_id = Arc::new(AtomicI64::new(-1));

            let state = AppState {
                db: Arc::clone(&db_arc),
                db_path: db_path.clone(),
                cover_dir: cover_dir.clone(),
                lyrics_dir: lyrics_dir.clone(),
                scanning: Arc::new(AtomicBool::new(false)),
                audio: Arc::clone(&audio),
                smtc: Arc::clone(&smtc),
                queue: Arc::clone(&queue_arc),
                current_track: Arc::clone(&current_track),
                replaygain_mode: Arc::clone(&rg_mode_arc),
                restored_position_ms: Arc::clone(&restored_position_ms),
                explicit_stop: Arc::clone(&explicit_stop),
                last_recorded_track_id: Arc::clone(&last_recorded_track_id),
            };
            app.manage(state);

            // Handle hardware media keys / SMTC button presses off the WinRT callback thread
            let smtc_app = app.handle().clone();
            std::thread::Builder::new()
                .name("tonedeaf-smtc-actions".into())
                .spawn(move || {
                    while let Ok(action) = smtc_rx.recv() {
                        let st = smtc_app.state::<AppState>();
                        let _ = match action {
                            MediaControlAction::Play => do_resume(&smtc_app, &st),
                            MediaControlAction::Pause => do_pause(&smtc_app, &st),
                            MediaControlAction::Next => do_next(&smtc_app, &st),
                            MediaControlAction::Previous => do_prev(&smtc_app, &st),
                            MediaControlAction::Stop => do_stop(&smtc_app, &st),
                        };
                    }
                })?;

            // Playback event loop: 5 Hz position, natural EOF auto-advance, play history, periodic persistence
            let playback_handle = app.handle().clone();
            let smtc_loop = Arc::clone(&smtc);
            let cover_dir_loop = cover_dir.clone();
            let rg_mode_loop = Arc::clone(&rg_mode_arc);
            std::thread::Builder::new()
                .name("tonedeaf-playback-events".into())
                .spawn(move || {
                    let mut last_status = PlaybackStatus::Stopped;
                    let mut last_gapless_count = audio.gapless_transition_count();
                    let mut ticks_since_persist = 0u32;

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
                                let _ = playback_handle.emit("playback:state", payload);
                            }
                        }

                        let snap = audio.state();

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
                let handle = app.handle().clone();
                let scanning = Arc::clone(&app.state::<AppState>().scanning);
                if scanning
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    std::thread::spawn(move || {
                        if let Ok(mut scan_conn) = open_database(&db_path) {
                            let scanner = WindowsStorageScanner;
                            if let Ok(summary) =
                                scan_library(&mut scan_conn, &scanner, &cover_dir, |progress| {
                                    let _ = handle.emit("library:scan_progress", progress);
                                })
                            {
                                let _ = handle.emit("library:updated", summary);
                            }
                        }
                        scanning.store(false, Ordering::SeqCst);
                    });
                }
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
                let _ = state.audio.stop();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            set_auto_rescan,
            cmd_get_theme_settings,
            cmd_set_theme_settings,
            cmd_get_album_accent,
            cmd_list_folders,
            cmd_add_folder,
            cmd_remove_folder,
            cmd_start_scan,
            cmd_get_albums,
            cmd_get_album_detail,
            cmd_get_artists,
            cmd_get_artist_detail,
            cmd_get_tracks,
            cmd_get_home_feed,
            cmd_get_lyrics,
            cmd_fetch_online_lyrics,
            cmd_toggle_favourite,
            cmd_search_library,
            cmd_get_history,
            cmd_list_playlists,
            cmd_create_playlist,
            cmd_rename_playlist,
            cmd_delete_playlist,
            cmd_get_playlist_detail,
            cmd_add_tracks_to_playlist,
            cmd_remove_playlist_track,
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
            cmd_player_get_replaygain_mode,
            cmd_player_set_replaygain_mode,
            cmd_queue_get,
            cmd_queue_play_next,
            cmd_queue_add,
            cmd_queue_play_at,
            cmd_queue_remove,
            cmd_queue_move,
            cmd_queue_clear,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
