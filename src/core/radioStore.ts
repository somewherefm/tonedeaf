import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { create } from "zustand";
import { useLibraryStore } from "./libraryStore";
import { usePlayerStore } from "./playerStore";
import type {
  LocalResumeSnapshot,
  RadioFavourite,
  RadioHistoryEntry,
  RadioStatePayload,
  RadioStation,
} from "./types";

interface RadioState {
  active: boolean;
  streamState: string;
  station: RadioStation | null;
  streamTitle: string | null;
  error: string | null;
  reconnectAttempt: number;
  resumeSnapshot: LocalResumeSnapshot | null;

  stations: RadioStation[];
  searching: boolean;
  searchError: string | null;
  favourites: RadioFavourite[];
  history: RadioHistoryEntry[];

  initRadio: () => Promise<void>;
  searchStations: (opts: {
    query?: string;
    tag?: string;
    country?: string;
    mode?: "topvote" | "topclick";
  }) => Promise<void>;
  loadTopStations: (mode?: "topvote" | "topclick") => Promise<void>;
  playStation: (station: RadioStation) => Promise<void>;
  stopRadio: () => Promise<void>;
  resumeLocalAfterRadio: () => Promise<void>;
  dismissResumePrompt: () => Promise<void>;
  loadFavourites: () => Promise<void>;
  toggleFavourite: (station: RadioStation) => Promise<void>;
  loadHistory: () => Promise<void>;
  clearHistory: () => Promise<void>;
}

let radioListenersAttached = false;
let unlistenRadio: UnlistenFn | null = null;

export const useRadioStore = create<RadioState>((set, get) => ({
  active: false,
  streamState: "idle",
  station: null,
  streamTitle: null,
  error: null,
  reconnectAttempt: 0,
  resumeSnapshot: null,

  stations: [],
  searching: false,
  searchError: null,
  favourites: [],
  history: [],

  initRadio: async () => {
    if (!radioListenersAttached) {
      radioListenersAttached = true;
      try {
        unlistenRadio?.();
        unlistenRadio = await listen<RadioStatePayload>("radio:state", (ev) => {
          const p = ev.payload;
          set({
            active: p.active,
            streamState: p.stream_state,
            station: p.station,
            streamTitle: p.stream_title,
            error: p.error,
            reconnectAttempt: p.reconnect_attempt,
            resumeSnapshot: p.resume_snapshot,
          });
        });
      } catch {
        // ignore outside Tauri
      }
    }
    try {
      const p = await invoke<RadioStatePayload>("cmd_radio_get_state");
      set({
        active: p.active,
        streamState: p.stream_state,
        station: p.station,
        streamTitle: p.stream_title,
        error: p.error,
        reconnectAttempt: p.reconnect_attempt,
        resumeSnapshot: p.resume_snapshot,
      });
    } catch {
      // ignore outside Tauri
    }
    await Promise.all([get().loadFavourites(), get().loadHistory()]);
  },

  searchStations: async ({ query, tag, country, mode }) => {
    set({ searching: true, searchError: null });
    try {
      const stations = await invoke<RadioStation[]>("cmd_radio_search", {
        query: query ?? null,
        tag: tag ?? null,
        country: country ?? null,
        mode: mode ?? "topvote",
        limit: 40,
      });
      set({ stations, searching: false });
    } catch (e) {
      set({ searchError: String(e), searching: false });
    }
  },

  loadTopStations: async (mode = "topvote") => {
    await get().searchStations({ mode });
  },

  playStation: async (station) => {
    set({ error: null, streamState: "connecting", active: true, station });
    try {
      const p = await invoke<RadioStatePayload>("cmd_radio_play_station", {
        station,
      });
      set({
        active: p.active,
        streamState: p.stream_state,
        station: p.station,
        streamTitle: p.stream_title,
        error: p.error,
        reconnectAttempt: p.reconnect_attempt,
        resumeSnapshot: p.resume_snapshot,
      });
      await get().loadHistory();
    } catch (e) {
      set({
        active: false,
        streamState: "error",
        error: String(e),
      });
      await get().loadFavourites();
    }
  },

  stopRadio: async () => {
    try {
      const p = await invoke<RadioStatePayload>("cmd_radio_stop");
      set({
        active: p.active,
        streamState: p.stream_state,
        station: p.station,
        streamTitle: p.stream_title,
        error: p.error,
        reconnectAttempt: p.reconnect_attempt,
        resumeSnapshot: p.resume_snapshot,
      });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  resumeLocalAfterRadio: async () => {
    const snap = get().resumeSnapshot;
    if (!snap) return;
    const track = useLibraryStore
      .getState()
      .tracks.find((t) => t.id === snap.track_id);
    await invoke("cmd_radio_dismiss_resume").catch(() => {});
    set({ resumeSnapshot: null });
    if (track) {
      await usePlayerStore.getState().playTrack(track);
      if (snap.position_ms > 500) {
        await usePlayerStore.getState().seekMs(snap.position_ms);
      }
    }
  },

  dismissResumePrompt: async () => {
    await invoke("cmd_radio_dismiss_resume").catch(() => {});
    set({ resumeSnapshot: null });
  },

  loadFavourites: async () => {
    try {
      const favourites = await invoke<RadioFavourite[]>(
        "cmd_radio_list_favourites",
      );
      set({ favourites });
    } catch {
      // ignore
    }
  },

  toggleFavourite: async (station) => {
    try {
      await invoke<boolean>("cmd_radio_toggle_favourite", { station });
      await get().loadFavourites();
    } catch (e) {
      set({ error: String(e) });
    }
  },

  loadHistory: async () => {
    try {
      const history = await invoke<RadioHistoryEntry[]>(
        "cmd_radio_list_history",
      );
      set({ history });
    } catch {
      // ignore
    }
  },

  clearHistory: async () => {
    try {
      await invoke("cmd_radio_clear_history");
      set({ history: [] });
    } catch (e) {
      set({ error: String(e) });
    }
  },
}));
