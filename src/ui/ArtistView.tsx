import { Heart, Play, Shuffle } from "lucide-react";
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
                  className="flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left text-sm transition-colors hover:bg-[var(--bg-surface-hover)]/60"
                  style={{
                    backgroundColor: active ? "var(--accent-soft)" : "transparent",
                    color: active ? "var(--accent)" : "var(--text-primary)",
                  }}
                >
                  <div className="h-7 w-7 shrink-0 overflow-hidden rounded-full">
                    <CoverArt hash={artist.cover_hash} alt={artist.name} size={300} />
                  </div>
                  <span className="min-w-0 flex-1 truncate font-medium">{artist.name}</span>
                  <span className="shrink-0 text-[11px] tabular-nums opacity-65">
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
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div className="flex items-center gap-4">
                <div className="h-16 w-16 shrink-0 overflow-hidden rounded-full shadow-sm">
                  <CoverArt
                    hash={selectedArtist.artist.cover_hash}
                    alt={selectedArtist.artist.name}
                    size={300}
                  />
                </div>
                <div>
                  <span data-slot="entity-type-label" className="hidden text-xs font-medium">
                    Artist
                  </span>
                  <h2 data-slot="entity-title" className="text-3xl font-bold tracking-tight">
                    {selectedArtist.artist.name}
                  </h2>
                  <p className="mt-1 text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                    {selectedArtist.albums.length}{" "}
                    {selectedArtist.albums.length === 1 ? "album" : "albums"} ·{" "}
                    {selectedArtist.tracks.length}{" "}
                    {selectedArtist.tracks.length === 1 ? "track" : "tracks"}
                  </p>
                </div>
              </div>

              {selectedArtist.tracks.length > 0 && (
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      void playTracks(selectedArtist.tracks, 0, selectedArtist.artist.name, false)
                    }
                    className="inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-semibold text-white transition-opacity hover:opacity-90"
                    style={{ backgroundColor: "var(--accent)" }}
                  >
                    <Play className="h-3.5 w-3.5 fill-current" />
                    Play
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      void playTracks(selectedArtist.tracks, 0, selectedArtist.artist.name, true)
                    }
                    className="inline-flex items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <Shuffle className="h-3.5 w-3.5" />
                    Shuffle
                  </button>
                </div>
              )}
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
              <div className="space-y-0.5">
                {selectedArtist.tracks.map((track, idx) => {
                  const isCurrent = track.id === currentTrackId;
                  return (
                    <div
                      key={track.id}
                      onClick={() =>
                        void playTracks(selectedArtist.tracks, idx, selectedArtist.artist.name)
                      }
                      onContextMenu={(e) => openTrackMenu(e, track)}
                      className="group flex cursor-pointer items-center gap-3 rounded-lg px-2.5 py-2 transition-colors hover:bg-[var(--bg-surface-hover)]"
                      style={{
                        backgroundColor: isCurrent
                          ? "var(--accent-soft)"
                          : idx % 2 === 1
                          ? "color-mix(in srgb, var(--bg-surface) 55%, transparent)"
                          : undefined,
                      }}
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
                        className={`p-1 transition-opacity ${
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
            </section>
          </div>
        )}
      </div>
    </div>
  );
}
