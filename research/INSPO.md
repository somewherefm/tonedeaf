# Inspiration & Reference Repositories (`INSPO.md`)

> Curated open-source desktop and cross-platform music players collected as UX, architecture, and feature references for Tonedeaf.

---

## Offline Music Players (Windows)

- **Audion** — https://github.com/dupitydumb/Audion
  - *Stack:* Rust + Svelte/web frontend.
  - *Takeaways:* Synced lyrics (LRCLIB + offline cache), full-screen lyrics/playback mode, floating mini-player, custom skins/artwork-derived themes, AutoMix crossfade.
- **Harmonoid** — https://github.com/harmonoid/harmonoid
  - *Stack:* Flutter + `mpv`/FFmpeg + TagLib.
  - *Takeaways:* Cohesive Material Design animations, squiggly progress indicator, dynamic artwork-tinted lyrics view, `.lrc` + embedded + online lyrics, built-in tag editing, fallback covers, Discord RPC / Last.fm.
- **Nora** — https://github.com/Sandakan/Nora
  - *Stack:* Electron + React.
  - *Takeaways:* Warm rounded aesthetic, distraction-free mini-player, clean Light/Dark switching, Home/dashboard feel, enhanced synced lyrics, built-in metadata editor.

---

## Online Streaming Clients (Windows / Cross-Platform UI References)

- **BitChord** — https://github.com/kushagrasinghx/BitChord/
  - *Takeaways:* Apple Music-inspired aesthetics, synced lyrics (LRCLIB), gapless & crossfade UX.
- **Chilpa** — https://github.com/vicrodh/chilpa
  - *Takeaways:* Native multi-source Hi-Fi desktop player (Linux/macOS/Windows) with bit-perfect audio engine and extensible source plugin architecture.
- **cloudmus** — https://github.com/cloudmus/cloudmus
  - *Takeaways:* C++20/Qt6 + Python/Rust unified queue across local and remote sources.
- **Levyra** — https://github.com/LUC4N3X/Levyra-deepsound
  - *Takeaways:* Privacy-first no-account UX, synced lyrics, local library integration.
- **limusic** — https://github.com/SimoHypers/limusic
  - *Takeaways:* Tauri + Rust + SvelteKit desktop integration, media keys, lyrics view.
- **Metrolist** — https://github.com/MetrolistGroup/Metrolist
  - *Takeaways:* Material 3 Expressive spacing, customizable navigation & player layouts.
- **Mixtape** — https://github.com/Lorine-ui/Mixtape
  - *Stack:* C++17 + Dear ImGui (DX11/OpenGL ES) + miniaudio (Windows & Android).
  - *Takeaways:* Ultra-lightweight native UI, local FLAC/MP3/WAV + multi-source playback, waveform clip/loop cutter, 17 built-in themes, synced lyrics, listening stats.
- **Mixtapes** — https://github.com/m-obeid/Mixtapes
  - *Takeaways:* Mixtape/collection curation concepts.
- **muffon** — https://github.com/staniel359/muffon
  - *Takeaways:* Deep metadata/tag exploration, MusicBrainz/Discogs artist/album enrichment, dual-source lyrics.
- **Nuclear** — https://github.com/nukeop/nuclear
  - *Takeaways:* JSON-based theme engine (surface colors, shadows, borders), drag-and-drop queue management.
- **Pear Desktop** — https://github.com/pear-devs/pear-desktop
  - *Takeaways:* Custom themes, desktop window/tray polish, plugin architecture.
- **RiPlay** — https://github.com/fast4x/RiPlay
  - *Takeaways:* Customizable corner roundness/theming, audio visualizer, normalization & crossfade controls.
- **SimpMusic** — https://github.com/maxrave-dev/SimpMusic
  - *Takeaways:* Dynamic artwork-adaptive palette, floating capsule player bar, mini-player, word-by-word synced lyrics, Windows SMTC & tray polish.
- **sonora** — https://github.com/sonorahq/sonora
  - *Takeaways:* Rust + GPUI ultra-fast native UI unifying local files and streaming with low memory overhead.
- **Spotube** — https://github.com/KRTirtho/spotube
  - *Takeaways:* Clean OLED-friendly layouts, collapsible sidebar, time-synced lyrics panel.

---

## Mobile & Retro Skinpack References (Closed-Source UX Studies)

> Closed-source Google Play apps tracked solely for black-box UX/interaction inspiration for Tonedeaf's future skinpacks (clean-room reimplementation only — never copy code or assets).

- **deckade – Retro Player** (Google Play Store, closed-source)
  - *Takeaways:* Tactile cassette tape deck, CD player, and vinyl turntable visual skins synchronized with active playback state and progress animations.
- **ClickWheel / retroPod** (Google Play Store, closed-source)
  - *Takeaways:* Classic iPod-style click-wheel ergonomics, rotational angular scrubbing/menu inertia, and crisp mechanical click feedback for tactile skinpack design.

### Open-Source ClickWheel & Deckade Alternatives

**iPod Click-Wheel Alternatives**
- **ClassiPod** — https://github.com/adeeteya/Classipod (Cross-platform: Android/iOS/Desktop/Web; local audio + Subsonic/Navidrome, click wheel, metadata cache, embedded lyrics)
- **ipod-classic-js** — https://github.com/tvillarete/ipod-classic-js (React + TypeScript + Framer Motion; iPod Classic click-wheel gestures, Silver/Black/U2 themes, Brick mini-game)
- **iPod-Classic** — https://github.com/RitishKhanna/iPod-Classic (React; local playback, wheel color & wallpaper customization)
- **iRetro** — https://github.com/shivanshm1726/iretro (Web/PWA; iPod-inspired color themes and wheel scrubbing)

**Cassette Deck / Walkman / Stereo Stack Alternatives (like deckade)**
- **FerronicPlayer** — https://github.com/romeyp/FerronicPlayer (Android / Jetpack Compose; cassette deck UI that expands on foldables/tablets into a full stereo component stack: dual cassette deck, CD player, receiver, amp)
- **Tapeman** — https://github.com/artywah/Tapeman (Sony Walkman WM-RX707-inspired digital tape player supporting local audio and streaming sources across mobile & desktop)
- **cassette-tape-player** — https://github.com/AvYour/cassette-tape-player (Flutter/Android; custom-painted spinning reels, rotary volume knob, frosted transport keys, stereo VU meters, mechanical tape SFX)
- **velvetune** — https://github.com/WarmSpark/velvetune (Native Android open-source retro cassette player)
- **seni-pocketman** — https://github.com/syrene8655-cloud/seni-pocketman (Web/JS; retro Walkman/cassette skin supporting local files)

---

## Showcase Skins & Feature Inspirations

- **Auraloom (Spicetify)** — https://github.com/furkantecir/Auraloom (https://www.reddit.com/r/spicetify/comments/1ymdsqh/showcase_auraloom_three_distinct_spotify/)
  - *Takeaways:* Three hot-swappable structural skins in one project: **Neumorphic** (soft tactile mint/white cards & floating album carousel), **Vinyl** (diagonal dark/cream split with spinning record + tonearm & bottom waveform scrubber), and **Cupid** (retro pink 16-bit desktop window with illustrated bedroom turntable).
- **Mixtape — Clips / Cut Feature** — https://github.com/Lorine-ui/Mixtape (https://www.reddit.com/r/windowsapps/comments/1y5ufj8/i_made_a_free_music_player_where_you_can_cut_out/)
  - *Takeaways:* Non-destructive waveform segment editor with **Keep** (play only selected range) and **Cut** (skip selected range during playback), **Preview**, and a dedicated **Clips** tab — zero modification to original audio files.
- **CDPlayer** — https://github.com/Kizarov3/CDPlayer (https://www.reddit.com/r/SideProject/comments/1xh0of1/i_made_a_music_player_that_feels_like_a_real_cd/)
  - *Takeaways:* Spine-out **CD Shelf** view (wooden shelves, A–Z dividers, shrink-wrapped unplayed albums, jewel-case overlay), spinning printed CD with **flip-to-data-side** (concentric track rings + laser indicator), 4 player looks (*Hi-Fi deck*, *Album sleeve*, *Lyrics*, *Word-by-word Karaoke*), and an album-colored bar visualizer.
- **Nextamp (Modern Winamp Skin)** — https://www.reddit.com/r/winamp/comments/1x1hz14/created_a_modern_music_player_with_winamp_skin/
  - *Takeaways:* Faithful pixel-crisp Winamp Classic aesthetic adapted to a modern library: LED clock, live spectrum analyzer, scrolling marquee, collapsible 10-band graphic EQ deck, and green-on-black tabbed Library/Queue/Dir/FM Radio/Podcasts UI.
- **Mochy — Transition Editor / AutoMix** — https://www.reddit.com/r/Mochy/comments/1yjr1k4/so_why_is_nobody_talking_about_this_insane_feature/
  - *Takeaways:* Visual DJ transition editor between consecutive tracks: overlapping waveforms, BPM display & Beat-Match toggle, synced lyrics at the splice point, draggable **Mix** & **HPF (High-Pass Filter)** automation curves, presets, preview, and per-playlist transition saving.
