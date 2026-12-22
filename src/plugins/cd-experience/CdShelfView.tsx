import { Disc3, Play, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { formatDurationMs } from "../../core/format";
import type { AlbumSort, AlbumSummary } from "../../core/types";
import { CoverArt } from "../../ui/CoverArt";
import "./cd-experience.css";

interface CdShelfViewProps {
  albums: AlbumSummary[];
  sortMode: AlbumSort;
  onOpenAlbum: (albumId: number) => void;
  onPlayAlbum: (albumId: number) => void;
  onAlbumContextMenu: (e: React.MouseEvent, albumId: number, title: string) => void;
}

type ShelfToken =
  | { kind: "divider"; letter: string }
  | { kind: "album"; album: AlbumSummary; letter: string };

const AZ_LETTERS = ["#", ..."ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("")];

const SPINE_PALETTES: [string, string][] = [
  ["#1f2937", "#f9fafb"],
  ["#3b1d2a", "#fce7f3"],
  ["#1d3557", "#f1faee"],
  ["#2d3a2e", "#ecfdf5"],
  ["#4a2c2a", "#fef3c7"],
  ["#2b2d42", "#edf2f4"],
  ["#3d348b", "#f3f0ff"],
  ["#1b4332", "#d8f3dc"],
  ["#4c1d95", "#f5f3ff"],
  ["#7c2d12", "#ffedd5"],
  ["#0f172a", "#e2e8f0"],
  ["#3f3f46", "#fafafa"],
];

function hashString(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return Math.abs(h);
}

function getLetterBucket(album: AlbumSummary, sortMode: AlbumSort): string {
  const source = (sortMode === "artist" ? album.artist : album.title).trim();
  const ch = source.charAt(0).toUpperCase();
  return ch >= "A" && ch <= "Z" ? ch : "#";
}

export function CdShelfView({
  albums,
  sortMode,
  onOpenAlbum,
  onPlayAlbum,
  onAlbumContextMenu,
}: CdShelfViewProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const dividerRefs = useRef<Map<string, HTMLDivElement>>(new Map());
  const [containerWidth, setContainerWidth] = useState(900);
  const [selectedAlbum, setSelectedAlbum] = useState<AlbumSummary | null>(null);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const obs = new ResizeObserver((entries) => {
      for (const entry of entries) {
        setContainerWidth(entry.contentRect.width);
      }
    });
    obs.observe(el);
    return () => obs.disconnect();
  }, []);

  useEffect(() => {
    if (!selectedAlbum) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setSelectedAlbum(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [selectedAlbum]);

  const showDividers = sortMode === "title" || sortMode === "artist";

  const { tokens, availableLetters } = useMemo(() => {
    const out: ShelfToken[] = [];
    const seen = new Set<string>();
    for (const album of albums) {
      const letter = getLetterBucket(album, sortMode);
      if (showDividers && !seen.has(letter)) {
        seen.add(letter);
        out.push({ kind: "divider", letter });
      } else {
        seen.add(letter);
      }
      out.push({ kind: "album", album, letter });
    }
    return { tokens: out, availableLetters: seen };
  }, [albums, sortMode, showDividers]);

  const rows = useMemo(() => {
    const usableWidth = Math.max(240, containerWidth - 40);
    const out: ShelfToken[][] = [];
    let current: ShelfToken[] = [];
    let used = 0;

    for (const token of tokens) {
      const width = token.kind === "divider" ? 28 : 31;
      if (current.length > 0 && used + width > usableWidth) {
        out.push(current);
        current = [];
        used = 0;
      }
      current.push(token);
      used += width;
    }
    if (current.length > 0) {
      out.push(current);
    }
    return out;
  }, [tokens, containerWidth]);

  const jumpToLetter = (letter: string) => {
    const el = dividerRefs.current.get(letter);
    el?.scrollIntoView({ behavior: "smooth", block: "center" });
  };

  return (
    <div ref={containerRef} className="cd-shelf-root">
      {showDividers && (
        <div className="cd-az-bar" role="navigation" aria-label="Jump to letter">
          {AZ_LETTERS.map((letter) => (
            <button
              key={letter}
              type="button"
              disabled={!availableLetters.has(letter)}
              onClick={() => jumpToLetter(letter)}
              className="cd-az-btn"
            >
              {letter}
            </button>
          ))}
        </div>
      )}

      <div className="space-y-7 pb-6">
        {rows.map((row, rowIdx) => (
          <div key={rowIdx} className="cd-shelf-row">
            <div className="cd-shelf-cases">
              {row.map((token, idx) => {
                if (token.kind === "divider") {
                  return (
                    <div
                      key={`div-${token.letter}`}
                      ref={(el) => {
                        if (el) dividerRefs.current.set(token.letter, el);
                        else dividerRefs.current.delete(token.letter);
                      }}
                      className="cd-divider"
                      aria-hidden="true"
                    >
                      <span className="cd-divider-letter">{token.letter}</span>
                    </div>
                  );
                }

                const { album } = token;
                const h = hashString(`${album.id}:${album.title}`);
                const [bg, fg] = SPINE_PALETTES[h % SPINE_PALETTES.length];
                const spineHeight = 162 + (h % 14);
                const unplayed = (album.play_count ?? 0) === 0;

                return (
                  <button
                    key={album.id}
                    type="button"
                    data-unplayed={unplayed ? "true" : "false"}
                    title={`${album.title} — ${album.artist}${unplayed ? " (Unplayed / Sealed)" : ""}`}
                    onClick={() => setSelectedAlbum(album)}
                    onContextMenu={(e) => onAlbumContextMenu(e, album.id, album.title)}
                    ref={(el) => {
                      if (el && !showDividers && idx === 0 && !dividerRefs.current.has(token.letter)) {
                        dividerRefs.current.set(token.letter, el as unknown as HTMLDivElement);
                      } else if (!el && !showDividers && idx === 0) {
                        dividerRefs.current.delete(token.letter);
                      }
                    }}
                    className="cd-spine focus-visible:outline-2 focus-visible:outline-[var(--accent)]"
                    style={{
                      height: `${spineHeight}px`,
                      backgroundColor: bg,
                      color: fg,
                    }}
                  >
                    <span className="cd-spine-year">
                      {album.year ? String(album.year).slice(-2) : "CD"}
                    </span>
                    <div className="cd-spine-text">
                      <span className="cd-spine-title">{album.title}</span>
                      <span className="cd-spine-artist">{album.artist}</span>
                    </div>
                    <Disc3 className="h-3 w-3 opacity-60" />
                  </button>
                );
              })}
            </div>
            <div className="cd-shelf-plank" />
          </div>
        ))}
      </div>

      {/* Jewel-Case Inspection Modal */}
      {selectedAlbum && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          style={{ backgroundColor: "rgba(0, 0, 0, 0.62)" }}
          onClick={() => setSelectedAlbum(null)}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="cd-jewel-title"
            className="animate-panel-in relative flex w-full max-w-xl flex-col gap-6 rounded-2xl border p-6 shadow-2xl sm:flex-row sm:items-center"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
            onClick={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              onClick={() => setSelectedAlbum(null)}
              aria-label="Close jewel case preview"
              className="absolute top-3 right-3 flex h-7 w-7 cursor-pointer items-center justify-center rounded-full hover:bg-[var(--bg-surface-hover)]"
              style={{ color: "var(--text-secondary)" }}
            >
              <X className="h-4 w-4" />
            </button>

            <div className="cd-jewel-wrap shrink-0">
              <div className="cd-jewel-disc-peek" />
              <div className="cd-jewel-case">
                <div className="cd-jewel-hinge" />
                <div className="cd-jewel-cover">
                  <CoverArt
                    hash={selectedAlbum.cover_hash}
                    alt={selectedAlbum.title}
                    size={800}
                    className="h-full w-full object-cover"
                  />
                  <div className="cd-jewel-glare" />
                </div>
              </div>
            </div>

            <div className="min-w-0 flex-1 space-y-3">
              <div>
                {(selectedAlbum.play_count ?? 0) === 0 && (
                  <span
                    className="mb-1.5 inline-block rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide"
                    style={{
                      backgroundColor: "var(--accent-soft)",
                      color: "var(--accent)",
                    }}
                  >
                    Sealed · Unplayed
                  </span>
                )}
                <h3 id="cd-jewel-title" className="text-xl font-bold tracking-tight">
                  {selectedAlbum.title}
                </h3>
                <p className="mt-0.5 text-sm font-medium" style={{ color: "var(--text-secondary)" }}>
                  {selectedAlbum.artist}
                </p>
                <p className="mt-1 text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                  {[
                    selectedAlbum.year ? String(selectedAlbum.year) : null,
                    `${selectedAlbum.track_count} track${selectedAlbum.track_count === 1 ? "" : "s"}`,
                    formatDurationMs(selectedAlbum.total_duration_ms),
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </p>
              </div>

              <div className="flex flex-wrap items-center gap-2 pt-1">
                <button
                  type="button"
                  onClick={() => {
                    const id = selectedAlbum.id;
                    setSelectedAlbum(null);
                    onPlayAlbum(id);
                  }}
                  className="inline-flex cursor-pointer items-center gap-1.5 rounded-lg px-4 py-2 text-xs font-semibold transition-opacity hover:opacity-90"
                  style={{
                    backgroundColor: "var(--accent)",
                    color: "var(--accent-foreground)",
                  }}
                >
                  <Play className="h-3.5 w-3.5 fill-current" />
                  Play Album
                </button>
                <button
                  type="button"
                  onClick={() => {
                    const id = selectedAlbum.id;
                    setSelectedAlbum(null);
                    onOpenAlbum(id);
                  }}
                  className="cursor-pointer rounded-lg border px-4 py-2 text-xs font-semibold hover:bg-[var(--bg-surface-hover)]"
                  style={{
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-primary)",
                  }}
                >
                  View Tracks
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
