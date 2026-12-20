import {
  ArrowLeft,
  CheckCircle2,
  Cloud,
  Download,
  Globe,
  HardDrive,
  Heart,
  Loader2,
  Pencil,
  Play,
  Shuffle,
} from "lucide-react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatAlbumRuntime, formatDurationMs } from "../core/format";
import { useGdriveStore } from "../core/gdriveStore";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";
import { TrackActionsMenu } from "./TrackActionsMenu";

export function AlbumDetail() {
  const detail = useLibraryStore((s) => s.selectedAlbum);
  const openAlbumEditor = useLibraryStore((s) => s.openAlbumEditor);
  const closeAlbum = useLibraryStore((s) => s.closeAlbum);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const playTracks = usePlayerStore((s) => s.playTracks);
  const activeSection = usePlayerStore((s) => s.activeSection);
  const currentTrackId = usePlayerStore((s) => s.currentTrack?.id ?? null);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);
  const pinProgress = useGdriveStore((s) => s.pinProgress);
  const pinAlbum = useGdriveStore((s) => s.pinAlbum);

  if (!detail) return null;

  const { album, tracks } = detail;
  const isPinningThisAlbum = Boolean(
    pinProgress?.active && pinProgress.album_id === album.id
  );
  const discNumbers = Array.from(new Set(tracks.map((t) => t.disc_number ?? 1))).sort(
    (a, b) => a - b
  );
  const hasMultipleDiscs = discNumbers.length > 1;

  return (
    <div className="h-full overflow-y-auto px-8 py-6">
      <button
        type="button"
        onClick={closeAlbum}
        className="mb-6 inline-flex items-center gap-1.5 text-xs font-medium opacity-75 hover:opacity-100"
      >
        <ArrowLeft className="h-3.5 w-3.5" />
        {activeSection === "recent"
          ? "Back to Recently Added"
          : activeSection === "gdrive"
          ? "Back to Google Drive"
          : "Back to Albums"}
      </button>

      <div className="flex flex-col gap-6 sm:flex-row sm:items-end">
        <div className="w-48 shrink-0 overflow-hidden rounded-xl shadow-md">
          <CoverArt hash={album.cover_hash} alt={album.title} size={800} />
        </div>

        <div className="min-w-0 flex-1 space-y-2">
          <span data-slot="album-type-label" className="hidden text-xs font-medium">
            Album
          </span>
          <h2 data-slot="album-title" className="text-3xl font-bold tracking-tight">
            {album.title}
          </h2>
          <p
            data-slot="album-artist"
            className="text-base font-medium"
            style={{ color: "var(--accent)" }}
          >
            {album.artist}
          </p>
          <p className="text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
            {album.year ? `${album.year} · ` : ""}
            {tracks.length} {tracks.length === 1 ? "track" : "tracks"} ·{" "}
            {formatAlbumRuntime(album.total_duration_ms)}
          </p>

          <div className="flex items-center gap-3 pt-2">
            <button
              type="button"
              disabled={tracks.length === 0}
              onClick={() => void playTracks(tracks, 0, album.title, false)}
              className="inline-flex items-center gap-2 rounded-lg px-5 py-2 text-sm font-medium transition-opacity hover:opacity-90 disabled:opacity-40"
              style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
            >
              <Play className="h-4 w-4 fill-current" />
              Play
            </button>
            <button
              type="button"
              disabled={tracks.length === 0}
              onClick={() => void playTracks(tracks, 0, album.title, true)}
              className="inline-flex items-center gap-2 rounded-lg border px-4 py-2 text-sm font-medium transition-colors disabled:opacity-40"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <Shuffle className="h-4 w-4" />
              Shuffle
            </button>
            {album.source_kind !== "local" && (
              <button
                type="button"
                disabled={isPinningThisAlbum}
                onClick={() => void pinAlbum(album.id, !album.is_pinned_offline)}
                className="inline-flex items-center gap-1.5 rounded-lg border px-3.5 py-2 text-sm font-medium transition-colors hover:bg-[var(--bg-surface-hover)] disabled:opacity-60"
                style={{
                  backgroundColor: album.is_pinned_offline
                    ? "var(--accent-soft)"
                    : "var(--bg-surface)",
                  borderColor: album.is_pinned_offline ? "var(--accent)" : "var(--border-subtle)",
                  color: album.is_pinned_offline ? "var(--accent)" : undefined,
                }}
              >
                {isPinningThisAlbum && pinProgress ? (
                  <>
                    <Loader2 className="h-4 w-4 animate-spin" />
                    <span>
                      Downloading {pinProgress.completed + 1}/{pinProgress.total}
                    </span>
                  </>
                ) : album.is_pinned_offline ? (
                  <>
                    <CheckCircle2 className="h-4 w-4" />
                    <span>Pinned Offline</span>
                  </>
                ) : (
                  <>
                    <Download className="h-4 w-4" />
                    <span>Keep Offline</span>
                  </>
                )}
              </button>
            )}
            {album.source_kind !== "gdrive" && (
              <button
                type="button"
                onClick={() => void openAlbumEditor(album.id)}
                title={
                  album.title === "Unknown Album" ||
                  album.artist === "Unknown Artist" ||
                  tracks.some((t) => t.artist === "Unknown Artist")
                    ? "Identify / Edit Info"
                    : "Edit Info"
                }
                className="flex h-9 w-9 items-center justify-center rounded-full border transition-colors hover:bg-[var(--bg-surface-hover)]"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {album.title === "Unknown Album" ||
                album.artist === "Unknown Artist" ||
                tracks.some((t) => t.artist === "Unknown Artist") ? (
                  <Globe className="h-4 w-4" style={{ color: "var(--accent)" }} />
                ) : (
                  <Pencil className="h-4 w-4" />
                )}
              </button>
            )}
          </div>
        </div>
      </div>

      <div className="mt-8 space-y-6">
        {discNumbers.map((disc) => {
          const discTracks = tracks.filter((t) => (t.disc_number ?? 1) === disc);
          return (
            <div key={disc}>
              {hasMultipleDiscs && (
                <h3
                  className="mb-2 border-b pb-1.5 text-xs font-semibold tracking-wider uppercase"
                  style={{
                    color: "var(--text-secondary)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  Disc {disc}
                </h3>
              )}
              <div className="space-y-0.5">
                {discTracks.map((track, idx) => {
                  const isCurrent = track.id === currentTrackId;
                  const globalIdx = tracks.findIndex((t) => t.id === track.id);
                  return (
                    <div
                      key={track.id}
                      role="button"
                      tabIndex={0}
                      onClick={() => void playTracks(tracks, Math.max(0, globalIdx), album.title)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          e.stopPropagation();
                          void playTracks(tracks, Math.max(0, globalIdx), album.title);
                        }
                      }}
                      onContextMenu={(e) => openTrackMenu(e, track)}
                      className="group flex cursor-pointer items-center gap-4 rounded-lg px-3 py-2.5 transition-colors hover:bg-[var(--bg-surface-hover)] focus-visible:outline-2 focus-visible:outline-[var(--accent)] focus-visible:outline-offset-[-2px]"
                      style={{
                        backgroundColor: isCurrent
                          ? "var(--accent-soft)"
                          : idx % 2 === 1
                          ? "color-mix(in srgb, var(--bg-surface) 55%, transparent)"
                          : undefined,
                      }}
                    >
                      <span
                        className="flex w-7 items-center justify-end text-xs tabular-nums"
                        style={{ color: isCurrent ? "var(--accent)" : "var(--text-secondary)" }}
                      >
                        {isCurrent ? (
                          <PlayingIndicator playing={isPlaying} />
                        ) : (
                          track.track_number ?? idx + 1
                        )}
                      </span>

                      <div className="min-w-0 flex-1">
                        <p
                          className="truncate text-sm font-medium"
                          style={{ color: isCurrent ? "var(--accent)" : undefined }}
                        >
                          {track.title}
                        </p>
                        {track.artist !== album.artist && (
                          <p className="truncate text-xs" style={{ color: "var(--text-secondary)" }}>
                            {track.artist}
                          </p>
                        )}
                      </div>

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
                        className="hidden rounded px-1.5 py-0.5 text-[10px] font-medium opacity-0 transition-opacity group-hover:opacity-100 sm:inline-block"
                        style={{
                          backgroundColor: "var(--bg-sidebar)",
                          color: "var(--text-secondary)",
                        }}
                      >
                        {track.codec}
                        {track.sample_rate ? ` ${(track.sample_rate / 1000).toFixed(1)}k` : ""}
                      </span>

                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          void toggleFavourite(track.id);
                        }}
                        className={`p-1 transition-opacity ${
                          track.is_favourite
                            ? "opacity-90 hover:opacity-100"
                            : "opacity-0 group-hover:opacity-75 hover:!opacity-100"
                        }`}
                        title="Toggle Favourite"
                        aria-label={track.is_favourite ? `Remove ${track.title} from favourites` : `Add ${track.title} to favourites`}
                        aria-pressed={track.is_favourite}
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
          );
        })}
      </div>
    </div>
  );
}
