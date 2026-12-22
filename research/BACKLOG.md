# tonedeaf Backlog

> Post–Google Drive Cloud Library roadmap and feature ideas.

## Feature Ideas (from Inspirations)
- [ ] **Non-destructive Track Clips / Cut** *(inspired by Mixtape)*: Waveform range editor with **Keep** (play only selected range) and **Cut** (skip selected range during playback), **Preview**, and a dedicated **Clips** tab stored in SQLite without modifying original audio files.
- [x] **CD Shelf & Spinning CD / Visualizer Modes** *(inspired by CDPlayer)*: Installable `.tdplugin` (`cd-experience`) published on `somewherefm/tonedeaf-marketplace` — `Grid | CD Shelf` view toggle in *Albums* (wooden shelves, A–Z dividers, shrink-wrapped unplayed albums, jewel-case overlay) plus Spinning CD (with flip-to-data-side) and album-colored bar visualizer in Fullscreen Now Playing.
- [ ] **CD Shelf & Visualizer Visual Polish Pass (`cd-experience` frontend):**
  - *CD Shelf spines:* extract dominant color/gradient from each album cover instead of hash palettes, add tiny spine cover thumbnails, and refine rotated title/artist typography, spacing, and contrast.
  - *Shelves & dividers:* richer wood grain, bevel depth, ambient contact shadows under spines, and tactile A–Z tab dividers / quick-jump bar styling.
  - *Jewel-case modal:* sharper polycarbonate edge highlights, molded spine tray ridges, realistic cellophane/plastic glare, smoother CD slide-out hover animation, and cleaner metadata/action layout.
  - *Spinning CD:* crisper printed label edge & clear center clamping hub realism, smoother play/pause inertia, and more authentic iridescent data-side diffraction + optical laser track highlight.
  - *Bar visualizer:* refine bar geometry, spacing, glow/gradient blending with album artwork, smoother peak-cap decay, and optional style tweaks (e.g. mirrored / rounded / slim).
- [ ] **DJ Transition Editor / AutoMix** *(inspired by Mochy)*: Visual transition editor between consecutive tracks with overlapping waveforms, BPM detection & Beat-Match toggle (WSOLA), synced lyrics at the splice point, draggable **Mix** & **HPF** automation curves, presets, preview, and per-playlist saved transitions.

## Audiophile & IEM Features (Poweramp-inspired)
- [x] **Parametric EQ Mode:** Add/remove bands (e.g. 5–32 bands) with free `Hz`, filter types (`Peaking`, `Low Shelf`, `High Shelf`, `Low Pass`, `High Pass`, `Band Pass`), `Q` factor (`0.1–12`), `L+R` / `L` / `R` channel assignment, and an exposed **Preamp** slider alongside the existing soft limiter.
- [x] **AutoEq IEM Presets & Import:** Import AutoEq / `squig.link` `.txt` parametric EQ files and add searchable AutoEq IEM/headphone presets (with target curve choices like *Harman IE*, *oratory1990*, *Crinacle*), bound per output device/DAC.
- [x] **Signal Path ("Audio Info") Readout:** Display the live signal chain (`Source` → `Resampler / DSP` → `Output`) in the EQ/Audio Info panel showing file format, bit depth, sample rate, active EQ/ReplayGain, and output mode.
- [x] **WASAPI Exclusive / Bit-Perfect Output:** Optional exclusive output mode on Windows (and USB Exclusive on future Android `v2.0`) with dynamic track sample-rate matching (*Follow Track*).

## Structural Skinpacks (Desktop & future Android)
- [ ] **Winamp / Nextamp** classic skinpack (LED clock, spectrum bars, marquee, collapsible 10-band EQ deck, tabbed library/radio/podcast panel).
- [ ] **Auraloom-inspired** skinpacks (*Vinyl*, *Neumorphic*) — *Cupid* (`retro-window` / `cupid-retro` + `matcha-retro.tdskin`) v1 merged into `main`.
- [ ] **Skin Polish Pass:** Visually refine and upgrade all available skins (`Clean`, `Spotify TUI`, `Cupid Retro` / `retro-window`, and Marketplace `.tdskin` packs) across light/dark schemes, card spacing, typography, and view-specific states.
- [ ] **CD Hi-Fi Deck** skinpack.
- [ ] **Deckade / ClickWheel** retro tactile skinpacks.

## Platform, Plugins & Ecosystem
- [x] **Milestone D — Free Community Marketplace** (`somewherefm/tonedeaf-marketplace`) with SHA-256 verification for skins & plugins.
- [ ] **Online Radio Catalogue Upgrade** (richer station discovery/browsing beyond initial Radio-Browser preset list).
- [ ] **Online Streaming Plugin** (opt-in e.g. YT Music / InnerTube) + **Playlist Import** (Spotify / YT Music).
- [ ] **Music Map** (Melodex-inspired visual library map), **Recommendation Algorithm**, and **Audiobook / Podcast Plugins**.
- [ ] **Android Companion (`v2.0`)** powered by `crates/core` + Media3 (reusing `gdrive://` cloud streaming and `.tdskin` skinpacks).
