import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { CoverArt } from "./CoverArt";
import { Slider } from "./CustomControls";

export function MiniPlayer() {
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const lastTickPerfMs = usePlayerStore((s) => s.lastTickPerfMs);
  const volume = usePlayerStore((s) => s.volume);
  const miniAlwaysOnTop = usePlayerStore((s) => s.miniAlwaysOnTop);

  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const seekMs = usePlayerStore((s) => s.seekMs);
  const setVolume = usePlayerStore((s) => s.setVolume);
  const toggleMiniPlayer = usePlayerStore((s) => s.toggleMiniPlayer);
  const toggleMiniAlwaysOnTop = usePlayerStore((s) => s.toggleMiniAlwaysOnTop);

  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);

  const [displayPos, setDisplayPos] = useState(positionMs);
  const [scrubValue, setScrubValue] = useState<number | null>(null);

  useEffect(() => {
    if (!isPlaying) {
      setDisplayPos(positionMs);
      return;
    }
    let rafId = 0;
    const step = () => {
      const elapsed = performance.now() - lastTickPerfMs;
      const estimated = Math.min(durationMs || positionMs, positionMs + Math.max(0, elapsed));
      setDisplayPos(estimated);
      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
    return () => cancelAnimationFrame(rafId);
  }, [isPlaying, positionMs, durationMs, lastTickPerfMs]);

  const effectivePos = scrubValue !== null ? scrubValue : displayPos;
  const win = getCurrentWindow();

  return (
    <div
      className="flex h-screen w-screen flex-col justify-between overflow-hidden select-none"
      style={{
        backgroundColor: "var(--bg-canvas)",
        color: "var(--text-primary)",
      }}
    >
      {/* Top draggable chrome */}
      <div
        data-tauri-drag-region
        className="flex h-8 shrink-0 items-center justify-between border-b px-2.5"
        style={{
          backgroundColor: "var(--bg-sidebar)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div data-tauri-drag-region className="flex items-center gap-2">
          <span
            data-tauri-drag-region
            className="h-2 w-2 rounded-full"
            style={{ backgroundColor: isPlaying ? "var(--accent)" : "var(--text-secondary)" }}
          />
          <span
            data-tauri-drag-region
            className="text-[11px] font-semibold tracking-tight"
            style={{ color: "var(--text-secondary)" }}
          >
            Tonedeaf Mini
          </span>
        </div>

        <div className="flex items-center gap-0.5">
          <button
            type="button"
            onClick={toggleMiniAlwaysOnTop}
            title={miniAlwaysOnTop ? "Pinned on top (click to unpin)" : "Pin on top"}
            className="rounded px-2 py-1 text-[11px] font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
            style={{
              color: miniAlwaysOnTop ? "var(--accent)" : "var(--text-secondary)",
              backgroundColor: miniAlwaysOnTop ? "var(--accent-soft)" : undefined,
            }}
          >
            Pin
          </button>
          <button
            type="button"
            onClick={toggleMiniPlayer}
            title="Restore full window"
            className="rounded px-2 py-1 text-[11px] font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
            style={{ color: "var(--text-primary)" }}
          >
            Expand
          </button>
          <button
            type="button"
            onClick={() => void win.close()}
            aria-label="Close window"
            className="flex h-6 w-7 items-center justify-center rounded transition-colors hover:bg-[#e81123] hover:text-white"
            style={{ color: "var(--text-secondary)" }}
          >
            ×
          </button>
        </div>
      </div>

      {/* Main mini content */}
      <div className="flex flex-1 flex-col justify-center gap-2.5 px-3.5 py-2.5">
        <div className="flex items-center gap-3">
          <CoverArt
            hash={currentTrack?.cover_hash ?? null}
            size={300}
            alt={currentTrack?.album ?? "Cover"}
            className="h-14 w-14 shrink-0 rounded-lg shadow-md"
          />

          <div className="min-w-0 flex-1">
            <div className="truncate text-sm font-semibold leading-tight">
              {currentTrack ? currentTrack.title : "Nothing playing"}
            </div>
            <div
              className="mt-0.5 truncate text-xs"
              style={{ color: "var(--text-secondary)" }}
            >
              {currentTrack ? `${currentTrack.artist} · ${currentTrack.album}` : "Pick a track to listen"}
            </div>
          </div>

          {currentTrack && (
            <button
              type="button"
              onClick={() => void toggleFavourite(currentTrack.id)}
              title={currentTrack.is_favourite ? "Remove from Favourites" : "Add to Favourites"}
              className="shrink-0 rounded-md p-1.5 transition-colors hover:bg-[var(--bg-surface-hover)]"
              style={{
                color: currentTrack.is_favourite ? "var(--accent)" : "var(--text-secondary)",
              }}
            >
              <svg
                viewBox="0 0 24 24"
                className="h-4 w-4"
                fill={currentTrack.is_favourite ? "currentColor" : "none"}
                stroke="currentColor"
                strokeWidth={2}
              >
                <path d="M12 21s-7-4.5-9.2-8.7C1 8.8 3.2 5 7 5c2.2 0 3.8 1.2 5 2.7C13.2 6.2 14.8 5 17 5c3.8 0 6 3.8 4.2 7.3C19 16.5 12 21 12 21z" />
              </svg>
            </button>
          )}
        </div>

        {/* Scrubber */}
        <div className="flex items-center gap-2">
          <span
            className="w-9 text-right text-[10px] tabular-nums"
            style={{ color: "var(--text-secondary)" }}
          >
            {formatDurationMs(effectivePos)}
          </span>
          <Slider
            min={0}
            max={Math.max(1, durationMs)}
            value={Math.min(effectivePos, Math.max(1, durationMs))}
            disabled={!currentTrack}
            ariaLabel="Seek position"
            onChange={(v) => setScrubValue(v)}
            onChangeEnd={(v) => {
              setScrubValue(null);
              void seekMs(v);
            }}
          />
          <span
            className="w-9 text-[10px] tabular-nums"
            style={{ color: "var(--text-secondary)" }}
          >
            {formatDurationMs(durationMs)}
          </span>
        </div>

        {/* Transport & Volume */}
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => void playPrev()}
              disabled={!currentTrack}
              aria-label="Previous track"
              className="flex h-8 w-8 items-center justify-center rounded-full transition-colors hover:bg-[var(--bg-surface-hover)] disabled:opacity-40"
            >
              <svg viewBox="0 0 24 24" className="h-4 w-4" fill="currentColor">
                <path d="M6 5h2v14H6zm3.5 7 9.5 6V6z" />
              </svg>
            </button>

            <button
              type="button"
              onClick={() => void togglePlayPause()}
              disabled={!currentTrack}
              aria-label={isPlaying ? "Pause" : "Play"}
              className="flex h-8 w-8 items-center justify-center rounded-full text-white transition-transform active:scale-95 disabled:opacity-40"
              style={{ backgroundColor: "var(--accent)" }}
            >
              {isPlaying ? (
                <svg viewBox="0 0 24 24" className="h-4 w-4" fill="currentColor">
                  <path d="M6 5h4v14H6zm8 0h4v14h-4z" />
                </svg>
              ) : (
                <svg viewBox="0 0 24 24" className="h-4 w-4 translate-x-[1px]" fill="currentColor">
                  <path d="M8 5v14l11-7z" />
                </svg>
              )}
            </button>

            <button
              type="button"
              onClick={() => void playNext()}
              disabled={!currentTrack}
              aria-label="Next track"
              className="flex h-8 w-8 items-center justify-center rounded-full transition-colors hover:bg-[var(--bg-surface-hover)] disabled:opacity-40"
            >
              <svg viewBox="0 0 24 24" className="h-4 w-4" fill="currentColor">
                <path d="M16 5h2v14h-2zM5 18l9.5-6L5 6z" />
              </svg>
            </button>
          </div>

          <div className="flex w-28 items-center gap-1.5">
            <svg
              viewBox="0 0 24 24"
              className="h-3.5 w-3.5 shrink-0"
              fill="none"
              stroke="currentColor"
              strokeWidth={2}
              style={{ color: "var(--text-secondary)" }}
            >
              <path d="M11 5L6 9H2v6h4l5 4V5z" />
              <path d="M15.5 8.5a5 5 0 0 1 0 7" />
            </svg>
            <Slider
              min={0}
              max={1}
              step={0.01}
              value={volume}
              ariaLabel="Volume"
              onChange={(v) => void setVolume(v)}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
