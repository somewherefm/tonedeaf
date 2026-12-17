# Skin Engine, Plugins Engine & Marketplace Plan

> Locked architectural specification for **tonedeaf** Milestones **A (v1.2)**, **B (v1.2)**, **C (v1.3)**, and **D (v1.4)**.

---

## Release Cadence & Branch Discipline
- **v1.2 (Milestones A + B):** Headless `Shell.tsx` refactor, hardened `.tdskin` Skin Engine, `tonedeaf-skin.schema.json`, CI, `THIRD_PARTY_NOTICES.md`, `SMOKE_TEST.md`, and the **Spotify TUI** structural skin.
- **v1.3 (Milestone C):** Rust-only networking + `Settings → Network` (Offline Mode + Network Activity Log + per-plugin host allowlists), Plugins Engine, and **Online Radio** (`Radio-Browser.info`).
- **v1.4 (Milestone D):** Free **Marketplace** (`somewherefm/tonedeaf-marketplace`) under `Settings → Marketplace` with ETag caching, pinned release assets, SHA-256 verification, and local `.tdskin` import.
- Work on a dedicated branch per milestone and merge to `main` only after the manual checklist in [SMOKE_TEST.md](SMOKE_TEST.md) passes.

---

## Milestone A — Skin Engine (`.tdskin`) & Hardening

### Structural Layouts vs `.tdskin` Packages
- **Structural layouts** (`clean`, `tui`, and future `brutalist`, `win98`, `clickwheel`, `cassette`) are React code shipped with `tonedeaf` releases.
- **`.tdskin` packages** are data-only archives/folders that retheme built-in layouts via validated tokens, loader-generated `@font-face` rules, and scoped sanitized CSS. They **never** execute third-party JavaScript.
- `SkinShell` interface stays generic so future Android (`v2.0`) can plug in `MobileShell`, without building `MobileShell` in v1.2.

### Loader & Sandbox Hardening Rules
1. **Sanitize once, serve from a copy:** Every skin (including folder skins) is validated and copied/extracted into `$APPDATA/skins-cache/<skin_id>/<hash16>/` before use. Assets are served strictly from `skins-cache/**`, never directly from user-editable folders.
2. **Symlink & reparse-point rejection:** Folder skins reject symlinks, Windows junctions, and any `FILE_ATTRIBUTE_REPARSE_POINT` (`0x0400`). Every path is canonicalized and verified to remain inside the skin root.
3. **Path & archive bounds:** Reject `..`, leading `/` or `\`, backslashes, `:` (drive letters / ADS), NUL/control characters, Windows reserved names (`CON`, `PRN`, `NUL`, etc.), paths `> 180` chars, and case-insensitive path collisions. Enforce `MAX_SKIN_FILES = 32`, `MAX_SKIN_FILE_BYTES = 2 MiB`, `MAX_SKIN_TOTAL_BYTES = 8 MiB` during streaming decompression (zip-bomb protection).
4. **Asset extension allowlist:** Only `woff2`, `png`, `webp`, `jpg` (checked by extension **and** magic bytes). **No SVG** (can carry scripts), no `.wav` (deferred until hardware skins; optional `sfx` field reserved in manifest), no executables.
5. **Loader-generated `@font-face`:** Only the loader generates `@font-face` rules from validated `assets/*.woff2` files. Skin CSS may not declare `@font-face` or `@import`.
6. **AST CSS Sanitizer (`cssparser`):**
   - Property allowlist; reject `expression()`, `javascript:`, `data:`, and any remote `url()`.
   - Relative `url(...)` values are permitted only for validated cached assets in the same skin.
   - Every comma-separated selector branch must scope to `[data-slot=...]` or `[data-skin=...]` (never `html`, `body`, `*`, or modal dialogs).
   - Recursively sanitize `@media` / `@supports` (max nesting depth `4`).
   - Reject `position: fixed` and clamp `z-index` to `[-10, 20]`.
7. **CSSOM Injection & Strict CSP:** Inject skin CSS via `document.adoptedStyleSheets` (`CSSStyleSheet.replaceSync`) instead of `<style>` tags or `unsafe-inline`. Restrict `assetProtocol.scope` to `["$APPDATA/covers/**", "$APPDATA/skins-cache/**"]`.
8. **Per-scheme mode support:** Schemes declare `modes: ["dark"] | ["dark", "light"]`. Dark-only schemes force `dark` and disable the Light/System toggle.
9. **Dev-only hot-reload:** `notify` skin folder watching runs only in debug builds or when **Developer Mode** is toggled on, and every reload re-runs the full sanitize+copy pipeline.
10. **Schema validation:** Validate manifests and tokens against [schemas/tonedeaf-skin.schema.json](../schemas/tonedeaf-skin.schema.json). Unknown token keys are **rejected**, not ignored.
11. **Trust model:** A local `.tdskin` SHA-256 proves integrity, not trust. Local imports always show a first-install warning. SHA-256 verification is authoritative only for pinned Marketplace entries.

---

## Milestone B — Spotify TUI Structural Skin (`v1.2`)
- Text-first Spicetify `text` aesthetic: thin `1px` borders, monospace typography, cover art off by default with `cover: "off" | "ascii" | "normal"` skin parameter.
- Default scheme: **Rose Pine** (paired `Rose Pine` / `Rose Pine Dawn`), plus `Gruvbox`, `Catppuccin`, `Tokyo Night` (paired dark/light), and dark-only `Nord`, `Dracula`, `Spotify`.
- Skin-layered keymap (`j`/`k`, `/`, `1–4`) in the headless controller, disabled while typing in inputs and non-conflicting with existing `S`/`R`/`M` shortcuts.

---

## Milestone C — Plugins Engine, Network Controls & Online Radio (`v1.3`)
- **Rust-only networking:** All HTTP calls go through Rust commands (never frontend `fetch`). Add `Settings → Network` with an **Offline Mode** master toggle (also disabling MusicBrainz & LRCLIB), a **Network Activity Log** (host, purpose, byte count — never full URLs with query strings or tokens), and per-plugin host allowlists.
- **Plugins Engine:** Plain-data contribution points (`sidebarItems`, `views`, `settingsSection`, `contextMenuActions`, `nowPlayingBadges`) so future sidecar/WASM plugins can feed them. All optional plugins default to **OFF**.
- **Online Radio (`Radio-Browser.info`):**
  - Dynamic mirror resolution via `all.api.radio-browser.info` with fallback, consistent `tonedeaf/1.0.0` `User-Agent`, hide broken stations, call `/json/url/{uuid}` on play, link to Radio-Browser's terms.
  - Synchronous reader thread (`reqwest::blocking` → bounded ring buffer → non-seekable `MediaSource` for Symphonia). Prebuffer `2–3s`, rebuild probe/decoder on reconnect with backoff & max-reconnect limit, output silence + `"Buffering..."` on underrun, strip `icy-metaint` metadata frames for live `StreamTitle`, enforce timeouts/redirect/`.m3u`/`.pls` recursion caps, and reject HLS with `"Unsupported stream (HLS)"`.
  - Live streams bypass seek, gapless, crossfade, WSOLA speed, ReplayGain, and R128; EQ and Volume stay active; SMTC omits timeline.
  - Radio runs as a separate session overlay (pauses & saves local queue, disables Next/Prev, offers `"Resume <album> at <time>"` on stop, and stops cleanly if Offline Mode is enabled mid-stream).
  - Dedicated `radio_history` & `radio_favourites` (keyed by `stationuuid` with display snapshot, re-resolved on play, marked unavailable instead of deleted) isolated from Statistics.
  - **Post-v1.3 Radio Backlog:** Improve Online Radio catalogue & discovery (curated station directories like SomaFM / NTS / custom stations, country & language filtering, Radio Garden–style exploration, and optional HLS support).

---

## Milestone D — Free Marketplace (`v1.4`)
- Dedicated `somewherefm/tonedeaf-marketplace` registry repo (`index.json` with pinned release-asset URLs, `sha256`, `min_app_version`, `api_version`, and `size`; `type: "snippet"` reserved).
- Lives under `Settings → Marketplace` (`Skins` | `Plugins` | `Installed` tabs). Fetches catalog only when opened using **ETag** conditional GETs + cached offline catalog with `"last updated"` timestamp.
- Verifies SHA-256 before extraction; supports GitHub repo-URL paste for repos resolving to a release asset with manifest.
