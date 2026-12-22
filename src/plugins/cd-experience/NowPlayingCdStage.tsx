import { invoke } from "@tauri-apps/api/core";
import { RotateCw } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useLibraryStore } from "../../core/libraryStore";
import { useThemeStore } from "../../core/themeStore";
import type { LibraryTrack } from "../../core/types";
import { CoverArt } from "../../ui/CoverArt";
import "./cd-experience.css";

interface NowPlayingCdStageProps {
  mode: "cd" | "visualizer";
  track: LibraryTrack | null;
  isPlaying: boolean;
  positionMs: number;
  durationMs: number;
}

const VISUALIZER_BANDS = 40;

export function NowPlayingCdStage({
  mode,
  track,
  isPlaying,
  positionMs,
  durationMs,
}: NowPlayingCdStageProps) {
  const [flipped, setFlipped] = useState(false);
  const allTracks = useLibraryStore((s) => s.tracks);
  const currentAccent = useThemeStore((s) => s.currentAccent);

  const albumTracks = useMemo(() => {
    if (!track) return [];
    const list = allTracks
      .filter((t) => t.album_id === track.album_id)
      .sort((a, b) => (a.disc_number ?? 1) - (b.disc_number ?? 1) || (a.track_number ?? 0) - (b.track_number ?? 0));
    return list.length > 0 ? list : [track];
  }, [allTracks, track]);

  const activeTrackIdx = useMemo(() => {
    if (!track) return 0;
    const idx = albumTracks.findIndex((t) => t.id === track.id);
    return idx >= 0 ? idx : 0;
  }, [albumTracks, track]);

  const progress = durationMs > 0 ? Math.min(1, Math.max(0, positionMs / durationMs)) : 0;
  const laserColor = currentAccent?.mesh_hexes?.[0] ?? currentAccent?.dark_hex ?? "#fb7185";

  if (mode === "visualizer") {
    return (
      <SpectrumVisualizer
        isPlaying={isPlaying}
        colors={currentAccent?.mesh_hexes}
        fallbackColor={laserColor}
      />
    );
  }

  // Concentric track rings on the optical data side (radius 24..46 in 100x100 SVG space).
  const innerR = 23;
  const outerR = 46;
  const ringCount = Math.max(1, albumTracks.length);
  const ringStep = (outerR - innerR) / ringCount;
  const laserRadius = innerR + (activeTrackIdx + progress) * ringStep;

  return (
    <div className="flex flex-col items-center gap-2.5">
      <div className="cd-stage-perspective">
        <div
          role="button"
          tabIndex={0}
          data-flipped={flipped ? "true" : "false"}
          aria-label={flipped ? "Flip CD to label side" : "Flip CD to data side"}
          onClick={() => setFlipped((v) => !v)}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              setFlipped((v) => !v);
            }
          }}
          className="cd-flipper focus-visible:outline-2 focus-visible:outline-white/70 focus-visible:outline-offset-4"
        >
          {/* Front: Printed Album Art Disc */}
          <div className="cd-face">
            <div className="cd-spin-layer" data-playing={isPlaying ? "true" : "false"}>
              <CoverArt
                hash={track?.cover_hash ?? null}
                alt={track?.album ?? "CD Label"}
                size={800}
                className="h-full w-full object-cover"
              />
            </div>
            <div
              className="pointer-events-none absolute inset-0 rounded-full"
              style={{
                background:
                  "linear-gradient(125deg, rgba(255,255,255,0.22) 0%, transparent 38%, transparent 62%, rgba(255,255,255,0.14) 100%)",
              }}
            />
            <div className="cd-center-hub" />
          </div>

          {/* Back: Iridescent Optical Data Side */}
          <div className="cd-face cd-face-back">
            <div className="cd-spin-layer cd-data-surface" data-playing={isPlaying ? "true" : "false"}>
              <svg viewBox="0 0 100 100" className="h-full w-full">
                {albumTracks.map((t, i) => {
                  const r = innerR + (i + 0.5) * ringStep;
                  const isCurrent = t.id === track?.id;
                  return (
                    <circle
                      key={t.id}
                      cx="50"
                      cy="50"
                      r={r}
                      fill="none"
                      stroke={isCurrent ? laserColor : "rgba(255,255,255,0.34)"}
                      strokeWidth={isCurrent ? Math.max(1.2, ringStep * 0.55) : 0.38}
                      strokeOpacity={isCurrent ? 0.92 : 0.65}
                    />
                  );
                })}
              </svg>
            </div>
            {/* Stationary optical laser pickup indicator tracking playback progress */}
            <svg viewBox="0 0 100 100" className="pointer-events-none absolute inset-0 h-full w-full">
              <line
                x1="50"
                y1={50 + innerR - 3}
                x2="50"
                y2={50 + outerR + 1}
                stroke="rgba(255,255,255,0.35)"
                strokeWidth="0.7"
                strokeDasharray="1.5 1.5"
              />
              <circle
                cx="50"
                cy={50 + Math.min(outerR, Math.max(innerR, laserRadius))}
                r="2.2"
                fill={laserColor}
              />
              <circle
                cx="50"
                cy={50 + Math.min(outerR, Math.max(innerR, laserRadius))}
                r="4.2"
                fill={laserColor}
                fillOpacity="0.32"
              />
            </svg>
            <div className="cd-center-hub" />
          </div>
        </div>
      </div>

      <button
        type="button"
        onClick={() => setFlipped((v) => !v)}
        className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-white/15 bg-black/35 px-3 py-1 text-[11px] font-medium text-white/85 backdrop-blur-sm transition-colors hover:bg-white/15 hover:text-white"
      >
        <RotateCw className="h-3 w-3" />
        {flipped ? "Flip to Label Side" : "Flip to Data Side"}
      </button>
    </div>
  );
}

function SpectrumVisualizer({
  isPlaying,
  colors,
  fallbackColor,
}: {
  isPlaying: boolean;
  colors?: string[];
  fallbackColor: string;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const targetRef = useRef<number[]>(new Array(VISUALIZER_BANDS).fill(0));
  const smoothRef = useRef<number[]>(new Array(VISUALIZER_BANDS).fill(0));
  const peaksRef = useRef<number[]>(new Array(VISUALIZER_BANDS).fill(0));
  const isPlayingRef = useRef(isPlaying);
  const colorsRef = useRef(colors);
  const fallbackRef = useRef(fallbackColor);

  useEffect(() => {
    isPlayingRef.current = isPlaying;
  }, [isPlaying]);

  useEffect(() => {
    colorsRef.current = colors;
    fallbackRef.current = fallbackColor;
  }, [colors, fallbackColor]);

  useEffect(() => {
    let active = true;
    const poll = async () => {
      if (!active) return;
      if (!isPlayingRef.current) {
        targetRef.current = new Array(VISUALIZER_BANDS).fill(0);
        return;
      }
      try {
        const bands = await invoke<number[]>("cmd_player_get_spectrum", {
          bands: VISUALIZER_BANDS,
        });
        if (active && Array.isArray(bands) && bands.length > 0) {
          targetRef.current = bands;
        }
      } catch {
        // Ignore outside Tauri
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 33);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, []);

  useEffect(() => {
    let rafId = 0;
    const render = () => {
      const canvas = canvasRef.current;
      if (canvas) {
        const rect = canvas.getBoundingClientRect();
        const dpr = window.devicePixelRatio || 1;
        const targetW = Math.max(1, Math.round(rect.width * dpr));
        const targetH = Math.max(1, Math.round(rect.height * dpr));
        if (canvas.width !== targetW || canvas.height !== targetH) {
          canvas.width = targetW;
          canvas.height = targetH;
        }
        const ctx = canvas.getContext("2d");
        if (ctx) {
          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          const w = rect.width;
          const h = rect.height;
          ctx.clearRect(0, 0, w, h);

          const padX = 18;
          const usableW = Math.max(10, w - padX * 2);
          const baselineY = h * 0.72;
          const maxBarH = h * 0.56;
          const gap = 3;
          const barW = Math.max(2, (usableW - gap * (VISUALIZER_BANDS - 1)) / VISUALIZER_BANDS);

          const palette = colorsRef.current;
          const c0 = palette?.[0] ?? fallbackRef.current;
          const c1 = palette?.[1] ?? "#ffffff";
          const c2 = palette?.[2] ?? fallbackRef.current;

          const grad = ctx.createLinearGradient(0, baselineY - maxBarH, 0, baselineY);
          grad.addColorStop(0, c1);
          grad.addColorStop(0.45, c0);
          grad.addColorStop(1, c2);

          const reflGrad = ctx.createLinearGradient(0, baselineY, 0, h);
          reflGrad.addColorStop(0, "rgba(255, 255, 255, 0.22)");
          reflGrad.addColorStop(1, "rgba(255, 255, 255, 0)");

          const targets = targetRef.current;
          const smooth = smoothRef.current;
          const peaks = peaksRef.current;

          for (let i = 0; i < VISUALIZER_BANDS; i++) {
            const raw = Math.max(0, Math.min(1, targets[i] ?? 0));
            const atk = raw > smooth[i] ? 0.36 : 0.14;
            smooth[i] += (raw - smooth[i]) * atk;
            if (smooth[i] > peaks[i]) {
              peaks[i] = smooth[i];
            } else {
              peaks[i] = Math.max(0, peaks[i] - 0.008);
            }

            const barH = Math.max(3, smooth[i] * maxBarH);
            const x = padX + i * (barW + gap);
            const y = baselineY - barH;

            ctx.fillStyle = grad;
            ctx.beginPath();
            ctx.roundRect(x, y, barW, barH, [3, 3, 0, 0]);
            ctx.fill();

            // Peak cap
            const peakY = baselineY - Math.max(4, peaks[i] * maxBarH) - 4;
            ctx.fillStyle = "rgba(255, 255, 255, 0.85)";
            ctx.fillRect(x, peakY, barW, 2);

            // Soft mirrored reflection
            ctx.fillStyle = reflGrad;
            ctx.beginPath();
            ctx.roundRect(x, baselineY + 2, barW, barH * 0.28, [0, 0, 2, 2]);
            ctx.fill();
          }

          // Subtle baseline
          ctx.fillStyle = "rgba(255, 255, 255, 0.16)";
          ctx.fillRect(padX, baselineY, usableW, 1);
        }
      }
      rafId = requestAnimationFrame(render);
    };
    rafId = requestAnimationFrame(render);
    return () => cancelAnimationFrame(rafId);
  }, []);

  return (
    <div className="cd-visualizer-wrap">
      <canvas ref={canvasRef} className="h-full w-full" aria-label="Audio spectrum visualizer" />
    </div>
  );
}
