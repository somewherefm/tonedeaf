import { Play, Plus } from "lucide-react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import type { AlbumSummary, LibrarySection, LibraryTrack } from "../core/types";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";

export function HomeView() {
  const homeFeed = useLibraryStore((s) => s.homeFeed);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const addFolderDialog = useLibraryStore((s) => s.addFolderDialog);

  const currentTrackId = usePlayerStore((s) => s.currentTrack?.id ?? null);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const playAlbum = usePlayerStore((s) => s.playAlbum);
  const playTracks = usePlayerStore((s) => s.playTracks);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);

  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);
  const openAlbumMenu = useContextMenuStore((s) => s.openAlbumMenu);

  const stats = homeFeed?.stats;
  const isEmpty = !stats || stats.total_tracks === 0;

  const handleOpenAlbum = (albumId: number) => {
    void openAlbum(albumId);
    setActiveSection("albums");
  };

  const renderAlbumShelf = (
    title: string,
    albums: AlbumSummary[],
    seeAllSection: LibrarySection = "albums"
  ) => {
    if (albums.length === 0) return null;
    return (
      <section className="space-y-3.5">
        <div className="flex items-center justify-between">
          <h2 className="text-lg font-bold tracking-tight">{title}</h2>
          <button
            type="button"
            onClick={() => setActiveSection(seeAllSection)}
            className="text-xs font-medium transition-opacity hover:opacity-75"
            style={{ color: "var(--accent)" }}
          >
            See All
          </button>
        </div>
        <div className="grid grid-cols-2 gap-5 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6">
          {albums.map((album) => (
            <div
              key={album.id}
              role="button"
              tabIndex={0}
              data-slot="home-album-card"
              onClick={() => handleOpenAlbum(album.id)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  e.stopPropagation();
                  handleOpenAlbum(album.id);
                }
              }}
              onContextMenu={(e) => openAlbumMenu(e, album.id, album.title)}
              className="group cursor-pointer rounded-lg focus-visible:outline-2 focus-visible:outline-[var(--accent)] focus-visible:outline-offset-2"
            >
              <div className="relative mb-2 overflow-hidden rounded-lg shadow-sm">
                <CoverArt
                  hash={album.cover_hash}
                  size={300}
                  alt={album.title}
                  className="aspect-square w-full transition-transform duration-300 group-hover:scale-[1.03]"
                />
                <button
                  type="button"
                  aria-label={`Play ${album.title}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    void playAlbum(album.id, false);
                  }}
                  className="absolute right-2 bottom-2 flex h-9 w-9 translate-y-1 items-center justify-center rounded-full text-white opacity-0 shadow-lg transition-all group-hover:translate-y-0 group-hover:opacity-100"
                  style={{ backgroundColor: "var(--accent)" }}
                >
                  <Play className="h-4 w-4 translate-x-[1px]" fill="currentColor" />
                </button>
              </div>
              <div className="truncate text-sm font-medium leading-snug">
                {album.title}
              </div>
              <div
                className="truncate text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                {album.artist}
              </div>
            </div>
          ))}
        </div>
      </section>
    );
  };

  const renderTrackList = (
    title: string,
    items: LibraryTrack[],
    sourceLabel: string,
    emptyNote: string
  ) => (
    <section className="group/list flex flex-col">
      <div className="mb-3 flex items-center justify-between">
        <h2 className="text-lg font-bold tracking-tight">{title}</h2>
        {items.length > 0 && (
          <button
            type="button"
            onClick={() => void playTracks(items, 0, sourceLabel, false)}
            className="text-xs font-medium opacity-0 transition-opacity group-hover/list:opacity-100 hover:underline"
            style={{ color: "var(--accent)" }}
          >
            Play all
          </button>
        )}
      </div>

      {items.length === 0 ? (
        <div
          className="flex flex-1 items-center justify-center py-8 text-xs"
          style={{ color: "var(--text-secondary)" }}
        >
          {emptyNote}
        </div>
      ) : (
        <div className="space-y-0.5">
          {items.map((track, idx) => {
            const isCurrent = track.id === currentTrackId;
            return (
              <div
                key={track.id}
                role="button"
                tabIndex={0}
                onClick={() => void playTracks(items, idx, sourceLabel, false)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    e.stopPropagation();
                    void playTracks(items, idx, sourceLabel, false);
                  }
                }}
                onContextMenu={(e) => openTrackMenu(e, track)}
                className="group flex cursor-pointer items-center gap-3 rounded-lg px-2 py-1.5 transition-colors hover:bg-[var(--bg-surface-hover)] focus-visible:outline-2 focus-visible:outline-[var(--accent)] focus-visible:outline-offset-[-2px]"
                style={{
                  backgroundColor: isCurrent ? "var(--accent-soft)" : undefined,
                }}
              >
                <div className="relative h-9 w-9 shrink-0 overflow-hidden rounded-md">
                  <CoverArt
                    hash={track.cover_hash}
                    size={300}
                    alt={track.album}
                    className="h-9 w-9"
                  />
                  {isCurrent && (
                    <div className="absolute inset-0 flex items-center justify-center bg-black/45">
                      <PlayingIndicator playing={isPlaying} />
                    </div>
                  )}
                </div>

                <div className="min-w-0 flex-1">
                  <div
                    className="truncate text-xs font-medium"
                    style={{
                      color: isCurrent ? "var(--accent)" : "var(--text-primary)",
                    }}
                  >
                    {track.title}
                  </div>
                  <div
                    className="truncate text-[11px]"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {track.artist}
                  </div>
                </div>

                <span
                  className="w-10 text-right text-[11px] tabular-nums"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {formatDurationMs(track.duration_ms)}
                </span>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );

  return (
    <div className="h-full overflow-y-auto px-8 py-7">
      <div className="mx-auto max-w-6xl space-y-10">
        {isEmpty ? (
          <div
            className="flex flex-col items-center justify-center rounded-2xl border px-6 py-16 text-center"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <h2 className="text-lg font-semibold">Your library is empty</h2>
            <p
              className="mt-2 max-w-md text-xs leading-relaxed"
              style={{ color: "var(--text-secondary)" }}
            >
              Point tonedeaf to your local music folder (FLAC, MP3, M4A/AAC,
              ALAC, WAV, Opus) to index your albums, artwork, and lyrics.
            </p>
            <button
              type="button"
              onClick={() => void addFolderDialog()}
              className="mt-5 flex items-center gap-2 rounded-full px-5 py-2.5 text-xs font-semibold text-white transition-transform active:scale-95"
              style={{ backgroundColor: "var(--accent)" }}
            >
              <Plus className="h-4 w-4" />
              Add Music Folder
            </button>
          </div>
        ) : (
          <>
            <h1
              className="border-b pb-3 text-3xl font-bold tracking-tight"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              Home
            </h1>

            {renderAlbumShelf(
              "Recently Added",
              homeFeed?.recently_added_albums ?? [],
              "recent"
            )}

            {renderAlbumShelf(
              "Heavy Rotation",
              homeFeed?.heavy_rotation_albums ?? []
            )}

            <div className="grid grid-cols-1 gap-8 lg:grid-cols-2">
              {renderTrackList(
                "Recently Played",
                homeFeed?.recently_played_tracks ?? [],
                "Recently Played",
                "Play a few songs and they will appear here."
              )}
              {renderTrackList(
                "Most Played",
                homeFeed?.most_played_tracks ?? [],
                "Most Played",
                "Your top favourites by play count will build up here."
              )}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
