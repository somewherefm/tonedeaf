import {
  Clock,
  Heart,
  ListOrdered,
  MessageSquareQuote,
  MoreHorizontal,
  Pause,
  PictureInPicture2,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { attemptedAutoFetchIds } from "../core/lyricsCache";
import { usePlayerStore } from "../core/playerStore";
import { isPluginEnabledInList, usePluginStore } from "../core/pluginStore";
import { useThemeStore } from "../core/themeStore";
import type { LyricsResult } from "../core/types";
import { NowPlayingCdStage } from "../plugins/cd-experience/NowPlayingCdStage";
import { CoverArt } from "./CoverArt";
import { Slider } from "./CustomControls";

export function NowPlayingView() {
  const nowPlayingOpen = usePlayerStore((s) => s.nowPlayingOpen);
  const toggleNowPlaying = usePlayerStore((s) => s.toggleNowPlaying);
  const toggleMiniPlayer = usePlayerStore((s) => s.toggleMiniPlayer);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const status = usePlayerStore((s) => s.status);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const lastTickPerfMs = usePlayerStore((s) => s.lastTickPerfMs);
  const playbackSpeed = usePlayerStore((s) => s.playbackSpeed);
  const volume = usePlayerStore((s) => s.volume);
  const muted = usePlayerStore((s) => s.muted);
  const shuffleEnabled = usePlayerStore((s) => s.shuffleEnabled);
  const repeatMode = usePlayerStore((s) => s.repeatMode);
  const eqOpen = usePlayerStore((s) => s.eqOpen);
  const eqEnabled = usePlayerStore((s) => s.eqEnabled);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const openRightDrawer = usePlayerStore((s) => s.openRightDrawer);
  const toggleEq = usePlayerStore((s) => s.toggleEq);
  const setPlaybackSpeed = usePlayerStore((s) => s.setPlaybackSpeed);

  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const toggleShuffle = usePlayerStore((s) => s.toggleShuffle);
  const cycleRepeat = usePlayerStore((s) => s.cycleRepeat);
  const seekMs = usePlayerStore((s) => s.seekMs);
  const setVolume = usePlayerStore((s) => s.setVolume);
  const toggleMute = usePlayerStore((s) => s.toggleMute);
  const adjustVolume = usePlayerStore((s) => s.adjustVolume);

  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const selectArtist = useLibraryStore((s) => s.selectArtist);
  const openTrackEditor = useLibraryStore((s) => s.openTrackEditor);
  const albums = useLibraryStore((s) => s.albums);
  const tracks = useLibraryStore((s) => s.tracks);
  const getLyrics = useLibraryStore((s) => s.getLyrics);
  const fetchOnlineLyrics = useLibraryStore((s) => s.fetchOnlineLyrics);
  const setLyricsOffset = useLibraryStore((s) => s.setLyricsOffset);

  const artworkAccent = useThemeStore((s) => s.artworkAccent);
  const currentAccent = useThemeStore((s) => s.currentAccent);
  const plugins = usePluginStore((s) => s.plugins);
  const cdPluginActive = isPluginEnabledInList(plugins, "cd-experience");

  const [stageMode, setStageMode] = useState<"sleeve" | "cd" | "visualizer">(() => {
    try {
      const saved = localStorage.getItem("tonedeaf.nowPlayingStageMode");
      if (saved === "cd" || saved === "visualizer") return saved;
    } catch {
      // ignore storage errors
    }
    return "sleeve";
  });
  const effectiveStageMode = cdPluginActive ? stageMode : "sleeve";

  const setPersistedStageMode = (next: "sleeve" | "cd" | "visualizer") => {
    setStageMode(next);
    try {
      localStorage.setItem("tonedeaf.nowPlayingStageMode", next);
    } catch {
      // ignore storage errors
    }
  };

  const [draggingMs, setDraggingMs] = useState<number | null>(null);
  const [displayMs, setDisplayMs] = useState(0);
  const [lyrics, setLyrics] = useState<LyricsResult | null>(null);
  const [lyricsOffsetMs, setLyricsOffsetMs] = useState(0);
  const [lyricsLoading, setLyricsLoading] = useState(false);
  const [lyricsFetchingOnline, setLyricsFetchingOnline] = useState(false);
  const [onlineStatusNote, setOnlineStatusNote] = useState<string | null>(null);
  const [showLyrics, setShowLyrics] = useState(true);
  const [showSyncControls, setShowSyncControls] = useState(false);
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
      const elapsed = (performance.now() - lastTickPerfMs) * playbackSpeed;
      setDisplayMs(
        durationMs > 0 ? Math.min(durationMs, positionMs + elapsed) : positionMs + elapsed
      );
      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
    return () => cancelAnimationFrame(rafId);
  }, [status, positionMs, durationMs, lastTickPerfMs, draggingMs, playbackSpeed]);

  const syncedTrack =
    currentTrack && (tracks.find((t) => t.id === currentTrack.id) ?? currentTrack);

  useEffect(() => {
    if (!nowPlayingOpen || !syncedTrack) return;
    let active = true;
    const trackId = syncedTrack.id;
    setLyricsLoading(true);
    setOnlineStatusNote(null);

    void (async () => {
      try {
        const local = await getLyrics(trackId);
        if (!active) return;
        if (local && local.lines.length > 0) {
          setLyrics(local);
          setLyricsOffsetMs(local.offset_ms ?? 0);
          setLyricsLoading(false);
          return;
        }

        setLyrics(null);
        setLyricsOffsetMs(0);
        setLyricsLoading(false);

        // Auto-fetch online lyrics & cache to disk when connected and not yet attempted
        if (navigator.onLine && !attemptedAutoFetchIds.has(trackId)) {
          attemptedAutoFetchIds.add(trackId);
          setLyricsFetchingOnline(true);
          try {
            const online = await fetchOnlineLyrics(trackId);
            if (!active) return;
            if (online && online.lines.length > 0) {
              setLyrics(online);
              setLyricsOffsetMs(online.offset_ms ?? 0);
            } else {
              setOnlineStatusNote("No lyrics found online.");
            }
          } catch {
            if (active) setOnlineStatusNote("Could not reach LRCLIB.");
          } finally {
            if (active) setLyricsFetchingOnline(false);
          }
        }
      } catch {
        if (active) setLyricsLoading(false);
      }
    })();

    return () => {
      active = false;
    };
  }, [nowPlayingOpen, syncedTrack?.id, getLyrics, fetchOnlineLyrics]);

  const effectivePos = draggingMs ?? displayMs;

  const activeLineIndex = useMemo(() => {
    if (!lyrics || !lyrics.synced) return -1;
    const adjustedPos = effectivePos + lyricsOffsetMs;
    let idx = -1;
    for (let i = 0; i < lyrics.lines.length; i++) {
      const t = lyrics.lines[i].time_ms;
      if (t !== null && t <= adjustedPos + 120) {
        idx = i;
      } else if (t !== null && t > adjustedPos + 120) {
        break;
      }
    }
    return idx;
  }, [lyrics, effectivePos, lyricsOffsetMs]);

  useEffect(() => {
    if (!nowPlayingOpen || !showLyrics || activeLineIndex < 0) return;
    const el = lineRefs.current.get(activeLineIndex);
    el?.scrollIntoView({ behavior: "smooth", block: "center" });
  }, [nowPlayingOpen, showLyrics, activeLineIndex]);

  if (!nowPlayingOpen) return null;

  const maxMs = Math.max(durationMs, 1);
  const remainingMs = Math.max(0, durationMs - effectivePos);
  const meshStops = currentAccent?.mesh_hexes;
  const ambientBackground =
    artworkAccent && currentAccent
      ? meshStops && meshStops.length >= 4
        ? [
            `radial-gradient(circle at 18% 22%, color-mix(in srgb, ${meshStops[0]} 55%, transparent), transparent 58%)`,
            `radial-gradient(circle at 82% 20%, color-mix(in srgb, ${meshStops[1]} 45%, transparent), transparent 58%)`,
            `radial-gradient(circle at 22% 82%, color-mix(in srgb, ${meshStops[2]} 45%, transparent), transparent 60%)`,
            `radial-gradient(circle at 80% 78%, color-mix(in srgb, ${meshStops[3]} 48%, transparent), transparent 60%)`,
          ].join(", ")
        : `radial-gradient(circle at 25% 35%, color-mix(in srgb, ${currentAccent.dark_hex} 35%, transparent), transparent 65%)`
      : undefined;

  const adjustOffset = (deltaMs: number) => {
    if (!syncedTrack) return;
    const next = Math.max(-10_000, Math.min(10_000, lyricsOffsetMs + deltaMs));
    setLyricsOffsetMs(next);
    void setLyricsOffset(syncedTrack.id, next);
  };

  const handleManualRetryFetch = async () => {
    if (!syncedTrack || lyricsFetchingOnline) return;
    setLyricsFetchingOnline(true);
    setOnlineStatusNote(null);
    try {
      const res = await fetchOnlineLyrics(syncedTrack.id);
      if (res && res.lines.length > 0) {
        setLyrics(res);
        setLyricsOffsetMs(res.offset_ms ?? 0);
      } else {
        setOnlineStatusNote("No lyrics found online.");
      }
    } catch (err) {
      setOnlineStatusNote(err instanceof Error ? err.message : String(err));
    } finally {
      setLyricsFetchingOnline(false);
    }
  };

  return (
    <div
      data-slot="now-playing"
      className="animate-panel-in fixed inset-0 z-50 flex flex-col overflow-hidden text-white select-none"
      style={{ backgroundColor: "#0e1524" }}
    >
      {/* Full-bleed blurred album art + 4-stop color mesh */}
      <div className="pointer-events-none absolute inset-0 -z-10 overflow-hidden">
        {syncedTrack?.cover_hash && (
          <div className="animate-ambient-drift absolute -inset-16 opacity-80 blur-[92px] saturate-[1.8]">
            <CoverArt
              hash={syncedTrack.cover_hash}
              alt=""
              size={300}
              className="h-full w-full object-cover"
            />
          </div>
        )}
        {ambientBackground && (
          <div className="absolute inset-0" style={{ backgroundImage: ambientBackground }} />
        )}
        <div
          className="absolute inset-0"
          style={{ backgroundColor: "rgba(9, 13, 22, 0.48)" }}
        />
      </div>

      {/* Top floating frosted pills */}
      <div className="pointer-events-none fixed top-4 right-5 left-5 z-20 flex items-center justify-between">
        <div className="pointer-events-auto flex items-center gap-0.5 rounded-full border border-white/15 bg-black/40 p-1 backdrop-blur-sm shadow-lg">
          <button
            type="button"
            onClick={toggleNowPlaying}
            title="Exit Fullscreen (Esc)"
            className="flex h-7 w-7 items-center justify-center rounded-full text-white/85 transition-colors hover:bg-white/15 hover:text-white"
          >
            <X className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={toggleMiniPlayer}
            title="Mini-Player (Ctrl+M)"
            className="flex h-7 w-7 items-center justify-center rounded-full text-white/85 transition-colors hover:bg-white/15 hover:text-white"
          >
            <PictureInPicture2 className="h-3.5 w-3.5" />
          </button>
        </div>

        <div
          className="pointer-events-auto flex items-center gap-2 rounded-full border border-white/15 bg-black/40 px-2.5 py-1 backdrop-blur-sm shadow-lg"
          onWheel={(e) => {
            e.preventDefault();
            const step = e.shiftKey ? 0.01 : 0.02;
            void adjustVolume(e.deltaY < 0 ? step : -step);
          }}
        >
          <button
            type="button"
            onClick={() => {
              const steps = [1.0, 1.25, 1.5, 0.75];
              const idx = steps.findIndex((s) => Math.abs(s - playbackSpeed) < 0.02);
              const next = idx >= 0 ? steps[(idx + 1) % steps.length] : 1.0;
              void setPlaybackSpeed(next);
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              void setPlaybackSpeed(1.0);
            }}
            title="Playback speed (click to cycle, right-click to reset 1.0x)"
            className={`rounded-full px-2 py-0.5 text-[11px] font-semibold tabular-nums transition-colors ${
              Math.abs(playbackSpeed - 1.0) > 0.01
                ? "bg-white/25 text-white"
                : "text-white/80 hover:bg-white/15 hover:text-white"
            }`}
          >
            {playbackSpeed.toFixed(playbackSpeed % 0.25 === 0 && playbackSpeed !== 1 ? 2 : 1).replace(/\.00$/, ".0")}x
          </button>
          <button
            type="button"
            onClick={toggleEq}
            title="Equalizer (Presets & Custom)"
            className={`flex h-6 w-6 items-center justify-center rounded-full transition-colors ${
              eqOpen || eqEnabled ? "bg-white/25 text-white" : "text-white/80 hover:bg-white/15 hover:text-white"
            }`}
          >
            <SlidersHorizontal className="h-3.5 w-3.5" />
          </button>
          <div className="w-24">
            <Slider
              min={0}
              max={1}
              step={0.01}
              value={volume}
              ariaLabel="Volume"
              trackColor="rgba(255, 255, 255, 0.22)"
              fillColor="rgba(255, 255, 255, 0.9)"
              onChange={(v) => void setVolume(v)}
            />
          </div>
          <button
            type="button"
            onClick={() => void toggleMute()}
            title={muted || volume === 0 ? "Unmute (M)" : "Mute (M)"}
            className="flex h-6 w-6 items-center justify-center rounded-full text-white/85 transition-colors hover:bg-white/15 hover:text-white"
          >
            {muted || volume === 0 ? (
              <VolumeX className="h-3.5 w-3.5" />
            ) : (
              <Volume2 className="h-3.5 w-3.5" />
            )}
          </button>
        </div>
      </div>

      {/* Main 2-column Apple Music stage (no boxes) */}
      <div
        className={`mx-auto grid h-full w-full max-w-6xl flex-1 items-center gap-12 px-10 py-14 ${
          showLyrics ? "grid-cols-1 lg:grid-cols-[minmax(0,400px)_1fr]" : "grid-cols-1"
        }`}
      >
        {/* Left column: Artwork / CD Stage & Controls */}
        <div className="mx-auto flex w-full max-w-[360px] flex-col gap-5">
          {cdPluginActive && (
            <div className="flex justify-center">
              <div className="inline-flex items-center gap-0.5 rounded-full border border-white/15 bg-black/40 p-1 text-[11px] font-medium backdrop-blur-sm">
                {(
                  [
                    ["sleeve", "Sleeve"],
                    ["cd", "CD"],
                    ["visualizer", "Visualizer"],
                  ] as const
                ).map(([val, label]) => (
                  <button
                    key={val}
                    type="button"
                    onClick={() => setPersistedStageMode(val)}
                    className={`cursor-pointer rounded-full px-3 py-1 transition-colors ${
                      effectiveStageMode === val
                        ? "bg-white/25 text-white"
                        : "text-white/65 hover:text-white"
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
          )}

          {effectiveStageMode === "sleeve" ? (
            <div className="aspect-square w-full overflow-hidden rounded-xl shadow-[0_24px_60px_rgba(0,0,0,0.55)]">
              <CoverArt
                hash={syncedTrack?.cover_hash ?? null}
                alt={syncedTrack?.album ?? "Now Playing"}
                size={800}
              />
            </div>
          ) : (
            <NowPlayingCdStage
              mode={effectiveStageMode}
              track={syncedTrack ?? null}
              isPlaying={isPlaying}
              positionMs={effectiveStageMode === "cd" ? effectivePos : 0}
              durationMs={durationMs}
            />
          )}

          {/* Left-aligned title + artist/album + actions */}
          <div className="flex items-center justify-between gap-3">
            <div className="min-w-0 flex-1">
              <h2 className="truncate text-lg font-bold tracking-tight text-white">
                {syncedTrack?.title ?? "Nothing Playing"}
              </h2>
              {syncedTrack && (
                <p className="truncate text-sm font-medium text-white/65">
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
                    className="hover:text-white hover:underline"
                  >
                    {syncedTrack.artist}
                  </button>
                  {" — "}
                  <button
                    type="button"
                    onClick={() => {
                      toggleNowPlaying();
                      setActiveSection("albums");
                      void openAlbum(syncedTrack.album_id);
                    }}
                    className="hover:text-white hover:underline"
                  >
                    {syncedTrack.album}
                  </button>
                </p>
              )}
            </div>

            {syncedTrack && (
              <div className="flex shrink-0 items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => void toggleFavourite(syncedTrack.id)}
                  className="flex h-8 w-8 items-center justify-center rounded-full bg-black/35 text-white/85 transition-colors hover:bg-white/20 hover:text-white"
                  title="Toggle Favourite"
                >
                  <Heart
                    className="h-4 w-4"
                    style={{
                      fill: syncedTrack.is_favourite ? "#ffffff" : "none",
                    }}
                  />
                </button>
                {syncedTrack.source_kind !== "gdrive" && (
                  <button
                    type="button"
                    onClick={() => openTrackEditor(syncedTrack)}
                    className="flex h-8 w-8 items-center justify-center rounded-full bg-black/35 text-white/85 transition-colors hover:bg-white/20 hover:text-white"
                    title="Edit Track Metadata"
                  >
                    <MoreHorizontal className="h-4 w-4" />
                  </button>
                )}
              </div>
            )}
          </div>

          {/* Scrubber + codec line */}
          <div className="space-y-1">
            <Slider
              min={0}
              max={maxMs}
              step={100}
              disabled={!syncedTrack || durationMs === 0}
              value={Math.min(effectivePos, maxMs)}
              ariaLabel="Playback position"
              trackColor="rgba(255, 255, 255, 0.22)"
              fillColor="rgba(255, 255, 255, 0.9)"
              onChange={(v) => setDraggingMs(v)}
              onChangeEnd={(v) => {
                setDraggingMs(null);
                void seekMs(v);
              }}
            />
            <div className="flex items-center justify-between text-[11px] font-medium tabular-nums text-white/55">
              <span>{formatDurationMs(effectivePos)}</span>
              {syncedTrack && (
                <span className="text-[10px] tracking-wide text-white/45">
                  {syncedTrack.codec}
                  {syncedTrack.sample_rate
                    ? ` · ${(syncedTrack.sample_rate / 1000).toFixed(1)} kHz`
                    : ""}
                </span>
              )}
              <span>-{formatDurationMs(remainingMs)}</span>
            </div>
          </div>

          {/* Transport row */}
          <div className="flex items-center justify-between px-2 pt-1">
            <button
              type="button"
              onClick={() => void toggleShuffle()}
              title="Shuffle (S)"
              className={`rounded-full p-2 transition-colors ${
                shuffleEnabled ? "bg-white/20 text-white" : "text-white/60 hover:text-white"
              }`}
            >
              <Shuffle className="h-4 w-4" />
            </button>

            <div className="flex items-center gap-7">
              <button
                type="button"
                disabled={!syncedTrack}
                onClick={() => void playPrev()}
                className="text-white/85 transition-transform hover:scale-105 hover:text-white disabled:opacity-30"
              >
                <SkipBack className="h-6 w-6 fill-current" />
              </button>

              <button
                type="button"
                disabled={!syncedTrack}
                onClick={() => void togglePlayPause()}
                className="flex h-11 w-11 items-center justify-center rounded-full text-white transition-transform hover:scale-105 active:scale-95 disabled:opacity-40"
              >
                {isPlaying ? (
                  <Pause className="h-8 w-8 fill-current" />
                ) : (
                  <Play className="h-8 w-8 translate-x-0.5 fill-current" />
                )}
              </button>

              <button
                type="button"
                disabled={!syncedTrack}
                onClick={() => void playNext()}
                className="text-white/85 transition-transform hover:scale-105 hover:text-white disabled:opacity-30"
              >
                <SkipForward className="h-6 w-6 fill-current" />
              </button>
            </div>

            <button
              type="button"
              onClick={() => void cycleRepeat()}
              title="Repeat (R)"
              className={`rounded-full p-2 transition-colors ${
                repeatMode !== "off" ? "bg-white/20 text-white" : "text-white/60 hover:text-white"
              }`}
            >
              {repeatMode === "one" ? (
                <Repeat1 className="h-4 w-4" />
              ) : (
                <Repeat className="h-4 w-4" />
              )}
            </button>
          </div>
        </div>

        {/* Right column: Boxless edge-faded Apple Music Lyrics */}
        {showLyrics && (
          <div
            className="h-full max-h-[82vh] min-h-0 overflow-y-auto pr-4 [&::-webkit-scrollbar]:hidden"
            style={{
              scrollbarWidth: "none",
              maskImage:
                "linear-gradient(to bottom, transparent 0%, black 14%, black 84%, transparent 100%)",
              WebkitMaskImage:
                "linear-gradient(to bottom, transparent 0%, black 14%, black 84%, transparent 100%)",
            }}
          >
            {!syncedTrack ? (
              <div className="flex h-full items-center text-xl font-semibold text-white/50">
                Play a track to see lyrics.
              </div>
            ) : lyricsLoading || lyricsFetchingOnline ? (
              <div className="flex h-full items-center text-xl font-semibold text-white/55">
                {lyricsFetchingOnline ? "Fetching synced lyrics..." : "Loading lyrics..."}
              </div>
            ) : !lyrics || lyrics.lines.length === 0 ? (
              <div className="flex h-full flex-col justify-center gap-3">
                <p className="text-2xl font-bold text-white/55">
                  {onlineStatusNote ?? "No lyrics available for this track."}
                </p>
                <div>
                  <button
                    type="button"
                    onClick={() => void handleManualRetryFetch()}
                    className="rounded-full border border-white/20 bg-black/35 px-4 py-1.5 text-xs font-semibold text-white/90 transition-colors hover:bg-white/20"
                  >
                    Search LRCLIB
                  </button>
                </div>
              </div>
            ) : (
              <div className="space-y-6 py-[28vh]">
                {lyrics.lines.map((line, idx) => {
                  const isActive = idx === activeLineIndex;
                  const dist = activeLineIndex >= 0 ? Math.abs(idx - activeLineIndex) : 0;
                  const canSeek = lyrics.synced && line.time_ms !== null;

                  const lineStyleClass = !lyrics.synced
                    ? "text-xl sm:text-2xl font-semibold text-white/80"
                    : isActive
                    ? "text-2xl sm:text-3xl lg:text-[32px] font-bold text-white blur-none"
                    : dist === 1
                    ? "text-2xl sm:text-3xl lg:text-[32px] font-bold text-white/45 blur-[1.3px]"
                    : dist === 2
                    ? "text-2xl sm:text-3xl lg:text-[32px] font-bold text-white/35 blur-[2.3px]"
                    : "text-2xl sm:text-3xl lg:text-[32px] font-bold text-white/25 blur-[3.2px]";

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
                          void seekMs(Math.max(0, line.time_ms - lyricsOffsetMs));
                        }
                      }}
                      className={`block w-full text-left leading-snug tracking-tight transition-all duration-300 ${lineStyleClass} ${
                        canSeek ? "cursor-pointer hover:text-white/95 hover:blur-none" : "cursor-default"
                      }`}
                    >
                      {line.text || "♪"}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        )}
      </div>

      {/* Bottom-right floating frosted pill */}
      <div className="pointer-events-none fixed right-5 bottom-4 z-20 flex flex-col items-end gap-2">
        {showSyncControls && lyrics?.synced && (
          <div className="pointer-events-auto flex items-center gap-1 rounded-full border border-white/15 bg-black/40 px-2.5 py-1 text-[11px] font-medium tabular-nums backdrop-blur-sm shadow-lg">
            <span className="mr-1 text-white/60">Sync</span>
            <button
              type="button"
              onClick={() => adjustOffset(-250)}
              className="rounded-full px-1.5 py-0.5 text-white/85 hover:bg-white/15"
            >
              -0.25s
            </button>
            <button
              type="button"
              onClick={() => adjustOffset(-lyricsOffsetMs)}
              className="rounded-full px-1.5 py-0.5 text-white hover:bg-white/15"
              title="Reset offset"
            >
              {lyricsOffsetMs >= 0 ? "+" : ""}
              {(lyricsOffsetMs / 1000).toFixed(2)}s
            </button>
            <button
              type="button"
              onClick={() => adjustOffset(250)}
              className="rounded-full px-1.5 py-0.5 text-white/85 hover:bg-white/15"
            >
              +0.25s
            </button>
          </div>
        )}

        <div className="pointer-events-auto flex items-center gap-0.5 rounded-full border border-white/15 bg-black/40 p-1 backdrop-blur-sm shadow-lg">
          {lyrics?.synced && (
            <button
              type="button"
              onClick={() => setShowSyncControls((v) => !v)}
              title="Lyrics timing offset"
              className={`flex h-7 w-7 items-center justify-center rounded-full transition-colors ${
                showSyncControls || lyricsOffsetMs !== 0
                  ? "bg-white/25 text-white"
                  : "text-white/80 hover:bg-white/15 hover:text-white"
              }`}
            >
              <Clock className="h-3.5 w-3.5" />
            </button>
          )}
          <button
            type="button"
            onClick={() => setShowLyrics((v) => !v)}
            title={showLyrics ? "Hide Lyrics" : "Show Lyrics"}
            className={`flex h-7 w-7 items-center justify-center rounded-full transition-colors ${
              showLyrics ? "bg-white/25 text-white" : "text-white/80 hover:bg-white/15 hover:text-white"
            }`}
          >
            <MessageSquareQuote className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => {
              toggleNowPlaying();
              openRightDrawer("queue");
            }}
            title="Open Queue"
            className="flex h-7 w-7 items-center justify-center rounded-full text-white/80 transition-colors hover:bg-white/15 hover:text-white"
          >
            <ListOrdered className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </div>
  );
}
