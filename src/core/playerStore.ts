import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import type {
  AudioDeviceInfo,
  EqSettingsPayload,
  LibrarySection,
  LibraryTrack,
  PlaybackPositionPayload,
  PlaybackStatePayload,
  PlaybackStatus,
  QueueSnapshot,
  RepeatMode,
  ReplayGainMode,
} from "./types";

interface PlayerState {
  activeSection: LibrarySection;
  searchQuery: string;
  queueOpen: boolean;
  eqOpen: boolean;
  nowPlayingOpen: boolean;
  miniPlayer: boolean;
  miniAlwaysOnTop: boolean;

  status: PlaybackStatus;
  isPlaying: boolean;
  positionMs: number;
  durationMs: number;
  lastTickPerfMs: number;
  volume: number;
  currentTrack: LibraryTrack | null;

  queueSnapshot: QueueSnapshot;
  shuffleEnabled: boolean;
  repeatMode: RepeatMode;

  eqEnabled: boolean;
  eqGains: number[];
  eqPreset: string;
  replayGainMode: ReplayGainMode;

  devices: AudioDeviceInfo[];
  selectedDeviceId: string | null;

  initPlayback: () => Promise<void>;
  setActiveSection: (section: LibrarySection) => void;
  setSearchQuery: (query: string) => void;
  toggleQueue: () => void;
  toggleEq: () => void;
  toggleNowPlaying: () => void;
  toggleMiniPlayer: () => void;
  setMiniPlayer: (enabled: boolean) => void;
  toggleMiniAlwaysOnTop: () => void;

  playTrack: (track: LibraryTrack) => Promise<void>;
  playTracks: (
    tracks: LibraryTrack[],
    startIndex: number,
    source: string,
    forceShuffle?: boolean
  ) => Promise<void>;
  playAlbum: (albumId: number, shuffle?: boolean) => Promise<void>;
  playNext: () => Promise<void>;
  playPrev: () => Promise<void>;
  togglePlayPause: () => Promise<void>;
  toggleShuffle: () => Promise<void>;
  cycleRepeat: () => Promise<void>;
  seekMs: (positionMs: number) => Promise<void>;
  setVolume: (volume: number) => Promise<void>;

  queuePlayNext: (trackId: number) => Promise<void>;
  queueAdd: (trackId: number) => Promise<void>;
  queuePlayAt: (activePos: number) => Promise<void>;
  queueRemove: (activePos: number) => Promise<void>;
  queueMove: (fromPos: number, toPos: number) => Promise<void>;
  queueClear: () => Promise<void>;

  setEq: (enabled: boolean, gains: number[], preset: string) => Promise<void>;
  setReplayGainMode: (mode: ReplayGainMode) => Promise<void>;

  loadDevices: () => Promise<void>;
  selectDevice: (deviceId: string | null) => Promise<void>;
}

const EMPTY_QUEUE: QueueSnapshot = {
  items: [],
  active_order: [],
  cursor: null,
  current_track: null,
  shuffle_enabled: false,
  repeat_mode: "off",
  queue_source: null,
};

let playbackListenersAttached = false;

export const usePlayerStore = create<PlayerState>((set, get) => ({
  activeSection: "home",
  searchQuery: "",
  queueOpen: false,
  eqOpen: false,
  nowPlayingOpen: false,
  miniPlayer: false,
  miniAlwaysOnTop: true,

  status: "stopped",
  isPlaying: false,
  positionMs: 0,
  durationMs: 0,
  lastTickPerfMs: performance.now(),
  volume: 0.8,
  currentTrack: null,

  queueSnapshot: EMPTY_QUEUE,
  shuffleEnabled: false,
  repeatMode: "off",

  eqEnabled: false,
  eqGains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  eqPreset: "Flat",
  replayGainMode: "track",

  devices: [],
  selectedDeviceId: null,

  initPlayback: async () => {
    if (!playbackListenersAttached) {
      playbackListenersAttached = true;
      await listen<PlaybackStatePayload>("playback:state", (event) => {
        const p = event.payload;
        set({
          status: p.status,
          isPlaying: p.status === "playing",
          currentTrack: p.track,
          positionMs: p.position_ms,
          durationMs: p.duration_ms,
          volume: p.volume,
          lastTickPerfMs: performance.now(),
        });
      });
      await listen<PlaybackPositionPayload>("playback:position", (event) => {
        const p = event.payload;
        set({
          positionMs: p.position_ms,
          durationMs: p.duration_ms,
          lastTickPerfMs: performance.now(),
        });
      });
      await listen<QueueSnapshot>("queue:updated", (event) => {
        const q = event.payload;
        set({
          queueSnapshot: q,
          shuffleEnabled: q.shuffle_enabled,
          repeatMode: q.repeat_mode,
        });
      });
    }

    const [snap, queue, devices, eq, rgMode] = await Promise.all([
      invoke<PlaybackStatePayload>("cmd_player_get_state"),
      invoke<QueueSnapshot>("cmd_queue_get"),
      invoke<AudioDeviceInfo[]>("cmd_player_list_devices"),
      invoke<EqSettingsPayload>("cmd_player_get_eq"),
      invoke<ReplayGainMode>("cmd_player_get_replaygain_mode"),
    ]);

    set({
      status: snap.status,
      isPlaying: snap.status === "playing",
      currentTrack: snap.track,
      positionMs: snap.position_ms,
      durationMs: snap.duration_ms,
      volume: snap.volume,
      queueSnapshot: queue,
      shuffleEnabled: queue.shuffle_enabled,
      repeatMode: queue.repeat_mode,
      devices,
      eqEnabled: eq.enabled,
      eqGains: eq.gains_db,
      eqPreset: eq.preset,
      replayGainMode: rgMode,
      lastTickPerfMs: performance.now(),
    });

    void invoke("cmd_consume_pending_open_files");
  },

  setActiveSection: (activeSection) => set({ activeSection }),
  setSearchQuery: (searchQuery) => set({ searchQuery }),
  toggleQueue: () => set((s) => ({ queueOpen: !s.queueOpen })),
  toggleEq: () => set((s) => ({ eqOpen: !s.eqOpen })),
  toggleNowPlaying: () => set((s) => ({ nowPlayingOpen: !s.nowPlayingOpen })),
  toggleMiniPlayer: () =>
    set((s) => ({
      miniPlayer: !s.miniPlayer,
      nowPlayingOpen: false,
      eqOpen: false,
    })),
  setMiniPlayer: (miniPlayer) =>
    set({
      miniPlayer,
      nowPlayingOpen: false,
      eqOpen: false,
    }),
  toggleMiniAlwaysOnTop: () => set((s) => ({ miniAlwaysOnTop: !s.miniAlwaysOnTop })),

  playTrack: async (track) => {
    const snap = await invoke<PlaybackStatePayload>("cmd_player_play_track", {
      trackId: track.id,
    });
    set({
      status: snap.status,
      isPlaying: snap.status === "playing",
      currentTrack: snap.track ?? track,
      positionMs: snap.position_ms,
      durationMs: snap.duration_ms > 0 ? snap.duration_ms : track.duration_ms,
      lastTickPerfMs: performance.now(),
    });
  },

  playTracks: async (tracks, startIndex, source, forceShuffle) => {
    if (tracks.length === 0) return;
    const snap = await invoke<PlaybackStatePayload>("cmd_player_play_tracks", {
      trackIds: tracks.map((t) => t.id),
      startIndex,
      source,
      forceShuffle: forceShuffle ?? null,
    });
    set({
      status: snap.status,
      isPlaying: snap.status === "playing",
      currentTrack: snap.track,
      positionMs: snap.position_ms,
      durationMs: snap.duration_ms,
      lastTickPerfMs: performance.now(),
    });
  },

  playAlbum: async (albumId, shuffle) => {
    const detail = await invoke<{ album: { title: string }; tracks: LibraryTrack[] } | null>(
      "cmd_get_album_detail",
      { albumId }
    );
    if (!detail || detail.tracks.length === 0) return;
    await get().playTracks(detail.tracks, 0, detail.album.title, shuffle);
  },

  playNext: async () => {
    const snap = await invoke<PlaybackStatePayload>("cmd_player_next");
    set({
      status: snap.status,
      isPlaying: snap.status === "playing",
      currentTrack: snap.track,
      positionMs: snap.position_ms,
      durationMs: snap.duration_ms,
      lastTickPerfMs: performance.now(),
    });
  },

  playPrev: async () => {
    const snap = await invoke<PlaybackStatePayload>("cmd_player_prev");
    set({
      status: snap.status,
      isPlaying: snap.status === "playing",
      currentTrack: snap.track,
      positionMs: snap.position_ms,
      durationMs: snap.duration_ms,
      lastTickPerfMs: performance.now(),
    });
  },

  togglePlayPause: async () => {
    const { status, currentTrack } = get();
    if (status === "playing") {
      const snap = await invoke<PlaybackStatePayload>("cmd_player_pause");
      set({
        status: snap.status,
        isPlaying: false,
        positionMs: snap.position_ms,
        lastTickPerfMs: performance.now(),
      });
    } else if (status === "paused" || (status === "stopped" && currentTrack)) {
      const snap = await invoke<PlaybackStatePayload>("cmd_player_resume");
      set({
        status: snap.status,
        isPlaying: snap.status === "playing",
        currentTrack: snap.track ?? currentTrack,
        positionMs: snap.position_ms,
        durationMs: snap.duration_ms,
        lastTickPerfMs: performance.now(),
      });
    }
  },

  toggleShuffle: async () => {
    const next = !get().shuffleEnabled;
    const q = await invoke<QueueSnapshot>("cmd_player_set_shuffle", { enabled: next });
    set({ queueSnapshot: q, shuffleEnabled: q.shuffle_enabled });
  },

  cycleRepeat: async () => {
    const cur = get().repeatMode;
    const next: RepeatMode = cur === "off" ? "all" : cur === "all" ? "one" : "off";
    const q = await invoke<QueueSnapshot>("cmd_player_set_repeat", { mode: next });
    set({ queueSnapshot: q, repeatMode: q.repeat_mode });
  },

  seekMs: async (positionMs) => {
    const clamped = Math.max(0, Math.min(Math.round(positionMs), get().durationMs || 0));
    set({ positionMs: clamped, lastTickPerfMs: performance.now() });
    await invoke("cmd_player_seek_ms", { positionMs: clamped });
  },

  setVolume: async (volume) => {
    const clamped = Math.max(0, Math.min(1, volume));
    set({ volume: clamped });
    await invoke("cmd_player_set_volume", { volume: clamped });
  },

  queuePlayNext: async (trackId) => {
    const q = await invoke<QueueSnapshot>("cmd_queue_play_next", { trackId });
    set({ queueSnapshot: q });
  },

  queueAdd: async (trackId) => {
    const q = await invoke<QueueSnapshot>("cmd_queue_add", { trackId });
    set({ queueSnapshot: q });
  },

  queuePlayAt: async (activePos) => {
    const snap = await invoke<PlaybackStatePayload>("cmd_queue_play_at", { activePos });
    set({
      status: snap.status,
      isPlaying: snap.status === "playing",
      currentTrack: snap.track,
      positionMs: snap.position_ms,
      durationMs: snap.duration_ms,
      lastTickPerfMs: performance.now(),
    });
  },

  queueRemove: async (activePos) => {
    const q = await invoke<QueueSnapshot>("cmd_queue_remove", { activePos });
    set({ queueSnapshot: q });
  },

  queueMove: async (fromPos, toPos) => {
    const q = await invoke<QueueSnapshot>("cmd_queue_move", { fromPos, toPos });
    set({ queueSnapshot: q });
  },

  queueClear: async () => {
    const q = await invoke<QueueSnapshot>("cmd_queue_clear");
    set({ queueSnapshot: q });
  },

  setEq: async (enabled, gains, preset) => {
    set({ eqEnabled: enabled, eqGains: gains, eqPreset: preset });
    await invoke("cmd_player_set_eq", {
      enabled,
      gainsDb: gains,
      preset,
    });
  },

  setReplayGainMode: async (mode) => {
    set({ replayGainMode: mode });
    await invoke("cmd_player_set_replaygain_mode", { mode });
  },

  loadDevices: async () => {
    const devices = await invoke<AudioDeviceInfo[]>("cmd_player_list_devices");
    set({ devices });
  },

  selectDevice: async (deviceId) => {
    set({ selectedDeviceId: deviceId });
    await invoke("cmd_player_select_device", { deviceId });
  },
}));
