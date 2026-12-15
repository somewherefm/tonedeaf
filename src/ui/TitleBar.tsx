import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";

export function TitleBar() {
  const searchQuery = usePlayerStore((s) => s.searchQuery);
  const setSearchQuery = usePlayerStore((s) => s.setSearchQuery);
  const toggleMiniPlayer = usePlayerStore((s) => s.toggleMiniPlayer);
  const scanning = useLibraryStore((s) => s.scanning);
  const scanProgress = useLibraryStore((s) => s.scanProgress);

  const [maximized, setMaximized] = useState(false);
  const searchInputRef = useRef<HTMLInputElement>(null);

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

  const win = getCurrentWindow();

  return (
    <header
      data-tauri-drag-region
      onDoubleClick={() => void win.toggleMaximize()}
      className="flex h-9 shrink-0 select-none items-center justify-between border-b pl-3 pr-0"
      style={{
        backgroundColor: "var(--bg-sidebar)",
        borderColor: "var(--border-subtle)",
      }}
    >
      {/* Left: Brand & live scan indicator */}
      <div
        data-tauri-drag-region
        className="flex min-w-[180px] items-center gap-2.5"
      >
        <div
          data-tauri-drag-region
          className="flex h-5 w-5 items-center justify-center rounded-md text-[11px] font-bold"
          style={{
            backgroundColor: "var(--accent)",
            color: "#ffffff",
          }}
        >
          T
        </div>
        <span
          data-tauri-drag-region
          className="text-xs font-semibold tracking-tight"
          style={{ color: "var(--text-primary)" }}
        >
          Tonedeaf
        </span>
        {scanning && (
          <span
            className="rounded-full px-2 py-0.5 text-[10px] font-medium tabular-nums"
            style={{
              backgroundColor: "var(--accent-soft)",
              color: "var(--accent)",
            }}
          >
            Scanning {scanProgress?.scanned ?? 0}
          </span>
        )}
      </div>

      {/* Center: Integrated global search */}
      <div
        className="mx-3 flex w-full max-w-md items-center"
        onDoubleClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex w-full items-center gap-2 rounded-lg border px-2.5 py-1 transition-colors focus-within:border-[var(--accent)]"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <svg
            viewBox="0 0 24 24"
            className="h-3.5 w-3.5 shrink-0"
            fill="none"
            stroke="currentColor"
            strokeWidth={2}
            strokeLinecap="round"
            strokeLinejoin="round"
            style={{ color: "var(--text-secondary)" }}
          >
            <circle cx="11" cy="11" r="8" />
            <path d="m21 21-4.3-4.3" />
          </svg>
          <input
            ref={searchInputRef}
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search albums, artists, tracks... (Ctrl+K)"
            className="w-full bg-transparent text-xs outline-none placeholder:text-[var(--text-secondary)]"
            style={{ color: "var(--text-primary)" }}
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => setSearchQuery("")}
              className="rounded px-1 text-[11px] leading-none transition-colors hover:bg-[var(--bg-surface-hover)]"
              style={{ color: "var(--text-secondary)" }}
              title="Clear search"
            >
              ×
            </button>
          )}
        </div>
      </div>

      {/* Right: Mini-player & Windows 11 caption controls */}
      <div
        className="flex h-full items-center"
        onDoubleClick={(e) => e.stopPropagation()}
      >
        <button
          type="button"
          onClick={toggleMiniPlayer}
          title="Switch to Mini-Player"
          className="flex h-full items-center gap-1.5 px-2.5 text-[11px] font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
          style={{ color: "var(--text-secondary)" }}
        >
          <svg
            viewBox="0 0 24 24"
            className="h-3.5 w-3.5"
            fill="none"
            stroke="currentColor"
            strokeWidth={1.8}
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <rect x="3" y="4" width="18" height="16" rx="2" />
            <rect x="11" y="11" width="8" height="7" rx="1" fill="currentColor" fillOpacity={0.25} />
          </svg>
          <span className="hidden sm:inline">Mini</span>
        </button>

        <button
          type="button"
          onClick={() => void win.minimize()}
          aria-label="Minimize window"
          className="flex h-full w-11 items-center justify-center transition-colors hover:bg-[var(--bg-surface-hover)]"
          style={{ color: "var(--text-primary)" }}
        >
          <svg viewBox="0 0 12 12" className="h-2.5 w-2.5" stroke="currentColor" strokeWidth={1.2}>
            <line x1="2" y1="6" x2="10" y2="6" />
          </svg>
        </button>

        <button
          type="button"
          onClick={() => void win.toggleMaximize()}
          aria-label={maximized ? "Restore window" : "Maximize window"}
          className="flex h-full w-11 items-center justify-center transition-colors hover:bg-[var(--bg-surface-hover)]"
          style={{ color: "var(--text-primary)" }}
        >
          {maximized ? (
            <svg viewBox="0 0 12 12" className="h-2.5 w-2.5" fill="none" stroke="currentColor" strokeWidth={1.1}>
              <rect x="2" y="4" width="6" height="6" />
              <path d="M4 4V2h6v6H8" />
            </svg>
          ) : (
            <svg viewBox="0 0 12 12" className="h-2.5 w-2.5" fill="none" stroke="currentColor" strokeWidth={1.1}>
              <rect x="2" y="2" width="8" height="8" />
            </svg>
          )}
        </button>

        <button
          type="button"
          onClick={() => void win.close()}
          aria-label="Close window"
          className="flex h-full w-11 items-center justify-center transition-colors hover:bg-[#e81123] hover:text-white"
          style={{ color: "var(--text-primary)" }}
        >
          <svg viewBox="0 0 12 12" className="h-2.5 w-2.5" stroke="currentColor" strokeWidth={1.3}>
            <line x1="2.5" y1="2.5" x2="9.5" y2="9.5" />
            <line x1="9.5" y1="2.5" x2="2.5" y2="9.5" />
          </svg>
        </button>
      </div>
    </header>
  );
}
