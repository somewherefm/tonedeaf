import {
  AlertTriangle,
  FolderOpen,
  FolderPlus,
  Info,
  Palette,
  Puzzle,
  RefreshCw,
  SlidersHorizontal,
  Trash2,
  Volume2,
  Wifi,
  X,
} from "lucide-react";
import { useState } from "react";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { isPluginEnabledInList, usePluginStore } from "../core/pluginStore";
import { useSkinStore } from "../core/skinStore";
import { useThemeStore } from "../core/themeStore";
import type { GridDensity, ReplayGainMode, ThemeMode, ThemePalette } from "../core/types";
import { CustomSelect, Slider } from "./CustomControls";
import { EqualizerPanel } from "./EqualizerPanel";
import { GdriveSettingsCard } from "./GdriveSettingsCard";

type SettingsCategory =
  | "library"
  | "audio"
  | "equalizer"
  | "appearance"
  | "plugins"
  | "network"
  | "about";

const CATEGORIES: {
  id: SettingsCategory;
  label: string;
  icon: typeof FolderOpen;
}[] = [
  { id: "library", label: "Library", icon: FolderOpen },
  { id: "audio", label: "Audio & Playback", icon: Volume2 },
  { id: "equalizer", label: "Equalizer", icon: SlidersHorizontal },
  { id: "appearance", label: "Appearance", icon: Palette },
  { id: "plugins", label: "Plugins", icon: Puzzle },
  { id: "network", label: "Network", icon: Wifi },
  { id: "about", label: "About & Shortcuts", icon: Info },
];

const PALETTES: { id: ThemePalette; label: string }[] = [
  { id: "clean", label: "Default Clean" },
  { id: "rose-pine", label: "Rose Pine" },
  { id: "catppuccin", label: "Catppuccin" },
  { id: "gruvbox", label: "Gruvbox" },
  { id: "tokyo-night", label: "Tokyo Night" },
];

const SHORTCUTS: { keys: string; action: string }[] = [
  { keys: "Space", action: "Play / Pause" },
  { keys: "Alt + ← / Alt + →", action: "Navigate Back / Forward" },
  { keys: "Ctrl + K / Ctrl + F", action: "Focus Search" },
  { keys: "Ctrl + L", action: "Toggle Fullscreen Now Playing / Mini Lyrics" },
  { keys: "Ctrl + M", action: "Toggle Mini-Player" },
  { keys: "← / →", action: "Seek -5s / +5s" },
  { keys: "Ctrl + ← / Ctrl + →", action: "Previous / Next Track" },
  { keys: "↑ / ↓", action: "Volume Up / Down" },
  { keys: "M", action: "Mute / Unmute" },
  { keys: "S", action: "Toggle Shuffle" },
  { keys: "R", action: "Cycle Repeat Mode" },
  { keys: "Esc", action: "Exit Fullscreen Now Playing" },
];

function ToggleSwitch({
  checked,
  onChange,
  ariaLabel,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  ariaLabel?: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      onClick={() => onChange(!checked)}
      className="relative inline-flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full transition-colors focus:outline-none"
      style={{
        backgroundColor: checked ? "var(--accent)" : "var(--bg-sidebar)",
        border: "1px solid var(--border-subtle)",
      }}
    >
      <span
        className="inline-block h-3.5 w-3.5 rounded-full bg-white shadow-sm transition-transform"
        style={{
          transform: checked ? "translateX(17px)" : "translateX(2px)",
        }}
      />
    </button>
  );
}

export function SettingsView() {
  const [activeCategory, setActiveCategory] = useState<SettingsCategory>("library");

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
    skins,
    activeSkinId,
    activeSchemeId,
    activeSchemeModes,
    activeParams,
    developerMode,
    pendingImport,
    warnings: skinWarnings,
    error: skinError,
    setActiveSkin,
    setSkinParam,
    inspectLocalSkin,
    confirmImportPendingSkin,
    cancelPendingImport,
    removeSkin,
    openSkinsFolder,
    setDeveloperMode,
    clearError: clearSkinError,
  } = useSkinStore();
  const activeSkin = skins.find((s) => s.id === activeSkinId) ?? skins[0];
  const darkOnlyScheme =
    activeSchemeModes.length === 1 && activeSchemeModes[0] === "dark";
  const {
    folders,
    scanning,
    scanProgress,
    lastScanSummary,
    autoRescanOnLaunch,
    autoWatchFolders,
    musicbrainzEnabled,
    unparsableFiles,
    analyzingLoudness,
    loudnessProgress,
    setAutoRescan,
    setDesktopSettings,
    addFolderDialog,
    removeFolder,
    startScan,
    dismissUnparsableFile,
    retryUnparsableFiles,
    revealInExplorer,
    startLoudnessAnalysis,
  } = useLibraryStore();
  const {
    plugins,
    networkSettings,
    networkLog,
    setPluginEnabled,
    setOfflineMode,
    setPluginAllowlist,
    refreshNetworkLog,
    clearNetworkLog,
  } = usePluginStore();
  const [allowlistDrafts, setAllowlistDrafts] = useState<Record<string, string>>({});

  const {
    devices,
    selectedDeviceId,
    selectDevice,
    loadDevices,
    replayGainMode,
    setReplayGainMode,
    playbackSpeed,
    crossfadeMs,
    exponentialVolume,
    autoMixEnabled,
    setAudioPrefs,
  } = usePlayerStore();

  return (
    <div className="flex h-full min-h-0">
      {/* Left Category Rail */}
      <aside
        className="flex w-52 shrink-0 flex-col border-r p-4 select-none"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <h2 className="mb-4 px-2 text-xl font-bold tracking-tight">Settings</h2>
        <nav className="space-y-0.5">
          {CATEGORIES.map(({ id, label, icon: Icon }) => {
            const active = activeCategory === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => setActiveCategory(id)}
                className={`flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-xs transition-colors ${
                  active ? "font-semibold" : "font-medium hover:bg-[var(--bg-surface-hover)]/60"
                }`}
                style={{
                  backgroundColor: active ? "var(--accent-soft)" : "transparent",
                  color: active ? "var(--accent)" : "var(--text-primary)",
                }}
              >
                <Icon className="h-4 w-4 shrink-0" />
                <span className="truncate">{label}</span>
              </button>
            );
          })}
        </nav>
      </aside>

      {/* Right Detail Pane */}
      <div className="min-w-0 flex-1 overflow-y-auto px-8 py-7">
        <div className="mx-auto max-w-2xl space-y-6">
          {activeCategory === "library" && (
            <>
              <div>
                <h3 className="text-xl font-bold tracking-tight">Library</h3>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  Manage local music folders, automatic scanning, and online metadata lookup.
                </p>
              </div>

              <section
                className="space-y-4 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex items-center justify-between">
                  <h4 className="text-sm font-semibold">Music Folders</h4>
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

                {folders.filter((f) => f.source_kind === "local").length === 0 ? (
                  <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                    No local folders configured yet. Add a folder to index your local music.
                  </p>
                ) : (
                  <ul className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
                    {folders
                      .filter((f) => f.source_kind === "local")
                      .map((folder) => (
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
                    <div
                      className="flex justify-between text-[11px] tabular-nums"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      <span className="truncate">{scanProgress.current_file}</span>
                      <span className="ml-2 shrink-0">
                        {scanProgress.scanned} / {scanProgress.total}
                      </span>
                    </div>
                    <div
                      className="h-1.5 overflow-hidden rounded-full"
                      style={{ backgroundColor: "var(--bg-sidebar)" }}
                    >
                      <div
                        className="h-full transition-all"
                        style={{
                          width: `${
                            scanProgress.total > 0
                              ? (scanProgress.scanned / scanProgress.total) * 100
                              : 0
                          }%`,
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

                <div
                  className="flex items-center justify-between border-t pt-3 text-sm"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <span>Automatically rescan on app launch</span>
                  <ToggleSwitch
                    checked={autoRescanOnLaunch}
                    onChange={(v) => void setAutoRescan(v)}
                    ariaLabel="Automatically rescan on app launch"
                  />
                </div>

                <div
                  className="flex items-center justify-between gap-4 border-t pt-3 text-sm"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <span>Watch music folders automatically</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Detect added or changed audio files in the background without manual rescanning.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={autoWatchFolders}
                    onChange={(v) => void setDesktopSettings({ autoWatchFolders: v })}
                    ariaLabel="Watch music folders automatically"
                  />
                </div>

                <div
                  className="flex items-center justify-between gap-4 border-t pt-3 text-sm"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <span>Enable MusicBrainz metadata lookup</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Show online MusicBrainz & Cover Art Archive search inside the Metadata Editor.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={musicbrainzEnabled}
                    onChange={(v) => void setDesktopSettings({ musicbrainzEnabled: v })}
                    ariaLabel="Enable MusicBrainz metadata lookup"
                  />
                </div>

                {unparsableFiles.length > 0 && (
                  <div
                    className="space-y-2 border-t pt-3"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-1.5 text-xs font-semibold">
                        <AlertTriangle className="h-3.5 w-3.5 text-amber-500" />
                        <span>Unparsable Files ({unparsableFiles.length})</span>
                      </div>
                      <button
                        type="button"
                        onClick={() => void retryUnparsableFiles()}
                        className="rounded-md border px-2 py-1 text-[11px] font-medium hover:bg-[var(--bg-surface-hover)]"
                        style={{ borderColor: "var(--border-subtle)" }}
                      >
                        Retry Scan
                      </button>
                    </div>
                    <ul className="max-h-40 space-y-1.5 overflow-y-auto pr-1">
                      {unparsableFiles.map((f) => (
                        <li
                          key={f.id}
                          className="flex items-center justify-between gap-2 rounded-lg border px-2.5 py-1.5 text-[11px]"
                          style={{
                            backgroundColor: "var(--bg-canvas)",
                            borderColor: "var(--border-subtle)",
                          }}
                        >
                          <div className="min-w-0 flex-1">
                            <p className="truncate font-mono">{f.path}</p>
                            <p className="truncate text-[10px]" style={{ color: "var(--text-secondary)" }}>
                              {f.reason}
                            </p>
                          </div>
                          <div className="flex shrink-0 items-center gap-1">
                            <button
                              type="button"
                              onClick={() => void revealInExplorer(f.path)}
                              className="rounded p-1 opacity-65 hover:opacity-100"
                              title="Reveal in Explorer"
                            >
                              <FolderOpen className="h-3.5 w-3.5" />
                            </button>
                            <button
                              type="button"
                              onClick={() => void dismissUnparsableFile(f.id)}
                              className="rounded p-1 opacity-65 hover:opacity-100"
                              title="Dismiss"
                            >
                              <X className="h-3.5 w-3.5" />
                            </button>
                          </div>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </section>

              {isPluginEnabledInList(plugins, "google-drive") && <GdriveSettingsCard />}
            </>
          )}

          {activeCategory === "audio" && (
            <>
              <div>
                <h3 className="text-xl font-bold tracking-tight">Audio & Playback</h3>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  Configure output device, loudness normalization, crossfade, and playback feel.
                </p>
              </div>

              <section
                className="space-y-4 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex items-center justify-between">
                  <h4 className="text-sm font-semibold">Output & Loudness</h4>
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

                <div
                  className="flex items-center justify-between gap-4 border-t pt-3"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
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

                <div
                  className="flex items-center justify-between gap-4 border-t pt-3"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <span className="text-sm">Analyze Untagged Loudness (EBU R128)</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      {analyzingLoudness && loudnessProgress
                        ? `Analyzing ${loudnessProgress.analyzed}/${loudnessProgress.total}: ${loudnessProgress.current_title}`
                        : "Compute ReplayGain values for tracks without embedded loudness tags."}
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={analyzingLoudness}
                    onClick={() => void startLoudnessAnalysis()}
                    className="shrink-0 rounded-lg border px-3 py-1.5 text-xs font-medium disabled:opacity-50"
                    style={{
                      backgroundColor: "var(--bg-canvas)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    {analyzingLoudness ? "Analyzing..." : "Analyze Library"}
                  </button>
                </div>
              </section>

              <section
                className="space-y-4 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <h4 className="text-sm font-semibold">Playback Behavior</h4>

                <div className="flex items-center justify-between gap-4 text-sm">
                  <div>
                    <span>Exponential Volume Curve</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Applies perceptual cubic scaling (x³) for smoother low-volume control.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={exponentialVolume}
                    onChange={(v) => void setAudioPrefs({ exponential_volume: v })}
                    ariaLabel="Exponential Volume Curve"
                  />
                </div>

                <div
                  className="flex items-center justify-between gap-4 border-t pt-3"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <span className="text-sm">Crossfade</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      {crossfadeMs === 0
                        ? "Off (sample-accurate gapless)"
                        : `${(crossfadeMs / 1000).toFixed(1)}s equal-power blend`}
                    </p>
                  </div>
                  <div className="w-44">
                    <Slider
                      min={0}
                      max={12000}
                      step={500}
                      value={crossfadeMs}
                      ariaLabel="Crossfade duration"
                      onChange={(v) => void setAudioPrefs({ crossfade_ms: Math.round(v) })}
                    />
                  </div>
                </div>

                <div
                  className="flex items-center justify-between gap-4 border-t pt-3"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <span className="text-sm">Playback Speed</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Pitch-preserving WSOLA speed ({playbackSpeed.toFixed(2)}x).
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <div className="w-36">
                      <Slider
                        min={0.5}
                        max={2.0}
                        step={0.05}
                        value={playbackSpeed}
                        ariaLabel="Playback speed"
                        onChange={(v) => void setAudioPrefs({ playback_speed: Number(v.toFixed(2)) })}
                      />
                    </div>
                    {Math.abs(playbackSpeed - 1.0) > 0.01 && (
                      <button
                        type="button"
                        onClick={() => void setAudioPrefs({ playback_speed: 1.0 })}
                        className="rounded border px-2 py-1 text-[11px]"
                        style={{ borderColor: "var(--border-subtle)" }}
                      >
                        1.0x
                      </button>
                    )}
                  </div>
                </div>

                <div
                  className="flex items-center justify-between gap-4 border-t pt-3 text-sm"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <span>Smart Auto-Mix</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Automatically append shuffled library tracks when the queue reaches the end.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={autoMixEnabled}
                    onChange={(v) => void setAudioPrefs({ auto_mix_enabled: v })}
                    ariaLabel="Smart Auto-Mix"
                  />
                </div>
              </section>

            </>
          )}

          {activeCategory === "equalizer" && (
            <>
              <div>
                <h3 className="text-xl font-bold tracking-tight">Equalizer</h3>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  10-band parametric equalizer with per-device profiles and custom presets.
                </p>
              </div>

              <section
                className="rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <EqualizerPanel />
              </section>

            </>
          )}

          {activeCategory === "appearance" && (
            <>
              <div>
                <h3 className="text-xl font-bold tracking-tight">Appearance</h3>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  Customize theme mode, colour palette, grid density, and Now Playing ambience.
                </p>
              </div>

              <section
                className="space-y-4 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex items-center justify-between">
                  <div>
                    <span className="text-sm">Theme Mode</span>
                    {darkOnlyScheme && (
                      <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                        Dark-only scheme (forced by active skin)
                      </p>
                    )}
                  </div>
                  <div className={darkOnlyScheme ? "pointer-events-none opacity-50" : ""}>
                    <CustomSelect<ThemeMode>
                      value={darkOnlyScheme ? "dark" : mode}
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
                </div>

                <div
                  className="flex items-center justify-between border-t pt-3"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <span className="text-sm">Colour Palette</span>
                    {activeSkin && activeSkin.id !== "clean" && (
                      <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                        Controlled by active skin scheme
                      </p>
                    )}
                  </div>
                  <div
                    className={
                      activeSkin && activeSkin.id !== "clean"
                        ? "pointer-events-none opacity-50"
                        : ""
                    }
                  >
                    <CustomSelect<ThemePalette>
                      value={palette}
                      align="right"
                      ariaLabel="Colour palette"
                      className="w-48"
                      options={PALETTES.map((p) => ({ value: p.id, label: p.label }))}
                      onChange={(val) => setPalette(val)}
                    />
                  </div>
                </div>

                <div
                  className="flex items-center justify-between border-t pt-3"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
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

                <div
                  className="flex items-center justify-between gap-4 border-t pt-3 text-sm"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <span>Artwork Accent in Now Playing</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Subtly tints the expanded Now Playing view from the current album cover.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={artworkAccent}
                    onChange={(v) => setArtworkAccent(v)}
                    ariaLabel="Artwork Accent in Now Playing"
                  />
                </div>
              </section>

              <section
                className="space-y-4 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h4 className="text-sm font-semibold">Skinpacks</h4>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Switch layout &amp; visual skins or import a local .tdskin archive.
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => void inspectLocalSkin()}
                      className="rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors"
                      style={{
                        borderColor: "var(--border-subtle)",
                        backgroundColor: "var(--bg-canvas)",
                      }}
                    >
                      Import .tdskin...
                    </button>
                    <button
                      type="button"
                      onClick={() => void openSkinsFolder()}
                      className="flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors"
                      style={{
                        borderColor: "var(--border-subtle)",
                        backgroundColor: "var(--bg-canvas)",
                      }}
                    >
                      <FolderOpen className="h-3.5 w-3.5" />
                      Open Skins Folder
                    </button>
                  </div>
                </div>

                {skinError && (
                  <div
                    className="flex items-center justify-between rounded-lg border px-3 py-2 text-xs"
                    style={{
                      borderColor: "rgba(239, 68, 68, 0.4)",
                      backgroundColor: "rgba(239, 68, 68, 0.1)",
                      color: "#ef4444",
                    }}
                  >
                    <span>{skinError}</span>
                    <button type="button" onClick={clearSkinError} aria-label="Dismiss skin error">
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                )}

                {skinWarnings.length > 0 && (
                  <div
                    className="rounded-lg border px-3 py-2 text-xs"
                    style={{
                      borderColor: "rgba(245, 158, 11, 0.4)",
                      backgroundColor: "rgba(245, 158, 11, 0.1)",
                    }}
                  >
                    {skinWarnings.map((w, idx) => (
                      <p key={idx}>{w}</p>
                    ))}
                  </div>
                )}

                <div
                  className="flex items-center justify-between border-t pt-3"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <span className="text-sm">Active Skin</span>
                  <div className="flex items-center gap-2">
                    <CustomSelect<string>
                      value={activeSkinId}
                      align="right"
                      ariaLabel="Active Skin"
                      className="w-56"
                      options={(skins.length > 0
                        ? skins
                        : [{ id: "clean", name: "Clean", version: "1.0.0", builtin: true }]
                      ).map((s) => ({
                        value: s.id,
                        label: s.builtin ? `${s.name} (Built-in)` : `${s.name} v${s.version}`,
                      }))}
                      onChange={(val) => void setActiveSkin(val)}
                    />
                    {activeSkin && !activeSkin.builtin && (
                      <button
                        type="button"
                        onClick={() => void removeSkin(activeSkin.id)}
                        title="Uninstall skin"
                        aria-label="Uninstall active skin"
                        className="rounded-lg border p-2 text-red-400 transition-colors hover:bg-red-500/10"
                        style={{ borderColor: "var(--border-subtle)" }}
                      >
                        <Trash2 className="h-4 w-4" />
                      </button>
                    )}
                  </div>
                </div>

                {activeSkin && activeSkin.id !== "clean" && activeSkin.schemes.length > 0 && (
                  <div
                    className="flex items-center justify-between border-t pt-3"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <span className="text-sm">Skin Scheme</span>
                    <CustomSelect<string>
                      value={activeSchemeId}
                      align="right"
                      ariaLabel="Skin Scheme"
                      className="w-56"
                      options={activeSkin.schemes.map((sc) => ({
                        value: sc.id,
                        label: sc.name,
                      }))}
                      onChange={(val) => void setActiveSkin(activeSkin.id, val)}
                    />
                  </div>
                )}

                {activeSkin &&
                  activeSkin.parameters.map((param) => {
                    const currentVal = activeParams[param.id] ?? param.default;
                    return (
                      <div
                        key={param.id}
                        className="flex items-center justify-between border-t pt-3 text-sm"
                        style={{ borderColor: "var(--border-subtle)" }}
                      >
                        <span>{param.label}</span>
                        {param.type === "boolean" && (
                          <ToggleSwitch
                            checked={Boolean(currentVal)}
                            onChange={(v) => void setSkinParam(param.id, v)}
                            ariaLabel={param.label}
                          />
                        )}
                        {param.type === "select" && (
                          <CustomSelect<string>
                            value={String(currentVal)}
                            align="right"
                            ariaLabel={param.label}
                            className="w-48"
                            options={(param.options ?? []).map((opt) => ({
                              value: opt,
                              label: opt,
                            }))}
                            onChange={(v) => void setSkinParam(param.id, v)}
                          />
                        )}
                        {param.type === "range" && (
                          <div className="flex w-48 items-center gap-2">
                            <Slider
                              value={Number(currentVal)}
                              min={param.min ?? 0}
                              max={param.max ?? 100}
                              step={param.step ?? 1}
                              onChange={(v) => void setSkinParam(param.id, v)}
                              ariaLabel={param.label}
                            />
                            <span
                              className="w-10 text-right font-mono text-xs"
                              style={{ color: "var(--text-secondary)" }}
                            >
                              {Number(currentVal)}
                            </span>
                          </div>
                        )}
                      </div>
                    );
                  })}

                <div
                  className="flex items-center justify-between gap-4 border-t pt-3 text-sm"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <span>Developer Mode (Skin Hot-Reload)</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Automatically re-sanitizes and reloads folder skins when files change.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={developerMode}
                    onChange={(v) => void setDeveloperMode(v)}
                    ariaLabel="Developer Mode (Skin Hot-Reload)"
                  />
                </div>
              </section>

            </>
          )}

          {activeCategory === "plugins" && (
            <>
              <div>
                <h3 className="text-xl font-bold tracking-tight">Plugins</h3>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  Manage optional built-in plugins and their UI contributions. All optional plugins default OFF.
                </p>
              </div>

              <section
                className="space-y-4 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {plugins.map((plugin, idx) => (
                  <div
                    key={plugin.id}
                    className={`flex items-start justify-between gap-4 ${
                      idx > 0 ? "border-t pt-4" : ""
                    }`}
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <div className="space-y-1">
                      <div className="flex items-center gap-2">
                        <span className="text-sm font-semibold">{plugin.name}</span>
                        <span
                          className="rounded border px-1.5 py-0.5 text-[10px]"
                          style={{
                            borderColor: "var(--border-subtle)",
                            color: "var(--text-secondary)",
                          }}
                        >
                          v{plugin.version}
                        </span>
                      </div>
                      <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                        {plugin.description}
                      </p>
                      <p className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
                        Contributions:{" "}
                        {[
                          plugin.contributions.sidebar_items.length > 0 && "Sidebar",
                          plugin.contributions.views.length > 0 && "View",
                          plugin.contributions.now_playing_badges.length > 0 && "Player Badge",
                        ]
                          .filter(Boolean)
                          .join(", ") || "None"}
                      </p>
                    </div>
                    <ToggleSwitch
                      checked={plugin.enabled}
                      onChange={(v) => void setPluginEnabled(plugin.id, v)}
                      ariaLabel={`Enable ${plugin.name}`}
                    />
                  </div>
                ))}
              </section>

            </>
          )}

          {activeCategory === "network" && (
            <>
              <div>
                <h3 className="text-xl font-bold tracking-tight">Network &amp; Privacy</h3>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  All network calls run in Rust only. Control Offline Mode, per-plugin host allowlists, and inspect recent transfers.
                </p>
              </div>

              <section
                className="space-y-4 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex items-center justify-between gap-4">
                  <div>
                    <span className="text-sm font-semibold">Offline Mode</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Blocks all outbound requests (MusicBrainz, LRCLIB, Online Radio) and stops any active radio stream cleanly.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={networkSettings.offline_mode}
                    onChange={(v) => void setOfflineMode(v)}
                    ariaLabel="Offline Mode"
                  />
                </div>
              </section>

              <section
                className="space-y-3 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div>
                  <h4 className="text-sm font-semibold">Per-Plugin Host Allowlists</h4>
                  <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                    Comma-separated host patterns (supports <code>*</code> and <code>*.domain</code>).
                  </p>
                </div>
                {plugins.map((plugin) => {
                  const currentList =
                    networkSettings.plugin_allowlists[plugin.id] ??
                    plugin.default_allowed_hosts;
                  const draft =
                    allowlistDrafts[plugin.id] ?? currentList.join(", ");
                  return (
                    <div
                      key={plugin.id}
                      className="space-y-1.5 border-t pt-3 text-xs"
                      style={{ borderColor: "var(--border-subtle)" }}
                    >
                      <div className="font-medium">{plugin.name}</div>
                      <div className="flex items-center gap-2">
                        <input
                          type="text"
                          value={draft}
                          onChange={(e) =>
                            setAllowlistDrafts((prev) => ({
                              ...prev,
                              [plugin.id]: e.target.value,
                            }))
                          }
                          className="flex-1 rounded-lg border px-2.5 py-1.5 font-mono text-xs outline-none"
                          style={{
                            backgroundColor: "var(--bg-canvas)",
                            borderColor: "var(--border-subtle)",
                          }}
                        />
                        <button
                          type="button"
                          onClick={() => {
                            const hosts = draft
                              .split(",")
                              .map((s) => s.trim())
                              .filter(Boolean);
                            void setPluginAllowlist(plugin.id, hosts);
                          }}
                          className="rounded-lg px-3 py-1.5 font-semibold text-white"
                          style={{ backgroundColor: "var(--accent)" }}
                        >
                          Save
                        </button>
                      </div>
                    </div>
                  );
                })}
              </section>

              <section
                className="space-y-3 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex items-center justify-between gap-2">
                  <div>
                    <h4 className="text-sm font-semibold">Network Activity Log</h4>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Records host, purpose, and byte count only. Full URLs, query strings, and auth tokens are never stored.
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => void refreshNetworkLog()}
                      className="rounded-lg border px-2.5 py-1 text-xs"
                      style={{ borderColor: "var(--border-subtle)" }}
                    >
                      Refresh
                    </button>
                    <button
                      type="button"
                      onClick={() => void clearNetworkLog()}
                      className="rounded-lg border px-2.5 py-1 text-xs"
                      style={{ borderColor: "var(--border-subtle)" }}
                    >
                      Clear
                    </button>
                  </div>
                </div>

                {networkLog.length === 0 ? (
                  <p className="py-4 text-center text-xs" style={{ color: "var(--text-secondary)" }}>
                    No outbound network activity recorded in this session.
                  </p>
                ) : (
                  <div className="max-h-64 overflow-y-auto rounded-lg border text-xs" style={{ borderColor: "var(--border-subtle)" }}>
                    <table className="w-full border-collapse text-left">
                      <thead>
                        <tr className="border-b text-[11px]" style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}>
                          <th className="px-2.5 py-1.5">Time</th>
                          <th className="px-2.5 py-1.5">Host</th>
                          <th className="px-2.5 py-1.5">Purpose</th>
                          <th className="px-2.5 py-1.5 text-right">Bytes</th>
                          <th className="px-2.5 py-1.5 text-right">Status</th>
                        </tr>
                      </thead>
                      <tbody>
                        {networkLog.map((entry) => (
                          <tr
                            key={entry.id}
                            className="border-b last:border-b-0"
                            style={{ borderColor: "var(--border-subtle)" }}
                          >
                            <td className="px-2.5 py-1.5 tabular-nums" style={{ color: "var(--text-secondary)" }}>
                              {new Date(entry.timestamp * 1000).toLocaleTimeString()}
                            </td>
                            <td className="px-2.5 py-1.5 font-mono">{entry.host}</td>
                            <td className="px-2.5 py-1.5">{entry.purpose}</td>
                            <td className="px-2.5 py-1.5 text-right tabular-nums">
                              {entry.bytes.toLocaleString()} B
                            </td>
                            <td
                              className="px-2.5 py-1.5 text-right font-medium"
                              style={{ color: entry.blocked ? "#ef4444" : "var(--accent)" }}
                            >
                              {entry.blocked ? "Blocked" : "Allowed"}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </section>

            </>
          )}

          {activeCategory === "about" && (
            <>
              <div>
                <h3 className="text-xl font-bold tracking-tight">About & Shortcuts</h3>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  Application information, supported audio formats, and keyboard shortcuts.
                </p>
              </div>

              <section
                className="space-y-3 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex items-center justify-between">
                  <div>
                    <h4 className="text-sm font-semibold">tonedeaf</h4>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Local-first lossless music player
                    </p>
                  </div>
                  <span
                    className="rounded-full border px-2.5 py-0.5 text-[11px] font-medium tabular-nums"
                    style={{
                      backgroundColor: "var(--bg-canvas)",
                      borderColor: "var(--border-subtle)",
                      color: "var(--text-secondary)",
                    }}
                  >
                    v1.0.0
                  </span>
                </div>

                <div
                  className="border-t pt-3 text-xs"
                  style={{
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-secondary)",
                  }}
                >
                  <span className="font-medium" style={{ color: "var(--text-primary)" }}>
                    Supported Formats:{" "}
                  </span>
                  FLAC, MP3, M4A / AAC-LC, ALAC, WAV, Opus
                </div>
              </section>

              <section
                className="rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <h4 className="mb-3 text-sm font-semibold">Keyboard Shortcuts</h4>
                <div className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
                  {SHORTCUTS.map((s) => (
                    <div key={s.keys} className="flex items-center justify-between py-2 text-xs">
                      <span style={{ color: "var(--text-secondary)" }}>{s.action}</span>
                      <kbd
                        className="rounded border px-2 py-0.5 font-mono text-[11px]"
                        style={{
                          backgroundColor: "var(--bg-canvas)",
                          borderColor: "var(--border-subtle)",
                        }}
                      >
                        {s.keys}
                      </kbd>
                    </div>
                  ))}
                </div>
              </section>

            </>
          )}
        </div>
      </div>

      {pendingImport && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm">
          <div
            className="w-full max-w-md space-y-4 rounded-2xl border p-6 shadow-2xl"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-start gap-3">
              <AlertTriangle className="mt-0.5 h-5 w-5 shrink-0 text-amber-400" />
              <div>
                <h4 className="text-base font-bold">Install Local Skinpack?</h4>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  A local <code>.tdskin</code> SHA-256 hash only verifies file integrity, not
                  trust. Only install skins from authors you trust.
                </p>
              </div>
            </div>

            <div
              className="space-y-1.5 rounded-xl border p-3 text-xs"
              style={{
                backgroundColor: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <div className="flex justify-between">
                <span style={{ color: "var(--text-secondary)" }}>Name</span>
                <span className="font-medium">
                  {pendingImport.inspection.name} (v{pendingImport.inspection.version})
                </span>
              </div>
              <div className="flex justify-between">
                <span style={{ color: "var(--text-secondary)" }}>Author</span>
                <span>{pendingImport.inspection.author}</span>
              </div>
              <div className="flex justify-between">
                <span style={{ color: "var(--text-secondary)" }}>Base Layout</span>
                <span>{pendingImport.inspection.base_layout}</span>
              </div>
              <div className="flex justify-between">
                <span style={{ color: "var(--text-secondary)" }}>Assets</span>
                <span>{pendingImport.inspection.asset_count}</span>
              </div>
              <div className="pt-1">
                <span style={{ color: "var(--text-secondary)" }}>SHA-256</span>
                <p className="mt-0.5 break-all font-mono text-[10px] opacity-80">
                  {pendingImport.inspection.sha256}
                </p>
              </div>
            </div>

            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={cancelPendingImport}
                className="rounded-lg border px-4 py-1.5 text-xs font-medium"
                style={{ borderColor: "var(--border-subtle)" }}
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => void confirmImportPendingSkin()}
                className="rounded-lg px-4 py-1.5 text-xs font-semibold text-white"
                style={{ backgroundColor: "var(--accent)" }}
              >
                Install Skin
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
