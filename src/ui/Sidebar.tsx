import {
  Disc3,
  Heart,
  History,
  Home,
  ListMusic,
  Mic2,
  Music,
  Settings,
} from "lucide-react";
import { useEffect } from "react";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import type { LibrarySection } from "../core/types";

const LIBRARY_ITEMS: { id: LibrarySection; label: string; icon: typeof Disc3 }[] = [
  { id: "home", label: "Home", icon: Home },
  { id: "albums", label: "Albums", icon: Disc3 },
  { id: "artists", label: "Artists", icon: Mic2 },
  { id: "tracks", label: "Tracks", icon: Music },
];

const COLLECTION_ITEMS: { id: LibrarySection; label: string; icon: typeof Heart }[] = [
  { id: "favourites", label: "Favourites", icon: Heart },
  { id: "history", label: "History", icon: History },
  { id: "playlists", label: "Playlists", icon: ListMusic },
];

export function Sidebar() {
  const activeSection = usePlayerStore((s) => s.activeSection);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const searchQuery = usePlayerStore((s) => s.searchQuery);
  const setSearchQuery = usePlayerStore((s) => s.setSearchQuery);
  const closeAlbum = useLibraryStore((s) => s.closeAlbum);
  const closePlaylist = useLibraryStore((s) => s.closePlaylist);
  const runSearch = useLibraryStore((s) => s.runSearch);
  const scanning = useLibraryStore((s) => s.scanning);
  const scanProgress = useLibraryStore((s) => s.scanProgress);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void runSearch(searchQuery);
    }, 150);
    return () => window.clearTimeout(timer);
  }, [searchQuery, runSearch]);

  const navigate = (section: LibrarySection) => {
    setSearchQuery("");
    if (section === "albums") closeAlbum();
    if (section === "playlists") closePlaylist();
    setActiveSection(section);
  };

  return (
    <aside
      className="flex h-full w-56 shrink-0 flex-col border-r px-3 py-4 select-none"
      style={{
        backgroundColor: "var(--bg-sidebar)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <nav className="flex-1 space-y-5 overflow-y-auto">
        <div>
          <p
            className="mb-1.5 px-2 text-[11px] font-semibold tracking-wider uppercase"
            style={{ color: "var(--text-secondary)" }}
          >
            Library
          </p>
          <ul className="space-y-0.5">
            {LIBRARY_ITEMS.map(({ id, label, icon: Icon }) => {
              const active = activeSection === id && !searchQuery.trim();
              return (
                <li key={id}>
                  <button
                    type="button"
                    onClick={() => navigate(id)}
                    className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-sm font-medium transition-colors"
                    style={{
                      backgroundColor: active ? "var(--accent-soft)" : "transparent",
                      color: active ? "var(--accent)" : "var(--text-primary)",
                    }}
                  >
                    <Icon className="h-4 w-4" />
                    {label}
                  </button>
                </li>
              );
            })}
          </ul>
        </div>

        <div>
          <p
            className="mb-1.5 px-2 text-[11px] font-semibold tracking-wider uppercase"
            style={{ color: "var(--text-secondary)" }}
          >
            Collection
          </p>
          <ul className="space-y-0.5">
            {COLLECTION_ITEMS.map(({ id, label, icon: Icon }) => {
              const active = activeSection === id && !searchQuery.trim();
              return (
                <li key={id}>
                  <button
                    type="button"
                    onClick={() => navigate(id)}
                    className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-sm font-medium transition-colors"
                    style={{
                      backgroundColor: active ? "var(--accent-soft)" : "transparent",
                      color: active ? "var(--accent)" : "var(--text-primary)",
                    }}
                  >
                    <Icon className="h-4 w-4" />
                    {label}
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      </nav>

      {scanning && (
        <div
          className="mb-2 rounded-lg border px-2.5 py-2 text-[11px]"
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
        className="mt-2 flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-sm font-medium transition-colors"
        style={{
          backgroundColor:
            activeSection === "settings" && !searchQuery.trim()
              ? "var(--accent-soft)"
              : "transparent",
          color:
            activeSection === "settings" && !searchQuery.trim()
              ? "var(--accent)"
              : "var(--text-secondary)",
        }}
      >
        <Settings className="h-4 w-4" />
        Settings
      </button>
    </aside>
  );
}
