# Mornye Codebase Research (`mornyeapp/Mornye`)

> Inspected read-only from `research/_mornye_ref` (Mornye `v5.5.1+182`, source: https://github.com/mornyeapp/Mornye).

---

## 1. Architecture Overview

Mornye is a cross-platform (Android, iOS, Windows, macOS, Linux) music player built with a **Flutter (Dart)** UI layer and a **Rust** native backend workspace:

- **Frontend / App Shell:** Flutter (`Dart ^3.10.0`, [pubspec.yaml](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/pubspec.yaml#L7)), **Riverpod** (`flutter_riverpod ^3.5.0`) for state management, **go_router** (`^18.1.3`) for routing, and Material 3 Expressive / Cupertino / custom glass UI components.
- **Native Backend (`rust_backend/`):** Rust workspace (Edition 2024, `rust-version = "1.99.0"`, [rust_backend/Cargo.toml](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/rust_backend/Cargo.toml)) organized into 9 crates under `rust_backend/crates/`:
  - `core`: Pure-Rust audio tag readers/writers, container sniffing, cover resizing/thumbnailing, FLAC authenticity (`claxon`), metadata normalization, palette quantization.
  - `network`: TLS (`rustls` / `hyper-rustls`), HTTP client, URL utilities.
  - `providers`: MusicBrainz, Deezer, lyrics (LRCLIB, Apple/TTML), recognition, stream resolvers.
  - `extensions`: QuickJS (`rquickjs`) extension VM, download manager, library folder scanner.
  - `mobile` (`mornye-mobile`): UniFFI bindings for Android/iOS (`crates/mobile/src/lib.rs`), SQLite native data jobs (`rusqlite`), USB direct audio (`libusb1-sys`).
  - `desktop` (`mornye-desktop`): C ABI `cdylib` (`mornye_call`, `mornye_init`, `mornye_subscribe` in `crates/desktop/src/lib.rs`) invoked via `dart:ffi`, dispatching JSON commands (`crates/desktop/src/dispatch.rs`), plus desktop OS services (`watcher.rs`, `discord.rs`, `keep_awake.rs`, `ffmpeg.rs`).
  - `link`: Local-network HTTPS/WebSocket/mDNS sync server.
  - `cast`: DLNA/Cast output.
  - `bindgen`: Binding generation.
- **Bridge Layer:** [backend_channel.dart](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/lib/services/backend/backend_channel.dart#L44-L45) routes desktop platforms to `RustFfiBackend.shared` (`dart:ffi` via [rust_ffi_backend.dart](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/lib/services/backend/rust_ffi_backend.dart)) and mobile platforms to `MethodChannelBackend.shared` (`MethodChannel` / `EventChannel`).

---

## 2. Important Source Files & Directories

| Area | Key Paths |
|---|---|
| **Backend Bridge** | [backend_channel.dart](./_mornye_ref/lib/services/backend/backend_channel.dart), [rust_ffi_backend.dart](./_mornye_ref/lib/services/backend/rust_ffi_backend.dart), [crates/desktop/src/dispatch.rs](./_mornye_ref/rust_backend/crates/desktop/src/dispatch.rs) |
| **Folder Scanning & Watching** | [crates/extensions/src/backend/library/scan.rs](./_mornye_ref/rust_backend/crates/extensions/src/backend/library/scan.rs), [bridge_library_scan.dart](./_mornye_ref/lib/services/platform_bridge/bridge_library_scan.dart), [crates/desktop/src/watcher.rs](./_mornye_ref/rust_backend/crates/desktop/src/watcher.rs), [desktop_library_watcher.dart](./_mornye_ref/lib/services/desktop_library_watcher.dart) |
| **Metadata & Cover Extraction** | [crates/core/src/tags/file.rs](./_mornye_ref/rust_backend/crates/core/src/tags/file.rs), [crates/core/src/tags/library.rs](./_mornye_ref/rust_backend/crates/core/src/tags/library.rs), [crates/core/src/cover/library.rs](./_mornye_ref/rust_backend/crates/core/src/cover/library.rs), [cover_store.dart](./_mornye_ref/lib/services/cover_store.dart) |
| **Database & Search** | [library_schema.dart](./_mornye_ref/lib/services/library_schema.dart), [library_database.dart](./_mornye_ref/lib/services/library_database.dart), [crates/mobile/src/native_library.rs](./_mornye_ref/rust_backend/crates/mobile/src/native_library.rs), [library_search.dart](./_mornye_ref/lib/services/library_search.dart), [library_directory_index.dart](./_mornye_ref/lib/services/library_directory_index.dart) |
| **Playback & Queue** | [playback_deck.dart](./_mornye_ref/lib/services/playback_deck.dart), [media_kit_playback_deck.dart](./_mornye_ref/lib/services/media_kit_playback_deck.dart), [music_player_service.dart](./_mornye_ref/lib/services/music_player_service.dart), [music_player_gapless.dart](./_mornye_ref/lib/services/music_player_gapless.dart), [music_player_automix.dart](./_mornye_ref/lib/services/music_player_automix.dart) |
| **Windows Integrations** | [media_session_smtc.dart](./_mornye_ref/lib/services/media_session_smtc.dart), [taskbar_controls.cpp](./_mornye_ref/windows/runner/taskbar_controls.cpp), [flutter_window.cpp](./_mornye_ref/windows/runner/flutter_window.cpp), [keep_awake.rs](./_mornye_ref/rust_backend/crates/desktop/src/keep_awake.rs) |

---

## 3. Feature Implementation References

### Library Scanning & Watching
- **Resumable NDJSON Scans:** Rust scans local/SAF directories in `scan.rs` and writes rows to an NDJSON file ([bridge_library_scan.dart](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/lib/services/platform_bridge/bridge_library_scan.dart#L3-L39)) with `.state` checkpoints for pause/resume/cancel and crash recovery.
- **Desktop Watcher:** `watcher.rs` uses `notify = "=9.0.0"` (`RecommendedWatcher`, `RecursiveMode::Recursive`) with `500ms` per-root throttling; Dart (`desktop_library_watcher.dart`) debounces `5s` before triggering an incremental scan.

### Metadata & Artwork Extraction
- **Custom Pure-Rust Tag Parsers:** Mornye does **not** use `lofty` or `symphonia` for metadata. It implements its own tag parsers under `crates/core/src/tags/` (`id3.rs`, `mp4.rs`, `comments.rs`, `containers.rs`) plus `claxon` (`=0.4.3`) for FLAC probing. Supports FLAC, MP3, M4A/MP4/AAC, Ogg/Opus, APE, WavPack, Musepack, WAV, AIFF ([file.rs](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/rust_backend/crates/core/src/tags/file.rs#L53-L65)), plus CUE sheets. Falls back to filename/parent-folder heuristics when tags are missing ([library.rs](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/rust_backend/crates/core/src/tags/library.rs#L40-L79)).
- **Deduplicated Artwork Cache:** `crates/core/src/cover/library.rs` hashes embedded picture bytes (`cover_content_<sha256>`) with an in-memory LRU (`8 MiB` / `32` entries) so tracks sharing cover art reuse one file. `cover.rs` resizes images to `LIBRARY_MAX_DIMENSION = 800`. Dart `CoverStore` caps local/network covers at `2000` files / `200 MiB`.

### Database, Organization & Search
- **SQLite Architecture:** Separate databases (`local_library.db` v26, `history.db` v20 attached via `ATTACH DATABASE`, `library_collections.db` v3 for playlists/loved tracks, plus `app_state.db`). Rust uses `rusqlite = "=0.43.0"` (`bundled`) for bulk ingestion so huge track lists never cross FFI ([native_library.rs](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/rust_backend/crates/mobile/src/native_library.rs#L1-L3)).
- **Search:** Lazily created `library_search_fts` (FTS5, with `LIKE` fallback if FTS5 is unavailable, [library_database.dart](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/lib/services/library_database.dart#L93-L96)) paired with typo-tolerant edit-distance prefiltering (`library_search_typos.dart`).
- **Folder Browsing:** Index built from stored paths/SAF/network URIs in `library_directory_index.dart`.

### Audio Playback & Queue
- **Engine Split by Platform ([playback_deck.dart](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/lib/services/playback_deck.dart#L11-L65)):**
  - **Windows & Linux:** `media_kit` (`libmpv`) via `MediaKitPlaybackDeck`. Supports WASAPI exclusive mode, output device selection, speed/pitch, and `MpvPlaylistEngine.appendNext` for gapless queuing.
  - **Android / iOS / macOS:** Forked `audioplayers` (`third_party/`), plus optional Android `media3Engine` (`Media3PlaybackDeck`) and Rust `libusb1-sys` USB direct audio (`usb_audio.rs`).
  - **Windows Dolby/AC-4:** Native Media Foundation player (`windows/runner/dolby_media_player.cpp`).
- **Gapless & AutoMix:** `_MusicGapless` pre-loads next track `30s` before end (or uses `mpv` native append); `_MusicAutoMix` prepares beat-matched crossfades `150s` before end using dual decks.

### Platform Integrations (Windows)
- **SMTC:** `smtc_windows: ^1.1.0` (`media_session_smtc.dart`) for media keys, lock screen, and volume flyout (note: SMTC has no seek callback, [media_session_smtc.dart](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/lib/services/media_session_smtc.dart#L99-L100)).
- **Taskbar & Window:** Native C++ `taskbar_controls.cpp` for thumbnail toolbar buttons; `flutter_window.cpp` for DWM dark mode, mini-player sizing, and screen-reader UIA gating; Rust `keep_awake.rs` (`SetThreadExecutionState`).
- **No System Tray:** Mornye has no system tray implementation.

---

## 4. Licensing Investigation

- **Repository License:** **`LGPL-3.0-only`** ([NOTICE](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/NOTICE#L4-L7), [LICENSE](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/LICENSE), [rust_backend/Cargo.toml](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/rust_backend/Cargo.toml#L18)).
- **Non-Uniform Subcomponent Licenses ([NOTICE](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/NOTICE#L9-L11), [rust_backend/NOTICE](file:///C:/Users/user/projects/tonedeaf/research/_mornye_ref/rust_backend/NOTICE), `assets/licenses/`):**
  - `media_kit_libs_windows_audio`, `audioplayers_*`, `audio_service`, `rusqlite`, `roxmltree`, `libusb1-sys`: **MIT**
  - `oboe`, `containr`, `mp4-atom`, Material Color Utilities (`native_palette.rs`): **Apache-2.0**
  - `flac`, `wavpack`, Go-ported `casing.rs`/`cover.rs`/`url.rs`: **BSD-3-Clause**
  - `libusb` (vendored), `libsmb2`: **LGPL-2.1**
  - `ffmpeg_kit_flutter_new_audio`, `ffmpeg`/`ffprobe` desktop binaries: **LGPL-3.0**
- **Reuse & Obligations:**
  - **Direct code reuse:** Copying Mornye's own Rust/Dart files subjects that code (and linked modifications) to **LGPL-3.0-only** obligations (providing source for the LGPL parts, permitting relinking, and preserving copyright/license notices).
  - **Independent reimplementation:** Writing our own clean implementation in Tauri 2 + Rust + React inspired by Mornye's *concepts and UX* does **not** inherit Mornye's `LGPL-3.0-only` license or require attribution to Mornye.

---

## 5. Useful Patterns vs. Technical Limitations

### Patterns Worth Adopting
1. **Rust-owned SQLite + bulk scan ingestion:** Never serialize thousands of track rows across IPC/FFI during scans; let Rust scan, parse, and batch-insert into SQLite.
2. **Content-addressed, resized artwork cache:** SHA-256 deduplication + bounded resize (`800px` max, plus smaller grid thumbnails) prevents massive disk bloat and UI memory spikes.
3. **Resumable incremental scanning + debounced watcher:** Combine startup reconciliation with `notify` debouncing.

### Technical Limitations & Anti-Patterns to Avoid
1. **4,232-line God Object (`MusicPlayerHandler`):** `music_player_service.dart` couples playback, DB, cover cache, AutoMix, Cast, and USB audio. We should keep playback state, library DB, and platform OS adapters cleanly decoupled.
2. **Dual SQLite ownership:** Mornye opens the same DBs from both Dart and Rust, forcing manual `SCHEMA_VERSION` synchronization (`26` in two places). In Tauri 2, **Rust (`rusqlite`) should be the sole owner of SQLite**.
3. **Global mutable `ValueNotifier`s:** Top-level mutable globals for volume, speed, EQ, and exclusive mode complicate testing and lifecycle management.
4. **Heavy fork surface:** 9 forked Flutter plugins in `third_party/` and strict `flutter_rust_bridge` version pinning create high maintenance overhead.
