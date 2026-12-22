# tonedeaf Marketplace Registry (Seed)

This folder is the seed template for the dedicated `somewherefm/tonedeaf-marketplace` registry repository used by **Settings → Marketplace** in tonedeaf.

## Layout
- `index.json` — Registry catalog validated against `schemas/tonedeaf-marketplace-index.schema.json`.
- GitHub Releases — Host immutable `.tdskin` release assets pinned by URL and SHA-256 hash.

## Submitting a Skin
1. Package your skin as a `.tdskin` archive containing `manifest.json`, optional `custom_css`, and allowed assets (`woff2`, `png`, `webp`, `jpg`).
2. Publish a GitHub Release with the `.tdskin` file attached.
3. Compute its SHA-256 checksum and exact byte size:
   - PowerShell: `Get-FileHash my-skin.tdskin -Algorithm SHA256` and `(Get-Item my-skin.tdskin).Length`
   - macOS/Linux: `sha256sum my-skin.tdskin` and `wc -c < my-skin.tdskin`
4. Open a pull request adding your entry to `index.json` with the pinned release asset `download_url`, `sha256`, `size`, `min_app_version`, and `api_version`.

Every entry must point to an immutable release asset over `https://`. tonedeaf verifies the SHA-256 checksum before extracting any Marketplace download.
