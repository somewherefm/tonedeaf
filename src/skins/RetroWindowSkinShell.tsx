import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  BarChart3,
  ChevronLeft,
  ChevronRight,
  Clock,
  Cloud,
  Disc3,
  Heart,
  Home,
  ListMusic,
  Maximize2,
  Mic2,
  Minimize2,
  Minus,
  Music2,
  Pause,
  PictureInPicture2,
  Pin,
  PinOff,
  Play,
  Radio,
  Repeat,
  Repeat1,
  Search,
  Settings,
  Shuffle,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Sparkles,
  Square,
  Users,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { useNavigationStore } from "../core/navigationStore";
import { usePlayerStore } from "../core/playerStore";
import { getEnabledSidebarItems, usePluginStore } from "../core/pluginStore";
import { useRadioStore } from "../core/radioStore";
import { useSkinStore } from "../core/skinStore";
import type { LibrarySection } from "../core/types";
import { CoverArt } from "../ui/CoverArt";
import { EqualizerPopover } from "../ui/EqualizerPopover";
import { MainContent } from "../ui/MainContent";
import { NowPlayingView } from "../ui/NowPlayingView";
import { QueueDrawer } from "../ui/QueueDrawer";
import "./retro-window.css";

const SECTION_LABELS: Record<LibrarySection, string> = {
  home: "home",
  recent: "recently added",
  albums: "albums",
  artists: "artists",
  tracks: "songs",
  favourites: "favourites",
  playlists: "playlists",
  history: "history",
  stats: "statistics",
  radio: "online radio",
  gdrive: "google drive",
  settings: "settings",
};

const CORE_NAV_ITEMS: {
  id: LibrarySection;
  label: string;
  icon: typeof Home;
}[] = [
  { id: "home", label: "Home", icon: Home },
  { id: "recent", label: "Recently Added", icon: Sparkles },
  { id: "albums", label: "Albums", icon: Disc3 },
  { id: "artists", label: "Artists", icon: Users },
  { id: "tracks", label: "Songs", icon: Music2 },
  { id: "favourites", label: "Favourites", icon: Heart },
  { id: "playlists", label: "Playlists", icon: ListMusic },
  { id: "history", label: "History", icon: Clock },
  { id: "stats", label: "Statistics", icon: BarChart3 },
];

function PixelBowSvg() {
  return (
    <svg
      className="rw-bow-ornament"
      viewBox="0 0 26 11"
      aria-hidden="true"
      shapeRendering="crispEdges"
    >
      {/* Left & right pixel loops */}
      <path
        d="M2 1H8V2H10V3H11V7H10V8H8V9H2V8H1V2H2V1ZM18 1H24V2H25V8H24V9H18V8H16V7H15V3H16V2H18V1Z"
        fill="var(--rw-win-border)"
      />
      <path
        d="M2 2H8V3H10V7H8V8H2V2ZM18 2H24V8H18V7H16V3H18V2Z"
        fill="var(--rw-titlebar-to)"
      />
      <rect x="3" y="3" width="3" height="2" fill="var(--rw-win-highlight)" />
      <rect x="20" y="3" width="3" height="2" fill="var(--rw-win-highlight)" />
      {/* Ribbon tails */}
      <rect x="8" y="8" width="3" height="3" fill="var(--rw-win-border)" />
      <rect x="15" y="8" width="3" height="3" fill="var(--rw-win-border)" />
      <rect x="9" y="8" width="1" height="2" fill="var(--rw-titlebar-to)" />
      <rect x="16" y="8" width="1" height="2" fill="var(--rw-titlebar-to)" />
      {/* Center knot */}
      <rect x="10" y="2" width="6" height="6" fill="var(--rw-win-border)" />
      <rect x="11" y="3" width="4" height="4" fill="var(--accent)" />
      <rect x="11" y="3" width="2" height="1" fill="var(--rw-win-highlight)" opacity="0.85" />
    </svg>
  );
}

function PixelHeartSvg() {
  return (
    <svg
      className="rw-bottom-heart"
      viewBox="0 0 11 9"
      aria-hidden="true"
      shapeRendering="crispEdges"
    >
      <path
        d="M2 0H4V1H5V2H6V1H7V0H9V1H10V2H11V4H10V5H9V6H8V7H7V8H6V9H5V8H4V7H3V6H2V5H1V4H0V2H1V1H2V0Z"
        fill="var(--rw-win-border)"
      />
      <path
        d="M2 1H4V2H5V3H6V2H7V1H9V2H10V4H9V5H8V6H7V7H6V8H5V7H4V6H3V5H2V4H1V2H2V1Z"
        fill="var(--accent)"
      />
      <rect x="2" y="2" width="2" height="1" fill="var(--rw-win-highlight)" opacity="0.9" />
      <rect x="2" y="3" width="1" height="1" fill="var(--rw-win-highlight)" opacity="0.9" />
    </svg>
  );
}

function PixelStarSvg() {
  return (
    <svg width="16" height="16" viewBox="0 0 20 20" aria-hidden="true">
      <path
        d="M10 1.5L12.6 6.8L18.5 7.6L14.2 11.7L15.2 17.5L10 14.7L4.8 17.5L5.8 11.7L1.5 7.6L7.4 6.8L10 1.5Z"
        fill="var(--rw-star)"
        stroke="var(--rw-win-border)"
        strokeWidth="1.8"
        strokeLinejoin="round"
      />
    </svg>
  );
}

function RetroVolumeBar({
  value,
  onChange,
}: {
  value: number;
  onChange: (next: number) => void;
}) {
  const ref = useRef<HTMLDivElement | null>(null);
  const dragging = useRef(false);

  const volFromClientX = (clientX: number) => {
    const el = ref.current;
    if (!el) return 0;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return 0;
    return Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
  };

  return (
    <div
      ref={ref}
      role="slider"
      aria-label="Volume"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(value * 100)}
      tabIndex={0}
      onPointerDown={(e) => {
        dragging.current = true;
        e.currentTarget.setPointerCapture(e.pointerId);
        onChange(volFromClientX(e.clientX));
      }}
      onPointerMove={(e) => {
        if (!dragging.current) return;
        onChange(volFromClientX(e.clientX));
      }}
      onPointerUp={(e) => {
        if (!dragging.current) return;
        dragging.current = false;
        onChange(volFromClientX(e.clientX));
      }}
      onPointerCancel={() => {
        dragging.current = false;
      }}
      onKeyDown={(e) => {
        if (e.key === "ArrowRight" || e.key === "ArrowUp") {
          e.preventDefault();
          onChange(Math.min(1, value + 0.05));
        } else if (e.key === "ArrowLeft" || e.key === "ArrowDown") {
          e.preventDefault();
          onChange(Math.max(0, value - 0.05));
        }
      }}
      className="rw-vol-track shrink-0"
    >
      <div className="rw-vol-fill" style={{ width: `${Math.round(value * 100)}%` }} />
    </div>
  );
}

function RetroSeekBar({
  positionMs,
  durationMs,
  disabled,
  ornaments,
  onSeek,
}: {
  positionMs: number;
  durationMs: number;
  disabled: boolean;
  ornaments: boolean;
  onSeek: (ms: number) => void;
}) {
  const trackRef = useRef<HTMLDivElement | null>(null);
  const [draggingPct, setDraggingPct] = useState<number | null>(null);

  const livePct =
    durationMs > 0 ? Math.max(0, Math.min(100, (positionMs / durationMs) * 100)) : 0;
  const displayPct = draggingPct ?? livePct;

  const pctFromClientX = (clientX: number) => {
    const el = trackRef.current;
    if (!el) return 0;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return 0;
    return Math.max(0, Math.min(100, ((clientX - rect.left) / rect.width) * 100));
  };

  const handlePointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (disabled || durationMs <= 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setDraggingPct(pctFromClientX(e.clientX));
  };

  const handlePointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (draggingPct === null) return;
    setDraggingPct(pctFromClientX(e.clientX));
  };

  const handlePointerUp = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (draggingPct === null) return;
    const pct = pctFromClientX(e.clientX);
    setDraggingPct(null);
    onSeek(Math.round((pct / 100) * durationMs));
  };

  return (
    <div
      ref={trackRef}
      role="slider"
      aria-label="Seek position"
      aria-valuemin={0}
      aria-valuemax={durationMs}
      aria-valuenow={Math.round((displayPct / 100) * durationMs)}
      tabIndex={disabled ? -1 : 0}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={() => setDraggingPct(null)}
      onKeyDown={(e) => {
        if (disabled || durationMs <= 0) return;
        if (e.key === "ArrowRight") {
          e.preventDefault();
          onSeek(Math.min(durationMs, positionMs + 5000));
        } else if (e.key === "ArrowLeft") {
          e.preventDefault();
          onSeek(Math.max(0, positionMs - 5000));
        }
      }}
      className={`rw-seek-track flex-1 ${disabled ? "cursor-default opacity-50" : ""}`}
    >
      <div className="rw-seek-fill" style={{ width: `${displayPct}%` }} />
      {!disabled && (
        <div className="rw-seek-thumb" style={{ left: `${displayPct}%` }}>
          {ornaments ? (
            <PixelStarSvg />
          ) : (
            <span
              className="block h-3.5 w-3.5 rounded-sm border-2"
              style={{
                backgroundColor: "var(--rw-star)",
                borderColor: "var(--rw-win-border)",
              }}
            />
          )}
        </div>
      )}
    </div>
  );
}

export function RetroWindowDesktopShell() {
  const activeParams = useSkinStore((s) => s.activeParams);
  const ornaments = activeParams.ornaments !== false;
  const dotBackdrop = activeParams.dot_backdrop !== false;

  const activeSection = usePlayerStore((s) => s.activeSection);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const searchQuery = usePlayerStore((s) => s.searchQuery);
  const setSearchQuery = usePlayerStore((s) => s.setSearchQuery);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const cloudBuffering = usePlayerStore((s) => s.cloudBuffering);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const volume = usePlayerStore((s) => s.volume);
  const muted = usePlayerStore((s) => s.muted);
  const shuffleEnabled = usePlayerStore((s) => s.shuffleEnabled);
  const repeatMode = usePlayerStore((s) => s.repeatMode);
  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const toggleShuffle = usePlayerStore((s) => s.toggleShuffle);
  const cycleRepeat = usePlayerStore((s) => s.cycleRepeat);
  const seekMs = usePlayerStore((s) => s.seekMs);
  const setVolume = usePlayerStore((s) => s.setVolume);
  const toggleMute = usePlayerStore((s) => s.toggleMute);
  const toggleQueue = usePlayerStore((s) => s.toggleQueue);
  const openRightDrawer = usePlayerStore((s) => s.openRightDrawer);
  const toggleEq = usePlayerStore((s) => s.toggleEq);
  const toggleNowPlaying = usePlayerStore((s) => s.toggleNowPlaying);
  const toggleMiniPlayer = usePlayerStore((s) => s.toggleMiniPlayer);

  const playlists = useLibraryStore((s) => s.playlists);
  const selectedPlaylist = useLibraryStore((s) => s.selectedPlaylist);
  const openPlaylist = useLibraryStore((s) => s.openPlaylist);
  const closePlaylist = useLibraryStore((s) => s.closePlaylist);
  const closeAlbum = useLibraryStore((s) => s.closeAlbum);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);

  const plugins = usePluginStore((s) => s.plugins);
  const enabledPluginItems = getEnabledSidebarItems(plugins);

  const radioActive = useRadioStore((s) => s.active);
  const radioStreamState = useRadioStore((s) => s.streamState);
  const radioStation = useRadioStore((s) => s.station);
  const radioStreamTitle = useRadioStore((s) => s.streamTitle);
  const radioResumeSnapshot = useRadioStore((s) => s.resumeSnapshot);
  const stopRadio = useRadioStore((s) => s.stopRadio);
  const resumeLocalAfterRadio = useRadioStore((s) => s.resumeLocalAfterRadio);
  const dismissResumePrompt = useRadioStore((s) => s.dismissResumePrompt);

  const navIndex = useNavigationStore((s) => s.index);
  const navStackLen = useNavigationStore((s) => s.stack.length);
  const canGoBack = navIndex > 0;
  const canGoForward = navIndex < navStackLen - 1;
  const goBack = useNavigationStore((s) => s.goBack);
  const goForward = useNavigationStore((s) => s.goForward);

  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    const win = getCurrentWindow();
    void win.isMaximized().then((m) => {
      if (!cancelled) setIsMaximized(m);
    }).catch(() => {});
    void win
      .onResized(() => {
        void win.isMaximized().then((m) => {
          if (!cancelled) setIsMaximized(m);
        }).catch(() => {});
      })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const q = searchQuery.trim();
    const timer = window.setTimeout(() => {
      void useLibraryStore.getState().runSearch(q);
    }, q ? 120 : 0);
    return () => window.clearTimeout(timer);
  }, [searchQuery]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === "k" || e.key.toLowerCase() === "f")) {
        e.preventDefault();
        const el = document.querySelector<HTMLInputElement>('[data-global-search="true"]');
        el?.focus();
        el?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const navigate = (section: LibrarySection) => {
    setSearchQuery("");
    if (section === "albums" || section === "recent" || section === "gdrive") {
      closeAlbum();
    }
    if (section === "playlists") {
      closePlaylist();
    }
    setActiveSection(section);
  };

  const radioEnabled = enabledPluginItems.some((item) => item.id === "online-radio");
  const gdriveEnabled = enabledPluginItems.some((item) => item.id === "google-drive");
  const displayedSection: LibrarySection =
    (activeSection === "radio" && !radioEnabled) ||
    (activeSection === "gdrive" && !gdriveEnabled)
      ? "home"
      : activeSection;
  const titleLabel = SECTION_LABELS[displayedSection] ?? displayedSection;
  const effectivePlaying = radioActive
    ? radioStreamState === "playing" || radioStreamState === "connecting"
    : isPlaying;

  return (
    <div
      data-slot="shell"
      data-retro-dots={dotBackdrop ? "true" : "false"}
      className="rw-shell flex h-screen w-screen flex-col overflow-hidden"
    >
      {/* Top Retro OS Bar */}
      <header className="rw-topbar flex shrink-0 items-center justify-between gap-3 px-3">
        <div
          data-tauri-drag-region
          className="flex min-w-0 flex-1 items-center gap-2.5"
        >
          <span className="rw-pixel-font select-none text-xs font-bold tracking-wide">
            {ornaments ? "♥ " : ""}tonedeaf
          </span>

          <div className="ml-2 flex items-center gap-1">
            <button
              type="button"
              disabled={!canGoBack}
              onClick={() => void goBack()}
              aria-label="Back"
              className="rw-bar-btn h-6 w-6"
            >
              <ChevronLeft className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              disabled={!canGoForward}
              onClick={() => void goForward()}
              aria-label="Forward"
              className="rw-bar-btn h-6 w-6"
            >
              <ChevronRight className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="rw-search-box ml-2 flex h-7 w-full max-w-xs items-center gap-2 px-2.5">
            <Search
              className="h-3.5 w-3.5 shrink-0"
              style={{ color: "var(--rw-bar-muted)" }}
            />
            <input
              type="text"
              data-global-search="true"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search library..."
              className="w-full bg-transparent text-xs outline-none"
            />
            {searchQuery && (
              <button
                type="button"
                aria-label="Clear search"
                onClick={() => setSearchQuery("")}
                className="cursor-pointer opacity-75 hover:opacity-100"
              >
                <X className="h-3 w-3" />
              </button>
            )}
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            aria-label="Minimize"
            onClick={() => void getCurrentWindow().minimize()}
            className="rw-bar-btn h-6 w-6"
          >
            <Minus className="h-3 w-3" />
          </button>
          <button
            type="button"
            aria-label={isMaximized ? "Restore" : "Maximize"}
            onClick={() => void getCurrentWindow().toggleMaximize()}
            className="rw-bar-btn h-6 w-6"
          >
            <Square className="h-2.5 w-2.5" />
          </button>
          <button
            type="button"
            aria-label="Close"
            onClick={() => void getCurrentWindow().close()}
            className="rw-bar-btn h-6 w-6"
          >
            <X className="h-3 w-3" />
          </button>
        </div>
      </header>

      {/* Main Middle Area */}
      <div className="rw-desktop-stage flex min-h-0 flex-1 overflow-hidden">
        {/* Left Retro Dock */}
        <aside
          data-slot="sidebar"
          className="rw-sidebar flex w-52 shrink-0 flex-col justify-between overflow-y-auto px-2.5 py-3"
        >
          <div className="space-y-4">
            <nav className="space-y-0.5" aria-label="Primary navigation">
              {CORE_NAV_ITEMS.map(({ id, label, icon: Icon }) => (
                <button
                  key={id}
                  type="button"
                  data-active={activeSection === id && !searchQuery ? "true" : "false"}
                  onClick={() => navigate(id)}
                  className="rw-nav-item flex w-full cursor-pointer items-center gap-2.5 px-2.5 py-1.5 text-left text-xs"
                >
                  <Icon className="h-3.5 w-3.5 shrink-0" />
                  <span className="truncate">{label}</span>
                </button>
              ))}
            </nav>

            {enabledPluginItems.length > 0 && (
              <div className="space-y-0.5">
                <p
                  className="rw-pixel-font px-2.5 pb-1 text-[10px] uppercase tracking-wider"
                  style={{ color: "var(--rw-bar-muted)" }}
                >
                  Add-ons
                </p>
                {enabledPluginItems.map((item) => {
                  const Icon = item.icon === "cloud" ? Cloud : Radio;
                  const sectionId = item.section as LibrarySection;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      data-active={activeSection === sectionId && !searchQuery ? "true" : "false"}
                      onClick={() => navigate(sectionId)}
                      className="rw-nav-item flex w-full cursor-pointer items-center gap-2.5 px-2.5 py-1.5 text-left text-xs"
                    >
                      <Icon className="h-3.5 w-3.5 shrink-0" />
                      <span className="truncate">{item.label}</span>
                    </button>
                  );
                })}
              </div>
            )}

            {playlists.length > 0 && (
              <div className="space-y-0.5">
                <p
                  className="rw-pixel-font px-2.5 pb-1 text-[10px] uppercase tracking-wider"
                  style={{ color: "var(--rw-bar-muted)" }}
                >
                  Playlists
                </p>
                <div className="max-h-44 space-y-0.5 overflow-y-auto pr-0.5">
                  {playlists.map((pl) => {
                    const active =
                      activeSection === "playlists" &&
                      selectedPlaylist?.playlist.id === pl.id;
                    return (
                      <button
                        key={pl.id}
                        type="button"
                        data-active={active ? "true" : "false"}
                        onClick={() => {
                          setSearchQuery("");
                          setActiveSection("playlists");
                          void openPlaylist(pl.id);
                        }}
                        className="rw-nav-item flex w-full cursor-pointer items-center gap-2 px-2.5 py-1 text-left text-xs"
                      >
                        <ListMusic className="h-3 w-3 shrink-0 opacity-75" />
                        <span className="truncate">{pl.name}</span>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}
          </div>

          <div className="rw-sidebar-divider mt-3 pt-2">
            <button
              type="button"
              data-active={activeSection === "settings" ? "true" : "false"}
              onClick={() => navigate("settings")}
              className="rw-nav-item flex w-full cursor-pointer items-center gap-2.5 px-2.5 py-1.5 text-left text-xs"
            >
              <Settings className="h-3.5 w-3.5 shrink-0" />
              <span>Settings</span>
            </button>
          </div>
        </aside>

        {/* Center Retro Window */}
        <main
          data-slot="main-content"
          className="flex min-w-0 flex-1 overflow-hidden p-3.5 pt-5 pb-4"
        >
          <div className="rw-window">
            {ornaments && <PixelBowSvg />}
            <div className="rw-win-titlebar">
              <span className="rw-win-title truncate">
                {ornaments ? "♥ " : ""}
                {titleLabel}
                {searchQuery ? ` · "${searchQuery}"` : ""}
              </span>
              <div className="flex shrink-0 items-center gap-1.5">
                <button
                  type="button"
                  onClick={toggleQueue}
                  title="Playing Next Queue"
                  aria-label="Toggle Queue"
                  className="rw-win-btn"
                >
                  <ListMusic className="h-3 w-3" />
                </button>
                <button
                  type="button"
                  onClick={toggleNowPlaying}
                  title="Fullscreen Now Playing (Ctrl+L)"
                  aria-label="Open Fullscreen Now Playing"
                  className="rw-win-btn"
                >
                  <Maximize2 className="h-3 w-3" />
                </button>
              </div>
            </div>
            <div className="rw-window-body">
              <MainContent />
            </div>
            {ornaments && <PixelHeartSvg />}
          </div>
        </main>

        <QueueDrawer />
      </div>

      {/* Bottom Retro Player Bar */}
      <footer
        data-slot="player-bar"
        className="rw-player-bar flex shrink-0 items-center gap-3 pr-3"
      >
        <button
          type="button"
          aria-label="Toggle Favourite"
          data-liked={currentTrack?.is_favourite ? "true" : "false"}
          disabled={radioActive || !currentTrack}
          onClick={() => currentTrack && void toggleFavourite(currentTrack.id)}
          className="rw-heart-square disabled:cursor-not-allowed disabled:opacity-45"
        >
          <Heart
            className="h-5 w-5"
            fill={currentTrack?.is_favourite ? "currentColor" : "none"}
          />
        </button>

        {/* Left: Cover + Track Info */}
        <div className="flex w-[250px] min-w-0 shrink-0 items-center gap-2.5">
          {radioActive ? (
            <div
              className="flex h-12 w-12 shrink-0 items-center justify-center rounded-md border-2"
              style={{
                backgroundColor: "var(--rw-bar-elevated)",
                borderColor: "var(--rw-bar-border)",
              }}
            >
              <Radio className="h-5 w-5" style={{ color: "var(--rw-star)" }} />
            </div>
          ) : (
            <div
              className="h-12 w-12 shrink-0 overflow-hidden rounded-md border-2"
              style={{ borderColor: "var(--rw-bar-border)" }}
            >
              <CoverArt
                hash={currentTrack?.cover_hash ?? null}
                alt={currentTrack?.title ?? "No track"}
                className="h-full w-full object-cover"
              />
            </div>
          )}

          <div className="min-w-0 flex-1">
            {radioActive ? (
              <>
                <div className="flex items-center gap-1.5">
                  <span
                    className="rw-pixel-font rounded px-1 py-0.5 text-[9px] font-bold"
                    style={{
                      backgroundColor: "var(--accent)",
                      color: "var(--accent-foreground)",
                    }}
                  >
                    {radioStreamState === "connecting" || radioStreamState === "buffering"
                      ? "BUFFERING"
                      : "LIVE"}
                  </span>
                  <span className="truncate text-xs font-semibold">
                    {radioStation?.name ?? "Online Radio"}
                  </span>
                </div>
                <p
                  className="truncate text-[11px]"
                  style={{ color: "var(--rw-bar-muted)" }}
                >
                  {radioStreamTitle || radioStation?.country || "Live stream"}
                </p>
              </>
            ) : currentTrack ? (
              <>
                <button
                  type="button"
                  onClick={toggleNowPlaying}
                  className="block max-w-full cursor-pointer truncate text-left text-xs font-semibold hover:underline"
                  style={{ color: "var(--rw-bar-ink)" }}
                >
                  {currentTrack.title}
                </button>
                <p
                  className="truncate text-[11px]"
                  style={{ color: "var(--rw-bar-muted)" }}
                >
                  {cloudBuffering ? "Buffering..." : currentTrack.artist}
                </p>
              </>
            ) : (
              <p className="text-xs" style={{ color: "var(--rw-bar-muted)" }}>
                Nothing playing
              </p>
            )}
          </div>
        </div>

        {/* Center: Tactile Transport + Star Seek Bar */}
        <div className="flex min-w-0 flex-1 flex-col items-center gap-1.5">
          {radioResumeSnapshot && !radioActive && (
            <div className="flex items-center gap-1.5 text-[10px]">
              <span className="max-w-[200px] truncate" style={{ color: "var(--rw-bar-muted)" }}>
                Resume {radioResumeSnapshot.title} at{" "}
                {formatDurationMs(radioResumeSnapshot.position_ms)}?
              </span>
              <button
                type="button"
                onClick={() => void resumeLocalAfterRadio()}
                className="rw-bar-btn px-2 py-0.5 text-[10px] font-semibold"
              >
                Resume
              </button>
              <button
                type="button"
                onClick={() => void dismissResumePrompt()}
                className="rw-bar-btn px-2 py-0.5 text-[10px]"
              >
                Dismiss
              </button>
            </div>
          )}
          <div className="flex items-center gap-2">
              <button
                type="button"
                aria-label="Toggle Shuffle"
                disabled={radioActive}
                onClick={() => void toggleShuffle()}
                className="rw-bar-btn h-7 w-7"
                style={{
                  borderColor: shuffleEnabled ? "var(--rw-star)" : undefined,
                  color: shuffleEnabled ? "var(--rw-star)" : undefined,
                }}
              >
                <Shuffle className="h-3.5 w-3.5" />
              </button>

              <button
                type="button"
                aria-label="Previous Track"
                disabled={radioActive}
                onClick={() => void playPrev()}
                className="rw-pixel-btn"
              >
                <SkipBack className="h-4 w-4" />
              </button>

              <button
                type="button"
                aria-label={effectivePlaying ? "Pause" : "Play"}
                onClick={() => {
                  if (radioActive) {
                    void stopRadio();
                  } else {
                    void togglePlayPause();
                  }
                }}
                className="rw-pixel-btn rw-pixel-btn-main"
              >
                {effectivePlaying ? (
                  <Pause className="h-4 w-4" />
                ) : (
                  <Play className="h-4 w-4" />
                )}
              </button>

              <button
                type="button"
                aria-label="Next Track"
                disabled={radioActive}
                onClick={() => void playNext()}
                className="rw-pixel-btn"
              >
                <SkipForward className="h-4 w-4" />
              </button>

              <button
                type="button"
                aria-label="Cycle Repeat Mode"
                disabled={radioActive}
                onClick={() => void cycleRepeat()}
                className="rw-bar-btn h-7 w-7"
                style={{
                  borderColor: repeatMode !== "off" ? "var(--rw-star)" : undefined,
                  color: repeatMode !== "off" ? "var(--rw-star)" : undefined,
                }}
              >
                {repeatMode === "one" ? (
                  <Repeat1 className="h-3.5 w-3.5" />
                ) : (
                  <Repeat className="h-3.5 w-3.5" />
                )}
              </button>
            </div>

          <div className="flex w-full max-w-xl items-center gap-2">
            <span
              className="rw-pixel-font w-9 text-right text-[10px]"
              style={{ color: "var(--rw-bar-muted)" }}
            >
              {radioActive ? "LIVE" : formatDurationMs(positionMs)}
            </span>
            <RetroSeekBar
              positionMs={positionMs}
              durationMs={durationMs}
              disabled={radioActive || !currentTrack}
              ornaments={ornaments}
              onSeek={(ms) => void seekMs(ms)}
            />
            <span
              className="rw-pixel-font w-9 text-[10px]"
              style={{ color: "var(--rw-bar-muted)" }}
            >
              {radioActive ? "∞" : formatDurationMs(durationMs)}
            </span>
          </div>
        </div>

        {/* Right: Lyrics, Queue, EQ, Volume, Mini, Fullscreen */}
        <div className="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            aria-label="Lyrics"
            onClick={() => openRightDrawer("lyrics")}
            className="rw-bar-btn h-7 w-7"
          >
            <Mic2 className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label="Queue"
            onClick={toggleQueue}
            className="rw-bar-btn h-7 w-7"
          >
            <ListMusic className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label="Equalizer"
            onClick={toggleEq}
            className="rw-bar-btn h-7 w-7"
          >
            <SlidersHorizontal className="h-3.5 w-3.5" />
          </button>

          <button
            type="button"
            aria-label={muted ? "Unmute" : "Mute"}
            onClick={() => void toggleMute()}
            className="rw-bar-btn h-7 w-7"
          >
            {muted || volume === 0 ? (
              <VolumeX className="h-3.5 w-3.5" />
            ) : (
              <Volume2 className="h-3.5 w-3.5" />
            )}
          </button>
          <RetroVolumeBar
            value={muted ? 0 : volume}
            onChange={(next) => void setVolume(next)}
          />

          <button
            type="button"
            aria-label="Mini Player"
            onClick={toggleMiniPlayer}
            className="rw-bar-btn h-7 w-7"
          >
            <PictureInPicture2 className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label="Fullscreen Now Playing"
            onClick={toggleNowPlaying}
            className="rw-bar-btn h-7 w-7"
          >
            <Maximize2 className="h-3.5 w-3.5" />
          </button>
        </div>
      </footer>

      <NowPlayingView />
      <EqualizerPopover />
    </div>
  );
}

export function RetroWindowMiniPlayerShell() {
  const activeParams = useSkinStore((s) => s.activeParams);
  const ornaments = activeParams.ornaments !== false;

  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const miniAlwaysOnTop = usePlayerStore((s) => s.miniAlwaysOnTop);
  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const seekMs = usePlayerStore((s) => s.seekMs);
  const toggleMiniPlayer = usePlayerStore((s) => s.toggleMiniPlayer);
  const toggleMiniAlwaysOnTop = usePlayerStore((s) => s.toggleMiniAlwaysOnTop);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const radioActive = useRadioStore((s) => s.active);
  const radioStation = useRadioStore((s) => s.station);
  const radioStreamTitle = useRadioStore((s) => s.streamTitle);
  const stopRadio = useRadioStore((s) => s.stopRadio);

  return (
    <div
      data-slot="shell"
      className="rw-shell rw-mini-shell flex h-screen w-screen flex-col overflow-hidden p-2"
    >
      <div className="rw-window h-full justify-between">
        <div data-tauri-drag-region className="rw-win-titlebar">
          <span className="rw-win-title select-none">
            {ornaments ? "♥ " : ""}tonedeaf
          </span>
          <div className="flex items-center gap-1">
            <button
              type="button"
              aria-label={miniAlwaysOnTop ? "Unpin" : "Pin on top"}
              onClick={toggleMiniAlwaysOnTop}
              className="rw-win-btn"
            >
              {miniAlwaysOnTop ? (
                <PinOff className="h-3 w-3" />
              ) : (
                <Pin className="h-3 w-3" />
              )}
            </button>
            <button
              type="button"
              aria-label="Restore full window"
              onClick={toggleMiniPlayer}
              className="rw-win-btn"
            >
              <Minimize2 className="h-3 w-3" />
            </button>
            <button
              type="button"
              aria-label="Close"
              onClick={() => void getCurrentWindow().close()}
              className="rw-win-btn"
            >
              <X className="h-3 w-3" />
            </button>
          </div>
        </div>

        <div className="flex flex-1 flex-col justify-between gap-2.5 p-3">
          <div className="flex items-center gap-3">
            <div
              className="h-14 w-14 shrink-0 overflow-hidden rounded-md border-2"
              style={{ borderColor: "var(--rw-win-border)" }}
            >
              <CoverArt
                hash={currentTrack?.cover_hash ?? null}
                alt={currentTrack?.title ?? "No track"}
                className="h-full w-full object-cover"
              />
            </div>
            <div className="min-w-0 flex-1">
              <p
                className="rw-pixel-font truncate text-xs font-bold"
                style={{ color: "var(--text-primary)" }}
              >
                {radioActive
                  ? radioStation?.name ?? "Online Radio"
                  : currentTrack?.title ?? "Nothing playing"}
              </p>
              <p
                className="truncate text-[11px]"
                style={{ color: "var(--text-secondary)" }}
              >
                {radioActive
                  ? radioStreamTitle || "Live Stream"
                  : currentTrack?.artist ?? "—"}
              </p>
            </div>
            <button
              type="button"
              aria-label="Toggle Favourite"
              disabled={!currentTrack}
              onClick={() => currentTrack && void toggleFavourite(currentTrack.id)}
              className="rw-win-btn h-8 w-8 shrink-0"
              style={{
                color: currentTrack?.is_favourite ? "var(--accent)" : undefined,
              }}
            >
              <Heart
                className="h-4 w-4"
                fill={currentTrack?.is_favourite ? "currentColor" : "none"}
              />
            </button>
          </div>

          <div className="flex items-center justify-center gap-3">
            <button
              type="button"
              aria-label="Previous"
              disabled={radioActive}
              onClick={() => void playPrev()}
              className="rw-pixel-btn flex-1"
            >
              <SkipBack className="h-4 w-4" />
            </button>
            <button
              type="button"
              aria-label={radioActive ? "Stop Radio" : isPlaying ? "Pause" : "Play"}
              onClick={() => (radioActive ? void stopRadio() : void togglePlayPause())}
              className="rw-pixel-btn rw-pixel-btn-main flex-1"
            >
              {radioActive ? (
                <Square className="h-4 w-4" />
              ) : isPlaying ? (
                <Pause className="h-4 w-4" />
              ) : (
                <Play className="h-4 w-4" />
              )}
            </button>
            <button
              type="button"
              aria-label="Next"
              disabled={radioActive}
              onClick={() => void playNext()}
              className="rw-pixel-btn flex-1"
            >
              <SkipForward className="h-4 w-4" />
            </button>
          </div>

          <div className="flex items-center gap-2">
            <span
              className="rw-pixel-font text-[10px]"
              style={{ color: "var(--text-secondary)" }}
            >
              {formatDurationMs(positionMs)}
            </span>
            <RetroSeekBar
              positionMs={positionMs}
              durationMs={durationMs}
              disabled={!currentTrack}
              ornaments={ornaments}
              onSeek={(ms) => void seekMs(ms)}
            />
            <span
              className="rw-pixel-font text-[10px]"
              style={{ color: "var(--text-secondary)" }}
            >
              {formatDurationMs(durationMs)}
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
