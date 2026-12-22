import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Download,
  ExternalLink,
  FolderOpen,
  RefreshCw,
  Search,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { formatBytes } from "../core/format";
import { useMarketplaceStore } from "../core/marketplaceStore";
import { usePluginStore } from "../core/pluginStore";
import { useSkinStore } from "../core/skinStore";

type MarketplaceTab = "skins" | "plugins" | "installed";

function formatLastUpdated(unixSecs: number | null): string {
  if (!unixSecs) return "Not synced yet";
  const d = new Date(unixSecs * 1000);
  if (Number.isNaN(d.getTime())) return "Unknown";
  return d.toLocaleString();
}

export function MarketplacePanel() {
  const {
    items,
    lastUpdatedUnix,
    fromCache,
    staleWarning,
    indexUrl,
    loading,
    installingId,
    resolvingRepo,
    confirmingRepo,
    pendingRepoInstall,
    error,
    fetchCatalog,
    installSkin,
    removeInstalledSkin,
    installPlugin,
    removeInstalledPlugin,
    resolveGithubRepo,
    confirmGithubRepoInstall,
    cancelGithubRepoInstall,
    setIndexUrl,
    clearError,
  } = useMarketplaceStore();

  const skins = useSkinStore((s) => s.skins);
  const activeSkinId = useSkinStore((s) => s.activeSkinId);
  const skinError = useSkinStore((s) => s.error);
  const clearSkinError = useSkinStore((s) => s.clearError);
  const setActiveSkin = useSkinStore((s) => s.setActiveSkin);
  const inspectLocalSkin = useSkinStore((s) => s.inspectLocalSkin);

  const plugins = usePluginStore((s) => s.plugins);
  const pluginLoading = usePluginStore((s) => s.loading);
  const pluginError = usePluginStore((s) => s.error);
  const clearPluginError = usePluginStore((s) => s.clearError);
  const pendingPluginImport = usePluginStore((s) => s.pendingPluginImport);
  const inspectLocalPlugin = usePluginStore((s) => s.inspectLocalPlugin);
  const confirmImportPendingPlugin = usePluginStore((s) => s.confirmImportPendingPlugin);
  const cancelPendingPluginImport = usePluginStore((s) => s.cancelPendingPluginImport);

  const [tab, setTab] = useState<MarketplaceTab>("skins");
  const [query, setQuery] = useState("");
  const [repoInput, setRepoInput] = useState("");
  const [showRepoSecurityDetails, setShowRepoSecurityDetails] = useState(false);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [customUrlDraft, setCustomUrlDraft] = useState("");

  useEffect(() => {
    void fetchCatalog(false);
  }, [fetchCatalog]);

  useEffect(() => {
    useMarketplaceStore.getState().syncInstalledBadges(skins, plugins);
  }, [skins, plugins]);

  useEffect(() => {
    setCustomUrlDraft(indexUrl);
  }, [indexUrl]);

  const normalizedQuery = query.trim().toLowerCase();

  const skinCatalogItems = useMemo(() => {
    return items.filter((item) => {
      if (item.entry.type !== "skin") return false;
      if (!normalizedQuery) return true;
      return (
        item.entry.name.toLowerCase().includes(normalizedQuery) ||
        item.entry.author.toLowerCase().includes(normalizedQuery) ||
        item.entry.description.toLowerCase().includes(normalizedQuery) ||
        item.entry.tags.some((t) => t.toLowerCase().includes(normalizedQuery))
      );
    });
  }, [items, normalizedQuery]);

  const pluginCatalogItems = useMemo(() => {
    return items.filter((item) => {
      if (item.entry.type !== "plugin") return false;
      if (!normalizedQuery) return true;
      return (
        item.entry.name.toLowerCase().includes(normalizedQuery) ||
        item.entry.author.toLowerCase().includes(normalizedQuery) ||
        item.entry.description.toLowerCase().includes(normalizedQuery)
      );
    });
  }, [items, normalizedQuery]);

  const customInstalledSkins = useMemo(
    () => skins.filter((s) => !s.builtin),
    [skins],
  );

  const installedExternalPlugins = useMemo(
    () => plugins.filter((p) => !p.builtin),
    [plugins],
  );

  const catalogById = useMemo(
    () => new Map(items.map((item) => [item.entry.id, item])),
    [items],
  );

  return (
    <>
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h3 className="text-xl font-bold tracking-tight">Marketplace</h3>
          <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
            Browse free community skins and add-ons. Every catalog download is checked with
            SHA-256 before extraction.
          </p>
          <p className="mt-1 text-[11px]" style={{ color: "var(--text-secondary)" }}>
            Last updated: {formatLastUpdated(lastUpdatedUnix)}
            {fromCache && lastUpdatedUnix ? " (cached)" : ""}
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void fetchCatalog(true)}
            disabled={loading}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-surface-hover)] disabled:cursor-not-allowed disabled:opacity-50"
            style={{
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          <button
            type="button"
            onClick={() => void inspectLocalSkin()}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
            style={{
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          >
            <FolderOpen className="h-3.5 w-3.5" />
            Install Skin File…
          </button>
          <button
            type="button"
            onClick={() => void inspectLocalPlugin()}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-surface-hover)]"
            style={{
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          >
            <FolderOpen className="h-3.5 w-3.5" />
            Install Plugin File…
          </button>
        </div>
      </div>

      {staleWarning && (
        <div
          className="flex items-start gap-2.5 rounded-xl border p-3 text-xs"
          style={{
            backgroundColor: "color-mix(in srgb, var(--status-warning) 12%, transparent)",
            borderColor: "color-mix(in srgb, var(--status-warning) 40%, transparent)",
            color: "var(--text-primary)",
          }}
        >
          <AlertTriangle
            className="mt-0.5 h-4 w-4 shrink-0"
            style={{ color: "var(--status-warning)" }}
          />
          <div>
            <p className="font-semibold">Showing cached catalog</p>
            <p className="mt-0.5" style={{ color: "var(--text-secondary)" }}>
              {staleWarning}
            </p>
          </div>
        </div>
      )}

      {(error || skinError || pluginError) && (
        <div
          className="flex items-start justify-between gap-2.5 rounded-xl border p-3 text-xs"
          style={{
            backgroundColor: "color-mix(in srgb, var(--status-error) 10%, transparent)",
            borderColor: "color-mix(in srgb, var(--status-error) 40%, transparent)",
            color: "var(--text-primary)",
          }}
        >
          <div className="flex items-start gap-2">
            <AlertTriangle
              className="mt-0.5 h-4 w-4 shrink-0"
              style={{ color: "var(--status-error)" }}
            />
            <span>{error || skinError || pluginError}</span>
          </div>
          <button
            type="button"
            onClick={() => {
              clearError();
              clearSkinError();
              clearPluginError();
            }}
            aria-label="Dismiss error"
            className="cursor-pointer rounded p-0.5 hover:bg-[var(--bg-surface-hover)]"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Sub-tabs & search */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div
          className="inline-flex rounded-lg border p-1"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          {(
            [
              { id: "skins", label: "Skins" },
              { id: "plugins", label: "Plugins" },
              {
                id: "installed",
                label: `Installed (${customInstalledSkins.length + installedExternalPlugins.length})`,
              },
            ] as { id: MarketplaceTab; label: string }[]
          ).map((t) => {
            const active = tab === t.id;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => setTab(t.id)}
                className="cursor-pointer rounded-md px-3 py-1.5 text-xs font-medium transition-colors"
                style={{
                  backgroundColor: active ? "var(--accent)" : "transparent",
                  color: active ? "var(--accent-foreground)" : "var(--text-secondary)",
                }}
              >
                {t.label}
              </button>
            );
          })}
        </div>

        {tab !== "installed" && (
          <div className="relative w-full max-w-xs">
            <Search
              className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2"
              style={{ color: "var(--text-secondary)" }}
            />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={`Search ${tab}...`}
              className="w-full rounded-lg border py-1.5 pl-8 pr-3 text-xs outline-none focus-visible:border-[var(--accent)]"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            />
          </div>
        )}
      </div>

      {/* Skins tab */}
      {tab === "skins" && (
        <section className="space-y-3">
          {loading && items.length === 0 ? (
            <div
              className="rounded-xl border p-6 text-center text-xs"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              Loading Marketplace catalog...
            </div>
          ) : skinCatalogItems.length === 0 ? (
            <div
              className="rounded-xl border p-6 text-center text-xs"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              {normalizedQuery
                ? "No skins match your search."
                : "No skins available yet. You can install a skin from a GitHub release below or import a local .tdskin file."}
            </div>
          ) : (
            <div className="grid gap-3 md:grid-cols-2">
              {skinCatalogItems.map((item) => {
                const { entry } = item;
                const isActive = activeSkinId === entry.id;
                const isInstalling = installingId === entry.id;
                return (
                  <div
                    key={entry.id}
                    className="flex flex-col justify-between gap-3 rounded-xl border p-4"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <div className="space-y-1.5">
                      <div className="flex items-start justify-between gap-2">
                        <div>
                          <div className="flex flex-wrap items-center gap-1.5">
                            <span className="text-sm font-semibold">{entry.name}</span>
                            <span
                              className="rounded px-1.5 py-0.5 text-[10px] font-medium uppercase"
                              style={{
                                backgroundColor: "var(--bg-surface-hover)",
                                color: "var(--text-secondary)",
                              }}
                            >
                              {entry.base_layout ?? "clean"}
                            </span>
                            <span
                              className="inline-flex items-center gap-0.5 rounded px-1.5 py-0.5 text-[10px] font-medium"
                              style={{
                                backgroundColor:
                                  "color-mix(in srgb, var(--accent) 16%, transparent)",
                                color: "var(--accent)",
                              }}
                              title="SHA-256 verified before extraction"
                            >
                              <ShieldCheck className="h-3 w-3" />
                              Verified
                            </span>
                          </div>
                          <p
                            className="mt-0.5 text-[11px]"
                            style={{ color: "var(--text-secondary)" }}
                          >
                            by {entry.author} · v{entry.version} · {formatBytes(entry.size)}
                          </p>
                        </div>
                      </div>
                      <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                        {entry.description}
                      </p>
                      {!item.compatible && item.incompatibility_reason && (
                        <p
                          className="text-[11px]"
                          style={{ color: "var(--status-warning)" }}
                        >
                          {item.incompatibility_reason}
                        </p>
                      )}
                    </div>

                    <div className="flex flex-wrap items-center justify-end gap-2">
                      {item.installed ? (
                        <>
                          {item.update_available && item.compatible && (
                            <button
                              type="button"
                              disabled={isInstalling}
                              onClick={() => void installSkin(entry)}
                              className="inline-flex cursor-pointer items-center gap-1 rounded-lg px-3 py-1.5 text-xs font-medium disabled:opacity-50"
                              style={{
                                backgroundColor: "var(--accent)",
                                color: "var(--accent-foreground)",
                              }}
                            >
                              <Download className="h-3.5 w-3.5" />
                              {isInstalling ? "Updating..." : "Update"}
                            </button>
                          )}
                          <button
                            type="button"
                            disabled={isActive}
                            onClick={() => void setActiveSkin(entry.id)}
                            className="inline-flex cursor-pointer items-center gap-1 rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:cursor-default disabled:opacity-60"
                            style={{
                              borderColor: "var(--border-subtle)",
                              color: "var(--text-primary)",
                            }}
                          >
                            {isActive ? (
                              <>
                                <CheckCircle2 className="h-3.5 w-3.5" />
                                Active
                              </>
                            ) : (
                              "Apply"
                            )}
                          </button>
                          <button
                            type="button"
                            onClick={() => void removeInstalledSkin(entry.id)}
                            aria-label={`Remove ${entry.name}`}
                            className="inline-flex cursor-pointer items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                            style={{
                              borderColor: "var(--border-subtle)",
                              color: "var(--status-error)",
                            }}
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          disabled={!item.compatible || isInstalling}
                          onClick={() => void installSkin(entry)}
                          className="inline-flex cursor-pointer items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium disabled:cursor-not-allowed disabled:opacity-50"
                          style={{
                            backgroundColor: "var(--accent)",
                            color: "var(--accent-foreground)",
                          }}
                        >
                          <Download className="h-3.5 w-3.5" />
                          {isInstalling ? "Verifying & Installing..." : "Install"}
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </section>
      )}

      {/* Plugins tab */}
      {tab === "plugins" && (
        <section className="space-y-3">
          {loading && items.length === 0 ? (
            <div
              className="rounded-xl border p-6 text-center text-xs"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              Loading Marketplace catalog...
            </div>
          ) : pluginCatalogItems.length === 0 ? (
            <div
              className="rounded-xl border p-6 text-center text-xs"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              {normalizedQuery
                ? "No plugins match your search."
                : "No installable plugins available in the catalog yet. You can also import a local .tdplugin file above."}
            </div>
          ) : (
            <div className="grid gap-3 md:grid-cols-2">
              {pluginCatalogItems.map((item) => {
                const { entry } = item;
                const isInstalling = installingId === entry.id;
                return (
                  <div
                    key={entry.id}
                    className="flex flex-col justify-between gap-3 rounded-xl border p-4"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <div className="space-y-1.5">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="text-sm font-semibold">{entry.name}</span>
                        {entry.module && (
                          <span
                            className="rounded px-1.5 py-0.5 text-[10px] font-medium uppercase"
                            style={{
                              backgroundColor: "var(--bg-surface-hover)",
                              color: "var(--text-secondary)",
                            }}
                          >
                            {entry.module}
                          </span>
                        )}
                        <span
                          className="inline-flex items-center gap-0.5 rounded px-1.5 py-0.5 text-[10px] font-medium"
                          style={{
                            backgroundColor:
                              "color-mix(in srgb, var(--accent) 16%, transparent)",
                            color: "var(--accent)",
                          }}
                          title="SHA-256 verified before extraction"
                        >
                          <ShieldCheck className="h-3 w-3" />
                          Verified
                        </span>
                      </div>
                      <p
                        className="text-[11px]"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        by {entry.author} · v{entry.version} · {formatBytes(entry.size)}
                      </p>
                      <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                        {entry.description}
                      </p>
                      {!item.compatible && item.incompatibility_reason && (
                        <p
                          className="text-[11px]"
                          style={{ color: "var(--status-warning)" }}
                        >
                          {item.incompatibility_reason}
                        </p>
                      )}
                    </div>

                    <div className="flex flex-wrap items-center justify-end gap-2">
                      {item.installed ? (
                        <>
                          {item.update_available && item.compatible && (
                            <button
                              type="button"
                              disabled={isInstalling || pluginLoading}
                              onClick={() => void installPlugin(entry)}
                              className="inline-flex cursor-pointer items-center gap-1 rounded-lg px-3 py-1.5 text-xs font-medium disabled:opacity-50"
                              style={{
                                backgroundColor: "var(--accent)",
                                color: "var(--accent-foreground)",
                              }}
                            >
                              <Download className="h-3.5 w-3.5" />
                              {isInstalling ? "Updating..." : "Update"}
                            </button>
                          )}
                          <span
                            className="inline-flex items-center gap-1 rounded-lg border px-3 py-1.5 text-xs font-medium opacity-75"
                            style={{
                              borderColor: "var(--border-subtle)",
                              color: "var(--text-primary)",
                            }}
                          >
                            <CheckCircle2 className="h-3.5 w-3.5" />
                            Installed
                          </span>
                          <button
                            type="button"
                            disabled={pluginLoading}
                            onClick={() => void removeInstalledPlugin(entry.id)}
                            aria-label={`Uninstall ${entry.name}`}
                            className="inline-flex cursor-pointer items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:opacity-50"
                            style={{
                              borderColor: "var(--border-subtle)",
                              color: "var(--status-error)",
                            }}
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          disabled={!item.compatible || isInstalling || pluginLoading}
                          onClick={() => void installPlugin(entry)}
                          className="inline-flex cursor-pointer items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium disabled:cursor-not-allowed disabled:opacity-50"
                          style={{
                            backgroundColor: "var(--accent)",
                            color: "var(--accent-foreground)",
                          }}
                        >
                          <Download className="h-3.5 w-3.5" />
                          {isInstalling ? "Verifying & Installing..." : "Install"}
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </section>
      )}

      {/* Installed tab */}
      {tab === "installed" && (
        <section className="space-y-4">
          <div className="space-y-2">
            <h4 className="text-sm font-semibold">Custom Skins</h4>
            {customInstalledSkins.length === 0 ? (
              <div
                className="rounded-xl border p-5 text-xs"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-secondary)",
                }}
              >
                No custom skins installed yet. Browse the Skins tab, paste a GitHub repository
                URL below, or import a local .tdskin file.
              </div>
            ) : (
              customInstalledSkins.map((skin) => {
                const catalogMatch = catalogById.get(skin.id);
                const isActive = activeSkinId === skin.id;
                const isUpdating = installingId === skin.id;
                return (
                  <div
                    key={skin.id}
                    className="flex flex-wrap items-center justify-between gap-3 rounded-xl border p-4"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-sm font-semibold">{skin.name}</span>
                        <span
                          className="rounded px-1.5 py-0.5 text-[10px] font-medium uppercase"
                          style={{
                            backgroundColor: "var(--bg-surface-hover)",
                            color: "var(--text-secondary)",
                          }}
                        >
                          {skin.base_layout}
                        </span>
                      </div>
                      <p
                        className="mt-0.5 text-xs"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        v{skin.version} by {skin.author}
                      </p>
                    </div>
                    <div className="flex items-center gap-2">
                      {catalogMatch?.update_available && catalogMatch.compatible && (
                        <button
                          type="button"
                          disabled={isUpdating}
                          onClick={() => void installSkin(catalogMatch.entry)}
                          className="cursor-pointer rounded-lg px-3 py-1.5 text-xs font-medium disabled:opacity-50"
                          style={{
                            backgroundColor: "var(--accent)",
                            color: "var(--accent-foreground)",
                          }}
                        >
                          {isUpdating
                            ? "Updating..."
                            : `Update to v${catalogMatch.entry.version}`}
                        </button>
                      )}
                      <button
                        type="button"
                        disabled={isActive}
                        onClick={() => void setActiveSkin(skin.id)}
                        className="cursor-pointer rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:cursor-default disabled:opacity-60"
                        style={{
                          borderColor: "var(--border-subtle)",
                          color: "var(--text-primary)",
                        }}
                      >
                        {isActive ? "Active" : "Apply"}
                      </button>
                      <button
                        type="button"
                        onClick={() => void removeInstalledSkin(skin.id)}
                        className="cursor-pointer rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                        style={{
                          borderColor: "var(--border-subtle)",
                          color: "var(--status-error)",
                        }}
                      >
                        Uninstall
                      </button>
                    </div>
                  </div>
                );
              })
            )}
          </div>

          <div className="space-y-2">
            <h4 className="text-sm font-semibold">Installed Plugins</h4>
            {installedExternalPlugins.length === 0 ? (
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                No optional plugins installed yet. Browse the Plugins tab or import a local
                .tdplugin file.
              </p>
            ) : (
              installedExternalPlugins.map((p) => {
                const catalogMatch = catalogById.get(p.id);
                const isUpdating = installingId === p.id;
                return (
                  <div
                    key={p.id}
                    className="flex flex-wrap items-center justify-between gap-3 rounded-xl border p-4"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-sm font-semibold">{p.name}</span>
                        {p.module && (
                          <span
                            className="rounded px-1.5 py-0.5 text-[10px] font-medium uppercase"
                            style={{
                              backgroundColor: "var(--bg-surface-hover)",
                              color: "var(--text-secondary)",
                            }}
                          >
                            {p.module}
                          </span>
                        )}
                      </div>
                      <p
                        className="mt-0.5 text-xs"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        v{p.version} by {p.author}
                      </p>
                    </div>
                    <div className="flex items-center gap-2">
                      {catalogMatch?.update_available && catalogMatch.compatible && (
                        <button
                          type="button"
                          disabled={isUpdating || pluginLoading}
                          onClick={() => void installPlugin(catalogMatch.entry)}
                          className="cursor-pointer rounded-lg px-3 py-1.5 text-xs font-medium disabled:opacity-50"
                          style={{
                            backgroundColor: "var(--accent)",
                            color: "var(--accent-foreground)",
                          }}
                        >
                          {isUpdating
                            ? "Updating..."
                            : `Update to v${catalogMatch.entry.version}`}
                        </button>
                      )}
                      <button
                        type="button"
                        disabled={pluginLoading}
                        onClick={() => void removeInstalledPlugin(p.id)}
                        className="cursor-pointer rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:opacity-50"
                        style={{
                          borderColor: "var(--border-subtle)",
                          color: "var(--status-error)",
                        }}
                      >
                        Uninstall
                      </button>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </section>
      )}

      {/* Install from GitHub Repository */}
      <section
        className="space-y-3 rounded-xl border p-5"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div>
          <h4 className="flex items-center gap-1.5 text-sm font-semibold">
            <ExternalLink className="h-4 w-4" style={{ color: "var(--text-secondary)" }} />
            Install from GitHub Repository
          </h4>
          <p className="mt-0.5 text-xs" style={{ color: "var(--text-secondary)" }}>
            Paste a public GitHub skin repository URL to fetch its latest release .tdskin
            package. You will review it before installing.
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <input
            type="url"
            value={repoInput}
            onChange={(e) => setRepoInput(e.target.value)}
            placeholder="https://github.com/owner/skin-repo"
            className="min-w-[240px] flex-1 rounded-lg border px-3 py-1.5 text-xs outline-none focus-visible:border-[var(--accent)]"
            style={{
              backgroundColor: "var(--bg-canvas)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          />
          <button
            type="button"
            disabled={resolvingRepo || !repoInput.trim()}
            onClick={() => void resolveGithubRepo(repoInput)}
            className="cursor-pointer rounded-lg px-3.5 py-1.5 text-xs font-medium disabled:cursor-not-allowed disabled:opacity-50"
            style={{
              backgroundColor: "var(--accent)",
              color: "var(--accent-foreground)",
            }}
          >
            {resolvingRepo ? "Checking..." : "Check Release"}
          </button>
        </div>
      </section>

      {/* Collapsed Advanced Section */}
      <section
        className="rounded-xl border"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <button
          type="button"
          onClick={() => setShowAdvanced((v) => !v)}
          className="flex w-full cursor-pointer items-center justify-between px-5 py-3.5 text-left text-xs font-semibold"
          style={{ color: "var(--text-primary)" }}
        >
          <span>Advanced</span>
          {showAdvanced ? (
            <ChevronDown className="h-4 w-4" style={{ color: "var(--text-secondary)" }} />
          ) : (
            <ChevronRight className="h-4 w-4" style={{ color: "var(--text-secondary)" }} />
          )}
        </button>
        {showAdvanced && (
          <div
            className="space-y-3 border-t px-5 py-4"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <div>
              <label
                htmlFor="marketplace-index-url"
                className="text-xs font-medium"
                style={{ color: "var(--text-primary)" }}
              >
                Registry Catalog URL
              </label>
              <p className="mt-0.5 text-[11px]" style={{ color: "var(--text-secondary)" }}>
                Leave blank and save to reset to the official tonedeaf Marketplace catalog.
              </p>
            </div>
            <div className="flex flex-wrap gap-2">
              <input
                id="marketplace-index-url"
                type="url"
                value={customUrlDraft}
                onChange={(e) => setCustomUrlDraft(e.target.value)}
                placeholder="https://raw.githubusercontent.com/somewherefm/tonedeaf-marketplace/main/index.json"
                className="min-w-[240px] flex-1 rounded-lg border px-3 py-1.5 text-xs outline-none focus-visible:border-[var(--accent)]"
                style={{
                  backgroundColor: "var(--bg-canvas)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
              <button
                type="button"
                onClick={() => void setIndexUrl(customUrlDraft)}
                className="cursor-pointer rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                style={{
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              >
                Save
              </button>
              <button
                type="button"
                onClick={() => {
                  setCustomUrlDraft("");
                  void setIndexUrl("");
                }}
                className="cursor-pointer rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                style={{
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-secondary)",
                }}
              >
                Reset to Default
              </button>
            </div>
          </div>
        )}
      </section>

      {/* First-Install Warning Modal for GitHub Repo Releases */}
      {pendingRepoInstall && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          style={{ backgroundColor: "rgba(0, 0, 0, 0.55)" }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="gh-skin-warning-title"
            className="w-full max-w-md space-y-4 rounded-xl border p-5 shadow-xl"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          >
            <div className="flex items-start gap-2.5">
              <AlertTriangle
                className="mt-0.5 h-5 w-5 shrink-0"
                style={{ color: "var(--status-warning)" }}
              />
              <div>
                <h4 id="gh-skin-warning-title" className="text-sm font-bold">
                  Install Unverified GitHub Skin?
                </h4>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  This package was downloaded directly from an external GitHub repository and
                  is not pinned in the Marketplace catalog. Only install skins from authors you
                  trust.
                </p>
              </div>
            </div>

            <div
              className="space-y-1.5 rounded-lg border p-3 text-xs"
              style={{
                backgroundColor: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <div className="font-semibold">
                {pendingRepoInstall.inspection.name} (v{pendingRepoInstall.inspection.version})
              </div>
              <div style={{ color: "var(--text-secondary)" }}>
                Author: {pendingRepoInstall.inspection.author}
              </div>
              {pendingRepoInstall.inspection.description && (
                <div style={{ color: "var(--text-secondary)" }}>
                  {pendingRepoInstall.inspection.description}
                </div>
              )}
              <div style={{ color: "var(--text-secondary)" }}>
                Size: {formatBytes(pendingRepoInstall.size)}
              </div>
            </div>

            <div
              className="rounded-lg border"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <button
                type="button"
                onClick={() => setShowRepoSecurityDetails((v) => !v)}
                className="flex w-full cursor-pointer items-center justify-between px-3 py-2 text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                <span>Security details</span>
                {showRepoSecurityDetails ? (
                  <ChevronDown className="h-3.5 w-3.5" />
                ) : (
                  <ChevronRight className="h-3.5 w-3.5" />
                )}
              </button>
              {showRepoSecurityDetails && (
                <div
                  className="space-y-1 border-t px-3 py-2 font-mono text-[11px] break-all"
                  style={{
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-secondary)",
                  }}
                >
                  <div>Repo: {pendingRepoInstall.repo_full_name}</div>
                  <div>Release: {pendingRepoInstall.release_tag}</div>
                  <div>Asset: {pendingRepoInstall.asset_name}</div>
                  <div>Layout: {pendingRepoInstall.inspection.base_layout}</div>
                  <div>Assets: {pendingRepoInstall.inspection.asset_count}</div>
                  <div>SHA-256: {pendingRepoInstall.sha256}</div>
                </div>
              )}
            </div>

            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => void cancelGithubRepoInstall()}
                disabled={confirmingRepo}
                className="cursor-pointer rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:opacity-50"
                style={{
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => void confirmGithubRepoInstall()}
                disabled={confirmingRepo}
                className="cursor-pointer rounded-lg px-3.5 py-1.5 text-xs font-medium disabled:opacity-50"
                style={{
                  backgroundColor: "var(--accent)",
                  color: "var(--accent-foreground)",
                }}
              >
                {confirmingRepo ? "Installing..." : "Install Skin"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* First-Install Warning Modal for Local .tdplugin Files */}
      {pendingPluginImport && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          style={{ backgroundColor: "rgba(0, 0, 0, 0.55)" }}
          onClick={() => {
            if (!pluginLoading) cancelPendingPluginImport();
          }}
          onKeyDown={(e) => {
            if (e.key === "Escape" && !pluginLoading) cancelPendingPluginImport();
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="local-plugin-warning-title"
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-md space-y-4 rounded-xl border p-5 shadow-xl"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          >
            <div className="flex items-start gap-2.5">
              <AlertTriangle
                className="mt-0.5 h-5 w-5 shrink-0"
                style={{ color: "var(--status-warning)" }}
              />
              <div>
                <h4 id="local-plugin-warning-title" className="text-sm font-bold">
                  Install Local Plugin File?
                </h4>
                <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                  Local .tdplugin packages are not checked against the Marketplace catalog.
                  Only install plugins from sources you trust.
                </p>
              </div>
            </div>

            <div
              className="space-y-1.5 rounded-lg border p-3 text-xs"
              style={{
                backgroundColor: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <div className="font-semibold">
                {pendingPluginImport.inspection.name} (v{pendingPluginImport.inspection.version})
              </div>
              <div style={{ color: "var(--text-secondary)" }}>
                Author: {pendingPluginImport.inspection.author}
              </div>
              <div style={{ color: "var(--text-secondary)" }}>
                Module: {pendingPluginImport.inspection.module}
              </div>
              <div style={{ color: "var(--text-secondary)" }}>
                {pendingPluginImport.inspection.description}
              </div>
              <div
                className="pt-1 font-mono text-[10px] break-all"
                style={{ color: "var(--text-secondary)" }}
              >
                SHA-256: {pendingPluginImport.inspection.sha256}
              </div>
            </div>

            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={cancelPendingPluginImport}
                disabled={pluginLoading}
                className="cursor-pointer rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:opacity-50"
                style={{
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => void confirmImportPendingPlugin()}
                disabled={pluginLoading}
                className="cursor-pointer rounded-lg px-3.5 py-1.5 text-xs font-medium disabled:opacity-50"
                style={{
                  backgroundColor: "var(--accent)",
                  color: "var(--accent-foreground)",
                }}
              >
                {pluginLoading ? "Installing..." : "Install Plugin"}
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
