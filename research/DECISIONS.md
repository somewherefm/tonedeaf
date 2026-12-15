# Architectural & Product Decisions (`DECISIONS.md`)

> Recorded from the interactive discovery & grilling session and consolidated after architecture review. All decisions below govern the v1 architecture and MVP scope.

---

## ADR-01: Desktop-First Framework — Tauri 2 + React + TypeScript
- **Decision:** Build on **Tauri 2** (Rust backend + WebView2 on Windows 11) with **React + TypeScript + CSS/Tailwind**.
- **Rationale:** Low idle RAM (~60–120 MB vs. Electron's 300+ MB), small installer, direct Win32/WinRT access in Rust, and strong alignment with existing team experience (`OyeNotch`).
- **Trade-off:** Android support later requires native mobile plugins (`Media3`, `MediaStore`) behind platform traits rather than sharing desktop audio/file I/O unchanged.

## ADR-02: Library Model — Tag-First Browsing (No Folder Browser)
- **Decision:** Browse strictly by **Albums, Artists, Tracks, and Playlists** (plus Favourites and Playback History). Omit folder-tree browsing.
- **Rationale:** Keeps navigation clean and Apple Music-inspired without filesystem clutter.
- **Trade-off:** Tracks with missing or malformed tags must be handled gracefully via filename/parent-folder fallbacks and local `cover.jpg`/`folder.jpg` pickup.

## ADR-03: UI & Theme Strategy — Clean v1 + Paired Light/Dark Palettes; Skinpacks Post-MVP
- **Decision:**
  - **v1:** Ship **one** clean, Apple Music / Mornye-inspired layout with **Light, Dark, and Follow Windows System** modes, plus curated palettes that each provide **both Light and Dark variants** (`Default Clean`, `Rose Pine` / `Rose Pine Dawn`, `Catppuccin Mocha` / `Catppuccin Latte`, `Gruvbox Dark` / `Gruvbox Light`, `Tokyo Night` / `Tokyo Night Day`), and an optional **Artwork Accent** tinting mode in Now Playing (cached per cover hash with a WCAG AA contrast floor).
  - **Post-MVP (v1.2):** Support full structural **Skin Packs** (Spotify TUI/terminal, Neo-Brutalism, Retro CRT/Win98, Neumorphism) in a separate package/repo.
- **Architectural Consequence:** v1 React code cleanly separates **headless player/library state (`src/core/`)** from **presentational UI (`src/ui/`)**.

## ADR-04: Audio Engine — Rust-First (`Symphonia + CPAL + rubato + biquad EQ + audiopus`)
- **Decision:** Build a custom Rust audio engine rather than using `rodio` or bundling `libmpv`.
- **Required v1 Formats:** MP3, FLAC, M4A/AAC (AAC-LC), WAV, Opus, ALAC.
- **Limitations & Build Reality:**
  - `audiopus` wraps C `libopus` (requires a C toolchain / CMake at build time), so the engine is **Rust-first**, not 100% pure-Rust.
  - Symphonia's AAC decoder supports **AAC-LC** only (HE-AAC/SBR files will not decode).
- **Required v1 Features:** Gapless playback (with channel upmix/downmix + `rubato` resampling), ReplayGain normalization (using track/album gain + peak tags with a soft limiter/preamp to prevent clipping), 10-band biquad EQ, accurate seeking (with generation counter + click-free ramps), standard WASAPI Shared output device selection, and stream rebuild on device/rate changes.
- **Deferred:** WASAPI Exclusive (bit-perfect) mode is skipped for v1.
- **Slip Valve:** EQ and ReplayGain remain v1 targets, but are the first items allowed to slip to `v1.0.x` if audio-engine stabilization requires it.

## ADR-05: Database, Track Identity & Scanning
- **Decision:** Rust (`rusqlite` with `bundled` SQLite + FTS5 in WAL mode) is the **sole owner** of SQLite.
- **Track Identity & Missing Files:**
  - Store normalized Windows paths (`path_norm` — case-insensitive, canonicalized) as the lookup key, but **never immediately delete** missing tracks on scan.
  - Mark vanished files with `is_missing = 1` + `missing_since` (grace period) so unplugged drives or temporary moves preserve favourites, playlists, and history.
  - Before inserting a "new" track, attempt move/rename re-matching against missing rows by `(file_size, duration_ms, title, artist, album)`.
- **Scanning:** Multiple music folders with **startup incremental scan** (`mtime` + `file_size`, toggleable auto-rescan on launch) and a **manual Rescan** button. Live filesystem watching (`notify`) is deferred to post-MVP (`v1.1`).

## ADR-06: Metadata & Artwork — Read-Only in v1; Editing + MusicBrainz in Post-MVP (v1.1)
- **Decision:** Use `lofty` for read-only tag and embedded artwork extraction in v1, with SHA-256 content-addressed, resized (`800px` / `300px` thumbnail) disk caching.
- **Deferred to Post-MVP (v1.1):** Built-in metadata/artwork editing and opt-in MusicBrainz + Cover Art Archive lookup.

## ADR-07: Desktop Shell & Playback UX
- **Decision:**
  - **Player Bar:** Anchored at the **bottom** of the window; frontend interpolates scrubber at 60fps between `4–5 Hz` backend `playback:position` events.
  - **Queue & Now Playing:** Toggleable right-side slide-over Queue drawer; expandable Now Playing view.
  - **Persistence:** Persist queue (including `shuffle_order` & source), playback position (saved periodically every few seconds + on pause/exit), volume, and EQ in SQLite.
  - **Window Close (`X`):** Close and stop playback (no minimize-to-tray in v1).

## ADR-08: Platform Abstraction for Future Android
- **Decision:** Define `AudioBackend` at the **player/URI level** (commands in, state events out, `uri` sources supporting both `file://` and future `content://`) rather than low-level `load_and_play(path)`, alongside `StorageScanner` and `MediaSessionBridge`.
- **Rationale:** On Android, `Media3 ExoPlayer` owns decoding, gapless, and queueing; a player-level trait lets Windows and Android share `crates/core` and React `src/core/` cleanly.

## ADR-09: Project Licensing, Packaging & Attribution
- **Decision:** License Tonedeaf under **MIT**. Keep `symphonia` (`MPL-2.0`) as an unmodified crate dependency and include third-party license/attribution notices in About/Settings.
- **Packaging (Post-Scaffold):** Plan Windows Authenticode code signing / MSIX or NSIS packaging and `tauri-plugin-updater` before public v1 distribution to mitigate Windows SmartScreen warnings.

## ADR-10: Milestone Build Order
- **Decision:** Build v1 in strict incremental vertical slices:
  1. Scan, SQLite/FTS5 DB, and virtualized Album Grid.
  2. Basic playback (`Symphonia + CPAL`) with click-free seek.
  3. Queue management, shuffle/repeat, and periodic persistence.
  4. Windows SMTC and media keys.
  5. Gapless playback, channel normalization, and `rubato` resampling.
  6. ReplayGain (with limiter) and 10-band EQ.
  7. Paired Light/Dark palettes and cached Artwork Accent.
