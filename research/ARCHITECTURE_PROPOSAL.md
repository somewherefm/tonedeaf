# Architecture Proposal (`ARCHITECTURE_PROPOSAL.md`)

> Reflects all product and technical decisions recorded in [DECISIONS.md](./DECISIONS.md) and [MVP_SCOPE.md](./MVP_SCOPE.md).

---

## 1. System Architecture

The application uses **Tauri 2** with a **Rust-owned backend** and a **React + TypeScript frontend** running in Windows WebView2.

```mermaid
flowchart TB
    subgraph UI["Frontend (React + TypeScript + Tailwind)"]
        Views["Presentational Views (Clean v1 / Future Skin Packs)"]
        Headless["Headless State & Hooks (PlayerStore, LibraryStore, ThemeStore)"]
        Views --> Headless
    end

    subgraph IPC["Tauri 2 Bridge"]
        Cmds["Typed Tauri Commands (invoke)"]
        Events["Backend Event Stream (playback:position, playback:state, library:scan_progress, library:updated)"]
        Assets["Asset / Custom Cover Protocol (asset://)"]
    end

    subgraph Core["Rust Core Crate (Platform-Agnostic)"]
        DB["SQLite + FTS5 (rusqlite)"]
        Scanner["Metadata & Cover Pipeline (lofty + image + sha2)"]
        Queue["Queue, Shuffle & History Logic"]
        Traits["Platform Traits (AudioBackend, StorageScanner, MediaSessionBridge)"]
    end

    subgraph Desktop["Windows Desktop Adapter Crates"]
        Audio["Rust-First Engine (Symphonia + audiopus + rubato + biquad + CPAL)"]
        FS["Filesystem Walker (walkdir)"]
        SMTC["Windows SMTC (souvlaki / windows-rs)"]
    end

    Headless <--> Cmds
    Events --> Headless
    Assets --> Views
    Cmds --> Core
    Core --> Traits
    Traits --> Desktop
```

---

## 2. Module Boundaries

### Rust Workspace Layout
1. **`crates/core` (Platform-Agnostic Domain & Data):**
   - `traits.rs`: Defines `AudioBackend` (player/URI-level), `StorageScanner`, and `MediaSessionBridge`.
   - `db.rs`: Sole owner of SQLite schema, migrations, FTS5 queries, playlists, favourites, playback history, and persisted queue state.
   - `library.rs`: Tag normalization, album grouping rules (`AlbumArtist` fallback, multi-disc sorting, compilation handling), move/rename re-matching, and SHA-256 resized cover caching.
   - `playback.rs`: Queue state machine, `shuffle_order`, repeat rules, and ReplayGain gain/peak math.
2. **`crates/audio_rust` (Desktop Audio Engine):**
   - Implements `AudioBackend` using `symphonia` (AAC-LC, ALAC, FLAC, MP3, WAV, Vorbis) + `audiopus` (Ogg/Opus via C `libopus`) + `rubato` (resampling) + 10-band `biquad` EQ + soft limiter + `cpal` (WASAPI Shared).
3. **`crates/platform_windows` (Windows 11 Integrations):**
   - Implements `StorageScanner` (`walkdir`) and `MediaSessionBridge` (`SystemMediaTransportControls` + media keys).
4. **`src-tauri` (App Shell & IPC):**
   - Thin Tauri command handlers, event emitter, window state persistence, structured logging (`tracing`), and `asset://` cover directory scope.

### Frontend Module Boundaries (Skin-Pack Ready)
- **`src/core/` (Headless Layer):**
  - Tauri IPC client, Zustand stores (`usePlayerStore`, `useThemeStore`), keyboard shortcut bindings, 60fps scrubber interpolation, and audio EQ state. Zero CSS/layout assumptions.
- **`src/themes/` (Token & Palette Layer):**
  - CSS variables for Light/Dark/System + paired Light/Dark variants of `Default Clean`, `Rose Pine`, `Catppuccin`, `Gruvbox`, `Tokyo Night`, and cached `Artwork Accent` overrides (enforcing WCAG AA contrast).
- **`src/ui/` (Presentational Layer — Clean v1):**
  - Consumes `src/core/` hooks exclusively. In post-MVP v1.2, a skin pack replaces `src/ui/` while reusing `src/core/` unchanged.

---

## 3. Data Flow

1. **Library Scan:** User clicks Rescan (or launch auto-scan runs) → `src-tauri` spawns background scan task → `StorageScanner` yields audio paths → `lofty` reads tags, audio stream properties, and pictures → `core/library` deduplicates & resizes covers to disk → `rusqlite` reconciles missing/moved files and batch-upserts in a single transaction → emits `library:scan_progress` and `library:updated` → frontend refreshes virtualized views.
2. **Search:** User types in Search → debounced `invoke("search_library", { query })` → SQLite FTS5 prefix `MATCH` (`query*`) with `bm25()` ranking → returns lightweight track/album/artist DTOs.
3. **Playback:** User plays track/album → `core/playback` updates queue & persists to SQLite → calls `AudioBackend::play_uri()` → audio thread decodes, normalizes channels/rate, applies ReplayGain + 10-band EQ + soft limiter, writes to CPAL → emits `playback:position` (~4–5 Hz, interpolated at 60fps in React) and `playback:state` → updates scrubber & Windows SMTC; position is periodically persisted to SQLite every few seconds.

---

## 4. Database Structure Proposal (SQLite + FTS5)

`rusqlite` operates in **WAL mode** (`PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;`).

```mermaid
erDiagram
    MUSIC_FOLDERS ||--o{ TRACKS : contains
    ALBUMS ||--o{ TRACKS : groups
    ARTISTS ||--o{ ALBUMS : primary_artist
    TRACKS ||--o{ PLAYLIST_TRACKS : included_in
    PLAYLISTS ||--o{ PLAYLIST_TRACKS : orders
    TRACKS ||--o{ PLAY_HISTORY : logged_in
    TRACKS ||--o{ QUEUE_ITEMS : queued_in

    MUSIC_FOLDERS {
        int id PK
        text path UK
        int last_scanned_at
    }
    ARTISTS {
        int id PK
        text name UK
        text sort_name
    }
    ALBUMS {
        int id PK
        text title
        int artist_id FK
        int year
        text cover_hash
        text accent_palette_json
        int is_compilation
    }
    TRACKS {
        int id PK
        int folder_id FK
        int album_id FK
        int artist_id FK
        text path
        text path_norm UK
        int file_size
        int mtime
        int is_missing
        int missing_since
        text title
        text genre
        text codec
        int bitrate_kbps
        int sample_rate
        int channels
        int track_number
        int disc_number
        int duration_ms
        real replaygain_track_db
        real replaygain_track_peak
        real replaygain_album_db
        real replaygain_album_peak
        int play_count
        int is_favourite
        int added_at
    }
    PLAYLISTS {
        int id PK
        text name
        int created_at
        int updated_at
    }
    PLAYLIST_TRACKS {
        int playlist_id FK
        int position
        int track_id FK
    }
    PLAY_HISTORY {
        int id PK
        int track_id FK
        int played_at
    }
    QUEUE_ITEMS {
        int position PK
        int track_id FK
        int shuffle_order
    }
```

- **External-Content FTS5 (`tracks_fts`):** Uses `content='tracks'` with `unicode61` tokenizer (and explicit rebuild/sync during scan transactions) for prefix queries (`query*`). *Note:* `unicode61` does not segment CJK text; if CJK search becomes a priority, an auxiliary `trigram` FTS5 table or `LIKE` fallback can be added.
- **App State (`app_state` key-value table):** Stores `current_queue_index`, `last_position_ms`, `queue_source`, `shuffle_enabled`, `repeat_mode`, `volume`, `output_device_id`, and `eq_gains_json`.

---

## 5. Audio Playback Architecture (Rust-First)

```mermaid
flowchart LR
    URI["Source URI (file://...)"] --> Demux["Symphonia Demuxer / Ogg"]
    Demux --> Dec["Symphonia (AAC-LC/ALAC/FLAC/MP3/WAV) or audiopus (Opus)"]
    Dec --> Chan["Channel Upmix / Downmix (to device channels)"]
    Chan --> Resample["rubato Resampler (if rate != device rate)"]
    Resample --> Ring["Lock-Free SPSC Ring Buffer (with seek generation tag)"]
    Ring --> DSP["Click-Free Ramp + ReplayGain + 10-Band Biquad EQ + Soft Limiter"]
    DSP --> CPAL["CPAL Output Callback (WASAPI Shared + Device Rebuild)"]
```

- **Codec Scope & Build Note:** `audiopus` wraps C `libopus` (requires CMake/C toolchain at build time). Symphonia's AAC decoder supports **AAC-LC** only (HE-AAC/SBR files are unsupported).
- **Gapless Handoff:** Decode thread pre-opens the next queued URI before EOF, normalizes channel count (e.g., mono or 5.1 → stereo) and sample rate (`rubato`), and pushes into the same SPSC ring buffer (`rtrb`) without closing the CPAL stream.
- **Click-Free Seeking & Generation Counter:** Seeking increments an `AtomicU64` generation counter so the CPAL callback discards stale pre-seek frames, applies a short (~5–10ms) fade-out/fade-in ramp on pause/resume/seek/volume changes, and resets the sample position counter.
- **Device Selection & Hotplug:** `select_output_device` and CPAL error/rate-change callbacks trigger clean CPAL stream teardown, `rubato` re-initialization for the new device sample rate, and stream rebuild.
- **Clipping Protection:** ReplayGain boost + positive EQ gain can exceed `0 dBFS`; applying peak-aware ReplayGain headroom plus a gentle soft limiter/preamp prevents digital clipping.

---

## 6. Library Scanning & Artwork Caching Architecture

1. **Startup / Manual Trigger:** Walk configured `MUSIC_FOLDERS` with `walkdir` and canonicalize `path_norm` (case-insensitive Windows key).
2. **Incremental Diff & Missing-File Grace Period:**
   - Unchanged `(path_norm, file_size, mtime)` → skip tag parsing.
   - Missing on disk → set `is_missing = 1, missing_since = now` (never delete immediately; purge only after configurable grace period or explicit user action).
   - New path → check `is_missing = 1` rows for a match on `(file_size, duration_ms, title, artist, album)` to preserve favourites/playlists/history across renames/moves; otherwise insert.
3. **Cover Art Pipeline:** Extract front cover (or `cover.jpg` / `folder.jpg` fallback), hash raw bytes (`SHA-256`), resize with `image` crate (`800x800` + `300x300` WebP/JPEG), and optionally extract & cache the dominant artwork accent palette per `cover_hash` with WCAG AA contrast clamping.

---

## 7. Frontend / Backend Communication

- **Commands (`invoke`):** Paginated/virtualized queries (`get_albums`, `get_album_detail`, `get_tracks`, `search_library`), player controls (`player_play_uri`, `player_pause`, `player_seek_ms`, `player_set_eq`), device enumeration (`list_output_devices`, `select_output_device`), and playlist/favourite mutations.
- **Events (`emit`):** `playback:state`, `playback:position` (`4–5 Hz`, interpolated at 60fps in React), `library:scan_progress`, `library:updated`.
- **Artwork Serving:** WebView2 loads cached thumbnails directly via Tauri's `asset://` protocol scoped strictly to `$APPDATA/covers/`.

---

## 8. Platform Abstraction & Future Android Considerations

| Responsibility | Windows v1 (`crates/platform_windows` + `audio_rust`) | Future Android v2 (`crates/platform_android`) |
|---|---|---|
| **Audio Playback** | `Symphonia + audiopus + rubato + biquad + CPAL` | Android `Media3 ExoPlayer` + `MediaSessionService` (foreground service owns queue & gapless) |
| **File Discovery** | `walkdir` over local paths (`file://`) | `MediaStore` (`READ_MEDIA_AUDIO`) + SAF `content://` via `ContentResolver` |
| **OS Media Controls** | Windows SMTC (`souvlaki` / `windows-rs`) | `MediaSession` notification & lock-screen controls |
| **DB / Search / Queue / UI** | **Shared** (`crates/core` + React `src/core/` & `src/ui/`) | **Shared** (`crates/core` + responsive React UI) |
