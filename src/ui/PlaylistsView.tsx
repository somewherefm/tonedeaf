import {
  ArrowLeft,
  Camera,
  Download,
  GripVertical,
  Heart,
  Pencil,
  Play,
  Plus,
  RotateCcw,
  Shuffle,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import { useRef, useState } from "react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatAlbumRuntime, formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";

export function PlaylistsView() {
  const playlists = useLibraryStore((s) => s.playlists);
  const selectedPlaylist = useLibraryStore((s) => s.selectedPlaylist);
  const openPlaylist = useLibraryStore((s) => s.openPlaylist);
  const closePlaylist = useLibraryStore((s) => s.closePlaylist);
  const createPlaylist = useLibraryStore((s) => s.createPlaylist);
  const renamePlaylist = useLibraryStore((s) => s.renamePlaylist);
  const pickPlaylistCover = useLibraryStore((s) => s.pickPlaylistCover);
  const removePlaylistCover = useLibraryStore((s) => s.removePlaylistCover);
  const deletePlaylist = useLibraryStore((s) => s.deletePlaylist);
  const removePlaylistTrack = useLibraryStore((s) => s.removePlaylistTrack);
  const movePlaylistTrack = useLibraryStore((s) => s.movePlaylistTrack);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const exportPlaylistM3u8 = useLibraryStore((s) => s.exportPlaylistM3u8);
  const importPlaylistM3u8 = useLibraryStore((s) => s.importPlaylistM3u8);

  const playTracks = usePlayerStore((s) => s.playTracks);
  const currentTrackId = usePlayerStore((s) => s.currentTrack?.id ?? null);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);

  const [newName, setNewName] = useState("");
  const [statusBanner, setStatusBanner] = useState<string | null>(null);
  const [renaming, setRenaming] = useState(false);
  const [renameValue, setRenameValue] = useState("");
  const [dragFromIdx, setDragFromIdx] = useState<number | null>(null);
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);
  const rowRefs = useRef<Map<number, HTMLDivElement>>(new Map());

  if (selectedPlaylist) {
    const { playlist, tracks } = selectedPlaylist;

    const resolveDropIdx = (clientY: number): number | null => {
      for (let i = 0; i < tracks.length; i++) {
        const el = rowRefs.current.get(i);
        if (!el) continue;
        const rect = el.getBoundingClientRect();
        if (clientY >= rect.top && clientY <= rect.bottom) return i;
      }
      if (tracks.length > 0) {
        const firstEl = rowRefs.current.get(0);
        const lastEl = rowRefs.current.get(tracks.length - 1);
        if (firstEl && clientY < firstEl.getBoundingClientRect().top) return 0;
        if (lastEl && clientY > lastEl.getBoundingClientRect().bottom) return tracks.length - 1;
      }
      return null;
    };
    return (
      <div className="h-full overflow-y-auto px-8 py-6">
        <button
          type="button"
          onClick={closePlaylist}
          className="mb-6 inline-flex items-center gap-1.5 text-xs font-medium opacity-75 hover:opacity-100"
        >
          <ArrowLeft className="h-3.5 w-3.5" />
          Back to Playlists
        </button>

        <div className="flex flex-col gap-6 sm:flex-row sm:items-end">
          <button
            type="button"
            onClick={async () => {
              try {
                const updated = await pickPlaylistCover(playlist.id);
                if (updated) {
                  setStatusBanner("Updated playlist cover");
                  setTimeout(() => setStatusBanner(null), 2500);
                }
              } catch (err) {
                setStatusBanner(String(err));
                setTimeout(() => setStatusBanner(null), 4000);
              }
            }}
            className="group relative aspect-square w-44 shrink-0 overflow-hidden rounded-xl shadow-md focus-visible:outline-2 focus-visible:outline-[var(--accent)] focus-visible:outline-offset-2"
            title={playlist.cover_hash ? "Change Playlist Cover" : "Upload Playlist Cover"}
          >
            <CoverArt hash={playlist.cover_hash} alt={playlist.name} size={800} />
            <span className="absolute inset-0 flex flex-col items-center justify-center gap-1 bg-black/55 text-xs font-medium text-white opacity-0 transition-opacity group-hover:opacity-100">
              <Camera className="h-5 w-5" />
              <span>{playlist.cover_hash ? "Change Cover" : "Upload Cover"}</span>
            </span>
          </button>

          <div className="min-w-0 flex-1 space-y-2">
            {renaming ? (
              <form
                onSubmit={async (e) => {
                  e.preventDefault();
                  await renamePlaylist(playlist.id, renameValue);
                  setRenaming(false);
                }}
                className="flex items-center gap-2"
              >
                <input
                  type="text"
                  autoFocus
                  value={renameValue}
                  onChange={(e) => setRenameValue(e.target.value)}
                  className="rounded-lg border px-3 py-1.5 text-xl font-bold outline-none"
                  style={{
                    backgroundColor: "var(--bg-surface)",
                    borderColor: "var(--border-subtle)",
                  }}
                />
                <button
                  type="submit"
                  className="rounded-lg px-3 py-1.5 text-xs font-medium"
                  style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
                >
                  Save
                </button>
              </form>
            ) : (
              <div>
                <span data-slot="entity-type-label" className="hidden text-xs font-medium">
                  Playlist
                </span>
                <div className="flex items-center gap-3">
                  <h2 data-slot="entity-title" className="text-3xl font-bold tracking-tight">
                    {playlist.name}
                  </h2>
                <button
                  type="button"
                  onClick={() => {
                    setRenameValue(playlist.name);
                    setRenaming(true);
                  }}
                  className="rounded p-1.5 opacity-60 hover:opacity-100"
                  title="Rename Playlist"
                >
                  <Pencil className="h-4 w-4" />
                </button>
                <button
                  type="button"
                  onClick={() => void deletePlaylist(playlist.id)}
                  className="rounded p-1.5 opacity-60 hover:opacity-100"
                  title="Delete Playlist"
                >
                  <Trash2 className="h-4 w-4" />
                </button>
                </div>
              </div>
            )}

            <p className="text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
              {tracks.length} {tracks.length === 1 ? "track" : "tracks"} ·{" "}
              {formatAlbumRuntime(playlist.total_duration_ms)}
            </p>

            <div className="flex items-center gap-3 pt-2">
              <button
                type="button"
                disabled={tracks.length === 0}
                onClick={() => void playTracks(tracks, 0, playlist.name, false)}
                className="inline-flex items-center gap-2 rounded-lg px-5 py-2 text-sm font-medium transition-opacity hover:opacity-90 disabled:opacity-40"
                style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
              >
                <Play className="h-4 w-4 fill-current" />
                Play
              </button>
              <button
                type="button"
                disabled={tracks.length === 0}
                onClick={() => void playTracks(tracks, 0, playlist.name, true)}
                className="inline-flex items-center gap-2 rounded-lg border px-4 py-2 text-sm font-medium disabled:opacity-40"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <Shuffle className="h-4 w-4" />
                Shuffle
              </button>
              <button
                type="button"
                disabled={tracks.length === 0}
                onClick={async () => {
                  const count = await exportPlaylistM3u8(playlist.id, playlist.name);
                  if (count !== null) {
                    setStatusBanner(`Exported ${count} tracks to .m3u8`);
                    setTimeout(() => setStatusBanner(null), 3000);
                  }
                }}
                className="inline-flex items-center gap-2 rounded-lg border px-3.5 py-2 text-xs font-medium disabled:opacity-40"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
                title="Export playlist to M3U8"
              >
                <Download className="h-3.5 w-3.5" />
                Export .m3u8
              </button>
              {playlist.has_custom_cover && (
                <button
                  type="button"
                  onClick={() => void removePlaylistCover(playlist.id)}
                  className="inline-flex items-center gap-1.5 rounded-lg border px-3.5 py-2 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    backgroundColor: "var(--bg-surface)",
                    borderColor: "var(--border-subtle)",
                  }}
                  title="Reset to default track artwork"
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                  Reset Cover
                </button>
              )}
            </div>
            {statusBanner && (
              <p className="pt-1 text-xs font-medium" style={{ color: "var(--accent)" }}>
                {statusBanner}
              </p>
            )}
          </div>
        </div>

        {tracks.length === 0 ? (
          <p className="mt-10 text-sm" style={{ color: "var(--text-secondary)" }}>
            This playlist is empty. Use the "..." menu on any track to add songs here.
          </p>
        ) : (
          <div className="mt-8 divide-y" style={{ borderColor: "var(--border-subtle)" }}>
            {tracks.map((track, idx) => {
              const isCurrent = track.id === currentTrackId;
              const isDragged = dragFromIdx === idx;
              const isDropAbove = dragFromIdx !== null && hoverIdx === idx && dragFromIdx > idx;
              const isDropBelow = dragFromIdx !== null && hoverIdx === idx && dragFromIdx < idx;

              return (
                <div
                  key={`${track.id}-${idx}`}
                  ref={(el) => {
                    if (el) rowRefs.current.set(idx, el);
                    else rowRefs.current.delete(idx);
                  }}
                  onClick={() => {
                    if (dragFromIdx === null) {
                      void playTracks(tracks, idx, playlist.name);
                    }
                  }}
                  onContextMenu={(e) => openTrackMenu(e, track)}
                  className={`group flex cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 select-none hover:bg-[var(--bg-surface-hover)] ${
                    isDragged ? "opacity-45" : ""
                  }`}
                  style={{
                    backgroundColor: isCurrent ? "var(--accent-soft)" : undefined,
                    boxShadow: isDropAbove
                      ? "inset 0 2px 0 0 var(--accent)"
                      : isDropBelow
                      ? "inset 0 -2px 0 0 var(--accent)"
                      : undefined,
                  }}
                >
                  <button
                    type="button"
                    aria-label="Drag to reorder playlist track"
                    onPointerDown={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      e.currentTarget.setPointerCapture(e.pointerId);
                      setDragFromIdx(idx);
                      setHoverIdx(idx);
                    }}
                    onPointerMove={(e) => {
                      if (dragFromIdx === null) return;
                      const next = resolveDropIdx(e.clientY);
                      if (next !== null && next !== hoverIdx) setHoverIdx(next);
                    }}
                    onPointerUp={(e) => {
                      if (dragFromIdx === null) return;
                      if (e.currentTarget.hasPointerCapture(e.pointerId)) {
                        e.currentTarget.releasePointerCapture(e.pointerId);
                      }
                      const from = dragFromIdx;
                      const to = hoverIdx ?? from;
                      setDragFromIdx(null);
                      setHoverIdx(null);
                      if (from !== to) {
                        void movePlaylistTrack(playlist.id, from, to);
                      }
                    }}
                    onPointerCancel={() => {
                      setDragFromIdx(null);
                      setHoverIdx(null);
                    }}
                    onClick={(e) => e.stopPropagation()}
                    className="shrink-0 cursor-grab touch-none rounded p-0.5 opacity-30 transition-opacity group-hover:opacity-85 active:cursor-grabbing"
                    style={{ color: "var(--text-secondary)" }}
                    title="Drag to reorder"
                  >
                    <GripVertical className="h-3.5 w-3.5" />
                  </button>
                  <span
                    className="flex w-6 items-center justify-end text-xs tabular-nums"
                    style={{ color: isCurrent ? "var(--accent)" : "var(--text-secondary)" }}
                  >
                    {isCurrent ? <PlayingIndicator playing={isPlaying} /> : idx + 1}
                  </span>
                  <div className="h-9 w-9 shrink-0 overflow-hidden rounded">
                    <CoverArt hash={track.cover_hash} alt={track.album} size={300} />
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
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      void removePlaylistTrack(playlist.id, idx);
                    }}
                    className="p-1 opacity-60 hover:opacity-100"
                    title="Remove from Playlist"
                  >
                    <X className="h-4 w-4" />
                  </button>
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
        )}
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col">
      <div
        className="flex shrink-0 items-center justify-between border-b px-8 py-4"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-baseline gap-3">
          <h2 className="text-2xl font-bold tracking-tight">Playlists</h2>
          <span className="text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
            {playlists.length}
          </span>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={async () => {
              const summary = await importPlaylistM3u8();
              if (summary) {
                setStatusBanner(
                  `Imported "${summary.playlist.name}" (${summary.imported_count} tracks${
                    summary.skipped_count > 0 ? `, ${summary.skipped_count} missing` : ""
                  })`
                );
                setTimeout(() => setStatusBanner(null), 4000);
              }
            }}
            className="inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <Upload className="h-3.5 w-3.5" />
            Import .m3u8
          </button>

          <form
            onSubmit={async (e) => {
              e.preventDefault();
              if (!newName.trim()) return;
              await createPlaylist(newName.trim());
              setNewName("");
            }}
            className="flex items-center gap-2"
          >
            <input
              type="text"
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              placeholder="New playlist name..."
              className="rounded-lg border px-3 py-1.5 text-xs outline-none"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            />
            <button
              type="submit"
              className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium"
              style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
            >
              <Plus className="h-3.5 w-3.5" />
              Create
            </button>
          </form>
        </div>
      </div>

      {statusBanner && (
        <div
          className="border-b px-8 py-2 text-xs font-medium"
          style={{
            backgroundColor: "var(--accent-soft)",
            borderColor: "var(--border-subtle)",
            color: "var(--accent)",
          }}
        >
          {statusBanner}
        </div>
      )}

      <div className="min-h-0 flex-1 overflow-y-auto p-8">
        {playlists.length === 0 ? (
          <div className="flex h-full items-center justify-center text-center">
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              Create a playlist above or use "..." on any track to start one.
            </p>
          </div>
        ) : (
          <div className="grid grid-cols-2 gap-5 sm:grid-cols-3 lg:grid-cols-5">
            {playlists.map((pl) => (
              <button
                key={pl.id}
                type="button"
                onClick={() => void openPlaylist(pl.id)}
                className="group text-left"
              >
                <div className="overflow-hidden rounded-lg shadow-sm transition-transform duration-200 group-hover:scale-[1.02]">
                  <CoverArt hash={pl.cover_hash} alt={pl.name} size={300} />
                </div>
                <p className="mt-2 truncate text-sm font-medium">{pl.name}</p>
                <p className="text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                  {pl.track_count} {pl.track_count === 1 ? "track" : "tracks"}
                </p>
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
