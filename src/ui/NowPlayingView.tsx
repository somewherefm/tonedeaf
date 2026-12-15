import {
  ChevronDown,
  Globe,
  Heart,
  ListOrdered,
  Mic2,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { resolveEffectiveMode, useThemeStore } from "../core/themeStore";
import type { LyricsResult } from "../core/types";
import { CoverArt } from "./CoverArt";
import { Slider } from "./CustomControls";

export function NowPlayingView() {
  const nowPlayingOpen = usePlayerStore((s) => s.nowPlayingOpen);
  const toggleNowPlaying = usePlayerStore((s) => s.toggleNowPlaying);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const status = usePlayerStore((s) => s.status);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const lastTickPerfMs = usePlayerStore((s) => s.lastTickPerfMs);
  const shuffleEnabled = usePlayerStore((s) => s.shuffleEnabled);
  const repeatMode = usePlayerStore((s) => s.repeatMode);
  const queueSnapshot = usePlayerStore((s) => s.queueSnapshot);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const toggleQueue = usePlayerStore((s) => s.toggleQueue);

  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const toggleShuffle = usePlayerStore((s) => s.toggleShuffle);
  const cycleRepeat = usePlayerStore((s) => s.cycleRepeat);
  const seekMs = usePlayerStore((s) => s.seekMs);

  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const selectArtist = useLibraryStore((s) => s.selectArtist);
  const albums = useLibraryStore((s) => s.albums);
  const tracks = useLibraryStore((s) => s.tracks);
  const getLyrics = useLibraryStore((s) => s.getLyrics);
  const fetchOnlineLyrics = useLibraryStore((s) => s.fetchOnlineLyrics);

  const mode = useThemeStore((s) => s.mode);
  const artworkAccent = useThemeStore((s) => s.artworkAccent);
  const currentAccent = useThemeStore((s) => s.currentAccent);

  const [draggingMs, setDraggingMs] = useState<number | null>(null);
  const [displayMs, setDisplayMs] = useState(0);
  const [lyrics, setLyrics] = useState<LyricsResult | null>(null);
  const [lyricsLoading, setLyricsLoading] = useState(false);
  const [lyricsFetchingOnline, setLyricsFetchingOnline] = useState(false);
  const [onlineStatusNote, setOnlineStatusNote] = useState<string | null>(null);
  const lineRefs = useRef<Map<number, HTMLButtonElement>>(new Map());

  useEffect(() => {
    if (draggingMs !== null) {
      setDisplayMs(draggingMs);
      return;
    }
    if (status !== "playing") {
      setDisplayMs(positionMs);
      return;
    }
    let rafId = 0;
    const step = () => {
      const elapsed = performance.now() - lastTickPerfMs;
      setDisplayMs(
        durationMs > 0 ? Math.min(durationMs, positionMs + elapsed) : positionMs + elapsed
      );
      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
    return () => cancelAnimationFrame(rafId);
  }, [status, positionMs, durationMs, lastTickPerfMs, draggingMs]);

  const syncedTrack =
    currentTrack && (tracks.find((t) => t.id === currentTrack.id) ?? currentTrack);

  useEffect(() => {
    if (!nowPlayingOpen || !syncedTrack) return;
    let active = true;
    setLyricsLoading(true);
    setOnlineStatusNote(null);
    void getLyrics(syncedTrack.id)
      .then((res) => {
        if (active) setLyrics(res);
      })
      .finally(() => {
        if (active) setLyricsLoading(false);
      });
    return () => {
      active = false;
    };
  }, [nowPlayingOpen, syncedTrack?.id, getLyrics]);

  const effectivePos = draggingMs ?? displayMs;

  const activeLineIndex = useMemo(() => {
    if (!lyrics || !lyrics.synced) return -1;
    let idx = -1;
    for (let i = 0; i < lyrics.lines.length; i++) {
      const t = lyrics.lines[i].time_ms;
      if (t !== null && t <= effectivePos + 120) {
        idx = i;
      } else if (t !== null && t > effectivePos + 120) {
        break;
      }
    }
    return idx;
  }, [lyrics, effectivePos]);

  useEffect(() => {
    if (!nowPlayingOpen || activeLineIndex < 0) return;
    const el = lineRefs.current.get(activeLineIndex);
    el?.scrollIntoView({ behavior: "smooth", block: "center" });
  }, [nowPlayingOpen, activeLineIndex]);

  if (!nowPlayingOpen) return null;

  const effectiveMode = resolveEffectiveMode(mode);
  const accentColor =
    artworkAccent && currentAccent
      ? effectiveMode === "dark"
        ? currentAccent.dark_hex
        : currentAccent.light_hex
      : "var(--accent)";

  const maxMs = Math.max(durationMs, 1);

  const upNextCount =
    queueSnapshot.cursor !== null
      ? Math.max(0, queueSnapshot.items.length - queueSnapshot.cursor - 1)
      : queueSnapshot.items.length;

  const handleFetchOnlineLyrics = async () => {
    if (!syncedTrack || lyricsFetchingOnline) return;
    setLyricsFetchingOnline(true);
    setOnlineStatusNote(null);
    try {
      const res = await fetchOnlineLyrics(syncedTrack.id);
      if (res) {
        setLyrics(res);
      } else {
        setOnlineStatusNote("No matching lyrics found on LRCLIB.");
      }
    } catch (err) {
      setOnlineStatusNote(err instanceof Error ? err.message : String(err));
    } finally {
      setLyricsFetchingOnline(false);
    }
  };

  return (
    <div
      className="animate-panel-in fixed inset-0 z-50 flex flex-col overflow-hidden transition-colors duration-300"
      style={{
        backgroundColor: "var(--bg-canvas)",
        backgroundImage:
          artworkAccent && currentAccent
            ? `radial-gradient(circle at 25% 35%, color-mix(in srgb, ${accentColor} 18%, transparent), transparent 62%)`
            : undefined,
      }}
    >
      {/* Top Bar */}
      <header className="flex shrink-0 items-center justify-between px-8 py-4">
        <button
          type="button"
          onClick={toggleNowPlaying}
          className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium opacity-75 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
        >
          <ChevronDown className="h-4 w-4" />
          Back to Library
        </button>

        {queueSnapshot.queue_source && (
          <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
            Playing from {queueSnapshot.queue_source}
          </span>
        )}

        <button
          type="button"
          onClick={() => {
            toggleNowPlaying();
            toggleQueue();
          }}
          className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium opacity-75 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
        >
          <ListOrdered className="h-4 w-4" />
          Up Next ({upNextCount})
        </button>
      </header>

      {/* Main 2-column stage: Artwork + Controls | Synced Lyrics */}
      <div className="mx-auto grid min-h-0 w-full max-w-6xl flex-1 grid-cols-1 items-center gap-10 px-8 pb-8 lg:grid-cols-2">
        {/* Left column: Artwork & Controls */}
        <div className="mx-auto flex w-full max-w-md flex-col items-center gap-6">
          <div className="w-64 overflow-hidden rounded-2xl shadow-2xl sm:w-80">
            <CoverArt
              hash={syncedTrack?.cover_hash ?? null}
              alt={syncedTrack?.album ?? "Now Playing"}
              size={800}
            />
          </div>

          <div className="w-full space-y-2 text-center">
            <div className="flex items-center justify-center gap-3">
              <h2 className="truncate text-2xl font-bold tracking-tight">
                {syncedTrack?.title ?? "Nothing Playing"}
              </h2>
              {syncedTrack && (
                <button
                  type="button"
                  onClick={() => void toggleFavourite(syncedTrack.id)}
                  className="shrink-0 rounded-full p-1.5 hover:bg-[var(--bg-surface-hover)]"
                  title="Toggle Favourite"
                >
                  <Heart
                    className="h-5 w-5"
                    style={{
                      color: syncedTrack.is_favourite ? accentColor : "var(--text-secondary)",
                      fill: syncedTrack.is_favourite ? accentColor : "none",
                    }}
                  />
                </button>
              )}
            </div>

            {syncedTrack && (
              <p className="truncate text-sm font-medium" style={{ color: "var(--text-secondary)" }}>
                <button
                  type="button"
                  onClick={() => {
                    const mainArtistId =
                      albums.find((a) => a.id === syncedTrack.album_id)?.artist_id ??
                      syncedTrack.artist_id;
                    toggleNowPlaying();
                    setActiveSection("artists");
                    void selectArtist(mainArtistId);
                  }}
                  className="hover:underline"
                  style={{ color: accentColor }}
                >
                  {syncedTrack.artist}
                </button>
                {" · "}
                <button
                  type="button"
                  onClick={() => {
                    toggleNowPlaying();
                    setActiveSection("albums");
                    void openAlbum(syncedTrack.album_id);
                  }}
                  className="hover:underline"
                >
                  {syncedTrack.album}
                </button>
              </p>
            )}

            {syncedTrack && (
              <p className="text-[11px] font-medium opacity-60">
                {syncedTrack.codec}
                {syncedTrack.sample_rate
                  ? ` · ${(syncedTrack.sample_rate / 1000).toFixed(1)} kHz`
                  : ""}
                {syncedTrack.bitrate_kbps ? ` · ${syncedTrack.bitrate_kbps} kbps` : ""}
              </p>
            )}
          </div>

          {/* Scrubber */}
          <div className="w-full space-y-1">
            <Slider
              min={0}
              max={maxMs}
              step={100}
              disabled={!syncedTrack || durationMs === 0}
              value={Math.min(effectivePos, maxMs)}
              ariaLabel="Playback position"
              alwaysShowThumb
              onChange={(v) => setDraggingMs(v)}
              onChangeEnd={(v) => {
                setDraggingMs(null);
                void seekMs(v);
              }}
            />
            <div
              className="flex justify-between text-xs tabular-nums"
              style={{ color: "var(--text-secondary)" }}
            >
              <span>{formatDurationMs(effectivePos)}</span>
              <span>{formatDurationMs(durationMs)}</span>
            </div>
          </div>

          {/* Controls */}
          <div className="flex items-center gap-7">
            <button
              type="button"
              onClick={() => void toggleShuffle()}
              style={{
                color: shuffleEnabled ? accentColor : "var(--text-secondary)",
                opacity: shuffleEnabled ? 1 : 0.7,
              }}
            >
              <Shuffle className="h-5 w-5" />
            </button>

            <button
              type="button"
              disabled={!syncedTrack}
              onClick={() => void playPrev()}
              className="opacity-85 hover:opacity-100 disabled:opacity-30"
            >
              <SkipBack className="h-6 w-6" />
            </button>

            <button
              type="button"
              disabled={!syncedTrack}
              onClick={() => void togglePlayPause()}
              className="flex h-14 w-14 items-center justify-center rounded-full shadow-lg transition-transform active:scale-95 disabled:opacity-40"
              style={{ backgroundColor: "var(--text-primary)", color: "var(--bg-canvas)" }}
            >
              {isPlaying ? (
                <Pause className="h-6 w-6" />
              ) : (
                <Play className="h-6 w-6 translate-x-0.5" />
              )}
            </button>

            <button
              type="button"
              disabled={!syncedTrack}
              onClick={() => void playNext()}
              className="opacity-85 hover:opacity-100 disabled:opacity-30"
            >
              <SkipForward className="h-6 w-6" />
            </button>

            <button
              type="button"
              onClick={() => void cycleRepeat()}
              style={{
                color: repeatMode !== "off" ? accentColor : "var(--text-secondary)",
                opacity: repeatMode !== "off" ? 1 : 0.7,
              }}
            >
              {repeatMode === "one" ? (
                <Repeat1 className="h-5 w-5" />
              ) : (
                <Repeat className="h-5 w-5" />
              )}
            </button>
          </div>
        </div>

        {/* Right column: Synced Lyrics Panel */}
        <section
          className="flex h-full max-h-[560px] min-h-[280px] flex-col rounded-2xl border p-5"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div
            className="mb-3 flex shrink-0 items-center justify-between border-b pb-3"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <div className="flex items-center gap-2">
              <Mic2 className="h-4 w-4" style={{ color: accentColor }} />
              <h3 className="text-sm font-semibold">Lyrics</h3>
              {lyrics && (
                <span
                  className="rounded-full px-2 py-0.5 text-[10px] font-medium"
                  style={{
                    backgroundColor: "var(--accent-soft)",
                    color: accentColor,
                  }}
                >
                  {lyrics.synced ? `${lyrics.source} · Synced` : lyrics.source}
                </span>
              )}
            </div>

            {syncedTrack && (
              <button
                type="button"
                disabled={lyricsFetchingOnline}
                onClick={() => void handleFetchOnlineLyrics()}
                className="flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] font-medium transition-colors hover:bg-[var(--bg-surface-hover)] disabled:opacity-50"
                style={{
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-secondary)",
                }}
              >
                <Globe className="h-3 w-3" />
                {lyricsFetchingOnline ? "Searching..." : "Fetch LRCLIB"}
              </button>
            )}
          </div>

          <div className="min-h-0 flex-1 overflow-y-auto pr-2">
            {!syncedTrack ? (
              <div
                className="flex h-full items-center justify-center text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                Play a track to see lyrics.
              </div>
            ) : lyricsLoading ? (
              <div
                className="flex h-full items-center justify-center text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                Checking local lyrics...
              </div>
            ) : !lyrics || lyrics.lines.length === 0 ? (
              <div className="flex h-full flex-col items-center justify-center gap-3 text-center">
                <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                  No embedded tag or sidecar .lrc found for this track.
                </p>
                <button
                  type="button"
                  disabled={lyricsFetchingOnline}
                  onClick={() => void handleFetchOnlineLyrics()}
                  className="flex items-center gap-2 rounded-full px-4 py-2 text-xs font-semibold text-white transition-transform active:scale-95 disabled:opacity-50"
                  style={{ backgroundColor: accentColor }}
                >
                  <Globe className="h-3.5 w-3.5" />
                  {lyricsFetchingOnline ? "Searching LRCLIB..." : "Search Lyrics on LRCLIB"}
                </button>
                {onlineStatusNote && (
                  <p className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
                    {onlineStatusNote}
                  </p>
                )}
              </div>
            ) : (
              <div className="space-y-1.5 py-6">
                {lyrics.lines.map((line, idx) => {
                  const isActive = idx === activeLineIndex;
                  const canSeek = lyrics.synced && line.time_ms !== null;
                  return (
                    <button
                      key={`${idx}-${line.time_ms ?? "plain"}`}
                      ref={(el) => {
                        if (el) lineRefs.current.set(idx, el);
                        else lineRefs.current.delete(idx);
                      }}
                      type="button"
                      disabled={!canSeek}
                      onClick={() => {
                        if (line.time_ms !== null) {
                          void seekMs(line.time_ms);
                        }
                      }}
                      className={`block w-full rounded-lg px-3 py-1.5 text-left transition-all duration-200 ${
                        canSeek ? "cursor-pointer hover:bg-[var(--bg-surface-hover)]" : "cursor-default"
                      }`}
                      style={{
                        color: isActive
                          ? "var(--text-primary)"
                          : "var(--text-secondary)",
                        fontSize: isActive ? "1.125rem" : "0.9375rem",
                        fontWeight: isActive ? 700 : 500,
                        opacity: lyrics.synced ? (isActive ? 1 : 0.48) : 0.9,
                      }}
                    >
                      {line.text || "♪"}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
