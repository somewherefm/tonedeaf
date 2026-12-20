import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import type {
  AudioDeviceInfo,
  AudioPrefsPayload,
  EqSettingsPayload,
  LibrarySection,
  LibraryTrack,
  PlaybackPositionPayload,
  PlaybackStatePayload,
  PlaybackStatus,
  QueueSnapshot,
  RepeatMode,
  ReplayGainMode,
  RightDrawerTab,
} from "./types";

interface PlayerState {
  activeSection: LibrarySection;
  searchQuery: string;
  queueOpen: boolean;
  rightDrawerTab: RightDrawerTab;
  eqOpen: boolean;
  nowPlayingOpen: boolean;
  miniPlayer: boolean;
  miniAlwaysOnTop: boolean;
  miniLyricsOpen: boolean;

  status: PlaybackStatus;
  isPlaying: boolean;
  cloudBuffering: boolean;
  playbackError: string | null;
  positionMs: number;
  durationMs: number;
  lastTickPerfMs: number;
  volume: number;
  muted: boolean;
  lastNonZeroVolume: number;
  currentTrack: LibraryTrack | null;

  queueSnapshot: QueueSnapshot;
  shuffleEnabled: boolean;
  repeatMode: RepeatMode;

  eqEnabled: boolean;
  eqGains: number[];
  eqPreset: string;
  eqDeviceKey: string;
  eqDeviceLabel: string;
  eqCustomPresets: Record<string, number[]>;
  replayGainMode: ReplayGainMode;

  playbackSpeed: number;
  crossfadeMs: number;
  exponentialVolume: boolean;
  autoMixEnabled: boolean;

  devices: AudioDeviceInfo[];
  selectedDeviceId: string | null;

  initPlayback: () => Promise<void>;
  setActiveSection: (section: LibrarySection) => void;
  setSearchQuery: (query: string) => void;
  toggleQueue: () => void;
  openRightDrawer: (tab: RightDrawerTab) => void;
  setRightDrawerTab: (tab: RightDrawerTab) => void;
  toggleEq: () => void;
  toggleNowPlaying: () => void;
  toggleMiniPlayer: () => void;
  setMiniPlayer: (enabled: boolean) => void;
  toggleMiniAlwaysOnTop: () => void;
  toggleMiniLyrics: () => void;

  clearPlaybackError: () => void;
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
  toggleMute: () => Promise<void>;
  adjustVolume: (delta: number) => Promise<void>;

  queuePlayNext: (trackId: number) => Promise<void>;
  queueAdd: (trackId: number) => Promise<void>;
  queuePlayAt: (activePos: number) => Promise<void>;
  queueRemove: (activePos: number) => Promise<void>;
  queueMove: (fromPos: number, toPos: number) => Promise<void>;
  queueClear: () => Promise<void>;

  setEq: (enabled: boolean, gains: number[], preset: string) => Promise<void>;
  saveEqPreset: (name: string, gains: number[]) => Promise<void>;
  deleteEqPreset: (name: string) => Promise<void>;
  setReplayGainMode: (mode: ReplayGainMode) => Promise<void>;
  setAudioPrefs: (partial: Partial<AudioPrefsPayload>) => Promise<void>;
  setPlaybackSpeed: (speed: number) => Promise<void>;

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

function reportPlaybackError(
  err: unknown,
  set: (partial: Partial<PlayerState>) => void,
  get: () => PlayerState
) {
  const msg = String(err);
  set({ playbackError: msg });
  window.setTimeout(() => {
    if (get().playbackError === msg) set({ playbackError: null });
  }, 6000);
}

export const usePlayerStore = create<PlayerState>((set, get) => ({
  activeSection: "home",
  searchQuery: "",
  queueOpen: false,
  rightDrawerTab: "queue",
  eqOpen: false,
  nowPlayingOpen: false,
  miniPlayer: false,
  miniAlwaysOnTop: true,
  miniLyricsOpen: false,

  status: "stopped",
  isPlaying: false,
  cloudBuffering: false,
  playbackError: null,
  positionMs: 0,
  durationMs: 0,
  lastTickPerfMs: performance.now(),
  volume: 0.8,
  muted: false,
  lastNonZeroVolume: 0.8,
  currentTrack: null,

  queueSnapshot: EMPTY_QUEUE,
  shuffleEnabled: false,
  repeatMode: "off",

  eqEnabled: false,
  eqGains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  eqPreset: "Flat",
  eqDeviceKey: "__default__",
  eqDeviceLabel: "Windows Default",
  eqCustomPresets: {},
  replayGainMode: "track",

  playbackSpeed: 1.0,
  crossfadeMs: 0,
  exponentialVolume: false,
  autoMixEnabled: false,

  devices: [],
  selectedDeviceId: null,

  initPlayback: async () => {
    if (!playbackListenersAttached) {
      playbackListenersAttached = true;
      await listen<PlaybackStatePayload>("playback:state", (event) => {
        const p = event.payload;
        set((state) => ({
          status: p.status,
          isPlaying: p.status === "playing",
          cloudBuffering: p.status === "stopped" ? false : state.cloudBuffering,
          currentTrack: p.track,
          positionMs: p.position_ms,
          durationMs: p.duration_ms,
          volume: p.volume,
          lastTickPerfMs: performance.now(),
        }));
      });
      await listen<boolean>("gdrive:buffering", (event) => {
        set({ cloudBuffering: event.payload });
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
      await listen<EqSettingsPayload>("eq:updated", (event) => {
        const eq = event.payload;
        set({
          eqEnabled: eq.enabled,
          eqGains: eq.gains_db,
          eqPreset: eq.preset,
          eqDeviceKey: eq.device_key ?? "__default__",
          eqDeviceLabel: eq.device_label ?? "Windows Default",
          eqCustomPresets: eq.custom_presets ?? {},
        });
      });
    }

    const [snap, queue, devices, eq, rgMode, audioPrefs] = await Promise.all([
      invoke<PlaybackStatePayload>("cmd_player_get_state"),
      invoke<QueueSnapshot>("cmd_queue_get"),
      invoke<AudioDeviceInfo[]>("cmd_player_list_devices"),
      invoke<EqSettingsPayload>("cmd_player_get_eq"),
      invoke<ReplayGainMode>("cmd_player_get_replaygain_mode"),
      invoke<AudioPrefsPayload>("cmd_player_get_audio_prefs"),
    ]);

    set({
      status: snap.status,
      isPlaying: snap.status === "playing",
      currentTrack: snap.track,
      positionMs: snap.position_ms,
      durationMs: snap.duration_ms,
      volume: snap.volume,
      muted: snap.volume === 0,
      lastNonZeroVolume: snap.volume > 0 ? snap.volume : 0.8,
      queueSnapshot: queue,
      shuffleEnabled: queue.shuffle_enabled,
      repeatMode: queue.repeat_mode,
      devices,
      eqEnabled: eq.enabled,
      eqGains: eq.gains_db,
      eqPreset: eq.preset,
      eqDeviceKey: eq.device_key ?? "__default__",
      eqDeviceLabel: eq.device_label ?? "Windows Default",
      eqCustomPresets: eq.custom_presets ?? {},
      replayGainMode: rgMode,
      playbackSpeed: audioPrefs.playback_speed,
      crossfadeMs: audioPrefs.crossfade_ms,
      exponentialVolume: audioPrefs.exponential_volume,
      autoMixEnabled: audioPrefs.auto_mix_enabled,
      lastTickPerfMs: performance.now(),
    });

    void invoke("cmd_consume_pending_open_files");
  },

  setActiveSection: (activeSection) => set({ activeSection }),
  setSearchQuery: (searchQuery) => set({ searchQuery }),
  toggleQueue: () => get().openRightDrawer("queue"),
  openRightDrawer: (tab) =>
    set((s) =>
      s.queueOpen && s.rightDrawerTab === tab
        ? { queueOpen: false }
        : { queueOpen: true, rightDrawerTab: tab }
    ),
  setRightDrawerTab: (rightDrawerTab) => set({ rightDrawerTab }),
  toggleEq: () => set((s) => ({ eqOpen: !s.eqOpen })),
  toggleNowPlaying: () =>
    set((s) => ({
      nowPlayingOpen: !s.nowPlayingOpen,
      eqOpen: s.nowPlayingOpen ? false : s.eqOpen,
    })),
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
  toggleMiniLyrics: () => set((s) => ({ miniLyricsOpen: !s.miniLyricsOpen })),

  clearPlaybackError: () => set({ playbackError: null }),

  playTrack: async (track) => {
    set({ playbackError: null });
    try {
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
    } catch (err) {
      reportPlaybackError(err, set, get);
    }
  },

  playTracks: async (tracks, startIndex, source, forceShuffle) => {
    if (tracks.length === 0) return;
    set({ playbackError: null });
    try {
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
    } catch (err) {
      reportPlaybackError(err, set, get);
    }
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
    set({ playbackError: null });
    try {
      const snap = await invoke<PlaybackStatePayload>("cmd_player_next");
      set({
        status: snap.status,
        isPlaying: snap.status === "playing",
        currentTrack: snap.track,
        positionMs: snap.position_ms,
        durationMs: snap.duration_ms,
        lastTickPerfMs: performance.now(),
      });
    } catch (err) {
      reportPlaybackError(err, set, get);
    }
  },

  playPrev: async () => {
    set({ playbackError: null });
    try {
      const snap = await invoke<PlaybackStatePayload>("cmd_player_prev");
      set({
        status: snap.status,
        isPlaying: snap.status === "playing",
        currentTrack: snap.track,
        positionMs: snap.position_ms,
        durationMs: snap.duration_ms,
        lastTickPerfMs: performance.now(),
      });
    } catch (err) {
      reportPlaybackError(err, set, get);
    }
  },

  togglePlayPause: async () => {
    const { status, currentTrack } = get();
    if (status === "playing") {
      set({ playbackError: null });
      try {
        const snap = await invoke<PlaybackStatePayload>("cmd_player_pause");
        set({
          status: snap.status,
          isPlaying: false,
          positionMs: snap.position_ms,
          lastTickPerfMs: performance.now(),
        });
      } catch (err) {
        reportPlaybackError(err, set, get);
      }
    } else if (status === "paused" || (status === "stopped" && currentTrack)) {
      set({ playbackError: null });
      try {
        const snap = await invoke<PlaybackStatePayload>("cmd_player_resume");
        set({
          status: snap.status,
          isPlaying: snap.status === "playing",
          currentTrack: snap.track ?? currentTrack,
          positionMs: snap.position_ms,
          durationMs: snap.duration_ms,
          lastTickPerfMs: performance.now(),
        });
      } catch (err) {
        reportPlaybackError(err, set, get);
      }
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
    set((s) => ({
      volume: clamped,
      muted: clamped === 0,
      lastNonZeroVolume: clamped > 0.01 ? clamped : s.lastNonZeroVolume,
    }));
    await invoke("cmd_player_set_volume", { volume: clamped });
  },

  toggleMute: async () => {
    const { volume, muted, lastNonZeroVolume } = get();
    if (muted || volume === 0) {
      const target = lastNonZeroVolume > 0.01 ? lastNonZeroVolume : 0.8;
      await get().setVolume(target);
    } else {
      set({ lastNonZeroVolume: volume });
      await get().setVolume(0);
    }
  },

  adjustVolume: async (delta) => {
    const next = Math.max(0, Math.min(1, Math.round((get().volume + delta) * 100) / 100));
    await get().setVolume(next);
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
    set({ playbackError: null });
    try {
      const snap = await invoke<PlaybackStatePayload>("cmd_queue_play_at", { activePos });
      set({
        status: snap.status,
        isPlaying: snap.status === "playing",
        currentTrack: snap.track,
        positionMs: snap.position_ms,
        durationMs: snap.duration_ms,
        lastTickPerfMs: performance.now(),
      });
    } catch (err) {
      reportPlaybackError(err, set, get);
    }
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

  saveEqPreset: async (name, gains) => {
    const presets = await invoke<Record<string, number[]>>("cmd_player_save_eq_preset", {
      name,
      gainsDb: gains,
    });
    set({ eqCustomPresets: presets, eqPreset: name.trim() });
  },

  deleteEqPreset: async (name) => {
    const presets = await invoke<Record<string, number[]>>("cmd_player_delete_eq_preset", {
      name,
    });
    set((s) => ({
      eqCustomPresets: presets,
      eqPreset: s.eqPreset === name ? "Custom" : s.eqPreset,
    }));
  },

  setReplayGainMode: async (mode) => {
    set({ replayGainMode: mode });
    await invoke("cmd_player_set_replaygain_mode", { mode });
  },

  setAudioPrefs: async (partial) => {
    const next: AudioPrefsPayload = {
      playback_speed: partial.playback_speed ?? get().playbackSpeed,
      crossfade_ms: partial.crossfade_ms ?? get().crossfadeMs,
      exponential_volume: partial.exponential_volume ?? get().exponentialVolume,
      auto_mix_enabled: partial.auto_mix_enabled ?? get().autoMixEnabled,
    };
    const saved = await invoke<AudioPrefsPayload>("cmd_player_set_audio_prefs", { prefs: next });
    set({
      playbackSpeed: saved.playback_speed,
      crossfadeMs: saved.crossfade_ms,
      exponentialVolume: saved.exponential_volume,
      autoMixEnabled: saved.auto_mix_enabled,
    });
  },

  setPlaybackSpeed: async (speed) => {
    const clamped = await invoke<number>("cmd_player_set_playback_speed", { speed });
    set({ playbackSpeed: clamped });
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
