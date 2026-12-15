import { Heart } from "lucide-react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";
import { TrackActionsMenu } from "./TrackActionsMenu";

export function ArtistView() {
  const artists = useLibraryStore((s) => s.artists);
  const selectedArtistId = useLibraryStore((s) => s.selectedArtistId);
  const selectedArtist = useLibraryStore((s) => s.selectedArtist);
  const selectArtist = useLibraryStore((s) => s.selectArtist);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const playTracks = usePlayerStore((s) => s.playTracks);
  const currentTrackId = usePlayerStore((s) => s.currentTrack?.id ?? null);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);
  const openAlbumMenu = useContextMenuStore((s) => s.openAlbumMenu);

  if (artists.length === 0) {
    return (
      <div className="flex h-full items-center justify-center p-8 text-center">
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          No artists indexed yet.
        </p>
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-0">
      <div
        className="w-64 shrink-0 overflow-y-auto border-r p-3"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <h2 className="mb-3 px-2 text-lg font-bold tracking-tight">Artists</h2>
        <ul className="space-y-0.5">
          {artists.map((artist) => {
            const active = artist.id === selectedArtistId;
            return (
              <li key={artist.id}>
                <button
                  type="button"
                  onClick={() => void selectArtist(artist.id)}
                  className="flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-sm transition-colors"
                  style={{
                    backgroundColor: active ? "var(--accent-soft)" : "transparent",
                    color: active ? "var(--accent)" : "var(--text-primary)",
                  }}
                >
                  <span className="truncate font-medium">{artist.name}</span>
                  <span className="ml-2 text-[11px] tabular-nums opacity-65">
                    {artist.album_count}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      </div>

      <div className="min-w-0 flex-1 overflow-y-auto p-8">
        {selectedArtist && (
          <div className="space-y-8">
            <div>
              <h2 className="text-3xl font-bold tracking-tight">{selectedArtist.artist.name}</h2>
              <p className="mt-1 text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                {selectedArtist.albums.length}{" "}
                {selectedArtist.albums.length === 1 ? "album" : "albums"} ·{" "}
                {selectedArtist.tracks.length}{" "}
                {selectedArtist.tracks.length === 1 ? "track" : "tracks"}
              </p>
            </div>

            <section>
              <h3 className="mb-3 text-sm font-semibold">Albums</h3>
              <div className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4">
                {selectedArtist.albums.map((album) => (
                  <button
                    key={album.id}
                    type="button"
                    onClick={() => {
                      setActiveSection("albums");
                      void openAlbum(album.id);
                    }}
                    onContextMenu={(e) => openAlbumMenu(e, album.id, album.title)}
                    className="text-left"
                  >
                    <CoverArt hash={album.cover_hash} alt={album.title} size={300} />
                    <p className="mt-2 truncate text-sm font-medium">{album.title}</p>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      {album.year ?? "Unknown Year"}
                    </p>
                  </button>
                ))}
              </div>
            </section>

            <section>
              <h3 className="mb-3 text-sm font-semibold">All Tracks</h3>
              <div className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
                {selectedArtist.tracks.map((track, idx) => {
                  const isCurrent = track.id === currentTrackId;
                  return (
                    <div
                      key={track.id}
                      onClick={() =>
                        void playTracks(selectedArtist.tracks, idx, selectedArtist.artist.name)
                      }
                      onContextMenu={(e) => openTrackMenu(e, track)}
                      className="flex cursor-pointer items-center gap-3 rounded-lg px-2 py-2 hover:bg-[var(--bg-surface-hover)]"
                      style={{ backgroundColor: isCurrent ? "var(--accent-soft)" : undefined }}
                    >
                      {isCurrent && <PlayingIndicator playing={isPlaying} />}
                      <div className="min-w-0 flex-1">
                        <p
                          className="truncate text-sm font-medium"
                          style={{ color: isCurrent ? "var(--accent)" : undefined }}
                        >
                          {track.title}
                        </p>
                        <p className="truncate text-xs" style={{ color: "var(--text-secondary)" }}>
                          {track.artist !== selectedArtist.artist.name
                            ? `${track.artist} · ${track.album}`
                            : track.album}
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
          </div>
        )}
      </div>
    </div>
  );
}
