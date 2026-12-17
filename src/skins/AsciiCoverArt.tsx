import { useEffect, useState } from "react";
import { getCoverUrl, useLibraryStore } from "../core/libraryStore";

const RAMP = " .:-=+*#%@";

interface AsciiCell {
  ch: string;
  color: string;
}

interface AsciiCoverArtProps {
  hash: string | null;
  cols?: number;
  rows?: number;
  className?: string;
}

export function AsciiCoverArt({
  hash,
  cols = 26,
  rows = 13,
  className = "",
}: AsciiCoverArtProps) {
  const coverDir = useLibraryStore((s) => s.coverDir);
  const src = getCoverUrl(coverDir, hash, 300);
  const [grid, setGrid] = useState<AsciiCell[][] | null>(null);

  useEffect(() => {
    if (!src) {
      setGrid(null);
      return;
    }

    let cancelled = false;
    const img = new Image();
    img.crossOrigin = "anonymous";

    img.onload = () => {
      if (cancelled) return;
      try {
        const canvas = document.createElement("canvas");
        canvas.width = cols;
        canvas.height = rows;
        const ctx = canvas.getContext("2d", { willReadFrequently: true });
        if (!ctx) return;
        ctx.drawImage(img, 0, 0, cols, rows);
        const { data } = ctx.getImageData(0, 0, cols, rows);

        const next: AsciiCell[][] = [];
        for (let y = 0; y < rows; y++) {
          const line: AsciiCell[] = [];
          for (let x = 0; x < cols; x++) {
            const idx = (y * cols + x) * 4;
            const r = data[idx];
            const g = data[idx + 1];
            const b = data[idx + 2];
            const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
            const charIdx = Math.min(
              RAMP.length - 1,
              Math.max(0, Math.floor(lum * (RAMP.length - 1))),
            );
            line.push({
              ch: RAMP[charIdx],
              color: `rgb(${r}, ${g}, ${b})`,
            });
          }
          next.push(line);
        }
        setGrid(next);
      } catch {
        setGrid(null);
      }
    };

    img.onerror = () => {
      if (!cancelled) setGrid(null);
    };

    img.src = src;
    return () => {
      cancelled = true;
    };
  }, [src, cols, rows]);

  if (!grid) {
    return (
      <pre
        className={`flex items-center justify-center overflow-hidden font-mono text-[10px] leading-tight select-none ${className}`}
        style={{ color: "var(--text-secondary)" }}
      >
        {[
          "  .-----------.  ",
          " /   .-----.   \\ ",
          "|   /  (_)  \\   |",
          "|   \\       /   |",
          " \\   '-----'   / ",
          "  '-----------'  ",
        ].join("\n")}
      </pre>
    );
  }

  return (
    <pre
      className={`overflow-hidden font-mono text-[10px] leading-[1.08] tracking-[0.04em] select-none ${className}`}
    >
      {grid.map((row, y) => (
        <div key={y} className="whitespace-pre">
          {row.map((cell, x) => (
            <span key={x} style={{ color: cell.color }}>
              {cell.ch}
            </span>
          ))}
        </div>
      ))}
    </pre>
  );
}
