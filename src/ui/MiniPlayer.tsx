import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useMemo, useRef, useState } from "react";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import type { LyricsResult } from "../core/types";
import { CoverArt } from "./CoverArt";
import { Slider } from "./CustomControls";

export function MiniPlayer() {
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const lastTickPerfMs = usePlayerStore((s) => s.lastTickPerfMs);
  const playbackSpeed = usePlayerStore((s) => s.playbackSpeed);
  const volume = usePlayerStore((s) => s.volume);
  const miniAlwaysOnTop = usePlayerStore((s) => s.miniAlwaysOnTop);
  const miniLyricsOpen = usePlayerStore((s) => s.miniLyricsOpen);

  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const seekMs = usePlayerStore((s) => s.seekMs);
  const setVolume = usePlayerStore((s) => s.setVolume);
  const toggleMiniPlayer = usePlayerStore((s) => s.toggleMiniPlayer);
  const toggleMiniAlwaysOnTop = usePlayerStore((s) => s.toggleMiniAlwaysOnTop);
  const toggleMiniLyrics = usePlayerStore((s) => s.toggleMiniLyrics);

  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const getLyrics = useLibraryStore((s) => s.getLyrics);

  const [displayPos, setDisplayPos] = useState(positionMs);
  const [scrubValue, setScrubValue] = useState<number | null>(null);
  const [lyrics, setLyrics] = useState<LyricsResult | null>(null);
  const lineRefs = useRef<Map<number, HTMLButtonElement>>(new Map());

  useEffect(() => {
    if (!isPlaying) {
      setDisplayPos(positionMs);
      return;
    }
    let rafId = 0;
    const step = () => {
      const elapsed = (performance.now() - lastTickPerfMs) * playbackSpeed;
      const estimated = Math.min(durationMs || positionMs, positionMs + Math.max(0, elapsed));
      setDisplayPos(estimated);
      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
    return () => cancelAnimationFrame(rafId);
  }, [isPlaying, positionMs, durationMs, lastTickPerfMs, playbackSpeed]);

  useEffect(() => {
    if (!miniLyricsOpen || !currentTrack) return;
    let active = true;
    void getLyrics(currentTrack.id).then((res) => {
      if (active) setLyrics(res);
    });
    return () => {
      active = false;
    };
  }, [miniLyricsOpen, currentTrack?.id, getLyrics]);

  const effectivePos = scrubValue !== null ? scrubValue : displayPos;

  const activeLineIndex = useMemo(() => {
    if (!lyrics || !lyrics.synced) return -1;
    const offset = lyrics.offset_ms ?? 0;
    const adjusted = effectivePos + offset;
    let idx = -1;
    for (let i = 0; i < lyrics.lines.length; i++) {
      const t = lyrics.lines[i].time_ms;
      if (t !== null && t <= adjusted + 120) idx = i;
      else if (t !== null && t > adjusted + 120) break;
    }
    return idx;
  }, [lyrics, effectivePos]);

  useEffect(() => {
    if (!miniLyricsOpen || activeLineIndex < 0) return;
    lineRefs.current.get(activeLineIndex)?.scrollIntoView({ behavior: "smooth", block: "center" });
  }, [miniLyricsOpen, activeLineIndex]);

  const win = getCurrentWindow();

  return (
    <div
      className="group/mini relative flex h-screen w-screen flex-col justify-between overflow-hidden select-none"
      style={{
        backgroundColor: "var(--bg-canvas)",
        color: "var(--text-primary)",
      }}
    >
      {/* Subtle blurred cover backdrop */}
      {currentTrack?.cover_hash && (
        <div className="pointer-events-none absolute inset-0 -z-10 overflow-hidden">
          <div className="absolute -inset-6 opacity-25 blur-2xl saturate-150">
            <CoverArt
              hash={currentTrack.cover_hash}
              alt=""
              size={300}
              className="h-full w-full object-cover"
            />
          </div>
          <div
            className="absolute inset-0"
            style={{ backgroundColor: "color-mix(in srgb, var(--bg-canvas) 76%, transparent)" }}
          />
        </div>
      )}

      {/* Top draggable chrome */}
      <div
        data-tauri-drag-region
        className="flex h-8 shrink-0 items-center justify-between border-b px-2.5"
        style={{
          backgroundColor: "color-mix(in srgb, var(--bg-sidebar) 82%, transparent)",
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
            tonedeaf mini
          </span>
        </div>

        <div className="flex items-center gap-0.5">
          <div className="flex items-center gap-0.5 opacity-0 transition-opacity group-hover/mini:opacity-100 focus-within:opacity-100">
            <button
              type="button"
              onClick={toggleMiniLyrics}
              title="Toggle Lyrics (Ctrl+L)"
              className="rounded px-2 py-1 text-[11px] font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
              style={{
                color: miniLyricsOpen ? "var(--accent)" : "var(--text-secondary)",
                backgroundColor: miniLyricsOpen ? "var(--accent-soft)" : undefined,
              }}
            >
              Lyrics
            </button>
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
          </div>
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
      <div className="flex min-h-0 flex-1 flex-col justify-center gap-2.5 px-3.5 py-2.5">
        {miniLyricsOpen ? (
          <div
            className="min-h-0 flex-1 overflow-y-auto rounded-lg border px-2.5 py-2"
            style={{
              backgroundColor: "color-mix(in srgb, var(--bg-surface) 75%, transparent)",
              borderColor: "var(--border-subtle)",
            }}
          >
            {!currentTrack ? (
              <p className="py-4 text-center text-xs" style={{ color: "var(--text-secondary)" }}>
                Play a track to see lyrics.
              </p>
            ) : !lyrics || lyrics.lines.length === 0 ? (
              <p className="py-4 text-center text-xs" style={{ color: "var(--text-secondary)" }}>
                No local lyrics found for this track.
              </p>
            ) : (
              <div className="space-y-1">
                {lyrics.lines.map((line, idx) => {
                  const isActive = idx === activeLineIndex;
                  const canSeek = lyrics.synced && line.time_ms !== null;
                  const offset = lyrics.offset_ms ?? 0;
                  return (
                    <button
                      key={`${idx}-${line.time_ms ?? "plain"}`}
                      ref={(el) => {
                        if (el) lineRefs.current.set(idx, el);
                        else lineRefs.current.delete(idx);
                      }}
                      type="button"
                      disabled={!canSeek}
                      onClick={() => {
                        if (line.time_ms !== null) {
                          void seekMs(Math.max(0, line.time_ms - offset));
                        }
                      }}
                      className="block w-full truncate rounded px-1.5 py-0.5 text-left text-xs transition-opacity"
                      style={{
                        color: isActive ? "var(--text-primary)" : "var(--text-secondary)",
                        fontWeight: isActive ? 700 : 400,
                        opacity: lyrics.synced ? (isActive ? 1 : 0.45) : 0.9,
                      }}
                    >
                      {line.text || "♪"}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        ) : (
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
        )}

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
