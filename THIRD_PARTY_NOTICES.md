# Third-Party Notices

**tonedeaf** is licensed under the MIT License (see [LICENSE](LICENSE)) and depends on the following open-source libraries. Upstream libraries such as `symphonia` are used unmodified.

## Rust Crates

| Crate | Purpose | License |
|---|---|---|
| `tauri` / `tauri-build` / plugins | Desktop application shell, IPC, dialogs, single-instance | Apache-2.0 / MIT |
| `symphonia` | Audio demuxing and decoding (MP3, FLAC, AAC-LC, ALAC, WAV, Vorbis) — unmodified | MPL-2.0 |
| `opus-decoder` | Opus decoding | MIT / Apache-2.0 (wraps C `libopus`, BSD-3-Clause) |
| `cpal` | Cross-platform low-level audio output | Apache-2.0 |
| `rubato` | Sample-rate conversion / resampling | MIT |
| `rtrb` | Lock-free SPSC ring buffer | MIT / Apache-2.0 |
| `lofty` | Audio metadata and cover art reading/writing | MIT / Apache-2.0 |
| `rusqlite` | Embedded SQLite + FTS5 (bundled SQLite is Public Domain) | MIT |
| `image` | Cover art decoding/encoding (JPEG, PNG, WebP) | MIT / Apache-2.0 |
| `reqwest` / `tokio` | Async HTTP client (MusicBrainz, LRCLIB) & runtime | MIT / Apache-2.0 |
| `notify` | Filesystem change watching | CC0-1.0 / Artistic-2.0 |
| `zip` | `.tdskin` archive reading | MIT |
| `cssparser` | CSS tokenization and sanitization | MPL-2.0 |
| `serde` / `serde_json` / `thiserror` / `sha2` | Serialization, errors, SHA-256 hashing | MIT / Apache-2.0 |
| `windows` | Windows WinRT SMTC and `ITaskbarList3` bindings | MIT / Apache-2.0 |

## Frontend Packages

| Package | Purpose | License |
|---|---|---|
| `react` / `react-dom` | UI rendering | MIT |
| `zustand` | State management | MIT |
| `@tanstack/react-virtual` | Virtualized grids and track lists | MIT |
| `lucide-react` | Vector icons | ISC |
| `tailwindcss` / `@tailwindcss/vite` | Utility CSS styling | MIT |
| `vite` / `typescript` | Build tooling & type-checking | MIT / Apache-2.0 |

## Bundled Fonts

| Font | Author | Purpose | License |
|---|---|---|---|
| `Asciid` (`public/fonts/asciid.woff`) | xero harrison (`fontvir.us`) | ASCII display header typeface for the Spotify TUI skin | Freeware (100% Free) |

## External Data Sources

| Source | Author | Purpose | License |
|---|---|---|---|
| [AutoEq](https://github.com/jaakkopasanen/AutoEq) | Jaakko Pasanen | Optional searchable IEM & headphone parametric EQ database fetched on demand | MIT |
