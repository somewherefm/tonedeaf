# MVP Scope & Roadmap (`MVP_SCOPE.md`)

---

## 1. Version 1 (MVP) — Windows 11 Desktop-First

### Library & Indexing
- Multiple local music folder configuration.
- Incremental scan (`mtime` + `file_size`) on manual trigger and optional auto-rescan on app launch.
- Resilient track identity: normalized Windows `path_norm`, `is_missing` grace period (no immediate deletion on unplugged drives), and move/rename re-matching.
- Read-only tag & embedded artwork extraction via `lofty` (title, artist, album, album_artist, genre, track/disc, year, codec, bitrate, sample_rate, channels, ReplayGain gain & peak tags).
- Graceful fallbacks for missing tags and external `cover.jpg` / `folder.jpg` pickup.
- Content-addressed (SHA-256) resized artwork disk cache (`300px` grid thumbnails + `800px` detail/Now Playing).
- Tag-first browsing: **Albums**, **Artists**, **Tracks**, **Playlists**, **Favourites**, **Playback History (Recently Played)**, and **Play Counts**.
- Fast local search via SQLite FTS5 prefix queries (`query*`) across track title, artist, album, album artist, and genre.

### Audio Engine & Playback
- Rust-first audio pipeline (`Symphonia` + `CPAL` + `rubato` + `audiopus` + biquad EQ).
- Format support: **MP3, FLAC, M4A/AAC (AAC-LC), WAV, Opus, ALAC**.
- **Gapless playback** (channel normalization + `rubato` resampling when sample rates differ).
- **ReplayGain** normalization with peak-aware soft limiter/preamp *(first slip-valve to v1.0.x if needed)*.
- **10-band Equalizer (EQ)** with presets and live adjustment *(first slip-valve to v1.0.x if needed)*.
- Accurate, click-free seeking (with seek generation counter), volume/mute, shuffle, repeat (off / all / one), and output device selection + hotplug/rate-change recovery.
- Queue management (`Play Next`, `Add to Queue`, reorder, remove, clear) with `shuffle_order` and position persisted periodically in SQLite.

### UI, Themes & Windows Integration
- Clean Apple Music / Mornye-inspired desktop layout:
  - Fixed left sidebar (Library, Collection, Playlists, Settings).
  - Bottom persistent Player Bar (60fps interpolated scrubber).
  - Toggleable right-side Queue slide-over drawer.
  - Expandable Now Playing view (with cached Artwork Accent tinting + WCAG AA contrast floor).
  - Virtualized Album Grid (with compact/comfortable density toggle), Artist split view, and Track Table.
- Theme modes: **Light**, **Dark**, **Follow Windows System**.
- Built-in paired Light/Dark palettes: **Default Clean**, **Rose Pine**, **Catppuccin**, **Gruvbox**, **Tokyo Night**.
- Subtle animations respecting `prefers-reduced-motion`; keyboard shortcuts (`Space`, `Ctrl+F`, arrow seek).
- Windows System Media Transport Controls (SMTC) & hardware media keys.
- Close window (`X`) stops playback and exits cleanly.

---

## 2. Explicit v1 Non-Goals (Do Not Build in MVP)
- Folder-tree / filesystem browser view.
- WASAPI Exclusive (bit-perfect) output mode.
- Minimize-to-system-tray background mode.
- File associations / single-instance "Open With" CLI handling (deferred to v1.1).
- Online streaming, downloaders, social features, accounts, or cloud sync.
- Extension/plugin marketplace.

---

## 3. Milestone Build Order (v1)
1. **Milestone 1:** Folder scan, SQLite/FTS5 DB, cover cache, and virtualized Album/Artist/Track views.
2. **Milestone 2:** Basic playback (`Symphonia + CPAL + audiopus`) with click-free seek.
3. **Milestone 3:** Queue, shuffle/repeat, playlists, favourites, history, and periodic persistence.
4. **Milestone 4:** Windows SMTC and media keys.
5. **Milestone 5:** Gapless playback, channel normalization, `rubato` resampling, and device hotplug recovery.
6. **Milestone 6:** ReplayGain (with limiter) and 10-band EQ.
7. **Milestone 7:** Paired Light/Dark palettes and cached Artwork Accent.

---

## 4. Quality, Performance & Testing Targets
- **Performance Budgets:** Cold start < 1s; incremental no-change rescan of 50,000 tracks < 5s; UI scroll at 60fps.
- **Testing Strategy:** Automated Rust unit/integration tests with audio test fixtures covering gapless sample continuity (same-rate and mixed-rate), VBR MP3 seeking accuracy, Ogg/Opus decoding, ReplayGain + EQ clipping protection, and DB move/rename re-matching.
- **Diagnostics:** Structured Rust logging (`tracing` with rotating log file in app data) for scan errors and audio device failures.

---

## 5. Post-MVP Roadmap

### v1.1 — Library Enrichment & Desktop Polish
- **Built-in Metadata & Artwork Editing:** In-app tag/cover editing via `lofty` with safe playback coordination.
- **Opt-in MusicBrainz Integration:** Toggleable metadata & Cover Art Archive lookup for unknown tracks/albums.
- **File Associations & Single-Instance:** "Open With" `.mp3`/`.flac`/etc. forwarding to an already-running instance.
- **Automatic Folder Watching:** Background file change detection via `notify-debouncer-full`.
- **Optional System Tray & Mini-Player:** Setting to minimize to tray on close + compact floating mini-player.
- **Lyrics Support:** Embedded lyrics + local `.lrc` sidecar parsing in Now Playing.

### v1.2 — Structural Skin Packs
- **Skin Pack System:** Decoupled presentational UI packs swapping layout & chrome (Spotify TUI/terminal, Neo-Brutalism, Retro CRT/Y2K/Win98, Neumorphism, plus user-loadable CSS/skin overrides).

### v2.0 — Android Companion
- Tauri 2 Android target sharing `crates/core` and responsive React UI, backed by Android `Media3 ExoPlayer` (`MediaSessionService`) and `MediaStore`/SAF (`content://`) storage adapters.
