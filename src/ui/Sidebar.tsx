import {
  BarChart3,
  Clock,
  Cloud,
  Disc3,
  Heart,
  History,
  Home,
  LayoutGrid,
  ListMusic,
  Mic2,
  Music,
  Plus,
  Radio,
  Search,
  Settings,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { getEnabledSidebarItems, usePluginStore } from "../core/pluginStore";
import type { LibrarySection } from "../core/types";

const TOP_ITEMS: { id: LibrarySection; label: string; icon: typeof Home }[] = [
  { id: "home", label: "Home", icon: Home },
  { id: "stats", label: "Statistics", icon: BarChart3 },
];

const LIBRARY_ITEMS: { id: LibrarySection; label: string; icon: typeof Disc3 }[] = [
  { id: "recent", label: "Recently Added", icon: Clock },
  { id: "albums", label: "Albums", icon: Disc3 },
  { id: "artists", label: "Artists", icon: Mic2 },
  { id: "tracks", label: "Songs", icon: Music },
  { id: "history", label: "History", icon: History },
];

export function Sidebar() {
  const activeSection = usePlayerStore((s) => s.activeSection);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const searchQuery = usePlayerStore((s) => s.searchQuery);
  const setSearchQuery = usePlayerStore((s) => s.setSearchQuery);

  const playlists = useLibraryStore((s) => s.playlists);
  const plugins = usePluginStore((s) => s.plugins);
  const pluginSidebarItems = getEnabledSidebarItems(plugins);
  const selectedPlaylist = useLibraryStore((s) => s.selectedPlaylist);
  const openPlaylist = useLibraryStore((s) => s.openPlaylist);
  const createPlaylist = useLibraryStore((s) => s.createPlaylist);
  const closeAlbum = useLibraryStore((s) => s.closeAlbum);
  const closePlaylist = useLibraryStore((s) => s.closePlaylist);
  const runSearch = useLibraryStore((s) => s.runSearch);
  const scanning = useLibraryStore((s) => s.scanning);
  const scanProgress = useLibraryStore((s) => s.scanProgress);

  const searchInputRef = useRef<HTMLInputElement>(null);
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
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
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

  const handleOpenPlaylist = (playlistId: number) => {
    setSearchQuery("");
    setActiveSection("playlists");
    void openPlaylist(playlistId);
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
    handleOpenPlaylist(created.id);
  };

  const hasSearch = searchQuery.trim().length > 0;

  return (
    <aside
      data-slot="sidebar"
      className="flex h-full w-16 md:w-60 shrink-0 flex-col border-r px-2 md:px-3 pt-2 pb-3 select-none transition-[width] duration-150"
      style={{
        backgroundColor: "var(--bg-sidebar)",
        borderColor: "var(--border-subtle)",
      }}
    >
      {/* Top Brand Header */}
      <div className="mb-3 flex items-center justify-center md:justify-start gap-2 px-1 md:px-2">
        <img
          src="/logo.svg"
          alt="tonedeaf"
          className="h-6 w-6 shrink-0 rounded-md shadow-xs"
        />
        <span
          className="hidden md:inline text-lg font-bold tracking-tight"
          style={{ color: "var(--text-primary)" }}
        >
          tonedeaf
        </span>
      </div>

      {/* Sidebar Search Input */}
      <div className="mb-4 hidden md:block px-1">
        <div
          className="flex items-center gap-2 rounded-md border px-2.5 py-1.5 transition-colors focus-within:border-[var(--accent)]"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <Search className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--accent)" }} />
          <input
            ref={searchInputRef}
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search"
            aria-label="Search library"
            className="w-full bg-transparent text-xs outline-none placeholder:text-[var(--text-secondary)]"
            style={{ color: "var(--text-primary)" }}
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => setSearchQuery("")}
              className="rounded p-0.5 transition-colors hover:bg-[var(--bg-surface-hover)]"
              style={{ color: "var(--text-secondary)" }}
              title="Clear search"
            >
              <X className="h-3 w-3" />
            </button>
          )}
        </div>
      </div>

      <nav className="flex-1 space-y-5 overflow-y-auto pr-0.5">
        {/* Top Group */}
        <ul className="space-y-0.5">
          {TOP_ITEMS.map(({ id, label, icon: Icon }) => {
            const active = activeSection === id && !hasSearch;
            return (
              <li key={id}>
                <button
                  type="button"
                  onClick={() => navigate(id)}
                  title={label}
                  aria-label={label}
                  className={`flex w-full items-center justify-center md:justify-start gap-2.5 rounded-lg px-2 md:px-2.5 py-1.5 text-[13px] transition-colors ${
                    active ? "font-semibold" : "font-medium hover:bg-[var(--bg-surface-hover)]/60"
                  }`}
                  style={{
                    backgroundColor: active ? "var(--bg-surface-hover)" : "transparent",
                    color: "var(--text-primary)",
                  }}
                >
                  <Icon className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                  <span className="hidden md:inline truncate">{label}</span>
                </button>
              </li>
            );
          })}
        </ul>

        {/* Library */}
        <div>
          <p
            className="hidden md:block mb-1 px-2.5 text-[11px] font-semibold"
            style={{ color: "var(--text-secondary)" }}
          >
            Library
          </p>
          <ul className="space-y-0.5">
            {LIBRARY_ITEMS.map(({ id, label, icon: Icon }) => {
              const active = activeSection === id && !hasSearch;
              return (
                <li key={id}>
                  <button
                    type="button"
                    onClick={() => navigate(id)}
                    title={label}
                    aria-label={label}
                    className={`flex w-full items-center justify-center md:justify-start gap-2.5 rounded-lg px-2 md:px-2.5 py-1.5 text-[13px] transition-colors ${
                      active ? "font-semibold" : "font-medium hover:bg-[var(--bg-surface-hover)]/60"
                    }`}
                    style={{
                      backgroundColor: active ? "var(--bg-surface-hover)" : "transparent",
                      color: "var(--text-primary)",
                    }}
                  >
                    <Icon className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                    <span className="hidden md:inline truncate">{label}</span>
                  </button>
                </li>
              );
            })}
          </ul>
        </div>

        {pluginSidebarItems.length > 0 && (
          <div>
            <p
              className="hidden md:block mb-1 px-2.5 text-[11px] font-semibold"
              style={{ color: "var(--text-secondary)" }}
            >
              Plugins
            </p>
            <ul className="space-y-0.5">
              {pluginSidebarItems.map((item) => {
                const section = item.section as LibrarySection;
                const active = activeSection === section && !hasSearch;
                const PluginIcon = item.icon === "cloud" ? Cloud : Radio;
                return (
                  <li key={item.id}>
                    <button
                      type="button"
                      onClick={() => navigate(section)}
                      title={item.label}
                      aria-label={item.label}
                      className={`flex w-full items-center justify-center md:justify-start gap-2.5 rounded-lg px-2 md:px-2.5 py-1.5 text-[13px] transition-colors ${
                        active ? "font-semibold" : "font-medium hover:bg-[var(--bg-surface-hover)]/60"
                      }`}
                      style={{
                        backgroundColor: active ? "var(--bg-surface-hover)" : "transparent",
                        color: "var(--text-primary)",
                      }}
                    >
                      <PluginIcon className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                      <span className="hidden md:inline truncate">{item.label}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
          </div>
        )}

        {/* Playlists */}
        <div className="group/playlists hidden md:block">
          <div className="mb-1 flex items-center justify-between px-2.5">
            <p
              className="text-[11px] font-semibold"
              style={{ color: "var(--text-secondary)" }}
            >
              Playlists
            </p>
            <button
              type="button"
              onClick={() => setCreatingPlaylist((v) => !v)}
              title="New Playlist"
              className="rounded p-0.5 opacity-0 transition-opacity group-hover/playlists:opacity-75 hover:!opacity-100"
              style={{ color: "var(--text-secondary)" }}
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>

          {creatingPlaylist && (
            <form onSubmit={(e) => void handleCreatePlaylist(e)} className="mb-1.5 px-1">
              <input
                type="text"
                autoFocus
                value={newPlaylistName}
                onChange={(e) => setNewPlaylistName(e.target.value)}
                onBlur={() => {
                  if (!newPlaylistName.trim()) setCreatingPlaylist(false);
                }}
                onKeyDown={(e) => {
                  if (e.key === "Escape") {
                    setNewPlaylistName("");
                    setCreatingPlaylist(false);
                  }
                }}
                placeholder="Playlist name..."
                className="w-full rounded-md border px-2 py-1 text-xs outline-none focus:border-[var(--accent)]"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
            </form>
          )}

          <ul className="space-y-0.5">
            <li>
              <button
                type="button"
                onClick={() => navigate("playlists")}
                className={`flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-[13px] transition-colors ${
                  activeSection === "playlists" && !selectedPlaylist && !hasSearch
                    ? "font-semibold"
                    : "font-medium hover:bg-[var(--bg-surface-hover)]/60"
                }`}
                style={{
                  backgroundColor:
                    activeSection === "playlists" && !selectedPlaylist && !hasSearch
                      ? "var(--bg-surface-hover)"
                      : "transparent",
                  color: "var(--text-primary)",
                }}
              >
                <LayoutGrid className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                <span className="truncate">All Playlists</span>
              </button>
            </li>
            <li>
              <button
                type="button"
                onClick={() => navigate("favourites")}
                className={`flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-[13px] transition-colors ${
                  activeSection === "favourites" && !hasSearch
                    ? "font-semibold"
                    : "font-medium hover:bg-[var(--bg-surface-hover)]/60"
                }`}
                style={{
                  backgroundColor:
                    activeSection === "favourites" && !hasSearch
                      ? "var(--bg-surface-hover)"
                      : "transparent",
                  color: "var(--text-primary)",
                }}
              >
                <Heart className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                <span className="truncate">Favourite Songs</span>
              </button>
            </li>
            {playlists.map((pl) => {
              const active =
                activeSection === "playlists" &&
                selectedPlaylist?.playlist.id === pl.id &&
                !hasSearch;
              return (
                <li key={pl.id}>
                  <button
                    type="button"
                    onClick={() => handleOpenPlaylist(pl.id)}
                    className={`flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-[13px] transition-colors ${
                      active ? "font-semibold" : "font-medium hover:bg-[var(--bg-surface-hover)]/60"
                    }`}
                    style={{
                      backgroundColor: active ? "var(--bg-surface-hover)" : "transparent",
                      color: "var(--text-primary)",
                    }}
                  >
                    <ListMusic className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
                    <span className="truncate">{pl.name}</span>
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      </nav>

      {/* Bottom Footer */}
      <div
        className="mt-2 border-t pt-2"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        {scanning && (
          <div
            className="mb-2 rounded-lg border px-2.5 py-1.5 text-[11px] tabular-nums"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-secondary)",
            }}
          >
            Scanning{scanProgress ? ` (${scanProgress.scanned}/${scanProgress.total})` : "..."}
          </div>
        )}

        <button
          type="button"
          onClick={() => navigate("settings")}
          title="Settings"
          aria-label="Settings"
          className={`flex w-full items-center justify-center md:justify-start gap-2.5 rounded-lg px-2 md:px-2.5 py-1.5 text-[13px] transition-colors ${
            activeSection === "settings" && !hasSearch
              ? "font-semibold"
              : "font-medium hover:bg-[var(--bg-surface-hover)]/60"
          }`}
          style={{
            backgroundColor:
              activeSection === "settings" && !hasSearch
                ? "var(--bg-surface-hover)"
                : "transparent",
            color:
              activeSection === "settings" && !hasSearch
                ? "var(--text-primary)"
                : "var(--text-secondary)",
          }}
        >
          <Settings className="h-4 w-4 shrink-0" />
          <span className="hidden md:inline">Settings</span>
        </button>
      </div>
    </aside>
  );
}
