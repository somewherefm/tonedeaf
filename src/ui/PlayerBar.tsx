import {
  ListOrdered,
  Maximize2,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Volume2,
} from "lucide-react";
import { useEffect, useState } from "react";
import { formatDurationMs } from "../core/format";
import { usePlayerStore } from "../core/playerStore";
import { CoverArt } from "./CoverArt";
import { Slider } from "./CustomControls";
import { EqualizerPopover } from "./EqualizerPopover";

export function PlayerBar() {
  const status = usePlayerStore((s) => s.status);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const lastTickPerfMs = usePlayerStore((s) => s.lastTickPerfMs);
  const volume = usePlayerStore((s) => s.volume);
  const queueOpen = usePlayerStore((s) => s.queueOpen);
  const eqOpen = usePlayerStore((s) => s.eqOpen);
  const eqEnabled = usePlayerStore((s) => s.eqEnabled);
  const shuffleEnabled = usePlayerStore((s) => s.shuffleEnabled);
  const repeatMode = usePlayerStore((s) => s.repeatMode);
  const queueCount = usePlayerStore((s) => s.queueSnapshot.items.length);

  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const toggleShuffle = usePlayerStore((s) => s.toggleShuffle);
  const cycleRepeat = usePlayerStore((s) => s.cycleRepeat);
  const seekMs = usePlayerStore((s) => s.seekMs);
  const toggleQueue = usePlayerStore((s) => s.toggleQueue);
  const toggleEq = usePlayerStore((s) => s.toggleEq);
  const toggleNowPlaying = usePlayerStore((s) => s.toggleNowPlaying);
  const setVolume = usePlayerStore((s) => s.setVolume);

  const [draggingMs, setDraggingMs] = useState<number | null>(null);
  const [displayMs, setDisplayMs] = useState(0);

  // 60fps scrubber interpolation between 5 Hz backend position ticks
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
      const elapsed = performance.now() - lastTickPerfMs;
      const interpolated =
        durationMs > 0
          ? Math.min(durationMs, positionMs + elapsed)
          : positionMs + elapsed;
      setDisplayMs(interpolated);
      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
    return () => cancelAnimationFrame(rafId);
  }, [status, positionMs, durationMs, lastTickPerfMs, draggingMs]);

  const effectivePos = draggingMs ?? displayMs;
  const maxMs = Math.max(durationMs, 1);

  return (
    <footer
      className="relative flex h-20 shrink-0 items-center justify-between border-t px-4 select-none"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <EqualizerPopover />
      {/* Left: Track info */}
      <div className="flex w-72 min-w-0 items-center gap-3">
        <button
          type="button"
          onClick={toggleNowPlaying}
          title="Expand Now Playing"
          className="group relative h-12 w-12 shrink-0 overflow-hidden rounded-lg border"
          style={{
            backgroundColor: "var(--bg-sidebar)",
            borderColor: "var(--border-subtle)",
          }}
        >
          {currentTrack ? (
            <CoverArt hash={currentTrack.cover_hash} alt={currentTrack.album} size={300} />
          ) : (
            <div className="flex h-full w-full items-center justify-center">
              <Maximize2 className="h-4 w-4 opacity-40" />
            </div>
          )}
        </button>
        <div className="min-w-0">
          <p className="truncate text-sm font-medium">
            {currentTrack?.title ?? "Nothing Playing"}
          </p>
          <p className="truncate text-xs" style={{ color: "var(--text-secondary)" }}>
            {currentTrack ? `${currentTrack.artist} · ${currentTrack.album}` : "Select a track to play"}
          </p>
        </div>
      </div>

      {/* Center: Transport & Scrubber */}
      <div className="flex max-w-md flex-1 flex-col items-center gap-1.5 px-6">
        <div className="flex items-center gap-4">
          <button
            type="button"
            onClick={() => void toggleShuffle()}
            title={shuffleEnabled ? "Shuffle On" : "Shuffle Off"}
            className="transition-opacity hover:opacity-100"
            style={{
              color: shuffleEnabled ? "var(--accent)" : "var(--text-secondary)",
              opacity: shuffleEnabled ? 1 : 0.7,
            }}
          >
            <Shuffle className="h-4 w-4" />
          </button>

          <button
            type="button"
            disabled={queueCount === 0}
            onClick={() => void playPrev()}
            className="opacity-80 hover:opacity-100 disabled:opacity-30"
            title="Previous"
          >
            <SkipBack className="h-4 w-4" />
          </button>

          <button
            type="button"
            onClick={() => void togglePlayPause()}
            disabled={!currentTrack}
            className="flex h-8 w-8 items-center justify-center rounded-full transition-transform active:scale-95 disabled:opacity-40"
            style={{ backgroundColor: "var(--text-primary)", color: "var(--bg-surface)" }}
            title={isPlaying ? "Pause (Space)" : "Play (Space)"}
          >
            {isPlaying ? <Pause className="h-4 w-4" /> : <Play className="h-4 w-4 translate-x-0.5" />}
          </button>

          <button
            type="button"
            disabled={queueCount === 0}
            onClick={() => void playNext()}
            className="opacity-80 hover:opacity-100 disabled:opacity-30"
            title="Next"
          >
            <SkipForward className="h-4 w-4" />
          </button>

          <button
            type="button"
            onClick={() => void cycleRepeat()}
            title={`Repeat: ${repeatMode}`}
            className="transition-opacity hover:opacity-100"
            style={{
              color: repeatMode !== "off" ? "var(--accent)" : "var(--text-secondary)",
              opacity: repeatMode !== "off" ? 1 : 0.7,
            }}
          >
            {repeatMode === "one" ? <Repeat1 className="h-4 w-4" /> : <Repeat className="h-4 w-4" />}
          </button>
        </div>

        <div
          className="flex w-full items-center gap-2 text-[11px] tabular-nums"
          style={{ color: "var(--text-secondary)" }}
        >
          <span className="w-10 text-right">{formatDurationMs(effectivePos)}</span>
          <Slider
            min={0}
            max={maxMs}
            step={100}
            disabled={!currentTrack || durationMs === 0}
            value={Math.min(effectivePos, maxMs)}
            ariaLabel="Seek position"
            onChange={(v) => setDraggingMs(v)}
            onChangeEnd={(v) => {
              setDraggingMs(null);
              void seekMs(v);
            }}
            className="flex-1"
          />
          <span className="w-10">{formatDurationMs(durationMs)}</span>
        </div>
      </div>

      {/* Right: Volume, EQ & Queue */}
      <div className="flex w-72 items-center justify-end gap-2">
        <div className="mr-1 flex items-center gap-2">
          <Volume2 className="h-4 w-4 shrink-0" style={{ color: "var(--text-secondary)" }} />
          <div className="w-24">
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
        <button
          type="button"
          onClick={toggleEq}
          title="Equalizer"
          className="rounded-lg p-2 transition-colors"
          style={{
            backgroundColor: eqOpen || eqEnabled ? "var(--accent-soft)" : "transparent",
            color: eqOpen || eqEnabled ? "var(--accent)" : "var(--text-secondary)",
          }}
        >
          <SlidersHorizontal className="h-4 w-4" />
        </button>
        <button
          type="button"
          onClick={toggleQueue}
          title="Toggle Queue"
          className="rounded-lg p-2 transition-colors"
          style={{
            backgroundColor: queueOpen ? "var(--accent-soft)" : "transparent",
            color: queueOpen ? "var(--accent)" : "var(--text-secondary)",
          }}
        >
          <ListOrdered className="h-4 w-4" />
        </button>
      </div>
    </footer>
  );
}
