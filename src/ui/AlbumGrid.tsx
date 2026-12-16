import { useVirtualizer } from "@tanstack/react-virtual";
import { FolderPlus, Play } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useContextMenuStore } from "../core/contextMenuStore";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { useThemeStore } from "../core/themeStore";
import type { AlbumSort, AlbumSummary } from "../core/types";
import { CoverArt } from "./CoverArt";
import { CustomSelect } from "./CustomControls";

export function AlbumGrid() {
  const albums = useLibraryStore((s) => s.albums);
  const albumSort = useLibraryStore((s) => s.albumSort);
  const setAlbumSort = useLibraryStore((s) => s.setAlbumSort);
  const openAlbum = useLibraryStore((s) => s.openAlbum);
  const addFolderDialog = useLibraryStore((s) => s.addFolderDialog);
  const folders = useLibraryStore((s) => s.folders);
  const density = useThemeStore((s) => s.density);
  const setDensity = useThemeStore((s) => s.setDensity);
  const playAlbum = usePlayerStore((s) => s.playAlbum);
  const openAlbumMenu = useContextMenuStore((s) => s.openAlbumMenu);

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
  }, [albums.length]);

  const minCardWidth = density === "compact" ? 156 : 196;
  const gap = density === "compact" ? 16 : 22;
  const columns = Math.max(2, Math.floor((containerWidth - 48 + gap) / (minCardWidth + gap)));

  const rows = useMemo(() => {
    const out: AlbumSummary[][] = [];
    for (let i = 0; i < albums.length; i += columns) {
      out.push(albums.slice(i, i + columns));
    }
    return out;
  }, [albums, columns]);

  const cardWidth = Math.max(120, Math.floor((containerWidth - 64 - gap * (columns - 1)) / columns));
  const estimatedRowHeight = cardWidth + 56 + gap;

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => estimatedRowHeight,
    scrollMargin,
    overscan: 3,
  });

  if (albums.length === 0) {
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
          style={{ backgroundColor: "var(--accent)", color: "#ffffff" }}
        >
          <FolderPlus className="h-4 w-4" />
          Add Music Folder
        </button>
      </div>
    );
  }

  return (
    <div ref={parentRef} className="h-full overflow-y-auto px-8 py-6">
      <div
        ref={headerRef}
        className="flex items-center justify-between pb-5"
      >
        <div className="flex items-baseline gap-3">
          <h2 className="text-3xl font-bold tracking-tight">Albums</h2>
          <span className="text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
            {albums.length}
          </span>
        </div>

        <div className="flex items-center gap-2.5">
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
        </div>
      </div>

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
                    onClick={() => void openAlbum(album.id)}
                    onContextMenu={(e) => openAlbumMenu(e, album.id, album.title)}
                    className="group text-left focus:outline-none"
                  >
                    <div className="relative overflow-hidden rounded-lg shadow-sm transition-transform duration-200 group-hover:scale-[1.02]">
                      <CoverArt hash={album.cover_hash} alt={album.title} size={300} />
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
                        style={{ backgroundColor: "var(--accent)", color: "#ffffff" }}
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
    </div>
  );
}
