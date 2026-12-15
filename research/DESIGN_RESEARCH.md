# Design Research — Local Music Player

> **Status:** Finalized for v1 (post-interview). See [DECISIONS.md](./DECISIONS.md) and [MVP_SCOPE.md](./MVP_SCOPE.md).

---

## 1. Reference Landscape: What Works & What Doesn't

### Apple Music (Desktop — macOS / Windows)
- **What works:**
  - **Content-first hierarchy:** Generous whitespace, crisp typography, and large square album artwork make the library feel calm and inviting rather than like a spreadsheet.
  - **Predictable left sidebar:** Clean grouping of Library (`Recently Added`, `Artists`, `Albums`, `Songs`) and `Playlists` keeps navigation shallow and immediately legible.
  - **Restrained chrome:** Playback controls, scrubber, volume, and queue toggle sit in a single persistent bar without competing toolbars or meters.
  - **Contextual Queue / Playing Next:** A slide-over queue drawer keeps the main canvas uncluttered while still letting users reorder upcoming tracks.
- **What doesn't work:**
  - **Rigid grid density:** No easy way to adjust album card density on large desktop monitors; power users with 1,000+ albums end up scrolling excessively.
  - **Hidden filesystem reality:** Assumes clean, uniform tags. When local files have missing metadata, compilation mismatches, or folder-based organization, Apple Music's strict tag-only model breaks down.
  - **Streaming-first clutter at the top:** Home/Browse/Radio tabs dominate top-level navigation (irrelevant for a local-only player).

### MusicBee (Windows Power-User Standard)
- **What works:**
  - High information density for large collections, fast keyboard-driven filtering, multi-column track tables, and flexible album grouping.
- **What doesn't work:**
  - Overwhelming default UI with nested panels, dense toolbars, and dated WinForms/custom-chrome aesthetics. Violates our "no audiophile control panel / generic dashboard" principle.

### Dopamine (Minimalist Windows Player)
- **What works:**
  - Clean, distraction-free Windows desktop aesthetic; strong focus on album covers; low cognitive load; effortless folder-to-library onboarding.
- **What doesn't work:**
  - Limited depth when collections grow (fewer tools for handling messy tags, multi-disc quirks, or fast keyboard-first navigation).

### Plexamp (Modern Streaming-Style Local Player)
- **What works:**
  - Delightful micro-interactions, subtle album-art-derived accent tinting, clean typography, and smooth transitions between list/grid and Now Playing.
- **What doesn't work:**
  - Mobile-first UI ported to desktop: ignores desktop window conventions, underutilizes wide screens, and hides actions behind long-presses or tiny icons.

### Strawberry (Cross-Platform Collector Player)
- **What works:**
  - Treats local folder hierarchies with respect, fast native list rendering, reliable three-pane mental model.
- **What doesn't work:**
  - Utilitarian, retro Qt aesthetic; visually busy with tabs and side panels by default.

### Mornye (Primary Reference)
- *See [MORNye_RESEARCH.md](./MORNye_RESEARCH.md) for codebase-verified UI/UX patterns and layout details.*

---

## 2. Visual Design Principles (Finalized)

1. **Artwork & Typography First:** Album art and clear typographic hierarchy (Title → Artist → Metadata) carry the interface. Avoid heavy borders, cards-inside-cards, and decorative gradients.
2. **Calm, Uncluttered Chrome:** Keep persistent controls to essentials (transport, track info, progress, volume, queue, search). Secondary settings and library maintenance live in a dedicated Settings view, not the main canvas.
3. **Desktop-Native Ergonomics:** Support mouse hover actions (quick play/queue on album art), right-click context menus, keyboard shortcuts (`Space`, `Ctrl+F`, arrow navigation), and responsive multi-column scaling—not a scaled-up mobile app.
4. **Honest Local-First UX:** Acknowledge local realities gracefully (sensible fallbacks when artwork or tags are missing, without exposing filesystem folder trees in v1).
5. **Independent Identity:** Borrow Apple Music's *restraint and clarity*, not its exact macOS chrome or streaming-store layout.

---

## 3. Navigation & Application Layout

### Finalized 3-Region Shell (Desktop v1)
- **Fixed Left Sidebar:** Library (`Albums`, `Artists`, `Tracks`), Collection (`Favourites`, `Recently Played`), `Playlists`, and `Settings`. *(No folder-tree browser in v1.)*
- **Main Content Canvas:** Virtualized Album Grid (with compact/comfortable density toggle), Artist Split View, Track Table, and Album Detail.
- **Bottom Player Bar:** Anchored at the **bottom** (artwork thumbnail, title/artist, transport controls, scrubber, volume, EQ/Now Playing/Queue toggles).
- **Right Slide-Over Queue Drawer:** Toggleable `Playing Next` panel with drag-to-reorder, remove, and clear.
- **Expandable Now Playing View:** Full-window focus view with large artwork and optional Artwork Accent tinting.
- **Window Close (`X`):** Stops playback and exits cleanly (no minimize-to-tray in v1).

---

## 4. Component Inventory

- **Shell & Navigation:** Collapsible/fixed left sidebar, custom or Mica-integrated Windows 11 titlebar, global search input (`Ctrl+K` / `Ctrl+F`).
- **Library Views:**
  - `AlbumGrid`: Virtualized responsive grid with square artwork (`1:1`), title, artist, subtle hover play/more overlay, and optional density toggle.
  - `AlbumDetail`: Header with large artwork, album metadata (year, track count, total duration, format badge if subtle), Play / Shuffle actions, and disc-grouped tracklist.
  - `ArtistView`: Split master-detail (virtualized artist list on left, artist's albums + top/all tracks on right).
  - `SongTable`: Virtualized high-performance table (Title, Artist, Album, Duration, Favourite heart) with column sorting.
- **Playback & Queue:**
  - `PlayerBar` (mini-player / persistent transport): Artwork thumbnail, track/artist links, Play/Pause, Next/Prev, Shuffle/Repeat, seekable progress bar with timecodes, volume slider/mute, Queue toggle, Now Playing expand button.
  - `QueueDrawer`: Slide-over panel showing "Playing Next" (drag-to-reorder, remove, clear) and recent queue history.
  - `NowPlayingView`: Focused/immersive view highlighting large artwork, optional subtle ambient background tinting, and upcoming track preview.
- **Feedback & States:** Empty library onboarding ("Add Music Folder"), scan progress indicator (non-blocking), missing-artwork placeholder (clean monogram/icon, not broken image), toast/inline error feedback for unreadable files.

---

## 5. Typography & Colour System Considerations

### Typography
- **Windows 11 Native Stack:** `Segoe UI Variable` (or `Inter` / `Plus Jakarta Sans` bundled for cross-platform consistency with future Android).
- **Hierarchy:**
  - Page Title: `24–28px`, SemiBold/Bold, tight tracking.
  - Section / Album Title: `15–18px`, SemiBold.
  - Track Title (Primary): `14px`, Medium.
  - Artist / Secondary Metadata: `12–13px`, Regular, muted foreground.
  - Timestamps / Track Numbers: `tabular-nums` (`font-variant-numeric: tabular-nums`) so scrubbers and tables never jitter.

### Colour System & Theme Architecture
- **Modes & Paired Palettes:** Light, Dark, and Follow Windows System. Every built-in palette ships both Light and Dark variants (**Default Clean**, **Rose Pine** / **Rose Pine Dawn**, **Catppuccin Mocha** / **Catppuccin Latte**, **Gruvbox Dark** / **Gruvbox Light**, **Tokyo Night** / **Tokyo Night Day**).
- **Artwork Accent:** Optional dynamic tinting extracted and cached per `cover_hash`, clamped to a WCAG AA contrast floor.
- **Post-MVP Skin Packs (v1.2):** React presentational views (`src/ui/`) are decoupled from headless player/library hooks (`src/core/`) so future structural skin packs (Spotify TUI/terminal, Neo-Brutalism, Retro CRT/Y2K/Win98, Neumorphism) can swap layouts without touching core logic.

---

## 6. Interaction, Accessibility & Desktop Usability

- **Keyboard-First:** `Space` (play/pause), `Ctrl+F` (search), `Left/Right` (seek ±5s), `Ctrl+Left/Right` (prev/next), `Up/Down` + `Enter` in lists.
- **Mouse & Drag-and-Drop:** Drag tracks/albums onto playlists or the queue; reorder queue items; double-click track to play (with clear rule for whether double-clicking replaces queue or plays next).
- **Accessibility:** Full keyboard focus rings (`:focus-visible`), ARIA roles for sliders/listboxes/buttons, `prefers-reduced-motion` support to disable ambient transitions, and WCAG AA contrast on all muted metadata text.
- **Windows 11 Usability:** Respect OS light/dark preference, DPI scaling, window state persistence (size/position), and clean close-and-stop behavior on window exit (`X`).
