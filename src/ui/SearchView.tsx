import { Heart } from "lucide-react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";
import { TrackActionsMenu } from "./TrackActionsMenu";

export function SearchView({ query }: { query: string }) {
  const results = useLibraryStore((s) => s.searchResults);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const selectArtist = useLibraryStore((s) => s.selectArtist);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const setSearchQuery = usePlayerStore((s) => s.setSearchQuery);
  const playTracks = usePlayerStore((s) => s.playTracks);
  const currentTrackId = usePlayerStore((s) => s.currentTrack?.id ?? null);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);
  const openAlbumMenu = useContextMenuStore((s) => s.openAlbumMenu);

  if (!results) return null;

  const isEmpty =
    results.albums.length === 0 &&
    results.artists.length === 0 &&
    results.tracks.length === 0;

  return (
    <div className="h-full overflow-y-auto px-8 py-6 space-y-8">
      <div>
        <h2 className="text-2xl font-bold tracking-tight">Search</h2>
        <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
          Results for "{query}"
        </p>
      </div>

      {isEmpty && (
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          No matching albums, artists, or tracks found.
        </p>
      )}

      {results.artists.length > 0 && (
        <section>
          <h3 className="mb-3 text-sm font-semibold">Artists</h3>
          <div className="flex flex-wrap gap-2">
            {results.artists.map((artist) => (
              <button
                key={artist.id}
                type="button"
                onClick={() => {
                  setSearchQuery("");
                  setActiveSection("artists");
                  void selectArtist(artist.id);
                }}
                className="rounded-full border px-3.5 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {artist.name}
              </button>
            ))}
          </div>
        </section>
      )}

      {results.albums.length > 0 && (
        <section>
          <h3 className="mb-3 text-sm font-semibold">Albums</h3>
          <div className="grid grid-cols-2 gap-4 sm:grid-cols-4 lg:grid-cols-6">
            {results.albums.map((album) => (
              <button
                key={album.id}
                type="button"
                onClick={() => {
                  setSearchQuery("");
                  setActiveSection("albums");
                  void openAlbum(album.id);
                }}
                onContextMenu={(e) => openAlbumMenu(e, album.id, album.title)}
                className="text-left"
              >
                <CoverArt hash={album.cover_hash} alt={album.title} size={300} />
                <p className="mt-1.5 truncate text-xs font-medium">{album.title}</p>
                <p className="truncate text-[11px]" style={{ color: "var(--text-secondary)" }}>
                  {album.artist}
                </p>
              </button>
            ))}
          </div>
        </section>
      )}

      {results.tracks.length > 0 && (
        <section>
          <h3 className="mb-3 text-sm font-semibold">Tracks</h3>
          <div className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
            {results.tracks.map((track, idx) => {
              const isCurrent = track.id === currentTrackId;
              return (
                <div
                  key={track.id}
                  onClick={() => void playTracks(results.tracks, idx, `Search: ${query}`)}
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
        </section>
      )}
    </div>
  );
}
