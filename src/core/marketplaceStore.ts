import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import { usePluginStore } from "./pluginStore";
import { useSkinStore } from "./skinStore";
import type {
  GithubRepoResolution,
  MarketplaceCatalogItem,
  MarketplaceCatalogResponse,
  MarketplaceEntry,
  PluginDescriptor,
  SkinSummary,
} from "./types";

interface MarketplaceState {
  items: MarketplaceCatalogItem[];
  lastUpdatedUnix: number | null;
  fromCache: boolean;
  staleWarning: string | null;
  indexUrl: string;
  loading: boolean;
  hasFetched: boolean;
  installingId: string | null;
  resolvingRepo: boolean;
  confirmingRepo: boolean;
  pendingRepoInstall: GithubRepoResolution | null;
  error: string | null;

  fetchCatalog: (forceRefresh?: boolean) => Promise<void>;
  installSkin: (entry: MarketplaceEntry) => Promise<SkinSummary | null>;
  removeInstalledSkin: (skinId: string) => Promise<void>;
  installPlugin: (entry: MarketplaceEntry) => Promise<PluginDescriptor[] | null>;
  removeInstalledPlugin: (pluginId: string) => Promise<void>;
  resolveGithubRepo: (repoUrl: string) => Promise<void>;
  confirmGithubRepoInstall: () => Promise<void>;
  cancelGithubRepoInstall: () => Promise<void>;
  setIndexUrl: (url: string) => Promise<void>;
  syncInstalledBadges: (skins: SkinSummary[], plugins?: PluginDescriptor[]) => void;
  clearError: () => void;
}

function updateItemsWithInstalled(
  items: MarketplaceCatalogItem[],
  skins: SkinSummary[],
  plugins: PluginDescriptor[],
): MarketplaceCatalogItem[] {
  const skinVersionMap = new Map(skins.map((s) => [s.id, s.version]));
  const pluginVersionMap = new Map(plugins.map((p) => [p.id, p.version]));
  return items.map((item) => {
    if (item.entry.type === "skin") {
      const installedVer = skinVersionMap.get(item.entry.id) ?? null;
      return {
        ...item,
        installed: installedVer !== null,
        installed_version: installedVer,
        update_available:
          installedVer !== null && installedVer.trim() !== item.entry.version.trim(),
      };
    }
    if (item.entry.type === "plugin") {
      const installedVer = pluginVersionMap.get(item.entry.id) ?? null;
      return {
        ...item,
        installed: installedVer !== null,
        installed_version: installedVer,
        update_available:
          installedVer !== null && installedVer.trim() !== item.entry.version.trim(),
      };
    }
    return item;
  });
}

export const useMarketplaceStore = create<MarketplaceState>((set, get) => ({
  items: [],
  lastUpdatedUnix: null,
  fromCache: false,
  staleWarning: null,
  indexUrl: "",
  loading: false,
  hasFetched: false,
  installingId: null,
  resolvingRepo: false,
  confirmingRepo: false,
  pendingRepoInstall: null,
  error: null,

  fetchCatalog: async (forceRefresh = false) => {
    set({ loading: true, error: null });
    try {
      const resp = await invoke<MarketplaceCatalogResponse>(
        "cmd_marketplace_fetch_catalog",
        { forceRefresh },
      );
      set({
        items: resp.items,
        lastUpdatedUnix: resp.last_updated_unix ?? null,
        fromCache: resp.from_cache,
        staleWarning: resp.stale_warning ?? null,
        indexUrl: resp.index_url,
        loading: false,
        hasFetched: true,
      });
    } catch (e) {
      set({
        error: String(e),
        loading: false,
        hasFetched: true,
      });
    }
  },

  installSkin: async (entry) => {
    set({ installingId: entry.id, error: null });
    try {
      const summary = await invoke<SkinSummary>("cmd_marketplace_install_skin", {
        entry,
      });
      await useSkinStore.getState().refreshSkins();
      if (entry.id === useSkinStore.getState().activeSkinId) {
        await useSkinStore.getState().refreshActiveSkinCss();
      }
      get().syncInstalledBadges(useSkinStore.getState().skins);
      set({ installingId: null });
      return summary;
    } catch (e) {
      set({ error: String(e), installingId: null });
      return null;
    }
  },

  removeInstalledSkin: async (skinId) => {
    await useSkinStore.getState().removeSkin(skinId);
    get().syncInstalledBadges(
      useSkinStore.getState().skins,
      usePluginStore.getState().plugins,
    );
  },

  installPlugin: async (entry) => {
    set({ installingId: entry.id, error: null });
    try {
      const plugins = await invoke<PluginDescriptor[]>(
        "cmd_marketplace_install_plugin",
        { entry },
      );
      await usePluginStore.getState().refreshPlugins();
      await usePluginStore.getState().refreshNetwork();
      get().syncInstalledBadges(useSkinStore.getState().skins, plugins);
      set({ installingId: null });
      return plugins;
    } catch (e) {
      set({ error: String(e), installingId: null });
      return null;
    }
  },

  removeInstalledPlugin: async (pluginId) => {
    await usePluginStore.getState().removePlugin(pluginId);
    get().syncInstalledBadges(
      useSkinStore.getState().skins,
      usePluginStore.getState().plugins,
    );
  },

  resolveGithubRepo: async (repoUrl) => {
    const trimmed = repoUrl.trim();
    if (!trimmed) {
      set({ error: "Enter a GitHub repository URL first." });
      return;
    }
    set({ resolvingRepo: true, error: null });
    try {
      const resolved = await invoke<GithubRepoResolution>(
        "cmd_marketplace_resolve_github_repo",
        { repoUrl: trimmed },
      );
      set({ pendingRepoInstall: resolved, resolvingRepo: false });
    } catch (e) {
      set({ error: String(e), resolvingRepo: false });
    }
  },

  confirmGithubRepoInstall: async () => {
    const pending = get().pendingRepoInstall;
    if (!pending) return;
    set({ confirmingRepo: true, error: null });
    try {
      const summary = await invoke<SkinSummary>(
        "cmd_marketplace_confirm_staged_skin",
        { stagedPath: pending.staged_path },
      );
      set({ pendingRepoInstall: null, confirmingRepo: false });
      await useSkinStore.getState().refreshSkins();
      get().syncInstalledBadges(useSkinStore.getState().skins);
      await useSkinStore.getState().setActiveSkin(summary.id);
    } catch (e) {
      void invoke("cmd_marketplace_discard_staged_skin", {
        stagedPath: pending.staged_path,
      }).catch(() => {});
      set({ error: String(e), confirmingRepo: false, pendingRepoInstall: null });
    }
  },

  cancelGithubRepoInstall: async () => {
    const pending = get().pendingRepoInstall;
    set({ pendingRepoInstall: null, confirmingRepo: false });
    if (pending) {
      try {
        await invoke("cmd_marketplace_discard_staged_skin", {
          stagedPath: pending.staged_path,
        });
      } catch {
        // Best-effort cleanup of staged archive
      }
    }
  },

  setIndexUrl: async (url) => {
    set({ error: null });
    try {
      const savedUrl = await invoke<string>("cmd_marketplace_set_index_url", {
        url,
      });
      set({ indexUrl: savedUrl });
      await get().fetchCatalog(true);
    } catch (e) {
      set({ error: String(e) });
    }
  },

  syncInstalledBadges: (skins, plugins) => {
    const resolvedPlugins = plugins ?? usePluginStore.getState().plugins;
    set((s) => ({
      items: updateItemsWithInstalled(s.items, skins, resolvedPlugins),
    }));
  },

  clearError: () => set({ error: null }),
}));
