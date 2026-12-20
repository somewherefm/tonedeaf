import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { useLibraryStore } from "../core/libraryStore";

export function TitleBar() {
  const scanning = useLibraryStore((s) => s.scanning);
  const scanProgress = useLibraryStore((s) => s.scanProgress);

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
      className="flex h-8 shrink-0 select-none items-center"
    >
      {/* Left sidebar cap */}
      <div
        data-tauri-drag-region
        className="flex h-full w-16 md:w-60 shrink-0 items-center border-r px-3 transition-[width] duration-150"
        style={{
          backgroundColor: "var(--bg-sidebar)",
          borderColor: "var(--border-subtle)",
        }}
      >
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

      {/* Right drag bar + quiet Mini & Windows 11 caption controls */}
      <div
        data-tauri-drag-region
        className="flex h-full flex-1 items-center justify-end"
        style={{ backgroundColor: "var(--bg-canvas)" }}
      >
        <div
          className="flex h-full items-center"
          onDoubleClick={(e) => e.stopPropagation()}
        >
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
      </div>
    </header>
  );
}
