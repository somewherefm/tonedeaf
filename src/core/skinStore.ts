import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { create } from "zustand";
import type {
  ActiveSkinPayload,
  LocalSkinInspection,
  SkinSummary,
} from "./types";

let skinStyleSheet: CSSStyleSheet | null = null;

function ensureSkinStyleSheet(): CSSStyleSheet | null {
  if (typeof document === "undefined" || typeof CSSStyleSheet === "undefined") {
    return null;
  }
  if (!skinStyleSheet) {
    skinStyleSheet = new CSSStyleSheet();
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, skinStyleSheet];
  }
  return skinStyleSheet;
}

function resolveCssPlaceholders(
  cssTemplate: string,
  assetFiles: Record<string, string>,
): string {
  if (!cssTemplate) return "";
  return cssTemplate.replace(
    /__TONEDEAF_SKIN_ASSET__\/([^\s)"']+)/g,
    (_full, relPath: string) => {
      const absPath = assetFiles[relPath];
      if (!absPath) return "";
      return convertFileSrc(absPath);
    },
  );
}

function applySkinCss(payload: ActiveSkinPayload) {
  const sheet = ensureSkinStyleSheet();
  if (!sheet) return;
  const resolved = resolveCssPlaceholders(payload.cssTemplate, payload.assetFiles);
  sheet.replaceSync(resolved);
}

export interface PendingSkinImport {
  zipPath: string;
  inspection: LocalSkinInspection;
}

interface SkinState {
  skins: SkinSummary[];
  activeSkinId: string;
  activeSchemeId: string;
  activeSchemeModes: string[];
  activeLayout: string;
  activeParams: Record<string, boolean | string | number>;
  warnings: string[];
  developerMode: boolean;
  pendingImport: PendingSkinImport | null;
  loading: boolean;
  error: string | null;

  initSkins: () => Promise<void>;
  refreshSkins: () => Promise<void>;
  refreshActiveSkinCss: () => Promise<void>;
  setActiveSkin: (
    skinId: string,
    schemeId?: string,
    params?: Record<string, boolean | string | number>,
  ) => Promise<void>;
  setSkinParam: (key: string, value: boolean | string | number) => Promise<void>;
  inspectLocalSkin: () => Promise<void>;
  confirmImportPendingSkin: () => Promise<void>;
  cancelPendingImport: () => void;
  removeSkin: (skinId: string) => Promise<void>;
  openSkinsFolder: () => Promise<void>;
  setDeveloperMode: (enabled: boolean) => Promise<void>;
  clearError: () => void;
}

let unlistenSkinReload: UnlistenFn | null = null;
let initialized = false;

export const useSkinStore = create<SkinState>((set, get) => ({
  skins: [],
  activeSkinId: "clean",
  activeSchemeId: "default",
  activeSchemeModes: ["light", "dark"],
  activeLayout: "clean",
  activeParams: {},
  warnings: [],
  developerMode: false,
  pendingImport: null,
  loading: false,
  error: null,

  initSkins: async () => {
    if (!initialized) {
      initialized = true;
      try {
        unlistenSkinReload?.();
        unlistenSkinReload = await listen("skins:reloaded", () => {
          void get().refreshSkins();
          void get().refreshActiveSkinCss();
        });
      } catch {
        // Ignore if running outside Tauri webview
      }
    }
    await Promise.all([
      get().refreshSkins(),
      get().refreshActiveSkinCss(),
      invoke<boolean>("cmd_get_developer_mode")
        .then((developerMode) => set({ developerMode }))
        .catch(() => {}),
    ]);
  },

  refreshSkins: async () => {
    try {
      const skins = await invoke<SkinSummary[]>("cmd_list_skins");
      set({ skins });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  refreshActiveSkinCss: async () => {
    try {
      const payload = await invoke<ActiveSkinPayload>("cmd_get_active_skin");
      applySkinCss(payload);
      set({
        activeSkinId: payload.skinId,
        activeSchemeId: payload.schemeId,
        activeSchemeModes: payload.schemeModes,
        activeLayout: payload.baseLayout,
        activeParams: payload.params ?? {},
        warnings: payload.warnings ?? [],
      });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  setActiveSkin: async (skinId, schemeId, params) => {
    set({ loading: true, error: null });
    try {
      const payload = await invoke<ActiveSkinPayload>("cmd_set_active_skin", {
        skinId,
        schemeId: schemeId ?? null,
        params: params ?? null,
      });
      applySkinCss(payload);
      set({
        activeSkinId: payload.skinId,
        activeSchemeId: payload.schemeId,
        activeSchemeModes: payload.schemeModes,
        activeLayout: payload.baseLayout,
        activeParams: payload.params ?? {},
        warnings: payload.warnings ?? [],
        loading: false,
      });
    } catch (e) {
      set({ error: String(e), loading: false });
    }
  },

  setSkinParam: async (key, value) => {
    const nextParams = { ...get().activeParams, [key]: value };
    set({ activeParams: nextParams });
    await get().setActiveSkin(get().activeSkinId, get().activeSchemeId, nextParams);
  },

  inspectLocalSkin: async () => {
    set({ error: null });
    try {
      const selected = await open({
        multiple: false,
        title: "Import Tonedeaf Skin (.tdskin)",
        filters: [{ name: "Tonedeaf Skin", extensions: ["tdskin", "zip"] }],
      });
      if (!selected || typeof selected !== "string") return;
      const inspection = await invoke<LocalSkinInspection>(
        "cmd_inspect_local_skin",
        { zipPath: selected },
      );
      set({ pendingImport: { zipPath: selected, inspection } });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  confirmImportPendingSkin: async () => {
    const pending = get().pendingImport;
    if (!pending) return;
    set({ loading: true, error: null });
    try {
      const summary = await invoke<SkinSummary>("cmd_import_local_skin", {
        zipPath: pending.zipPath,
      });
      set({ pendingImport: null });
      await get().refreshSkins();
      await get().setActiveSkin(summary.id);
    } catch (e) {
      set({ error: String(e), loading: false, pendingImport: null });
    }
  },

  cancelPendingImport: () => {
    set({ pendingImport: null });
  },

  removeSkin: async (skinId) => {
    set({ loading: true, error: null });
    try {
      await invoke("cmd_remove_skin", { skinId });
      await get().refreshSkins();
      await get().refreshActiveSkinCss();
      set({ loading: false });
    } catch (e) {
      set({ error: String(e), loading: false });
    }
  },

  openSkinsFolder: async () => {
    try {
      await invoke("cmd_open_skins_folder");
    } catch (e) {
      set({ error: String(e) });
    }
  },

  setDeveloperMode: async (enabled) => {
    try {
      await invoke("cmd_set_developer_mode", { enabled });
      set({ developerMode: enabled });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  clearError: () => set({ error: null }),
}));
