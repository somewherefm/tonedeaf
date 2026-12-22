import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { create } from "zustand";
import type {
  LocalPluginInspection,
  NetworkLogEntry,
  NetworkSettingsSnapshot,
  PluginDescriptor,
  SidebarItemContribution,
} from "./types";

export interface PendingPluginImport {
  zipPath: string;
  inspection: LocalPluginInspection;
}

interface PluginState {
  plugins: PluginDescriptor[];
  networkSettings: NetworkSettingsSnapshot;
  networkLog: NetworkLogEntry[];
  pendingPluginImport: PendingPluginImport | null;
  loading: boolean;
  error: string | null;

  initPlugins: () => Promise<void>;
  refreshPlugins: () => Promise<void>;
  setPluginEnabled: (pluginId: string, enabled: boolean) => Promise<void>;
  inspectLocalPlugin: () => Promise<void>;
  confirmImportPendingPlugin: () => Promise<void>;
  cancelPendingPluginImport: () => void;
  removePlugin: (pluginId: string) => Promise<void>;
  refreshNetwork: () => Promise<void>;
  setOfflineMode: (enabled: boolean) => Promise<void>;
  setPluginAllowlist: (pluginId: string, hosts: string[]) => Promise<void>;
  refreshNetworkLog: () => Promise<void>;
  clearNetworkLog: () => Promise<void>;
  clearError: () => void;
}

export function getEnabledSidebarItems(
  plugins: PluginDescriptor[],
): SidebarItemContribution[] {
  const items: SidebarItemContribution[] = [];
  for (const p of plugins) {
    if (p.enabled) {
      items.push(...p.contributions.sidebar_items);
    }
  }
  return items;
}

export function isPluginEnabledInList(
  plugins: PluginDescriptor[],
  pluginId: string,
): boolean {
  return plugins.some((p) => p.id === pluginId && p.enabled);
}

export const usePluginStore = create<PluginState>((set, get) => ({
  plugins: [],
  networkSettings: {
    offline_mode: false,
    plugin_allowlists: {},
  },
  networkLog: [],
  pendingPluginImport: null,
  loading: false,
  error: null,

  initPlugins: async () => {
    await Promise.all([
      get().refreshPlugins(),
      get().refreshNetwork(),
      get().refreshNetworkLog(),
    ]);
  },

  refreshPlugins: async () => {
    try {
      const plugins = await invoke<PluginDescriptor[]>("cmd_list_plugins");
      set({ plugins });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  setPluginEnabled: async (pluginId, enabled) => {
    set({ loading: true, error: null });
    try {
      const plugins = await invoke<PluginDescriptor[]>("cmd_set_plugin_enabled", {
        pluginId,
        enabled,
      });
      set({ plugins, loading: false });
    } catch (e) {
      set({ error: String(e), loading: false });
    }
  },

  inspectLocalPlugin: async () => {
    set({ error: null });
    try {
      const selected = await open({
        multiple: false,
        title: "Import Tonedeaf Plugin (.tdplugin)",
        filters: [{ name: "Tonedeaf Plugin", extensions: ["tdplugin", "zip"] }],
      });
      if (!selected || typeof selected !== "string") return;
      const inspection = await invoke<LocalPluginInspection>(
        "cmd_inspect_local_plugin",
        { zipPath: selected },
      );
      set({ pendingPluginImport: { zipPath: selected, inspection } });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  confirmImportPendingPlugin: async () => {
    const pending = get().pendingPluginImport;
    if (!pending) return;
    set({ loading: true, error: null });
    try {
      const plugins = await invoke<PluginDescriptor[]>("cmd_import_local_plugin", {
        zipPath: pending.zipPath,
      });
      set({ plugins, pendingPluginImport: null, loading: false });
      await get().refreshNetwork();
    } catch (e) {
      set({ error: String(e), loading: false, pendingPluginImport: null });
    }
  },

  cancelPendingPluginImport: () => {
    set({ pendingPluginImport: null });
  },

  removePlugin: async (pluginId) => {
    set({ loading: true, error: null });
    try {
      const plugins = await invoke<PluginDescriptor[]>("cmd_remove_plugin", {
        pluginId,
      });
      set({ plugins, loading: false });
    } catch (e) {
      set({ error: String(e), loading: false });
    }
  },

  refreshNetwork: async () => {
    try {
      const networkSettings = await invoke<NetworkSettingsSnapshot>(
        "cmd_get_network_settings",
      );
      set({ networkSettings });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  setOfflineMode: async (enabled) => {
    set({ loading: true, error: null });
    try {
      const networkSettings = await invoke<NetworkSettingsSnapshot>(
        "cmd_set_offline_mode",
        { enabled },
      );
      set({ networkSettings, loading: false });
      await get().refreshNetworkLog();
    } catch (e) {
      set({ error: String(e), loading: false });
    }
  },

  setPluginAllowlist: async (pluginId, hosts) => {
    set({ loading: true, error: null });
    try {
      const networkSettings = await invoke<NetworkSettingsSnapshot>(
        "cmd_set_plugin_host_allowlist",
        { pluginId, hosts },
      );
      set({ networkSettings, loading: false });
    } catch (e) {
      set({ error: String(e), loading: false });
    }
  },

  refreshNetworkLog: async () => {
    try {
      const networkLog = await invoke<NetworkLogEntry[]>("cmd_get_network_log");
      set({ networkLog });
    } catch {
      // ignore outside Tauri
    }
  },

  clearNetworkLog: async () => {
    try {
      await invoke("cmd_clear_network_log");
      set({ networkLog: [] });
    } catch (e) {
      set({ error: String(e) });
    }
  },

  clearError: () => set({ error: null }),
}));
