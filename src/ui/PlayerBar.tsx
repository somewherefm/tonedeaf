import {
  Check,
  CheckCircle2,
  ListMusic,
  Maximize2,
  Mic2,
  MonitorSpeaker,
  Music,
  Pause,
  PictureInPicture2,
  Play,
  PlusCircle,
  Radio,
  RefreshCw,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Square,
  Volume1,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { formatDurationMs } from "../core/format";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { useRadioStore } from "../core/radioStore";
import { CoverArt } from "./CoverArt";
import { Slider } from "./CustomControls";

export function PlayerBar() {
  const status = usePlayerStore((s) => s.status);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const lastTickPerfMs = usePlayerStore((s) => s.lastTickPerfMs);
  const volume = usePlayerStore((s) => s.volume);
  const muted = usePlayerStore((s) => s.muted);
  const playbackSpeed = usePlayerStore((s) => s.playbackSpeed);
  const queueOpen = usePlayerStore((s) => s.queueOpen);
  const rightDrawerTab = usePlayerStore((s) => s.rightDrawerTab);
  const shuffleEnabled = usePlayerStore((s) => s.shuffleEnabled);
  const repeatMode = usePlayerStore((s) => s.repeatMode);
  const queueCount = usePlayerStore((s) => s.queueSnapshot.items.length);
  const devices = usePlayerStore((s) => s.devices);
  const selectedDeviceId = usePlayerStore((s) => s.selectedDeviceId);

  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const playNext = usePlayerStore((s) => s.playNext);
  const playPrev = usePlayerStore((s) => s.playPrev);
  const toggleShuffle = usePlayerStore((s) => s.toggleShuffle);
  const cycleRepeat = usePlayerStore((s) => s.cycleRepeat);
  const seekMs = usePlayerStore((s) => s.seekMs);
  const openRightDrawer = usePlayerStore((s) => s.openRightDrawer);
  const toggleNowPlaying = usePlayerStore((s) => s.toggleNowPlaying);
  const toggleMiniPlayer = usePlayerStore((s) => s.toggleMiniPlayer);
  const setVolume = usePlayerStore((s) => s.setVolume);
  const toggleMute = usePlayerStore((s) => s.toggleMute);
  const adjustVolume = usePlayerStore((s) => s.adjustVolume);
  const loadDevices = usePlayerStore((s) => s.loadDevices);
  const selectDevice = usePlayerStore((s) => s.selectDevice);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const cloudBuffering = usePlayerStore((s) => s.cloudBuffering);
  const playbackError = usePlayerStore((s) => s.playbackError);
  const clearPlaybackError = usePlayerStore((s) => s.clearPlaybackError);

  const tracks = useLibraryStore((s) => s.tracks);
  const albums = useLibraryStore((s) => s.albums);
  const toggleFavourite = useLibraryStore((s) => s.toggleFavourite);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const selectArtist = useLibraryStore((s) => s.selectArtist);
  const openTrackMenu = useContextMenuStore((s) => s.openTrackMenu);

  const [draggingMs, setDraggingMs] = useState<number | null>(null);
  const [displayMs, setDisplayMs] = useState(0);
  const [seekHovered, setSeekHovered] = useState(false);
  const [volHovered, setVolHovered] = useState(false);
  const [showVolPct, setShowVolPct] = useState(false);
  const [deviceMenuOpen, setDeviceMenuOpen] = useState(false);

  const volTimerRef = useRef<number | null>(null);
  const deviceMenuRef = useRef<HTMLDivElement>(null);

  // 60fps scrubber interpolation between 5 Hz backend position ticks (scaled by speed)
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
      const interpolated =
        durationMs > 0
          ? Math.min(durationMs, positionMs + elapsed)
          : positionMs + elapsed;
      setDisplayMs(interpolated);
      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
    return () => cancelAnimationFrame(rafId);
  }, [status, positionMs, durationMs, lastTickPerfMs, draggingMs, playbackSpeed]);

  // Close output device popover on outside click or Escape
  useEffect(() => {
    if (!deviceMenuOpen) return;
    const onDown = (e: MouseEvent) => {
      if (deviceMenuRef.current && !deviceMenuRef.current.contains(e.target as Node)) {
        setDeviceMenuOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setDeviceMenuOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [deviceMenuOpen]);

  const revealVolBadge = () => {
    setShowVolPct(true);
    if (volTimerRef.current) window.clearTimeout(volTimerRef.current);
    volTimerRef.current = window.setTimeout(() => setShowVolPct(false), 1100);
  };

  const syncedTrack =
    currentTrack && (tracks.find((t) => t.id === currentTrack.id) ?? currentTrack);

  const effectivePos = draggingMs ?? displayMs;
  const maxMs = Math.max(durationMs, 1);

  const lyricsActive = queueOpen && rightDrawerTab === "lyrics";
  const queueActive = queueOpen && rightDrawerTab === "queue";
  const deviceActive = deviceMenuOpen || selectedDeviceId !== null;

  const VolumeIcon =
    muted || volume === 0 ? VolumeX : volume < 0.5 ? Volume1 : Volume2;

  const radioActive = useRadioStore((s) => s.active);
  const radioStreamState = useRadioStore((s) => s.streamState);
  const radioStation = useRadioStore((s) => s.station);
  const radioStreamTitle = useRadioStore((s) => s.streamTitle);
  const radioError = useRadioStore((s) => s.error);
  const resumeSnapshot = useRadioStore((s) => s.resumeSnapshot);
  const stopRadio = useRadioStore((s) => s.stopRadio);
  const resumeLocalAfterRadio = useRadioStore((s) => s.resumeLocalAfterRadio);
  const dismissResumePrompt = useRadioStore((s) => s.dismissResumePrompt);

  return (
    <footer
      data-slot="playerbar"
      className="relative flex h-[76px] shrink-0 items-center justify-between gap-4 border-t px-4 select-none"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-subtle)",
      }}
    >
      {playbackError && (
        <div
          className="absolute -top-9 left-1/2 z-30 flex max-w-[90%] -translate-x-1/2 items-center gap-2 rounded-t-lg border border-b-0 px-3 py-1 text-xs shadow-sm"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "color-mix(in srgb, var(--status-warning) 45%, transparent)",
            color: "var(--status-warning)",
          }}
        >
          <span className="truncate">{playbackError}</span>
          <button
            type="button"
            onClick={clearPlaybackError}
            className="shrink-0 p-0.5 opacity-70 hover:opacity-100"
            title="Dismiss"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {!radioActive && resumeSnapshot && (
        <div
          className="absolute -top-8 left-1/2 z-30 flex -translate-x-1/2 items-center gap-2 rounded-t-lg border border-b-0 px-3 py-1 text-xs shadow-sm"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <span style={{ color: "var(--text-secondary)" }}>
            Resume <strong style={{ color: "var(--text-primary)" }}>{resumeSnapshot.album || resumeSnapshot.title}</strong> at{" "}
            {formatDurationMs(resumeSnapshot.position_ms)}
          </span>
          <button
            type="button"
            onClick={() => void resumeLocalAfterRadio()}
            className="rounded px-2 py-0.5 text-[11px] font-semibold"
            style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
          >
            Resume
          </button>
          <button
            type="button"
            onClick={() => void dismissResumePrompt()}
            className="p-0.5 opacity-60 hover:opacity-100"
            title="Dismiss"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Left Zone: Cover + Title/Artist + Save Circle */}
      <div className="flex w-[30%] min-w-0 items-center gap-3.5">
        {radioActive && radioStation ? (
          <>
            <button
              type="button"
              onClick={() => setActiveSection("radio")}
              className="flex h-14 w-14 shrink-0 items-center justify-center rounded-md border"
              style={{
                backgroundColor: "var(--accent-soft)",
                borderColor: "var(--accent)",
                color: "var(--accent)",
              }}
              title="Open Online Radio"
            >
              <Radio className="h-6 w-6" />
            </button>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <span
                  className="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-bold uppercase"
                  style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
                >
                  {radioStreamState === "buffering" || radioStreamState === "connecting"
                    ? "Buffering..."
                    : radioStreamState === "reconnecting"
                    ? "Reconnecting..."
                    : radioStreamState === "error"
                    ? "Error"
                    : "LIVE"}
                </span>
                <button
                  type="button"
                  onClick={() => setActiveSection("radio")}
                  className="truncate text-sm font-medium hover:underline"
                  style={{ color: "var(--text-primary)" }}
                >
                  {radioStation.name}
                </button>
              </div>
              <p className="truncate text-xs" style={{ color: "var(--text-secondary)" }}>
                {radioError || radioStreamTitle || radioStation.country || "Live Radio"}
              </p>
            </div>
          </>
        ) : syncedTrack ? (
          <>
            <button
              type="button"
              data-slot="cover-art"
              onClick={toggleNowPlaying}
              onContextMenu={(e) => openTrackMenu(e, syncedTrack)}
              title="Open Fullscreen Now Playing"
              className="group relative h-14 w-14 shrink-0 overflow-hidden rounded-md shadow-sm transition-transform hover:scale-[1.03]"
              style={{ backgroundColor: "var(--bg-canvas)" }}
            >
              <CoverArt hash={syncedTrack.cover_hash} alt={syncedTrack.album} size={300} />
            </button>

            <div className="min-w-0">
              <div className="flex min-w-0 items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => {
                    setActiveSection("albums");
                    void openAlbum(syncedTrack.album_id);
                  }}
                  onContextMenu={(e) => openTrackMenu(e, syncedTrack)}
                  className="block min-w-0 max-w-full truncate text-left text-sm font-medium leading-snug hover:underline"
                  style={{ color: "var(--text-primary)" }}
                >
                  {syncedTrack.title}
                </button>
                {cloudBuffering && (
                  <span
                    className="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-bold uppercase text-white"
                    style={{ backgroundColor: "var(--accent)" }}
                  >
                    Buffering...
                  </span>
                )}
              </div>
              <button
                type="button"
                onClick={() => {
                  const mainArtistId =
                    albums.find((a) => a.id === syncedTrack.album_id)?.artist_id ??
                    syncedTrack.artist_id;
                  setActiveSection("artists");
                  void selectArtist(mainArtistId);
                }}
                className="block max-w-full truncate text-left text-xs leading-snug hover:underline"
                style={{ color: "var(--text-secondary)" }}
              >
                {syncedTrack.artist}
              </button>
            </div>

            <button
              type="button"
              onClick={() => void toggleFavourite(syncedTrack.id)}
              title={
                syncedTrack.is_favourite
                  ? "Remove from Favourite Songs"
                  : "Save to Favourite Songs"
              }
              className="ml-1 shrink-0 rounded-full p-1 transition-transform hover:scale-110 active:scale-95"
              style={{
                color: syncedTrack.is_favourite ? "var(--accent)" : "var(--text-secondary)",
              }}
            >
              {syncedTrack.is_favourite ? (
                <CheckCircle2 className="h-[18px] w-[18px]" />
              ) : (
                <PlusCircle className="h-[18px] w-[18px] hover:text-[var(--text-primary)]" />
              )}
            </button>
          </>
        ) : (
          <div className="flex items-center gap-3.5">
            <div
              className="flex h-14 w-14 shrink-0 items-center justify-center rounded-md border"
              style={{
                backgroundColor: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              <Music className="h-5 w-5 opacity-45" />
            </div>
            <div className="min-w-0">
              <p className="truncate text-sm font-medium" style={{ color: "var(--text-secondary)" }}>
                Nothing Playing
              </p>
              <p className="truncate text-xs opacity-65" style={{ color: "var(--text-secondary)" }}>
                Select a track
              </p>
            </div>
          </div>
        )}
      </div>

      {/* Center Zone: Transport + Wide Scrubber */}
      <div className="flex max-w-[44%] flex-1 flex-col items-center gap-1.5">
        <div className="flex items-center gap-5">
          <button
            type="button"
            disabled={radioActive}
            onClick={() => void toggleShuffle()}
            title={radioActive ? "Shuffle disabled on live radio" : shuffleEnabled ? "Shuffle On (S)" : "Shuffle Off (S)"}
            aria-label={shuffleEnabled ? "Disable shuffle" : "Enable shuffle"}
            aria-pressed={!radioActive && shuffleEnabled}
            className="relative flex items-center justify-center p-1 transition-colors disabled:opacity-30"
            style={{
              color: !radioActive && shuffleEnabled ? "var(--accent)" : "var(--text-secondary)",
            }}
          >
            <Shuffle className="h-4 w-4" />
            {!radioActive && shuffleEnabled && (
              <span
                className="absolute -bottom-0.5 h-1 w-1 rounded-full"
                style={{ backgroundColor: "var(--accent)" }}
              />
            )}
          </button>

          <button
            type="button"
            disabled={radioActive || queueCount === 0}
            onClick={() => void playPrev()}
            className="p-1 opacity-75 transition-opacity hover:opacity-100 disabled:opacity-30"
            style={{ color: "var(--text-primary)" }}
            title="Previous"
            aria-label="Previous track"
          >
            <SkipBack className="h-4 w-4 fill-current" />
          </button>

          {radioActive ? (
            <button
              type="button"
              onClick={() => void stopRadio()}
              className="flex h-8 w-8 items-center justify-center rounded-full transition-transform hover:scale-105 active:scale-95"
              style={{
                backgroundColor: "var(--accent)",
                color: "var(--accent-foreground)",
              }}
              title="Stop Radio Stream"
              aria-label="Stop radio stream"
            >
              <Square className="h-3.5 w-3.5 fill-current" />
            </button>
          ) : (
            <button
              type="button"
              onClick={() => void togglePlayPause()}
              disabled={!syncedTrack}
              className="flex h-8 w-8 items-center justify-center rounded-full transition-transform hover:scale-105 active:scale-95 disabled:opacity-35"
              style={{
                backgroundColor: "var(--text-primary)",
                color: "var(--bg-surface)",
              }}
              title={isPlaying ? "Pause (Space)" : "Play (Space)"}
              aria-label={isPlaying ? "Pause" : "Play"}
            >
              {isPlaying ? (
                <Pause className="h-4 w-4 fill-current" />
              ) : (
                <Play className="h-4 w-4 translate-x-[1px] fill-current" />
              )}
            </button>
          )}

          <button
            type="button"
            disabled={radioActive || queueCount === 0}
            onClick={() => void playNext()}
            className="p-1 opacity-75 transition-opacity hover:opacity-100 disabled:opacity-30"
            style={{ color: "var(--text-primary)" }}
            title="Next"
            aria-label="Next track"
          >
            <SkipForward className="h-4 w-4 fill-current" />
          </button>

          <button
            type="button"
            disabled={radioActive}
            onClick={() => void cycleRepeat()}
            title={radioActive ? "Repeat disabled on live radio" : `Repeat: ${repeatMode} (R)`}
            className="relative flex items-center justify-center p-1 transition-colors disabled:opacity-30"
            style={{
              color: !radioActive && repeatMode !== "off" ? "var(--accent)" : "var(--text-secondary)",
            }}
          >
            {repeatMode === "one" ? <Repeat1 className="h-4 w-4" /> : <Repeat className="h-4 w-4" />}
            {!radioActive && repeatMode !== "off" && (
              <span
                className="absolute -bottom-0.5 h-1 w-1 rounded-full"
                style={{ backgroundColor: "var(--accent)" }}
              />
            )}
          </button>
        </div>

        <div
          className="flex w-full items-center gap-2 text-[11px] tabular-nums"
          style={{ color: "var(--text-secondary)" }}
        >
          {radioActive ? (
            <>
              <span className="w-10 text-right font-semibold" style={{ color: "var(--accent)" }}>
                LIVE
              </span>
              <div
                data-slot="scrubber"
                className="h-1 flex-1 rounded-full opacity-60"
                style={{ backgroundColor: "var(--accent-soft)" }}
              />
              <span className="w-10 text-left">∞</span>
            </>
          ) : (
            <>
              <span className="w-10 text-right">{formatDurationMs(effectivePos)}</span>
              <div
                data-slot="scrubber"
                className="flex-1"
                onMouseEnter={() => setSeekHovered(true)}
                onMouseLeave={() => setSeekHovered(false)}
              >
                <Slider
                  min={0}
                  max={maxMs}
                  step={100}
                  disabled={!syncedTrack || durationMs === 0}
                  value={Math.min(effectivePos, maxMs)}
                  ariaLabel="Seek position"
                  fillColor={
                    seekHovered || draggingMs !== null
                      ? "var(--accent)"
                      : "var(--text-primary)"
                  }
                  onChange={(v) => setDraggingMs(v)}
                  onChangeEnd={(v) => {
                    setDraggingMs(null);
                    void seekMs(v);
                  }}
                />
              </div>
              <span className="w-10 text-left">{formatDurationMs(durationMs)}</span>
            </>
          )}
        </div>
      </div>

      {/* Right Zone: Lyrics, Queue, Output Device, Volume, Mini-Player, Fullscreen */}
      <div className="flex w-[30%] min-w-[200px] items-center justify-end gap-2">
        <button
          type="button"
          onClick={() => openRightDrawer("lyrics")}
          title="Lyrics"
          className="relative flex items-center justify-center rounded-md p-1.5 transition-colors hover:text-[var(--text-primary)]"
          style={{
            color: lyricsActive ? "var(--accent)" : "var(--text-secondary)",
          }}
        >
          <Mic2 className="h-4 w-4" />
          {lyricsActive && (
            <span
              className="absolute -bottom-0.5 h-1 w-1 rounded-full"
              style={{ backgroundColor: "var(--accent)" }}
            />
          )}
        </button>

        <button
          type="button"
          onClick={() => openRightDrawer("queue")}
          title="Playing Next"
          className="relative flex items-center justify-center rounded-md p-1.5 transition-colors hover:text-[var(--text-primary)]"
          style={{
            color: queueActive ? "var(--accent)" : "var(--text-secondary)",
          }}
        >
          <ListMusic className="h-4 w-4" />
          {queueActive && (
            <span
              className="absolute -bottom-0.5 h-1 w-1 rounded-full"
              style={{ backgroundColor: "var(--accent)" }}
            />
          )}
        </button>

        {/* Output Device Picker */}
        <div ref={deviceMenuRef} className="relative">
          <button
            type="button"
            onClick={() => {
              const next = !deviceMenuOpen;
              setDeviceMenuOpen(next);
              if (next) void loadDevices();
            }}
            title="Audio Output Device"
            className="relative flex items-center justify-center rounded-md p-1.5 transition-colors hover:text-[var(--text-primary)]"
            style={{
              color: deviceActive ? "var(--accent)" : "var(--text-secondary)",
            }}
          >
            <MonitorSpeaker className="h-4 w-4" />
            {deviceActive && (
              <span
                className="absolute -bottom-0.5 h-1 w-1 rounded-full"
                style={{ backgroundColor: "var(--accent)" }}
              />
            )}
          </button>

          {deviceMenuOpen && (
            <div
              className="animate-panel-in absolute right-0 bottom-11 z-50 w-64 rounded-xl border p-2 shadow-xl"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <div className="mb-1.5 flex items-center justify-between px-2 py-1">
                <span className="text-xs font-semibold">Output Device</span>
                <button
                  type="button"
                  onClick={() => void loadDevices()}
                  title="Refresh devices"
                  className="rounded p-1 opacity-65 transition-opacity hover:opacity-100"
                  style={{ color: "var(--text-secondary)" }}
                >
                  <RefreshCw className="h-3 w-3" />
                </button>
              </div>
              <div className="max-h-56 space-y-0.5 overflow-y-auto">
                <button
                  type="button"
                  onClick={() => {
                    void selectDevice(null);
                    setDeviceMenuOpen(false);
                  }}
                  className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs transition-colors hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    color:
                      selectedDeviceId === null ? "var(--accent)" : "var(--text-primary)",
                  }}
                >
                  <span className="truncate font-medium">Windows Default Device</span>
                  {selectedDeviceId === null && <Check className="h-3.5 w-3.5 shrink-0" />}
                </button>
                {devices.map((dev) => {
                  const active = selectedDeviceId === dev.id;
                  return (
                    <button
                      key={dev.id}
                      type="button"
                      onClick={() => {
                        void selectDevice(dev.id);
                        setDeviceMenuOpen(false);
                      }}
                      className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs transition-colors hover:bg-[var(--bg-surface-hover)]"
                      style={{
                        color: active ? "var(--accent)" : "var(--text-primary)",
                      }}
                    >
                      <span className="truncate font-medium">
                        {dev.name}
                        {dev.is_default ? " (Default)" : ""}
                      </span>
                      {active && <Check className="h-3.5 w-3.5 shrink-0" />}
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>

        {/* Volume */}
        <div
          className="relative flex items-center gap-1.5"
          onWheel={(e) => {
            e.preventDefault();
            const step = e.shiftKey ? 0.01 : 0.02;
            void adjustVolume(e.deltaY < 0 ? step : -step);
            revealVolBadge();
          }}
          onMouseEnter={() => {
            setVolHovered(true);
            setShowVolPct(true);
          }}
          onMouseLeave={() => {
            setVolHovered(false);
            setShowVolPct(false);
          }}
        >
          <button
            type="button"
            onClick={() => void toggleMute()}
            title={muted || volume === 0 ? "Unmute (M)" : "Mute (M)"}
            className="rounded-md p-1 transition-colors hover:text-[var(--text-primary)]"
            style={{
              color: muted || volume === 0 ? "var(--accent)" : "var(--text-secondary)",
            }}
          >
            <VolumeIcon className="h-4 w-4 shrink-0" />
          </button>
          <div className="w-24">
            <Slider
              min={0}
              max={1}
              step={0.01}
              value={volume}
              ariaLabel="Volume"
              fillColor={volHovered ? "var(--accent)" : "var(--text-primary)"}
              onChange={(v) => {
                void setVolume(v);
                revealVolBadge();
              }}
            />
          </div>
          {showVolPct && (
            <span
              className="pointer-events-none absolute -top-7 left-1/2 -translate-x-1/2 rounded border px-1.5 py-0.5 text-[10px] font-semibold tabular-nums shadow-sm"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            >
              {Math.round(volume * 100)}%
            </span>
          )}
        </div>

        <button
          type="button"
          onClick={toggleMiniPlayer}
          title="Mini-Player (Ctrl+M)"
          className="rounded-md p-1.5 transition-colors hover:text-[var(--text-primary)]"
          style={{ color: "var(--text-secondary)" }}
        >
          <PictureInPicture2 className="h-4 w-4" />
        </button>

        <button
          type="button"
          onClick={toggleNowPlaying}
          title="Fullscreen Now Playing (Ctrl+L)"
          className="rounded-md p-1.5 transition-colors hover:text-[var(--text-primary)]"
          style={{ color: "var(--text-secondary)" }}
        >
          <Maximize2 className="h-4 w-4" />
        </button>
      </div>
    </footer>
  );
}
