import { Globe, Heart, Shuffle } from "lucide-react";
import { useMemo } from "react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { CoverArt } from "./CoverArt";
import { PlayingIndicator } from "./PlayingIndicator";
import { TrackActionsMenu } from "./TrackActionsMenu";

function formatTotalHours(ms: number): string {
  const mins = Math.floor(ms / 60_000);
  const hours = Math.floor(mins / 60);
  const rem = mins % 60;
  if (hours === 0) return `${mins}m`;
  return `${hours}h ${rem}m`;
}

export function StatsView() {
  const homeFeed = useLibraryStore((s) => s.homeFeed);
  const listeningStats = useLibraryStore((s) => s.listeningStats);
  const tracks = useLibraryStore((s) => s.tracks);
  const albums = useLibraryStore((s) => s.albums);
  const musicbrainzEnabled = useLibraryStore((s) => s.musicbrainzEnabled);
  const openTrackEditor = useLibraryStore((s) => s.openTrackEditor);
  const openAlbumEditor = useLibraryStore((s) => s.openAlbumEditor);
  const selectArtist = useLibraryStore((s) => s.selectArtist);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);

  const playTracks = usePlayerStore((s) => s.playTracks);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const currentTrackId = usePlayerStore((s) => s.currentTrack?.id ?? null);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);

  const stats = homeFeed?.stats;
  const mostPlayed = homeFeed?.most_played_tracks ?? [];
  const unknownTrack = tracks.find(
    (t) =>
      t.source_kind !== "gdrive" &&
      (t.artist === "Unknown Artist" || t.album === "Unknown Album")
  );
  const unknownAlbum = albums.find(
    (a) =>
      a.source_kind !== "gdrive" &&
      (a.title === "Unknown Album" || a.artist === "Unknown Artist")
  );

  const dayMap = new Map<string, number>();
  for (const d of listeningStats?.daily_counts ?? []) {
    dayMap.set(d.date, d.count);
  }
  const heatmapDays: { date: string; count: number }[] = [];
  const today = new Date();
  for (let i = 83; i >= 0; i--) {
    const dt = new Date(today);
    dt.setDate(today.getDate() - i);
    const iso = `${dt.getFullYear()}-${String(dt.getMonth() + 1).padStart(2, "0")}-${String(
      dt.getDate()
    ).padStart(2, "0")}`;
    heatmapDays.push({ date: iso, count: dayMap.get(iso) ?? 0 });
  }
  const maxDay = Math.max(1, ...heatmapDays.map((d) => d.count));
  const maxHour = Math.max(1, ...(listeningStats?.hourly_counts ?? [1]));
  const peakHour = listeningStats
    ? listeningStats.hourly_counts.indexOf(Math.max(...listeningStats.hourly_counts))
    : 0;

  const formatBreakdown = useMemo(() => {
    const counts = new Map<string, number>();
    for (const t of tracks) {
      const codec = (t.codec || "Unknown").toUpperCase();
      counts.set(codec, (counts.get(codec) ?? 0) + 1);
    }
    const total = Math.max(1, tracks.length);
    return Array.from(counts.entries())
      .map(([codec, count]) => ({
        codec,
        count,
        pct: Math.round((count / total) * 100),
      }))
      .sort((a, b) => b.count - a.count);
  }, [tracks]);

  const overviewTiles = [
    { label: "Total Tracks", value: String(stats?.total_tracks ?? 0) },
    { label: "Albums", value: String(stats?.total_albums ?? 0) },
    { label: "Artists", value: String(stats?.total_artists ?? 0) },
    { label: "Library Duration", value: formatTotalHours(stats?.total_duration_ms ?? 0) },
    { label: "Total Plays", value: String(listeningStats?.total_plays ?? 0) },
    { label: "Time Listened", value: formatTotalHours(listeningStats?.total_listening_ms ?? 0) },
  ];

  return (
    <div className="h-full overflow-y-auto px-8 py-7">
      <div className="mx-auto max-w-6xl space-y-8">
        <header className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-3xl font-bold tracking-tight">Statistics</h1>
            <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
              Library overview, listening habits, and format breakdown.
            </p>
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
                onClick={() => void playTracks(tracks, 0, "Library Shuffle", true)}
                className="flex items-center gap-2 rounded-full px-4 py-2 text-xs font-semibold shadow-sm transition-transform active:scale-95"
                style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
              >
                <Shuffle className="h-3.5 w-3.5" />
                Shuffle All
              </button>
            )}
          </div>
        </header>

        {/* Overview metrics */}
        <section className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
          {overviewTiles.map((tile) => (
            <div
              key={tile.label}
              className="rounded-xl border px-4 py-3"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <p className="text-[11px] font-medium" style={{ color: "var(--text-secondary)" }}>
                {tile.label}
              </p>
              <p className="mt-1 text-xl font-bold tracking-tight tabular-nums">{tile.value}</p>
            </div>
          ))}
        </section>

        {/* Listening Analytics */}
        {listeningStats && listeningStats.total_plays > 0 ? (
          <section
            className="grid gap-6 rounded-xl border p-5 lg:grid-cols-3"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            {/* 12-week heatmap */}
            <div className="space-y-3">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold">Activity (12 Weeks)</span>
                <span className="text-[11px] tabular-nums" style={{ color: "var(--text-secondary)" }}>
                  {listeningStats.total_plays} plays
                </span>
              </div>
              <div className="grid grid-flow-col grid-rows-7 gap-1">
                {heatmapDays.map((d) => {
                  const ratio = d.count / maxDay;
                  const bg =
                    d.count === 0
                      ? "var(--bg-sidebar)"
                      : ratio < 0.35
                      ? "color-mix(in srgb, var(--accent) 32%, var(--bg-sidebar))"
                      : ratio < 0.7
                      ? "color-mix(in srgb, var(--accent) 65%, var(--bg-sidebar))"
                      : "var(--accent)";
                  return (
                    <div
                      key={d.date}
                      title={`${d.date}: ${d.count} ${d.count === 1 ? "play" : "plays"}`}
                      className="h-2.5 w-2.5 rounded-[2px]"
                      style={{ backgroundColor: bg }}
                    />
                  );
                })}
              </div>
            </div>

            {/* 24-hour listening clock */}
            <div className="space-y-3">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold">Listening Clock (24h)</span>
                <span className="text-[11px] tabular-nums" style={{ color: "var(--text-secondary)" }}>
                  Peak {String(peakHour).padStart(2, "0")}:00
                </span>
              </div>
              <div className="flex h-20 items-end gap-0.5 pt-2">
                {listeningStats.hourly_counts.map((cnt, hr) => {
                  const pct = cnt > 0 ? Math.max(12, Math.round((cnt / maxHour) * 100)) : 4;
                  return (
                    <div
                      key={hr}
                      title={`${String(hr).padStart(2, "0")}:00 — ${cnt} plays`}
                      className="flex-1 rounded-t-sm transition-all"
                      style={{
                        height: `${pct}%`,
                        backgroundColor:
                          cnt > 0
                            ? hr === peakHour
                              ? "var(--accent)"
                              : "color-mix(in srgb, var(--accent) 55%, var(--bg-sidebar))"
                            : "var(--bg-sidebar)",
                      }}
                    />
                  );
                })}
              </div>
              <div
                className="flex justify-between text-[10px] tabular-nums"
                style={{ color: "var(--text-secondary)" }}
              >
                <span>00h</span>
                <span>06h</span>
                <span>12h</span>
                <span>18h</span>
                <span>23h</span>
              </div>
            </div>

            {/* Top artists */}
            <div className="space-y-2">
              <span className="block text-xs font-semibold">Top Artists</span>
              <div className="space-y-1.5">
                {listeningStats.top_artists.map((ar) => {
                  const topPlays = listeningStats.top_artists[0]?.plays || 1;
                  return (
                    <button
                      key={ar.artist_id}
                      type="button"
                      onClick={() => {
                        setActiveSection("artists");
                        void selectArtist(ar.artist_id);
                      }}
                      className="block w-full space-y-0.5 rounded-md px-1 py-0.5 text-left transition-colors hover:bg-[var(--bg-surface-hover)]"
                    >
                      <div className="flex justify-between text-[11px]">
                        <span className="truncate pr-2 font-medium">{ar.name}</span>
                        <span className="shrink-0 tabular-nums" style={{ color: "var(--text-secondary)" }}>
                          {ar.plays}
                        </span>
                      </div>
                      <div className="h-1.5 overflow-hidden rounded-full" style={{ backgroundColor: "var(--bg-sidebar)" }}>
                        <div
                          className="h-full rounded-full"
                          style={{
                            width: `${Math.round((ar.plays / topPlays) * 100)}%`,
                            backgroundColor: "var(--accent)",
                          }}
                        />
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          </section>
        ) : (
          <section
            className="rounded-xl border p-6 text-center text-xs"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-secondary)",
            }}
          >
            Play a few tracks to build your listening heatmap, 24-hour clock, and top artists.
          </section>
        )}

        {/* Format Breakdown + Most Played Tracks */}
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
          <section
            className="rounded-xl border p-5"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <h2 className="mb-4 text-sm font-semibold">Audio Format Breakdown</h2>
            {formatBreakdown.length === 0 ? (
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                No tracks indexed yet.
              </p>
            ) : (
              <div className="space-y-3">
                {formatBreakdown.map((item) => (
                  <div key={item.codec} className="space-y-1">
                    <div className="flex items-center justify-between text-xs">
                      <span className="font-semibold">{item.codec}</span>
                      <span className="tabular-nums" style={{ color: "var(--text-secondary)" }}>
                        {item.count} {item.count === 1 ? "track" : "tracks"} ({item.pct}%)
                      </span>
                    </div>
                    <div
                      className="h-1.5 overflow-hidden rounded-full"
                      style={{ backgroundColor: "var(--bg-sidebar)" }}
                    >
                      <div
                        className="h-full rounded-full"
                        style={{
                          width: `${Math.max(3, item.pct)}%`,
                          backgroundColor: "var(--accent)",
                        }}
                      />
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>

          <section
            className="rounded-xl border p-5"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <h2 className="mb-3 text-sm font-semibold">Most Played Tracks</h2>
            {mostPlayed.length === 0 ? (
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                Play counts will appear here as you listen.
              </p>
            ) : (
              <div className="space-y-0.5">
                {mostPlayed.map((track, idx) => {
                  const isCurrent = track.id === currentTrackId;
                  return (
                    <div
                      key={track.id}
                      onClick={() => void playTracks(mostPlayed, idx, "Most Played", false)}
                      onContextMenu={(e) => openTrackMenu(e, track)}
                      className="group flex cursor-pointer items-center gap-3 rounded-lg px-2 py-1.5 transition-colors hover:bg-[var(--bg-surface-hover)]"
                      style={{
                        backgroundColor: isCurrent ? "var(--accent-soft)" : undefined,
                      }}
                    >
                      <div className="relative h-8 w-8 shrink-0 overflow-hidden rounded">
                        <CoverArt hash={track.cover_hash} alt={track.album} size={300} />
                        {isCurrent && (
                          <div className="absolute inset-0 flex items-center justify-center bg-black/45">
                            <PlayingIndicator playing={isPlaying} />
                          </div>
                        )}
                      </div>
                      <div className="min-w-0 flex-1">
                        <p
                          className="truncate text-xs font-medium"
                          style={{ color: isCurrent ? "var(--accent)" : undefined }}
                        >
                          {track.title}
                        </p>
                        <p className="truncate text-[11px]" style={{ color: "var(--text-secondary)" }}>
                          {track.artist}
                        </p>
                      </div>
                      <span
                        className="text-[11px] font-medium tabular-nums"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {track.play_count} plays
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
                      >
                        <Heart
                          className="h-3.5 w-3.5"
                          style={{
                            color: track.is_favourite ? "var(--accent)" : "var(--text-secondary)",
                            fill: track.is_favourite ? "var(--accent)" : "none",
                          }}
                        />
                      </button>
                      <TrackActionsMenu trackId={track.id} revealOnGroupHover />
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
        </div>
      </div>
    </div>
  );
}
