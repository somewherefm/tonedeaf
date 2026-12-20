import {
  GripVertical,
  Maximize2,
  MessageSquareQuote,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { attemptedAutoFetchIds } from "../core/lyricsCache";
import { usePlayerStore } from "../core/playerStore";
import type { LyricsResult } from "../core/types";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";

export function QueueDrawer() {
  const queueOpen = usePlayerStore((s) => s.queueOpen);
  const rightDrawerTab = usePlayerStore((s) => s.rightDrawerTab);
  const setRightDrawerTab = usePlayerStore((s) => s.setRightDrawerTab);
  const queueSnapshot = usePlayerStore((s) => s.queueSnapshot);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const status = usePlayerStore((s) => s.status);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const lastTickPerfMs = usePlayerStore((s) => s.lastTickPerfMs);
  const playbackSpeed = usePlayerStore((s) => s.playbackSpeed);
  const autoMixEnabled = usePlayerStore((s) => s.autoMixEnabled);

  const setAudioPrefs = usePlayerStore((s) => s.setAudioPrefs);
  const toggleQueue = usePlayerStore((s) => s.toggleQueue);
  const toggleNowPlaying = usePlayerStore((s) => s.toggleNowPlaying);
  const seekMs = usePlayerStore((s) => s.seekMs);
  const queuePlayAt = usePlayerStore((s) => s.queuePlayAt);
  const queueRemove = usePlayerStore((s) => s.queueRemove);
  const queueMove = usePlayerStore((s) => s.queueMove);
  const queueClear = usePlayerStore((s) => s.queueClear);
  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);

  const getLyrics = useLibraryStore((s) => s.getLyrics);
  const fetchOnlineLyrics = useLibraryStore((s) => s.fetchOnlineLyrics);
  const setLyricsOffset = useLibraryStore((s) => s.setLyricsOffset);

  const [dragFromPos, setDragFromPos] = useState<number | null>(null);
  const [hoverPos, setHoverPos] = useState<number | null>(null);
  const rowRefs = useRef<Map<number, HTMLLIElement>>(new Map());

  const [displayMs, setDisplayMs] = useState(0);
  const [lyrics, setLyrics] = useState<LyricsResult | null>(null);
  const [lyricsOffsetMs, setLyricsOffsetMs] = useState(0);
  const [lyricsLoading, setLyricsLoading] = useState(false);
  const [lyricsFetchingOnline, setLyricsFetchingOnline] = useState(false);
  const [onlineNote, setOnlineNote] = useState<string | null>(null);
  const lyricLineRefs = useRef<Map<number, HTMLButtonElement>>(new Map());

  useEffect(() => {
    if (!queueOpen || rightDrawerTab !== "lyrics") return;
    if (status !== "playing") {
      setDisplayMs(positionMs);
      return;
    }
    let rafId = 0;
    const step = () => {
      const elapsed = (performance.now() - lastTickPerfMs) * playbackSpeed;
      setDisplayMs(
        durationMs > 0 ? Math.min(durationMs, positionMs + elapsed) : positionMs + elapsed
      );
      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
    return () => cancelAnimationFrame(rafId);
  }, [queueOpen, rightDrawerTab, status, positionMs, durationMs, lastTickPerfMs, playbackSpeed]);

  useEffect(() => {
    if (!queueOpen || rightDrawerTab !== "lyrics" || !currentTrack) return;
    let active = true;
    const trackId = currentTrack.id;
    setLyricsLoading(true);
    setOnlineNote(null);

    void (async () => {
      try {
        const local = await getLyrics(trackId);
        if (!active) return;
        if (local && local.lines.length > 0) {
          setLyrics(local);
          setLyricsOffsetMs(local.offset_ms ?? 0);
          setLyricsLoading(false);
          return;
        }

        setLyrics(null);
        setLyricsOffsetMs(0);
        setLyricsLoading(false);

        if (navigator.onLine && !attemptedAutoFetchIds.has(trackId)) {
          attemptedAutoFetchIds.add(trackId);
          setLyricsFetchingOnline(true);
          try {
            const online = await fetchOnlineLyrics(trackId);
            if (!active) return;
            if (online && online.lines.length > 0) {
              setLyrics(online);
              setLyricsOffsetMs(online.offset_ms ?? 0);
            } else {
              setOnlineNote("No lyrics found online.");
            }
          } catch {
            if (active) setOnlineNote("Could not reach LRCLIB.");
          } finally {
            if (active) setLyricsFetchingOnline(false);
          }
        }
      } catch {
        if (active) setLyricsLoading(false);
      }
    })();

    return () => {
      active = false;
    };
  }, [queueOpen, rightDrawerTab, currentTrack?.id, getLyrics, fetchOnlineLyrics]);

  const activeLineIndex = useMemo(() => {
    if (!lyrics || !lyrics.synced) return -1;
    const adjustedPos = displayMs + lyricsOffsetMs;
    let idx = -1;
    for (let i = 0; i < lyrics.lines.length; i++) {
      const t = lyrics.lines[i].time_ms;
      if (t !== null && t <= adjustedPos + 120) {
        idx = i;
      } else if (t !== null && t > adjustedPos + 120) {
        break;
      }
    }
    return idx;
  }, [lyrics, displayMs, lyricsOffsetMs]);

  useEffect(() => {
    if (!queueOpen || rightDrawerTab !== "lyrics" || activeLineIndex < 0) return;
    const el = lyricLineRefs.current.get(activeLineIndex);
    el?.scrollIntoView({ behavior: "smooth", block: "center" });
  }, [queueOpen, rightDrawerTab, activeLineIndex]);

  if (!queueOpen) return null;

  const { items, active_order, cursor, queue_source } = queueSnapshot;
  const orderedEntries = active_order
    .map((rawIdx, activePos) => ({ track: items[rawIdx], activePos }))
    .filter((e) => Boolean(e.track));

  const currentEntry = cursor !== null ? orderedEntries[cursor] ?? null : null;
  const upNextEntries =
    cursor !== null ? orderedEntries.slice(cursor + 1) : orderedEntries;

  const resolveDropTarget = (clientY: number): number | null => {
    for (const entry of upNextEntries) {
      const el = rowRefs.current.get(entry.activePos);
      if (!el) continue;
      const rect = el.getBoundingClientRect();
      if (clientY >= rect.top && clientY <= rect.bottom) {
        return entry.activePos;
      }
    }
    if (upNextEntries.length > 0) {
      const firstEl = rowRefs.current.get(upNextEntries[0].activePos);
      const lastEl = rowRefs.current.get(upNextEntries[upNextEntries.length - 1].activePos);
      if (firstEl && clientY < firstEl.getBoundingClientRect().top) {
        return upNextEntries[0].activePos;
      }
      if (lastEl && clientY > lastEl.getBoundingClientRect().bottom) {
        return upNextEntries[upNextEntries.length - 1].activePos;
      }
    }
    return null;
  };

  const handleGripPointerDown = (
    e: React.PointerEvent<HTMLButtonElement>,
    activePos: number
  ) => {
    e.preventDefault();
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragFromPos(activePos);
    setHoverPos(activePos);
  };

  const handleGripPointerMove = (e: React.PointerEvent<HTMLButtonElement>) => {
    if (dragFromPos === null) return;
    const target = resolveDropTarget(e.clientY);
    if (target !== null && target !== hoverPos) {
      setHoverPos(target);
    }
  };

  const handleGripPointerUp = (e: React.PointerEvent<HTMLButtonElement>) => {
    if (dragFromPos === null) return;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    const from = dragFromPos;
    const to = hoverPos ?? from;
    setDragFromPos(null);
    setHoverPos(null);
    if (from !== to) {
      void queueMove(from, to);
    }
  };

  const adjustOffset = (deltaMs: number) => {
    if (!currentTrack) return;
    const next = Math.max(-10_000, Math.min(10_000, lyricsOffsetMs + deltaMs));
    setLyricsOffsetMs(next);
    void setLyricsOffset(currentTrack.id, next);
  };

  const handleRetryFetchLyrics = async () => {
    if (!currentTrack || lyricsFetchingOnline) return;
    setLyricsFetchingOnline(true);
    setOnlineNote(null);
    try {
      const res = await fetchOnlineLyrics(currentTrack.id);
      if (res && res.lines.length > 0) {
        setLyrics(res);
        setLyricsOffsetMs(res.offset_ms ?? 0);
      } else {
        setOnlineNote("No lyrics found online.");
      }
    } catch {
      setOnlineNote("Could not reach LRCLIB.");
    } finally {
      setLyricsFetchingOnline(false);
    }
  };

  return (
    <aside
      data-slot="queue-drawer"
      className="animate-drawer-in flex h-full w-80 shrink-0 flex-col border-l select-none"
      style={{
        backgroundColor: "var(--bg-sidebar)",
        borderColor: "var(--border-subtle)",
      }}
    >
      {/* Header with segmented Playing Next | Lyrics pill */}
      <div
        className="flex items-center justify-between gap-2 border-b px-3 py-2.5"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div
          className="flex items-center rounded-lg border p-0.5 text-[11px] font-medium"
          style={{
            backgroundColor: "var(--bg-canvas)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <button
            type="button"
            onClick={() => setRightDrawerTab("queue")}
            className="rounded-md px-2.5 py-1 transition-colors"
            style={{
              backgroundColor: rightDrawerTab === "queue" ? "var(--bg-surface)" : "transparent",
              color:
                rightDrawerTab === "queue" ? "var(--text-primary)" : "var(--text-secondary)",
            }}
          >
            Playing Next
          </button>
          <button
            type="button"
            onClick={() => setRightDrawerTab("lyrics")}
            className="rounded-md px-2.5 py-1 transition-colors"
            style={{
              backgroundColor: rightDrawerTab === "lyrics" ? "var(--bg-surface)" : "transparent",
              color:
                rightDrawerTab === "lyrics" ? "var(--text-primary)" : "var(--text-secondary)",
            }}
          >
            Lyrics
          </button>
        </div>

        <div className="flex items-center gap-0.5">
          {rightDrawerTab === "queue" ? (
            <>
              <button
                type="button"
                onClick={() => void setAudioPrefs({ auto_mix_enabled: !autoMixEnabled })}
                className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-[10px] font-semibold transition-colors"
                style={{
                  backgroundColor: autoMixEnabled ? "var(--accent-soft)" : "transparent",
                  color: autoMixEnabled ? "var(--accent)" : "var(--text-secondary)",
                }}
                title="Automatically append shuffled library tracks when queue runs low"
              >
                <Sparkles className="h-3 w-3" />
                Mix
              </button>
              {orderedEntries.length > 0 && (
                <button
                  type="button"
                  onClick={() => void queueClear()}
                  className="rounded p-1.5 opacity-65 hover:opacity-100"
                  title="Clear Queue"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              )}
            </>
          ) : (
            <button
              type="button"
              onClick={() => {
                toggleQueue();
                toggleNowPlaying();
              }}
              className="rounded p-1.5 opacity-65 hover:opacity-100"
              title="Open Fullscreen Lyrics"
            >
              <Maximize2 className="h-3.5 w-3.5" />
            </button>
          )}
          <button
            type="button"
            onClick={toggleQueue}
            className="rounded p-1.5 opacity-70 hover:opacity-100"
            title="Close Drawer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      {rightDrawerTab === "queue" ? (
        <div className="flex-1 space-y-5 overflow-y-auto p-3">
          {queue_source && (
            <p className="px-2 text-[11px]" style={{ color: "var(--text-secondary)" }}>
              From {queue_source}
            </p>
          )}

          {orderedEntries.length === 0 ? (
            <p className="p-2 text-xs" style={{ color: "var(--text-secondary)" }}>
              Queue is empty. Play an album, playlist, or add tracks to queue.
            </p>
          ) : (
            <>
              {currentEntry && (
                <div>
                  <p
                    className="mb-1.5 px-2 text-[10px] font-semibold tracking-wider uppercase"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Now Playing
                  </p>
                  <div
                    onContextMenu={(e) => openTrackMenu(e, currentEntry.track)}
                    className="flex items-center gap-2.5 rounded-lg p-2"
                    style={{ backgroundColor: "var(--accent-soft)" }}
                  >
                    <div className="relative h-9 w-9 shrink-0 overflow-hidden rounded">
                      <CoverArt
                        hash={currentEntry.track.cover_hash}
                        alt={currentEntry.track.album}
                        size={300}
                      />
                      <div className="absolute inset-0 flex items-center justify-center bg-black/45">
                        <PlayingIndicator playing={isPlaying} />
                      </div>
                    </div>
                    <div className="min-w-0 flex-1">
                      <p
                        className="truncate text-xs font-semibold"
                        style={{ color: "var(--accent)" }}
                      >
                        {currentEntry.track.title}
                      </p>
                      <p className="truncate text-[11px]" style={{ color: "var(--text-secondary)" }}>
                        {currentEntry.track.artist}
                      </p>
                    </div>
                  </div>
                </div>
              )}

              <div>
                <p
                  className="mb-1.5 px-2 text-[10px] font-semibold tracking-wider uppercase"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Up Next ({upNextEntries.length})
                </p>

                {upNextEntries.length === 0 ? (
                  <p className="px-2 text-xs" style={{ color: "var(--text-secondary)" }}>
                    End of queue.
                  </p>
                ) : (
                  <ul className="space-y-0.5">
                    {upNextEntries.map(({ track, activePos }) => {
                      const isDragged = dragFromPos === activePos;
                      const isDropAbove =
                        dragFromPos !== null &&
                        hoverPos === activePos &&
                        dragFromPos > activePos;
                      const isDropBelow =
                        dragFromPos !== null &&
                        hoverPos === activePos &&
                        dragFromPos < activePos;

                      const showMixDivider =
                        queueSnapshot.mix_start_index != null &&
                        activePos === queueSnapshot.mix_start_index;

                      return (
                        <div key={`${track.id}-${activePos}`}>
                          {showMixDivider && (
                            <div className="my-2 flex items-center gap-2 px-2">
                              <span
                                className="h-px flex-1"
                                style={{ backgroundColor: "var(--border-subtle)" }}
                              />
                              <span
                                className="inline-flex items-center gap-1 text-[10px] font-semibold tracking-wider uppercase"
                                style={{ color: "var(--accent)" }}
                              >
                                <Sparkles className="h-2.5 w-2.5" />
                                Auto-Mix
                              </span>
                              <span
                                className="h-px flex-1"
                                style={{ backgroundColor: "var(--border-subtle)" }}
                              />
                            </div>
                          )}
                          <li
                            ref={(el) => {
                              if (el) rowRefs.current.set(activePos, el);
                              else rowRefs.current.delete(activePos);
                            }}
                            onClick={() => {
                              if (dragFromPos === null) {
                                void queuePlayAt(activePos);
                              }
                            }}
                            onContextMenu={(e) => openTrackMenu(e, track)}
                            className={`group relative flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 transition-colors hover:bg-[var(--bg-surface-hover)] ${
                              isDragged ? "opacity-45" : ""
                            }`}
                            style={{
                              boxShadow: isDropAbove
                                ? "inset 0 2px 0 0 var(--accent)"
                                : isDropBelow
                                ? "inset 0 -2px 0 0 var(--accent)"
                                : undefined,
                            }}
                          >
                            <button
                              type="button"
                              aria-label="Drag to reorder"
                              onPointerDown={(e) => handleGripPointerDown(e, activePos)}
                              onPointerMove={handleGripPointerMove}
                              onPointerUp={handleGripPointerUp}
                              onPointerCancel={handleGripPointerUp}
                              onClick={(e) => e.stopPropagation()}
                              className="flex h-6 w-6 shrink-0 cursor-grab touch-none items-center justify-center rounded opacity-35 transition-opacity group-hover:opacity-85 active:cursor-grabbing"
                              style={{ color: "var(--text-secondary)" }}
                              title="Drag to reorder"
                            >
                              <GripVertical className="h-3.5 w-3.5" />
                            </button>

                            <div className="h-8 w-8 shrink-0 overflow-hidden rounded">
                              <CoverArt hash={track.cover_hash} alt={track.album} size={300} />
                            </div>
                            <div className="min-w-0 flex-1">
                              <p className="truncate text-xs font-medium">{track.title}</p>
                              <p
                                className="truncate text-[11px]"
                                style={{ color: "var(--text-secondary)" }}
                              >
                                {track.artist}
                              </p>
                            </div>

                            <button
                              type="button"
                              onClick={(e) => {
                                e.stopPropagation();
                                void queueRemove(activePos);
                              }}
                              className="hidden h-6 w-6 shrink-0 items-center justify-center rounded opacity-70 hover:opacity-100 group-hover:inline-flex"
                              title="Remove"
                              aria-label={`Remove ${track.title} from queue`}
                            >
                              <X className="h-3 w-3" />
                            </button>

                            <span
                              className="text-[11px] tabular-nums group-hover:hidden"
                              style={{ color: "var(--text-secondary)" }}
                            >
                              {formatDurationMs(track.duration_ms)}
                            </span>
                          </li>
                        </div>
                      );
                    })}
                  </ul>
                )}
              </div>
            </>
          )}
        </div>
      ) : (
        /* Lyrics Tab */
        <div className="flex min-h-0 flex-1 flex-col">
          {!currentTrack ? (
            <div
              className="flex flex-1 flex-col items-center justify-center px-6 text-center text-xs"
              style={{ color: "var(--text-secondary)" }}
            >
              <MessageSquareQuote className="mb-2 h-6 w-6 opacity-40" />
              Play a track to view synced lyrics.
            </div>
          ) : lyricsLoading || lyricsFetchingOnline ? (
            <div
              className="flex flex-1 items-center justify-center px-6 text-center text-xs"
              style={{ color: "var(--text-secondary)" }}
            >
              {lyricsFetchingOnline ? "Searching LRCLIB for lyrics..." : "Loading lyrics..."}
            </div>
          ) : !lyrics || lyrics.lines.length === 0 ? (
            <div
              className="flex flex-1 flex-col items-center justify-center gap-3 px-6 text-center text-xs"
              style={{ color: "var(--text-secondary)" }}
            >
              <p>{onlineNote ?? "No lyrics found for this track."}</p>
              <button
                type="button"
                onClick={() => void handleRetryFetchLyrics()}
                className="rounded-full border px-3.5 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              >
                Search LRCLIB
              </button>
            </div>
          ) : (
            <>
              <div
                className="min-h-0 flex-1 overflow-y-auto px-5 py-4"
                style={{
                  maskImage:
                    "linear-gradient(to bottom, transparent 0%, black 10%, black 90%, transparent 100%)",
                  WebkitMaskImage:
                    "linear-gradient(to bottom, transparent 0%, black 10%, black 90%, transparent 100%)",
                }}
              >
                <div className="space-y-4 py-12">
                  {lyrics.lines.map((line, idx) => {
                    const isActive = idx === activeLineIndex;
                    const canSeek = lyrics.synced && line.time_ms !== null;
                    return (
                      <button
                        key={`${idx}-${line.time_ms ?? "plain"}`}
                        ref={(el) => {
                          if (el) lyricLineRefs.current.set(idx, el);
                          else lyricLineRefs.current.delete(idx);
                        }}
                        type="button"
                        disabled={!canSeek}
                        onClick={() => {
                          if (line.time_ms !== null) {
                            void seekMs(Math.max(0, line.time_ms - lyricsOffsetMs));
                          }
                        }}
                        className={`block w-full text-left text-base leading-snug tracking-tight transition-all duration-200 ${
                          isActive ? "font-bold" : "font-semibold opacity-45"
                        } ${canSeek ? "cursor-pointer hover:opacity-90" : "cursor-default"}`}
                        style={{
                          color: isActive ? "var(--text-primary)" : "var(--text-secondary)",
                        }}
                      >
                        {line.text || "♪"}
                      </button>
                    );
                  })}
                </div>
              </div>

              {lyrics.synced && (
                <div
                  className="flex items-center justify-between border-t px-4 py-2 text-[11px] tabular-nums"
                  style={{
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-secondary)",
                  }}
                >
                  <span>Timing Offset</span>
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => adjustOffset(-250)}
                      className="rounded px-1.5 py-0.5 hover:bg-[var(--bg-surface-hover)]"
                    >
                      -0.25s
                    </button>
                    <button
                      type="button"
                      onClick={() => adjustOffset(-lyricsOffsetMs)}
                      className="rounded px-1.5 py-0.5 font-medium hover:bg-[var(--bg-surface-hover)]"
                      style={{ color: "var(--text-primary)" }}
                      title="Reset offset"
                    >
                      {lyricsOffsetMs >= 0 ? "+" : ""}
                      {(lyricsOffsetMs / 1000).toFixed(2)}s
                    </button>
                    <button
                      type="button"
                      onClick={() => adjustOffset(250)}
                      className="rounded px-1.5 py-0.5 hover:bg-[var(--bg-surface-hover)]"
                    >
                      +0.25s
                    </button>
                  </div>
                </div>
              )}
            </>
          )}
        </div>
      )}
    </aside>
  );
}
