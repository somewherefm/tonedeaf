import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { create } from "zustand";
import type {
  AudioDeviceInfo,
  AudioPrefsPayload,
  AutoEqIndexEntry,
  AutoEqPresetDescriptor,
  AutoEqSearchResponse,
  EqMode,
  EqSettingsPayload,
  LibrarySection,
  LibraryTrack,
  ParametricBand,
  ParsedAutoEqProfile,
  PlaybackPositionPayload,
  PlaybackStatePayload,
  PlaybackStatus,
  QueueSnapshot,
  RepeatMode,
  ReplayGainMode,
  RightDrawerTab,
  SignalPathSnapshot,
  StoredParametricPreset,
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
  eqMode: EqMode;
  eqPreampDb: number;
  parametricBands: ParametricBand[];
  parametricPreset: string;
  customParametricPresets: Record<string, StoredParametricPreset>;
  autoeqPresets: AutoEqPresetDescriptor[];
  autoeqSearchResults: AutoEqIndexEntry[];
  autoeqTotalIndexed: number;
  autoeqSearching: boolean;
  autoeqStaleWarning: string | null;
  autoeqFetchingPath: string | null;
  signalPath: SignalPathSnapshot | null;
  replayGainMode: ReplayGainMode;

  playbackSpeed: number;
  crossfadeMs: number;
  exponentialVolume: boolean;
  autoMixEnabled: boolean;
  audiophileMode: boolean;
  exclusiveMode: boolean;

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
  setEqMode: (mode: EqMode) => Promise<void>;
  setParametricEq: (
    enabled: boolean,
    preampDb: number,
    bands: ParametricBand[],
    preset: string,
  ) => Promise<void>;
  saveParametricPreset: (
    name: string,
    preampDb: number,
    bands: ParametricBand[],
  ) => Promise<void>;
  deleteParametricPreset: (name: string) => Promise<void>;
  loadAutoEqPresets: () => Promise<void>;
  importAutoEqFile: () => Promise<ParsedAutoEqProfile | null>;
  importAutoEqText: (rawText: string, name?: string) => Promise<ParsedAutoEqProfile>;
  searchAutoEqDb: (query: string, forceRefresh?: boolean) => Promise<void>;
  applyAutoEqEntry: (entry: AutoEqIndexEntry) => Promise<ParsedAutoEqProfile>;
  refreshSignalPath: () => Promise<void>;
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
  eqMode: "graphic",
  eqPreampDb: 0,
  parametricBands: [
    { enabled: true, filter_type: "peaking", freq_hz: 60, gain_db: 0, q: 1.0, channel: "stereo" },
    { enabled: true, filter_type: "peaking", freq_hz: 250, gain_db: 0, q: 1.0, channel: "stereo" },
    { enabled: true, filter_type: "peaking", freq_hz: 1000, gain_db: 0, q: 1.0, channel: "stereo" },
    { enabled: true, filter_type: "peaking", freq_hz: 4000, gain_db: 0, q: 1.0, channel: "stereo" },
    { enabled: true, filter_type: "peaking", freq_hz: 12000, gain_db: 0, q: 1.0, channel: "stereo" },
  ],
  parametricPreset: "Custom",
  customParametricPresets: {},
  autoeqPresets: [],
  autoeqSearchResults: [],
  autoeqTotalIndexed: 0,
  autoeqSearching: false,
  autoeqStaleWarning: null,
  autoeqFetchingPath: null,
  signalPath: null,
  replayGainMode: "track",

  playbackSpeed: 1.0,
  crossfadeMs: 0,
  exponentialVolume: false,
  autoMixEnabled: false,
  audiophileMode: false,
  exclusiveMode: false,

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
          eqMode: eq.mode ?? "graphic",
          eqPreampDb: eq.preamp_db ?? 0,
          parametricBands: eq.parametric_bands ?? get().parametricBands,
          parametricPreset: eq.parametric_preset ?? "Custom",
          customParametricPresets: eq.custom_parametric_presets ?? {},
        });
        if (get().audiophileMode) {
          void get().refreshSignalPath();
        }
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
      eqMode: eq.mode ?? "graphic",
      eqPreampDb: eq.preamp_db ?? 0,
      parametricBands: eq.parametric_bands ?? get().parametricBands,
      parametricPreset: eq.parametric_preset ?? "Custom",
      customParametricPresets: eq.custom_parametric_presets ?? {},
      replayGainMode: rgMode,
      playbackSpeed: audioPrefs.playback_speed,
      crossfadeMs: audioPrefs.crossfade_ms,
      exponentialVolume: audioPrefs.exponential_volume,
      autoMixEnabled: audioPrefs.auto_mix_enabled,
      audiophileMode: Boolean(audioPrefs.audiophile_mode),
      exclusiveMode: Boolean(audioPrefs.exclusive_mode),
      lastTickPerfMs: performance.now(),
    });

    if (audioPrefs.audiophile_mode) {
      void get().loadAutoEqPresets();
      void get().refreshSignalPath();
    }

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
    set({ eqEnabled: enabled, eqGains: gains, eqPreset: preset, eqMode: "graphic" });
    await invoke("cmd_player_set_eq", {
      enabled,
      gainsDb: gains,
      preset,
    });
    if (get().audiophileMode) {
      void get().refreshSignalPath();
    }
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

  setEqMode: async (mode) => {
    set({ eqMode: mode });
    const payload = await invoke<EqSettingsPayload>("cmd_player_set_eq_mode", { mode });
    set({
      eqEnabled: payload.enabled,
      eqGains: payload.gains_db,
      eqPreset: payload.preset,
      eqMode: payload.mode ?? mode,
      eqPreampDb: payload.preamp_db ?? get().eqPreampDb,
      parametricBands: payload.parametric_bands ?? get().parametricBands,
      parametricPreset: payload.parametric_preset ?? "Custom",
      customParametricPresets: payload.custom_parametric_presets ?? get().customParametricPresets,
    });
    if (get().audiophileMode) {
      void get().refreshSignalPath();
    }
  },

  setParametricEq: async (enabled, preampDb, bands, preset) => {
    set({
      eqEnabled: enabled,
      eqMode: "parametric",
      eqPreampDb: preampDb,
      parametricBands: bands,
      parametricPreset: preset,
    });
    await invoke("cmd_player_set_parametric_eq", {
      enabled,
      preampDb,
      bands,
      preset,
    });
    if (get().audiophileMode) {
      void get().refreshSignalPath();
    }
  },

  saveParametricPreset: async (name, preampDb, bands) => {
    const presets = await invoke<Record<string, StoredParametricPreset>>(
      "cmd_player_save_parametric_preset",
      { name, preampDb, bands },
    );
    set({ customParametricPresets: presets, parametricPreset: name.trim() });
  },

  deleteParametricPreset: async (name) => {
    const presets = await invoke<Record<string, StoredParametricPreset>>(
      "cmd_player_delete_parametric_preset",
      { name },
    );
    set((s) => ({
      customParametricPresets: presets,
      parametricPreset: s.parametricPreset === name ? "Custom" : s.parametricPreset,
    }));
  },

  loadAutoEqPresets: async () => {
    try {
      const presets = await invoke<AutoEqPresetDescriptor[]>("cmd_player_list_autoeq_presets");
      set({ autoeqPresets: presets });
    } catch {
      // Ignore outside Tauri
    }
  },

  importAutoEqFile: async () => {
    const selected = await open({
      multiple: false,
      title: "Import AutoEq / Equalizer APO Preset (.txt)",
      filters: [{ name: "AutoEq Text", extensions: ["txt"] }],
    });
    if (!selected || typeof selected !== "string") return null;
    const parsed = await invoke<ParsedAutoEqProfile>("cmd_player_import_autoeq", {
      filePath: selected,
      rawText: null,
      name: null,
    });
    await get().setParametricEq(true, parsed.preamp_db, parsed.bands, parsed.name);
    return parsed;
  },

  importAutoEqText: async (rawText, name) => {
    const parsed = await invoke<ParsedAutoEqProfile>("cmd_player_import_autoeq", {
      filePath: null,
      rawText,
      name: name ?? null,
    });
    await get().setParametricEq(true, parsed.preamp_db, parsed.bands, parsed.name);
    return parsed;
  },

  searchAutoEqDb: async (query, forceRefresh = false) => {
    set({ autoeqSearching: true, autoeqStaleWarning: null });
    try {
      const resp = await invoke<AutoEqSearchResponse>("cmd_player_search_autoeq_db", {
        query,
        forceRefresh,
      });
      set({
        autoeqSearchResults: resp.entries,
        autoeqTotalIndexed: resp.total_indexed,
        autoeqStaleWarning: resp.stale_warning,
        autoeqSearching: false,
      });
    } catch (e) {
      set({
        autoeqSearching: false,
        autoeqStaleWarning: String(e),
      });
    }
  },

  applyAutoEqEntry: async (entry) => {
    set({ autoeqFetchingPath: entry.rel_path });
    try {
      const parsed = await invoke<ParsedAutoEqProfile>("cmd_player_fetch_autoeq_profile", {
        entry,
      });
      await get().setParametricEq(true, parsed.preamp_db, parsed.bands, parsed.name);
      return parsed;
    } finally {
      set({ autoeqFetchingPath: null });
    }
  },

  refreshSignalPath: async () => {
    try {
      const signalPath = await invoke<SignalPathSnapshot>("cmd_player_get_signal_path");
      set({ signalPath });
    } catch {
      // Ignore outside Tauri
    }
  },

  setReplayGainMode: async (mode) => {
    set({ replayGainMode: mode });
    await invoke("cmd_player_set_replaygain_mode", { mode });
    if (get().audiophileMode) {
      void get().refreshSignalPath();
    }
  },

  setAudioPrefs: async (partial) => {
    const prevAudiophile = get().audiophileMode;
    const nextAudiophile = partial.audiophile_mode ?? prevAudiophile;
    const next: AudioPrefsPayload = {
      playback_speed: partial.playback_speed ?? get().playbackSpeed,
      crossfade_ms: partial.crossfade_ms ?? get().crossfadeMs,
      exponential_volume: partial.exponential_volume ?? get().exponentialVolume,
      auto_mix_enabled: partial.auto_mix_enabled ?? get().autoMixEnabled,
      audiophile_mode: nextAudiophile,
      exclusive_mode: nextAudiophile
        ? (partial.exclusive_mode ?? get().exclusiveMode)
        : false,
    };
    const saved = await invoke<AudioPrefsPayload>("cmd_player_set_audio_prefs", { prefs: next });
    set({
      playbackSpeed: saved.playback_speed,
      crossfadeMs: saved.crossfade_ms,
      exponentialVolume: saved.exponential_volume,
      autoMixEnabled: saved.auto_mix_enabled,
      audiophileMode: Boolean(saved.audiophile_mode),
      exclusiveMode: Boolean(saved.exclusive_mode),
    });
    if (!prevAudiophile && saved.audiophile_mode) {
      void get().loadAutoEqPresets();
    }
    if (saved.audiophile_mode) {
      void get().refreshSignalPath();
    }
  },

  setPlaybackSpeed: async (speed) => {
    const clamped = await invoke<number>("cmd_player_set_playback_speed", { speed });
    set({ playbackSpeed: clamped });
    if (get().audiophileMode) {
      void get().refreshSignalPath();
    }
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
