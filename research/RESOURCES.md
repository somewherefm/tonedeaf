# Technical Resource Collection

> Curated list of official documentation, maintained crates/libraries, and specifications relevant to building a desktop-first (Windows 11) local music player with future Android support.

---

## 1. Desktop Framework & Tauri Ecosystem

| Name | URL | Category | Why It Matters | Maintained? | License |
|---|---|---|---|---|---|
| **Tauri v2 Documentation** | https://v2.tauri.app/ | Framework Docs | Official docs for Tauri 2 architecture, capabilities, asset protocol, and mobile targets. | Yes | MIT / Apache-2.0 |
| **Tauri File Associations** | https://v2.tauri.app/develop/configuration-files/#file-associations | Framework Docs | Official configuration for registering `.mp3`, `.flac`, etc. on Windows and Android. | Yes | MIT / Apache-2.0 |
| **Tauri Capabilities & Security** | https://v2.tauri.app/security/capabilities/ | Framework Docs | Required permission model for desktop and mobile plugins in Tauri 2. | Yes | MIT / Apache-2.0 |
| **tauri-plugin-window-state** | https://github.com/tauri-apps/plugins-workspace/tree/v2/plugins/window-state | Tauri Plugin | Persists desktop window size, position, and maximized state across launches. | Yes | MIT / Apache-2.0 |

---

## 2. Rust Audio Decoding, Output & DSP

| Name | URL | Category | Why It Matters | Maintained? | License |
|---|---|---|---|---|---|
| **Symphonia** | https://github.com/pdeljanov/Symphonia | Audio Decoding | Pure-Rust demuxer and decoder (FLAC, MP3, WAV, Vorbis, AAC-LC, ALAC, ISOMP4). | Yes | **MPL-2.0** |
| **CPAL** | https://github.com/RustAudio/cpal | Audio I/O | Cross-platform low-level audio output (WASAPI on Windows, AAudio/Oboe on Android). | Yes | Apache-2.0 |
| **Rodio** | https://github.com/RustAudio/rodio | Audio Playback *(reference only — rejected)* | High-level playback wrapper over CPAL + Symphonia; rejected for v1 due to lack of native position tracking and EQ. | Yes | MIT / Apache-2.0 |
| **Kira** | https://github.com/tesselode/kira | Audio Engine | Expressive mixer graph & volume tweening; strong reference or engine for crossfading. | Yes | MIT |
| **Rubato** | https://github.com/HEnquist/rubato | Audio DSP | High-quality async/sync sample rate conversion for gapless playback across mixed sample rates. | Yes | MIT / Apache-2.0 |

---

## 3. Metadata, Scanning & Database

| Name | URL | Category | Why It Matters | Maintained? | License |
|---|---|---|---|---|---|
| **Lofty (`lofty-rs`)** | https://github.com/Serial-ATA/lofty-rs | Metadata | Unified tag & artwork reader/writer for ID3v1/v2, Vorbis Comments, FLAC, MP4/M4A, WAV. | Yes | MIT / Apache-2.0 |
| **rusqlite** | https://github.com/rusqlite/rusqlite | Database | Idiomatic, low-overhead Rust SQLite bindings with bundled SQLite + FTS5 support. | Yes | MIT |
| **SQLite FTS5 Docs** | https://www.sqlite.org/fts5.html | Specification | Official reference for full-text search tables, `bm25()` ranking, and triggers. | Yes | Public Domain |
| **notify** | https://github.com/notify-rs/notify | Filesystem | Cross-platform filesystem watcher (`notify-debouncer-full` batches noisy OS save events). | Yes | CC0-1.0 / Artistic-2.0 |
| **walkdir** | https://github.com/BurntSushi/walkdir | Filesystem | Fast recursive directory traversal for initial library scans. | Yes | Unlicense / MIT |
| **image** | https://github.com/image-rs/image | Image Processing | Decode and resize embedded cover art into cached thumbnails. | Yes | MIT / Apache-2.0 |

---

## 4. Windows Native Integration

| Name | URL | Category | Why It Matters | Maintained? | License |
|---|---|---|---|---|---|
| **windows-rs** | https://github.com/microsoft/windows-rs | Windows API | Official Microsoft Rust bindings for Win32/WinRT (SMTC, `IMMNotificationClient`, COM). | Yes | MIT / Apache-2.0 |
| **souvlaki** | https://github.com/Sinono3/souvlaki | Media Controls | Cross-platform media controls crate (Windows SMTC, macOS Now Playing, Linux MPRIS). *(Verify 1.0 branch maintenance before locking in vs direct `windows-rs`.)* | Verify before use | MIT |
| **Windows SMTC Docs** | https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/system-media-transport-controls | Windows Docs | Official Microsoft specification for System Media Transport Controls behavior. | Yes | N/A |
| **WASAPI Docs** | https://learn.microsoft.com/en-us/windows/win32/coreaudio/wasapi | Windows Docs | Official reference for Shared vs. Exclusive mode and endpoint notifications. | Yes | N/A |

---

## 5. Android Future Reference (Tauri 2 Mobile)

| Name | URL | Category | Why It Matters | Maintained? | License |
|---|---|---|---|---|---|
| **Android Media3 (ExoPlayer)** | https://developer.android.com/media/media3 | Android Docs | Standard Android playback engine & `MediaSessionService` for background audio. | Yes | Apache-2.0 |
| **Android Scoped Storage & MediaStore** | https://developer.android.com/training/data-storage/shared/media | Android Docs | Required model for querying `READ_MEDIA_AUDIO` and `content://` URIs on Android 13+. | Yes | N/A |
| **tauri-plugin-native-audio** | https://github.com/Narsil/tauri-plugin-native-audio | Tauri Mobile Plugin | Community plugin bridging Tauri 2 to native mobile audio/ExoPlayer *(verify authorship/maintenance before v2 Android)*. | Unverified | MIT / Apache-2.0 |
| **tauri-plugin-android-mediastore** | https://crates.io/crates/tauri-plugin-android-mediastore | Tauri Mobile Plugin | Community plugin for Android MediaStore audio querying and streaming *(verify authorship/maintenance before v2 Android)*. | Unverified | MIT / Apache-2.0 |

---

## 6. Frontend & UI Libraries (React + TypeScript)

| Name | URL | Category | Why It Matters | Maintained? | License |
|---|---|---|---|---|---|
| **@tanstack/react-virtual** | https://tanstack.com/virtual/latest | UI Virtualization | Lightweight (~5 KB) headless virtualizer for large song tables and fixed-aspect album grids. | Yes | MIT |
| **react-virtuoso** | https://virtuoso.dev/ | UI Virtualization | Batteries-included `<VirtuosoGrid>` with strong fast-scroll smoothness for variable-height cards. | Yes | MIT |
| **Tailwind CSS** | https://tailwindcss.com/ | Styling | Utility-first styling with CSS-first design tokens (v4) for clean light/dark themes. | Yes | MIT |
| **Lucide Icons** | https://lucide.dev/ | Icons | Crisp, consistent open-source icon set suited to minimalist desktop UIs. | Yes | ISC |
