import {
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  Cloud,
  Folder,
  FolderPlus,
  HardDrive,
  Loader2,
  LogOut,
  RefreshCw,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import { formatBytes } from "../core/format";
import { useGdriveStore } from "../core/gdriveStore";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { CustomSelect } from "./CustomControls";

const CACHE_LIMIT_OPTIONS = [
  { value: String(1 * 1024 * 1024 * 1024), label: "1 GB" },
  { value: String(2 * 1024 * 1024 * 1024), label: "2 GB" },
  { value: String(5 * 1024 * 1024 * 1024), label: "5 GB (Recommended)" },
  { value: String(10 * 1024 * 1024 * 1024), label: "10 GB" },
  { value: String(20 * 1024 * 1024 * 1024), label: "20 GB" },
  { value: "0", label: "Unlimited" },
];

export function GdriveSettingsCard() {
  const folders = useLibraryStore((s) => s.folders);
  const removeFolder = useLibraryStore((s) => s.removeFolder);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);

  const {
    status,
    connecting,
    syncing,
    savingCredentials,
    browserOpen,
    loadingFolders,
    breadcrumbs,
    folders: driveFolders,
    pinProgress,
    clearingCache,
    error,
    initGdrive,
    saveCredentials,
    connect,
    disconnect,
    syncNow,
    openFolderBrowser,
    closeFolderBrowser,
    navigateIntoFolder,
    navigateToCrumb,
    selectCurrentFolder,
    setCacheLimit,
    clearCache,
    clearError,
  } = useGdriveStore();

  const [clientIdDraft, setClientIdDraft] = useState("");
  const [clientSecretDraft, setClientSecretDraft] = useState("");
  const [showGuide, setShowGuide] = useState(false);
  const [showSetupDetails, setShowSetupDetails] = useState(false);
  const [removeFoldersOnDisconnect, setRemoveFoldersOnDisconnect] = useState(false);

  useEffect(() => {
    void initGdrive();
  }, [initGdrive]);

  useEffect(() => {
    if (status?.client_id !== undefined) {
      setClientIdDraft(status.client_id);
    }
  }, [status?.client_id]);

  const gdriveFolders = folders.filter((f) => f.source_kind === "gdrive");
  const cacheLimitBytes = status?.cache_limit_bytes ?? 5 * 1024 * 1024 * 1024;
  const cacheLimitLabel = cacheLimitBytes === 0 ? "Unlimited" : formatBytes(cacheLimitBytes);
  const setupForm = (
    <div className="space-y-3">
      <div
        className="rounded-lg border"
        style={{
          backgroundColor: "var(--bg-canvas)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <button
          type="button"
          onClick={() => setShowGuide((v) => !v)}
          className="flex w-full items-center justify-between px-3 py-2 text-left text-xs font-medium"
        >
          <span>How to create your free personal Google Cloud Client ID (3 min)</span>
          {showGuide ? (
            <ChevronDown className="h-3.5 w-3.5 opacity-70" />
          ) : (
            <ChevronRight className="h-3.5 w-3.5 opacity-70" />
          )}
        </button>
        {showGuide && (
          <ol
            className="list-decimal space-y-1.5 border-t px-7 py-2.5 text-[11px] leading-relaxed"
            style={{
              borderColor: "var(--border-subtle)",
              color: "var(--text-secondary)",
            }}
          >
            <li>Open Google Cloud Console and create a free project (e.g. tonedeaf-personal).</li>
            <li>Enable the <strong>Google Drive API</strong> under APIs &amp; Services.</li>
            <li>
              Configure the OAuth Consent Screen (add your Gmail as a Test User, or choose
              Internal if using Google Workspace).
            </li>
            <li>
              Create Credentials &rarr; OAuth client ID &rarr; Application type:{" "}
              <strong>Desktop app</strong>.
            </li>
            <li>Paste your Client ID (and Client Secret if provided) below and click Save.</li>
          </ol>
        )}
      </div>

      <div className="grid gap-2 sm:grid-cols-2">
        <div>
          <label
            className="mb-1 block text-[11px] font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Google Cloud Client ID
          </label>
          <input
            type="text"
            value={clientIdDraft}
            onChange={(e) => setClientIdDraft(e.target.value)}
            placeholder="123456789-abc....apps.googleusercontent.com"
            className="w-full rounded-lg border px-2.5 py-1.5 font-mono text-xs outline-none"
            style={{
              backgroundColor: "var(--bg-canvas)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          />
        </div>

        <div>
          <div className="mb-1 flex items-center justify-between">
            <label
              className="text-[11px] font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Client Secret (required by Google)
            </label>
            {status?.has_client_secret && (
              <span className="text-[10px]" style={{ color: "var(--accent)" }}>
                Saved in Windows Credential Manager
              </span>
            )}
          </div>
          <input
            type="password"
            value={clientSecretDraft}
            onChange={(e) => setClientSecretDraft(e.target.value)}
            placeholder={status?.has_client_secret ? "•••••••• (stored)" : "GOCSPX-..."}
            className="w-full rounded-lg border px-2.5 py-1.5 font-mono text-xs outline-none"
            style={{
              backgroundColor: "var(--bg-canvas)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          />
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 pt-1">
        <button
          type="button"
          disabled={savingCredentials}
          onClick={async () => {
            await saveCredentials(clientIdDraft, clientSecretDraft || undefined, false);
            setClientSecretDraft("");
          }}
          className="rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
          style={{
            backgroundColor: "var(--bg-canvas)",
            borderColor: "var(--border-subtle)",
          }}
        >
          {savingCredentials ? "Saving..." : "Save Credentials"}
        </button>

        {!status?.connected && (
          <button
            type="button"
            disabled={!status?.client_id_configured || connecting}
            onClick={() => void connect()}
            className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold disabled:opacity-45"
            style={{
              backgroundColor: "var(--accent)",
              color: "var(--accent-foreground)",
            }}
          >
            {connecting ? (
              <>
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                Waiting for browser sign-in...
              </>
            ) : (
              <>
                <Cloud className="h-3.5 w-3.5" />
                Connect Google Drive
              </>
            )}
          </button>
        )}
      </div>
    </div>
  );

  return (
    <>
      <section
        className="space-y-4 rounded-xl border p-5"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Cloud className="h-4 w-4" style={{ color: "var(--accent)" }} />
            <h4 className="text-sm font-semibold">Google Drive (Personal Cloud)</h4>
          </div>
          {status?.connected && (
            <span
              className="rounded-full px-2.5 py-0.5 text-[11px] font-medium"
              style={{
                backgroundColor: "var(--accent-soft)",
                color: "var(--accent)",
              }}
            >
              {status.account_email ?? "Connected"}
            </span>
          )}
        </div>

        <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
          Stream lossless music directly from your personal Google Drive (read-only) with no
          external server required.
        </p>

        {error && (
          <div
            className="flex items-start justify-between gap-2 rounded-lg border px-3 py-2 text-xs"
            style={{
              backgroundColor: "var(--bg-canvas)",
              borderColor: "color-mix(in srgb, var(--status-warning) 45%, transparent)",
              color: "var(--status-warning)",
            }}
          >
            <span>{error}</span>
            <button type="button" onClick={clearError} className="opacity-70 hover:opacity-100">
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        {status?.session_expired && (
          <div
            className="flex items-center justify-between gap-3 rounded-lg border px-3 py-2 text-xs"
            style={{
              backgroundColor: "var(--bg-canvas)",
              borderColor: "color-mix(in srgb, var(--status-warning) 45%, transparent)",
              color: "var(--status-warning)",
            }}
          >
            <div className="flex items-center gap-2">
              <AlertTriangle className="h-4 w-4 shrink-0" />
              <span>
                Your Google Drive sign-in has expired. Click Reconnect to sign in again.
              </span>
            </div>
            <button
              type="button"
              disabled={connecting}
              onClick={() => void connect()}
              className="shrink-0 rounded-md px-2.5 py-1 text-[11px] font-semibold"
              style={{
                backgroundColor: "var(--accent)",
                color: "var(--accent-foreground)",
              }}
            >
              Reconnect
            </button>
          </div>
        )}

        {status?.connected ? (
          <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => void openFolderBrowser()}
                  className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold"
                  style={{
                    backgroundColor: "var(--accent)",
                    color: "var(--accent-foreground)",
                  }}
                >
                  <FolderPlus className="h-3.5 w-3.5" />
                  Browse &amp; Add Drive Folder...
                </button>
                <button
                  type="button"
                  onClick={() => setActiveSection("gdrive")}
                  className="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    backgroundColor: "var(--bg-canvas)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <Cloud className="h-3.5 w-3.5" />
                  Open Google Drive
                </button>
                {gdriveFolders.length > 0 && (
                  <button
                    type="button"
                    disabled={syncing}
                    onClick={() => void syncNow(false)}
                    className="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:opacity-50"
                    style={{
                      backgroundColor: "var(--bg-canvas)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <RefreshCw className={`h-3.5 w-3.5 ${syncing ? "animate-spin" : ""}`} />
                    {syncing ? "Syncing..." : "Sync Drive Now"}
                  </button>
                )}
              </div>

              <div className="flex items-center gap-3">
                <label
                  className="flex cursor-pointer items-center gap-1.5 text-[11px]"
                  style={{ color: "var(--text-secondary)" }}
                >
                  <input
                    type="checkbox"
                    checked={removeFoldersOnDisconnect}
                    onChange={(e) => setRemoveFoldersOnDisconnect(e.target.checked)}
                  />
                  Remove linked folders
                </label>
                <button
                  type="button"
                  onClick={() => void disconnect(removeFoldersOnDisconnect)}
                  className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    backgroundColor: "var(--bg-canvas)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <LogOut className="h-3.5 w-3.5" />
                  Disconnect
                </button>
              </div>
            </div>

            <div
              className="rounded-lg border"
              style={{
                backgroundColor: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <button
                type="button"
                onClick={() => setShowSetupDetails((v) => !v)}
                className="flex w-full items-center justify-between px-3 py-2 text-left text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                <span>Setup details</span>
                {showSetupDetails ? (
                  <ChevronDown className="h-3.5 w-3.5 opacity-70" />
                ) : (
                  <ChevronRight className="h-3.5 w-3.5 opacity-70" />
                )}
              </button>
              {showSetupDetails && (
                <div
                  className="border-t p-3"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  {setupForm}
                </div>
              )}
            </div>
          </div>
        ) : (
          setupForm
        )}

        {gdriveFolders.length > 0 && (
          <div className="space-y-1.5 border-t pt-3" style={{ borderColor: "var(--border-subtle)" }}>
            <p className="text-[11px] font-semibold" style={{ color: "var(--text-secondary)" }}>
              Linked Google Drive Folders
            </p>
            <ul className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
              {gdriveFolders.map((folder) => (
                <li key={folder.id} className="flex items-center justify-between py-2 text-xs">
                  <div className="flex min-w-0 items-center gap-2">
                    <Cloud className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--accent)" }} />
                    <span className="truncate font-medium">
                      {folder.display_name || folder.path}
                    </span>
                  </div>
                  <button
                    type="button"
                    onClick={() => void removeFolder(folder.id)}
                    className="ml-3 rounded p-1 opacity-60 hover:opacity-100"
                    title="Remove Drive Folder"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </li>
              ))}
            </ul>
          </div>
        )}

        <div
          className="space-y-3 border-t pt-3 text-xs"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <HardDrive className="h-3.5 w-3.5 opacity-70" />
              <div>
                <span className="font-medium">Offline Storage</span>
                <p className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
                  Used: {formatBytes(status?.cache_bytes_used ?? 0)} of {cacheLimitLabel}
                  {(status?.cache_pinned_bytes ?? 0) > 0
                    ? ` (${formatBytes(status?.cache_pinned_bytes ?? 0)} saved offline)`
                    : ""}
                </p>
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <div className="w-44">
                <CustomSelect
                  value={String(cacheLimitBytes)}
                  options={CACHE_LIMIT_OPTIONS}
                  onChange={(val) => void setCacheLimit(Number(val))}
                  ariaLabel="Offline storage limit"
                />
              </div>
              <button
                type="button"
                disabled={
                  clearingCache ||
                  (status?.cache_bytes_used ?? 0) - (status?.cache_pinned_bytes ?? 0) <= 0
                }
                onClick={() => void clearCache(false)}
                className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:opacity-45"
                style={{
                  backgroundColor: "var(--bg-canvas)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <Trash2 className="h-3.5 w-3.5" />
                Clear Cache
              </button>
              {(status?.cache_pinned_bytes ?? 0) > 0 && (
                <button
                  type="button"
                  disabled={clearingCache}
                  onClick={() => void clearCache(true)}
                  className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:opacity-45"
                  style={{
                    backgroundColor: "var(--bg-canvas)",
                    borderColor: "var(--border-subtle)",
                    color: "var(--status-warning)",
                  }}
                >
                  Clear All (incl. pinned)
                </button>
              )}
            </div>
          </div>

          {pinProgress?.active && (
            <div
              className="flex items-center gap-2 rounded-lg border px-3 py-2 text-[11px]"
              style={{
                backgroundColor: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              <Loader2 className="h-3.5 w-3.5 shrink-0 animate-spin" style={{ color: "var(--accent)" }} />
              <span className="truncate">
                Downloading for offline ({pinProgress.completed + 1}/{pinProgress.total}):{" "}
                <strong style={{ color: "var(--text-primary)" }}>{pinProgress.label}</strong>
              </span>
            </div>
          )}
        </div>
      </section>

      {browserOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs">
          <div
            className="flex max-h-[80vh] w-full max-w-lg flex-col rounded-2xl border shadow-2xl"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div
              className="flex items-center justify-between border-b px-4 py-3"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="flex items-center gap-2 text-sm font-semibold">
                <Cloud className="h-4 w-4" style={{ color: "var(--accent)" }} />
                <span>Choose Google Drive Music Folder</span>
              </div>
              <button
                type="button"
                onClick={closeFolderBrowser}
                className="rounded-lg p-1 opacity-70 hover:opacity-100"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div
              className="flex flex-wrap items-center gap-1 border-b px-4 py-2 text-xs"
              style={{
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              {breadcrumbs.map((crumb, idx) => (
                <div key={crumb.id} className="flex items-center gap-1">
                  {idx > 0 && <span>/</span>}
                  <button
                    type="button"
                    onClick={() => void navigateToCrumb(idx)}
                    className="rounded px-1.5 py-0.5 hover:bg-[var(--bg-surface-hover)]"
                    style={{
                      color:
                        idx === breadcrumbs.length - 1
                          ? "var(--text-primary)"
                          : "var(--text-secondary)",
                      fontWeight: idx === breadcrumbs.length - 1 ? 600 : 400,
                    }}
                  >
                    {crumb.name}
                  </button>
                </div>
              ))}
            </div>

            <div className="min-h-[240px] flex-1 overflow-y-auto p-2">
              {loadingFolders ? (
                <div className="flex h-48 items-center justify-center gap-2 text-xs opacity-70">
                  <Loader2 className="h-4 w-4 animate-spin" />
                  <span>Loading folders...</span>
                </div>
              ) : driveFolders.length === 0 ? (
                <div
                  className="flex h-48 items-center justify-center text-xs"
                  style={{ color: "var(--text-secondary)" }}
                >
                  No subfolders here. You can add this folder directly.
                </div>
              ) : (
                <ul className="space-y-0.5">
                  {driveFolders.map((folder) => (
                    <li key={folder.id}>
                      <button
                        type="button"
                        onClick={() => void navigateIntoFolder(folder)}
                        className="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-xs hover:bg-[var(--bg-surface-hover)]"
                      >
                        <Folder className="h-4 w-4 shrink-0 opacity-75" />
                        <span className="truncate font-medium">{folder.name}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>

            <div
              className="flex items-center justify-between border-t px-4 py-3"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <span className="truncate text-[11px]" style={{ color: "var(--text-secondary)" }}>
                Selected: {breadcrumbs.map((b) => b.name).join(" / ")}
              </span>
              <div className="flex shrink-0 items-center gap-2">
                <button
                  type="button"
                  onClick={closeFolderBrowser}
                  className="rounded-lg border px-3 py-1.5 text-xs"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  onClick={() => void selectCurrentFolder()}
                  className="rounded-lg px-3 py-1.5 text-xs font-semibold"
                  style={{
                    backgroundColor: "var(--accent)",
                    color: "var(--accent-foreground)",
                  }}
                >
                  Add This Folder
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
