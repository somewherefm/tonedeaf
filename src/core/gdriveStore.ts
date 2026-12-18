import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { useLibraryStore } from "./libraryStore";
import type {
  GdriveFolderItem,
  GdrivePinProgress,
  GdriveStatus,
  MusicFolder,
} from "./types";

interface FolderCrumb {
  id: string;
  name: string;
}

interface GdriveState {
  status: GdriveStatus | null;
  connecting: boolean;
  syncing: boolean;
  savingCredentials: boolean;
  browserOpen: boolean;
  loadingFolders: boolean;
  breadcrumbs: FolderCrumb[];
  folders: GdriveFolderItem[];
  pinProgress: GdrivePinProgress | null;
  clearingCache: boolean;
  error: string | null;

  initGdrive: () => Promise<void>;
  refreshStatus: () => Promise<void>;
  syncNow: (forceFull?: boolean) => Promise<void>;
  saveCredentials: (
    clientId: string,
    clientSecret?: string,
    clearSecret?: boolean,
  ) => Promise<void>;
  connect: () => Promise<void>;
  disconnect: (removeFolders: boolean) => Promise<void>;
  openFolderBrowser: () => Promise<void>;
  closeFolderBrowser: () => void;
  navigateIntoFolder: (folder: GdriveFolderItem) => Promise<void>;
  navigateToCrumb: (index: number) => Promise<void>;
  selectCurrentFolder: () => Promise<MusicFolder | null>;
  setCacheLimit: (limitBytes: number) => Promise<void>;
  pinTrack: (trackId: number, pinned: boolean) => Promise<void>;
  pinAlbum: (albumId: number, pinned: boolean) => Promise<void>;
  clearCache: (includePinned: boolean) => Promise<void>;
  clearError: () => void;
}

let listenersAttached = false;

export const useGdriveStore = create<GdriveState>((set, get) => ({
  status: null,
  connecting: false,
  syncing: false,
  savingCredentials: false,
  browserOpen: false,
  loadingFolders: false,
  breadcrumbs: [{ id: "root", name: "My Drive" }],
  folders: [],
  pinProgress: null,
  clearingCache: false,
  error: null,

  initGdrive: async () => {
    if (!listenersAttached) {
      listenersAttached = true;
      try {
        await listen<GdriveStatus>("gdrive:auth-changed", (event) => {
          set({ status: event.payload });
        });
        await listen<boolean>("gdrive:sync-state", (event) => {
          set({ syncing: event.payload });
        });
        await listen("gdrive:cache-updated", () => {
          void get().refreshStatus();
          const selected = useLibraryStore.getState().selectedAlbum;
          if (selected) {
            void useLibraryStore.getState().openAlbum(selected.album.id);
          }
        });
        await listen<GdrivePinProgress>("gdrive:pin-progress", (event) => {
          set({ pinProgress: event.payload.active ? event.payload : null });
        });
      } catch {
        // ignore outside Tauri
      }
    }
    await get().refreshStatus();
  },

  refreshStatus: async () => {
    try {
      const status = await invoke<GdriveStatus>("cmd_gdrive_get_status");
      set({ status });
    } catch {
      // ignore outside Tauri
    }
  },

  syncNow: async (forceFull) => {
    set({ error: null });
    try {
      await invoke<boolean>("cmd_gdrive_sync_now", {
        forceFull: forceFull ?? false,
      });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  saveCredentials: async (clientId, clientSecret, clearSecret) => {
    set({ savingCredentials: true, error: null });
    try {
      const status = await invoke<GdriveStatus>("cmd_gdrive_save_credentials", {
        clientId,
        clientSecret: clientSecret ?? null,
        clearSecret: clearSecret ?? false,
      });
      set({ status, savingCredentials: false });
    } catch (e) {
      set({ error: String(e), savingCredentials: false });
    }
  },

  connect: async () => {
    set({ connecting: true, error: null });
    try {
      const status = await invoke<GdriveStatus>("cmd_gdrive_connect");
      set({ status, connecting: false });
    } catch (e) {
      set({ error: String(e), connecting: false });
    }
  },

  disconnect: async (removeFolders) => {
    set({ error: null });
    try {
      const status = await invoke<GdriveStatus>("cmd_gdrive_disconnect", {
        removeFolders,
      });
      set({ status });
      if (removeFolders) {
        await useLibraryStore.getState().reloadLibraryViews();
      }
    } catch (e) {
      set({ error: String(e) });
    }
  },

  openFolderBrowser: async () => {
    set({
      browserOpen: true,
      loadingFolders: true,
      breadcrumbs: [{ id: "root", name: "My Drive" }],
      folders: [],
      error: null,
    });
    try {
      const folders = await invoke<GdriveFolderItem[]>("cmd_gdrive_list_folders", {
        parentId: "root",
      });
      set({ folders, loadingFolders: false });
    } catch (e) {
      set({ error: String(e), loadingFolders: false });
    }
  },

  closeFolderBrowser: () => {
    set({ browserOpen: false });
  },

  navigateIntoFolder: async (folder) => {
    const nextCrumbs = [...get().breadcrumbs, { id: folder.id, name: folder.name }];
    set({ loadingFolders: true, breadcrumbs: nextCrumbs, error: null });
    try {
      const folders = await invoke<GdriveFolderItem[]>("cmd_gdrive_list_folders", {
        parentId: folder.id,
      });
      set({ folders, loadingFolders: false });
    } catch (e) {
      set({ error: String(e), loadingFolders: false });
    }
  },

  navigateToCrumb: async (index) => {
    const crumbs = get().breadcrumbs.slice(0, index + 1);
    const target = crumbs[crumbs.length - 1] ?? { id: "root", name: "My Drive" };
    set({ loadingFolders: true, breadcrumbs: crumbs, error: null });
    try {
      const folders = await invoke<GdriveFolderItem[]>("cmd_gdrive_list_folders", {
        parentId: target.id,
      });
      set({ folders, loadingFolders: false });
    } catch (e) {
      set({ error: String(e), loadingFolders: false });
    }
  },

  selectCurrentFolder: async () => {
    const crumbs = get().breadcrumbs;
    const current = crumbs[crumbs.length - 1];
    if (!current) return null;
    const displayName = crumbs.map((c) => c.name).join(" / ");
    set({ error: null });
    try {
      const added = await invoke<MusicFolder>("cmd_gdrive_add_folder", {
        remoteId: current.id,
        displayName,
      });
      await useLibraryStore.getState().reloadFolders();
      set({ browserOpen: false });
      return added;
    } catch (e) {
      set({ error: String(e) });
      return null;
    }
  },

  setCacheLimit: async (limitBytes) => {
    set({ error: null });
    try {
      const status = await invoke<GdriveStatus>("cmd_gdrive_set_cache_limit", {
        limitBytes,
      });
      set({ status });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  pinTrack: async (trackId, pinned) => {
    set({ error: null });
    try {
      const status = await invoke<GdriveStatus>("cmd_gdrive_pin_track", {
        trackId,
        pinned,
      });
      set({ status });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  pinAlbum: async (albumId, pinned) => {
    set({ error: null });
    try {
      const status = await invoke<GdriveStatus>("cmd_gdrive_pin_album", {
        albumId,
        pinned,
      });
      set({ status });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  clearCache: async (includePinned) => {
    set({ clearingCache: true, error: null });
    try {
      const status = await invoke<GdriveStatus>("cmd_gdrive_clear_cache", {
        includePinned,
      });
      set({ status, clearingCache: false });
    } catch (e) {
      set({ error: String(e), clearingCache: false });
    }
  },

  clearError: () => set({ error: null }),
}));
