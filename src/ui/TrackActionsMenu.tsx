import { ListEnd, ListPlus, MoreHorizontal, Pencil, Plus } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";

interface TrackActionsMenuProps {
  trackId: number;
  revealOnGroupHover?: boolean;
}

export function TrackActionsMenu({
  trackId,
  revealOnGroupHover = false,
}: TrackActionsMenuProps) {
  const [open, setOpen] = useState(false);
  const [newName, setNewName] = useState("");
  const containerRef = useRef<HTMLDivElement>(null);

  const playlists = useLibraryStore((s) => s.playlists);
  const tracks = useLibraryStore((s) => s.tracks);
  const selectedAlbum = useLibraryStore((s) => s.selectedAlbum);
  const selectedArtist = useLibraryStore((s) => s.selectedArtist);
  const selectedPlaylist = useLibraryStore((s) => s.selectedPlaylist);
  const openTrackEditor = useLibraryStore((s) => s.openTrackEditor);
  const addTrackToPlaylist = useLibraryStore((s) => s.addTrackToPlaylist);
  const createPlaylist = useLibraryStore((s) => s.createPlaylist);
  const queuePlayNext = usePlayerStore((s) => s.queuePlayNext);
  const queueAdd = usePlayerStore((s) => s.queueAdd);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [open]);

  return (
    <div
      ref={containerRef}
      className="relative"
      onClick={(e) => e.stopPropagation()}
    >
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className={`rounded p-1 transition-opacity ${
          revealOnGroupHover
            ? open
              ? "opacity-100"
              : "opacity-0 group-hover:opacity-75 hover:!opacity-100"
            : "opacity-60 hover:opacity-100"
        }`}
        title="Track Actions"
      >
        <MoreHorizontal className="h-4 w-4" />
      </button>

      {open && (
        <div
          className="absolute right-0 z-30 mt-1 w-52 rounded-xl border p-1.5 shadow-lg"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <button
            type="button"
            onClick={() => {
              void queuePlayNext(trackId);
              setOpen(false);
            }}
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-surface-hover)]"
          >
            <ListPlus className="h-3.5 w-3.5" />
            Play Next
          </button>

          <button
            type="button"
            onClick={() => {
              void queueAdd(trackId);
              setOpen(false);
            }}
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-surface-hover)]"
          >
            <ListEnd className="h-3.5 w-3.5" />
            Add to Queue
          </button>

          {(() => {
            const resolved =
              selectedAlbum?.tracks.find((t) => t.id === trackId) ??
              selectedArtist?.tracks.find((t) => t.id === trackId) ??
              selectedPlaylist?.tracks.find((t) => t.id === trackId) ??
              tracks.find((t) => t.id === trackId);
            if (!resolved || resolved.source_kind === "gdrive") return null;
            return (
              <button
                type="button"
                onClick={() => {
                  openTrackEditor(resolved);
                  setOpen(false);
                }}
                className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-surface-hover)]"
              >
                <Pencil className="h-3.5 w-3.5" />
                Edit Metadata...
              </button>
            );
          })()}

          <div
            className="my-1 border-t pt-1"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <p
              className="px-2.5 py-1 text-[10px] font-semibold tracking-wider uppercase"
              style={{ color: "var(--text-secondary)" }}
            >
              Add to Playlist
            </p>
            <div className="max-h-36 overflow-y-auto">
              {playlists.map((pl) => (
                <button
                  key={pl.id}
                  type="button"
                  onClick={() => {
                    void addTrackToPlaylist(pl.id, trackId);
                    setOpen(false);
                  }}
                  className="w-full truncate rounded-lg px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-surface-hover)]"
                >
                  {pl.name}
                </button>
              ))}
            </div>

            <form
              onSubmit={async (e) => {
                e.preventDefault();
                if (!newName.trim()) return;
                const pl = await createPlaylist(newName.trim());
                await addTrackToPlaylist(pl.id, trackId);
                setNewName("");
                setOpen(false);
              }}
              className="mt-1 flex items-center gap-1 px-1.5 pb-1"
            >
              <input
                type="text"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                placeholder="New playlist..."
                className="min-w-0 flex-1 rounded border px-2 py-1 text-[11px] outline-none"
                style={{
                  backgroundColor: "var(--bg-canvas)",
                  borderColor: "var(--border-subtle)",
                }}
              />
              <button
                type="submit"
                className="rounded p-1"
                style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
                title="Create & Add"
              >
                <Plus className="h-3 w-3" />
              </button>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
