# Android Retro Player Reference Study (`ANDROID_RETRO_STUDY.md`)

> Technical analysis of **ClickWheel (v3.17)**, **Foldman (v1.2.77)**, and **deckade (v2.5.3)** — extracted to inform `tonedeaf` **v1.2 Structural Skinpacks** and **v2.0 Android Companion**.

---

## 1. Side-by-Side Architecture Comparison

| Area | ClickWheel (`com.clickwheel`) | Foldman (`app.foldman.deck`) | deckade (`app.sidea`) |
|---|---|---|---|
| **Primary Role** | Local + USB DAC + Apple Music iPod Classic player | Local + SMB NAS + AUX cassette Walkman player | Companion controller (Spotify / YT Music / Apple) + built-in Radio |
| **SDK Range** | `minSdk 32` / `targetSdk 36` | `minSdk 32` / `targetSdk 36` | `minSdk 32` / `targetSdk 37` |
| **UI Stack** | 100% custom `View` + `Canvas` + `android.graphics.Camera` | 100% **Jetpack Compose** + procedural `Canvas` | 100% **Jetpack Compose** + `Canvas` + **AGSL `RuntimeShader`** |
| **Audio Engine** | **Media3 ExoPlayer** (dual-player crossfade + `DynamicsProcessing` 10-band EQ + USB `BIT_EXACT`) | **Media3 ExoPlayer** + 5 custom `AudioProcessor`s inside `DefaultAudioSink` | `NotificationListenerService` companion + **ExoPlayer** for Internet Radio |
| **Library & Storage** | `MediaStore` (`getVersion`/`getGeneration`) + SAF + external USB drives + atomic `store.json` | `MediaStore` + SAF + SMB2/3 NAS + portable `Foldman.json` sidecar + DataStore | None (only `MediaStore` image picker for custom covers + `SharedPreferences` JSON) |
| **Tactile SFX & Haptics** | Procedurally synthesized `tick.wav` / `click.wav` + `SoundPool` + `VibrationEffect` (auto-mutes SFX on DAPs) | 18 mechanical `sfx_*.wav` in `SoundPool` + `VibrationEffect.Composition` | 60+ mechanical `.wav` SFX + looping `vinyl_crackle` / `tape_hiss` + `performHapticFeedback` |
| **Skins / Themes** | `.cwskin` ZIP packages + built-in web Theme Maker | 36 procedural Walkman models + wear/scratch + tilt-reactive light | 5 hardware families (Cassette, Vinyl, CD, Floppy, Radio) + multi-layer tinted WebP vinyls + stickers |

---

## 2. Per-App Technical Breakdown

### A. ClickWheel (`com.clickwheel` v3.17)
- **Audio & USB DAC Pipeline:**
  - Built on Media3 `ExoPlayer` with dual-player crossfade (`player` + `fader`, 40ms `fadeTick`), automatically bypassed for Radio, Apple Music, or USB Bit-Perfect mode.
  - `Fx.java`: 10-band `DynamicsProcessing` EQ (`32Hz–16kHz`), 23 iPod presets, headroom calculation, and ReplayGain/volume-leveling (`EvenOut`, `Level`).
  - `BitPerfect.java`: Android 14+ `AudioManager.setPreferredMixerAttributes(..., MIXER_BEHAVIOR_BIT_EXACT)` for USB DACs, automatically releasing EQ/resampling when bit-exact is active.
  - `GaplessM4a.java` & `SeamSink.java`: Parses MP4 `moov` boxes for encoder delay/padding and wraps `ForwardingAudioSink` to smooth gapless transitions.
  - `HalfRate.java`: 63-tap Blackman-windowed low-pass FIR decimation filter (`AudioProcessor`) for downsampling `>48 kHz` PCM when bit-perfect is off.
- **Tactile ClickWheel & 3D Cover Flow:**
  - `ClickWheelView.java`: Polar `atan2` zone hit-testing (`CENTER`, `MENU`, `NEXT`, `PLAY`, `PREV`), 10° rotation deadzone before entering scroll ticks, configurable `WheelSensitivity` (`22.0°`, `17.5°`, `10.0°`) and `WheelAcceleration`.
  - `CoverFlowPage.java`: Hardware-accelerated `android.graphics.Camera` + `Matrix` 3D album cover flow with flip-over tracklist view.
  - `Feedback.java`: Zero-asset procedural synthesis of `tick.wav` (3.5ms @ 5200 Hz) and `click.wav` (9ms @ 2600 Hz) into `cacheDir` played via `SoundPool`, plus `DAP_MAKERS` detection (`FiiO`, `HiBy`, `Shanling`, `iBasso`, `Sony NW-`) that mutes clicker audio while music is playing.
- **Themes & Transfer:**
  - `.cwskin` ZIP archives (`ThemeZip.java`) bundling JSON theme tokens (`ThemeLook`, `ThemeColor`, `ThemePaint`) + optional bitmap overlays + light/night/landscape variants, registered with an `ACTION_VIEW` intent filter (`application/vnd.clickwheel.theme`).
  - Built-in `TransferService` HTTP server + web-based Theme Maker (`assets/maker/`).

### B. Foldman (`app.foldman.deck` v1.2.77)
- **Media3 `AudioProcessor` DSP Chain:**
  - Wires 5 custom `AudioProcessor`s directly into `DefaultAudioSink.Builder` (avoiding Android's inconsistent `Equalizer` / `Visualizer` APIs and requiring zero `RECORD_AUDIO` permission):
    1. **Tape Tone:** Biquad presence boost (~4 kHz, `Q = 1.4`, `+1.25 dB`).
    2. **Tape Character & Wear:** 3-LFO wow & flutter delay line, wear-dependent low-pass (`18000 - wear * 15000` Hz), and `tanh` soft-clipping tape saturation.
    3. **Vintage Filter:** Stereo crosstalk, band-limiting, PRNG tape hiss, and smooth crossfade.
    4. **Motor Fade/Gain:** Smooth gain ramp for motor spin-up/down.
    5. **Stereo RMS Level Meter:** Lock-free ring buffer driving VU needles and LEDs.
- **Procedural Skins & Physical State Machine:**
  - 36 Walkman/deck models drawn 100% procedurally on Compose `Canvas` (zero heavy PNG sprite sheets), complete with yellowing/scratches, handwriting J-card fonts (`caveat`, `ibm_plex_mono`, `special_elite`), and tilt-reactive specular reflections (`Motion Light`).
  - Models a physical 2-sided cassette (`Side A`/`Side B`, `HOLD`/`LATCH` FF/REW, Auto-Reverse, Deck vs. Bench mode) plus foldable hinge posture (`DisplayManager` cover-screen & flex-mode support).
  - Pairs 18 mechanical `sfx_*.wav` clips in `SoundPool` with `VibrationEffect.Composition` primitives.
- **AUX Mode & Portable Sidecar:**
  - `MediaAccessListener` (`NotificationListenerService`) enables "Cassette Adapter / AUX Mode" to control external streaming apps inside the Walkman shell.
  - Persists tape labels, rack order, and wear into a portable `Foldman.json` sidecar inside the SAF music folder.

### C. deckade (`app.sidea` v2.5.3)
- **Companion + Internet Radio Architecture:**
  - Controls external apps via `NotificationListenerService` + `MediaController` and auto-records songs played past 50% onto virtual C-90 tapes.
  - Built-in **Internet Radio** (`RadioPlayerService`) using Media3 `ExoPlayer` with ICY `StreamTitle` parsing and a lightweight dot-matrix world map (`assets/radio/world.json`).
- **Shaders, Multi-Layer Vinyls & Foley:**
  - Uses Android 13+ AGSL `RuntimeShader` (`RenderEffect.createChainEffect`) for refractive frosted acrylic cassette/turntable lids and Interleaved Gradient Noise (`ign()`) dithering.
  - Composites 24 vinyl pressings (`assets/vinyl2/*.webp`, 3–6 grayscale layers per style) off-thread tinted with album art / palette colors, plus peel-and-stick **Stickers** and custom sleeve art.
  - Preloads 60+ short mechanical `.wav` foley samples in `SoundPool` alongside a subtle `0.22f` looping `vinyl_crackle` / `tape_hiss` ambient bed.
  - Uses `DreamService` (`TapeDream`) for standby charging mode, `ProgressBar` indeterminate-drawable tricks for 60fps spinning reels inside `RemoteViews` widgets, and `MediaCodec` (`1080×1920` H.264) for animated story exports.

---

## 3. Unified Cross-Platform `.tdskin` Strategy (Desktop v1.2 → Android v2.0)

Because **Tauri 2 Android** runs the **exact same React + TypeScript + CSS/SVG/Canvas UI** inside Android WebView while delegating native playback/library work to Rust + `Media3`, **a single `.tdskin` skinpack format can work on both Windows and Android** if designed cleanly from the start:

1. **One `.tdskin` ZIP Package Format:**
   - `manifest.json`: Skin metadata (`id`, `name`, `author`, `version`, `layout` preset such as `clean` / `tui` / `clickwheel` / `deckade`, plus `supportsDesktop` / `supportsMobile` flags and customizable `parameters`).
   - `tokens.css`: Validated CSS variables (colors, radii, fonts, optional grain/blur variables) with paired light/dark support.
   - `assets/`: Optional SVG/WebP layers (for multi-layer tinted vinyl/cassette graphics), custom fonts, and optional `<100ms` tactile SFX `.wav`s.
2. **Responsive Layout Rules (Avoid Desktop-Only Lock-In):**
   - Skin layouts must support both **Desktop (`>= 900px`)** and **Compact / Mobile (`< 768px`)** breakpoints (e.g., sidebar collapses to bottom tabs, ClickWheel / Cassette Deck switches from side-by-side split to vertical stacked portrait layout, `env(safe-area-inset-*)` padding for notches/gestures).
   - Never rely exclusively on `:hover` for critical controls (keep touch-friendly tap targets `>= 44×44px`).
3. **Platform-Aware Tactile Bridge:**
   - **Desktop (`v1.2`):** Plays optional mechanical SFX via Web Audio API (`AudioContext` + predecoded `AudioBuffer`s for `<5ms` latency), with a Settings toggle to mute SFX during playback.
   - **Android (`v2.0`):** Routes the same skinpack hook to Android `VibrationEffect` / `HapticFeedback` + `SoundPool` (respecting DAP detection so click sounds never interfere with bit-perfect USB DAC output).
4. **Android Native Audio Lessons (`v2.0`):**
   - Implement `tonedeaf`'s EQ, ReplayGain limiter, speed control, and VU meter inside Media3 **`AudioProcessor`s attached to `DefaultAudioSink`** (Foldman's pattern) rather than Android's limited `DynamicsProcessing`/`Visualizer` APIs.
   - Support Android 14+ **`MIXER_BEHAVIOR_BIT_EXACT`** for USB DACs (ClickWheel's pattern), automatically bypassing DSP when bit-exact mode is active.
