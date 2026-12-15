import { Heart } from "lucide-react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";
import { TrackActionsMenu } from "./TrackActionsMenu";

function formatPlayedAt(unixSecs: number): string {
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - unixSecs);
  if (diff < 60) return "Just now";
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
  return new Date(unixSecs * 1000).toLocaleDateString();
}

export function HistoryView() {
  const history = useLibraryStore((s) => s.history);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const playTrack = usePlayerStore((s) => s.playTrack);
  const currentTrackId = usePlayerStore((s) => s.currentTrack?.id ?? null);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);

  return (
    <div className="flex h-full flex-col">
      <div
        className="flex shrink-0 items-baseline gap-3 border-b px-8 py-4"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <h2 className="text-2xl font-bold tracking-tight">History</h2>
        <span className="text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
          {history.length}
        </span>
      </div>

      {history.length === 0 ? (
        <div className="flex flex-1 items-center justify-center p-8 text-center">
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Tracks you play will appear here.
          </p>
        </div>
      ) : (
        <div className="min-h-0 flex-1 overflow-y-auto px-6 py-3">
          <div className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
            {history.map((entry) => {
              const track = entry.track;
              const isCurrent = track.id === currentTrackId;
              return (
                <div
                  key={entry.history_id}
                  onClick={() => void playTrack(track)}
                  onContextMenu={(e) => openTrackMenu(e, track)}
                  className="flex cursor-pointer items-center gap-3 rounded-lg px-2 py-2 hover:bg-[var(--bg-surface-hover)]"
                  style={{ backgroundColor: isCurrent ? "var(--accent-soft)" : undefined }}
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
                      {track.artist} · {track.album}
                    </p>
                  </div>
                  <span className="hidden text-xs sm:inline-block" style={{ color: "var(--text-secondary)" }}>
                    {formatPlayedAt(entry.played_at)}
                  </span>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      void toggleFavourite(track.id);
                    }}
                    className="p-1"
                  >
                    <Heart
                      className="h-4 w-4"
                      style={{
                        color: track.is_favourite ? "var(--accent)" : "var(--text-secondary)",
                        fill: track.is_favourite ? "var(--accent)" : "none",
                      }}
                    />
                  </button>
                  <TrackActionsMenu trackId={track.id} />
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
      )}
    </div>
  );
}
