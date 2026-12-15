# Technical Ecosystem Comparison

> **Status:** Finalized (post-interview). Selected stack: **Tauri 2 + React/TypeScript + Rust-First Audio (`Symphonia + CPAL + rubato + biquad + audiopus`) + `lofty` + `rusqlite`**. See [DECISIONS.md](./DECISIONS.md).

---

## 1. Desktop Framework Comparison

| Criterion | Tauri 2 | Electron | Flutter (Desktop + Mobile) |
|---|---|---|---|
| **Architecture** | Rust backend + OS WebView (WebView2 on Windows) | Node.js + bundled Chromium | Dart + Impeller native rendering |
| **Idle RAM (Windows)** | ~30–60 MB (plus WebView2 baseline) | ~150–300+ MB | ~80–150 MB |
| **Installer Size** | ~5–15 MB | ~80–150+ MB | ~30–60 MB |
| **Windows Integration** | Direct Rust Win32/WinRT (`windows` crate) | Native Node addons (C++/N-API) | Dart FFI / C++ Windows runner |
| **Audio Handling** | Native Rust audio thread (isolated from UI GC) | Web Audio / `<audio>` or C++ N-API addon | `just_audio` / C++ FFI |
| **Filesystem Access** | Direct Rust `std::fs` / `notify` / SQLite | Node `fs` / native SQLite addon | Dart `dart:io` / FFI |
| **UI Flexibility** | Full React + CSS/Tailwind ecosystem | Full React + CSS/Tailwind ecosystem | Custom widget tree (no CSS/HTML) |
| **Android Portability** | Supported in Tauri 2, but audio & SAF need native plugins | Not supported | Mature mobile-first (`ExoPlayer` + `audio_service`) |
| **Fit with Your Background** | **Highest** (Rust + Tauri + CSS + OyeNotch experience) | Medium (loses Rust backend advantage) | Low (new language/UI stack: Dart) |

### Critical Assessment of Tauri 2
- **Strengths:** Ideal for Windows 11 desktop-first apps where low idle memory (tray playback), fast Rust scanning/SQLite indexing, and React/CSS UI velocity matter.
- **Watchouts:**
  - WebView2 still uses meaningful memory if you render thousands of unvirtualized DOM nodes or full-res artwork.
  - **Android trap:** Tauri 2 lets you share the React UI and Rust domain/DB crates, *not* the desktop audio engine (`cpal`/`rodio`) or desktop filesystem scanner (`walkdir`). On Android, background playback requires a foreground `MediaSession` service + ExoPlayer/Media3, and file access requires `MediaStore` / Storage Access Framework (`content://` URIs).

---

## 2. Audio Playback & Decoding (Rust)

### Decoding vs. Output Distinction
A common pitfall is conflating **decoding** (parsing containers and turning compressed audio into PCM samples) with **playback output** (feeding PCM to Windows WASAPI / audio hardware, handling sample-rate changes, device switching, and seeking).

| Crate / Approach | Role | Format Support | Gapless | Seeking | Crossfade | Device Selection / Hotplug | License |
|---|---|---|---|---|---|---|---|
| **Symphonia** | Demuxer + Decoder (pure Rust) | FLAC, MP3, WAV, OGG/Vorbis, AAC-LC, ALAC, MP4/M4A (via feature flags; Opus via extension/external or `opus` crate) | Good for FLAC/MP3/Vorbis/ALAC; AAC gapless depends on container/iTunSMPB parsing | Good when `Seek` stream + container seek tables exist; VBR MP3 without Xing/VBRI header can be imprecise | N/A (decoder only) | N/A (decoder only) | **MPL-2.0** (file-level weak copyleft) |
| **rodio** | High-level playback (uses Symphonia + CPAL) | Inherits Symphonia features | `.with_gapless(true)` exists, but sample-rate mismatches or sink transitions can still cause micro-gaps | `try_seek` works on seekable sources, but lacks built-in elapsed position tracking (`get_pos` requires custom wrapper) | Difficult (rigid `Sink`/`Source` model) | Basic CPAL device selection; weak hotplug recovery | MIT / Apache-2.0 |
| **kira** | Game-oriented mixer + streaming | Uses Symphonia | Strong mixer/clock model | Supported on streaming sounds | **Strong** (sub-tracks + volume tweens) | Built on CPAL | MIT |
| **Symphonia + CPAL (Custom Engine)** | Custom audio thread + ring buffer + optional `rubato` resampler | Full control over enabled codecs + `libopus` if needed | **Best** (sample-accurate handoff + `rubato` resampling when tracks differ in sample rate) | **Best** (direct control over decoder seek + exact sample counter for UI progress) | **Best** (mix two decoded streams in callback) | Full control over CPAL stream rebuild + Windows `IMMNotificationClient` | Symphonia: MPL-2.0; CPAL: Apache-2.0; `rubato`: MIT/Apache-2.0 |
| **Windows Media Foundation / WASAPI (Native)** | OS-native decoding & output | Native OS AAC/MP3/FLAC/ALAC/WAV | Requires custom Media Foundation pipeline | Native | Manual | Native WASAPI | Proprietary OS API (`windows` crate: MIT/Apache-2.0) |

### Key Audio Findings
1. **Symphonia + Opus & AAC-LC:** Symphonia's AAC decoder supports **AAC-LC** only (not HE-AAC/SBR). For Opus, `audiopus` wraps C `libopus` (requiring a C toolchain/CMake at build time), so the engine is **Rust-first**, not 100% pure Rust.
2. **Position tracking:** `rodio` does not natively report accurate real-time playback position; a custom sample-counting ring buffer or wrapper is required.
3. **Sample-rate changes:** Playing a 44.1 kHz track followed by a 96 kHz track gaplessly in WASAPI Shared Mode requires resampling (e.g., via `rubato`) to the output device's negotiated sample rate.
4. **Licensing note:** `symphonia` is **MPL-2.0**. Using it as an unmodified crate dependency is generally fine for proprietary or MIT/Apache-2.0 apps, *provided* any modifications to Symphonia's own MPL-2.0 source files are shared under MPL-2.0.

---

## 3. Metadata & Music Library

- **`lofty` (MIT OR Apache-2.0):** Currently the strongest unified Rust metadata crate.
  - Supports **ID3v1 / ID3v2 (2.2, 2.3, 2.4)**, **Vorbis Comments (FLAC, Ogg, Opus)**, **MP4/M4A (`ilst` atoms)**, **WAV/RIFF**, and **AIFF**.
  - Unified `ItemKey` API handles track/disc numbers, `AlbumArtist`, compilation flags, multiple artists, Unicode, and embedded `Picture` extraction (as well as tag writing if metadata editing is ever added).
- **Mature Library Handling Rules Needed:**
  - **Album grouping:** Group by `(AlbumArtist OR Artist, Album)`—not `Album` alone (avoids merging unrelated "Greatest Hits" albums), while handling `Compilation` flags cleanly.
  - **Multi-disc:** Store `disc_number` and `track_number` as integers; sort by `(disc_number, track_number, path)`.
  - **Missing metadata:** Fallback to filename/parent folder name, never crash on malformed tags (`lofty` parsing errors should be logged and treated as untagged rather than skipping the file).

---

## 4. Database, Search & Incremental Scanning

- **`rusqlite` (MIT) vs `sqlx` vs `tauri-plugin-sql`:**
  - **Recommendation: `rusqlite` in Rust** (with `bundled` SQLite + `FTS5` enabled, WAL mode).
  - `tauri-plugin-sql` sends raw SQL strings across the Tauri IPC bridge and serializes JSON per query—poor fit for keystroke-by-keystroke live search and bulk transactional scans.
- **Incremental Scanning:**
  - `walkdir` for startup reconciliation + `notify` / `notify-debouncer-full` for live folder watching.
  - Check `(file_size, mtime)` in SQLite before re-parsing tags; wrap bulk upserts in single SQLite transactions.
- **Artwork Caching:**
  - Hash embedded picture bytes (e.g., BLAKE3/SHA-256) so identical cover art across 15 tracks of an album is stored **once** on disk.
  - Decode and resize with the `image` crate (e.g., `300x300` WebP/JPEG thumbnails for grids, `800x800` or original for Now Playing) and serve via Tauri's `asset://` protocol or custom URI scheme.

---

## 5. Windows 11 Integration

- **SMTC & Media Keys:** `souvlaki` (MIT) or direct `windows` crate (`Windows::Media::SystemMediaTransportControls` tied to the Tauri window `HWND` via `raw-window-handle`).
- **Tray & Background Playback:** Official Tauri `tray-icon` / window close interception (`on_window_event` -> hide instead of exit when playing).
- **Audio Device Hotplug:** CPAL `DeviceNotAvailable` error callback + optional Windows COM `IMMNotificationClient` for proactive device switching.
- **File Associations & Startup:** Configurable via `tauri.conf.json` (`bundle.fileAssociations`) and `tauri-plugin-autostart`.

---

## 6. Future Android Compatibility

- **Reusable:** Domain models, SQLite schema/FTS5 queries, playlist/queue business logic, and React UI components (with responsive mobile layout).
- **Platform-specific (cannot share unchanged):**
  - **Audio:** Needs Android `Media3 ExoPlayer` + `MediaSessionService` (e.g., via `tauri-plugin-native-audio` / `tauri-plugin-media-session` or custom Kotlin plugin) so playback survives screen-off and backgrounding.
  - **File access:** Needs `READ_MEDIA_AUDIO` + Android `MediaStore` (`tauri-plugin-android-mediastore`) or SAF `content://` URI resolution via `ContentResolver`.
  - **Battery/OS restrictions:** Requires `FOREGROUND_SERVICE_MEDIA_PLAYBACK` permission and proper audio focus handling.
