import { GripVertical, Trash2, X } from "lucide-react";
import { useRef, useState } from "react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatDurationMs } from "../core/format";
import { usePlayerStore } from "../core/playerStore";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";

export function QueueDrawer() {
  const queueOpen = usePlayerStore((s) => s.queueOpen);
  const queueSnapshot = usePlayerStore((s) => s.queueSnapshot);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const toggleQueue = usePlayerStore((s) => s.toggleQueue);
  const queuePlayAt = usePlayerStore((s) => s.queuePlayAt);
  const queueRemove = usePlayerStore((s) => s.queueRemove);
  const queueMove = usePlayerStore((s) => s.queueMove);
  const queueClear = usePlayerStore((s) => s.queueClear);
  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);

  const [dragFromPos, setDragFromPos] = useState<number | null>(null);
  const [hoverPos, setHoverPos] = useState<number | null>(null);
  const rowRefs = useRef<Map<number, HTMLLIElement>>(new Map());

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

  return (
    <aside
      className="animate-drawer-in flex h-full w-80 shrink-0 flex-col border-l select-none"
      style={{
        backgroundColor: "var(--bg-sidebar)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div
        className="flex items-center justify-between border-b px-4 py-3"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div className="min-w-0">
          <h2 className="text-sm font-semibold">Playing Next</h2>
          {queue_source && (
            <p className="truncate text-[11px]" style={{ color: "var(--text-secondary)" }}>
              From {queue_source}
            </p>
          )}
        </div>
        <div className="flex items-center gap-1">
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
          <button
            type="button"
            onClick={toggleQueue}
            className="rounded p-1.5 opacity-70 hover:opacity-100"
            title="Close Queue"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div className="flex-1 space-y-5 overflow-y-auto p-3">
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

                    return (
                      <li
                        key={`${track.id}-${activePos}`}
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
                          className="shrink-0 cursor-grab touch-none rounded p-0.5 opacity-35 transition-opacity group-hover:opacity-85 active:cursor-grabbing"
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
                          className="hidden shrink-0 rounded p-1 opacity-70 hover:opacity-100 group-hover:inline-flex"
                          title="Remove"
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
                    );
                  })}
                </ul>
              )}
            </div>
          </>
        )}
      </div>
    </aside>
  );
}
