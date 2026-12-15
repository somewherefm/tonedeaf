import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import type {
  ArtworkAccent,
  GridDensity,
  ThemeMode,
  ThemePalette,
  ThemeSettingsPayload,
} from "./types";

interface ThemeState {
  mode: ThemeMode;
  palette: ThemePalette;
  density: GridDensity;
  artworkAccent: boolean;
  currentAccent: ArtworkAccent | null;
  initTheme: () => Promise<void>;
  setMode: (mode: ThemeMode) => void;
  setPalette: (palette: ThemePalette) => void;
  setDensity: (density: GridDensity) => void;
  setArtworkAccent: (enabled: boolean) => void;
  loadAlbumAccent: (albumId: number | null) => Promise<void>;
}

function persistTheme(state: Pick<ThemeState, "mode" | "palette" | "density" | "artworkAccent">) {
  const payload: ThemeSettingsPayload = {
    mode: state.mode,
    palette: state.palette,
    density: state.density,
    artwork_accent: state.artworkAccent,
  };
  void invoke("cmd_set_theme_settings", { settings: payload });
}

export const useThemeStore = create<ThemeState>((set, get) => ({
  mode: "system",
  palette: "clean",
  density: "comfortable",
  artworkAccent: true,
  currentAccent: null,

  initTheme: async () => {
    try {
      const saved = await invoke<ThemeSettingsPayload>("cmd_get_theme_settings");
      set({
        mode: saved.mode,
        palette: saved.palette,
        density: saved.density,
        artworkAccent: saved.artwork_accent,
      });
    } catch {
      // Fall back to defaults if unavailable
    }
  },

  setMode: (mode) => {
    set({ mode });
    persistTheme({ ...get(), mode });
  },

  setPalette: (palette) => {
    set({ palette });
    persistTheme({ ...get(), palette });
  },

  setDensity: (density) => {
    set({ density });
    persistTheme({ ...get(), density });
  },

  setArtworkAccent: (artworkAccent) => {
    set({ artworkAccent });
    persistTheme({ ...get(), artworkAccent });
  },

  loadAlbumAccent: async (albumId) => {
    if (!albumId || !get().artworkAccent) {
      set({ currentAccent: null });
      return;
    }
    try {
      const accent = await invoke<ArtworkAccent | null>("cmd_get_album_accent", { albumId });
      set({ currentAccent: accent });
    } catch {
      set({ currentAccent: null });
    }
  },
}));

export function resolveEffectiveMode(mode: ThemeMode): "light" | "dark" {
  if (mode !== "system") return mode;
  return window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}
