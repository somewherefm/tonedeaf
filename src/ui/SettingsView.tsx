import { FolderPlus, RefreshCw, Trash2 } from "lucide-react";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { useThemeStore } from "../core/themeStore";
import type { GridDensity, ReplayGainMode, ThemeMode, ThemePalette } from "../core/types";
import { CustomSelect } from "./CustomControls";

const PALETTES: { id: ThemePalette; label: string }[] = [
  { id: "clean", label: "Default Clean" },
  { id: "rose-pine", label: "Rose Pine" },
  { id: "catppuccin", label: "Catppuccin" },
  { id: "gruvbox", label: "Gruvbox" },
  { id: "tokyo-night", label: "Tokyo Night" },
];

export function SettingsView() {
  const {
    mode,
    palette,
    density,
    artworkAccent,
    setMode,
    setPalette,
    setDensity,
    setArtworkAccent,
  } = useThemeStore();
  const {
    folders,
    scanning,
    scanProgress,
    lastScanSummary,
    autoRescanOnLaunch,
    autoWatchFolders,
    musicbrainzEnabled,
    setAutoRescan,
    setDesktopSettings,
    addFolderDialog,
    removeFolder,
    startScan,
  } = useLibraryStore();
  const {
    devices,
    selectedDeviceId,
    selectDevice,
    loadDevices,
    replayGainMode,
    setReplayGainMode,
  } = usePlayerStore();

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-2xl space-y-6 p-8">
        <div>
          <h2 className="text-2xl font-bold tracking-tight">Settings</h2>
          <p className="mt-1 text-sm" style={{ color: "var(--text-secondary)" }}>
            Music folders, scanning behavior, and appearance.
          </p>
        </div>

        {/* Music Folders */}
        <section
          className="space-y-4 rounded-xl border p-5"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold">Music Library Folders</h3>
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={scanning || folders.length === 0}
                onClick={() => void startScan()}
                className="inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium disabled:opacity-50"
                style={{
                  backgroundColor: "var(--bg-canvas)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <RefreshCw className={`h-3.5 w-3.5 ${scanning ? "animate-spin" : ""}`} />
                {scanning ? "Scanning..." : "Rescan Now"}
              </button>
              <button
                type="button"
                onClick={() => void addFolderDialog()}
                className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium text-white"
                style={{ backgroundColor: "var(--accent)" }}
              >
                <FolderPlus className="h-3.5 w-3.5" />
                Add Folder
              </button>
            </div>
          </div>

          {folders.length === 0 ? (
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              No folders configured yet. Add a folder to index your local music.
            </p>
          ) : (
            <ul className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
              {folders.map((folder) => (
                <li key={folder.id} className="flex items-center justify-between py-2.5 text-xs">
                  <span className="truncate font-mono opacity-90">{folder.path}</span>
                  <button
                    type="button"
                    onClick={() => void removeFolder(folder.id)}
                    className="ml-3 rounded p-1 opacity-60 hover:opacity-100"
                    title="Remove Folder"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </li>
              ))}
            </ul>
          )}

          {scanning && scanProgress && (
            <div className="space-y-1 pt-1">
              <div className="flex justify-between text-[11px] tabular-nums" style={{ color: "var(--text-secondary)" }}>
                <span className="truncate">{scanProgress.current_file}</span>
                <span className="ml-2 shrink-0">
                  {scanProgress.scanned} / {scanProgress.total}
                </span>
              </div>
              <div className="h-1.5 overflow-hidden rounded-full" style={{ backgroundColor: "var(--bg-sidebar)" }}>
                <div
                  className="h-full transition-all"
                  style={{
                    width: `${scanProgress.total > 0 ? (scanProgress.scanned / scanProgress.total) * 100 : 0}%`,
                    backgroundColor: "var(--accent)",
                  }}
                />
              </div>
            </div>
          )}

          {!scanning && lastScanSummary && (
            <p className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
              Last scan: {lastScanSummary.added} added, {lastScanSummary.updated} updated,{" "}
              {lastScanSummary.relinked} relinked, {lastScanSummary.unchanged} unchanged
              {lastScanSummary.marked_missing > 0
                ? `, ${lastScanSummary.marked_missing} missing`
                : ""}
              .
            </p>
          )}

          <label className="flex items-center justify-between border-t pt-3 text-sm" style={{ borderColor: "var(--border-subtle)" }}>
            <span>Automatically rescan on app launch</span>
            <input
              type="checkbox"
              checked={autoRescanOnLaunch}
              onChange={(e) => void setAutoRescan(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent)]"
            />
          </label>

          <label className="flex items-center justify-between border-t pt-3 text-sm" style={{ borderColor: "var(--border-subtle)" }}>
            <div>
              <span>Watch music folders automatically</span>
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                Detect added or changed audio files in the background without manual rescanning.
              </p>
            </div>
            <input
              type="checkbox"
              checked={autoWatchFolders}
              onChange={(e) => void setDesktopSettings({ autoWatchFolders: e.target.checked })}
              className="h-4 w-4 accent-[var(--accent)]"
            />
          </label>

          <label className="flex items-center justify-between border-t pt-3 text-sm" style={{ borderColor: "var(--border-subtle)" }}>
            <div>
              <span>Enable MusicBrainz metadata lookup</span>
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                Show online MusicBrainz & Cover Art Archive search inside the Metadata Editor.
              </p>
            </div>
            <input
              type="checkbox"
              checked={musicbrainzEnabled}
              onChange={(e) => void setDesktopSettings({ musicbrainzEnabled: e.target.checked })}
              className="h-4 w-4 accent-[var(--accent)]"
            />
          </label>
        </section>

        {/* Audio Output */}
        <section
          className="space-y-4 rounded-xl border p-5"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold">Audio Output</h3>
            <button
              type="button"
              onClick={() => void loadDevices()}
              className="rounded-lg border px-2.5 py-1 text-xs"
              style={{
                backgroundColor: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              Refresh Devices
            </button>
          </div>

          <div className="flex items-center justify-between gap-4">
            <span className="text-sm">Output Device</span>
            <CustomSelect<string>
              value={selectedDeviceId ?? ""}
              align="right"
              ariaLabel="Output device"
              className="w-64"
              options={[
                { value: "", label: "Windows Default Device" },
                ...devices.map((dev) => ({
                  value: dev.id,
                  label: `${dev.name}${dev.is_default ? " (Default)" : ""}`,
                })),
              ]}
              onChange={(val) => void selectDevice(val || null)}
            />
          </div>

          <div className="flex items-center justify-between gap-4 border-t pt-3" style={{ borderColor: "var(--border-subtle)" }}>
            <div>
              <span className="text-sm">ReplayGain Normalization</span>
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                Levels perceived loudness across tracks using peak-safe limiting.
              </p>
            </div>
            <CustomSelect<ReplayGainMode>
              value={replayGainMode}
              align="right"
              ariaLabel="ReplayGain mode"
              className="w-40"
              options={[
                { value: "off", label: "Off" },
                { value: "track", label: "Track Gain" },
                { value: "album", label: "Album Gain" },
              ]}
              onChange={(val) => void setReplayGainMode(val)}
            />
          </div>
        </section>

        {/* Appearance */}
        <section
          className="space-y-4 rounded-xl border p-5"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <h3 className="text-sm font-semibold">Appearance</h3>

          <div className="flex items-center justify-between">
            <span className="text-sm">Theme Mode</span>
            <CustomSelect<ThemeMode>
              value={mode}
              align="right"
              ariaLabel="Theme mode"
              className="w-48"
              options={[
                { value: "system", label: "Follow Windows System" },
                { value: "light", label: "Light" },
                { value: "dark", label: "Dark" },
              ]}
              onChange={(val) => setMode(val)}
            />
          </div>

          <div className="flex items-center justify-between">
            <span className="text-sm">Colour Palette</span>
            <CustomSelect<ThemePalette>
              value={palette}
              align="right"
              ariaLabel="Colour palette"
              className="w-48"
              options={PALETTES.map((p) => ({ value: p.id, label: p.label }))}
              onChange={(val) => setPalette(val)}
            />
          </div>

          <div className="flex items-center justify-between">
            <span className="text-sm">Album Grid Density</span>
            <CustomSelect<GridDensity>
              value={density}
              align="right"
              ariaLabel="Album grid density"
              className="w-48"
              options={[
                { value: "comfortable", label: "Comfortable" },
                { value: "compact", label: "Compact" },
              ]}
              onChange={(val) => setDensity(val)}
            />
          </div>

          <label
            className="flex items-center justify-between border-t pt-3 text-sm"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <div>
              <span>Artwork Accent in Now Playing</span>
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                Subtly tints the expanded Now Playing view from the current album cover.
              </p>
            </div>
            <input
              type="checkbox"
              checked={artworkAccent}
              onChange={(e) => setArtworkAccent(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent)]"
            />
          </label>
        </section>
      </div>
    </div>
  );
}
