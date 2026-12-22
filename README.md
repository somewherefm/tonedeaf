<div align="center">
  <img src="public/logo.svg" alt="tonedeaf" width="84" />
  <h1>tonedeaf</h1>
  <p>A fast, local-first lossless music player for Windows built with Rust and Tauri 2.</p>

  <p>
    <a href="https://github.com/somewherefm/tonedeaf/releases/tag/v1.5.0">
      <img src="https://img.shields.io/badge/release-v1.5.0-e11d48?style=flat-square" alt="Release v1.5.0" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/license-MIT-18181b?style=flat-square" alt="License: MIT" />
    </a>
    <img src="https://img.shields.io/badge/rust-audio%20engine-orange?style=flat-square" alt="Rust Audio Engine" />
    <img src="https://img.shields.io/badge/tauri-2.0-24C8DB?style=flat-square" alt="Tauri 2" />
    <img src="https://img.shields.io/badge/platform-Windows%2011-0078D4?style=flat-square" alt="Windows 11" />
  </p>
</div>

<p align="center">
  <img src="docs/screenshots/now-playing.png" alt="tonedeaf fullscreen now playing with boxless synced lyrics" width="100%" />
</p>

## Gallery

| Albums | Album Detail | Artists |
| :---: | :---: | :---: |
| ![Albums Grid](docs/screenshots/albums.png) | ![Album Detail](docs/screenshots/opened-album.png) | ![Artists View](docs/screenshots/artists.png) |

## Features

### Lossless Rust Audio Engine & DSP
- **Gapless Playback:** Lock-free SPSC ring-buffer audio pipeline written in Rust for sample-accurate gapless transitions.
- **Format Support:** Decodes `FLAC`, `MP3`, `M4A / AAC-LC`, `ALAC`, `WAV` via Symphonia, and `Opus` via `audiopus` + high-quality Rubato resampling.
- **10-Band Parametric Equalizer:** Live frequency-response SVG curve, 16 built-in presets, custom saved presets, and per-output-device EQ profiles.
- **Loudness & Dynamics:** ReplayGain (`Track` / `Album`) with EBU R128 background loudness analysis for untagged files and peak-safe soft limiting.
- **Playback Polish:** Equal-power crossfade (`0–12s`), pitch-preserving WSOLA playback speed (`0.50×–2.00×`), perceptual cubic (`x³`) volume curve, and Smart Auto-Mix.

### Fast Tag-First Local Library
- **Incremental Scanner & Watcher:** Parallel metadata extraction with move/rename relinking, grace-period missing-file handling, and live background folder watching.
- **SQLite WAL + FTS5 Search:** Instant full-text search across tracks, albums, and artists (`Ctrl + K` / `Ctrl + F`), plus SHA-256 deduplicated WebP cover art caching.
- **Built-in Tag & Artwork Editor:** Edit track or album tags directly in-app with optional **MusicBrainz + Cover Art Archive** lookup.
- **Playlists & Statistics:** M3U8 import/export, drag-and-drop queue & playlist reordering, play history, and a Statistics dashboard (12-week activity heatmap, 24-hour listening clock, top artists, and codec breakdown).

### Desktop UX & Windows 11 Integration
- **Clean Layout:** Apple Music–inspired sidebar + Spotify-style bottom player bar with an inline output device switcher.
- **Synced Lyrics:** Boxless fullscreen Now Playing with blurred album-art mesh backdrop, distance-blurred lyrics with click-to-seek, timing offset controls, right-side Lyrics drawer, and automatic **LRCLIB** fetching with local `.lrc` caching.
- **Always-on-Top Mini-Player:** Compact floating window with optional mini lyrics view (`Ctrl + M`).
- **5 Paired Light/Dark Palettes:** `Default Clean`, `Rose Pine`, `Catppuccin`, `Gruvbox`, and `Tokyo Night`, with optional artwork-driven accent tinting.
- **Hardened Skin Engine (`.tdskin`):** Data-only skinpacks validated against `schemas/tonedeaf-skin.schema.json` with a Rust `cssparser` AST sanitizer, sanitize-once cache (`skins-cache`), CSSOM injection (`adoptedStyleSheets`), strict CSP (`style-src 'self'`), First-Install Trust Warning, and Developer Mode hot-reload.
- **Spotify TUI Structural Skin:** Built-in text-first terminal layout inspired by `spotify-tui` & Spicetify `text`, featuring `1px`-bordered panes, `Asciid` display headers on opened Albums/Artists/Playlists, 7 authentic colour schemes (`Rose Pine`, `Gruvbox`, `Catppuccin`, `Tokyo Night`, plus dark-only `Nord`, `Dracula`, `Spotify`), configurable `Cover Art` (`off` | `ascii` | `normal`), and vim-style keyboard shortcuts (`1–6`, `,`, `/`, `j`/`k`, `q`, `?`).
- **Plugins Engine & Network Controls:** Plain-data plugin contributions (`Settings → Plugins`, all optional plugins default OFF), master **Offline Mode** (`Settings → Network`), per-plugin host allowlists, and a privacy-safe **Network Activity Log** (host, purpose, bytes — never full URLs/tokens).
- **Online Radio (`Radio-Browser.info`):** Opt-in live Icecast/Shoutcast streaming through Symphonia with ICY `StreamTitle` metadata, isolated `radio_favourites` & `radio_history`, and seamless `"Resume <album/track> at <time>"` handoff.
- **Personal Google Drive Cloud Library:** Opt-in read-only OAuth 2.0 PKCE connection to your own Google Drive (with tokens stored in Windows Credential Manager), header-only `Range` tag scanning, local-over-cloud deduplication, 64 KB range-cached FLAC streaming with gapless pre-warming, rolling LRU cache, and **Keep Offline** track/album pinning.
- **Free Community Marketplace (`somewherefm/tonedeaf-marketplace`):** Lazy-loaded `Settings → Marketplace` catalog with ETag conditional caching, offline stale fallback, SHA-256 verification before extraction, GitHub repository release lookup with First-Install Warning, and local `.tdskin` import.
- **Native Windows Hooks:** System Media Transport Controls (SMTC), taskbar thumbnail transport buttons & live `Artist – Title` preview, hardware media keys, and single-instance `"Open With"` file associations.

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Space` | Play / Pause |
| `Alt + ←` / `Alt + →` | Navigate Back / Forward (also mouse side buttons) |
| `Ctrl + K` / `Ctrl + F` | Focus Search |
| `Ctrl + L` | Toggle Fullscreen Now Playing / Mini Lyrics |
| `Ctrl + M` | Toggle Mini-Player |
| `←` / `→` | Seek `-5s` / `+5s` |
| `Ctrl + ←` / `Ctrl + →` | Previous / Next Track |
| `↑` / `↓` | Volume Up / Down |
| `M` | Mute / Unmute |
| `S` | Toggle Shuffle |
| `R` | Cycle Repeat Mode |
| `Esc` | Exit Fullscreen Now Playing |

## Architecture

| Component | Responsibility |
| :--- | :--- |
| [`crates/core`](crates/core) | SQLite WAL + FTS5 database, parallel scanner, queue manager, M3U8 I/O, LRC parser, tag writer, platform traits |
| [`crates/audio_rust`](crates/audio_rust) | Symphonia + Opus decoders, Rubato resampler, 10-band biquad EQ, ReplayGain limiter, WSOLA speed, EBU R128 loudness, cpal output |
| [`crates/platform_windows`](crates/platform_windows) | Windows SMTC media controls, taskbar thumbnail toolbar & tooltip preview, folder scanner adapter |
| [`src-tauri`](src-tauri) | Tauri 2 IPC commands, `AppState`, MusicBrainz & LRCLIB HTTP clients, folder watcher, single-instance handler |
| [`src`](src) | React 19 + TypeScript + Tailwind CSS v4 + Zustand stores + virtualized views |

## Building from Source

### Prerequisites
- **Windows 11** (x64)
- **Rust toolchain** (`rustup`) with MSVC build tools (required for `audiopus` / `libopus`)
- **Node.js 20+** and `npm`

### Commands

```powershell
git clone https://github.com/somewherefm/tonedeaf.git
cd tonedeaf
npm install

# Run in development
npm run tauri dev

# Build release installer
npm run tauri build

# Run Rust workspace tests
cargo test --workspace
```

### Audiophile Mode & Modular Add-ons
- **Audiophile Mode (Opt-in):** 32-band `f64`-precision Parametric EQ with per-band channel routing & preamp, Equalizer APO / AutoEq `.txt` import & export, searchable ETag-cached `jaakkopasanen/AutoEq` database, live Signal Path readout, and Windows **WASAPI Exclusive** bit-perfect Follow Track output.
- **Modular Skins & Installable Plugins (`.tdskin` / `.tdplugin`):** Only `Default Clean` (Light/Dark + 5 palettes) and the toggleable Google Drive integration are built in; `Spotify TUI`, `Cupid Retro`, `Online Radio`, and `CD Shelf & Visualizer` install on demand from the Marketplace.
- **3D CD Shelf, Jewel Case & Visualizer (`cd-experience`):** Lazy-loaded WebGL 3D CD bookcase with Walnut/Birch/Minimal finishes, refracting hinged 3D open jewel case with interactive tracklist booklet, CLV spinning CD with red optical laser tracking, and 48-band auto-gained spectrum visualizer.

### Prebuilt Windows Releases
Download `tonedeaf_1.5.0_x64-setup.exe` (installer) from the [GitHub Releases](https://github.com/somewherefm/tonedeaf/releases) page.

> **Note:** Prebuilt `.exe` binaries are currently **unsigned**, so Windows SmartScreen may show a warning on first launch (*More info → Run anyway*).

## Roadmap
- **v1.2 (Shipped):** Skin Engine (`.tdskin` + hardened CSSOM sanitizer) & Spotify TUI structural skin
- **v1.3 (Shipped):** Plugins Engine, Network/Offline controls & Online Radio (`Radio-Browser.info`)
- **v1.4 (Shipped):** Personal Google Drive Cloud Library, plain-language Settings UX redesign, & Free Community Marketplace (`somewherefm/tonedeaf-marketplace`)
- **v1.5 (Shipped):** Audiophile Mode (32-band Parametric EQ, AutoEq DB, WASAPI Exclusive Follow Track), modular `.tdskin`/`.tdplugin` Marketplace architecture, Cupid Retro skin, and Lite 3D CD Shelf / Open Jewel Case / CLV Spinning CD & 48-band Visualizer
- **v2.0:** Android companion powered by `crates/core` + Media3

## License

[MIT](LICENSE) — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for dependency attributions.
