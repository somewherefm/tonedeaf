import { Globe, Play, Plus, Shuffle } from "lucide-react";
import { formatDurationMs } from "../core/format";
import { useContextMenuStore } from "../core/contextMenuStore";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import type { AlbumSummary, LibraryTrack } from "../core/types";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";

function getGreeting(): string {
  const hour = new Date().getHours();
  if (hour < 12) return "Good morning";
  if (hour < 18) return "Good afternoon";
  return "Good evening";
}

function formatTotalDuration(totalMs: number): string {
  const totalMinutes = Math.floor(totalMs / 60000);
  const hours = Math.floor(totalMinutes / 60);
  const mins = totalMinutes % 60;
  if (hours === 0) return `${mins}m`;
  return `${hours}h ${mins}m`;
}

export function HomeView() {
  const homeFeed = useLibraryStore((s) => s.homeFeed);
  const albums = useLibraryStore((s) => s.albums);
  const tracks = useLibraryStore((s) => s.tracks);
  const musicbrainzEnabled = useLibraryStore((s) => s.musicbrainzEnabled);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const openTrackEditor = useLibraryStore((s) => s.openTrackEditor);
  const openAlbumEditor = useLibraryStore((s) => s.openAlbumEditor);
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
  const unknownTrack = tracks.find(
    (t) => t.artist === "Unknown Artist" || t.album === "Unknown Album"
  );
  const unknownAlbum = albums.find(
    (a) => a.title === "Unknown Album" || a.artist === "Unknown Artist"
  );

  const handleOpenAlbum = (albumId: number) => {
    void openAlbum(albumId);
    setActiveSection("albums");
  };

  const renderAlbumShelf = (title: string, albums: AlbumSummary[]) => {
    if (albums.length === 0) return null;
    return (
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <h2 className="text-base font-semibold tracking-tight">{title}</h2>
          <button
            type="button"
            onClick={() => setActiveSection("albums")}
            className="text-xs font-medium transition-opacity hover:opacity-80"
            style={{ color: "var(--accent)" }}
          >
            See all
          </button>
        </div>
        <div className="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6">
          {albums.map((album) => (
            <div
              key={album.id}
              onClick={() => handleOpenAlbum(album.id)}
              onContextMenu={(e) => openAlbumMenu(e, album.id, album.title)}
              className="group cursor-pointer rounded-xl p-2 transition-colors hover:bg-[var(--bg-surface)]"
            >
              <div className="relative mb-2.5 overflow-hidden rounded-lg shadow-sm">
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
    <section
      className="flex flex-col rounded-2xl border p-4"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="mb-3 flex items-center justify-between">
        <h2 className="text-sm font-semibold tracking-tight">{title}</h2>
        {items.length > 0 && (
          <button
            type="button"
            onClick={() => void playTracks(items, 0, sourceLabel, false)}
            className="flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors hover:brightness-95"
            style={{
              backgroundColor: "var(--accent-soft)",
              color: "var(--accent)",
            }}
          >
            <Play className="h-3 w-3" fill="currentColor" />
            Play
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
        <div className="space-y-1">
          {items.map((track, idx) => {
            const isCurrent = track.id === currentTrackId;
            return (
              <div
                key={track.id}
                onClick={() => void playTracks(items, idx, sourceLabel, false)}
                onContextMenu={(e) => openTrackMenu(e, track)}
                className="group flex cursor-pointer items-center gap-3 rounded-lg px-2 py-1.5 transition-colors hover:bg-[var(--bg-surface-hover)]"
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

                {track.play_count > 0 && (
                  <span
                    className="hidden rounded px-1.5 py-0.5 text-[10px] tabular-nums sm:inline"
                    style={{
                      backgroundColor: "var(--bg-canvas)",
                      color: "var(--text-secondary)",
                    }}
                  >
                    {track.play_count}×
                  </span>
                )}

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
      <div className="mx-auto max-w-6xl space-y-8">
        {/* Hero Header */}
        <header className="flex flex-wrap items-end justify-between gap-4">
          <div>
            <p
              className="text-xs font-medium tracking-wider uppercase"
              style={{ color: "var(--accent)" }}
            >
              Listen Now
            </p>
            <h1 className="mt-1 text-3xl font-semibold tracking-tight">
              {getGreeting()}
            </h1>
            {stats && stats.total_tracks > 0 && (
              <p
                className="mt-1.5 text-xs tabular-nums"
                style={{ color: "var(--text-secondary)" }}
              >
                {stats.total_albums} albums · {stats.total_artists} artists ·{" "}
                {stats.total_tracks} tracks ·{" "}
                {formatTotalDuration(stats.total_duration_ms)}
              </p>
            )}
          </div>

          <div className="flex items-center gap-2.5">
            {(unknownTrack || unknownAlbum) && (
              <button
                type="button"
                onClick={() => {
                  if (unknownTrack) openTrackEditor(unknownTrack);
                  else if (unknownAlbum) void openAlbumEditor(unknownAlbum.id);
                }}
                className="flex items-center gap-1.5 rounded-full border px-3.5 py-2 text-xs font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
                style={{
                  backgroundColor: "var(--accent-soft)",
                  borderColor: "var(--accent)",
                  color: "var(--accent)",
                }}
              >
                <Globe className="h-3.5 w-3.5" />
                {musicbrainzEnabled ? "Identify Unknown" : "Fix Unknown Tags"}
              </button>
            )}
            {tracks.length > 0 && (
              <button
                type="button"
                onClick={() =>
                  void playTracks(tracks, 0, "Library Shuffle", true)
                }
                className="flex items-center gap-2 rounded-full px-4 py-2 text-xs font-semibold text-white shadow-sm transition-transform active:scale-95"
                style={{ backgroundColor: "var(--accent)" }}
              >
                <Shuffle className="h-3.5 w-3.5" />
                Shuffle All
              </button>
            )}
            <button
              type="button"
              onClick={() => void addFolderDialog()}
              className="flex items-center gap-1.5 rounded-full border px-3.5 py-2 text-xs font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            >
              <Plus className="h-3.5 w-3.5" />
              Add Folder
            </button>
          </div>
        </header>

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
              Point Tonedeaf to your local music folder (FLAC, MP3, M4A/AAC,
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
            {renderAlbumShelf(
              "Recently Added",
              homeFeed?.recently_added_albums ?? []
            )}

            {renderAlbumShelf(
              "Heavy Rotation",
              homeFeed?.heavy_rotation_albums ?? []
            )}

            <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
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
