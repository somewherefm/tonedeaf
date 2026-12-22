use crate::library::{extract_artwork_accent, normalize_path, now_unix_secs, ArtworkAccent};
use crate::playback::{QueueManager, RepeatMode};
use crate::traits::CoreError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MusicFolder {
    pub id: i64,
    pub path: String,
    pub last_scanned_at: Option<i64>,
    pub source_kind: String,
    pub remote_id: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumSummary {
    pub id: i64,
    pub title: String,
    pub artist_id: i64,
    pub artist: String,
    pub year: Option<i32>,
    pub cover_hash: Option<String>,
    pub track_count: i64,
    pub total_duration_ms: i64,
    pub source_kind: String,
    pub is_pinned_offline: bool,
    #[serde(default)]
    pub play_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistSummary {
    pub id: i64,
    pub name: String,
    pub album_count: i64,
    pub track_count: i64,
    pub cover_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryTrack {
    pub id: i64,
    pub album_id: i64,
    pub artist_id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: Option<String>,
    pub codec: String,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub duration_ms: u64,
    pub cover_hash: Option<String>,
    pub play_count: i64,
    pub is_favourite: bool,
    pub replaygain_track_db: Option<f64>,
    pub replaygain_track_peak: Option<f64>,
    pub replaygain_album_db: Option<f64>,
    pub replaygain_album_peak: Option<f64>,
    pub source_kind: String,
    pub remote_id: Option<String>,
    pub cache_state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumDetail {
    pub album: AlbumSummary,
    pub tracks: Vec<LibraryTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistDetail {
    pub artist: ArtistSummary,
    pub albums: Vec<AlbumSummary>,
    pub tracks: Vec<LibraryTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResults {
    pub albums: Vec<AlbumSummary>,
    pub artists: Vec<ArtistSummary>,
    pub tracks: Vec<LibraryTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistSummary {
    pub id: i64,
    pub name: String,
    pub track_count: i64,
    pub total_duration_ms: i64,
    pub cover_hash: Option<String>,
    pub has_custom_cover: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistDetail {
    pub playlist: PlaylistSummary,
    pub tracks: Vec<LibraryTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub history_id: i64,
    pub played_at: i64,
    pub track: LibraryTrack,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryStats {
    pub total_tracks: i64,
    pub total_albums: i64,
    pub total_artists: i64,
    pub total_duration_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnparsableFile {
    pub id: i64,
    pub path: String,
    pub reason: String,
    pub detected_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyPlayCount {
    pub date: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistPlayStat {
    pub artist_id: i64,
    pub name: String,
    pub plays: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListeningStats {
    pub total_plays: i64,
    pub total_listening_ms: i64,
    pub daily_counts: Vec<DailyPlayCount>,
    pub hourly_counts: [i64; 24],
    pub weekday_counts: [i64; 7],
    pub top_artists: Vec<ArtistPlayStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeFeed {
    pub stats: LibraryStats,
    pub recently_added_albums: Vec<AlbumSummary>,
    pub heavy_rotation_albums: Vec<AlbumSummary>,
    pub recently_played_tracks: Vec<LibraryTrack>,
    pub most_played_tracks: Vec<LibraryTrack>,
}

pub fn open_database(db_path: &Path) -> Result<Connection, CoreError> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| CoreError::Storage(format!("failed to create db dir: {e}")))?;
    }
    let conn = Connection::open(db_path)?;
    init_schema(&conn)?;
    Ok(conn)
}

pub fn init_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;
        PRAGMA synchronous = NORMAL;

        CREATE TABLE IF NOT EXISTS music_folders (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            path TEXT NOT NULL,
            path_norm TEXT NOT NULL UNIQUE,
            last_scanned_at INTEGER,
            source_kind TEXT NOT NULL DEFAULT 'local',
            remote_id TEXT,
            display_name TEXT,
            changes_page_token TEXT
        );

        CREATE TABLE IF NOT EXISTS artists (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            name_norm TEXT NOT NULL UNIQUE,
            sort_name TEXT NOT NULL,
            cover_hash TEXT
        );

        CREATE TABLE IF NOT EXISTS albums (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            title_norm TEXT NOT NULL,
            artist_id INTEGER NOT NULL REFERENCES artists(id) ON DELETE CASCADE,
            year INTEGER,
            cover_hash TEXT,
            accent_palette_json TEXT,
            is_compilation INTEGER NOT NULL DEFAULT 0,
            UNIQUE(title_norm, artist_id)
        );

        CREATE TABLE IF NOT EXISTS tracks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER NOT NULL REFERENCES music_folders(id) ON DELETE CASCADE,
            album_id INTEGER NOT NULL REFERENCES albums(id) ON DELETE CASCADE,
            artist_id INTEGER NOT NULL REFERENCES artists(id) ON DELETE CASCADE,
            path TEXT NOT NULL,
            path_norm TEXT NOT NULL UNIQUE,
            file_size INTEGER NOT NULL,
            mtime INTEGER NOT NULL,
            is_missing INTEGER NOT NULL DEFAULT 0,
            missing_since INTEGER,
            title TEXT NOT NULL,
            genre TEXT,
            codec TEXT NOT NULL,
            bitrate_kbps INTEGER,
            sample_rate INTEGER,
            channels INTEGER,
            track_number INTEGER,
            disc_number INTEGER,
            duration_ms INTEGER NOT NULL DEFAULT 0,
            replaygain_track_db REAL,
            replaygain_track_peak REAL,
            replaygain_album_db REAL,
            replaygain_album_peak REAL,
            play_count INTEGER NOT NULL DEFAULT 0,
            is_favourite INTEGER NOT NULL DEFAULT 0,
            added_at INTEGER NOT NULL,
            source_kind TEXT NOT NULL DEFAULT 'local',
            remote_id TEXT,
            remote_md5 TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album_id);
        CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist_id);
        CREATE INDEX IF NOT EXISTS idx_tracks_missing ON tracks(is_missing);
        CREATE INDEX IF NOT EXISTS idx_tracks_favourite ON tracks(is_favourite);

        CREATE VIRTUAL TABLE IF NOT EXISTS tracks_fts USING fts5(
            title,
            artist_name,
            album_title,
            genre,
            tokenize = 'unicode61'
        );

        CREATE TABLE IF NOT EXISTS playlists (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            cover_hash TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS playlist_tracks (
            playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
            position INTEGER NOT NULL,
            track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
            PRIMARY KEY (playlist_id, position)
        );

        CREATE TABLE IF NOT EXISTS play_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
            played_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS queue_items (
            position INTEGER PRIMARY KEY,
            track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
            shuffle_order INTEGER
        );

        CREATE TABLE IF NOT EXISTS app_state (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS unparsable_files (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            path TEXT NOT NULL,
            path_norm TEXT NOT NULL UNIQUE,
            reason TEXT NOT NULL,
            detected_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS track_lyrics_prefs (
            track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
            offset_ms INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS radio_favourites (
            stationuuid TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            country TEXT NOT NULL DEFAULT '',
            tags TEXT NOT NULL DEFAULT '',
            favicon TEXT NOT NULL DEFAULT '',
            last_url TEXT NOT NULL DEFAULT '',
            bitrate INTEGER NOT NULL DEFAULT 0,
            codec TEXT NOT NULL DEFAULT '',
            unavailable INTEGER NOT NULL DEFAULT 0,
            added_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS radio_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            stationuuid TEXT NOT NULL,
            name TEXT NOT NULL,
            country TEXT NOT NULL DEFAULT '',
            tags TEXT NOT NULL DEFAULT '',
            stream_title TEXT,
            played_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS cloud_cache_entries (
            remote_id TEXT PRIMARY KEY,
            source_kind TEXT NOT NULL,
            file_size INTEGER NOT NULL,
            cached_bytes INTEGER NOT NULL DEFAULT 0,
            is_complete INTEGER NOT NULL DEFAULT 0,
            is_pinned INTEGER NOT NULL DEFAULT 0,
            local_path TEXT NOT NULL,
            last_accessed_at INTEGER NOT NULL
        );

        PRAGMA user_version = 5;
        ",
    )?;
    ensure_table_column(conn, "artists", "cover_hash", "TEXT")?;
    ensure_table_column(
        conn,
        "music_folders",
        "source_kind",
        "TEXT NOT NULL DEFAULT 'local'",
    )?;
    ensure_table_column(conn, "music_folders", "remote_id", "TEXT")?;
    ensure_table_column(conn, "music_folders", "display_name", "TEXT")?;
    ensure_table_column(conn, "music_folders", "changes_page_token", "TEXT")?;
    ensure_table_column(
        conn,
        "tracks",
        "source_kind",
        "TEXT NOT NULL DEFAULT 'local'",
    )?;
    ensure_table_column(conn, "tracks", "remote_id", "TEXT")?;
    ensure_table_column(conn, "tracks", "remote_md5", "TEXT")?;
    ensure_table_column(conn, "playlists", "cover_hash", "TEXT")?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_tracks_remote ON tracks(source_kind, remote_id)",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_tracks_dedup ON tracks(album_id, source_kind, is_missing, file_size)",
        [],
    )?;
    normalize_existing_album_artists(conn)?;
    Ok(())
}

const NOT_SHADOWED_BY_LOCAL_SQL: &str = "NOT (
    t.source_kind = 'gdrive'
    AND EXISTS (
        SELECT 1 FROM tracks loc
        WHERE loc.source_kind = 'local'
          AND loc.is_missing = 0
          AND loc.album_id = t.album_id
          AND LOWER(TRIM(loc.title)) = LOWER(TRIM(t.title))
          AND (
              (loc.file_size > 0 AND loc.file_size = t.file_size)
              OR (
                  COALESCE(loc.disc_number, 1) = COALESCE(t.disc_number, 1)
                  AND COALESCE(loc.track_number, -1) = COALESCE(t.track_number, -1)
                  AND loc.duration_ms > 0 AND t.duration_ms > 0
                  AND ABS(loc.duration_ms - t.duration_ms) <= 2000
              )
          )
    )
)";

fn ensure_table_column(
    conn: &Connection,
    table: &str,
    col_name: &str,
    col_def: &str,
) -> Result<(), CoreError> {
    let pragma = format!("PRAGMA table_info({table})");
    let mut stmt = conn.prepare(&pragma)?;
    let cols = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    if !cols.iter().any(|c| c == col_name) {
        let alter = format!("ALTER TABLE {table} ADD COLUMN {col_name} {col_def}");
        conn.execute(&alter, [])?;
    }
    Ok(())
}

fn normalize_existing_album_artists(conn: &Connection) -> Result<(), CoreError> {
    let mut stmt = conn.prepare(
        "SELECT al.id, al.title_norm, al.artist_id, ar.name, al.cover_hash
         FROM albums al
         JOIN artists ar ON ar.id = al.artist_id",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    for (album_id, title_norm, old_artist_id, artist_name, cover_hash) in rows {
        let main_name = crate::library::extract_main_artist(&artist_name);
        if crate::library::normalize_key(&main_name) == crate::library::normalize_key(&artist_name) {
            continue;
        }
        let main_artist_id = crate::library::ensure_artist(conn, &main_name)?;
        if main_artist_id == old_artist_id {
            continue;
        }

        let existing_target: Option<(i64, Option<String>)> = conn
            .query_row(
                "SELECT id, cover_hash FROM albums WHERE title_norm = ?1 AND artist_id = ?2",
                params![title_norm, main_artist_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        if let Some((target_id, target_cover)) = existing_target {
            if target_id != album_id {
                conn.execute(
                    "UPDATE tracks SET album_id = ?1 WHERE album_id = ?2",
                    params![target_id, album_id],
                )?;
                if target_cover.is_none() && cover_hash.is_some() {
                    conn.execute(
                        "UPDATE albums SET cover_hash = ?1 WHERE id = ?2",
                        params![cover_hash, target_id],
                    )?;
                }
                conn.execute("DELETE FROM albums WHERE id = ?1", [album_id])?;
            }
        } else {
            conn.execute(
                "UPDATE albums SET artist_id = ?1 WHERE id = ?2",
                params![main_artist_id, album_id],
            )?;
        }
    }

    Ok(())
}

pub fn list_folders(conn: &Connection) -> Result<Vec<MusicFolder>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, path, last_scanned_at, source_kind, remote_id, display_name
         FROM music_folders ORDER BY id ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(MusicFolder {
            id: r.get(0)?,
            path: r.get(1)?,
            last_scanned_at: r.get(2)?,
            source_kind: r.get(3)?,
            remote_id: r.get(4)?,
            display_name: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn add_folder(conn: &Connection, path: &str) -> Result<MusicFolder, CoreError> {
    let path_norm = normalize_path(path);
    conn.execute(
        "INSERT OR IGNORE INTO music_folders (path, path_norm, source_kind) VALUES (?1, ?2, 'local')",
        params![path, path_norm],
    )?;
    let row = conn.query_row(
        "SELECT id, path, last_scanned_at, source_kind, remote_id, display_name
         FROM music_folders WHERE path_norm = ?1",
        [&path_norm],
        |r| {
            Ok(MusicFolder {
                id: r.get(0)?,
                path: r.get(1)?,
                last_scanned_at: r.get(2)?,
                source_kind: r.get(3)?,
                remote_id: r.get(4)?,
                display_name: r.get(5)?,
            })
        },
    )?;
    Ok(row)
}

pub fn add_gdrive_folder(
    conn: &Connection,
    remote_id: &str,
    display_name: &str,
) -> Result<MusicFolder, CoreError> {
    let clean_id = remote_id.trim();
    if clean_id.is_empty() {
        return Err(CoreError::Storage("Google Drive folder id cannot be empty".into()));
    }
    let clean_name = display_name.trim();
    let label = if clean_name.is_empty() {
        "Google Drive".to_string()
    } else {
        clean_name.to_string()
    };
    let virtual_path = format!("gdrive://{clean_id}");
    conn.execute(
        "INSERT INTO music_folders (path, path_norm, source_kind, remote_id, display_name)
         VALUES (?1, ?1, 'gdrive', ?2, ?3)
         ON CONFLICT(path_norm) DO UPDATE SET display_name = excluded.display_name",
        params![virtual_path, clean_id, label],
    )?;
    let row = conn.query_row(
        "SELECT id, path, last_scanned_at, source_kind, remote_id, display_name
         FROM music_folders WHERE path_norm = ?1",
        [&virtual_path],
        |r| {
            Ok(MusicFolder {
                id: r.get(0)?,
                path: r.get(1)?,
                last_scanned_at: r.get(2)?,
                source_kind: r.get(3)?,
                remote_id: r.get(4)?,
                display_name: r.get(5)?,
            })
        },
    )?;
    Ok(row)
}

pub fn remove_all_gdrive_folders(conn: &Connection) -> Result<usize, CoreError> {
    let mut stmt = conn.prepare("SELECT id FROM music_folders WHERE source_kind = 'gdrive'")?;
    let ids = stmt
        .query_map([], |r| r.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);
    let count = ids.len();
    for id in ids {
        remove_folder(conn, id)?;
    }
    Ok(count)
}

pub fn get_cloud_cache_stats(conn: &Connection) -> Result<(u64, u64), CoreError> {
    let row = conn.query_row(
        "SELECT COALESCE(SUM(cached_bytes), 0),
                COALESCE(SUM(CASE WHEN is_pinned = 1 THEN cached_bytes ELSE 0 END), 0)
         FROM cloud_cache_entries",
        [],
        |r| Ok((r.get::<_, i64>(0)?.max(0) as u64, r.get::<_, i64>(1)?.max(0) as u64)),
    )?;
    Ok(row)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudCacheEntry {
    pub remote_id: String,
    pub source_kind: String,
    pub file_size: u64,
    pub cached_bytes: u64,
    pub is_complete: bool,
    pub is_pinned: bool,
    pub local_path: String,
    pub last_accessed_at: i64,
}

fn codec_to_extension(codec: &str) -> String {
    match codec.trim().to_ascii_lowercase().as_str() {
        "alac" | "aac" | "mp4" => "m4a".to_string(),
        "vorbis" => "ogg".to_string(),
        "" => "flac".to_string(),
        other => other.to_string(),
    }
}

pub fn get_cloud_cache_entry(
    conn: &Connection,
    remote_id: &str,
) -> Result<Option<CloudCacheEntry>, CoreError> {
    conn.query_row(
        "SELECT remote_id, source_kind, file_size, cached_bytes, is_complete, is_pinned, local_path, last_accessed_at
         FROM cloud_cache_entries
         WHERE remote_id = ?1",
        [remote_id],
        |r| {
            Ok(CloudCacheEntry {
                remote_id: r.get(0)?,
                source_kind: r.get(1)?,
                file_size: r.get::<_, i64>(2)?.max(0) as u64,
                cached_bytes: r.get::<_, i64>(3)?.max(0) as u64,
                is_complete: r.get::<_, i64>(4)? != 0,
                is_pinned: r.get::<_, i64>(5)? != 0,
                local_path: r.get(6)?,
                last_accessed_at: r.get(7)?,
            })
        },
    )
    .optional()
    .map_err(Into::into)
}

pub fn get_gdrive_track_stream_meta(
    conn: &Connection,
    remote_id: &str,
) -> Result<Option<(u64, String)>, CoreError> {
    conn.query_row(
        "SELECT file_size, codec
         FROM tracks
         WHERE remote_id = ?1 AND source_kind = 'gdrive'
         LIMIT 1",
        [remote_id],
        |r| {
            let size = r.get::<_, i64>(0)?.max(0) as u64;
            let codec: String = r.get(1)?;
            Ok((size, codec_to_extension(&codec)))
        },
    )
    .optional()
    .map_err(Into::into)
}

#[allow(clippy::too_many_arguments)]
pub fn upsert_cloud_cache_entry(
    conn: &Connection,
    remote_id: &str,
    source_kind: &str,
    file_size: u64,
    cached_bytes: u64,
    is_complete: bool,
    local_path: &str,
    accessed_at: i64,
) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO cloud_cache_entries (
            remote_id, source_kind, file_size, cached_bytes, is_complete, is_pinned, local_path, last_accessed_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)
         ON CONFLICT(remote_id) DO UPDATE SET
            source_kind = excluded.source_kind,
            file_size = excluded.file_size,
            cached_bytes = excluded.cached_bytes,
            is_complete = MAX(cloud_cache_entries.is_complete, excluded.is_complete),
            local_path = excluded.local_path,
            last_accessed_at = excluded.last_accessed_at",
        params![
            remote_id,
            source_kind,
            file_size as i64,
            cached_bytes as i64,
            i32::from(is_complete),
            local_path,
            accessed_at,
        ],
    )?;
    Ok(())
}

pub fn touch_cloud_cache_entry(
    conn: &Connection,
    remote_id: &str,
    accessed_at: i64,
) -> Result<(), CoreError> {
    conn.execute(
        "UPDATE cloud_cache_entries SET last_accessed_at = ?2 WHERE remote_id = ?1",
        params![remote_id, accessed_at],
    )?;
    Ok(())
}

pub fn evict_cloud_cache_lru(
    conn: &Connection,
    limit_bytes: u64,
    keep_remote_ids: &[&str],
) -> Result<Vec<String>, CoreError> {
    if limit_bytes == 0 {
        return Ok(Vec::new());
    }
    let (mut total_bytes, _) = get_cloud_cache_stats(conn)?;
    if total_bytes <= limit_bytes {
        return Ok(Vec::new());
    }

    let mut stmt = conn.prepare(
        "SELECT remote_id, cached_bytes, local_path
         FROM cloud_cache_entries
         WHERE is_pinned = 0
         ORDER BY last_accessed_at ASC, remote_id ASC",
    )?;
    let candidates: Vec<(String, u64, String)> = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?.max(0) as u64,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    let mut evicted_paths = Vec::new();
    for (remote_id, cached_bytes, local_path) in candidates {
        if total_bytes <= limit_bytes {
            break;
        }
        if keep_remote_ids.iter().any(|id| *id == remote_id) {
            continue;
        }
        conn.execute("DELETE FROM cloud_cache_entries WHERE remote_id = ?1", [&remote_id])?;
        total_bytes = total_bytes.saturating_sub(cached_bytes);
        evicted_paths.push(local_path);
    }

    Ok(evicted_paths)
}

pub fn set_cloud_cache_pinned(
    conn: &Connection,
    remote_id: &str,
    pinned: bool,
) -> Result<(), CoreError> {
    conn.execute(
        "UPDATE cloud_cache_entries SET is_pinned = ?2 WHERE remote_id = ?1",
        params![remote_id, i32::from(pinned)],
    )?;
    Ok(())
}

pub fn clear_cloud_cache_entries(
    conn: &Connection,
    include_pinned: bool,
    keep_remote_ids: &[&str],
) -> Result<Vec<String>, CoreError> {
    let sql = if include_pinned {
        "SELECT remote_id, local_path FROM cloud_cache_entries"
    } else {
        "SELECT remote_id, local_path FROM cloud_cache_entries WHERE is_pinned = 0"
    };
    let mut stmt = conn.prepare(sql)?;
    let candidates: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    let mut deleted_paths = Vec::new();
    for (remote_id, local_path) in candidates {
        if keep_remote_ids.iter().any(|id| *id == remote_id) {
            continue;
        }
        conn.execute("DELETE FROM cloud_cache_entries WHERE remote_id = ?1", [&remote_id])?;
        deleted_paths.push(local_path);
    }
    Ok(deleted_paths)
}

pub fn list_album_gdrive_remote_ids(
    conn: &Connection,
    album_id: i64,
) -> Result<Vec<(String, String)>, CoreError> {
    let sql = format!(
        "SELECT t.remote_id, t.title
         FROM tracks t
         WHERE t.album_id = ?1
           AND t.source_kind = 'gdrive'
           AND t.is_missing = 0
           AND t.remote_id IS NOT NULL
           AND {NOT_SHADOWED_BY_LOCAL_SQL}
         ORDER BY COALESCE(t.disc_number, 1), COALESCE(t.track_number, 9999), t.title"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map([album_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn remove_folder(conn: &Connection, folder_id: i64) -> Result<(), CoreError> {
    conn.execute(
        "DELETE FROM tracks_fts WHERE rowid IN (SELECT id FROM tracks WHERE folder_id = ?1)",
        [folder_id],
    )?;
    conn.execute("DELETE FROM music_folders WHERE id = ?1", [folder_id])?;
    conn.execute(
        "DELETE FROM albums WHERE id NOT IN (SELECT DISTINCT album_id FROM tracks)",
        [],
    )?;
    conn.execute(
        "DELETE FROM artists WHERE id NOT IN (SELECT DISTINCT artist_id FROM tracks)
         AND id NOT IN (SELECT DISTINCT artist_id FROM albums)",
        [],
    )?;
    Ok(())
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, CoreError> {
    Ok(conn
        .query_row("SELECT value FROM app_state WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO app_state (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn map_album_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<AlbumSummary> {
    Ok(AlbumSummary {
        id: r.get(0)?,
        title: r.get(1)?,
        artist_id: r.get(2)?,
        artist: r.get(3)?,
        year: r.get(4)?,
        cover_hash: r.get(5)?,
        track_count: r.get(6)?,
        total_duration_ms: r.get(7)?,
        source_kind: r.get(8)?,
        is_pinned_offline: r.get::<_, i64>(9)? != 0,
        play_count: r.get::<_, i64>(10).unwrap_or(0),
    })
}

pub fn get_albums(
    conn: &Connection,
    offset: i64,
    limit: i64,
    sort: &str,
) -> Result<Vec<AlbumSummary>, CoreError> {
    let order_clause = match sort {
        "artist" => "ar.name_norm ASC, al.title_norm ASC",
        "year" => "COALESCE(al.year, 0) DESC, al.title_norm ASC",
        "recent" => "MAX(t.added_at) DESC, al.title_norm ASC",
        _ => "al.title_norm ASC",
    };

    let sql = format!(
        "SELECT al.id, al.title, al.artist_id, ar.name, al.year, al.cover_hash,
                COUNT(t.id) AS track_count, COALESCE(SUM(t.duration_ms), 0) AS total_duration_ms,
                CASE
                    WHEN COUNT(DISTINCT t.source_kind) > 1 THEN 'mixed'
                    ELSE COALESCE(MAX(t.source_kind), 'local')
                END AS source_kind,
                CASE
                    WHEN SUM(CASE WHEN t.source_kind != 'local' THEN 1 ELSE 0 END) > 0
                     AND SUM(CASE WHEN t.source_kind != 'local' AND NOT (COALESCE(cce.is_pinned, 0) = 1 AND COALESCE(cce.is_complete, 0) = 1) THEN 1 ELSE 0 END) = 0
                    THEN 1
                    ELSE 0
                END AS is_pinned_offline,
                COALESCE(SUM(t.play_count), 0) AS play_count
         FROM albums al
         JOIN artists ar ON ar.id = al.artist_id
         JOIN tracks t ON t.album_id = al.id AND t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         GROUP BY al.id
         ORDER BY {order_clause}
         LIMIT ?1 OFFSET ?2"
    );

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![limit, offset], map_album_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn map_track_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<LibraryTrack> {
    Ok(LibraryTrack {
        id: r.get(0)?,
        album_id: r.get(1)?,
        artist_id: r.get(2)?,
        path: r.get(3)?,
        title: r.get(4)?,
        artist: r.get(5)?,
        album: r.get(6)?,
        genre: r.get(7)?,
        codec: r.get(8)?,
        bitrate_kbps: r.get(9)?,
        sample_rate: r.get(10)?,
        channels: r.get(11)?,
        track_number: r.get(12)?,
        disc_number: r.get(13)?,
        duration_ms: r.get::<_, i64>(14)?.max(0) as u64,
        cover_hash: r.get(15)?,
        play_count: r.get(16)?,
        is_favourite: r.get::<_, i64>(17)? != 0,
        replaygain_track_db: r.get(18)?,
        replaygain_track_peak: r.get(19)?,
        replaygain_album_db: r.get(20)?,
        replaygain_album_peak: r.get(21)?,
        source_kind: r.get(22)?,
        remote_id: r.get(23)?,
        cache_state: r.get(24)?,
    })
}

pub fn get_album_detail(conn: &Connection, album_id: i64) -> Result<Option<AlbumDetail>, CoreError> {
    let album_sql = format!(
        "SELECT al.id, al.title, al.artist_id, ar.name, al.year, al.cover_hash,
                COUNT(t.id) AS track_count, COALESCE(SUM(t.duration_ms), 0),
                CASE
                    WHEN COUNT(DISTINCT t.source_kind) > 1 THEN 'mixed'
                    ELSE COALESCE(MAX(t.source_kind), 'local')
                END AS source_kind,
                CASE
                    WHEN SUM(CASE WHEN t.source_kind != 'local' THEN 1 ELSE 0 END) > 0
                     AND SUM(CASE WHEN t.source_kind != 'local' AND NOT (COALESCE(cce.is_pinned, 0) = 1 AND COALESCE(cce.is_complete, 0) = 1) THEN 1 ELSE 0 END) = 0
                    THEN 1
                    ELSE 0
                END AS is_pinned_offline,
                COALESCE(SUM(t.play_count), 0) AS play_count
         FROM albums al
         JOIN artists ar ON ar.id = al.artist_id
         LEFT JOIN tracks t ON t.album_id = al.id AND t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         WHERE al.id = ?1
         GROUP BY al.id"
    );
    let album = conn
        .query_row(&album_sql, [album_id], map_album_row)
        .optional()?;

    let Some(album) = album else {
        return Ok(None);
    };

    let tracks_sql = format!(
        "SELECT t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM tracks t
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         WHERE t.album_id = ?1 AND t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         ORDER BY COALESCE(t.disc_number, 1) ASC, COALESCE(t.track_number, 9999) ASC, t.title ASC"
    );
    let mut stmt = conn.prepare(&tracks_sql)?;
    let tracks = stmt
        .query_map([album_id], map_track_row)?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Some(AlbumDetail { album, tracks }))
}

pub fn get_artists(
    conn: &Connection,
    offset: i64,
    limit: i64,
) -> Result<Vec<ArtistSummary>, CoreError> {
    let sql = format!(
        "SELECT ar.id, ar.name,
                COUNT(DISTINCT al.id) AS album_count,
                COUNT(t.id) AS track_count,
                COALESCE(ar.cover_hash, MAX(al.cover_hash)) AS cover_hash
         FROM artists ar
         JOIN albums al ON al.artist_id = ar.id
         JOIN tracks t ON t.album_id = al.id AND t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         GROUP BY ar.id
         ORDER BY ar.name_norm ASC
         LIMIT ?1 OFFSET ?2"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![limit, offset], |r| {
        Ok(ArtistSummary {
            id: r.get(0)?,
            name: r.get(1)?,
            album_count: r.get(2)?,
            track_count: r.get(3)?,
            cover_hash: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_artist_detail(
    conn: &Connection,
    artist_id: i64,
) -> Result<Option<ArtistDetail>, CoreError> {
    let artist_sql = format!(
        "SELECT ar.id, ar.name,
                COUNT(DISTINCT al.id) AS album_count,
                COUNT(t.id) AS track_count,
                COALESCE(ar.cover_hash, MAX(al.cover_hash)) AS cover_hash
         FROM artists ar
         LEFT JOIN albums al ON al.artist_id = ar.id
         LEFT JOIN tracks t ON t.album_id = al.id AND t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         WHERE ar.id = ?1
         GROUP BY ar.id"
    );
    let artist = conn
        .query_row(&artist_sql, [artist_id], |r| {
            Ok(ArtistSummary {
                id: r.get(0)?,
                name: r.get(1)?,
                album_count: r.get(2)?,
                track_count: r.get(3)?,
                cover_hash: r.get(4)?,
            })
        })
        .optional()?;

    let Some(artist) = artist else {
        return Ok(None);
    };

    let album_sql = format!(
        "SELECT al.id, al.title, al.artist_id, ar.name, al.year, al.cover_hash,
                COUNT(t.id) AS track_count, COALESCE(SUM(t.duration_ms), 0),
                CASE
                    WHEN COUNT(DISTINCT t.source_kind) > 1 THEN 'mixed'
                    ELSE COALESCE(MAX(t.source_kind), 'local')
                END AS source_kind,
                CASE
                    WHEN SUM(CASE WHEN t.source_kind != 'local' THEN 1 ELSE 0 END) > 0
                     AND SUM(CASE WHEN t.source_kind != 'local' AND NOT (COALESCE(cce.is_pinned, 0) = 1 AND COALESCE(cce.is_complete, 0) = 1) THEN 1 ELSE 0 END) = 0
                    THEN 1
                    ELSE 0
                END AS is_pinned_offline,
                COALESCE(SUM(t.play_count), 0) AS play_count
         FROM albums al
         JOIN artists ar ON ar.id = al.artist_id
         JOIN tracks t ON t.album_id = al.id AND t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         WHERE al.artist_id = ?1
         GROUP BY al.id
         ORDER BY COALESCE(al.year, 0) DESC, al.title_norm ASC"
    );
    let mut album_stmt = conn.prepare(&album_sql)?;
    let albums = album_stmt
        .query_map([artist_id], map_album_row)?
        .collect::<Result<Vec<_>, _>>()?;

    let track_sql = format!(
        "SELECT t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM tracks t
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         WHERE (al.artist_id = ?1 OR t.artist_id = ?1) AND t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         ORDER BY al.title_norm ASC, COALESCE(t.disc_number, 1) ASC, COALESCE(t.track_number, 9999) ASC, t.title ASC"
    );
    let mut track_stmt = conn.prepare(&track_sql)?;
    let tracks = track_stmt
        .query_map([artist_id], map_track_row)?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Some(ArtistDetail {
        artist,
        albums,
        tracks,
    }))
}

pub fn get_tracks(
    conn: &Connection,
    offset: i64,
    limit: i64,
    only_favourites: bool,
    sort_by: &str,
    sort_dir: &str,
) -> Result<Vec<LibraryTrack>, CoreError> {
    let where_clause = if only_favourites {
        format!("WHERE t.is_missing = 0 AND t.is_favourite = 1 AND {NOT_SHADOWED_BY_LOCAL_SQL}")
    } else {
        format!("WHERE t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}")
    };
    let dir = if sort_dir.eq_ignore_ascii_case("desc") {
        "DESC"
    } else {
        "ASC"
    };
    let order_expr = match sort_by {
        "artist" => format!("ar.name COLLATE NOCASE {dir}, al.title COLLATE NOCASE ASC, t.title COLLATE NOCASE ASC"),
        "album" => format!("al.title COLLATE NOCASE {dir}, COALESCE(t.disc_number, 1) ASC, COALESCE(t.track_number, 9999) ASC"),
        "codec" => format!("t.codec COLLATE NOCASE {dir}, t.title COLLATE NOCASE ASC"),
        "play_count" => format!("t.play_count {dir}, t.title COLLATE NOCASE ASC"),
        "duration" => format!("t.duration_ms {dir}, t.title COLLATE NOCASE ASC"),
        _ => format!("t.title COLLATE NOCASE {dir}, ar.name COLLATE NOCASE ASC"),
    };
    let sql = format!(
        "SELECT t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM tracks t
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         {where_clause}
         ORDER BY {order_expr}
         LIMIT ?1 OFFSET ?2"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![limit, offset], map_track_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn get_home_feed(conn: &Connection) -> Result<HomeFeed, CoreError> {
    let stats_sql = format!(
        "SELECT COUNT(t.id), COUNT(DISTINCT t.album_id), COUNT(DISTINCT al.artist_id), COALESCE(SUM(t.duration_ms), 0)
         FROM tracks t
         JOIN albums al ON al.id = t.album_id
         WHERE t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}"
    );
    let stats = conn.query_row(&stats_sql, [], |r| {
        Ok(LibraryStats {
            total_tracks: r.get(0)?,
            total_albums: r.get(1)?,
            total_artists: r.get(2)?,
            total_duration_ms: r.get(3)?,
        })
    })?;

    let recently_added_albums = get_albums(conn, 0, 12, "recent")?;

    let heavy_sql = format!(
        "SELECT al.id, al.title, al.artist_id, ar.name, al.year, al.cover_hash,
                COUNT(t.id) AS track_count, COALESCE(SUM(t.duration_ms), 0) AS total_duration_ms,
                CASE
                    WHEN COUNT(DISTINCT t.source_kind) > 1 THEN 'mixed'
                    ELSE COALESCE(MAX(t.source_kind), 'local')
                END AS source_kind,
                CASE
                    WHEN SUM(CASE WHEN t.source_kind != 'local' THEN 1 ELSE 0 END) > 0
                     AND SUM(CASE WHEN t.source_kind != 'local' AND NOT (COALESCE(cce.is_pinned, 0) = 1 AND COALESCE(cce.is_complete, 0) = 1) THEN 1 ELSE 0 END) = 0
                    THEN 1
                    ELSE 0
                END AS is_pinned_offline,
                COALESCE(SUM(t.play_count), 0) AS play_count
         FROM albums al
         JOIN artists ar ON ar.id = al.artist_id
         JOIN tracks t ON t.album_id = al.id AND t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         GROUP BY al.id
         HAVING SUM(t.play_count) > 0
         ORDER BY SUM(t.play_count) DESC, al.title_norm ASC
         LIMIT 12"
    );
    let mut heavy_stmt = conn.prepare(&heavy_sql)?;
    let heavy_rotation_albums = heavy_stmt
        .query_map([], map_album_row)?
        .collect::<Result<Vec<_>, _>>()?;

    let mut recent_tracks_stmt = conn.prepare(
        "SELECT t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM play_history h
         JOIN tracks t ON t.id = h.track_id AND t.is_missing = 0
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         GROUP BY t.id
         ORDER BY MAX(h.played_at) DESC, MAX(h.id) DESC
         LIMIT 10",
    )?;
    let recently_played_tracks = recent_tracks_stmt
        .query_map([], map_track_row)?
        .collect::<Result<Vec<_>, _>>()?;

    let most_sql = format!(
        "SELECT t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM tracks t
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         WHERE t.is_missing = 0 AND t.play_count > 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         ORDER BY t.play_count DESC, t.title COLLATE NOCASE ASC
         LIMIT 10"
    );
    let mut most_stmt = conn.prepare(&most_sql)?;
    let most_played_tracks = most_stmt
        .query_map([], map_track_row)?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(HomeFeed {
        stats,
        recently_added_albums,
        heavy_rotation_albums,
        recently_played_tracks,
        most_played_tracks,
    })
}

pub fn get_track_by_id(conn: &Connection, track_id: i64) -> Result<Option<LibraryTrack>, CoreError> {
    conn.query_row(
        "SELECT t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM tracks t
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         WHERE t.id = ?1",
        [track_id],
        map_track_row,
    )
    .optional()
    .map_err(CoreError::from)
}

pub fn get_track_by_path_norm(
    conn: &Connection,
    path_norm: &str,
) -> Result<Option<LibraryTrack>, CoreError> {
    conn.query_row(
        "SELECT t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM tracks t
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         WHERE t.path_norm = ?1",
        [path_norm],
        map_track_row,
    )
    .optional()
    .map_err(CoreError::from)
}

pub fn toggle_favourite(conn: &Connection, track_id: i64) -> Result<bool, CoreError> {
    conn.execute(
        "UPDATE tracks SET is_favourite = CASE WHEN is_favourite = 0 THEN 1 ELSE 0 END WHERE id = ?1",
        [track_id],
    )?;
    let fav: i64 = conn.query_row(
        "SELECT is_favourite FROM tracks WHERE id = ?1",
        [track_id],
        |r| r.get(0),
    )?;
    Ok(fav != 0)
}

/// Builds a safe FTS5 prefix query from arbitrary user input (`"foo"* "bar"*`).
fn build_fts_prefix_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|w| w.replace('"', ""))
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{w}\"*"))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

pub fn search_library(
    conn: &Connection,
    query: &str,
    limit: i64,
) -> Result<SearchResults, CoreError> {
    let Some(fts_query) = build_fts_prefix_query(query) else {
        return Ok(SearchResults {
            albums: Vec::new(),
            artists: Vec::new(),
            tracks: Vec::new(),
        });
    };

    let track_sql = format!(
        "WITH matched AS (
             SELECT rowid, rank AS score
             FROM tracks_fts
             WHERE tracks_fts MATCH ?1
         )
         SELECT t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM matched f
         JOIN tracks t ON t.id = f.rowid
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         WHERE t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         ORDER BY f.score
         LIMIT ?2"
    );
    let mut track_stmt = conn.prepare(&track_sql)?;
    let tracks = track_stmt
        .query_map(params![fts_query, limit], map_track_row)?
        .collect::<Result<Vec<_>, _>>()?;

    let album_sql = format!(
        "WITH matched AS (
             SELECT rowid, rank AS score
             FROM tracks_fts
             WHERE tracks_fts MATCH ?1
         )
         SELECT al.id, al.title, al.artist_id, ar.name, al.year, al.cover_hash,
                COUNT(DISTINCT t.id) AS track_count, COALESCE(SUM(t.duration_ms), 0),
                CASE
                    WHEN COUNT(DISTINCT t.source_kind) > 1 THEN 'mixed'
                    ELSE COALESCE(MAX(t.source_kind), 'local')
                END AS source_kind,
                CASE
                    WHEN SUM(CASE WHEN t.source_kind != 'local' THEN 1 ELSE 0 END) > 0
                     AND SUM(CASE WHEN t.source_kind != 'local' AND NOT (COALESCE(cce.is_pinned, 0) = 1 AND COALESCE(cce.is_complete, 0) = 1) THEN 1 ELSE 0 END) = 0
                    THEN 1
                    ELSE 0
                END AS is_pinned_offline,
                COALESCE(SUM(t.play_count), 0) AS play_count
         FROM matched f
         JOIN tracks t ON t.id = f.rowid AND t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         JOIN albums al ON al.id = t.album_id
         JOIN artists ar ON ar.id = al.artist_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         GROUP BY al.id
         ORDER BY MIN(f.score)
         LIMIT ?2"
    );
    let mut album_stmt = conn.prepare(&album_sql)?;
    let albums = album_stmt
        .query_map(params![fts_query, limit], map_album_row)?
        .collect::<Result<Vec<_>, _>>()?;

    let artist_sql = format!(
        "WITH matched AS (
             SELECT rowid, rank AS score
             FROM tracks_fts
             WHERE tracks_fts MATCH ?1
         )
         SELECT ar.id, ar.name,
                COUNT(DISTINCT t.album_id) AS album_count,
                COUNT(DISTINCT t.id) AS track_count,
                COALESCE(ar.cover_hash, MAX(al.cover_hash)) AS cover_hash
         FROM matched f
         JOIN tracks t ON t.id = f.rowid AND t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         JOIN albums al ON al.id = t.album_id
         JOIN artists ar ON ar.id = al.artist_id
         GROUP BY ar.id
         ORDER BY MIN(f.score)
         LIMIT ?2"
    );
    let mut artist_stmt = conn.prepare(&artist_sql)?;
    let artists = artist_stmt
        .query_map(params![fts_query, limit], |r| {
            Ok(ArtistSummary {
                id: r.get(0)?,
                name: r.get(1)?,
                album_count: r.get(2)?,
                track_count: r.get(3)?,
                cover_hash: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(SearchResults {
        albums,
        artists,
        tracks,
    })
}

pub fn get_or_compute_album_accent(
    conn: &Connection,
    album_id: i64,
    cover_dir: &Path,
) -> Result<Option<ArtworkAccent>, CoreError> {
    let row: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT cover_hash, accent_palette_json FROM albums WHERE id = ?1",
            [album_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    let Some((cover_hash_opt, cached_json_opt)) = row else {
        return Ok(None);
    };

    if let Some(json) = cached_json_opt {
        if let Ok(parsed) = serde_json::from_str::<ArtworkAccent>(&json) {
            if !parsed.mesh_hexes.is_empty() {
                return Ok(Some(parsed));
            }
        }
    }

    let Some(cover_hash) = cover_hash_opt else {
        return Ok(None);
    };

    let cover_path = cover_dir.join("300").join(format!("{cover_hash}.webp"));
    let Some(accent) = extract_artwork_accent(&cover_path) else {
        return Ok(None);
    };

    if let Ok(json) = serde_json::to_string(&accent) {
        let _ = conn.execute(
            "UPDATE albums SET accent_palette_json = ?1 WHERE id = ?2",
            params![json, album_id],
        );
    }

    Ok(Some(accent))
}

pub fn purge_expired_missing_tracks(conn: &Connection, older_than_secs: i64) -> Result<usize, CoreError> {
    let cutoff = now_unix_secs() - older_than_secs;
    conn.execute(
        "DELETE FROM tracks_fts WHERE rowid IN (SELECT id FROM tracks WHERE is_missing = 1 AND missing_since < ?1)",
        [cutoff],
    )?;
    let removed = conn.execute(
        "DELETE FROM tracks WHERE is_missing = 1 AND missing_since < ?1",
        [cutoff],
    )?;
    Ok(removed)
}

pub fn get_tracks_by_ids(conn: &Connection, ids: &[i64]) -> Result<Vec<LibraryTrack>, CoreError> {
    let mut map = HashMap::with_capacity(ids.len());
    for &id in ids {
        if let std::collections::hash_map::Entry::Vacant(e) = map.entry(id) {
            if let Some(t) = get_track_by_id(conn, id)? {
                if !is_track_missing(conn, id)? {
                    e.insert(t);
                }
            }
        }
    }
    Ok(ids.iter().filter_map(|id| map.get(id).cloned()).collect())
}

fn is_track_missing(conn: &Connection, track_id: i64) -> Result<bool, CoreError> {
    let missing: i64 = conn
        .query_row("SELECT is_missing FROM tracks WHERE id = ?1", [track_id], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or(1);
    Ok(missing != 0)
}

pub fn save_playback_position(conn: &Connection, position_ms: u64) -> Result<(), CoreError> {
    set_setting(conn, "last_position_ms", &position_ms.to_string())
}

pub fn save_queue_state(conn: &mut Connection, queue: &QueueManager) -> Result<(), CoreError> {
    let mut raw_to_shuffle: HashMap<usize, i64> = HashMap::new();
    for (rank, &raw_idx) in queue.shuffle_order.iter().enumerate() {
        raw_to_shuffle.insert(raw_idx, rank as i64);
    }

    let tx = conn.transaction()?;
    tx.execute("DELETE FROM queue_items", [])?;
    for (pos, track) in queue.items.iter().enumerate() {
        let shuf_rank = raw_to_shuffle.get(&pos).copied();
        tx.execute(
            "INSERT INTO queue_items (position, track_id, shuffle_order) VALUES (?1, ?2, ?3)",
            params![pos as i64, track.id, shuf_rank],
        )?;
    }

    let cursor_str = queue
        .cursor
        .map(|c| c.to_string())
        .unwrap_or_default();
    set_setting(&tx, "current_queue_index", &cursor_str)?;
    set_setting(
        &tx,
        "shuffle_enabled",
        if queue.shuffle_enabled { "true" } else { "false" },
    )?;
    set_setting(&tx, "repeat_mode", queue.repeat_mode.as_str())?;
    set_setting(
        &tx,
        "queue_source",
        queue.queue_source.as_deref().unwrap_or(""),
    )?;

    tx.commit()?;
    Ok(())
}
pub fn load_queue_state(
    conn: &Connection,
) -> Result<(QueueManager, u64, f32, Option<String>), CoreError> {
    let mut stmt = conn.prepare(
        "SELECT q.track_id, q.shuffle_order
         FROM queue_items q
         JOIN tracks t ON t.id = q.track_id AND t.is_missing = 0
         ORDER BY q.position ASC",
    )?;
    let raw_rows: Vec<(i64, Option<i64>)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    let mut items = Vec::with_capacity(raw_rows.len());
    let mut shuffle_pairs: Vec<(usize, i64)> = Vec::new();
    for (track_id, shuf_rank) in raw_rows {
        if let Some(track) = get_track_by_id(conn, track_id)? {
            let new_idx = items.len();
            items.push(track);
            if let Some(rank) = shuf_rank {
                shuffle_pairs.push((new_idx, rank));
            }
        }
    }

    let shuffle_enabled = get_setting(conn, "shuffle_enabled")?
        .map(|v| v == "true")
        .unwrap_or(false);
    let repeat_mode = get_setting(conn, "repeat_mode")?
        .map(|v| RepeatMode::from_str(&v))
        .unwrap_or(RepeatMode::Off);
    let queue_source = get_setting(conn, "queue_source")?.filter(|s| !s.is_empty());

    let mut shuffle_order = Vec::new();
    if shuffle_enabled && shuffle_pairs.len() == items.len() {
        shuffle_pairs.sort_by_key(|&(_, rank)| rank);
        shuffle_order = shuffle_pairs.into_iter().map(|(idx, _)| idx).collect();
    }

    let cursor = get_setting(conn, "current_queue_index")?
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|&c| c < items.len());

    let last_position_ms = get_setting(conn, "last_position_ms")?
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let volume = get_setting(conn, "volume")?
        .and_then(|s| s.parse::<f32>().ok())
        .map(|v| v.clamp(0.0, 1.0))
        .unwrap_or(0.8);
    let output_device_id = get_setting(conn, "output_device_id")?.filter(|s| !s.is_empty());

    let manager = QueueManager {
        items,
        shuffle_order,
        cursor,
        shuffle_enabled,
        repeat_mode,
        queue_source,
        play_next_tail: None,
        mix_start_index: None,
    };

    Ok((manager, last_position_ms, volume, output_device_id))
}

pub fn record_play(conn: &Connection, track_id: i64) -> Result<(), CoreError> {
    let now = now_unix_secs();
    conn.execute(
        "UPDATE tracks SET play_count = play_count + 1 WHERE id = ?1",
        [track_id],
    )?;
    conn.execute(
        "INSERT INTO play_history (track_id, played_at) VALUES (?1, ?2)",
        params![track_id, now],
    )?;
    Ok(())
}

pub fn get_history(conn: &Connection, limit: i64) -> Result<Vec<HistoryEntry>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT h.id, h.played_at,
                t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM play_history h
         JOIN tracks t ON t.id = h.track_id AND t.is_missing = 0
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         ORDER BY h.played_at DESC, h.id DESC
         LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit], |r| {
        Ok(HistoryEntry {
            history_id: r.get(0)?,
            played_at: r.get(1)?,
            track: LibraryTrack {
                id: r.get(2)?,
                album_id: r.get(3)?,
                artist_id: r.get(4)?,
                path: r.get(5)?,
                title: r.get(6)?,
                artist: r.get(7)?,
                album: r.get(8)?,
                genre: r.get(9)?,
                codec: r.get(10)?,
                bitrate_kbps: r.get(11)?,
                sample_rate: r.get(12)?,
                channels: r.get(13)?,
                track_number: r.get(14)?,
                disc_number: r.get(15)?,
                duration_ms: r.get::<_, i64>(16)?.max(0) as u64,
                cover_hash: r.get(17)?,
                play_count: r.get(18)?,
                is_favourite: r.get::<_, i64>(19)? != 0,
                replaygain_track_db: r.get(20)?,
                replaygain_track_peak: r.get(21)?,
                replaygain_album_db: r.get(22)?,
                replaygain_album_peak: r.get(23)?,
                source_kind: r.get(24)?,
                remote_id: r.get(25)?,
                cache_state: r.get(26)?,
            },
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn list_playlists(conn: &Connection) -> Result<Vec<PlaylistSummary>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name,
                COUNT(t.id) AS track_count,
                COALESCE(SUM(t.duration_ms), 0) AS total_duration_ms,
                COALESCE(
                    p.cover_hash,
                    (SELECT al.cover_hash
                     FROM playlist_tracks pt2
                     JOIN tracks t2 ON t2.id = pt2.track_id AND t2.is_missing = 0
                     JOIN albums al ON al.id = t2.album_id
                     WHERE pt2.playlist_id = p.id
                     ORDER BY pt2.position ASC
                     LIMIT 1)
                ) AS cover_hash,
                CASE WHEN p.cover_hash IS NOT NULL THEN 1 ELSE 0 END AS has_custom_cover
         FROM playlists p
         LEFT JOIN playlist_tracks pt ON pt.playlist_id = p.id
         LEFT JOIN tracks t ON t.id = pt.track_id AND t.is_missing = 0
         GROUP BY p.id
         ORDER BY p.updated_at DESC, p.id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(PlaylistSummary {
            id: r.get(0)?,
            name: r.get(1)?,
            track_count: r.get(2)?,
            total_duration_ms: r.get(3)?,
            cover_hash: r.get(4)?,
            has_custom_cover: r.get::<_, i64>(5)? != 0,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn create_playlist(conn: &Connection, name: &str) -> Result<PlaylistSummary, CoreError> {
    let trimmed = name.trim();
    let final_name = if trimmed.is_empty() {
        "Untitled Playlist"
    } else {
        trimmed
    };
    let now = now_unix_secs();
    conn.execute(
        "INSERT INTO playlists (name, created_at, updated_at) VALUES (?1, ?2, ?2)",
        params![final_name, now],
    )?;
    let id = conn.last_insert_rowid();
    Ok(PlaylistSummary {
        id,
        name: final_name.to_string(),
        track_count: 0,
        total_duration_ms: 0,
        cover_hash: None,
        has_custom_cover: false,
    })
}

pub fn rename_playlist(conn: &Connection, playlist_id: i64, name: &str) -> Result<(), CoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let now = now_unix_secs();
    conn.execute(
        "UPDATE playlists SET name = ?1, updated_at = ?2 WHERE id = ?3",
        params![trimmed, now, playlist_id],
    )?;
    Ok(())
}

pub fn set_playlist_cover(
    conn: &Connection,
    playlist_id: i64,
    cover_hash: Option<&str>,
) -> Result<(), CoreError> {
    let now = now_unix_secs();
    conn.execute(
        "UPDATE playlists SET cover_hash = ?1, updated_at = ?2 WHERE id = ?3",
        params![cover_hash, now, playlist_id],
    )?;
    Ok(())
}

pub fn delete_playlist(conn: &Connection, playlist_id: i64) -> Result<(), CoreError> {
    conn.execute("DELETE FROM playlists WHERE id = ?1", [playlist_id])?;
    Ok(())
}

pub fn get_playlist_detail(
    conn: &Connection,
    playlist_id: i64,
) -> Result<Option<PlaylistDetail>, CoreError> {
    let summary = conn
        .query_row(
            "SELECT p.id, p.name,
                    COUNT(t.id) AS track_count,
                    COALESCE(SUM(t.duration_ms), 0) AS total_duration_ms,
                    COALESCE(
                        p.cover_hash,
                        (SELECT al.cover_hash
                         FROM playlist_tracks pt2
                         JOIN tracks t2 ON t2.id = pt2.track_id AND t2.is_missing = 0
                         JOIN albums al ON al.id = t2.album_id
                         WHERE pt2.playlist_id = p.id
                         ORDER BY pt2.position ASC
                         LIMIT 1)
                    ) AS cover_hash,
                    CASE WHEN p.cover_hash IS NOT NULL THEN 1 ELSE 0 END AS has_custom_cover
             FROM playlists p
             LEFT JOIN playlist_tracks pt ON pt.playlist_id = p.id
             LEFT JOIN tracks t ON t.id = pt.track_id AND t.is_missing = 0
             WHERE p.id = ?1
             GROUP BY p.id",
            [playlist_id],
            |r| {
                Ok(PlaylistSummary {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    track_count: r.get(2)?,
                    total_duration_ms: r.get(3)?,
                    cover_hash: r.get(4)?,
                    has_custom_cover: r.get::<_, i64>(5)? != 0,
                })
            },
        )
        .optional()?;

    let Some(playlist) = summary else {
        return Ok(None);
    };

    let mut stmt = conn.prepare(
        "SELECT t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM playlist_tracks pt
         JOIN tracks t ON t.id = pt.track_id AND t.is_missing = 0
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         WHERE pt.playlist_id = ?1
         ORDER BY pt.position ASC",
    )?;
    let tracks = stmt
        .query_map([playlist_id], map_track_row)?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Some(PlaylistDetail { playlist, tracks }))
}

pub fn add_tracks_to_playlist(
    conn: &mut Connection,
    playlist_id: i64,
    track_ids: &[i64],
) -> Result<(), CoreError> {
    if track_ids.is_empty() {
        return Ok(());
    }
    let tx = conn.transaction()?;
    let next_pos: i64 = tx.query_row(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_tracks WHERE playlist_id = ?1",
        [playlist_id],
        |r| r.get(0),
    )?;
    for (idx, &track_id) in track_ids.iter().enumerate() {
        tx.execute(
            "INSERT INTO playlist_tracks (playlist_id, position, track_id) VALUES (?1, ?2, ?3)",
            params![playlist_id, next_pos + idx as i64, track_id],
        )?;
    }
    tx.execute(
        "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
        params![now_unix_secs(), playlist_id],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn remove_playlist_track(
    conn: &mut Connection,
    playlist_id: i64,
    position: usize,
) -> Result<(), CoreError> {
    let tx = conn.transaction()?;
    let mut stmt = tx.prepare(
        "SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position ASC",
    )?;
    let mut ids: Vec<i64> = stmt
        .query_map([playlist_id], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    if position < ids.len() {
        ids.remove(position);
        tx.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1",
            [playlist_id],
        )?;
        for (idx, track_id) in ids.into_iter().enumerate() {
            tx.execute(
                "INSERT INTO playlist_tracks (playlist_id, position, track_id) VALUES (?1, ?2, ?3)",
                params![playlist_id, idx as i64, track_id],
            )?;
        }
        tx.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![now_unix_secs(), playlist_id],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn move_playlist_track(
    conn: &mut Connection,
    playlist_id: i64,
    from_pos: usize,
    to_pos: usize,
) -> Result<(), CoreError> {
    if from_pos == to_pos {
        return Ok(());
    }
    let tx = conn.transaction()?;
    let mut stmt = tx.prepare(
        "SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position ASC",
    )?;
    let mut ids: Vec<i64> = stmt
        .query_map([playlist_id], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    if from_pos < ids.len() && to_pos < ids.len() {
        let moved = ids.remove(from_pos);
        ids.insert(to_pos, moved);
        tx.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1",
            [playlist_id],
        )?;
        for (idx, track_id) in ids.into_iter().enumerate() {
            tx.execute(
                "INSERT INTO playlist_tracks (playlist_id, position, track_id) VALUES (?1, ?2, ?3)",
                params![playlist_id, idx as i64, track_id],
            )?;
        }
        tx.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![now_unix_secs(), playlist_id],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn list_unparsable_files(conn: &Connection) -> Result<Vec<UnparsableFile>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, path, reason, detected_at FROM unparsable_files ORDER BY detected_at DESC, id DESC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(UnparsableFile {
                id: r.get(0)?,
                path: r.get(1)?,
                reason: r.get(2)?,
                detected_at: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn upsert_unparsable_file(conn: &Connection, path: &str, reason: &str) -> Result<(), CoreError> {
    let path_norm = normalize_path(path);
    let now = now_unix_secs();
    conn.execute(
        "INSERT INTO unparsable_files (path, path_norm, reason, detected_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(path_norm) DO UPDATE SET path = excluded.path, reason = excluded.reason, detected_at = excluded.detected_at",
        params![path, path_norm, reason, now],
    )?;
    Ok(())
}

pub fn clear_unparsable_path(conn: &Connection, path_norm: &str) -> Result<(), CoreError> {
    conn.execute("DELETE FROM unparsable_files WHERE path_norm = ?1", [path_norm])?;
    Ok(())
}

pub fn dismiss_unparsable_file(conn: &Connection, id: i64) -> Result<(), CoreError> {
    conn.execute("DELETE FROM unparsable_files WHERE id = ?1", [id])?;
    Ok(())
}

pub fn get_lyrics_offset_ms(conn: &Connection, track_id: i64) -> Result<i64, CoreError> {
    let offset = conn
        .query_row(
            "SELECT offset_ms FROM track_lyrics_prefs WHERE track_id = ?1",
            [track_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0);
    Ok(offset)
}

pub fn set_lyrics_offset_ms(
    conn: &Connection,
    track_id: i64,
    offset_ms: i64,
) -> Result<i64, CoreError> {
    let clamped = offset_ms.clamp(-10_000, 10_000);
    conn.execute(
        "INSERT INTO track_lyrics_prefs (track_id, offset_ms) VALUES (?1, ?2)
         ON CONFLICT(track_id) DO UPDATE SET offset_ms = excluded.offset_ms",
        params![track_id, clamped],
    )?;
    Ok(clamped)
}

pub fn list_tracks_missing_replaygain(conn: &Connection) -> Result<Vec<(i64, String)>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, path FROM tracks WHERE is_missing = 0 AND source_kind = 'local' AND replaygain_track_db IS NULL ORDER BY id ASC",
    )?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn update_track_replaygain(
    conn: &Connection,
    track_id: i64,
    gain_db: f64,
    peak: f64,
) -> Result<(), CoreError> {
    conn.execute(
        "UPDATE tracks SET replaygain_track_db = ?1, replaygain_track_peak = ?2 WHERE id = ?3",
        params![gain_db, peak, track_id],
    )?;
    Ok(())
}

pub fn get_random_tracks_excluding(
    conn: &Connection,
    exclude_ids: &[i64],
    limit: usize,
) -> Result<Vec<LibraryTrack>, CoreError> {
    let fetch_cap = (limit + exclude_ids.len()).max(limit * 2) as i64;
    let sql = format!(
        "SELECT t.id, t.album_id, t.artist_id, t.path, t.title, ar.name, al.title,
                t.genre, t.codec, t.bitrate_kbps, t.sample_rate, t.channels,
                t.track_number, t.disc_number, t.duration_ms, al.cover_hash,
                t.play_count, t.is_favourite,
                t.replaygain_track_db, t.replaygain_track_peak,
                t.replaygain_album_db, t.replaygain_album_peak,
                t.source_kind, t.remote_id,
                CASE
                    WHEN t.source_kind = 'local' THEN 'local'
                    WHEN cce.is_pinned = 1 AND cce.is_complete = 1 THEN 'pinned'
                    WHEN cce.is_complete = 1 THEN 'cached'
                    ELSE 'remote'
                END AS cache_state
         FROM tracks t
         JOIN artists ar ON ar.id = t.artist_id
         JOIN albums al ON al.id = t.album_id
         LEFT JOIN cloud_cache_entries cce ON cce.remote_id = t.remote_id AND cce.source_kind = t.source_kind
         WHERE t.is_missing = 0 AND {NOT_SHADOWED_BY_LOCAL_SQL}
         ORDER BY RANDOM()
         LIMIT ?1"
    );
    let mut stmt = conn.prepare(&sql)?;
    let all: Vec<LibraryTrack> = stmt
        .query_map([fetch_cap], map_track_row)?
        .collect::<Result<Vec<_>, _>>()?;

    let excluded: std::collections::HashSet<i64> = exclude_ids.iter().copied().collect();
    let mut out: Vec<LibraryTrack> = all
        .iter()
        .filter(|t| !excluded.contains(&t.id))
        .take(limit)
        .cloned()
        .collect();
    if out.is_empty() && !all.is_empty() {
        out = all.into_iter().take(limit).collect();
    }
    Ok(out)
}

pub fn get_listening_stats(conn: &Connection) -> Result<ListeningStats, CoreError> {
    let (total_plays, total_listening_ms) = conn.query_row(
        "SELECT COUNT(h.id), COALESCE(SUM(t.duration_ms), 0)
         FROM play_history h
         JOIN tracks t ON t.id = h.track_id",
        [],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
    )?;

    let cutoff = now_unix_secs() - (84 * 86_400);
    let mut daily_stmt = conn.prepare(
        "SELECT date(played_at, 'unixepoch', 'localtime') AS d, COUNT(*)
         FROM play_history
         WHERE played_at >= ?1
         GROUP BY d
         ORDER BY d ASC",
    )?;
    let daily_counts = daily_stmt
        .query_map([cutoff], |r| {
            Ok(DailyPlayCount {
                date: r.get(0)?,
                count: r.get(1)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut hourly_counts = [0i64; 24];
    let mut hour_stmt = conn.prepare(
        "SELECT CAST(strftime('%H', played_at, 'unixepoch', 'localtime') AS INTEGER) AS hr, COUNT(*)
         FROM play_history
         GROUP BY hr",
    )?;
    for row in hour_stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (hr, cnt) = row?;
        if (0..24).contains(&hr) {
            hourly_counts[hr as usize] = cnt;
        }
    }

    let mut weekday_counts = [0i64; 7];
    let mut wd_stmt = conn.prepare(
        "SELECT CAST(strftime('%w', played_at, 'unixepoch', 'localtime') AS INTEGER) AS wd, COUNT(*)
         FROM play_history
         GROUP BY wd",
    )?;
    for row in wd_stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (wd, cnt) = row?;
        if (0..7).contains(&wd) {
            weekday_counts[wd as usize] = cnt;
        }
    }

    let mut artist_stmt = conn.prepare(
        "SELECT ar.id, ar.name, COUNT(h.id) AS plays
         FROM play_history h
         JOIN tracks t ON t.id = h.track_id
         JOIN albums al ON al.id = t.album_id
         JOIN artists ar ON ar.id = al.artist_id
         GROUP BY ar.id
         ORDER BY plays DESC, ar.name_norm ASC
         LIMIT 5",
    )?;
    let top_artists = artist_stmt
        .query_map([], |r| {
            Ok(ArtistPlayStat {
                artist_id: r.get(0)?,
                name: r.get(1)?,
                plays: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(ListeningStats {
        total_plays,
        total_listening_ms,
        daily_counts,
        hourly_counts,
        weekday_counts,
        top_artists,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadioFavourite {
    pub stationuuid: String,
    pub name: String,
    pub country: String,
    pub tags: String,
    pub favicon: String,
    pub last_url: String,
    pub bitrate: i64,
    pub codec: String,
    pub unavailable: bool,
    pub added_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadioHistoryEntry {
    pub id: i64,
    pub stationuuid: String,
    pub name: String,
    pub country: String,
    pub tags: String,
    pub stream_title: Option<String>,
    pub played_at: i64,
}

pub fn list_radio_favourites(conn: &Connection) -> Result<Vec<RadioFavourite>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT stationuuid, name, country, tags, favicon, last_url, bitrate, codec, unavailable, added_at
         FROM radio_favourites
         ORDER BY added_at DESC, name COLLATE NOCASE ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(RadioFavourite {
                stationuuid: r.get(0)?,
                name: r.get(1)?,
                country: r.get(2)?,
                tags: r.get(3)?,
                favicon: r.get(4)?,
                last_url: r.get(5)?,
                bitrate: r.get(6)?,
                codec: r.get(7)?,
                unavailable: r.get::<_, i64>(8)? != 0,
                added_at: r.get(9)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn upsert_radio_favourite(conn: &Connection, fav: &RadioFavourite) -> Result<(), CoreError> {
    let added = if fav.added_at > 0 {
        fav.added_at
    } else {
        now_unix_secs()
    };
    conn.execute(
        "INSERT INTO radio_favourites (
            stationuuid, name, country, tags, favicon, last_url, bitrate, codec, unavailable, added_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9)
         ON CONFLICT(stationuuid) DO UPDATE SET
            name = excluded.name,
            country = excluded.country,
            tags = excluded.tags,
            favicon = excluded.favicon,
            last_url = excluded.last_url,
            bitrate = excluded.bitrate,
            codec = excluded.codec,
            unavailable = 0",
        params![
            fav.stationuuid,
            fav.name,
            fav.country,
            fav.tags,
            fav.favicon,
            fav.last_url,
            fav.bitrate,
            fav.codec,
            added,
        ],
    )?;
    Ok(())
}

pub fn remove_radio_favourite(conn: &Connection, stationuuid: &str) -> Result<(), CoreError> {
    conn.execute(
        "DELETE FROM radio_favourites WHERE stationuuid = ?1",
        [stationuuid],
    )?;
    Ok(())
}

pub fn mark_radio_favourite_unavailable(
    conn: &Connection,
    stationuuid: &str,
    unavailable: bool,
) -> Result<(), CoreError> {
    conn.execute(
        "UPDATE radio_favourites SET unavailable = ?1 WHERE stationuuid = ?2",
        params![if unavailable { 1i64 } else { 0i64 }, stationuuid],
    )?;
    Ok(())
}

pub fn record_radio_history(
    conn: &Connection,
    stationuuid: &str,
    name: &str,
    country: &str,
    tags: &str,
    stream_title: Option<&str>,
) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO radio_history (stationuuid, name, country, tags, stream_title, played_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            stationuuid,
            name,
            country,
            tags,
            stream_title,
            now_unix_secs(),
        ],
    )?;
    Ok(())
}

pub fn list_radio_history(
    conn: &Connection,
    limit: usize,
) -> Result<Vec<RadioHistoryEntry>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, stationuuid, name, country, tags, stream_title, played_at
         FROM radio_history
         ORDER BY played_at DESC, id DESC
         LIMIT ?1",
    )?;
    let rows = stmt
        .query_map([limit as i64], |r| {
            Ok(RadioHistoryEntry {
                id: r.get(0)?,
                stationuuid: r.get(1)?,
                name: r.get(2)?,
                country: r.get(3)?,
                tags: r.get(4)?,
                stream_title: r.get(5)?,
                played_at: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn clear_radio_history(conn: &Connection) -> Result<(), CoreError> {
    conn.execute("DELETE FROM radio_history", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::scan_library;
    use crate::traits::StorageScanner;
    use std::fs::File;
    use std::io::Write;
    use std::sync::Mutex;
    use std::time::UNIX_EPOCH;

    struct FakeScanner {
        files: Mutex<Vec<String>>,
    }

    impl StorageScanner for FakeScanner {
        fn scan_roots(&self, _roots: &[String]) -> Result<Vec<String>, CoreError> {
            Ok(self.files.lock().unwrap().clone())
        }
    }

    #[test]
    fn incremental_scan_missing_grace_and_move_relink() {
        let temp_dir = std::env::temp_dir().join(format!(
            "tonedeaf_test_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dir_a = temp_dir.join("A").join("AlbumOne");
        let dir_b = temp_dir.join("B").join("AlbumOne");
        std::fs::create_dir_all(&dir_a).unwrap();
        std::fs::create_dir_all(&dir_b).unwrap();

        let db_path = temp_dir.join("library.db");
        let cover_dir = temp_dir.join("covers");
        let track_a = dir_a.join("01 - Hello World.mp3");
        {
            let mut f = File::create(&track_a).unwrap();
            f.write_all(b"dummy-audio-payload-12345").unwrap();
        }

        let mut conn = open_database(&db_path).unwrap();
        let _folder = add_folder(&conn, temp_dir.to_str().unwrap()).unwrap();
        let scanner = FakeScanner {
            files: Mutex::new(vec![track_a.to_string_lossy().into_owned()]),
        };

        let s1 = scan_library(&mut conn, &scanner, &cover_dir, |_| {}).unwrap();
        assert_eq!(s1.added, 1);

        let tracks = get_tracks(&conn, 0, 50, false, "title", "asc").unwrap();
        assert_eq!(tracks.len(), 1);
        let original_id = tracks[0].id;
        assert!(toggle_favourite(&conn, original_id).unwrap());

        // Search prefix match via FTS5
        let search = search_library(&conn, "Hel", 10).unwrap();
        assert_eq!(search.tracks.len(), 1);

        // Unplug / remove file -> marked missing, favourite preserved!
        *scanner.files.lock().unwrap() = vec![];
        let s2 = scan_library(&mut conn, &scanner, &cover_dir, |_| {}).unwrap();
        assert_eq!(s2.marked_missing, 1);
        assert_eq!(get_tracks(&conn, 0, 50, false, "title", "asc").unwrap().len(), 0);

        // Move file to dir_b with same album folder & content -> relinks existing row!
        let track_b = dir_b.join("01 - Hello World.mp3");
        std::fs::rename(&track_a, &track_b).unwrap();
        *scanner.files.lock().unwrap() = vec![track_b.to_string_lossy().into_owned()];

        let s3 = scan_library(&mut conn, &scanner, &cover_dir, |_| {}).unwrap();
        assert_eq!(s3.relinked, 1);
        let tracks_after = get_tracks(&conn, 0, 50, false, "title", "asc").unwrap();
        assert_eq!(tracks_after.len(), 1);
        assert_eq!(tracks_after[0].id, original_id);
        assert!(tracks_after[0].is_favourite);

        // Queue persistence, playlist CRUD, and history logging
        let mut qm = QueueManager::default();
        qm.set_queue(tracks_after.clone(), 0, Some("Library".into()), Some(true));
        save_queue_state(&mut conn, &qm).unwrap();
        save_playback_position(&conn, 42_500).unwrap();
        let (loaded_q, loaded_pos, _, _) = load_queue_state(&conn).unwrap();
        assert_eq!(loaded_q.items.len(), 1);
        assert!(loaded_q.shuffle_enabled);
        assert_eq!(loaded_pos, 42_500);

        let pl = create_playlist(&conn, "Late Night").unwrap();
        add_tracks_to_playlist(&mut conn, pl.id, &[original_id]).unwrap();
        let detail = get_playlist_detail(&conn, pl.id).unwrap().unwrap();
        assert_eq!(detail.tracks.len(), 1);
        move_playlist_track(&mut conn, pl.id, 0, 0).unwrap();
        remove_playlist_track(&mut conn, pl.id, 0).unwrap();
        assert_eq!(get_playlist_detail(&conn, pl.id).unwrap().unwrap().tracks.len(), 0);

        record_play(&conn, original_id).unwrap();
        let history = get_history(&conn, 10).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].track.play_count, 1);

        let home = get_home_feed(&conn).unwrap();
        assert_eq!(home.stats.total_tracks, 1);
        assert_eq!(home.most_played_tracks.len(), 1);

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn artists_list_shows_only_main_artist_and_keeps_features_under_main_artist() {
        assert_eq!(
            crate::library::extract_main_artist("Kendrick Lamar feat. SZA"),
            "Kendrick Lamar"
        );
        assert_eq!(
            crate::library::extract_main_artist("Drake (feat. 21 Savage)"),
            "Drake"
        );
        assert_eq!(
            crate::library::extract_main_artist("Tyler, The Creator"),
            "Tyler, The Creator"
        );
        assert_eq!(
            crate::library::extract_main_artist("Simon & Garfunkel"),
            "Simon & Garfunkel"
        );

        let temp_dir = std::env::temp_dir().join(format!(
            "tonedeaf_artist_test_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let db_path = temp_dir.join("library.db");
        let conn = open_database(&db_path).unwrap();

        let folder = add_folder(&conn, temp_dir.to_str().unwrap()).unwrap();
        let main_id = crate::library::ensure_artist(&conn, "Kendrick Lamar").unwrap();
        let feat_id = crate::library::ensure_artist(&conn, "Kendrick Lamar feat. SZA").unwrap();
        let collab_id = crate::library::ensure_artist(&conn, "Kendrick Lamar, Baby Keem").unwrap();

        conn.execute(
            "INSERT INTO albums (title, title_norm, artist_id, year, is_compilation)
             VALUES ('GNX', 'gnx', ?1, 2024, 0)",
            [main_id],
        )
        .unwrap();
        let album_id = conn.last_insert_rowid();

        conn.execute(
            "INSERT INTO tracks (folder_id, album_id, artist_id, path, path_norm, file_size, mtime, title, codec, duration_ms, added_at)
             VALUES (?1, ?2, ?3, 'a.flac', 'a.flac', 100, 1, 'wacced out murals', 'FLAC', 180000, 1)",
            params![folder.id, album_id, main_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tracks (folder_id, album_id, artist_id, path, path_norm, file_size, mtime, title, codec, duration_ms, added_at)
             VALUES (?1, ?2, ?3, 'b.flac', 'b.flac', 100, 1, 'luther', 'FLAC', 180000, 1)",
            params![folder.id, album_id, feat_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tracks (folder_id, album_id, artist_id, path, path_norm, file_size, mtime, title, codec, duration_ms, added_at)
             VALUES (?1, ?2, ?3, 'c.flac', 'c.flac', 100, 1, 'collab', 'FLAC', 180000, 1)",
            params![folder.id, album_id, collab_id],
        )
        .unwrap();

        // Only the main artist appears in the Artists list, with all 3 tracks under their name.
        let artists = get_artists(&conn, 0, 50).unwrap();
        assert_eq!(artists.len(), 1);
        assert_eq!(artists[0].id, main_id);
        assert_eq!(artists[0].name, "Kendrick Lamar");
        assert_eq!(artists[0].track_count, 3);

        // Artist detail includes solo + featured + collab tracks.
        let detail = get_artist_detail(&conn, main_id).unwrap().unwrap();
        assert_eq!(detail.tracks.len(), 3);

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn radio_favourites_unavailable_and_history_isolated_from_stats() {
        let temp_dir = std::env::temp_dir().join(format!(
            "tonedeaf_radio_db_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let conn = open_database(&temp_dir.join("test.db")).unwrap();

        let fav = RadioFavourite {
            stationuuid: "uuid-jazz-1".into(),
            name: "Late Night Jazz".into(),
            country: "Japan".into(),
            tags: "jazz,instrumental".into(),
            favicon: "".into(),
            last_url: "https://stream.example.org/jazz.mp3".into(),
            bitrate: 128,
            codec: "MP3".into(),
            unavailable: false,
            added_at: 1000,
        };
        upsert_radio_favourite(&conn, &fav).unwrap();
        mark_radio_favourite_unavailable(&conn, "uuid-jazz-1", true).unwrap();

        let favs = list_radio_favourites(&conn).unwrap();
        assert_eq!(favs.len(), 1);
        assert!(favs[0].unavailable);

        record_radio_history(
            &conn,
            "uuid-jazz-1",
            "Late Night Jazz",
            "Japan",
            "jazz",
            Some("Bill Evans - Autumn Leaves"),
        )
        .unwrap();

        let hist = list_radio_history(&conn, 20).unwrap();
        assert_eq!(hist.len(), 1);
        assert_eq!(
            hist[0].stream_title.as_deref(),
            Some("Bill Evans - Autumn Leaves")
        );

        let stats = get_listening_stats(&conn).unwrap();
        assert_eq!(stats.total_plays, 0);

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    fn write_solid_jpg(path: &std::path::Path, rgb: [u8; 3]) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(8, 8, image::Rgb(rgb));
        img.save(path).unwrap();
        std::fs::read(path).unwrap()
    }

    #[test]
    fn artist_folder_cover_overrides_album_cover_and_updates_incrementally() {
        // 1. Legacy DB migration adds artists.cover_hash if missing.
        let legacy = Connection::open_in_memory().unwrap();
        legacy
            .execute_batch(
                "CREATE TABLE artists (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    name_norm TEXT NOT NULL UNIQUE,
                    sort_name TEXT NOT NULL
                );",
            )
            .unwrap();
        init_schema(&legacy).unwrap();
        let mut col_stmt = legacy.prepare("PRAGMA table_info(artists)").unwrap();
        let cols: Vec<String> = col_stmt
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(cols.iter().any(|c| c == "cover_hash"));

        // 2. Real folder layout with artist-level cover.jpg vs album-level cover.jpg.
        let temp_dir = std::env::temp_dir().join(format!(
            "tonedeaf_artist_pfp_test_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let rh_dir = temp_dir.join("Radiohead");
        let rh_album_dir = rh_dir.join("OK Computer");
        let feast_dir = temp_dir.join("Feast");
        let feast_album_dir = feast_dir.join("Singles");
        let nopfp_dir = temp_dir.join("NoPfp");
        let nopfp_album_dir = nopfp_dir.join("Album");
        std::fs::create_dir_all(&rh_album_dir).unwrap();
        std::fs::create_dir_all(&feast_album_dir).unwrap();
        std::fs::create_dir_all(&nopfp_album_dir).unwrap();

        let bytes_a = write_solid_jpg(&rh_dir.join("cover.jpg"), [210, 30, 30]);
        let bytes_b = write_solid_jpg(&rh_album_dir.join("cover.jpg"), [30, 210, 30]);
        let bytes_c = write_solid_jpg(&feast_dir.join("cover.jpg"), [30, 30, 210]);
        let bytes_d = write_solid_jpg(&nopfp_album_dir.join("cover.jpg"), [210, 210, 30]);

        let t1 = rh_album_dir.join("01.mp3");
        let t2 = feast_album_dir.join("02.mp3");
        let t3 = nopfp_album_dir.join("03.mp3");
        std::fs::write(&t1, b"dummy-rh-track").unwrap();
        std::fs::write(&t2, b"dummy-feast-track").unwrap();
        std::fs::write(&t3, b"dummy-nopfp-track").unwrap();

        let db_path = temp_dir.join("library.db");
        let cover_dir = temp_dir.join("covers");
        let mut conn = open_database(&db_path).unwrap();
        add_folder(&conn, temp_dir.to_str().unwrap()).unwrap();

        let hash_a = crate::library::ensure_cover_cached(&bytes_a, &cover_dir).unwrap();
        let hash_b = crate::library::ensure_cover_cached(&bytes_b, &cover_dir).unwrap();
        let hash_c = crate::library::ensure_cover_cached(&bytes_c, &cover_dir).unwrap();
        let hash_d = crate::library::ensure_cover_cached(&bytes_d, &cover_dir).unwrap();

        let scanner = FakeScanner {
            files: Mutex::new(vec![
                t1.to_string_lossy().into_owned(),
                t2.to_string_lossy().into_owned(),
                t3.to_string_lossy().into_owned(),
            ]),
        };

        let s1 = scan_library(&mut conn, &scanner, &cover_dir, |_| {}).unwrap();
        assert_eq!(s1.added, 3);

        // Assign distinct artists matching D:\Music\<Artist> folders (including ".Feast" -> "Feast").
        let rh_id = crate::library::ensure_artist(&conn, "Radiohead").unwrap();
        let feast_id = crate::library::ensure_artist(&conn, ".Feast").unwrap();
        let nopfp_id = crate::library::ensure_artist(&conn, "NoPfp").unwrap();
        conn.execute(
            "UPDATE albums SET artist_id = ?1 WHERE title_norm = 'ok computer'",
            [rh_id],
        )
        .unwrap();
        conn.execute(
            "UPDATE albums SET artist_id = ?1 WHERE title_norm = 'singles'",
            [feast_id],
        )
        .unwrap();
        conn.execute(
            "UPDATE albums SET artist_id = ?1 WHERE title_norm = 'album'",
            [nopfp_id],
        )
        .unwrap();
        conn.execute("UPDATE tracks SET artist_id = ?1 WHERE title = '01'", [rh_id])
            .unwrap();
        conn.execute("UPDATE tracks SET artist_id = ?1 WHERE title = '02'", [feast_id])
            .unwrap();
        conn.execute("UPDATE tracks SET artist_id = ?1 WHERE title = '03'", [nopfp_id])
            .unwrap();

        // 3. Re-scan with all tracks Unchanged: artist PFPs must still populate.
        let s2 = scan_library(&mut conn, &scanner, &cover_dir, |_| {}).unwrap();
        assert_eq!(s2.unchanged, 3);

        let artists = get_artists(&conn, 0, 50).unwrap();
        let find_artist = |id: i64| artists.iter().find(|a| a.id == id).unwrap().clone();
        assert_eq!(find_artist(rh_id).cover_hash.as_deref(), Some(hash_a.as_str()));
        assert_ne!(find_artist(rh_id).cover_hash.as_deref(), Some(hash_b.as_str()));
        assert_eq!(find_artist(feast_id).cover_hash.as_deref(), Some(hash_c.as_str()));
        assert_eq!(find_artist(nopfp_id).cover_hash.as_deref(), Some(hash_d.as_str()));

        let rh_detail = get_artist_detail(&conn, rh_id).unwrap().unwrap();
        assert_eq!(rh_detail.artist.cover_hash.as_deref(), Some(hash_a.as_str()));
        assert_eq!(rh_detail.albums[0].cover_hash.as_deref(), Some(hash_b.as_str()));

        let search = search_library(&conn, "01", 10).unwrap();
        assert_eq!(search.artists.len(), 1);
        assert_eq!(search.artists[0].cover_hash.as_deref(), Some(hash_a.as_str()));

        // 4. Adding NoPfp/cover.jpg updates PFP on incremental scan.
        let nopfp_cover = nopfp_dir.join("cover.jpg");
        let bytes_e = write_solid_jpg(&nopfp_cover, [200, 30, 200]);
        let hash_e = crate::library::ensure_cover_cached(&bytes_e, &cover_dir).unwrap();
        let s3 = scan_library(&mut conn, &scanner, &cover_dir, |_| {}).unwrap();
        assert_eq!(s3.unchanged, 3);
        let artists_after_add = get_artists(&conn, 0, 50).unwrap();
        assert_eq!(
            artists_after_add
                .iter()
                .find(|a| a.id == nopfp_id)
                .unwrap()
                .cover_hash
                .as_deref(),
            Some(hash_e.as_str())
        );

        // 5. Deleting NoPfp/cover.jpg clears artists.cover_hash and falls back to album cover.
        std::fs::remove_file(&nopfp_cover).unwrap();
        scan_library(&mut conn, &scanner, &cover_dir, |_| {}).unwrap();
        let stored_hash: Option<String> = conn
            .query_row(
                "SELECT cover_hash FROM artists WHERE id = ?1",
                [nopfp_id],
                |r| r.get(0),
            )
            .unwrap();
        assert!(stored_hash.is_none());
        let artists_after_del = get_artists(&conn, 0, 50).unwrap();
        assert_eq!(
            artists_after_del
                .iter()
                .find(|a| a.id == nopfp_id)
                .unwrap()
                .cover_hash
                .as_deref(),
            Some(hash_d.as_str())
        );

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn v4_to_v5_migration_and_gdrive_folder_isolation() {
        let legacy = Connection::open_in_memory().unwrap();
        legacy
            .execute_batch(
                "CREATE TABLE music_folders (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    path TEXT NOT NULL,
                    path_norm TEXT NOT NULL UNIQUE,
                    last_scanned_at INTEGER
                );
                CREATE TABLE artists (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    name_norm TEXT NOT NULL UNIQUE,
                    sort_name TEXT NOT NULL,
                    cover_hash TEXT
                );
                CREATE TABLE albums (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    title TEXT NOT NULL,
                    title_norm TEXT NOT NULL,
                    artist_id INTEGER NOT NULL,
                    year INTEGER,
                    cover_hash TEXT,
                    accent_palette_json TEXT,
                    is_compilation INTEGER NOT NULL DEFAULT 0,
                    UNIQUE(title_norm, artist_id)
                );
                CREATE TABLE tracks (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    folder_id INTEGER NOT NULL,
                    album_id INTEGER NOT NULL,
                    artist_id INTEGER NOT NULL,
                    path TEXT NOT NULL,
                    path_norm TEXT NOT NULL UNIQUE,
                    file_size INTEGER NOT NULL,
                    mtime INTEGER NOT NULL,
                    is_missing INTEGER NOT NULL DEFAULT 0,
                    missing_since INTEGER,
                    title TEXT NOT NULL,
                    genre TEXT,
                    codec TEXT NOT NULL,
                    bitrate_kbps INTEGER,
                    sample_rate INTEGER,
                    channels INTEGER,
                    track_number INTEGER,
                    disc_number INTEGER,
                    duration_ms INTEGER NOT NULL DEFAULT 0,
                    replaygain_track_db REAL,
                    replaygain_track_peak REAL,
                    replaygain_album_db REAL,
                    replaygain_album_peak REAL,
                    play_count INTEGER NOT NULL DEFAULT 0,
                    is_favourite INTEGER NOT NULL DEFAULT 0,
                    added_at INTEGER NOT NULL
                );",
            )
            .unwrap();
        init_schema(&legacy).unwrap();

        let temp_dir = std::env::temp_dir().join(format!(
            "tonedeaf_v5_test_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let db_path = temp_dir.join("library.db");
        let cover_dir = temp_dir.join("covers");
        let mut conn = open_database(&db_path).unwrap();

        let gdrive_folder = add_gdrive_folder(&conn, "drv_root_123", "My Drive / Music").unwrap();
        assert_eq!(gdrive_folder.source_kind, "gdrive");
        assert_eq!(gdrive_folder.remote_id.as_deref(), Some("drv_root_123"));

        let artist_id = crate::library::ensure_artist(&conn, "Cloud Artist").unwrap();
        conn.execute(
            "INSERT INTO albums (title, title_norm, artist_id, year, is_compilation)
             VALUES ('Cloud Album', 'cloud album', ?1, 2025, 0)",
            [artist_id],
        )
        .unwrap();
        let album_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO tracks (
                folder_id, album_id, artist_id, path, path_norm, file_size, mtime,
                title, codec, duration_ms, added_at, source_kind, remote_id, remote_md5
             ) VALUES (
                ?1, ?2, ?3, 'gdrive://file_abc', 'gdrive://file_abc', 30000000, 100,
                'Cloud Track', 'FLAC', 240000, 100, 'gdrive', 'file_abc', 'md5xyz'
             )",
            params![gdrive_folder.id, album_id, artist_id],
        )
        .unwrap();

        // Running local scan_library must NOT mark the gdrive track as missing.
        let scanner = FakeScanner {
            files: Mutex::new(vec![]),
        };
        let summary = scan_library(&mut conn, &scanner, &cover_dir, |_| {}).unwrap();
        assert_eq!(summary.marked_missing, 0);

        let albums = get_albums(&conn, 0, 10, "title").unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].source_kind, "gdrive");
        assert!(!albums[0].is_pinned_offline);

        let tracks = get_tracks(&conn, 0, 10, false, "title", "asc").unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].source_kind, "gdrive");
        assert_eq!(tracks[0].remote_id.as_deref(), Some("file_abc"));
        assert_eq!(tracks[0].cache_state, "remote");

        // Loudness missing list excludes gdrive tracks.
        assert!(list_tracks_missing_replaygain(&conn).unwrap().is_empty());

        assert_eq!(remove_all_gdrive_folders(&conn).unwrap(), 1);
        assert!(get_tracks(&conn, 0, 10, false, "title", "asc").unwrap().is_empty());

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn local_track_shadows_duplicate_gdrive_track_and_unshadows_when_removed() {
        let temp_dir = std::env::temp_dir().join(format!(
            "tonedeaf_dedup_test_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let conn = open_database(&temp_dir.join("library.db")).unwrap();

        let local_folder = add_folder(&conn, "G:\\My Drive\\FLAC").unwrap();
        let gdrive_folder = add_gdrive_folder(&conn, "root_flac", "My Drive / FLAC").unwrap();
        let artist_id = crate::library::ensure_artist(&conn, "Radiohead").unwrap();
        conn.execute(
            "INSERT INTO albums (title, title_norm, artist_id, year, is_compilation)
             VALUES ('OK Computer', 'ok computer', ?1, 1997, 0)",
            [artist_id],
        )
        .unwrap();
        let album_id = conn.last_insert_rowid();

        conn.execute(
            "INSERT INTO tracks (
                folder_id, album_id, artist_id, path, path_norm, file_size, mtime,
                title, codec, track_number, disc_number, duration_ms, added_at, source_kind
             ) VALUES (
                ?1, ?2, ?3, 'G:\\My Drive\\FLAC\\01.flac', 'g:\\my drive\\flac\\01.flac',
                31457280, 100, 'Airbag', 'FLAC', 1, 1, 284000, 100, 'local'
             )",
            params![local_folder.id, album_id, artist_id],
        )
        .unwrap();
        let local_id = conn.last_insert_rowid();

        conn.execute(
            "INSERT INTO tracks (
                folder_id, album_id, artist_id, path, path_norm, file_size, mtime,
                title, codec, track_number, disc_number, duration_ms, added_at,
                source_kind, remote_id, remote_md5
             ) VALUES (
                ?1, ?2, ?3, 'gdrive://drv_1', 'gdrive://drv_1',
                31457280, 100, 'Airbag', 'FLAC', 1, 1, 284000, 100,
                'gdrive', 'drv_1', 'md5_1'
             )",
            params![gdrive_folder.id, album_id, artist_id],
        )
        .unwrap();

        conn.execute(
            "INSERT INTO tracks (
                folder_id, album_id, artist_id, path, path_norm, file_size, mtime,
                title, codec, track_number, disc_number, duration_ms, added_at,
                source_kind, remote_id, remote_md5
             ) VALUES (
                ?1, ?2, ?3, 'gdrive://drv_2', 'gdrive://drv_2',
                28000000, 100, 'Paranoid Android', 'FLAC', 2, 1, 383000, 100,
                'gdrive', 'drv_2', 'md5_2'
             )",
            params![gdrive_folder.id, album_id, artist_id],
        )
        .unwrap();

        conn.execute(
            "INSERT INTO tracks_fts (rowid, title, artist_name, album_title, genre)
             SELECT id, title, 'Radiohead', 'OK Computer', '' FROM tracks",
            [],
        )
        .unwrap();

        let tracks = get_tracks(&conn, 0, 50, false, "title", "asc").unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].title, "Airbag");
        assert_eq!(tracks[0].source_kind, "local");
        assert_eq!(tracks[1].title, "Paranoid Android");
        assert_eq!(tracks[1].source_kind, "gdrive");

        let albums = get_albums(&conn, 0, 10, "title").unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].track_count, 2);
        assert_eq!(albums[0].source_kind, "mixed");

        let album_detail = get_album_detail(&conn, album_id).unwrap().unwrap();
        assert_eq!(album_detail.album.track_count, 2);
        assert_eq!(album_detail.tracks.len(), 2);

        let artists = get_artists(&conn, 0, 10).unwrap();
        assert_eq!(artists[0].track_count, 2);
        let artist_detail = get_artist_detail(&conn, artist_id).unwrap().unwrap();
        assert_eq!(artist_detail.artist.track_count, 2);
        assert_eq!(artist_detail.tracks.len(), 2);

        let home = get_home_feed(&conn).unwrap();
        assert_eq!(home.stats.total_tracks, 2);

        let search = search_library(&conn, "Airbag", 10).unwrap();
        assert_eq!(search.tracks.len(), 1);
        assert_eq!(search.tracks[0].source_kind, "local");

        conn.execute("UPDATE tracks SET is_missing = 1 WHERE id = ?1", [local_id])
            .unwrap();
        let tracks_after = get_tracks(&conn, 0, 50, false, "title", "asc").unwrap();
        assert_eq!(tracks_after.len(), 2);
        assert!(tracks_after.iter().all(|t| t.source_kind == "gdrive"));
        let albums_after = get_albums(&conn, 0, 10, "title").unwrap();
        assert_eq!(albums_after[0].source_kind, "gdrive");

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn cloud_cache_lru_evicts_unpinned_and_preserves_pinned() {
        let temp_dir =
            std::env::temp_dir().join(format!("tonedeaf_cloud_cache_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();
        let db_path = temp_dir.join("lib.db");
        let conn = open_database(&db_path).unwrap();

        upsert_cloud_cache_entry(&conn, "r1", "gdrive", 1000, 500, false, "/cache/r1.part", 10)
            .unwrap();
        upsert_cloud_cache_entry(&conn, "r2", "gdrive", 1000, 600, true, "/cache/r2.flac", 20)
            .unwrap();
        upsert_cloud_cache_entry(&conn, "r3", "gdrive", 1000, 700, true, "/cache/r3.flac", 30)
            .unwrap();

        conn.execute("UPDATE cloud_cache_entries SET is_pinned = 1 WHERE remote_id = 'r1'", [])
            .unwrap();

        // Total = 1800 bytes. Limit = 1200 bytes.
        // r1 is pinned so it must be preserved; r2 (accessed at 20) should be evicted, leaving 1200 bytes.
        let evicted = evict_cloud_cache_lru(&conn, 1200, &["r3"]).unwrap();
        assert_eq!(evicted, vec!["/cache/r2.flac".to_string()]);
        assert!(get_cloud_cache_entry(&conn, "r1").unwrap().is_some());
        assert!(get_cloud_cache_entry(&conn, "r2").unwrap().is_none());
        assert!(get_cloud_cache_entry(&conn, "r3").unwrap().is_some());

        let (total, pinned) = get_cloud_cache_stats(&conn).unwrap();
        assert_eq!(total, 1200);
        assert_eq!(pinned, 500);

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn cloud_cache_unlimited_limit_zero_does_not_evict() {
        let temp_dir =
            std::env::temp_dir().join(format!("tonedeaf_cloud_unlim_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();
        let db_path = temp_dir.join("lib.db");
        let conn = open_database(&db_path).unwrap();

        upsert_cloud_cache_entry(&conn, "r1", "gdrive", 1000, 1000, true, "/cache/r1.flac", 10)
            .unwrap();
        upsert_cloud_cache_entry(&conn, "r2", "gdrive", 1000, 1000, true, "/cache/r2.flac", 20)
            .unwrap();

        let evicted = evict_cloud_cache_lru(&conn, 0, &[]).unwrap();
        assert!(evicted.is_empty());
        assert!(get_cloud_cache_entry(&conn, "r1").unwrap().is_some());
        assert!(get_cloud_cache_entry(&conn, "r2").unwrap().is_some());

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn cloud_cache_clear_preserves_pinned_unless_requested() {
        let temp_dir =
            std::env::temp_dir().join(format!("tonedeaf_cloud_clear_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();
        let db_path = temp_dir.join("lib.db");
        let conn = open_database(&db_path).unwrap();

        upsert_cloud_cache_entry(&conn, "p1", "gdrive", 1000, 1000, true, "/cache/p1.flac", 10)
            .unwrap();
        upsert_cloud_cache_entry(&conn, "u1", "gdrive", 1000, 1000, true, "/cache/u1.flac", 20)
            .unwrap();
        set_cloud_cache_pinned(&conn, "p1", true).unwrap();

        let cleared_unpinned = clear_cloud_cache_entries(&conn, false, &[]).unwrap();
        assert_eq!(cleared_unpinned, vec!["/cache/u1.flac".to_string()]);
        assert!(get_cloud_cache_entry(&conn, "p1").unwrap().is_some());
        assert!(get_cloud_cache_entry(&conn, "u1").unwrap().is_none());

        let cleared_all = clear_cloud_cache_entries(&conn, true, &[]).unwrap();
        assert_eq!(cleared_all, vec!["/cache/p1.flac".to_string()]);
        assert!(get_cloud_cache_entry(&conn, "p1").unwrap().is_none());

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn playlist_custom_cover_overrides_and_falls_back() {
        let temp_dir =
            std::env::temp_dir().join(format!("tonedeaf_pl_cover_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();
        let db_path = temp_dir.join("lib.db");
        let conn = open_database(&db_path).unwrap();

        let pl = create_playlist(&conn, "Road Trip").unwrap();
        assert!(!pl.has_custom_cover);
        assert_eq!(pl.cover_hash, None);

        set_playlist_cover(&conn, pl.id, Some("abc123")).unwrap();
        let detail = get_playlist_detail(&conn, pl.id).unwrap().unwrap();
        assert_eq!(detail.playlist.cover_hash.as_deref(), Some("abc123"));
        assert!(detail.playlist.has_custom_cover);

        let listed = list_playlists(&conn).unwrap();
        assert_eq!(listed[0].cover_hash.as_deref(), Some("abc123"));
        assert!(listed[0].has_custom_cover);

        set_playlist_cover(&conn, pl.id, None).unwrap();
        let reset = get_playlist_detail(&conn, pl.id).unwrap().unwrap();
        assert_eq!(reset.playlist.cover_hash, None);
        assert!(!reset.playlist.has_custom_cover);

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
