import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { useGdriveStore } from "../core/gdriveStore";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";

export function ContextMenu() {
  const target = useContextMenuStore((s) => s.target);
  const x = useContextMenuStore((s) => s.x);
  const y = useContextMenuStore((s) => s.y);
  const close = useContextMenuStore((s) => s.close);

  const playlists = useLibraryStore((s) => s.playlists);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const addTrackToPlaylist = useLibraryStore((s) => s.addTrackToPlaylist);
  const createPlaylist = useLibraryStore((s) => s.createPlaylist);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const selectArtist = useLibraryStore((s) => s.selectArtist);
  const albums = useLibraryStore((s) => s.albums);
  const openTrackEditor = useLibraryStore((s) => s.openTrackEditor);
  const openAlbumEditor = useLibraryStore((s) => s.openAlbumEditor);
  const pinTrack = useGdriveStore((s) => s.pinTrack);
  const pinAlbum = useGdriveStore((s) => s.pinAlbum);

  const playTrack = usePlayerStore((s) => s.playTrack);
  const playAlbum = usePlayerStore((s) => s.playAlbum);
  const queuePlayNext = usePlayerStore((s) => s.queuePlayNext);
  const queueAdd = usePlayerStore((s) => s.queueAdd);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);

  const menuRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: x, top: y });
  const [playlistSubOpen, setPlaylistSubOpen] = useState(false);
  const [creatingPlaylist, setCreatingPlaylist] = useState(false);
  const [newPlaylistName, setNewPlaylistName] = useState("");

  useEffect(() => {
    setPlaylistSubOpen(false);
    setCreatingPlaylist(false);
    setNewPlaylistName("");
  }, [target, x, y]);

  useLayoutEffect(() => {
    if (!target) return;
    const el = menuRef.current;
    const width = el?.offsetWidth ?? 220;
    const height = el?.offsetHeight ?? 260;
    const left = Math.min(x, Math.max(8, window.innerWidth - width - 8));
    const top = Math.min(y, Math.max(8, window.innerHeight - height - 8));
    setPos({ left, top });
  }, [target, x, y, playlistSubOpen, creatingPlaylist]);

  useEffect(() => {
    if (!target) return;
    const onPointerDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        close();
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    const onBlur = () => close();
    window.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("blur", onBlur);
    };
  }, [target, close]);

  if (!target) return null;

  const itemClass =
    "flex w-full items-center justify-between gap-3 rounded-lg px-2.5 py-1.5 text-left text-xs font-medium transition-colors hover:bg-[var(--bg-surface-hover)]";

  return (
    <div
      ref={menuRef}
      className="animate-panel-in fixed z-[100] w-56 rounded-xl border p-1.5 shadow-2xl"
      style={{
        left: pos.left,
        top: pos.top,
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-subtle)",
        color: "var(--text-primary)",
      }}
    >
      {target.type === "track" ? (
        <>
          <div
            className="mb-1 border-b px-2.5 py-1.5"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <div className="truncate text-xs font-semibold">{target.track.title}</div>
            <div
              className="truncate text-[11px]"
              style={{ color: "var(--text-secondary)" }}
            >
              {target.track.artist}
            </div>
          </div>

          <button
            type="button"
            className={itemClass}
            onClick={() => {
              void playTrack(target.track);
              close();
            }}
          >
            <span>Play Now</span>
          </button>

          <button
            type="button"
            className={itemClass}
            onClick={() => {
              void queuePlayNext(target.track.id);
              close();
            }}
          >
            <span>Play Next</span>
          </button>

          <button
            type="button"
            className={itemClass}
            onClick={() => {
              void queueAdd(target.track.id);
              close();
            }}
          >
            <span>Add to Queue</span>
          </button>

          <div
            className="my-1 border-t"
            style={{ borderColor: "var(--border-subtle)" }}
          />

          <button
            type="button"
            className={itemClass}
            onClick={() => {
              void toggleFavourite(target.track.id);
              close();
            }}
          >
            <span>
              {target.track.is_favourite
                ? "Remove from Favourites"
                : "Add to Favourites"}
            </span>
          </button>

          <button
            type="button"
            className={itemClass}
            onClick={() => setPlaylistSubOpen((o) => !o)}
          >
            <span>Add to Playlist</span>
            <span style={{ color: "var(--text-secondary)" }}>
              {playlistSubOpen ? "▾" : "▸"}
            </span>
          </button>

          {playlistSubOpen && (
            <div
              className="my-1 ml-2 max-h-40 space-y-0.5 overflow-y-auto border-l pl-1.5"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              {playlists.map((pl) => (
                <button
                  key={pl.id}
                  type="button"
                  className={itemClass}
                  onClick={() => {
                    void addTrackToPlaylist(pl.id, target.track.id);
                    close();
                  }}
                >
                  <span className="truncate">{pl.name}</span>
                  <span
                    className="text-[10px] tabular-nums"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {pl.track_count}
                  </span>
                </button>
              ))}

              {creatingPlaylist ? (
                <form
                  className="flex items-center gap-1 px-1 py-1"
                  onSubmit={async (e) => {
                    e.preventDefault();
                    const trimmed = newPlaylistName.trim();
                    if (!trimmed) return;
                    const created = await createPlaylist(trimmed);
                    await addTrackToPlaylist(created.id, target.track.id);
                    close();
                  }}
                >
                  <input
                    autoFocus
                    type="text"
                    value={newPlaylistName}
                    onChange={(e) => setNewPlaylistName(e.target.value)}
                    placeholder="Playlist name..."
                    className="w-full rounded border px-2 py-1 text-xs outline-none"
                    style={{
                      backgroundColor: "var(--bg-canvas)",
                      borderColor: "var(--accent)",
                      color: "var(--text-primary)",
                    }}
                  />
                </form>
              ) : (
                <button
                  type="button"
                  className={itemClass}
                  style={{ color: "var(--accent)" }}
                  onClick={() => setCreatingPlaylist(true)}
                >
                  <span>+ New Playlist...</span>
                </button>
              )}
            </div>
          )}

          {target.track.source_kind === "gdrive" && (
            <button
              type="button"
              className={itemClass}
              onClick={() => {
                void pinTrack(target.track.id, target.track.cache_state !== "pinned");
                close();
              }}
            >
              <span>
                {target.track.cache_state === "pinned"
                  ? "Unpin Offline Copy"
                  : "Keep Offline"}
              </span>
            </button>
          )}

          {target.track.source_kind !== "gdrive" && (
            <button
              type="button"
              className={itemClass}
              onClick={() => {
                openTrackEditor(target.track);
                close();
              }}
            >
              <span>Edit Metadata & Artwork...</span>
            </button>
          )}

          {(target.track.album_id !== null || target.track.artist_id !== null) && (
            <>
              <div
                className="my-1 border-t"
                style={{ borderColor: "var(--border-subtle)" }}
              />
              {target.track.album_id !== null && (
                <button
                  type="button"
                  className={itemClass}
                  onClick={() => {
                    void openAlbum(target.track.album_id!);
                    setActiveSection("albums");
                    close();
                  }}
                >
                  <span>Go to Album</span>
                </button>
              )}
              {target.track.artist_id !== null && (
                <button
                  type="button"
                  className={itemClass}
                  onClick={() => {
                    const mainArtistId =
                      albums.find((a) => a.id === target.track.album_id)?.artist_id ??
                      target.track.artist_id!;
                    void selectArtist(mainArtistId);
                    setActiveSection("artists");
                    close();
                  }}
                >
                  <span>Go to Artist</span>
                </button>
              )}
            </>
          )}
        </>
      ) : (
        <>
          <div
            className="mb-1 border-b px-2.5 py-1.5"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <div className="truncate text-xs font-semibold">
              {target.albumTitle}
            </div>
            <div
              className="text-[11px]"
              style={{ color: "var(--text-secondary)" }}
            >
              Album
            </div>
          </div>

          <button
            type="button"
            className={itemClass}
            onClick={() => {
              void playAlbum(target.albumId, false);
              close();
            }}
          >
            <span>Play Album</span>
          </button>

          <button
            type="button"
            className={itemClass}
            onClick={() => {
              void playAlbum(target.albumId, true);
              close();
            }}
          >
            <span>Shuffle Album</span>
          </button>

          <div
            className="my-1 border-t"
            style={{ borderColor: "var(--border-subtle)" }}
          />

          <button
            type="button"
            className={itemClass}
            onClick={() => {
              void openAlbum(target.albumId);
              setActiveSection("albums");
              close();
            }}
          >
            <span>Open Album</span>
          </button>

          {albums.find((a) => a.id === target.albumId)?.source_kind !== "local" && (
            <button
              type="button"
              className={itemClass}
              onClick={() => {
                const targetAlbum = albums.find((a) => a.id === target.albumId);
                void pinAlbum(target.albumId, !(targetAlbum?.is_pinned_offline ?? false));
                close();
              }}
            >
              <span>
                {albums.find((a) => a.id === target.albumId)?.is_pinned_offline
                  ? "Unpin Album Offline"
                  : "Keep Album Offline"}
              </span>
            </button>
          )}

          {albums.find((a) => a.id === target.albumId)?.source_kind !== "gdrive" && (
            <button
              type="button"
              className={itemClass}
              onClick={() => {
                void openAlbumEditor(target.albumId);
                close();
              }}
            >
              <span>Edit Album Info & Artwork...</span>
            </button>
          )}
        </>
      )}
    </div>
  );
}
