import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useMemo, useRef, useState } from "react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { useNavigationStore } from "../core/navigationStore";
import { usePlayerStore } from "../core/playerStore";
import { getEnabledSidebarItems, isPluginEnabledInList, usePluginStore } from "../core/pluginStore";
import { useRadioStore } from "../core/radioStore";
import { useSkinStore } from "../core/skinStore";
import type { LibrarySection, LyricsResult } from "../core/types";
import { CoverArt } from "../ui/CoverArt";
import { EqualizerPopover } from "../ui/EqualizerPopover";
import { MainContent } from "../ui/MainContent";
import { QueueDrawer } from "../ui/QueueDrawer";
import { AsciiCoverArt } from "./AsciiCoverArt";
import "./tui.css";

const NAV_ITEMS: { id: LibrarySection; label: string; keyHint: string }[] = [
  { id: "home", label: "Home", keyHint: "1" },
  { id: "recent", label: "Recently Added", keyHint: " " },
  { id: "albums", label: "Albums", keyHint: "2" },
  { id: "artists", label: "Artists", keyHint: "3" },
  { id: "tracks", label: "Songs", keyHint: "4" },
  { id: "favourites", label: "Favourites", keyHint: "5" },
  { id: "playlists", label: "Playlists", keyHint: "6" },
  { id: "history", label: "History", keyHint: " " },
  { id: "stats", label: "Statistics", keyHint: " " },
  { id: "settings", label: "Settings", keyHint: "," },
];

export function handleTuiKeyDown(e: KeyboardEvent): boolean {
  if (e.ctrlKey || e.metaKey || e.altKey) {
    return false;
  }

  const key = e.key;
  const player = usePlayerStore.getState();
  const lib = useLibraryStore.getState();

  const jumpTo = (section: LibrarySection) => {
    player.setSearchQuery("");
    if (section === "albums" || section === "recent" || section === "gdrive") lib.closeAlbum();
    if (section === "playlists") lib.closePlaylist();
    player.setActiveSection(section);
  };

  if (key === "/") {
    e.preventDefault();
    const input = document.querySelector<HTMLInputElement>("[data-tui-search='true']");
    input?.focus();
    input?.select();
    return true;
  }

  if (key === "1") {
    e.preventDefault();
    jumpTo("home");
    return true;
  }
  if (key === "2") {
    e.preventDefault();
    jumpTo("albums");
    return true;
  }
  if (key === "3") {
    e.preventDefault();
    jumpTo("artists");
    return true;
  }
  if (key === "4") {
    e.preventDefault();
    jumpTo("tracks");
    return true;
  }
  if (key === "5") {
    e.preventDefault();
    jumpTo("favourites");
    return true;
  }
  if (key === "6") {
    e.preventDefault();
    jumpTo("playlists");
    return true;
  }
  if (key === "7" && isPluginEnabledInList(usePluginStore.getState().plugins, "online-radio")) {
    e.preventDefault();
    jumpTo("radio");
    return true;
  }
  if (key === "8" && isPluginEnabledInList(usePluginStore.getState().plugins, "google-drive")) {
    e.preventDefault();
    jumpTo("gdrive");
    return true;
  }
  if (key === ",") {
    e.preventDefault();
    jumpTo("settings");
    return true;
  }
  if (key === "q" || key === "Q") {
    e.preventDefault();
    player.toggleQueue();
    return true;
  }
  if (key === "?") {
    e.preventDefault();
    window.dispatchEvent(new CustomEvent("tonedeaf:tui-help"));
    return true;
  }
  if (key === "j" || key === "k") {
    e.preventDefault();
    const delta = key === "j" ? 1 : -1;
    const navEv = new CustomEvent("tonedeaf:tui-nav", {
      detail: { delta },
      cancelable: true,
    });
    const notCancelled = window.dispatchEvent(navEv);
    if (notCancelled) {
      const container = document.querySelector<HTMLElement>(
        "[data-slot='main-content'] .overflow-y-auto, [data-slot='main-content']",
      );
      container?.scrollBy({ top: delta * 64, behavior: "auto" });
    }
    return true;
  }
  if (key === "Enter") {
    const actEv = new CustomEvent("tonedeaf:tui-activate", { cancelable: true });
    const notCancelled = window.dispatchEvent(actEv);
    if (!notCancelled) {
      e.preventDefault();
      return true;
    }
  }

  return false;
}

function TuiTitleBar({ onToggleHelp }: { onToggleHelp: () => void }) {
  const activeSchemeId = useSkinStore((s) => s.activeSchemeId);
  const scanning = useLibraryStore((s) => s.scanning);
  const scanProgress = useLibraryStore((s) => s.scanProgress);
  const toggleMiniPlayer = usePlayerStore((s) => s.toggleMiniPlayer);
  const toggleEq = usePlayerStore((s) => s.toggleEq);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const setSearchQuery = usePlayerStore((s) => s.setSearchQuery);

  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const win = getCurrentWindow();
    let active = true;
    void win.isMaximized().then((m) => {
      if (active) setMaximized(m);
    });
    const unlistenPromise = win.onResized(async () => {
      const m = await win.isMaximized();
      if (active) setMaximized(m);
    });
    return () => {
      active = false;
      void unlistenPromise.then((u) => u());
    };
  }, []);

  const win = getCurrentWindow();

  return (
    <header
      data-slot="titlebar"
      data-tauri-drag-region
      onDoubleClick={() => void win.toggleMaximize()}
      className="flex h-8 shrink-0 items-center justify-between border-b px-3 text-xs select-none"
      style={{
        backgroundColor: "var(--bg-canvas)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="flex items-center gap-3" data-tauri-drag-region>
        <span className="font-bold" style={{ color: "var(--accent)" }}>
          [tonedeaf :: tui]
        </span>
        <span style={{ color: "var(--text-secondary)" }}>
          [{activeSchemeId}]
        </span>
        {scanning && scanProgress && (
          <span style={{ color: "var(--accent)" }}>
            [scan {scanProgress.scanned}/{scanProgress.total}]
          </span>
        )}
        <span className="hidden xl:inline text-[11px]" style={{ color: "var(--text-secondary)" }}>
          [1-6] nav  [/] search  [j/k] move  [q] queue  [?] help
        </span>
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={onToggleHelp}
          className="px-1.5 py-0.5 hover:text-[var(--accent)]"
          style={{ color: "var(--text-secondary)" }}
          title="Keyboard shortcuts (?)"
        >
          [?]
        </button>
        <button
          type="button"
          onClick={toggleEq}
          className="px-1.5 py-0.5 hover:text-[var(--accent)]"
          style={{ color: "var(--text-secondary)" }}
          title="Equalizer"
        >
          [eq]
        </button>
        <button
          type="button"
          onClick={toggleMiniPlayer}
          className="px-1.5 py-0.5 hover:text-[var(--accent)]"
          style={{ color: "var(--text-secondary)" }}
          title="Mini-player (Ctrl+M)"
        >
          [pip]
        </button>
        <button
          type="button"
          onClick={() => {
            setSearchQuery("");
            setActiveSection("settings");
          }}
          className="px-1.5 py-0.5 hover:text-[var(--accent)]"
          style={{ color: "var(--text-secondary)" }}
          title="Settings (,)"
        >
          [cfg]
        </button>
        <span style={{ color: "var(--border-subtle)" }}>|</span>
        <button
          type="button"
          onClick={() => void win.minimize()}
          className="px-1 py-0.5 hover:text-[var(--accent)]"
          aria-label="Minimize"
        >
          [_]
        </button>
        <button
          type="button"
          onClick={() => void win.toggleMaximize()}
          className="px-1 py-0.5 hover:text-[var(--accent)]"
          aria-label={maximized ? "Restore" : "Maximize"}
        >
          {maximized ? "[=]" : "[□]"}
        </button>
        <button
          type="button"
          onClick={() => void win.close()}
          className="px-1 py-0.5 hover:text-red-400"
          aria-label="Close"
        >
          [×]
        </button>
      </div>
    </header>
  );
}

function TuiSidebar() {
  const activeSection = usePlayerStore((s) => s.activeSection);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const searchQuery = usePlayerStore((s) => s.searchQuery);
  const setSearchQuery = usePlayerStore((s) => s.setSearchQuery);
  const currentTrack = usePlayerStore((s) => s.currentTrack);

  const playlists = useLibraryStore((s) => s.playlists);
  const selectedPlaylist = useLibraryStore((s) => s.selectedPlaylist);
  const openPlaylist = useLibraryStore((s) => s.openPlaylist);
  const createPlaylist = useLibraryStore((s) => s.createPlaylist);
  const closeAlbum = useLibraryStore((s) => s.closeAlbum);
  const closePlaylist = useLibraryStore((s) => s.closePlaylist);
  const runSearch = useLibraryStore((s) => s.runSearch);

  const coverMode = useSkinStore((s) => String(s.activeParams.cover ?? "off"));
  const plugins = usePluginStore((s) => s.plugins);
  const pluginSidebarItems = getEnabledSidebarItems(plugins);
  const searchRef = useRef<HTMLInputElement>(null);
  const [creatingPlaylist, setCreatingPlaylist] = useState(false);
  const [newPlaylistName, setNewPlaylistName] = useState("");

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void runSearch(searchQuery);
    }, 150);
    return () => window.clearTimeout(timer);
  }, [searchQuery, runSearch]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === "k" || e.key.toLowerCase() === "f")) {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const navigate = (section: LibrarySection) => {
    setSearchQuery("");
    if (section === "albums" || section === "recent" || section === "gdrive") closeAlbum();
    if (section === "playlists") closePlaylist();
    setActiveSection(section);
  };

  const handleCreatePlaylist = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = newPlaylistName.trim();
    if (!trimmed) {
      setCreatingPlaylist(false);
      return;
    }
    const created = await createPlaylist(trimmed);
    setNewPlaylistName("");
    setCreatingPlaylist(false);
    setSearchQuery("");
    setActiveSection("playlists");
    void openPlaylist(created.id);
  };

  const hasSearch = searchQuery.trim().length > 0;

  return (
    <aside
      data-slot="sidebar"
      className="flex h-full w-60 shrink-0 flex-col gap-2.5 select-none"
    >
      {/* Search Pane */}
      <div className="tui-box px-2.5 py-1.5">
        <span className="tui-box-title">search [/]</span>
        <div className="flex items-center gap-1.5 text-xs">
          <span style={{ color: "var(--accent)" }}>&gt;</span>
          <input
            ref={searchRef}
            data-tui-search="true"
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                if (searchQuery) setSearchQuery("");
                searchRef.current?.blur();
              }
            }}
            placeholder="filter library..."
            className="w-full bg-transparent text-xs outline-none placeholder:text-[var(--text-secondary)]"
            style={{ color: "var(--text-primary)" }}
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => setSearchQuery("")}
              className="text-[11px] hover:text-[var(--accent)]"
              style={{ color: "var(--text-secondary)" }}
            >
              [clr]
            </button>
          )}
        </div>
      </div>

      {/* Library Pane */}
      <div className="tui-box shrink-0 px-2 py-2">
        <span className="tui-box-title">library</span>
        <ul className="space-y-0 text-xs">
          {NAV_ITEMS.map(({ id, label, keyHint }) => {
            const active =
              !hasSearch &&
              activeSection === id &&
              !(id === "playlists" && selectedPlaylist);
            return (
              <li key={id}>
                <button
                  type="button"
                  onClick={() => navigate(id)}
                  className="flex w-full items-center justify-between px-1.5 py-0.5 text-left transition-colors hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    color: active ? "var(--accent)" : "var(--text-primary)",
                    backgroundColor: active ? "var(--accent-soft)" : "transparent",
                  }}
                >
                  <span className="truncate">
                    <span className="mr-1.5 inline-block w-2">
                      {active ? ">" : " "}
                    </span>
                    {label}
                  </span>
                  <span
                    className="text-[10px]"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {keyHint.trim() ? `[${keyHint}]` : ""}
                  </span>
                </button>
              </li>
            );
          })}
          {pluginSidebarItems.map((item) => {
            const section = item.section as LibrarySection;
            const active = !hasSearch && activeSection === section;
            return (
              <li key={item.id}>
                <button
                  type="button"
                  onClick={() => navigate(section)}
                  className="flex w-full items-center justify-between px-1.5 py-0.5 text-left transition-colors hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    color: active ? "var(--accent)" : "var(--text-primary)",
                    backgroundColor: active ? "var(--accent-soft)" : "transparent",
                  }}
                >
                  <span className="truncate">
                    <span className="mr-1.5 inline-block w-2">
                      {active ? ">" : " "}
                    </span>
                    {item.label}
                  </span>
                  <span className="text-[10px]" style={{ color: "var(--text-secondary)" }}>
                    {item.shortcut_hint ? `[${item.shortcut_hint}]` : ""}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      </div>

      {/* Playlists Pane */}
      <div className="tui-box flex min-h-0 flex-1 flex-col px-2 py-2.5">
        <span className="tui-box-title">playlists ({playlists.length})</span>
        <div className="tui-box-actions">
          <button
            type="button"
            onClick={() => setCreatingPlaylist((v) => !v)}
            className="hover:text-[var(--accent)]"
            style={{ color: "var(--text-secondary)" }}
            title="New playlist"
          >
            [+]
          </button>
        </div>

        {creatingPlaylist && (
          <form onSubmit={(e) => void handleCreatePlaylist(e)} className="mb-2">
            <input
              type="text"
              autoFocus
              value={newPlaylistName}
              onChange={(e) => setNewPlaylistName(e.target.value)}
              onBlur={() => {
                if (!newPlaylistName.trim()) setCreatingPlaylist(false);
              }}
              placeholder="playlist name..."
              className="w-full border px-1.5 py-1 text-xs outline-none"
              style={{
                borderColor: "var(--accent)",
                backgroundColor: "var(--bg-surface)",
              }}
            />
          </form>
        )}

        <div className="flex-1 overflow-y-auto text-xs">
          {playlists.length === 0 ? (
            <p className="px-1.5 py-1 text-[11px]" style={{ color: "var(--text-secondary)" }}>
              (empty)
            </p>
          ) : (
            <ul className="space-y-0.5">
              {playlists.map((pl) => {
                const active =
                  !hasSearch &&
                  activeSection === "playlists" &&
                  selectedPlaylist?.playlist.id === pl.id;
                return (
                  <li key={pl.id}>
                    <button
                      type="button"
                      onClick={() => {
                        setSearchQuery("");
                        setActiveSection("playlists");
                        void openPlaylist(pl.id);
                      }}
                      className="flex w-full items-center justify-between px-1.5 py-1 text-left hover:bg-[var(--bg-surface-hover)]"
                      style={{
                        color: active ? "var(--accent)" : "var(--text-primary)",
                        backgroundColor: active ? "var(--accent-soft)" : "transparent",
                      }}
                    >
                      <span className="truncate">
                        {active ? "> " : "  "}
                        {pl.name}
                      </span>
                      <span
                        className="ml-1 text-[10px]"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {pl.track_count}
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>
      </div>

      {/* Conditional Cover Art Pane */}
      {coverMode !== "off" && (
        <div className="tui-box flex shrink-0 items-center justify-center p-2">
          <span className="tui-box-title">
            {coverMode === "ascii" ? "cover [ascii]" : "cover"}
          </span>
          {coverMode === "ascii" ? (
            <AsciiCoverArt
              hash={currentTrack?.cover_hash ?? null}
              cols={24}
              rows={10}
            />
          ) : (
            <div className="w-32">
              <CoverArt
                hash={currentTrack?.cover_hash ?? null}
                alt={currentTrack?.album ?? "Cover"}
                size={300}
              />
            </div>
          )}
        </div>
      )}
    </aside>
  );
}

function TuiAlbumTable() {
  const albums = useLibraryStore((s) => s.albums);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const playAlbum = usePlayerStore((s) => s.playAlbum);
  const openAlbumMenu = useContextMenuStore((s) => s.openAlbumMenu);
  const [cursor, setCursor] = useState(0);
  const rowRefs = useRef<Map<number, HTMLTableRowElement>>(new Map());

  useEffect(() => {
    setCursor((prev) => Math.min(prev, Math.max(0, albums.length - 1)));
  }, [albums.length]);

  useEffect(() => {
    const onNav = (e: Event) => {
      if (albums.length === 0) return;
      e.preventDefault();
      const delta = (e as CustomEvent<{ delta: number }>).detail.delta;
      setCursor((prev) => {
        const next = Math.max(0, Math.min(albums.length - 1, prev + delta));
        rowRefs.current.get(next)?.scrollIntoView({ block: "nearest" });
        return next;
      });
    };
    const onActivate = (e: Event) => {
      const target = albums[cursor];
      if (!target) return;
      e.preventDefault();
      void openAlbum(target.id);
    };
    window.addEventListener("tonedeaf:tui-nav", onNav);
    window.addEventListener("tonedeaf:tui-activate", onActivate);
    return () => {
      window.removeEventListener("tonedeaf:tui-nav", onNav);
      window.removeEventListener("tonedeaf:tui-activate", onActivate);
    };
  }, [albums, cursor, openAlbum]);

  if (albums.length === 0) {
    return (
      <div className="flex h-full items-center justify-center p-6 text-xs" style={{ color: "var(--text-secondary)" }}>
        No albums indexed. Press [,] to open Settings and add a music folder.
      </div>
    );
  }

  return (
    <div className="h-full overflow-y-auto p-3 text-xs">
      <table className="w-full border-collapse text-left">
        <thead>
          <tr
            className="border-b text-[11px] uppercase"
            style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
          >
            <th className="w-6 py-1.5 pr-2"></th>
            <th className="py-1.5 pr-3">Album</th>
            <th className="py-1.5 pr-3">Artist</th>
            <th className="w-16 py-1.5 pr-3 text-right">Year</th>
            <th className="w-16 py-1.5 text-right">Tracks</th>
          </tr>
        </thead>
        <tbody>
          {albums.map((al, idx) => {
            const selected = idx === cursor;
            return (
              <tr
                key={al.id}
                ref={(el) => {
                  if (el) rowRefs.current.set(idx, el);
                  else rowRefs.current.delete(idx);
                }}
                onClick={() => {
                  setCursor(idx);
                  void openAlbum(al.id);
                }}
                onDoubleClick={() => void playAlbum(al.id)}
                onContextMenu={(e) => {
                  openAlbumMenu(e, al.id, al.title);
                }}
                className="cursor-pointer border-b transition-colors hover:bg-[var(--bg-surface-hover)]"
                style={{
                  borderColor: "var(--border-subtle)",
                  backgroundColor: selected ? "var(--accent-soft)" : "transparent",
                  color: selected ? "var(--accent)" : "var(--text-primary)",
                }}
              >
                <td className="py-1.5 pr-2 font-bold">{selected ? ">" : " "}</td>
                <td className="max-w-[260px] truncate py-1.5 pr-3 font-medium">
                  {al.title}
                  {al.source_kind !== "local" && (
                    <span
                      className="ml-2 text-[10px]"
                      style={{ color: al.is_pinned_offline ? "var(--accent)" : "var(--text-secondary)" }}
                    >
                      {al.is_pinned_offline ? "[pinned]" : "[cloud]"}
                    </span>
                  )}
                </td>
                <td
                  className="max-w-[200px] truncate py-1.5 pr-3"
                  style={{ color: selected ? "var(--accent)" : "var(--text-secondary)" }}
                >
                  {al.artist}
                </td>
                <td
                  className="py-1.5 pr-3 text-right tabular-nums"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {al.year ?? "----"}
                </td>
                <td
                  className="py-1.5 text-right tabular-nums"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {al.track_count}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

function TuiScrubberGauge({
  compact = false,
}: {
  compact?: boolean;
}) {
  const status = usePlayerStore((s) => s.status);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const lastTickPerfMs = usePlayerStore((s) => s.lastTickPerfMs);
  const playbackSpeed = usePlayerStore((s) => s.playbackSpeed);
  const seekMs = usePlayerStore((s) => s.seekMs);

  const [draggingMs, setDraggingMs] = useState<number | null>(null);
  const [displayMs, setDisplayMs] = useState(0);
  const barRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (draggingMs !== null) {
      setDisplayMs(draggingMs);
      return;
    }
    if (status !== "playing") {
      setDisplayMs(positionMs);
      return;
    }
    let rafId = 0;
    const step = () => {
      const elapsed = (performance.now() - lastTickPerfMs) * playbackSpeed;
      const interpolated =
        durationMs > 0
          ? Math.min(durationMs, positionMs + elapsed)
          : positionMs + elapsed;
      setDisplayMs(interpolated);
      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
    return () => cancelAnimationFrame(rafId);
  }, [status, positionMs, durationMs, lastTickPerfMs, playbackSpeed, draggingMs]);

  const pct = durationMs > 0 ? Math.min(1, Math.max(0, displayMs / durationMs)) : 0;

  const clientXToMs = (clientX: number) => {
    const rect = barRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || durationMs <= 0) return 0;
    const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    return Math.round(ratio * durationMs);
  };

  return (
    <div
      data-slot="scrubber"
      className="flex items-center gap-2 text-[11px] tabular-nums select-none"
    >
      <span style={{ color: "var(--text-secondary)" }}>
        {formatDurationMs(displayMs)}
      </span>
      <div
        ref={barRef}
        role="slider"
        aria-label="Seek position"
        aria-valuemin={0}
        aria-valuemax={durationMs}
        aria-valuenow={Math.round(displayMs)}
        tabIndex={0}
        onPointerDown={(e) => {
          if (durationMs <= 0) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          setDraggingMs(clientXToMs(e.clientX));
        }}
        onPointerMove={(e) => {
          if (draggingMs === null) return;
          setDraggingMs(clientXToMs(e.clientX));
        }}
        onPointerUp={(e) => {
          if (draggingMs === null) return;
          const target = clientXToMs(e.clientX);
          setDraggingMs(null);
          void seekMs(target);
        }}
        className={`relative flex-1 cursor-pointer border ${compact ? "h-2" : "h-2.5"}`}
        style={{
          borderColor: "var(--border-subtle)",
          backgroundColor: "var(--bg-surface)",
        }}
      >
        <div
          className="h-full"
          style={{
            width: `${pct * 100}%`,
            backgroundColor: "var(--accent)",
          }}
        />
      </div>
      <span style={{ color: "var(--text-secondary)" }}>
        {formatDurationMs(durationMs)}
      </span>
    </div>
  );
}

function TuiPlayerBar() {
  const status = usePlayerStore((s) => s.status);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const volume = usePlayerStore((s) => s.volume);
  const muted = usePlayerStore((s) => s.muted);
  const shuffleEnabled = usePlayerStore((s) => s.shuffleEnabled);
  const repeatMode = usePlayerStore((s) => s.repeatMode);
  const queueOpen = usePlayerStore((s) => s.queueOpen);
  const rightDrawerTab = usePlayerStore((s) => s.rightDrawerTab);
  const eqEnabled = usePlayerStore((s) => s.eqEnabled);
  const devices = usePlayerStore((s) => s.devices);
  const selectedDeviceId = usePlayerStore((s) => s.selectedDeviceId);

  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const toggleShuffle = usePlayerStore((s) => s.toggleShuffle);
  const cycleRepeat = usePlayerStore((s) => s.cycleRepeat);
  const toggleMute = usePlayerStore((s) => s.toggleMute);
  const adjustVolume = usePlayerStore((s) => s.adjustVolume);
  const toggleEq = usePlayerStore((s) => s.toggleEq);
  const openRightDrawer = usePlayerStore((s) => s.openRightDrawer);
  const toggleNowPlaying = usePlayerStore((s) => s.toggleNowPlaying);
  const loadDevices = usePlayerStore((s) => s.loadDevices);
  const selectDevice = usePlayerStore((s) => s.selectDevice);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);

  const tracks = useLibraryStore((s) => s.tracks);
  const albums = useLibraryStore((s) => s.albums);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const selectArtist = useLibraryStore((s) => s.selectArtist);

  const [devOpen, setDevOpen] = useState(false);
  const devMenuRef = useRef<HTMLDivElement>(null);

  const radioActive = useRadioStore((s) => s.active);
  const radioStreamState = useRadioStore((s) => s.streamState);
  const cloudBuffering = usePlayerStore((s) => s.cloudBuffering);
  const radioStation = useRadioStore((s) => s.station);
  const radioStreamTitle = useRadioStore((s) => s.streamTitle);
  const radioError = useRadioStore((s) => s.error);
  const resumeSnapshot = useRadioStore((s) => s.resumeSnapshot);
  const playbackError = usePlayerStore((s) => s.playbackError);
  const clearPlaybackError = usePlayerStore((s) => s.clearPlaybackError);
  const stopRadio = useRadioStore((s) => s.stopRadio);
  const resumeLocalAfterRadio = useRadioStore((s) => s.resumeLocalAfterRadio);
  const dismissResumePrompt = useRadioStore((s) => s.dismissResumePrompt);

  useEffect(() => {
    if (!devOpen) return;
    const onPointerDown = (e: PointerEvent) => {
      if (devMenuRef.current && !devMenuRef.current.contains(e.target as Node)) {
        setDevOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setDevOpen(false);
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [devOpen]);

  const liveTrack = currentTrack
    ? tracks.find((t) => t.id === currentTrack.id) ?? currentTrack
    : null;
  const volPct = Math.round((muted ? 0 : volume) * 100);
  const statusLabel = radioActive
    ? radioStreamState === "buffering" || radioStreamState === "connecting"
      ? "radio :: buffering"
      : radioStreamState === "reconnecting"
      ? "radio :: reconnecting"
      : radioStreamState === "error"
      ? "radio :: error"
      : "radio :: live"
    : cloudBuffering
    ? "cloud :: buffering"
    : status === "playing"
    ? "playing"
    : status === "paused"
    ? "paused"
    : "stopped";

  const codecLabel = liveTrack
    ? [
        liveTrack.codec?.toUpperCase(),
        liveTrack.sample_rate ? `${(liveTrack.sample_rate / 1000).toFixed(1)}kHz` : null,
      ]
        .filter(Boolean)
        .join(" ")
    : "";

  return (
    <footer
      data-slot="playerbar"
      className="tui-box relative shrink-0 px-3 pt-2.5 pb-2 text-xs select-none"
      data-active={isPlaying ? "true" : undefined}
    >
      <span className="tui-box-title">{statusLabel}</span>
      <div className="tui-box-actions">
        <button
          type="button"
          onClick={toggleShuffle}
          style={{ color: shuffleEnabled ? "var(--accent)" : "var(--text-secondary)" }}
          title="Shuffle (S)"
        >
          [shuf:{shuffleEnabled ? "on" : "off"}]
        </button>
        <button
          type="button"
          onClick={cycleRepeat}
          style={{ color: repeatMode !== "off" ? "var(--accent)" : "var(--text-secondary)" }}
          title="Repeat (R)"
        >
          [rpt:{repeatMode}]
        </button>
        <button
          type="button"
          onClick={toggleMute}
          onWheel={(e) => {
            e.preventDefault();
            void adjustVolume(e.deltaY < 0 ? 0.05 : -0.05);
          }}
          style={{ color: muted ? "var(--text-secondary)" : "var(--text-primary)" }}
          title="Click to mute (M), scroll to adjust"
        >
          [vol:{volPct}%]
        </button>
        <button
          type="button"
          onClick={toggleEq}
          style={{ color: eqEnabled ? "var(--accent)" : "var(--text-secondary)" }}
          title="Equalizer"
        >
          [eq]
        </button>
        <div ref={devMenuRef} className="relative">
          <button
            type="button"
            onClick={() => {
              if (!devOpen) void loadDevices();
              setDevOpen((v) => !v);
            }}
            style={{ color: devOpen ? "var(--accent)" : "var(--text-secondary)" }}
            title="Audio Output Device"
          >
            [dev]
          </button>
          {devOpen && (
            <div
              className="absolute right-0 bottom-6 z-40 w-64 border p-2 text-xs"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--accent)",
              }}
            >
              <div
                className="mb-1 border-b pb-1 text-[10px] uppercase"
                style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
              >
                Output Device
              </div>
              <button
                type="button"
                onClick={() => {
                  void selectDevice(null);
                  setDevOpen(false);
                }}
                className="block w-full truncate px-1.5 py-1 text-left hover:bg-[var(--bg-surface-hover)]"
                style={{
                  color: selectedDeviceId === null ? "var(--accent)" : "var(--text-primary)",
                }}
              >
                {selectedDeviceId === null ? "> " : "  "}System Default
              </button>
              {devices.map((d) => (
                <button
                  key={d.id}
                  type="button"
                  onClick={() => {
                    void selectDevice(d.id);
                    setDevOpen(false);
                  }}
                  className="block w-full truncate px-1.5 py-1 text-left hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    color: selectedDeviceId === d.id ? "var(--accent)" : "var(--text-primary)",
                  }}
                >
                  {selectedDeviceId === d.id ? "> " : "  "}
                  {d.name}
                </button>
              ))}
            </div>
          )}
        </div>
        <button
          type="button"
          onClick={() => openRightDrawer("queue")}
          style={{
            color:
              queueOpen && rightDrawerTab === "queue"
                ? "var(--accent)"
                : "var(--text-secondary)",
          }}
        >
          [q]
        </button>
        <button
          type="button"
          onClick={() => openRightDrawer("lyrics")}
          style={{
            color:
              queueOpen && rightDrawerTab === "lyrics"
                ? "var(--accent)"
                : "var(--text-secondary)",
          }}
        >
          [lyr]
        </button>
        <button
          type="button"
          onClick={toggleNowPlaying}
          style={{ color: "var(--text-secondary)" }}
          title="Fullscreen Now Playing (Ctrl+L)"
        >
          [full]
        </button>
      </div>

      <div className="mb-1.5 flex items-center justify-between gap-4">
        <div className="flex min-w-0 items-center gap-2">
          {radioActive && radioStation ? (
            <>
              <span className="shrink-0 font-bold" style={{ color: "var(--accent)" }}>
                [LIVE]
              </span>
              <button
                type="button"
                onClick={() => setActiveSection("radio")}
                className="truncate font-semibold hover:underline"
              >
                {radioStation.name}
              </button>
              <span style={{ color: "var(--text-secondary)" }}>—</span>
              <span className="truncate" style={{ color: "var(--text-secondary)" }}>
                {radioError || radioStreamTitle || radioStation.country || "Live Radio"}
              </span>
            </>
          ) : liveTrack ? (
            <>
              <button
                type="button"
                onClick={() => void toggleFavourite(liveTrack.id)}
                className="shrink-0"
                style={{
                  color: liveTrack.is_favourite ? "var(--accent)" : "var(--text-secondary)",
                }}
                title="Toggle favourite"
              >
                {liveTrack.is_favourite ? "[♥]" : "[ ]"}
              </button>
              <button
                type="button"
                onClick={toggleNowPlaying}
                className="truncate font-semibold hover:underline"
              >
                {liveTrack.title}
              </button>
              <span style={{ color: "var(--text-secondary)" }}>—</span>
              <button
                type="button"
                onClick={() => {
                  const found = albums.find((a) => a.id === liveTrack.album_id);
                  if (found) {
                    setActiveSection("albums");
                    void openAlbum(found.id);
                  } else {
                    setActiveSection("artists");
                    void selectArtist(liveTrack.artist_id);
                  }
                }}
                className="truncate hover:underline"
                style={{ color: "var(--text-secondary)" }}
              >
                {liveTrack.artist}
              </button>
              {codecLabel && (
                <span
                  className="hidden sm:inline shrink-0 border px-1 text-[10px]"
                  style={{
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-secondary)",
                  }}
                >
                  {codecLabel}
                </span>
              )}
            </>
          ) : (
            <span style={{ color: "var(--text-secondary)" }}>
              No track loaded — pick a song to begin
            </span>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-2 font-bold">
          {radioActive ? (
            <button
              type="button"
              onClick={() => void stopRadio()}
              className="border px-2 py-0.5 hover:border-[var(--accent)]"
              style={{ borderColor: "var(--accent)", color: "var(--accent)" }}
              title="Stop Radio Stream"
            >
              [■ stop]
            </button>
          ) : (
            <>
              <button
                type="button"
                onClick={() => void playPrev()}
                className="px-1 hover:text-[var(--accent)]"
                title="Previous"
              >
                [&lt;&lt;]
              </button>
              <button
                type="button"
                onClick={() => void togglePlayPause()}
                className="border px-2 py-0.5 hover:border-[var(--accent)]"
                style={{
                  borderColor: isPlaying ? "var(--accent)" : "var(--border-subtle)",
                  color: isPlaying ? "var(--accent)" : "var(--text-primary)",
                }}
                title="Play/Pause (Space)"
              >
                {isPlaying ? "[||]" : "[▶]"}
              </button>
              <button
                type="button"
                onClick={() => void playNext()}
                className="px-1 hover:text-[var(--accent)]"
                title="Next"
              >
                [&gt;&gt;]
              </button>
            </>
          )}
        </div>
      </div>

      {playbackError && (
        <div
          className="mb-1 flex items-center justify-between gap-2 border-t pt-1 text-[11px] text-amber-300"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <span className="truncate">error: {playbackError}</span>
          <button
            type="button"
            onClick={clearPlaybackError}
            className="shrink-0"
            style={{ color: "var(--text-secondary)" }}
          >
            [×]
          </button>
        </div>
      )}

      {!radioActive && resumeSnapshot && (
        <div className="mb-1 flex items-center justify-between gap-2 border-t pt-1 text-[11px]" style={{ borderColor: "var(--border-subtle)" }}>
          <span className="truncate" style={{ color: "var(--text-secondary)" }}>
            paused: {resumeSnapshot.album || resumeSnapshot.title} @ {formatDurationMs(resumeSnapshot.position_ms)}
          </span>
          <div className="flex shrink-0 items-center gap-2">
            <button
              type="button"
              onClick={() => void resumeLocalAfterRadio()}
              style={{ color: "var(--accent)" }}
            >
              [resume]
            </button>
            <button
              type="button"
              onClick={() => void dismissResumePrompt()}
              style={{ color: "var(--text-secondary)" }}
            >
              [×]
            </button>
          </div>
        </div>
      )}

      {radioActive ? (
        <div className="flex items-center gap-2 text-[11px]" style={{ color: "var(--text-secondary)" }}>
          <span style={{ color: "var(--accent)" }}>LIVE</span>
          <div className="h-2 flex-1 border" style={{ borderColor: "var(--border-subtle)", backgroundColor: "var(--accent-soft)" }} />
          <span>∞</span>
        </div>
      ) : (
        <TuiScrubberGauge />
      )}
    </footer>
  );
}

function TuiNowPlayingOverlay() {
  const nowPlayingOpen = usePlayerStore((s) => s.nowPlayingOpen);
  const toggleNowPlaying = usePlayerStore((s) => s.toggleNowPlaying);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const lastTickPerfMs = usePlayerStore((s) => s.lastTickPerfMs);
  const status = usePlayerStore((s) => s.status);
  const playbackSpeed = usePlayerStore((s) => s.playbackSpeed);
  const setPlaybackSpeed = usePlayerStore((s) => s.setPlaybackSpeed);
  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const seekMs = usePlayerStore((s) => s.seekMs);
  const toggleEq = usePlayerStore((s) => s.toggleEq);

  const getLyrics = useLibraryStore((s) => s.getLyrics);
  const fetchOnlineLyrics = useLibraryStore((s) => s.fetchOnlineLyrics);
  const coverMode = useSkinStore((s) => String(s.activeParams.cover ?? "off"));

  const [lyrics, setLyrics] = useState<LyricsResult | null>(null);
  const [fetchingLyrics, setFetchingLyrics] = useState(false);
  const [displayMs, setDisplayMs] = useState(0);
  const lyricRefs = useRef<Map<number, HTMLButtonElement>>(new Map());

  useEffect(() => {
    if (!nowPlayingOpen || !currentTrack) {
      setLyrics(null);
      return;
    }
    let active = true;
    void getLyrics(currentTrack.id)
      .then((res) => {
        if (active) setLyrics(res);
      })
      .catch(() => {
        if (active) setLyrics(null);
      });
    return () => {
      active = false;
    };
  }, [nowPlayingOpen, currentTrack, getLyrics]);

  useEffect(() => {
    if (!nowPlayingOpen) return;
    if (status !== "playing") {
      setDisplayMs(positionMs);
      return;
    }
    let raf = 0;
    const step = () => {
      setDisplayMs(positionMs + (performance.now() - lastTickPerfMs) * playbackSpeed);
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [nowPlayingOpen, status, positionMs, lastTickPerfMs, playbackSpeed]);

  const activeLineIdx = useMemo(() => {
    if (!lyrics?.synced || !lyrics.lines.length) return -1;
    let idx = -1;
    for (let i = 0; i < lyrics.lines.length; i++) {
      const t = lyrics.lines[i].time_ms;
      if (t !== null && t <= displayMs + (lyrics.offset_ms || 0)) {
        idx = i;
      } else if (t !== null) {
        break;
      }
    }
    return idx;
  }, [lyrics, displayMs]);

  useEffect(() => {
    if (activeLineIdx < 0) return;
    lyricRefs.current
      .get(activeLineIdx)
      ?.scrollIntoView({ behavior: "smooth", block: "center" });
  }, [activeLineIdx]);

  if (!nowPlayingOpen) return null;

  const speeds = [1, 1.1, 1.25, 1.5, 0.85];
  const nextSpeed = () => {
    const idx = speeds.findIndex((s) => Math.abs(s - playbackSpeed) < 0.01);
    void setPlaybackSpeed(speeds[(idx + 1) % speeds.length]);
  };

  return (
    <div
      data-slot="now-playing"
      className="fixed inset-0 z-50 flex flex-col gap-3 p-4 text-xs"
      style={{ backgroundColor: "var(--bg-canvas)", color: "var(--text-primary)" }}
    >
      <div className="flex items-center justify-between border-b pb-2" style={{ borderColor: "var(--border-subtle)" }}>
        <span className="font-bold" style={{ color: "var(--accent)" }}>
          [now playing :: fullscreen]
        </span>
        <div className="flex items-center gap-3">
          <button type="button" onClick={nextSpeed} style={{ color: "var(--text-secondary)" }}>
            [speed:{playbackSpeed}x]
          </button>
          <button type="button" onClick={toggleEq} style={{ color: "var(--text-secondary)" }}>
            [eq]
          </button>
          <button type="button" onClick={toggleNowPlaying} style={{ color: "var(--accent)" }}>
            [esc / close]
          </button>
        </div>
      </div>

      <div className="grid min-h-0 flex-1 grid-cols-1 gap-4 md:grid-cols-2">
        <div className="tui-box flex flex-col justify-between p-4">
          <span className="tui-box-title">track</span>
          <div className="flex flex-1 flex-col items-center justify-center gap-4">
            {coverMode === "ascii" && (
              <AsciiCoverArt
                hash={currentTrack?.cover_hash ?? null}
                cols={42}
                rows={20}
              />
            )}
            {coverMode === "normal" && (
              <div className="w-64">
                <CoverArt
                  hash={currentTrack?.cover_hash ?? null}
                  alt={currentTrack?.album ?? "Cover"}
                  size={800}
                />
              </div>
            )}
            <div className="space-y-1 text-center">
              <div className="text-base font-bold">{currentTrack?.title ?? "No track"}</div>
              <div style={{ color: "var(--text-secondary)" }}>
                {currentTrack?.artist ?? "—"} · {currentTrack?.album ?? "—"}
              </div>
            </div>
          </div>

          <div className="space-y-2 pt-2">
            <TuiScrubberGauge />
            <div className="flex items-center justify-center gap-4 pt-1 font-bold">
              <button type="button" onClick={() => void playPrev()}>[&lt;&lt; prev]</button>
              <button
                type="button"
                onClick={() => void togglePlayPause()}
                style={{ color: "var(--accent)" }}
              >
                {isPlaying ? "[|| pause]" : "[▶ play]"}
              </button>
              <button type="button" onClick={() => void playNext()}>[next &gt;&gt;]</button>
            </div>
          </div>
        </div>

        <div className="tui-box flex min-h-0 flex-col p-4">
          <span className="tui-box-title">lyrics</span>
          <div className="flex-1 overflow-y-auto space-y-1.5 py-2">
            {!lyrics || !lyrics.lines.length ? (
              <div className="space-y-2">
                <p style={{ color: "var(--text-secondary)" }}>
                  No lyrics available for this track.
                </p>
                {currentTrack && (
                  <button
                    type="button"
                    disabled={fetchingLyrics}
                    onClick={async () => {
                      setFetchingLyrics(true);
                      try {
                        const fetched = await fetchOnlineLyrics(currentTrack.id);
                        if (fetched) setLyrics(fetched);
                      } finally {
                        setFetchingLyrics(false);
                      }
                    }}
                    className="border px-2.5 py-1 text-xs hover:border-[var(--accent)] disabled:opacity-50"
                    style={{
                      borderColor: "var(--border-subtle)",
                      color: "var(--accent)",
                    }}
                  >
                    {fetchingLyrics ? "[fetching...]" : "[fetch online lyrics]"}
                  </button>
                )}
              </div>
            ) : lyrics.synced && lyrics.lines.length > 0 ? (
              lyrics.lines.map((line, i) => {
                const active = i === activeLineIdx;
                return (
                  <button
                    key={`${line.time_ms}-${i}`}
                    ref={(el) => {
                      if (el) lyricRefs.current.set(i, el);
                      else lyricRefs.current.delete(i);
                    }}
                    type="button"
                    onClick={() => {
                      if (line.time_ms !== null) {
                        void seekMs(Math.max(0, line.time_ms - (lyrics.offset_ms || 0)));
                      }
                    }}
                    className="block w-full text-left transition-colors hover:text-[var(--text-primary)]"
                    style={{
                      color: active ? "var(--accent)" : "var(--text-secondary)",
                      fontWeight: active ? 700 : 400,
                    }}
                  >
                    {active ? "> " : "  "}
                    {line.text || "♪"}
                  </button>
                );
              })
            ) : (
              <pre className="whitespace-pre-wrap leading-relaxed">
                {lyrics.lines.map((l) => l.text).join("\n")}
              </pre>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

export function TuiMiniPlayerShell() {
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const miniAlwaysOnTop = usePlayerStore((s) => s.miniAlwaysOnTop);
  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const toggleMiniPlayer = usePlayerStore((s) => s.toggleMiniPlayer);
  const toggleMiniAlwaysOnTop = usePlayerStore((s) => s.toggleMiniAlwaysOnTop);

  return (
    <div
      data-slot="shell"
      className="flex h-screen w-screen flex-col justify-between p-2.5 text-xs select-none"
      style={{ backgroundColor: "var(--bg-canvas)", color: "var(--text-primary)" }}
    >
      <div
        data-tauri-drag-region
        className="flex items-center justify-between border-b pb-1.5"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <span className="font-bold" style={{ color: "var(--accent)" }} data-tauri-drag-region>
          [tonedeaf :: mini]
        </span>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={toggleMiniAlwaysOnTop}
            style={{ color: miniAlwaysOnTop ? "var(--accent)" : "var(--text-secondary)" }}
          >
            [pin]
          </button>
          <button type="button" onClick={toggleMiniPlayer} style={{ color: "var(--text-secondary)" }}>
            [expand]
          </button>
        </div>
      </div>

      <div className="truncate py-1">
        <div className="truncate font-semibold">{currentTrack?.title ?? "Stopped"}</div>
        <div className="truncate text-[11px]" style={{ color: "var(--text-secondary)" }}>
          {currentTrack?.artist ?? "—"}
        </div>
      </div>

      <div className="space-y-1.5">
        <TuiScrubberGauge compact />
        <div className="flex items-center justify-center gap-4 font-bold">
          <button type="button" onClick={() => void playPrev()}>[&lt;&lt;]</button>
          <button
            type="button"
            onClick={() => void togglePlayPause()}
            style={{ color: "var(--accent)" }}
          >
            {isPlaying ? "[||]" : "[▶]"}
          </button>
          <button type="button" onClick={() => void playNext()}>[&gt;&gt;]</button>
        </div>
      </div>
    </div>
  );
}

export function TuiDesktopShell() {
  const activeSection = usePlayerStore((s) => s.activeSection);
  const searchQuery = usePlayerStore((s) => s.searchQuery);
  const selectedAlbum = useLibraryStore((s) => s.selectedAlbum);
  const albums = useLibraryStore((s) => s.albums);
  const tracks = useLibraryStore((s) => s.tracks);
  const favourites = useLibraryStore((s) => s.favourites);
  const coverMode = useSkinStore((s) => String(s.activeParams.cover ?? "off"));
  const navIndex = useNavigationStore((s) => s.index);
  const navLen = useNavigationStore((s) => s.stack.length);
  const goBack = useNavigationStore((s) => s.goBack);
  const goForward = useNavigationStore((s) => s.goForward);

  const [helpOpen, setHelpOpen] = useState(false);

  useEffect(() => {
    const onHelp = () => setHelpOpen((v) => !v);
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape" && helpOpen) setHelpOpen(false);
    };
    window.addEventListener("tonedeaf:tui-help", onHelp);
    window.addEventListener("keydown", onEsc);
    return () => {
      window.removeEventListener("tonedeaf:tui-help", onHelp);
      window.removeEventListener("keydown", onEsc);
    };
  }, [helpOpen]);

  const paneTitle = (() => {
    if (searchQuery.trim().length > 0) return `search :: "${searchQuery.trim()}"`;
    if (
      (activeSection === "albums" || activeSection === "recent" || activeSection === "gdrive") &&
      selectedAlbum
    ) {
      return `album :: ${selectedAlbum.album.title}`;
    }
    switch (activeSection) {
      case "home":
        return "home";
      case "recent":
        return `recently added (${albums.length})`;
      case "albums":
        return `albums (${albums.length})`;
      case "gdrive":
        return "google drive";
      case "artists":
        return "artists";
      case "tracks":
        return `songs (${tracks.length})`;
      case "favourites":
        return `favourites (${favourites.length})`;
      case "history":
        return "history";
      case "playlists":
        return "playlists";
      case "radio":
        return "online radio";
      case "stats":
        return "statistics";
      case "settings":
        return "settings";
    }
  })();

  const showTuiAlbumTable =
    searchQuery.trim().length === 0 &&
    activeSection === "albums" &&
    !selectedAlbum &&
    coverMode === "off";

  return (
    <div
      data-slot="shell"
      className="flex h-screen w-screen flex-col overflow-hidden"
      style={{ backgroundColor: "var(--bg-canvas)", color: "var(--text-primary)" }}
    >
      <TuiTitleBar onToggleHelp={() => setHelpOpen((v) => !v)} />

      <div className="flex min-h-0 flex-1 flex-col gap-3.5 px-3 pt-4 pb-3">
        <div className="flex min-h-0 flex-1 gap-3">
          <TuiSidebar />

          <main
            data-slot="main-content"
            className="tui-box min-w-0 flex-1 pt-2"
          >
            <span className="tui-box-title">{paneTitle}</span>
            <div className="tui-box-actions">
              <button
                type="button"
                disabled={navIndex <= 0}
                onClick={() => void goBack()}
                className="disabled:opacity-30 hover:text-[var(--accent)]"
                style={{ color: "var(--text-secondary)" }}
                title="Back (Alt+Left)"
              >
                [←]
              </button>
              <button
                type="button"
                disabled={navIndex >= navLen - 1}
                onClick={() => void goForward()}
                className="disabled:opacity-30 hover:text-[var(--accent)]"
                style={{ color: "var(--text-secondary)" }}
                title="Forward (Alt+Right)"
              >
                [→]
              </button>
            </div>
            <div className="h-full overflow-hidden">
              {showTuiAlbumTable ? <TuiAlbumTable /> : <MainContent />}
            </div>
          </main>

          <QueueDrawer />
        </div>

        <TuiPlayerBar />
      </div>

      <TuiNowPlayingOverlay />
      <EqualizerPopover />

      {helpOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4">
          <div
            className="tui-box w-full max-w-md space-y-2 p-4 text-xs"
            style={{ backgroundColor: "var(--bg-surface)" }}
          >
            <span className="tui-box-title">tui keybindings</span>
            <div className="space-y-1 pt-1">
              {[
                ["1 .. 6", "Switch Home / Albums / Artists / Songs / Favourites / Playlists"],
                [",", "Open Settings"],
                ["/", "Focus Search (Esc to clear & blur)"],
                ["j / k", "Move cursor down / up or scroll"],
                ["Enter", "Open selected album"],
                ["q", "Toggle Playing Next queue drawer"],
                ["Space / S / R / M", "Play-Pause / Shuffle / Repeat / Mute"],
                ["Ctrl+L / Ctrl+M", "Fullscreen Now Playing / Mini-player"],
                ["?", "Toggle this help dialog"],
              ].map(([k, desc]) => (
                <div key={k} className="flex justify-between gap-4 border-b py-1" style={{ borderColor: "var(--border-subtle)" }}>
                  <span className="font-bold" style={{ color: "var(--accent)" }}>
                    {k}
                  </span>
                  <span className="text-right" style={{ color: "var(--text-secondary)" }}>
                    {desc}
                  </span>
                </div>
              ))}
            </div>
            <div className="flex justify-end pt-2">
              <button
                type="button"
                onClick={() => setHelpOpen(false)}
                className="border px-3 py-1"
                style={{ borderColor: "var(--accent)", color: "var(--accent)" }}
              >
                [close]
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
