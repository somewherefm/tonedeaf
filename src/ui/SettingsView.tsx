import {
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  Cloud,
  FolderOpen,
  FolderPlus,
  Info,
  Palette,
  Puzzle,
  RefreshCw,
  RotateCcw,
  SlidersHorizontal,
  Store,
  Trash2,
  Volume2,
  Wifi,
  X,
} from "lucide-react";
import { useState } from "react";
import { formatBytes } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { isPluginEnabledInList, usePluginStore } from "../core/pluginStore";
import { useSkinStore } from "../core/skinStore";
import { useThemeStore } from "../core/themeStore";
import type {
  GridDensity,
  PluginDescriptor,
  ReplayGainMode,
  ThemeMode,
  ThemePalette,
} from "../core/types";
import { CustomSelect, Slider } from "./CustomControls";
import { EqualizerPanel } from "./EqualizerPanel";
import { GdriveSettingsCard } from "./GdriveSettingsCard";
import { MarketplacePanel } from "./MarketplacePanel";

type SettingsCategory =
  | "library"
  | "audio"
  | "equalizer"
  | "appearance"
  | "plugins"
  | "marketplace"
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
  { id: "plugins", label: "Add-ons", icon: Puzzle },
  { id: "marketplace", label: "Marketplace", icon: Store },
  { id: "network", label: "Privacy & Offline", icon: Wifi },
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
      className="relative inline-flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full transition-colors focus-visible:outline-2 focus-visible:outline-[var(--accent)] focus-visible:outline-offset-2"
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

function formatAddonContributions(plugin: PluginDescriptor): string {
  const parts: string[] = [];
  if (plugin.contributions.sidebar_items.length > 0) {
    const labels = plugin.contributions.sidebar_items.map((item) => item.label);
    parts.push(`Adds ${labels.join(", ")} to the sidebar`);
  }
  if (plugin.contributions.now_playing_badges.length > 0) {
    parts.push("shows a badge in Now Playing");
  }
  if (parts.length === 0 && plugin.contributions.views.length > 0) {
    parts.push("adds a view");
  }
  if (parts.length === 0) {
    return "No sidebar or player additions";
  }
  const joined = parts.join(" and ");
  return joined.charAt(0).toUpperCase() + joined.slice(1);
}

export function SettingsView() {
  const [activeCategory, setActiveCategory] = useState<SettingsCategory>("library");
  const [showPlaybackAdvanced, setShowPlaybackAdvanced] = useState(false);
  const [showAppearanceAdvanced, setShowAppearanceAdvanced] = useState(false);
  const [showNetworkAdvanced, setShowNetworkAdvanced] = useState(false);
  const [showImportSecurityDetails, setShowImportSecurityDetails] = useState(false);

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
    appVersion,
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
    loading: pluginLoading,
    error: pluginError,
    clearError: clearPluginError,
    networkSettings,
    networkLog,
    setPluginEnabled,
    removePlugin,
    setOfflineMode,
    setPluginAllowlist,
    refreshNetworkLog,
    clearNetworkLog,
  } = usePluginStore();
  const [allowlistDrafts, setAllowlistDrafts] = useState<Record<string, string>>({});
  const [crossfadeDraft, setCrossfadeDraft] = useState<number | null>(null);
  const [speedDraft, setSpeedDraft] = useState<number | null>(null);

  const {
    setActiveSection,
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
    audiophileMode,
    exclusiveMode,
    setAudioPrefs,
  } = usePlayerStore();

  const handleResetPlaybackDefaults = () => {
    void setReplayGainMode("track");
    void setAudioPrefs({
      playback_speed: 1.0,
      crossfade_ms: 0,
      exponential_volume: false,
      auto_mix_enabled: false,
      audiophile_mode: false,
      exclusive_mode: false,
    });
  };

  const handleResetAppearanceDefaults = () => {
    setMode("system");
    setPalette("clean");
    setDensity("comfortable");
    setArtworkAccent(true);
    if (activeSkin && activeSkin.id !== "clean") {
      void setActiveSkin("clean");
    }
  };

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
                      className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium"
                      style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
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
                    <span>Look up missing song info online</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Search MusicBrainz and Cover Art Archive inside the Metadata Editor.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={musicbrainzEnabled}
                    onChange={(v) => void setDesktopSettings({ musicbrainzEnabled: v })}
                    ariaLabel="Look up missing song info online"
                  />
                </div>

                {unparsableFiles.length > 0 && (
                  <div
                    className="space-y-2 border-t pt-3"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-1.5 text-xs font-semibold">
                        <AlertTriangle
                          className="h-3.5 w-3.5"
                          style={{ color: "var(--status-warning)" }}
                        />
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

              {isPluginEnabledInList(plugins, "google-drive") ? (
                <GdriveSettingsCard />
              ) : (
                <section
                  className="flex flex-wrap items-center justify-between gap-3 rounded-xl border p-5"
                  style={{
                    backgroundColor: "var(--bg-surface)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <div className="flex items-start gap-2.5">
                    <Cloud className="mt-0.5 h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                    <div>
                      <h4 className="text-sm font-semibold">Google Drive</h4>
                      <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                        Turn on Google Drive in Add-ons to stream music from your personal cloud.
                      </p>
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => setActiveCategory("plugins")}
                    className="rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                    style={{
                      backgroundColor: "var(--bg-canvas)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    Open Add-ons
                  </button>
                </section>
              )}
            </>
          )}

          {activeCategory === "audio" && (
            <>
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h3 className="text-xl font-bold tracking-tight">Audio &amp; Playback</h3>
                  <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                    Choose your speakers, balance song volume, and adjust how songs transition.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={handleResetPlaybackDefaults}
                  className="inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    backgroundColor: "var(--bg-surface)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                  Reset to Defaults
                </button>
              </div>

              <section
                className="space-y-4 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="flex items-center justify-between">
                  <h4 className="text-sm font-semibold">Output &amp; Volume</h4>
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
                    <span className="text-sm">Volume Leveling</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Keeps songs at a consistent volume so quiet and loud tracks match better.
                    </p>
                  </div>
                  <CustomSelect<ReplayGainMode>
                    value={replayGainMode}
                    align="right"
                    ariaLabel="Volume leveling"
                    className="w-40"
                    options={[
                      { value: "off", label: "Off" },
                      { value: "track", label: "Per Song" },
                      { value: "album", label: "Per Album" },
                    ]}
                    onChange={(val) => void setReplayGainMode(val)}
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
                <h4 className="text-sm font-semibold">Playback Behavior</h4>

                <div className="flex items-center justify-between gap-4">
                  <div>
                    <span className="text-sm">Crossfade</span>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      {crossfadeMs === 0
                        ? "Off (seamless)"
                        : `${(crossfadeMs / 1000).toFixed(1)}s fade between songs`}
                    </p>
                  </div>
                  <div className="w-44">
                    <Slider
                      min={0}
                      max={12000}
                      step={500}
                      value={crossfadeDraft ?? crossfadeMs}
                      ariaLabel="Crossfade duration"
                      onChange={(v) => setCrossfadeDraft(Math.round(v))}
                      onChangeEnd={(v) => {
                        setCrossfadeDraft(null);
                        void setAudioPrefs({ crossfade_ms: Math.round(v) });
                      }}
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
                      Change speed without changing pitch ({(speedDraft ?? playbackSpeed).toFixed(2)}x).
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <div className="w-36">
                      <Slider
                        min={0.5}
                        max={2.0}
                        step={0.05}
                        value={speedDraft ?? playbackSpeed}
                        ariaLabel="Playback speed"
                        onChange={(v) => setSpeedDraft(Number(v.toFixed(2)))}
                        onChangeEnd={(v) => {
                          setSpeedDraft(null);
                          void setAudioPrefs({ playback_speed: Number(v.toFixed(2)) });
                        }}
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
                      Keep playing random songs from your library when the queue ends.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={autoMixEnabled}
                    onChange={(v) => void setAudioPrefs({ auto_mix_enabled: v })}
                    ariaLabel="Smart Auto-Mix"
                  />
                </div>
              </section>

              <section
                className="rounded-xl border"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <button
                  type="button"
                  onClick={() => setShowPlaybackAdvanced((v) => !v)}
                  className="flex w-full items-center justify-between px-5 py-3.5 text-left text-sm font-semibold"
                >
                  <span>Advanced</span>
                  {showPlaybackAdvanced ? (
                    <ChevronDown className="h-4 w-4 opacity-70" />
                  ) : (
                    <ChevronRight className="h-4 w-4 opacity-70" />
                  )}
                </button>
                {showPlaybackAdvanced && (
                  <div
                    className="space-y-4 border-t px-5 py-4"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <div className="flex items-center justify-between gap-4">
                      <div>
                        <span className="text-sm">Scan songs for volume leveling</span>
                        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                          {analyzingLoudness && loudnessProgress
                            ? `Scanning ${loudnessProgress.analyzed}/${loudnessProgress.total}: ${loudnessProgress.current_title}`
                            : "Measure songs that don't have saved volume info yet."}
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
                        {analyzingLoudness ? "Scanning..." : "Scan Library"}
                      </button>
                    </div>

                    <div
                      className="flex items-center justify-between gap-4 border-t pt-3 text-sm"
                      style={{ borderColor: "var(--border-subtle)" }}
                    >
                      <div>
                        <span>Smoother low-volume slider</span>
                        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                          Gives you finer control when listening quietly.
                        </p>
                      </div>
                      <ToggleSwitch
                        checked={exponentialVolume}
                        onChange={(v) => void setAudioPrefs({ exponential_volume: v })}
                        ariaLabel="Smoother low-volume slider"
                      />
                    </div>

                    <div
                      className="flex items-center justify-between gap-4 border-t pt-3 text-sm"
                      style={{ borderColor: "var(--border-subtle)" }}
                    >
                      <div>
                        <span>Audiophile Mode</span>
                        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                          Unlocks Signal Path details, Parametric EQ, Preamp, and AutoEq IEM preset
                          import.
                        </p>
                      </div>
                      <ToggleSwitch
                        checked={audiophileMode}
                        onChange={(v) =>
                          void setAudioPrefs(
                            v
                              ? { audiophile_mode: true }
                              : { audiophile_mode: false, exclusive_mode: false },
                          )
                        }
                        ariaLabel="Audiophile Mode"
                      />
                    </div>

                    {audiophileMode && (
                      <div
                        className="flex items-center justify-between gap-4 border-t pt-3 text-sm"
                        style={{ borderColor: "var(--border-subtle)" }}
                      >
                        <div>
                          <span>WASAPI Exclusive Mode (Bit-Perfect)</span>
                          <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                            Bypasses the Windows mixer and matches your DAC&apos;s sample rate to
                            each track. Other apps will be muted while playing.
                          </p>
                        </div>
                        <ToggleSwitch
                          checked={exclusiveMode}
                          onChange={(v) => void setAudioPrefs({ exclusive_mode: v })}
                          ariaLabel="WASAPI Exclusive Mode"
                        />
                      </div>
                    )}
                  </div>
                )}
              </section>
            </>
          )}

          {activeCategory === "equalizer" && (
            <>
              <div>
                <h3 className="text-xl font-bold tracking-tight">Equalizer</h3>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  {audiophileMode
                    ? "10-band graphic EQ, up to 32-band parametric EQ, AutoEq import, preamp, and live signal path per output device."
                    : "10-band equalizer. Fine-tune bass, mids, and treble for each speaker or headphone."}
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
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h3 className="text-xl font-bold tracking-tight">Appearance</h3>
                  <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                    Customize theme mode, colour palette, grid density, and Now Playing ambience.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={handleResetAppearanceDefaults}
                  className="inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    backgroundColor: "var(--bg-surface)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                  Reset to Defaults
                </button>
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
                  <CustomSelect<ThemeMode>
                    value={darkOnlyScheme ? "dark" : mode}
                    disabled={darkOnlyScheme}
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
                  <CustomSelect<ThemePalette>
                    value={palette}
                    disabled={Boolean(activeSkin && activeSkin.id !== "clean")}
                    align="right"
                    ariaLabel="Colour palette"
                    className="w-48"
                    options={PALETTES.map((p) => ({ value: p.id, label: p.label }))}
                    onChange={(val) => setPalette(val)}
                  />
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
                      Install Skin File…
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
                      borderColor: "color-mix(in srgb, var(--status-error) 45%, transparent)",
                      backgroundColor: "color-mix(in srgb, var(--status-error) 12%, transparent)",
                      color: "var(--status-error)",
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
                      borderColor: "color-mix(in srgb, var(--status-warning) 45%, transparent)",
                      backgroundColor: "color-mix(in srgb, var(--status-warning) 12%, transparent)",
                      color: "var(--status-warning)",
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
                        className="rounded-lg border p-2 transition-colors hover:bg-[var(--bg-surface-hover)]"
                        style={{
                          borderColor: "var(--border-subtle)",
                          color: "var(--status-error)",
                        }}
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

              </section>

              <section
                className="rounded-xl border"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <button
                  type="button"
                  onClick={() => setShowAppearanceAdvanced((v) => !v)}
                  className="flex w-full items-center justify-between px-5 py-3.5 text-left text-sm font-semibold"
                >
                  <span>Advanced</span>
                  {showAppearanceAdvanced ? (
                    <ChevronDown className="h-4 w-4 opacity-70" />
                  ) : (
                    <ChevronRight className="h-4 w-4 opacity-70" />
                  )}
                </button>
                {showAppearanceAdvanced && (
                  <div
                    className="flex items-center justify-between gap-4 border-t px-5 py-4 text-sm"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <div>
                      <span>Developer Mode (Skin Hot-Reload)</span>
                      <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                        Automatically reload skin files when you edit them in the skins folder.
                      </p>
                    </div>
                    <ToggleSwitch
                      checked={developerMode}
                      onChange={(v) => void setDeveloperMode(v)}
                      ariaLabel="Developer Mode (Skin Hot-Reload)"
                    />
                  </div>
                )}
              </section>

            </>
          )}

          {activeCategory === "plugins" && (
            <>
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h3 className="text-xl font-bold tracking-tight">Add-ons</h3>
                  <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                    Toggle built-in integrations or manage plugins you have installed from the
                    Marketplace.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => setActiveCategory("marketplace")}
                  className="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    backgroundColor: "var(--bg-surface)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <Store className="h-3.5 w-3.5" />
                  Browse Marketplace
                </button>
              </div>

              <section
                className="space-y-4 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <h4 className="text-xs font-semibold uppercase tracking-wider" style={{ color: "var(--text-secondary)" }}>
                  Built-in Integrations
                </h4>
                {plugins
                  .filter((p) => p.builtin)
                  .map((plugin, idx) => (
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
                          {formatAddonContributions(plugin)}
                        </p>
                        {plugin.id === "google-drive" && plugin.enabled && (
                          <div className="flex flex-wrap items-center gap-2 pt-1.5">
                            <button
                              type="button"
                              onClick={() => setActiveSection("gdrive")}
                              className="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-[11px] font-semibold"
                              style={{
                                backgroundColor: "var(--accent)",
                                color: "var(--accent-foreground)",
                              }}
                            >
                              <Cloud className="h-3 w-3" />
                              Open Google Drive
                            </button>
                            <button
                              type="button"
                              onClick={() => setActiveCategory("library")}
                              className="rounded-lg border px-2.5 py-1 text-[11px] font-medium hover:bg-[var(--bg-surface-hover)]"
                              style={{
                                backgroundColor: "var(--bg-canvas)",
                                borderColor: "var(--border-subtle)",
                              }}
                            >
                              Account &amp; Storage
                            </button>
                          </div>
                        )}
                      </div>
                      <ToggleSwitch
                        checked={plugin.enabled}
                        onChange={(v) => void setPluginEnabled(plugin.id, v)}
                        ariaLabel={`Enable ${plugin.name}`}
                      />
                    </div>
                  ))}
              </section>

              <section
                className="space-y-4 rounded-xl border p-5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <h4 className="text-xs font-semibold uppercase tracking-wider" style={{ color: "var(--text-secondary)" }}>
                  Installed Plugins
                </h4>
                {pluginError && (
                  <div
                    className="flex items-start justify-between gap-2 rounded-lg border p-2.5 text-xs"
                    style={{
                      backgroundColor: "color-mix(in srgb, var(--status-error) 10%, transparent)",
                      borderColor: "color-mix(in srgb, var(--status-error) 40%, transparent)",
                      color: "var(--text-primary)",
                    }}
                  >
                    <span>{pluginError}</span>
                    <button
                      type="button"
                      onClick={clearPluginError}
                      aria-label="Dismiss plugin error"
                      className="cursor-pointer rounded p-0.5 hover:bg-[var(--bg-surface-hover)]"
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                )}
                {plugins.filter((p) => !p.builtin).length === 0 ? (
                  <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                    No optional plugins installed yet. Install Online Radio, CD Shelf &amp;
                    Visualizer, or other add-ons from the Marketplace.
                  </p>
                ) : (
                  plugins
                    .filter((p) => !p.builtin)
                    .map((plugin, idx) => (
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
                            {formatAddonContributions(plugin)}
                          </p>
                        </div>
                        <div className="flex shrink-0 items-center gap-3">
                          <ToggleSwitch
                            checked={plugin.enabled}
                            onChange={(v) => void setPluginEnabled(plugin.id, v)}
                            ariaLabel={`Enable ${plugin.name}`}
                          />
                          <button
                            type="button"
                            disabled={pluginLoading}
                            onClick={() => void removePlugin(plugin.id)}
                            className="shrink-0 cursor-pointer rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:cursor-not-allowed disabled:opacity-50"
                            style={{
                              borderColor: "var(--border-subtle)",
                              color: "var(--status-error)",
                            }}
                          >
                            Uninstall
                          </button>
                        </div>
                      </div>
                    ))
                )}
              </section>
            </>
          )}

          {activeCategory === "marketplace" && <MarketplacePanel />}

          {activeCategory === "network" && (
            <>
              <div>
                <h3 className="text-xl font-bold tracking-tight">Privacy &amp; Offline</h3>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  Control Offline Mode, allowed websites, and recent network activity.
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
                      Blocks all network features including Online Radio, Google Drive
                      streaming, Marketplace, lyrics lookup, and song info lookup, and stops
                      any active radio stream cleanly.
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
                className="rounded-xl border"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <button
                  type="button"
                  onClick={() => setShowNetworkAdvanced((v) => !v)}
                  className="flex w-full items-center justify-between px-5 py-3.5 text-left text-sm font-semibold"
                >
                  <span>Advanced</span>
                  {showNetworkAdvanced ? (
                    <ChevronDown className="h-4 w-4 opacity-70" />
                  ) : (
                    <ChevronRight className="h-4 w-4 opacity-70" />
                  )}
                </button>
                {showNetworkAdvanced && (
                  <div
                    className="space-y-6 border-t px-5 py-4"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <div className="space-y-3">
                      <div>
                        <h4 className="text-sm font-semibold">Per-Add-on Host Allowlists</h4>
                        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                          Comma-separated host patterns (supports <code>*</code> and{" "}
                          <code>*.domain</code>).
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
                                className="rounded-lg px-3 py-1.5 font-semibold"
                                style={{
                                  backgroundColor: "var(--accent)",
                                  color: "var(--accent-foreground)",
                                }}
                              >
                                Save
                              </button>
                            </div>
                          </div>
                        );
                      })}
                    </div>

                    <div
                      className="space-y-3 border-t pt-4"
                      style={{ borderColor: "var(--border-subtle)" }}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div>
                          <h4 className="text-sm font-semibold">Network Activity Log</h4>
                          <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                            Records host, purpose, and transfer size only. Full URLs, query
                            strings, and auth tokens are never stored.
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
                        <p
                          className="py-4 text-center text-xs"
                          style={{ color: "var(--text-secondary)" }}
                        >
                          No outbound network activity recorded in this session.
                        </p>
                      ) : (
                        <div
                          className="max-h-64 overflow-y-auto rounded-lg border text-xs"
                          style={{ borderColor: "var(--border-subtle)" }}
                        >
                          <table className="w-full border-collapse text-left">
                            <thead>
                              <tr
                                className="border-b text-[11px]"
                                style={{
                                  borderColor: "var(--border-subtle)",
                                  color: "var(--text-secondary)",
                                }}
                              >
                                <th className="px-2.5 py-1.5">Time</th>
                                <th className="px-2.5 py-1.5">Host</th>
                                <th className="px-2.5 py-1.5">Purpose</th>
                                <th className="px-2.5 py-1.5 text-right">Size</th>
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
                                  <td
                                    className="px-2.5 py-1.5 tabular-nums"
                                    style={{ color: "var(--text-secondary)" }}
                                  >
                                    {new Date(entry.timestamp * 1000).toLocaleTimeString()}
                                  </td>
                                  <td className="px-2.5 py-1.5 font-mono">{entry.host}</td>
                                  <td className="px-2.5 py-1.5">{entry.purpose}</td>
                                  <td className="px-2.5 py-1.5 text-right tabular-nums">
                                    {formatBytes(entry.bytes, { decimals: true })}
                                  </td>
                                  <td
                                    className="px-2.5 py-1.5 text-right font-medium"
                                    style={{
                                      color: entry.blocked
                                        ? "var(--status-error)"
                                        : "var(--status-success)",
                                    }}
                                  >
                                    {entry.blocked ? "Blocked" : "Allowed"}
                                  </td>
                                </tr>
                              ))}
                            </tbody>
                          </table>
                        </div>
                      )}
                    </div>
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
                  {appVersion && (
                    <span
                      className="rounded-full border px-2.5 py-0.5 text-[11px] font-medium tabular-nums"
                      style={{
                        backgroundColor: "var(--bg-canvas)",
                        borderColor: "var(--border-subtle)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      v{appVersion}
                    </span>
                  )}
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
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
          onClick={() => {
            setShowImportSecurityDetails(false);
            cancelPendingImport();
          }}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              setShowImportSecurityDetails(false);
              cancelPendingImport();
            }
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-md space-y-4 rounded-2xl border p-6 shadow-2xl"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-start gap-3">
              <AlertTriangle
                className="mt-0.5 h-5 w-5 shrink-0"
                style={{ color: "var(--status-warning)" }}
              />
              <div>
                <h4 className="text-base font-bold">Install Skin File?</h4>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  Only install skin files from authors you trust. Checking the file fingerprint only
                  confirms it was not changed, not that it is safe.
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
                <span style={{ color: "var(--text-secondary)" }}>Assets</span>
                <span>{pendingImport.inspection.asset_count}</span>
              </div>

              <div className="border-t pt-2" style={{ borderColor: "var(--border-subtle)" }}>
                <button
                  type="button"
                  onClick={() => setShowImportSecurityDetails((v) => !v)}
                  className="flex w-full items-center justify-between text-left text-[11px] font-medium"
                  style={{ color: "var(--text-secondary)" }}
                >
                  <span>Security details</span>
                  {showImportSecurityDetails ? (
                    <ChevronDown className="h-3.5 w-3.5 opacity-70" />
                  ) : (
                    <ChevronRight className="h-3.5 w-3.5 opacity-70" />
                  )}
                </button>
                {showImportSecurityDetails && (
                  <div className="mt-2 space-y-1.5">
                    <div className="flex justify-between">
                      <span style={{ color: "var(--text-secondary)" }}>Base Layout</span>
                      <span>{pendingImport.inspection.base_layout}</span>
                    </div>
                    <div>
                      <span style={{ color: "var(--text-secondary)" }}>SHA-256</span>
                      <p className="mt-0.5 break-all font-mono text-[10px] opacity-80">
                        {pendingImport.inspection.sha256}
                      </p>
                    </div>
                  </div>
                )}
              </div>
            </div>

            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => {
                  setShowImportSecurityDetails(false);
                  cancelPendingImport();
                }}
                className="rounded-lg border px-4 py-1.5 text-xs font-medium"
                style={{ borderColor: "var(--border-subtle)" }}
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => {
                  setShowImportSecurityDetails(false);
                  void confirmImportPendingSkin();
                }}
                className="rounded-lg px-4 py-1.5 text-xs font-semibold"
                style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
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
