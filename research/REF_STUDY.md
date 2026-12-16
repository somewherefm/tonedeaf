# Reference Codebase Study (`REF_STUDY.md`)

> Deep inspection of the 5 cloned reference apps in `research/_refs/` (**Spotube**, **Pear Desktop**, **Nuclear**, **Harmonoid**, **Nora**) compared against **Tonedeaf** (Tauri 2 + React + Tailwind v4 + Rust/Symphonia/CPAL/SQLite).  
> *Note: Online streaming scrapers, downloaders, and cloud auth providers are intentionally excluded because Tonedeaf is strictly local/offline-first.*

---

## 1. What They Have That Tonedeaf Currently Doesn't

### A. Audio Engine, Playback & DSP
1. **Crossfade between tracks** — *Nora (`VolumeState`), Spotube (`CrossfadeService` equal-power `sin`/`cos` + `cbrt` perceptual curve), Pear Desktop (`plugins/crossfade` configurable fade-in/out & scaling), Harmonoid (`CrossfadePlayer`, `2s–30s`)*.
   - Tonedeaf currently does sample-accurate **gapless** handoff (`crates/audio_rust/src/lib.rs`), not configurable crossfade mixing.
2. **Playback speed & pitch shifting** — *Nora (`audio-engine/src/resampler.rs` WSOLA time-stretcher for `0.25x–4.0x` pitch-preserving speed), Harmonoid (`NowPlayingAudioControlPanel` speed `0.5x–1.5x` + pitch `0.5x–1.5x`), Pear Desktop (`plugins/playback-speed` `0.07x–16x`)*.
   - Tonedeaf currently fixes speed/pitch at `1.0x`.
3. **Skip Silences & Compressor / Loudness Extras** — *Pear Desktop (`plugins/skip-silences` via `AnalyserNode` threshold detection; `plugins/audio-compressor.ts` `DynamicsCompressorNode`), Spotube (`NormalizationService` using Rust `symphonia` + `ebur128` to analyze LUFS even on untagged tracks)*.
   - Tonedeaf's ReplayGain currently reads existing file tags (`compute_replaygain_linear`), so tracks without ReplayGain tags aren't loudness-analyzed or normalized yet.
4. **Per-Output-Device EQ Profiles & Custom User Presets** — *Spotube (`Equalizer.kt` up to 32 device-specific profiles + 50 user-saved presets)*.
   - Tonedeaf (`src/ui/EqualizerPopover.tsx`) has 7 built-in presets + 1 active `"Custom"` curve, saved globally rather than per output device (`Headphones` vs `Speakers`).
5. **Exponential / Perceptual Volume Curve & Wheel/Fine Control** — *Pear Desktop (`plugins/exponential-volume` cubic `x^3` curve + `plugins/precise-volume` 1% scroll-wheel HUD), Nora (`VolumeState` smooth ramping)*.
6. **Audio Visualizer / Reactive Waveform Seekbar** — *Pear Desktop (`plugins/visualizer` supporting WebGL Milkdrop `butterchurn`, `vudio`, `wave`), Harmonoid (`material_wave_slider.dart` animated sinusoidal seekbar while playing)*.
7. **Sleep Timer** — *Spotube (`PlayerOptionDialogs.kt`)*.

### B. Theme & Skinpack Architecture (Directly Relevant to Tonedeaf v1.2)
1. **Structural / Schema-Driven Skin Engine (Sandboxed `.zip` Packages)** — *Spotube (`themes/README.md`, `themes/schema/theme.schema.json`)*:
   - Installs `.zip` theme packages in-memory (no disk extraction / zip-slip protection), validates font/PNG headers & sizes, exposes user-customizable theme `parameters` (swatches, sliders, toggles), replaces custom fonts + entire icon packs (Lucide roles), and targets specific UI slots (`mediaCard`, `largePlayer`, `trackList`, `sidebar`, etc.).
2. **User-Loadable JSON/CSS Themes with Live Hot-Reload & Anti-Flicker Transitions** — *Nuclear (`packages/themes/src/advanced/schema.ts`, `generator.ts`, `advancedThemeWatcher.ts`)*:
   - Reads `*.json` from `AppData/themes`, Zod-validates CSS keys/values to prevent `{};` injection, auto-migrates v1→v2 token names, live-reloads on file save, and sets `data-transitions="suspended"` (`transition: none !important;`) across 2 `requestAnimationFrame` ticks when swapping themes so controls don't sluggishly morph colors.
3. **Runtime M2/M3 Density/Chrome Switching & Animated Mesh Gradients** — *Harmonoid (`now_playing_background.dart`, `theme_notifier.dart`)*, *Pear Desktop (`ambient-mode`, `transparent-player` Windows Mica/vibrancy background materials)*.
4. **Full Internationalization (i18n) & RTL Support** — *Spotube (22 locales), Pear Desktop (`@/i18n`), Nora (`i18n.ts`), Nuclear (`packages/i18n`), Harmonoid (`localization`)*.
   - Tonedeaf UI strings are currently English-only.

### C. Library Hygiene, Discovery & Playlist Portability
1. **Unparsable / Corrupt File Inspector** — *Nora (`UnparsableSongsSection`)* & **Offline Playlist Export/Import (M3U8 / JSON)** — *Nora (`exportPlaylist.ts` / `importPlaylist.ts`), Nuclear (`PlaylistFileStore` + nested playlist folders), Spotube (`PlaylistTransferService`)*.
2. **Smart Auto-Play / Acoustic DSP Similarity** — *Nora (`audio-engine/src/analysis.rs` + PGlite `cube` 14D acoustic vectors for offline BPM/energy/centroid "Play Similar" radio when queue ends)*, *Harmonoid (`Mix` auto-appending shuffled library tracks cleanly separated by a queue divider)*.
3. **Metadata Hygiene Resolvers** — *Nora (`DuplicateArtistsSuggestion`, `SeparateArtistsSuggestion`, `SongsWithFeaturingArtistSuggestion`)*: batch tools to merge accented duplicate artists or clean up `feat.` tags in existing files.
4. **Configurable Album Grouping Rules & Genres Browsing** — *Harmonoid (`AlbumGroupingParameter`: group by `album` / `albumArtist` / `year` toggleable in settings, plus dedicated `Genres` tab and custom Artist Image picker in `ArtistScreen`)*.
5. **History Analytics Visualizations** — *Nuclear (`CalendarHeatmap`, `DayOfWeekChart`, radial `ListeningClock`), Nora (`ListeningActivityBarGraph` + seek/skip heat telemetry)*.
   - Tonedeaf (`src/ui/HistoryView.tsx`) currently shows a flat chronological track list.

### D. Desktop & Lyrics Power Tools
1. **Discord Rich Presence** — *Spotube (`discord-rich-presence` Rust crate), Harmonoid (`discord_social_sdk` + album cover upload), Nora (`@xhayper/discord-rpc`), Pear Desktop (`plugins/discord`), Nuclear*.
2. **Windows Taskbar Thumbnail Toolbar + Progress Bar + Richer Global Hotkeys** — *Harmonoid (`windows_taskbar` Prev/Play/Next buttons + taskbar progress), Pear Desktop (`thumbarButtons` + interactive XML toast notifications), Nora (`UpNextSongPopup`), Spotube (full shortcut coverage + text-input guard)*.
   - Tonedeaf has WinRT SMTC (`crates/platform_windows`), but no taskbar thumbnail buttons, no custom shortcut remapping, and only basic hotkeys (`Space`, `Left/Right`, `Ctrl+M`, `Escape` in `src/ui/Shell.tsx`).
3. **Built-in `.lrc` / Word-by-Word Lyrics Sync Editor + CJK Romanization + Per-Track Timing Offset** — *Nora (`LyricsEditingPage` live Enter-key timestamping + Japanese/Chinese/Korean romanization), Harmonoid (`-10s..+10s` per-track lyrics sync offset + enhanced-LRC tag stripping)*.
4. **App Backup / Restore Export** — *Nora (`exportAppData.ts` / `importAppData.ts`)* and **Optional System Tray** — *Spotube, Pear Desktop, Nora*. (Tonedeaf intentionally omits tray in v1 per user preference to stop on close.)

---

## 2. What Existing Tonedeaf Features They Do Differently

| Area | How Tonedeaf Does It | How the Reference Apps Do It Differently | Worth Adopting? |
|---|---|---|---|
| **Audio Engine Ownership** | Pure Rust (`Symphonia` + `CPAL` + `rubato` + biquad EQ + `opus-decoder`) inside Tauri backend. | **Nora** uses a very similar Rust stack (`cpal` + `symphonia` + `rubato` + `souvlaki`) bridged via N-API into Electron. **Spotube** uses `vlcj` (Desktop) + a separate Rust/UniFFI helper (`lofty`/`ebur128`) for tags/loudness. **Harmonoid** uses `media_kit` (`libmpv`). **Pear/Nuclear** use Chromium `<audio>` + Web Audio API. | Keep Tonedeaf's unified Rust pipeline—it beats Electron/WebAudio on memory and avoids `libmpv`/`libVLC` binary bloat—but **WSOLA time-stretch** (Nora) and **on-demand EBU R128 loudness analysis** (Spotube) plug cleanly into our Rust crate. |
| **Database & Search** | Embedded SQLite (`rusqlite`) + **FTS5** prefix search (`query*`). | **Nora** runs embedded PostgreSQL (`PGlite` + Drizzle ORM) with `citext`, `pg_trgm` trigram similarity ("did you mean"), and `cube` vector indexes. **Harmonoid** uses Drift/SQLite key-value EAV + in-memory Dart lists. **Nuclear** uses JSON files + SQLite for play history. | Stay with **SQLite** (much lighter RAM/startup than PGlite WASM), optionally adding fuzzy typo tolerance on fallback. |
| **Scanning & Watchers** | Multi-threaded Rust `std::thread::scope` + `lofty`, incremental `mtime + size`, `notify` debounced watcher. | **Nora** uses `chokidar` with `awaitWriteFinish` (2.5s write stability) + retry backoff for partially written downloads + ignores self-written tag edits (`pendingMetadataUpdates`). **Harmonoid** hydrates UI from SQLite cache instantaneously before any FS scan, and separates incremental `Refresh` from destructive `Reindex`. | Adopt Nora's **retry backoff on locked/downloading files** and **self-edit ignore guard** for `notify` watcher. |
| **Metadata Editing Safety** | Edits via Rust `lofty` (`metadata_edit`), auto-matching or MusicBrainz/iTunes/Deezer lookup. | **Nora** defers tag writes on the *currently playing file* into `pendingMetadataUpdates` and flushes on track change/exit to prevent Windows file-lock errors. **Harmonoid** edits raw arbitrary key/value frames and exports/reverts embedded artwork cleanly. | **Yes** — deferred flush on the active track avoids Windows file locks completely. |
| **Artwork & Dynamic Themes** | SHA-256 cached WebP (`300`/`800px`), 5 Light/Dark CSS palettes, single `artworkAccent` color in `NowPlayingView`. | **Harmonoid** extracts a multi-color filtered swatch list and renders a 4-corner **`AnimatedMeshGradient`** backdrop + M2 bar ripple. **Nora** stores 6 `node-vibrant` swatches per album and tints sidebars/bars/scrollbars globally. **Pear** uses `color-mix()` + optional blurred artwork backdrop (`ambient-mode`) + Windows Mica/acrylic. **Nuclear** uses OKLCH tokens + fixed wallpaper + transition suspension on switch. | **Yes**: `transition: none` 2-frame switch suspension (Nuclear), multi-stop ambient mesh/blur in Now Playing (Harmonoid/Pear), and `oklch` / structured JSON schema for v1.2 Skin Packs. |
| **Queue & Shuffle** | Persisted SQLite queue, `shuffle_order`, drag-and-drop `QueueDrawer`. | **Nuclear** separates queue items from non-destructive `PlayOrder` with a `playNextTailId` pointer (consecutive "Play Next" calls stay in order!). **Nora** preserves `queueBeforeShuffle` index map handling duplicate songs cleanly. **Harmonoid** appends an auto-expanding "Mix" divider below queued tracks. | Nuclear's **`playNextTailId`** and Harmonoid's **queue Mix divider** are huge UX wins. |
| **Lyrics Display** | Local embedded / `.lrc` + LRCLIB lookup, click-to-seek vertical list in `NowPlayingView`. | **Pear** uses a virtualized list (`virtua`) with auto-centering + CSS `scale`/`focus`/`blur` distance effects. **Harmonoid** adds `-10s..+10s` per-track offset tuning + enhanced `<timestamp>` word-tag stripping. **Nuclear** models multi-vocalist, translation, romanization, and ruby/furigana lines. **Nora** turns `Ctrl+L` inside Mini-Player into a compact lyrics overlay. | Add **per-track offset `-10s..+10s`**, **active-line auto-centering + soft blur/scale**, and **Mini-Player lyrics toggle**. |
| **Mini-Player** | Resizes current Tauri window into `MiniPlayer` (`Ctrl+M`) with always-on-top `Pin`, volume slider, seekbar, fav button. | **Nora** also resizes its single window (locking `17:10` aspect ratio) with hover-only controls, blurred cover backdrop, and lyrics toggle (`Ctrl+L`). **Pear** offers Chromium Picture-in-Picture (`alwaysOnTop` resizable float). **Spotube** morphs a compact overlay on mobile/narrow viewports. | Keep single-window resize (`Ctrl+M`), borrow Nora's **hover-reveal controls / blurred artwork bg / compact lyrics toggle** (`Ctrl+L`). |
| **Keyboard Shortcuts** | Fixed `Space`, `ArrowLeft/Right`, `Ctrl+M`, `Escape` in `Shell.tsx`. | **Nora** & **Nuclear** provide customizable shortcut bindings in settings; **Spotube** guards text inputs (`InterceptPlatformTextInput`) and maps `Ctrl+S` (shuffle), `Ctrl+R` (repeat), `Ctrl+K/F` (search), `Up/Down` (volume). | Expand keyboard shortcuts (`Ctrl+K`, `Ctrl+L` lyrics, `S` shuffle, `R` repeat, `Up/Down` volume, `M` mute). |

---

## 3. High-Leverage Takeaways for Tonedeaf Next Steps
1. **Before Skin Packs (UX & Audio Quick Wins):**
   - Theme-switch transition freeze (`data-transitions="suspended"` from Nuclear) so palette switching feels instant instead of muddy.
   - Now Playing ambient mesh/blurred artwork background + lyrics auto-centering + `-10s..+10s` sync offset (Harmonoid / Pear).
   - "Play Next" tail ordering (`playNextTailId` from Nuclear) + customizable/expanded desktop shortcuts (`Spotube` / `Nora`) + M3U8 playlist export/import.
   - Unparsable files inspector + deferred tag-write queue for the playing file (`Nora`).
2. **For v1.2 Skin Packs (Structural Design Synthesis):**
   - Combine **Spotube's sandboxed `.zip` package + component/slot JSON + user `parameters` + Lucide icon pack** idea with **Nuclear's Zod-validated Tailwind v4 CSS variables (`--topbar`, `--bottombar`, `--sidebar-left`, `--wallpaper`)** so TUI, Neo-Brutal, Win98, and Neumorphism skinpacks can restyle both CSS surfaces and layout chrome safely without running untrusted JS.
