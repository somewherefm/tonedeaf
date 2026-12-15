# Feature Discovery & Inventory

> **Status:** Finalized (post-interview). See [MVP_SCOPE.md](./MVP_SCOPE.md) and [DECISIONS.md](./DECISIONS.md) for locked v1 decisions.

---

## 1. Core MVP Candidates

| Feature | Usefulness | Implementation Complexity | Notes |
|---|---|---|---|
| **Multiple music folders + manual rescan** | Essential — users rarely keep all music in one directory | Low–Medium | Persist folder list in SQLite; run incremental `mtime` + size scan. |
| **Incremental metadata & artwork extraction** | Essential — fast startup and low disk/RAM overhead | Medium | Use `lofty` for tags/pictures; resize & cache cover art thumbnails on disk. |
| **Library browsing (Albums, Artists, Tracks, Playlists)** | Essential — tag-first browsing without folder clutter | Medium | Virtualized lists/grids; filename/folder fallback when tags are missing. |
| **Core audio playback (MP3, FLAC, M4A/AAC-LC, WAV, Opus, ALAC)** | Essential — covers all required local formats | High | Rust-first (`Symphonia + CPAL + rubato + audiopus`). |
| **Gapless playback, ReplayGain (with limiter) & 10-band EQ** | Essential — confirmed for v1 *(EQ/ReplayGain may slip to v1.0.x if needed)* | High | Channel-normalized gapless + lock-free biquad EQ + soft limiter. |
| **Output device selection & hotplug recovery** | Essential — expected on desktop | Medium–High | CPAL device enumeration + stream rebuild on device/rate change. |
| **Queue persistence across restarts** | Essential — resume queue, `shuffle_order`, and position | Low | Persisted periodically in SQLite until cleared. |
| **Startup + manual rescan (with auto-rescan toggle)** | Essential — keeps library fresh without background watcher overhead | Low–Medium | Incremental `mtime` + `file_size` diff in Rust. |
| **Light/Dark/System + Curated Palettes + Artwork Accent** | High — Rose Pine, Catppuccin Mocha, Gruvbox, Tokyo Night | Low | CSS token architecture over Clean v1 layout. |
| **Accurate seeking, volume, shuffle, repeat** | Essential — baseline player expectations | Medium | Seeking accuracy depends on decoder/container support (VBR MP3, M4A). |
| **Queue management (Play Next, Add to Queue, reorder, remove)** | Essential — core daily listening workflow | Medium | Keep queue state in backend/store; consider persistence across restarts. |
| **Playlists (create, rename, delete, add/remove/reorder tracks)** | Essential — core local library feature | Low–Medium | Stored in SQLite (`playlists` + `playlist_tracks` with position). |
| **Favourites (heart/like tracks & filter view)** | Essential — requested explicitly | Low | Boolean/timestamp column on `tracks` or dedicated `favourites` table. |
| **Playback history (Recently Played)** | Essential — requested explicitly | Low | Log play events in SQLite with timestamp. |
| **Fast local search (FTS5)** | Essential — critical for libraries >500 tracks | Low–Medium | SQLite FTS5 across title, artist, album, and file path. |
| **Windows SMTC & media keys** | High — expected by Windows 11 users (lock screen, keyboard keys) | Medium | Requires native WinRT (`windows` crate / `souvlaki`) tied to `HWND`. |
| **Light & Dark theme (system-aware)** | High — expected on Windows 11 | Low | CSS variables / Tailwind theme tokens. |

---

## 2. Important Post-MVP Features

| Feature | Usefulness | Implementation Complexity | Notes |
|---|---|---|---|
| **Built-in metadata & artwork editing + MusicBrainz lookup (v1.1)** | High — fixes unknown artists/albums cleanly | Medium–High | Deferred from v1 to avoid Windows file-locking & tag-corruption risks; opt-in MusicBrainz + Cover Art Archive. |
| **Structural Skin Packs (v1.2)** | High — TUI, Neo-Brutal, Retro CRT/Win98, Neumorphism | High | Separate skinpack package/repo swapping `src/ui/` over headless `src/core/`. |
| **Automatic folder watching (`notify`)** | High — keeps library in sync without manual rescans | Medium | Needs debouncing (`notify-debouncer-full`) and careful rename/move handling. |
| **File associations & single-instance ("Open With") (v1.1)** | Medium–High — open audio files directly into running app | Low–Medium | Tauri `bundle.fileAssociations` + single-instance plugin. |
| **Recently Added view & Album sorting options** | High — makes large libraries feel alive | Low | `added_at` timestamp + SQL `ORDER BY` options (Artist, Year, Added, Title). |
| **Keyboard shortcuts + Drag-and-drop** | High — makes desktop UX feel native and fast | Low–Medium | Global/in-app shortcuts + drag tracks to playlists/queue. |
| **Play counts & basic stats** | Medium–High — powers "Most Played" and smart sorting | Low | Increment counter after threshold (e.g., >50% or >30s played). |
| **Mini-player / Compact mode** | Medium–High — great for background desktop listening | Medium | Secondary compact Tauri window or collapsed layout mode. |
| **Minimize to system tray** | Medium–High — keeps music playing when main window closes | Low–Medium | Tauri tray icon + close-requested interception. |

---

## 3. Optional Features (Nice-to-Have)

| Feature | Usefulness | Implementation Complexity | Notes |
|---|---|---|---|
| **Crossfade** | Medium — smooth transitions for playlists | High | Requires dual-decoder mixing pipeline in audio callback. |
| **Synced/unsynced Lyrics (`.lrc` & embedded tags)** | Medium — popular for Apple Music-inspired Now Playing | Medium | Parse USLT/SYLT/Vorbis lyrics + local `.lrc` sidecar files. |
| **Smart playlists (rule-based queries)** | Medium — e.g., "Recently Added FLAC" or "Most Played" | Medium | Saved query definitions compiled to SQL. |
| **Basic metadata & artwork editing** | Medium — fixes broken tags without leaving the app | Medium–High | `lofty` supports writing, but file-in-use locking on Windows + undo safety need care. |
| **Duplicate detection** | Low–Medium — useful for messy collections | Medium | Match by audio duration + fuzzy metadata or partial file hash. |
| **Album artwork management (folder.jpg / cover.png fallback)** | Medium — handles albums without embedded art | Low | Check `cover.*` / `folder.*` in track's directory during scan. |

---

## 4. Experimental Features

- **WASAPI Exclusive / Bit-perfect mode:** Niche audiophile feature; breaks system sounds and complicates device switching.
- **Custom user themes / accent presets:** Low priority unless core UI is already rock-solid.

---

## 5. Features to Explicitly Avoid

Per project philosophy, do **not** build:
- Online music streaming or external catalog search.
- Music downloaders, scrapers, or third-party provider plugins.
- Extension/plugin marketplaces.
- Social profiles, activity feeds, or scrobbling bloat (unless scrobbling is ever explicitly requested later).
- Cloud sync or user accounts.
- Complex DJ/DSP racks, spectrum analyzer dashboards, or multi-pane skinning engines.
