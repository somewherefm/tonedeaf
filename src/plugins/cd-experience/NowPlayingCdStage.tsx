// Adapted from Kizarov3/CDPlayer (MIT License):
// - CLV square-root data-side track rings (disc-data.js)
// - Brushed metallic silver diffraction + mirror band + red optical laser (disc.js)
// - Smooth spin-up/wind-down rotational inertia
// - 48-band adaptive auto-gained spectrum bar visualizer (visualizer.js)
import { invoke } from "@tauri-apps/api/core";
import { RotateCw } from "lucide-react";
import { memo, useEffect, useMemo, useRef, useState } from "react";
import { useLibraryStore } from "../../core/libraryStore";
import { useThemeStore } from "../../core/themeStore";
import type { LibraryTrack } from "../../core/types";
import { loadCoverImage } from "./shelf3d/coverLoader";
import "./cd-experience.css";

interface NowPlayingCdStageProps {
  mode: "cd" | "visualizer";
  track: LibraryTrack | null;
  isPlaying: boolean;
  positionMs: number;
  durationMs: number;
}

const VISUALIZER_BANDS = 48;
const R0 = 0.4;
const R1 = 0.96;
const CD_SECONDS = 74 * 60;
const SPIN_RAD_PER_MS = 0.045 / 16;
const SPIN_TAU_MS = 380;
const WIND_DOWN_TAU_MS = 700;

interface DiscLayoutTrack {
  r0: number;
  r1: number;
  start: number;
  end: number;
}

interface DiscLayout {
  tracks: DiscLayoutTrack[];
  total: number;
  end: number;
  T: number;
}

function computeDiscLayout(durationsSec: number[]): DiscLayout {
  const total = durationsSec.reduce((s, d) => s + Math.max(0, d || 0), 0);
  const T = Math.max(CD_SECONDS, total);
  const r = (t: number) => Math.sqrt(R0 * R0 + ((R1 * R1 - R0 * R0) * t) / T);
  let t = 0;
  const tracks = durationsSec.map((d) => {
    const start = t;
    t += Math.max(0, d || 0);
    return { r0: r(start), r1: r(t), start, end: t };
  });
  return { tracks, total, end: r(total), T };
}

function radiusAt(layout: DiscLayout, seconds: number): number {
  const t = Math.max(0, Math.min(layout.total, seconds || 0));
  return Math.sqrt(R0 * R0 + ((R1 * R1 - R0 * R0) * t) / layout.T);
}

function drawSilverSweep(
  g: CanvasRenderingContext2D,
  c: number,
  r0: number,
  r1: number,
) {
  const cone = g.createConicGradient(0.6, c, c);
  const stops = [
    "#d9dbe0",
    "#b9bcc4",
    "#eef0f3",
    "#c3c1cf",
    "#dfe3e1",
    "#b4b8c2",
    "#ecebf1",
    "#c8ccd2",
    "#d9dbe0",
  ];
  stops.forEach((s, i) => cone.addColorStop(i / (stops.length - 1), s));
  g.save();
  g.fillStyle = cone;
  g.beginPath();
  g.arc(c, c, r1, 0, Math.PI * 2);
  if (r0 > 0) g.arc(c, c, r0, 0, Math.PI * 2, true);
  g.fill("evenodd");
  g.restore();
}

function drawCenterHub(g: CanvasRenderingContext2D, c: number, side: number) {
  const clearR = c * 0.27;
  const mirrorR = c * 0.36;

  // Metallic mirror clamping ring
  g.save();
  drawSilverSweep(g, c, clearR, mirrorR);
  g.strokeStyle = "rgba(255,255,255,0.45)";
  g.lineWidth = Math.max(1, side / 380);
  g.beginPath();
  g.arc(c, c, mirrorR, 0, Math.PI * 2);
  g.stroke();

  // Subtle etched matrix text inside mirror band
  g.fillStyle = "rgba(20, 22, 34, 0.42)";
  g.font = `700 ${Math.max(8, Math.round(side * 0.02))}px ui-monospace, Consolas, monospace`;
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.fillText("TONEDEAF · PCM", c, c - (clearR + mirrorR) * 0.5);

  // Clear polycarbonate ring
  const hubGrad = g.createRadialGradient(c, c, c * 0.11, c, c, clearR);
  hubGrad.addColorStop(0, "rgba(12, 14, 20, 0.96)");
  hubGrad.addColorStop(0.45, "rgba(12, 14, 20, 0.96)");
  hubGrad.addColorStop(0.47, "rgba(230, 236, 245, 0.6)");
  hubGrad.addColorStop(0.75, "rgba(255, 255, 255, 0.26)");
  hubGrad.addColorStop(1, "rgba(180, 190, 205, 0.45)");
  g.fillStyle = hubGrad;
  g.beginPath();
  g.arc(c, c, clearR, 0, Math.PI * 2);
  g.fill();

  // Spindle hole cutout
  g.fillStyle = "rgba(9, 13, 22, 0.98)";
  g.beginPath();
  g.arc(c, c, side / 22, 0, Math.PI * 2);
  g.fill();
  g.restore();
}

export function NowPlayingCdStage({
  mode,
  track,
  isPlaying,
  positionMs,
}: NowPlayingCdStageProps) {
  const [flipped, setFlipped] = useState(false);
  const coverDir = useLibraryStore((s) => s.coverDir);
  const allTracks = useLibraryStore((s) => s.tracks);
  const currentAccent = useThemeStore((s) => s.currentAccent);

  const albumTracks = useMemo(() => {
    if (!track) return [];
    const list = allTracks
      .filter((t) => t.album_id === track.album_id)
      .sort(
        (a, b) =>
          (a.disc_number ?? 1) - (b.disc_number ?? 1) ||
          (a.track_number ?? 0) - (b.track_number ?? 0),
      );
    return list.length > 0 ? list : [track];
  }, [allTracks, track]);

  const discLayout = useMemo(
    () => computeDiscLayout(albumTracks.map((t) => Math.max(1, (t.duration_ms || 0) / 1000))),
    [albumTracks],
  );

  const activeTrackIdx = useMemo(() => {
    if (!track) return 0;
    const idx = albumTracks.findIndex((t) => t.id === track.id);
    return idx >= 0 ? idx : 0;
  }, [albumTracks, track]);

  const discSeconds = useMemo(() => {
    const tInfo = discLayout.tracks[activeTrackIdx];
    const startSec = tInfo?.start ?? 0;
    return startSec + Math.max(0, positionMs / 1000);
  }, [discLayout, activeTrackIdx, positionMs]);

  const accentColor = currentAccent?.mesh_hexes?.[0] ?? currentAccent?.dark_hex ?? "#fb7185";

  if (mode === "visualizer") {
    return (
      <SpectrumVisualizer
        isPlaying={isPlaying}
        colors={currentAccent?.mesh_hexes}
        fallbackColor={accentColor}
      />
    );
  }

  return (
    <div className="flex flex-col items-center gap-2.5">
      <SpinningDiscCanvas
        coverDir={coverDir}
        coverHash={track?.cover_hash ?? null}
        isPlaying={isPlaying}
        flipped={flipped}
        discLayout={discLayout}
        discSeconds={discSeconds}
        onToggleFlip={() => setFlipped((v) => !v)}
      />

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

function SpinningDiscCanvas({
  coverDir,
  coverHash,
  isPlaying,
  flipped,
  discLayout,
  discSeconds,
  onToggleFlip,
}: {
  coverDir: string | null;
  coverHash: string | null;
  isPlaying: boolean;
  flipped: boolean;
  discLayout: DiscLayout;
  discSeconds: number;
  onToggleFlip: () => void;
}) {
  const frontCanvasRef = useRef<HTMLCanvasElement>(null);
  const backCanvasRef = useRef<HTMLCanvasElement>(null);
  const angleRef = useRef(0);
  const speedRef = useRef(0);
  const coverImgRef = useRef<HTMLImageElement | null>(null);
  const isPlayingRef = useRef(isPlaying);
  const flippedRef = useRef(flipped);
  const layoutRef = useRef(discLayout);
  const secondsRef = useRef(discSeconds);
  const wakeRef = useRef<(() => void) | null>(null);
  const flipUntilRef = useRef(0);

  isPlayingRef.current = isPlaying;
  layoutRef.current = discLayout;
  secondsRef.current = discSeconds;

  useEffect(() => {
    if (flippedRef.current !== flipped) {
      flippedRef.current = flipped;
      flipUntilRef.current = performance.now() + 850;
    }
    wakeRef.current?.();
  }, [flipped, isPlaying, discLayout, discSeconds]);

  useEffect(() => {
    let active = true;
    coverImgRef.current = null;
    wakeRef.current?.();
    void loadCoverImage(coverDir, coverHash, 800).then((img) => {
      if (active) {
        coverImgRef.current = img;
        wakeRef.current?.();
      }
    });
    return () => {
      active = false;
    };
  }, [coverDir, coverHash]);

  useEffect(() => {
    let rafId = 0;
    let lastTs = 0;
    let disposed = false;
    let labelCache: HTMLCanvasElement | null = null;
    let labelKey = "";
    let dataCache: HTMLCanvasElement | null = null;
    let dataKey = "";

    const wake = () => {
      if (disposed || rafId) return;
      lastTs = 0;
      rafId = requestAnimationFrame(render);
    };
    wakeRef.current = wake;

    const render = (ts: number) => {
      rafId = 0;
      if (disposed) return;
      const dt = lastTs ? Math.min(64, ts - lastTs) : 16;
      lastTs = ts;

      const targetSpeed = isPlayingRef.current ? 1 : 0;
      const tau = targetSpeed > speedRef.current ? SPIN_TAU_MS : WIND_DOWN_TAU_MS;
      speedRef.current += (targetSpeed - speedRef.current) * (1 - Math.exp(-dt / tau));
      if (speedRef.current < 0.001 && targetSpeed === 0) speedRef.current = 0;
      angleRef.current = (angleRef.current + speedRef.current * SPIN_RAD_PER_MS * dt) % (Math.PI * 2);

      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const flipping = performance.now() < flipUntilRef.current;
      const paintFront = flipping || !flippedRef.current;
      const paintBack = flipping || flippedRef.current;

      const front = frontCanvasRef.current;
      if (front && paintFront) {
        const rect = front.getBoundingClientRect();
        const side = Math.max(60, Math.round(Math.min(rect.width, rect.height)));
        const px = Math.round(side * dpr);
        if (front.width !== px || front.height !== px) {
          front.width = px;
          front.height = px;
        }
        const img = coverImgRef.current;
        const curKey = `${px}|${img?.src ?? "none"}`;
        if (!labelCache || labelKey !== curKey) {
          labelKey = curKey;
          labelCache = document.createElement("canvas");
          labelCache.width = px;
          labelCache.height = px;
          const lg = labelCache.getContext("2d")!;
          const c = px / 2;
          lg.save();
          lg.beginPath();
          lg.arc(c, c, c, 0, Math.PI * 2);
          lg.clip();
          if (img && img.naturalWidth > 0) {
            const s = Math.min(img.naturalWidth, img.naturalHeight);
            lg.drawImage(
              img,
              (img.naturalWidth - s) / 2,
              (img.naturalHeight - s) / 2,
              s,
              s,
              0,
              0,
              px,
              px,
            );
          } else {
            lg.fillStyle = "#20222a";
            lg.fillRect(0, 0, px, px);
          }
          lg.restore();
          drawCenterHub(lg, c, px);
        }

        const fg = front.getContext("2d")!;
        fg.clearRect(0, 0, px, px);
        const c = px / 2;
        fg.save();
        fg.translate(c, c);
        fg.rotate(angleRef.current);
        fg.drawImage(labelCache, -c, -c);
        fg.restore();

        // Stationary diagonal glossy highlight
        const shine = fg.createLinearGradient(0, 0, px, px);
        shine.addColorStop(0, "rgba(255,255,255,0.22)");
        shine.addColorStop(0.38, "rgba(255,255,255,0)");
        shine.addColorStop(0.62, "rgba(255,255,255,0)");
        shine.addColorStop(1, "rgba(255,255,255,0.14)");
        fg.fillStyle = shine;
        fg.beginPath();
        fg.arc(c, c, c, 0, Math.PI * 2);
        fg.fill();
      }

      const back = backCanvasRef.current;
      if (back && paintBack) {
        const rect = back.getBoundingClientRect();
        const side = Math.max(60, Math.round(Math.min(rect.width, rect.height)));
        const px = Math.round(side * dpr);
        if (back.width !== px || back.height !== px) {
          back.width = px;
          back.height = px;
        }
        const lay = layoutRef.current;
        const boundsKey = lay.tracks.map((t) => Math.round(t.end)).join(",");
        const curDataKey = `${px}|${lay.tracks.length}|${Math.round(lay.total)}|${boundsKey}`;
        if (!dataCache || dataKey !== curDataKey) {
          dataKey = curDataKey;
          dataCache = document.createElement("canvas");
          dataCache.width = px;
          dataCache.height = px;
          const dg = dataCache.getContext("2d")!;
          const c = px / 2;

          drawSilverSweep(dg, c, 0, c);
          // Written area slightly darker silver-violet (CLV real disc proportion!)
          dg.fillStyle = "rgba(46, 44, 70, 0.16)";
          dg.beginPath();
          dg.arc(c, c, lay.end * c, 0, Math.PI * 2);
          dg.arc(c, c, R0 * c, 0, Math.PI * 2, true);
          dg.fill("evenodd");

          // Individual tracks as alternating shaded bands with crisp silence gaps
          lay.tracks.forEach((tr, i) => {
            if (i % 2 === 1) {
              dg.fillStyle = "rgba(30, 30, 50, 0.09)";
              dg.beginPath();
              dg.arc(c, c, tr.r1 * c, 0, Math.PI * 2);
              dg.arc(c, c, tr.r0 * c, 0, Math.PI * 2, true);
              dg.fill("evenodd");
            }
            if (i === 0) return;
            dg.lineWidth = Math.max(1.2, px / 260);
            dg.strokeStyle = "rgba(16, 16, 28, 0.34)";
            dg.beginPath();
            dg.arc(c, c, tr.r0 * c, 0, Math.PI * 2);
            dg.stroke();
          });

          // End of written area ring
          dg.lineWidth = Math.max(1, px / 400);
          dg.strokeStyle = "rgba(20, 20, 34, 0.22)";
          dg.beginPath();
          dg.arc(c, c, lay.end * c, 0, Math.PI * 2);
          dg.stroke();

          drawCenterHub(dg, c, px);
          dg.lineWidth = Math.max(1.4, px / 300);
          dg.strokeStyle = "rgba(255,255,255,0.62)";
          dg.beginPath();
          dg.arc(c, c, c - 1, 0, Math.PI * 2);
          dg.stroke();
        }

        const bg = back.getContext("2d")!;
        bg.clearRect(0, 0, px, px);
        const c = px / 2;
        bg.save();
        bg.translate(c, c);
        bg.rotate(angleRef.current);
        bg.drawImage(dataCache, -c, -c);
        bg.restore();

        // Stationary red optical laser pickup point tracking real CLV radius
        const lr = radiusAt(lay, secondsRef.current) * c;
        const lx = c + lr;
        const ly = c;
        const laserGrad = bg.createRadialGradient(lx, ly, 0, lx, ly, px / 26);
        laserGrad.addColorStop(0, "rgba(255, 68, 68, 0.96)");
        laserGrad.addColorStop(0.35, "rgba(255, 42, 42, 0.45)");
        laserGrad.addColorStop(1, "rgba(255, 0, 0, 0)");
        bg.fillStyle = laserGrad;
        bg.beginPath();
        bg.arc(lx, ly, px / 26, 0, Math.PI * 2);
        bg.fill();
      }

      if (isPlayingRef.current || speedRef.current > 0 || performance.now() < flipUntilRef.current) {
        rafId = requestAnimationFrame(render);
      }
    };

    const ro = new ResizeObserver(wake);
    if (frontCanvasRef.current) ro.observe(frontCanvasRef.current);
    if (backCanvasRef.current) ro.observe(backCanvasRef.current);
    wake();
    return () => {
      disposed = true;
      wakeRef.current = null;
      ro.disconnect();
      if (rafId) cancelAnimationFrame(rafId);
    };
  }, []);

  return (
    <div className="cd-stage-perspective">
      <div
        role="button"
        tabIndex={0}
        data-flipped={flipped ? "true" : "false"}
        aria-label={flipped ? "Flip CD to label side" : "Flip CD to data side"}
        onClick={onToggleFlip}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onToggleFlip();
          }
        }}
        className="cd-flipper focus-visible:outline-2 focus-visible:outline-white/70 focus-visible:outline-offset-4"
      >
        <div className="cd-face">
          <canvas ref={frontCanvasRef} className="block h-full w-full" />
        </div>
        <div className="cd-face cd-face-back">
          <canvas ref={backCanvasRef} className="block h-full w-full" />
        </div>
      </div>
    </div>
  );
}

const SpectrumVisualizer = memo(function SpectrumVisualizer({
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
  const autoGainRef = useRef(0.5);
  const isPlayingRef = useRef(isPlaying);
  const colorsRef = useRef(colors);
  const fallbackRef = useRef(fallbackColor);
  const wakeRef = useRef<(() => void) | null>(null);

  isPlayingRef.current = isPlaying;
  colorsRef.current = colors;
  fallbackRef.current = fallbackColor;

  useEffect(() => {
    if (!isPlaying) {
      targetRef.current = new Array(VISUALIZER_BANDS).fill(0);
      wakeRef.current?.();
      return;
    }
    let active = true;
    const poll = async () => {
      if (!active) return;
      try {
        const bands = await invoke<number[]>("cmd_player_get_spectrum", {
          bands: VISUALIZER_BANDS,
        });
        if (active && Array.isArray(bands) && bands.length > 0) {
          targetRef.current = bands;
          wakeRef.current?.();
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
  }, [isPlaying]);

  useEffect(() => {
    let rafId = 0;
    let lastTs = 0;
    let quietKey = "";
    let disposed = false;

    const wake = () => {
      if (disposed || rafId) return;
      lastTs = 0;
      rafId = requestAnimationFrame(render);
    };
    wakeRef.current = wake;

    const render = (ts: number) => {
      rafId = 0;
      if (disposed) return;
      const dt = lastTs ? Math.min(64, ts - lastTs) : 16;
      lastTs = ts;
      const k = Math.min(1, dt / 16);

      let keepRunning = isPlayingRef.current;
      const canvas = canvasRef.current;
      if (canvas) {
        const rect = canvas.getBoundingClientRect();
        const dpr = Math.min(window.devicePixelRatio || 1, 2);
        const targetW = Math.max(1, Math.round(rect.width * dpr));
        const targetH = Math.max(1, Math.round(rect.height * dpr));
        if (canvas.width !== targetW || canvas.height !== targetH) {
          canvas.width = targetW;
          canvas.height = targetH;
          quietKey = "";
        }

        const targets = targetRef.current;
        const smooth = smoothRef.current;
        const peaks = peaksRef.current;

        // Adaptive auto-gain (CDPlayer visualizer.js)
        let top = 0;
        for (let i = 0; i < VISUALIZER_BANDS; i++) {
          top = Math.max(top, targets[i] ?? 0);
        }
        autoGainRef.current = Math.max(0.45, top, autoGainRef.current * Math.pow(0.9994, dt));

        let maxEnergy = 0;
        for (let i = 0; i < VISUALIZER_BANDS; i++) {
          const v = isPlayingRef.current
            ? Math.min(1, (targets[i] ?? 0) / autoGainRef.current)
            : 0;
          const cur = smooth[i];
          smooth[i] =
            v > cur
              ? cur + (v - cur) * Math.min(1, 0.55 * k)
              : cur + (v - cur) * Math.min(1, 0.12 * k);
          peaks[i] =
            smooth[i] >= peaks[i]
              ? smooth[i]
              : Math.max(0, peaks[i] - 0.0009 * dt);
          if (smooth[i] > maxEnergy) maxEnergy = smooth[i];
          if (peaks[i] > maxEnergy) maxEnergy = peaks[i];
        }
        if (maxEnergy >= 0.002) keepRunning = true;

        const palette = colorsRef.current;
        const c0 = palette?.[0] ?? fallbackRef.current;
        const c1 = palette?.[1] ?? "#ffffff";
        const curQuiet =
          !isPlayingRef.current && maxEnergy < 0.002 ? `${targetW}x${targetH}|${c0}|${c1}` : "";

        if (!curQuiet || curQuiet !== quietKey) {
          quietKey = curQuiet;
          const ctx = canvas.getContext("2d");
          if (ctx) {
            ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
            const w = rect.width;
            const h = rect.height;
            ctx.clearRect(0, 0, w, h);

            const areaW = Math.max(20, w * 0.9);
            const step = areaW / VISUALIZER_BANDS;
            const barW = Math.max(2, step * 0.72);
            const left = (w - areaW) / 2 + (step - barW) / 2;
            const baselineY = h * 0.68;
            const maxBarH = h * 0.52;
            const radius = Math.min(barW / 2, 5);

            const grad = ctx.createLinearGradient(0, baselineY - maxBarH, 0, baselineY);
            grad.addColorStop(0, c1);
            grad.addColorStop(1, c0);

            const reflGrad = ctx.createLinearGradient(0, baselineY, 0, baselineY + maxBarH * 0.35);
            reflGrad.addColorStop(0, "rgba(255, 255, 255, 0.2)");
            reflGrad.addColorStop(1, "rgba(255, 255, 255, 0)");

            for (let i = 0; i < VISUALIZER_BANDS; i++) {
              const x = left + i * step;
              const bh = Math.max(3, smooth[i] * maxBarH);

              ctx.fillStyle = grad;
              ctx.beginPath();
              ctx.roundRect(x, baselineY - bh, barW, bh, [radius, radius, 0, 0]);
              ctx.fill();

              ctx.fillStyle = reflGrad;
              ctx.fillRect(x, baselineY + 3, barW, bh * 0.32);

              ctx.fillStyle = "rgba(255, 255, 255, 0.9)";
              ctx.fillRect(x, baselineY - Math.max(3, peaks[i] * maxBarH) - 7, barW, 2.5);
            }
          }
        }
      }
      if (keepRunning) {
        rafId = requestAnimationFrame(render);
      }
    };

    const ro = new ResizeObserver(() => {
      quietKey = "";
      wake();
    });
    if (canvasRef.current) ro.observe(canvasRef.current);
    wake();
    return () => {
      disposed = true;
      wakeRef.current = null;
      ro.disconnect();
      if (rafId) cancelAnimationFrame(rafId);
    };
  }, []);

  return (
    <div className="cd-visualizer-wrap">
      <canvas ref={canvasRef} className="h-full w-full" aria-label="Audio spectrum visualizer" />
    </div>
  );
});
