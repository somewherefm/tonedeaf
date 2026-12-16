use crate::db::{
    add_tracks_to_playlist, create_playlist, get_playlist_detail, get_track_by_path_norm,
    PlaylistSummary,
};
use crate::library::normalize_path;
use crate::traits::CoreError;
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct M3uImportSummary {
    pub playlist: PlaylistSummary,
    pub imported_count: usize,
    pub skipped_count: usize,
}

pub fn export_playlist_m3u8(
    conn: &Connection,
    playlist_id: i64,
    out_path: &Path,
) -> Result<usize, CoreError> {
    let detail = get_playlist_detail(conn, playlist_id)?
        .ok_or_else(|| CoreError::Storage("playlist not found".into()))?;

    let mut out = String::from("#EXTM3U\n");
    for track in &detail.tracks {
        let secs = (track.duration_ms / 1000) as i64;
        out.push_str(&format!(
            "#EXTINF:{},{} - {}\n{}\n",
            secs, track.artist, track.title, track.path
        ));
    }

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    fs::write(out_path, out.as_bytes())
        .map_err(|e| CoreError::Storage(format!("failed to write m3u8 '{}': {e}", out_path.display())))?;

    Ok(detail.tracks.len())
}

fn find_track_id_by_filename(conn: &Connection, file_name: &str) -> Result<Option<i64>, CoreError> {
    let suffix_win = format!("%\\{}", file_name.to_lowercase());
    let suffix_unix = format!("%/{}", file_name.to_lowercase());
    let id = conn
        .query_row(
            "SELECT id FROM tracks WHERE is_missing = 0 AND (path_norm LIKE ?1 OR path_norm LIKE ?2) LIMIT 1",
            rusqlite::params![suffix_win, suffix_unix],
            |r| r.get(0),
        )
        .optional()?;
    Ok(id)
}

pub fn import_playlist_m3u8(
    conn: &mut Connection,
    m3u_path: &Path,
) -> Result<M3uImportSummary, CoreError> {
    let raw = fs::read_to_string(m3u_path)
        .map_err(|e| CoreError::Storage(format!("failed to read m3u8 '{}': {e}", m3u_path.display())))?;
    let content = raw.strip_prefix('\u{feff}').unwrap_or(&raw);

    let base_dir = m3u_path.parent().unwrap_or_else(|| Path::new(""));
    let mut matched_ids = Vec::new();
    let mut skipped_count = 0usize;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let candidate = Path::new(trimmed);
        let resolved: PathBuf = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            base_dir.join(candidate)
        };
        let norm = normalize_path(&resolved.to_string_lossy());

        if let Some(track) = get_track_by_path_norm(conn, &norm)? {
            matched_ids.push(track.id);
            continue;
        }

        let raw_norm = normalize_path(trimmed);
        if let Some(track) = get_track_by_path_norm(conn, &raw_norm)? {
            matched_ids.push(track.id);
            continue;
        }

        if let Some(fname) = candidate.file_name().and_then(|s| s.to_str()) {
            if let Some(id) = find_track_id_by_filename(conn, fname)? {
                matched_ids.push(id);
                continue;
            }
        }

        skipped_count += 1;
    }

    let playlist_name = m3u_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Imported Playlist");

    let mut playlist = create_playlist(conn, playlist_name)?;
    let imported_count = matched_ids.len();
    add_tracks_to_playlist(conn, playlist.id, &matched_ids)?;
    if let Some(detail) = get_playlist_detail(conn, playlist.id)? {
        playlist = detail.playlist;
    }

    Ok(M3uImportSummary {
        playlist,
        imported_count,
        skipped_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{add_folder, open_database};
    use crate::library::ensure_artist;
    use std::time::UNIX_EPOCH;

    #[test]
    fn m3u8_export_and_import_roundtrip() {
        let temp_dir = std::env::temp_dir().join(format!(
            "tonedeaf_m3u8_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let db_path = temp_dir.join("library.db");
        let mut conn = open_database(&db_path).unwrap();

        let folder = add_folder(&conn, temp_dir.to_str().unwrap()).unwrap();
        let artist_id = ensure_artist(&conn, "Test Artist").unwrap();
        conn.execute(
            "INSERT INTO albums (title, title_norm, artist_id, is_compilation) VALUES ('Test Album', 'test album', ?1, 0)",
            [artist_id],
        )
        .unwrap();
        let album_id = conn.last_insert_rowid();
        let track_path = temp_dir.join("song_one.flac");
        let track_path_str = track_path.to_string_lossy().into_owned();
        let track_norm = normalize_path(&track_path_str);
        conn.execute(
            "INSERT INTO tracks (folder_id, album_id, artist_id, path, path_norm, file_size, mtime, title, codec, duration_ms, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 100, 1, 'Song One', 'FLAC', 120000, 1)",
            rusqlite::params![folder.id, album_id, artist_id, track_path_str, track_norm],
        )
        .unwrap();
        let track_id = conn.last_insert_rowid();

        let pl = create_playlist(&conn, "My Mix").unwrap();
        add_tracks_to_playlist(&mut conn, pl.id, &[track_id]).unwrap();

        let m3u_path = temp_dir.join("My Mix.m3u8");
        let exported = export_playlist_m3u8(&conn, pl.id, &m3u_path).unwrap();
        assert_eq!(exported, 1);

        let summary = import_playlist_m3u8(&mut conn, &m3u_path).unwrap();
        assert_eq!(summary.imported_count, 1);
        assert_eq!(summary.skipped_count, 0);

        // Relative entry + missing entry test
        let rel_m3u = temp_dir.join("Relative.m3u8");
        fs::write(&rel_m3u, "#EXTM3U\nsong_one.flac\nmissing_track.mp3\n").unwrap();
        let rel_summary = import_playlist_m3u8(&mut conn, &rel_m3u).unwrap();
        assert_eq!(rel_summary.imported_count, 1);
        assert_eq!(rel_summary.skipped_count, 1);

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
