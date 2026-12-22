# tonedeaf Manual Smoke Test Checklist

Run this checklist on the **Clean** skin before merging any milestone branch into `main`.

## 1. Launch & Library
- [x] App launches cleanly with the window icon visible in the Windows taskbar.
- [x] Existing library (Albums, Artists, Songs, Favourite Songs, History, Playlists, Statistics) loads with zero console errors.
- [x] Search input (`Ctrl + K` / `Ctrl + F`) filters albums, artists, and tracks cleanly; clearing search returns to previous section.

## 2. Playback, Audio & Bar
- [x] Clicking a track plays audio cleanly; seek bar scrubs smoothly without clicks.
- [x] Next / Previous / Shuffle (`S`) / Repeat (`R`) work as expected.
- [x] Volume slider, scroll-wheel adjustment, and Mute (`M`) work.
- [x] Spotify-style PlayerBar `( + )` button toggles Favourite Songs; Output Device popover switches audio devices.
- [x] Windows SMTC and Taskbar thumbnail preview (`Artist – Title`) + thumbnail buttons work.

## 3. Keyboard Shortcuts & Navigation History
- [x] `Space` toggles Play/Pause (ignored when typing in Search or text inputs).
- [x] `←` / `→` seeks `-5s` / `+5s`; `Ctrl + ←` / `Ctrl + →` skips Previous / Next.
- [x] `↑` / `↓` adjusts volume.
- [x] `Alt + ←` and `Alt + →` (plus mouse Back/Forward side buttons) navigate cleanly across sections, opened albums, artists, playlists, and search—even when Search input is focused.
- [x] `Ctrl + L` toggles Fullscreen Now Playing; `Esc` exits it.

## 4. Overlays, Drawers & Mini-Player
- [x] `Ctrl + M` (and PlayerBar PiP icon) resizes into Mini-Player, `Pin` toggles always-on-top, and restoring returns the previous window size.
- [x] Right drawer opens both `Playing Next` (drag-to-reorder works) and `Lyrics` tabs.
- [x] Fullscreen Now Playing displays blurred cover backdrop, boxless synced lyrics, speed pill, and `z-[60]` Equalizer popover.
- [x] Right-click `ContextMenu` and `MetadataEditorModal` open, edit, and close cleanly without z-index clipping.

## 5. Skin Engine & Settings (Milestone A+)
- [x] `Settings → Appearance → Skinpacks` lists built-in `Clean` skin and switches palettes (`Default Clean`, `Rose Pine`, `Catppuccin`, `Gruvbox`, `Tokyo Night`) + `Light / Dark / System` with zero flicker.
- [x] Importing a local `.tdskin` shows the **First-Install Warning** with name, author, version, and SHA-256 before installation.
- [x] Invalid/malicious `.tdskin` (zip-slip, SVG asset, unknown token, `@import` CSS) is rejected with a clear error message.
- [x] Enabling **Developer Mode** reloads modified skins in `skins/` cleanly via `skins-cache`.

## 6. Spotify TUI Structural Skin (Milestone B)
- [x] Switching `Settings → Appearance → Skinpacks → Active Skin` to **Spotify TUI** switches to the monospace `1px`-bordered TUI layout with **Rose Pine** as the default scheme and `Cover Art: off`.
- [x] Toggling `Theme Mode` between `Dark` and `Light` on `Rose Pine` / `Gruvbox` / `Catppuccin` / `Tokyo Night` switches between dark and light terminal palettes cleanly.
- [x] Selecting dark-only schemes (**Nord**, **Dracula**, **Spotify**) locks `Theme Mode` to `Dark` and disables the selector.
- [x] Changing `Cover Art` parameter between `off`, `ascii`, and `normal` updates the sidebar cover pane, TUI album table/grid, and Fullscreen Now Playing (`Ctrl + L`).
- [x] TUI shortcuts (`1`–`6`, `,`, `/`, `j`/`k`, `Enter`, `q`, `?`) work when not typing in inputs, do not trigger while typing in Search, and do not conflict with `Space` / `S` / `R` / `M`.

## 7. Plugins, Network Controls & Online Radio (Milestone C)
- [x] On first launch, `Settings → Plugins` shows **Online Radio** disabled (**OFF**) by default and no `Radio` item in the sidebar.
- [x] Enabling **Online Radio** adds `Radio` to the sidebar (Clean & TUI `7`) and opens the **Online Radio** view with Browse, Favourites, and History tabs plus Radio-Browser.info terms attribution.
- [x] Playing a station resolves its URL, streams audio cleanly with `LIVE` / `Buffering...` indicator, updates live ICY `StreamTitle` in PlayerBar & SMTC, disables Seek/Next/Prev/Shuffle/Repeat, and keeps Volume, Mute, and EQ active.
- [x] Stopping radio offers `"Resume <album/title> at <mm:ss>"` in PlayerBar; clicking `Resume` restores the paused local track at its saved position.
- [x] Radio plays appear in `Radio → History` and **do not** increment local `Statistics` play counts.
- [x] Enabling `Settings → Network → Offline Mode` mid-stream stops radio cleanly, blocks MusicBrainz/LRCLIB/Radio requests, and records only `host`, `purpose`, `bytes`, and `status` in the **Network Activity Log** (never full URLs/tokens).

## 8. Personal Google Drive Cloud Library
- [x] Enabling **Google Drive** in `Settings → Plugins` reveals the `Settings → Library → Google Drive (Personal Cloud)` card; disabling it hides cloud actions and blocks Drive network traffic.
- [x] Saving a Google Cloud Desktop OAuth Client ID (+ optional Client Secret in Windows Credential Manager) and clicking **Connect Google Drive** completes loopback PKCE sign-in and displays the connected account email.
- [x] **Browse Drive Folders** adds a Drive music folder, runs header-only `Range` tag/artwork probing + delta sync, and shadows duplicate tracks already present in local folders.
- [x] Playing a `gdrive://` track streams directly via 64 KB `Range` chunks with a `Buffering...` indicator, supports accurate seeking and gapless pre-warming, and promotes completed tracks into `cloud_cache`.
- [x] **Keep Offline** (track context menu or album header) downloads and pins tracks (`is_pinned = 1`) so they survive **Rolling Cloud Audio Cache** LRU eviction and play in **Offline Mode**, while unpinned/uncached Drive tracks show a clear error in **Offline Mode**.
- [x] **Clear Cache** removes unpinned cached files while preserving pinned copies unless **Clear All (incl. pinned)** is clicked.

## 9. Free Marketplace (Milestone D)
- [x] Opening `Settings → Marketplace` fetches the catalog lazily with ETag caching and displays `"Last updated"`.
- [x] Enabling **Offline Mode** serves the cached catalog with a stale warning banner and records only `host`, `purpose`, `bytes`, and `status` in the **Network Activity Log**.
- [x] Installing a verified skin verifies SHA-256 before extraction, installs cleanly, and appears under `Installed` and `Appearance`.
- [x] Pasting a GitHub repository URL resolves the latest release `.tdskin` asset, displays the unverified **First-Install Warning** modal with collapsed **Security details**, and installs cleanly on confirmation.
- [x] **Install Skin File…** works directly from `Marketplace` and shows the local **First-Install Warning** modal.

## 10. Audiophile Mode, AutoEq DB & WASAPI Exclusive
- [x] With **Audiophile Mode** `OFF` (default), `Settings → Equalizer` shows only the clean 10-band graphic EQ.
- [x] Enabling `Settings → Audio & Playback → Advanced → Audiophile Mode` unlocks `Graphic (10-band) | Parametric / AutoEq` tabs, **Preamp + Auto Headroom**, and **Signal Path** (`Source → DSP → Output`).
- [x] **AutoEq DB** downloads and caches the `jaakkopasanen/AutoEq` index, searches IEM/headphone models, applies presets into Parametric EQ, and continues working offline for cached index & presets.
- [x] Importing or pasting an AutoEq `.txt` file applies bands and preamp cleanly; **Copy** exports standard Equalizer APO `.txt` text.
- [x] Enabling **WASAPI Exclusive Mode (Bit-Perfect)** bypasses the Windows mixer and switches DAC sample rate to match the playing track (showing `WASAPI Exclusive` and `Bit-Perfect` when EQ/RG/Speed are flat/bypassed), or falls back cleanly to shared mode with `WASAPI Shared (Exclusive unavailable)`.

## 11. Modular Skins, Installable Plugins & CD Shelf / Visualizer
- [x] **Default Clean** is the only built-in skin in `Settings → Appearance` (keeping Light/Dark mode and its 5 colour palettes: Default Clean, Rose Pine, Catppuccin, Gruvbox, Tokyo Night).
- [x] In `Settings → Add-ons`, **Google Drive Cloud Library** is the only built-in toggleable integration; uninstalled plugins do not appear here.
- [x] In `Settings → Marketplace → Skins`, `Spotify TUI` and `Cupid Retro` appear with `Verified` badges, install cleanly with SHA-256 verification, apply properly, and can be uninstalled.
- [x] In `Settings → Marketplace → Plugins`, `Online Radio` and `CD Shelf & Visualizer` appear with `Verified` badges, install cleanly, and show up in `Installed` / `Settings → Add-ons` with an **Uninstall** button.
- [x] Installing a local `.tdplugin` file via **Install Plugin File…** shows the First-Install Warning modal before installing.
- [x] With **CD Shelf & Visualizer** installed, `Albums` shows a `Grid | CD Shelf` toggle: wooden shelves, A–Z dividers & quick-jump bar, unplayed shrink-wrap sheen, hover slide-out, and Jewel-Case Inspection Modal (`Play Album` / `View Tracks` / `Esc`).
- [x] With **CD Shelf & Visualizer** installed, Fullscreen Now Playing shows a `Sleeve | CD | Visualizer` switcher: spinning printed CD (pauses when paused), 3D flip to iridescent optical data-side with track rings & glowing laser tracking playback progress, and live album-colored spectrum bar visualizer.
- [x] Uninstalling **CD Shelf & Visualizer** immediately hides the `Grid | CD Shelf` toggle and `Sleeve | CD | Visualizer` switcher.
- [x] **Lite 3D CD Shelf (`shelf3d`):** Switching `Albums` to `CD Shelf` lazy-loads the 3D bookcase (`Walnut | Birch | Minimal` looks, `Auto | Low | Medium | High` quality), renders fluted spines with cover-borrowed colors, slim/standard/fat thickness, kraft divider tabs, green LED dot on the playing album, warm under-shelf LED bars, smooth hover slide-and-turn to show front cover, `Ctrl+Scroll` zoom, and right-edge quick jump rail.
- [x] **Open 3D Hinged Jewel Case:** Clicking a spine swings open a real glass-refracting 3D jewel case with clickable `Tracks | Notes` booklet, `Play/Shuffle/Skip/Repeat` header controls, spinning 3D CD in the right tray (click disc to play/pause), drag-to-turn, `← / →` album switching, and `Esc` / `Back to Shelf` to close.
- [x] **Upgraded Spinning CD & 48-Band Visualizer:** Smooth spin-up/wind-down inertia, CLV square-root data-side track rings with brushed silver sweep + red laser tracking live playback radius, and 48-band adaptive auto-gained spectrum visualizer.
