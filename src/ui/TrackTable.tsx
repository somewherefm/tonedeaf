import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowUp, CheckCircle2, Cloud, HardDrive, Heart } from "lucide-react";
import { useRef } from "react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import type { LibraryTrack, TrackSortField } from "../core/types";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";
import { TrackActionsMenu } from "./TrackActionsMenu";

interface TrackTableProps {
  title: string;
  tracks: LibraryTrack[];
  emptyMessage: string;
}

export function TrackTable({ title, tracks, emptyMessage }: TrackTableProps) {
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const trackSortBy = useLibraryStore((s) => s.trackSortBy);
  const trackSortDir = useLibraryStore((s) => s.trackSortDir);
  const setTrackSort = useLibraryStore((s) => s.setTrackSort);

  const playTracks = usePlayerStore((s) => s.playTracks);
  const currentTrackId = usePlayerStore((s) => s.currentTrack?.id ?? null);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);

  const parentRef = useRef<HTMLDivElement>(null);

  const virtualizer = useVirtualizer({
    count: tracks.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 52,
    overscan: 10,
  });

  const renderSortHeader = (
    field: TrackSortField,
    label: string,
    className = ""
  ) => {
    const active = trackSortBy === field;
    const Icon = trackSortDir === "asc" ? ArrowUp : ArrowDown;
    return (
      <button
        type="button"
        onClick={() => void setTrackSort(field)}
        className={`flex items-center gap-1 text-[11px] font-semibold tracking-wider uppercase transition-colors hover:text-[var(--text-primary)] ${className}`}
        style={{
          color: active ? "var(--accent)" : "var(--text-secondary)",
        }}
      >
        <span>{label}</span>
        {active && <Icon className="h-3 w-3 shrink-0" />}
      </button>
    );
  };

  return (
    <div className="flex h-full flex-col">
      <div className="flex shrink-0 items-baseline gap-3 px-8 pt-6 pb-3">
        <h2 className="text-3xl font-bold tracking-tight">{title}</h2>
        <span className="text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
          {tracks.length}
        </span>
      </div>

      {tracks.length === 0 ? (
        <div className="flex flex-1 items-center justify-center p-8 text-center">
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            {emptyMessage}
          </p>
        </div>
      ) : (
        <>
          {/* Sortable Column Headers */}
          <div
            className="flex shrink-0 items-center gap-3 border-b px-8 py-2 select-none"
            style={{
              backgroundColor: "var(--bg-canvas)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div data-slot="cover-spacer" className="w-9 shrink-0" />
            <div className="flex min-w-0 flex-1 items-center gap-3">
              {renderSortHeader("title", "Title")}
              <span className="text-[10px]" style={{ color: "var(--text-secondary)" }}>
                /
              </span>
              {renderSortHeader("artist", "Artist")}
            </div>
            {renderSortHeader("album", "Album", "hidden w-48 md:flex")}
            {renderSortHeader("codec", "Format", "hidden w-16 justify-center sm:flex")}
            {renderSortHeader("play_count", "Plays", "hidden w-12 justify-end lg:flex")}
            <div className="w-[62px] shrink-0" />
            {renderSortHeader("duration", "Time", "w-12 justify-end")}
          </div>

          <div ref={parentRef} className="min-h-0 flex-1 overflow-y-auto px-6 py-2">
            <div
              style={{
                height: `${virtualizer.getTotalSize()}px`,
                width: "100%",
                position: "relative",
              }}
            >
              {virtualizer.getVirtualItems().map((vRow) => {
                const track = tracks[vRow.index];
                const isCurrent = track.id === currentTrackId;
                return (
                  <div
                    key={vRow.key}
                    role="button"
                    tabIndex={0}
                    onClick={() => void playTracks(tracks, vRow.index, title)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        e.stopPropagation();
                        void playTracks(tracks, vRow.index, title);
                      }
                    }}
                    onContextMenu={(e) => openTrackMenu(e, track)}
                    style={{
                      position: "absolute",
                      top: 0,
                      left: 0,
                      width: "100%",
                      height: `${vRow.size}px`,
                      transform: `translateY(${vRow.start}px)`,
                      backgroundColor: isCurrent
                        ? "var(--accent-soft)"
                        : vRow.index % 2 === 1
                        ? "color-mix(in srgb, var(--bg-surface) 55%, transparent)"
                        : undefined,
                    }}
                    className="group flex cursor-pointer items-center gap-3 rounded-lg px-2 transition-colors hover:bg-[var(--bg-surface-hover)] focus-visible:outline-2 focus-visible:outline-[var(--accent)] focus-visible:outline-offset-[-2px]"
                  >
                    <div className="relative h-9 w-9 shrink-0 overflow-hidden rounded">
                      <CoverArt hash={track.cover_hash} alt={track.album} size={300} />
                      {isCurrent && (
                        <div className="absolute inset-0 flex items-center justify-center bg-black/45">
                          <PlayingIndicator playing={isPlaying} />
                        </div>
                      )}
                    </div>

                    <div className="min-w-0 flex-1">
                      <p
                        className="truncate text-sm font-medium"
                        style={{ color: isCurrent ? "var(--accent)" : undefined }}
                      >
                        {track.title}
                      </p>
                      <p className="truncate text-xs" style={{ color: "var(--text-secondary)" }}>
                        {track.artist}
                      </p>
                    </div>

                    <p
                      className="hidden w-48 truncate text-xs md:block"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {track.album}
                    </p>

                    {track.source_kind === "gdrive" &&
                      (track.cache_state === "pinned" ? (
                        <span title="Pinned for offline" style={{ color: "var(--accent)" }}>
                          <CheckCircle2 className="h-3.5 w-3.5" />
                        </span>
                      ) : track.cache_state === "cached" ? (
                        <span title="Cached locally" style={{ color: "var(--status-success)" }}>
                          <HardDrive className="h-3.5 w-3.5" />
                        </span>
                      ) : (
                        <span title="Streams from Google Drive" className="opacity-55">
                          <Cloud className="h-3.5 w-3.5" />
                        </span>
                      ))}
                    <span
                      className="hidden w-16 text-center text-[10px] font-medium opacity-0 transition-opacity group-hover:opacity-100 sm:inline-block"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {track.codec}
                    </span>

                    <span
                      className="hidden w-12 text-right text-xs tabular-nums lg:inline-block"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {track.play_count > 0 ? track.play_count : "—"}
                    </span>

                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        void toggleFavourite(track.id);
                      }}
                      className={`p-1.5 transition-opacity ${
                        track.is_favourite
                          ? "opacity-90 hover:opacity-100"
                          : "opacity-0 group-hover:opacity-75 hover:!opacity-100"
                      }`}
                      title="Toggle Favourite"
                    >
                      <Heart
                        className="h-4 w-4"
                        style={{
                          color: track.is_favourite ? "var(--accent)" : "var(--text-secondary)",
                          fill: track.is_favourite ? "var(--accent)" : "none",
                        }}
                      />
                    </button>

                    <TrackActionsMenu trackId={track.id} revealOnGroupHover />

                    <span
                      className="w-12 text-right text-xs tabular-nums"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {formatDurationMs(track.duration_ms)}
                    </span>
                  </div>
                );
              })}
            </div>
          </div>
        </>
      )}
    </div>
  );
}
