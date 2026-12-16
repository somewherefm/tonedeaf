use crate::library::{
    ensure_artist, ensure_cover_cached, extract_main_artist, extract_track_metadata, normalize_key,
};
use crate::traits::CoreError;
use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey, Tag};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Deserialize)]
pub struct TrackMetadataUpdate {
    pub title: String,
    pub artist: String,
    pub album_artist: Option<String>,
    pub album: String,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub cover_image_path: Option<String>,
    pub remove_cover: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AlbumMetadataUpdate {
    pub album: String,
    pub album_artist: String,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub cover_image_path: Option<String>,
    pub remove_cover: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MusicBrainzMatch {
    pub recording_mbid: String,
    pub release_mbid: Option<String>,
    pub release_group_mbid: Option<String>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_number: Option<u32>,
    pub score: i32,
    pub direct_cover_url: Option<String>,
    pub source: String,
}

fn load_cover_picture(cover_path: Option<&str>) -> Result<Option<Picture>, CoreError> {
    let Some(path_str) = cover_path.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let bytes = fs::read(path_str)
        .map_err(|e| CoreError::Storage(format!("failed to read cover image '{path_str}': {e}")))?;
    if bytes.is_empty() {
        return Ok(None);
    }
    let mut cursor = Cursor::new(bytes);
    let mut pic = Picture::from_reader(&mut cursor)
        .map_err(|e| CoreError::Storage(format!("unsupported cover image format: {e}")))?;
    pic.set_pic_type(PictureType::CoverFront);
    Ok(Some(pic))
}

fn write_tags_to_file(
    path: &Path,
    title: Option<&str>,
    artist: Option<&str>,
    album_artist: Option<Option<&str>>,
    album: Option<&str>,
    genre: Option<Option<&str>>,
    year: Option<Option<i32>>,
    track_number: Option<Option<u32>>,
    disc_number: Option<Option<u32>>,
    new_picture: Option<&Picture>,
    remove_cover: bool,
) -> Result<(), CoreError> {
    let mut tagged_file = Probe::open(path)
        .map_err(|e| CoreError::Storage(format!("failed to open '{}': {e}", path.display())))?
        .options(ParseOptions::new().read_properties(false))
        .read()
        .map_err(|e| CoreError::Storage(format!("failed to parse '{}': {e}", path.display())))?;

    let tag_type = tagged_file.primary_tag_type();
    if tagged_file.primary_tag().is_none() {
        tagged_file.insert_tag(Tag::new(tag_type));
    }

    let tag = tagged_file
        .primary_tag_mut()
        .ok_or_else(|| CoreError::Storage("audio container does not support primary tags".into()))?;

    if let Some(v) = title {
        let t = v.trim();
        if t.is_empty() {
            tag.remove_title();
        } else {
            tag.set_title(t.to_string());
        }
    }
    if let Some(v) = artist {
        let a = v.trim();
        if a.is_empty() {
            tag.remove_artist();
        } else {
            tag.set_artist(a.to_string());
        }
    }
    if let Some(opt_aa) = album_artist {
        match opt_aa.map(str::trim).filter(|s| !s.is_empty()) {
            Some(aa) => {
                tag.insert_text(ItemKey::AlbumArtist, aa.to_string());
            }
            None => {
                tag.remove_key(&ItemKey::AlbumArtist);
            }
        }
    }
    if let Some(v) = album {
        let al = v.trim();
        if al.is_empty() {
            tag.remove_album();
        } else {
            tag.set_album(al.to_string());
        }
    }
    if let Some(opt_g) = genre {
        match opt_g.map(str::trim).filter(|s| !s.is_empty()) {
            Some(g) => tag.set_genre(g.to_string()),
            None => tag.remove_genre(),
        }
    }
    if let Some(opt_y) = year {
        match opt_y.filter(|&y| y > 0) {
            Some(y) => tag.set_year(y as u32),
            None => tag.remove_year(),
        }
    }
    if let Some(opt_tn) = track_number {
        match opt_tn.filter(|&n| n > 0) {
            Some(n) => tag.set_track(n),
            None => tag.remove_track(),
        }
    }
    if let Some(opt_dn) = disc_number {
        match opt_dn.filter(|&n| n > 0) {
            Some(n) => tag.set_disk(n),
            None => tag.remove_disk(),
        }
    }

    if remove_cover {
        tag.remove_picture_type(PictureType::CoverFront);
    } else if let Some(pic) = new_picture {
        tag.remove_picture_type(PictureType::CoverFront);
        tag.push_picture(pic.clone());
    }

    tagged_file
        .save_to_path(path, WriteOptions::default())
        .map_err(|e| CoreError::Storage(format!("failed to save tags to '{}': {e}", path.display())))?;

    Ok(())
}

fn ensure_or_update_album(
    conn: &Connection,
    title: &str,
    artist_id: i64,
    year: Option<i32>,
    cover_hash: Option<&str>,
    replace_cover: bool,
    is_compilation: bool,
) -> Result<i64, CoreError> {
    let trimmed = if title.trim().is_empty() {
        "Unknown Album"
    } else {
        title.trim()
    };
    let title_norm = normalize_key(trimmed);

    if let Some((id, existing_cover)) = conn
        .query_row(
            "SELECT id, cover_hash FROM albums WHERE title_norm = ?1 AND artist_id = ?2",
            params![title_norm, artist_id],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)),
        )
        .optional()?
    {
        if replace_cover {
            conn.execute(
                "UPDATE albums SET cover_hash = ?1, year = COALESCE(?2, year), accent_palette_json = NULL WHERE id = ?3",
                params![cover_hash, year, id],
            )?;
        } else if existing_cover.is_none() && cover_hash.is_some() {
            conn.execute(
                "UPDATE albums SET cover_hash = ?1 WHERE id = ?2",
                params![cover_hash, id],
            )?;
        }
        return Ok(id);
    }

    conn.execute(
        "INSERT INTO albums (title, title_norm, artist_id, year, cover_hash, is_compilation)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            trimmed,
            title_norm,
            artist_id,
            year,
            cover_hash,
            if is_compilation { 1 } else { 0 }
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

fn sync_track_row_from_disk(
    conn: &Connection,
    track_id: i64,
    path: &Path,
    cover_cache_dir: &Path,
    replace_album_cover: bool,
) -> Result<(), CoreError> {
    let meta = fs::metadata(path)
        .map_err(|e| CoreError::Storage(format!("failed to stat '{}': {e}", path.display())))?;
    let file_size = meta.len() as i64;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let extracted = extract_track_metadata(path);
    let cover_hash = extracted
        .cover_bytes
        .as_deref()
        .and_then(|b| ensure_cover_cached(b, cover_cache_dir));

    let track_artist_id = ensure_artist(conn, &extracted.artist)?;
    let raw_album_artist = if extracted.is_compilation {
        extracted.album_artist.as_deref().unwrap_or("Various Artists")
    } else {
        extracted.album_artist.as_deref().unwrap_or(&extracted.artist)
    };
    let album_artist_name = extract_main_artist(raw_album_artist);
    let album_artist_id = ensure_artist(conn, &album_artist_name)?;
    let album_id = ensure_or_update_album(
        conn,
        &extracted.album,
        album_artist_id,
        extracted.year,
        cover_hash.as_deref(),
        replace_album_cover,
        extracted.is_compilation,
    )?;

    conn.execute(
        "UPDATE tracks SET
            album_id = ?1, artist_id = ?2, file_size = ?3, mtime = ?4,
            title = ?5, genre = ?6, track_number = ?7, disc_number = ?8
         WHERE id = ?9",
        params![
            album_id,
            track_artist_id,
            file_size,
            mtime,
            extracted.title,
            extracted.genre,
            extracted.track_number,
            extracted.disc_number,
            track_id,
        ],
    )?;

    conn.execute("DELETE FROM tracks_fts WHERE rowid = ?1", [track_id])?;
    conn.execute(
        "INSERT INTO tracks_fts (rowid, title, artist_name, album_title, genre)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            track_id,
            extracted.title,
            extracted.artist,
            extracted.album,
            extracted.genre.as_deref().unwrap_or("")
        ],
    )?;

    Ok(())
}

fn cleanup_orphaned_entities(conn: &Connection) -> Result<(), CoreError> {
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

pub fn update_track_metadata_and_sync(
    conn: &mut Connection,
    track_id: i64,
    cover_cache_dir: &Path,
    update: &TrackMetadataUpdate,
) -> Result<(), CoreError> {
    let raw_path: String = conn.query_row(
        "SELECT path FROM tracks WHERE id = ?1",
        [track_id],
        |r| r.get(0),
    )?;
    let path = Path::new(&raw_path);
    let pic = load_cover_picture(update.cover_image_path.as_deref())?;
    let cover_changed = update.remove_cover || pic.is_some();

    write_tags_to_file(
        path,
        Some(&update.title),
        Some(&update.artist),
        Some(update.album_artist.as_deref()),
        Some(&update.album),
        Some(update.genre.as_deref()),
        Some(update.year),
        Some(update.track_number),
        Some(update.disc_number),
        pic.as_ref(),
        update.remove_cover,
    )?;

    let tx = conn.transaction()?;
    sync_track_row_from_disk(&tx, track_id, path, cover_cache_dir, cover_changed)?;
    cleanup_orphaned_entities(&tx)?;
    tx.commit()?;
    Ok(())
}

pub fn update_album_metadata_and_sync(
    conn: &mut Connection,
    album_id: i64,
    cover_cache_dir: &Path,
    update: &AlbumMetadataUpdate,
) -> Result<(), CoreError> {
    let mut stmt = conn.prepare("SELECT id, path FROM tracks WHERE album_id = ?1 AND is_missing = 0")?;
    let tracks: Vec<(i64, String)> = stmt
        .query_map([album_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    let pic = load_cover_picture(update.cover_image_path.as_deref())?;
    let cover_changed = update.remove_cover || pic.is_some();

    for (_, raw_path) in &tracks {
        write_tags_to_file(
            Path::new(raw_path),
            None,
            None,
            Some(Some(&update.album_artist)),
            Some(&update.album),
            Some(update.genre.as_deref()),
            Some(update.year),
            None,
            None,
            pic.as_ref(),
            update.remove_cover,
        )?;
    }

    let tx = conn.transaction()?;
    for (track_id, raw_path) in &tracks {
        sync_track_row_from_disk(
            &tx,
            *track_id,
            Path::new(raw_path),
            cover_cache_dir,
            cover_changed,
        )?;
    }
    cleanup_orphaned_entities(&tx)?;
    tx.commit()?;
    Ok(())
}

/// Applies a track metadata update purely inside SQLite + cover cache without writing to the
/// audio file on disk yet (used when the file is currently locked by active playback).
pub fn apply_track_metadata_db_only(
    conn: &mut Connection,
    track_id: i64,
    cover_cache_dir: &Path,
    update: &TrackMetadataUpdate,
) -> Result<String, CoreError> {
    let raw_path: String = conn.query_row(
        "SELECT path FROM tracks WHERE id = ?1",
        [track_id],
        |r| r.get(0),
    )?;
    let existing_cover_hash: Option<String> = conn
        .query_row(
            "SELECT al.cover_hash FROM tracks t JOIN albums al ON al.id = t.album_id WHERE t.id = ?1",
            [track_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();

    let new_cover_hash = if update.remove_cover {
        None
    } else if let Some(path_str) = update
        .cover_image_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let bytes = fs::read(path_str)
            .map_err(|e| CoreError::Storage(format!("failed to read cover image '{path_str}': {e}")))?;
        ensure_cover_cached(&bytes, cover_cache_dir)
    } else {
        existing_cover_hash
    };
    let cover_changed = update.remove_cover || update.cover_image_path.is_some();

    let tx = conn.transaction()?;
    let track_artist_id = ensure_artist(&tx, &update.artist)?;
    let raw_album_artist = update
        .album_artist
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&update.artist);
    let album_artist_name = extract_main_artist(raw_album_artist);
    let album_artist_id = ensure_artist(&tx, &album_artist_name)?;
    let album_id = ensure_or_update_album(
        &tx,
        &update.album,
        album_artist_id,
        update.year,
        new_cover_hash.as_deref(),
        cover_changed,
        false,
    )?;

    let title_trimmed = if update.title.trim().is_empty() {
        "Unknown Track"
    } else {
        update.title.trim()
    };
    let genre_clean = update
        .genre
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    tx.execute(
        "UPDATE tracks SET album_id = ?1, artist_id = ?2, title = ?3, genre = ?4, track_number = ?5, disc_number = ?6 WHERE id = ?7",
        params![
            album_id,
            track_artist_id,
            title_trimmed,
            genre_clean,
            update.track_number,
            update.disc_number,
            track_id,
        ],
    )?;
    tx.execute("DELETE FROM tracks_fts WHERE rowid = ?1", [track_id])?;
    tx.execute(
        "INSERT INTO tracks_fts (rowid, title, artist_name, album_title, genre) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            track_id,
            title_trimmed,
            update.artist.trim(),
            update.album.trim(),
            genre_clean.as_deref().unwrap_or("")
        ],
    )?;
    cleanup_orphaned_entities(&tx)?;
    tx.commit()?;
    Ok(raw_path)
}

/// Flushes a deferred track tag write to disk and refreshes `file_size` / `mtime` in SQLite.
pub fn write_deferred_track_tags(
    conn: &Connection,
    track_id: i64,
    path: &Path,
    update: &TrackMetadataUpdate,
) -> Result<(), CoreError> {
    let pic = load_cover_picture(update.cover_image_path.as_deref())?;
    write_tags_to_file(
        path,
        Some(&update.title),
        Some(&update.artist),
        Some(update.album_artist.as_deref()),
        Some(&update.album),
        Some(update.genre.as_deref()),
        Some(update.year),
        Some(update.track_number),
        Some(update.disc_number),
        pic.as_ref(),
        update.remove_cover,
    )?;
    if let Ok(meta) = fs::metadata(path) {
        let file_size = meta.len() as i64;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let _ = conn.execute(
            "UPDATE tracks SET file_size = ?1, mtime = ?2 WHERE id = ?3",
            params![file_size, mtime, track_id],
        );
    }
    Ok(())
}

/// Applies an album metadata update in SQLite + writes any unlocked tracks immediately, returning
/// `(track_id, path)` pairs for any tracks skipped (`locked_track_id`) so they can be flushed later.
pub fn apply_album_metadata_with_deferral(
    conn: &mut Connection,
    album_id: i64,
    cover_cache_dir: &Path,
    update: &AlbumMetadataUpdate,
    locked_track_id: Option<i64>,
) -> Result<Vec<(i64, String)>, CoreError> {
    let mut stmt = conn.prepare("SELECT id, path FROM tracks WHERE album_id = ?1 AND is_missing = 0")?;
    let tracks: Vec<(i64, String)> = stmt
        .query_map([album_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    let pic = load_cover_picture(update.cover_image_path.as_deref())?;
    let cover_changed = update.remove_cover || pic.is_some();

    let mut deferred = Vec::new();
    for (tid, raw_path) in &tracks {
        if locked_track_id == Some(*tid) {
            deferred.push((*tid, raw_path.clone()));
            continue;
        }
        write_tags_to_file(
            Path::new(raw_path),
            None,
            None,
            Some(Some(&update.album_artist)),
            Some(&update.album),
            Some(update.genre.as_deref()),
            Some(update.year),
            None,
            None,
            pic.as_ref(),
            update.remove_cover,
        )?;
    }

    let existing_cover: Option<String> = conn
        .query_row("SELECT cover_hash FROM albums WHERE id = ?1", [album_id], |r| r.get(0))
        .optional()?
        .flatten();
    let new_cover_hash = if update.remove_cover {
        None
    } else if let Some(path_str) = update
        .cover_image_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let bytes = fs::read(path_str)
            .map_err(|e| CoreError::Storage(format!("failed to read cover image '{path_str}': {e}")))?;
        ensure_cover_cached(&bytes, cover_cache_dir)
    } else {
        existing_cover
    };

    let tx = conn.transaction()?;
    let album_artist_name = extract_main_artist(&update.album_artist);
    let album_artist_id = ensure_artist(&tx, &album_artist_name)?;
    let target_album_id = ensure_or_update_album(
        &tx,
        &update.album,
        album_artist_id,
        update.year,
        new_cover_hash.as_deref(),
        cover_changed,
        false,
    )?;
    let genre_clean = update
        .genre
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    for (tid, raw_path) in &tracks {
        if locked_track_id == Some(*tid) {
            tx.execute(
                "UPDATE tracks SET album_id = ?1, genre = ?2 WHERE id = ?3",
                params![target_album_id, genre_clean, tid],
            )?;
        } else {
            sync_track_row_from_disk(&tx, *tid, Path::new(raw_path), cover_cache_dir, cover_changed)?;
        }
    }
    cleanup_orphaned_entities(&tx)?;
    tx.commit()?;
    Ok(deferred)
}

pub fn write_deferred_album_track_tags(
    conn: &Connection,
    track_id: i64,
    path: &Path,
    update: &AlbumMetadataUpdate,
) -> Result<(), CoreError> {
    let pic = load_cover_picture(update.cover_image_path.as_deref())?;
    write_tags_to_file(
        path,
        None,
        None,
        Some(Some(&update.album_artist)),
        Some(&update.album),
        Some(update.genre.as_deref()),
        Some(update.year),
        None,
        None,
        pic.as_ref(),
        update.remove_cover,
    )?;
    if let Ok(meta) = fs::metadata(path) {
        let file_size = meta.len() as i64;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let _ = conn.execute(
            "UPDATE tracks SET file_size = ?1, mtime = ?2 WHERE id = ?3",
            params![file_size, mtime, track_id],
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[test]
    fn writes_tags_to_wav_and_syncs_round_trip() {
        let temp_dir = std::env::temp_dir().join(format!(
            "tonedeaf_meta_edit_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let wav_path = temp_dir.join("sample.wav");

        // Minimal valid 16-bit mono PCM WAV (8 samples of silence).
        let data_bytes: [u8; 16] = [0; 16];
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_bytes.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&44100u32.to_le_bytes());
        wav.extend_from_slice(&(44100u32 * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data_bytes.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data_bytes);
        fs::write(&wav_path, wav).unwrap();

        write_tags_to_file(
            &wav_path,
            Some("Updated Title"),
            Some("Updated Artist"),
            Some(Some("Main Artist")),
            Some("Updated Album"),
            Some(Some("Electronic")),
            Some(Some(2025)),
            Some(Some(3)),
            Some(Some(1)),
            None,
            false,
        )
        .unwrap();

        let extracted = extract_track_metadata(&wav_path);
        assert_eq!(extracted.title, "Updated Title");
        assert_eq!(extracted.artist, "Updated Artist");
        assert_eq!(extracted.album, "Updated Album");

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
