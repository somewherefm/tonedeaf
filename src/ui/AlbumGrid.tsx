import { useVirtualizer } from "@tanstack/react-virtual";
import { CheckCircle2, Cloud, FolderPlus, Play, RefreshCw } from "lucide-react";
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { useGdriveStore } from "../core/gdriveStore";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { isPluginEnabledInList, usePluginStore } from "../core/pluginStore";
import { useThemeStore } from "../core/themeStore";
import type { AlbumSort, AlbumSummary } from "../core/types";
import { CoverArt } from "./CoverArt";
import { CustomSelect } from "./CustomControls";

const LiteShelf3D = lazy(() => import("../plugins/cd-experience/shelf3d/LiteShelf3D"));

interface AlbumGridProps {
  mode?: "all" | "recent" | "gdrive";
}

type SourceFilter = "all" | "local" | "gdrive" | "pinned";

export function AlbumGrid({ mode = "all" }: AlbumGridProps) {
  const albums = useLibraryStore((s) => s.albums);
  const recentAlbums = useLibraryStore((s) => s.recentAlbums);
  const albumSort = useLibraryStore((s) => s.albumSort);
  const setAlbumSort = useLibraryStore((s) => s.setAlbumSort);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const addFolderDialog = useLibraryStore((s) => s.addFolderDialog);
  const folders = useLibraryStore((s) => s.folders);
  const density = useThemeStore((s) => s.density);
  const setDensity = useThemeStore((s) => s.setDensity);
  const playAlbum = usePlayerStore((s) => s.playAlbum);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);
  const openAlbumMenu = useContextMenuStore((s) => s.openAlbumMenu);
  const gdriveSyncing = useGdriveStore((s) => s.syncing);
  const syncDriveNow = useGdriveStore((s) => s.syncNow);
  const plugins = usePluginStore((s) => s.plugins);
  const cdPluginActive = isPluginEnabledInList(plugins, "cd-experience");

  const [sourceFilter, setSourceFilter] = useState<SourceFilter>("all");
  const [gdrivePinnedOnly, setGdrivePinnedOnly] = useState(false);
  const [albumViewMode, setAlbumViewMode] = useState<"grid" | "shelf">(() => {
    try {
      return localStorage.getItem("tonedeaf.cdShelfMode") === "shelf" ? "shelf" : "grid";
    } catch {
      return "grid";
    }
  });
  const effectiveViewMode = cdPluginActive ? albumViewMode : "grid";

  const setPersistedViewMode = (next: "grid" | "shelf") => {
    setAlbumViewMode(next);
    try {
      localStorage.setItem("tonedeaf.cdShelfMode", next);
    } catch {
      // ignore storage errors
    }
  };

  const hasCloudAlbums = useMemo(
    () => albums.some((a) => a.source_kind !== "local"),
    [albums]
  );

  const baseAlbums = useMemo(() => {
    if (mode === "recent") return recentAlbums;
    if (mode === "gdrive") return albums.filter((a) => a.source_kind !== "local");
    return albums;
  }, [mode, albums, recentAlbums]);

  const displayedAlbums = useMemo(() => {
    if (mode === "gdrive") {
      return gdrivePinnedOnly
        ? baseAlbums.filter((a) => a.is_pinned_offline)
        : baseAlbums;
    }
    if (sourceFilter === "local") {
      return baseAlbums.filter((a) => a.source_kind === "local");
    }
    if (sourceFilter === "gdrive") {
      return baseAlbums.filter((a) => a.source_kind !== "local");
    }
    if (sourceFilter === "pinned") {
      return baseAlbums.filter((a) => a.is_pinned_offline);
    }
    return baseAlbums;
  }, [mode, baseAlbums, sourceFilter, gdrivePinnedOnly]);

  const parentRef = useRef<HTMLDivElement>(null);
  const headerRef = useRef<HTMLDivElement>(null);
  const [containerWidth, setContainerWidth] = useState(960);
  const [scrollMargin, setScrollMargin] = useState(0);

  useEffect(() => {
    const el = parentRef.current;
    if (!el) return;
    const obs = new ResizeObserver((entries) => {
      for (const entry of entries) {
        setContainerWidth(entry.contentRect.width);
      }
      if (headerRef.current) {
        setScrollMargin(headerRef.current.offsetHeight);
      }
    });
    obs.observe(el);
    if (headerRef.current) {
      setScrollMargin(headerRef.current.offsetHeight);
    }
    return () => obs.disconnect();
  }, [displayedAlbums.length]);

  const minCardWidth = density === "compact" ? 156 : 196;
  const gap = density === "compact" ? 16 : 22;
  const columns = Math.max(2, Math.floor((containerWidth - 48 + gap) / (minCardWidth + gap)));

  const rows = useMemo(() => {
    const out: AlbumSummary[][] = [];
    for (let i = 0; i < displayedAlbums.length; i += columns) {
      out.push(displayedAlbums.slice(i, i + columns));
    }
    return out;
  }, [displayedAlbums, columns]);

  const cardWidth = Math.max(120, Math.floor((containerWidth - 64 - gap * (columns - 1)) / columns));
  const estimatedRowHeight = cardWidth + 56 + gap;

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => estimatedRowHeight,
    scrollMargin,
    overscan: 3,
  });

  if (mode === "gdrive" && baseAlbums.length === 0) {
    return (
      <div className="flex h-full flex-col items-center justify-center p-8 text-center">
        <Cloud className="mb-3 h-10 w-10 opacity-40" />
        <p className="text-base font-semibold">No Google Drive albums indexed yet</p>
        <p className="mt-1 max-w-sm text-xs" style={{ color: "var(--text-secondary)" }}>
          Connect your Google Drive account and link a music folder in Settings to browse and stream
          your cloud albums here.
        </p>
        <button
          type="button"
          onClick={() => setActiveSection("settings")}
          className="mt-5 inline-flex items-center gap-2 rounded-lg px-4 py-2 text-sm font-medium transition-opacity hover:opacity-90"
          style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
        >
          Open Google Drive Settings
        </button>
      </div>
    );
  }

  if (baseAlbums.length === 0) {
    return (
      <div className="flex h-full flex-col items-center justify-center p-8 text-center">
        <p className="text-base font-semibold">Your library is empty</p>
        <p className="mt-1 max-w-sm text-xs" style={{ color: "var(--text-secondary)" }}>
          {folders.length === 0
            ? "Add a local music folder containing MP3, FLAC, M4A, WAV, Opus, or ALAC files."
            : "No supported audio tracks were found in your configured folders yet."}
        </p>
        <button
          type="button"
          onClick={() => void addFolderDialog()}
          className="mt-5 inline-flex items-center gap-2 rounded-lg px-4 py-2 text-sm font-medium transition-opacity hover:opacity-90"
          style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
        >
          <FolderPlus className="h-4 w-4" />
          Add Music Folder
        </button>
      </div>
    );
  }

  const headerTitle =
    mode === "recent" ? "Recently Added" : mode === "gdrive" ? "Google Drive" : "Albums";

  return (
    <div
      ref={parentRef}
      className={
        effectiveViewMode === "shelf"
          ? "flex h-full flex-col overflow-hidden px-8 py-6"
          : "h-full overflow-y-auto px-8 py-6"
      }
    >
      <div
        ref={headerRef}
        className="flex flex-wrap items-center justify-between gap-3 pb-5"
      >
        <div className="flex items-baseline gap-3">
          <h2 className="text-3xl font-bold tracking-tight">{headerTitle}</h2>
          <span className="text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
            {displayedAlbums.length}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          {mode === "gdrive" ? (
            <>
              <div
                className="flex items-center rounded-lg border p-0.5 text-xs"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <button
                  type="button"
                  onClick={() => setGdrivePinnedOnly(false)}
                  className="rounded-md px-2.5 py-1 font-medium transition-colors"
                  style={{
                    backgroundColor: !gdrivePinnedOnly ? "var(--accent)" : "transparent",
                    color: !gdrivePinnedOnly ? "var(--accent-foreground)" : "var(--text-secondary)",
                  }}
                >
                  All Cloud
                </button>
                <button
                  type="button"
                  onClick={() => setGdrivePinnedOnly(true)}
                  className="rounded-md px-2.5 py-1 font-medium transition-colors"
                  style={{
                    backgroundColor: gdrivePinnedOnly ? "var(--accent)" : "transparent",
                    color: gdrivePinnedOnly ? "var(--accent-foreground)" : "var(--text-secondary)",
                  }}
                >
                  Pinned Offline
                </button>
              </div>
              <button
                type="button"
                disabled={gdriveSyncing}
                onClick={() => void syncDriveNow(false)}
                className="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs font-medium hover:bg-[var(--bg-surface-hover)] disabled:opacity-50"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <RefreshCw className={`h-3.5 w-3.5 ${gdriveSyncing ? "animate-spin" : ""}`} />
                {gdriveSyncing ? "Syncing..." : "Sync Now"}
              </button>
            </>
          ) : (
            hasCloudAlbums && (
              <div
                className="flex items-center rounded-lg border p-0.5 text-xs"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {(
                  [
                    ["all", "All"],
                    ["local", "Local"],
                    ["gdrive", "Google Drive"],
                    ["pinned", "Pinned"],
                  ] as [SourceFilter, string][]
                ).map(([val, label]) => (
                  <button
                    key={val}
                    type="button"
                    onClick={() => setSourceFilter(val)}
                    className="rounded-md px-2.5 py-1 font-medium transition-colors"
                    style={{
                      backgroundColor: sourceFilter === val ? "var(--accent)" : "transparent",
                      color: sourceFilter === val ? "var(--accent-foreground)" : "var(--text-secondary)",
                    }}
                  >
                    {label}
                  </button>
                ))}
              </div>
            )
          )}

          {mode !== "recent" && (
            <CustomSelect<AlbumSort>
              value={albumSort}
              align="right"
              ariaLabel="Sort albums"
              className="w-36"
              options={[
                { value: "title", label: "Title" },
                { value: "artist", label: "Artist" },
                { value: "year", label: "Year" },
                { value: "recent", label: "Recently Added" },
              ]}
              onChange={(val) => void setAlbumSort(val)}
            />
          )}

          {cdPluginActive && (
            <div
              className="flex items-center rounded-lg border p-0.5 text-xs"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <button
                type="button"
                onClick={() => setPersistedViewMode("grid")}
                className="cursor-pointer rounded-md px-2.5 py-1 font-medium transition-colors"
                style={{
                  backgroundColor: effectiveViewMode === "grid" ? "var(--accent)" : "transparent",
                  color: effectiveViewMode === "grid" ? "var(--accent-foreground)" : "var(--text-secondary)",
                }}
              >
                Grid
              </button>
              <button
                type="button"
                onClick={() => setPersistedViewMode("shelf")}
                className="cursor-pointer rounded-md px-2.5 py-1 font-medium transition-colors"
                style={{
                  backgroundColor: effectiveViewMode === "shelf" ? "var(--accent)" : "transparent",
                  color: effectiveViewMode === "shelf" ? "var(--accent-foreground)" : "var(--text-secondary)",
                }}
              >
                CD Shelf
              </button>
            </div>
          )}

          {effectiveViewMode === "grid" && (
            <button
              type="button"
              onClick={() => setDensity(density === "comfortable" ? "compact" : "comfortable")}
              className="rounded-lg border px-2.5 py-1 text-xs font-medium"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              {density === "comfortable" ? "Comfortable" : "Compact"}
            </button>
          )}
        </div>
      </div>

      {displayedAlbums.length === 0 ? (
        <div className="flex flex-col items-center justify-center py-20 text-center">
          <p className="text-sm font-medium">No albums match this filter</p>
          <button
            type="button"
            onClick={() => {
              setSourceFilter("all");
              setGdrivePinnedOnly(false);
            }}
            className="mt-3 rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            Show All
          </button>
        </div>
      ) : effectiveViewMode === "shelf" ? (
        <Suspense
          fallback={
            <div
              className="flex h-full min-h-[320px] flex-1 items-center justify-center rounded-xl border text-xs"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              Loading 3D CD Shelf...
            </div>
          }
        >
          <LiteShelf3D
            albums={displayedAlbums}
            sortMode={mode === "recent" ? "recent" : albumSort}
            onOpenAlbum={(id) => void openAlbum(id)}
            onPlayAlbum={(id) => void playAlbum(id, false)}
            onAlbumContextMenu={(e, id, title) => openAlbumMenu(e, id, title)}
          />
        </Suspense>
      ) : (
        <div
          style={{
            height: `${virtualizer.getTotalSize()}px`,
            width: "100%",
            position: "relative",
          }}
        >
        {virtualizer.getVirtualItems().map((virtualRow) => {
          const rowAlbums = rows[virtualRow.index];
          return (
            <div
              key={virtualRow.key}
              style={{
                position: "absolute",
                top: 0,
                left: 0,
                width: "100%",
                transform: `translateY(${virtualRow.start - scrollMargin}px)`,
                display: "grid",
                gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
                gap: `${gap}px`,
              }}
            >
                {rowAlbums.map((album) => (
                  <button
                    key={album.id}
                    type="button"
                    data-album-card="true"
                    onClick={() => void openAlbum(album.id)}
                    onContextMenu={(e) => openAlbumMenu(e, album.id, album.title)}
                    className="group rounded-lg text-left focus-visible:outline-2 focus-visible:outline-[var(--accent)] focus-visible:outline-offset-2"
                  >
                    <div className="relative overflow-hidden rounded-lg shadow-sm transition-transform duration-200 group-hover:scale-[1.02]">
                      <CoverArt hash={album.cover_hash} alt={album.title} size={300} />
                      {album.source_kind !== "local" &&
                        (album.is_pinned_offline ? (
                          <span
                            title="Pinned offline"
                            className="absolute top-2 left-2 flex h-5 w-5 items-center justify-center rounded-full bg-black/65 backdrop-blur-xs"
                            style={{ color: "var(--accent)" }}
                          >
                            <CheckCircle2 className="h-3.5 w-3.5" />
                          </span>
                        ) : (
                          <span
                            title="Google Drive"
                            className="absolute top-2 left-2 flex h-5 w-5 items-center justify-center rounded-full bg-black/55 text-white backdrop-blur-xs"
                          >
                            <Cloud className="h-3 w-3" />
                          </span>
                        ))}
                      <div
                        role="button"
                        tabIndex={0}
                        onClick={(e) => {
                          e.stopPropagation();
                          void playAlbum(album.id, false);
                        }}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            e.stopPropagation();
                            void playAlbum(album.id, false);
                          }
                        }}
                        className="absolute right-2 bottom-2 flex h-9 w-9 items-center justify-center rounded-full opacity-0 shadow-md transition-opacity duration-150 group-hover:opacity-100"
                        style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
                      >
                        <Play className="h-4 w-4 translate-x-0.5 fill-current" />
                      </div>
                    </div>
                    <p className="mt-2 truncate text-sm font-medium">{album.title}</p>
                    <p className="truncate text-xs" style={{ color: "var(--text-secondary)" }}>
                      {album.artist}
                      {album.year ? ` · ${album.year}` : ""}
                    </p>
                  </button>
                ))}
              </div>
          );
        })}
        </div>
      )}
    </div>
  );
}
