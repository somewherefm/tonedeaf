// Procedural wood, fluted polycarbonate spine, divider tab, and album spine
// canvas generators adapted from WhiteRafalicu/spotify-reimagined (MIT License).
import * as THREE from "three";
import type { AlbumSummary } from "../../../core/types";

export type ShelfLookId = "walnut" | "birch" | "minimal";

export interface ShelfLookTheme {
  id: ShelfLookId;
  label: string;
  wood: {
    base: [string, string, string];
    dark: string;
    light: string;
    figure: string;
    pore: string;
    grain: number;
  };
  wallHex: number;
  backHex: number;
  bgCss: string;
  brass: boolean;
  ledColor: number;
  ledEmissive: number;
  ledIntensity: number;
  keyColor: number;
  keyIntensity: number;
  fillColor: number;
  fillIntensity: number;
  hemiSky: number;
  hemiGround: number;
  hemiIntensity: number;
  dividerBg: string;
  dividerInk: string;
}

export const SHELF_THEMES: Record<ShelfLookId, ShelfLookTheme> = {
  walnut: {
    id: "walnut",
    label: "Walnut",
    wood: {
      base: ["#4a3122", "#3f2a1d", "#472f20"],
      dark: "18,10,6",
      light: "120,86,58",
      figure: "16,9,5",
      pore: "10,6,3",
      grain: 1,
    },
    wallHex: 0x161311,
    backHex: 0x26201c,
    bgCss: "#0e0d0c",
    brass: true,
    ledColor: 0xffd79a,
    ledEmissive: 0xffbe66,
    ledIntensity: 2.0,
    keyColor: 0xffe8c6,
    keyIntensity: 2.0,
    fillColor: 0x9bb5d4,
    fillIntensity: 0.55,
    hemiSky: 0xffe9d1,
    hemiGround: 0x2a1d14,
    hemiIntensity: 0.65,
    dividerBg: "#d8be89",
    dividerInk: "#2b1d0d",
  },
  birch: {
    id: "birch",
    label: "Birch",
    wood: {
      base: ["#dcc29b", "#d3b88f", "#d9be96"],
      dark: "125,92,56",
      light: "246,230,206",
      figure: "140,104,66",
      pore: "120,88,52",
      grain: 0.8,
    },
    wallHex: 0xc9c2b7,
    backHex: 0xdcd6ce,
    bgCss: "#c9c2b7",
    brass: false,
    ledColor: 0xffffff,
    ledEmissive: 0xfff5e6,
    ledIntensity: 0.35,
    keyColor: 0xfff6ea,
    keyIntensity: 2.1,
    fillColor: 0xdfe8f2,
    fillIntensity: 0.6,
    hemiSky: 0xffffff,
    hemiGround: 0xb8a990,
    hemiIntensity: 1.05,
    dividerBg: "#f2ece1",
    dividerInk: "#2f2a22",
  },
  minimal: {
    id: "minimal",
    label: "Minimal",
    wood: {
      base: ["#1f2024", "#1a1b1e", "#1e1f23"],
      dark: "0,0,0",
      light: "78,78,86",
      figure: "0,0,0",
      pore: "0,0,0",
      grain: 0.25,
    },
    wallHex: 0x16171a,
    backHex: 0x1c1d21,
    bgCss: "#121316",
    brass: false,
    ledColor: 0xe6ecff,
    ledEmissive: 0xdbe4ff,
    ledIntensity: 0.75,
    keyColor: 0xffffff,
    keyIntensity: 2.1,
    fillColor: 0xcfd8e6,
    fillIntensity: 0.55,
    hemiSky: 0xe8ecf2,
    hemiGround: 0x18181b,
    hemiIntensity: 0.65,
    dividerBg: "#e5e7eb",
    dividerInk: "#111827",
  },
};

function rng(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

const BOX_NAME_RE = /\b(box set|boxset|anthology|the complete|collection|discography|deluxe)\b/i;

export function thicknessForAlbum(album: AlbumSummary): number {
  if (album.track_count > 0 && album.track_count <= 3) return 0.58;
  if (album.track_count >= 20 || BOX_NAME_RE.test(album.title)) return 1.65;
  return 1.0;
}

export function createWoodTextures(
  theme: ShelfLookTheme,
  seed = 1337,
): { map: THREE.CanvasTexture; roughnessMap: THREE.CanvasTexture } {
  const W = 1024;
  const H = 128;
  const rand = rng(seed);

  const colCanvas = document.createElement("canvas");
  colCanvas.width = W;
  colCanvas.height = H;
  const g = colCanvas.getContext("2d")!;

  const roughCanvas = document.createElement("canvas");
  roughCanvas.width = W;
  roughCanvas.height = H;
  const r = roughCanvas.getContext("2d")!;

  const { wood } = theme;
  const baseGrad = g.createLinearGradient(0, 0, W, 0);
  baseGrad.addColorStop(0, wood.base[0]);
  baseGrad.addColorStop(0.5, wood.base[1]);
  baseGrad.addColorStop(1, wood.base[2]);
  g.fillStyle = baseGrad;
  g.fillRect(0, 0, W, H);

  r.fillStyle = "#8c8c8c";
  r.fillRect(0, 0, W, H);

  // Flowing wood grain bands
  const bands = Math.round(48 * wood.grain);
  for (let i = 0; i < bands; i++) {
    const y0 = rand() * H;
    const amp = (1.5 + rand() * 5.0) * wood.grain;
    const freq = 0.004 + rand() * 0.012;
    const phase = rand() * Math.PI * 2;
    const isDark = rand() > 0.35;
    g.strokeStyle = isDark
      ? `rgba(${wood.dark},${(0.08 + rand() * 0.16).toFixed(3)})`
      : `rgba(${wood.light},${(0.06 + rand() * 0.11).toFixed(3)})`;
    g.lineWidth = 0.8 + rand() * 2.2;
    g.beginPath();
    for (let x = 0; x <= W; x += 16) {
      const y = y0 + Math.sin(x * freq + phase) * amp;
      if (x === 0) g.moveTo(x, y);
      else g.lineTo(x, y);
    }
    g.stroke();

    r.strokeStyle = isDark ? "rgba(180,180,180,0.18)" : "rgba(110,110,110,0.14)";
    r.lineWidth = g.lineWidth;
    r.beginPath();
    for (let x = 0; x <= W; x += 16) {
      const y = y0 + Math.sin(x * freq + phase) * amp;
      if (x === 0) r.moveTo(x, y);
      else r.lineTo(x, y);
    }
    r.stroke();
  }

  // Fine pores
  const pores = Math.round(420 * wood.grain);
  g.fillStyle = `rgba(${wood.pore},0.22)`;
  for (let i = 0; i < pores; i++) {
    g.fillRect(rand() * W, rand() * H, 4 + rand() * 14, 1);
  }

  const map = new THREE.CanvasTexture(colCanvas);
  map.colorSpace = THREE.SRGBColorSpace;
  map.wrapS = THREE.RepeatWrapping;
  map.wrapT = THREE.RepeatWrapping;

  const roughnessMap = new THREE.CanvasTexture(roughCanvas);
  roughnessMap.wrapS = THREE.RepeatWrapping;
  roughnessMap.wrapT = THREE.RepeatWrapping;

  return { map, roughnessMap };
}

export function createContactShadowTexture(): THREE.CanvasTexture {
  const c = document.createElement("canvas");
  c.width = 64;
  c.height = 64;
  const g = c.getContext("2d")!;
  const grad = g.createRadialGradient(32, 32, 4, 32, 32, 30);
  grad.addColorStop(0, "rgba(0,0,0,0.52)");
  grad.addColorStop(0.55, "rgba(0,0,0,0.22)");
  grad.addColorStop(1, "rgba(0,0,0,0)");
  g.fillStyle = grad;
  g.fillRect(0, 0, 64, 64);
  const tex = new THREE.CanvasTexture(c);
  tex.needsUpdate = true;
  return tex;
}

export function createFlutedHingeTexture(): THREE.CanvasTexture {
  const W = 32;
  const H = 256;
  const c = document.createElement("canvas");
  c.width = W;
  c.height = H;
  const g = c.getContext("2d")!;
  g.fillStyle = "rgba(215, 226, 240, 0.22)";
  g.fillRect(0, 0, W, H);
  // Subtle polycarbonate vertical edge highlight
  const edge = g.createLinearGradient(0, 0, W, 0);
  edge.addColorStop(0, "rgba(255,255,255,0.55)");
  edge.addColorStop(0.25, "rgba(255,255,255,0.12)");
  edge.addColorStop(0.75, "rgba(255,255,255,0.08)");
  edge.addColorStop(1, "rgba(255,255,255,0.48)");
  g.fillStyle = edge;
  g.fillRect(0, 0, W, H);
  // Molded horizontal hinge teeth
  for (let y = 0; y < H; y += 6) {
    g.fillStyle = "rgba(255,255,255,0.45)";
    g.fillRect(0, y, W, 2);
    g.fillStyle = "rgba(0,0,0,0.28)";
    g.fillRect(0, y + 3, W, 1);
  }
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  return tex;
}

function fitText(g: CanvasRenderingContext2D, text: string, width: number): string {
  if (g.measureText(text).width <= width) return text;
  let lo = 0;
  let hi = text.length;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (g.measureText(text.slice(0, mid) + "…").width <= width) lo = mid;
    else hi = mid - 1;
  }
  return text.slice(0, lo).trimEnd() + "…";
}

function hashString(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return Math.abs(h);
}

const FALLBACK_SPINES = [
  "#26233a",
  "#1d3557",
  "#2d3a2e",
  "#4a2c2a",
  "#3b1d2a",
  "#2b2d42",
  "#1f2937",
  "#3f3f46",
];

export function drawAlbumSpine(
  canvas: HTMLCanvasElement,
  album: AlbumSummary,
  img: HTMLImageElement | null,
  isPlaying: boolean,
) {
  const w = canvas.width;
  const h = canvas.height;
  const g = canvas.getContext("2d")!;
  g.clearRect(0, 0, w, h);

  const hval = hashString(`${album.id}:${album.title}`);
  g.fillStyle = FALLBACK_SPINES[hval % FALLBACK_SPINES.length];
  g.fillRect(0, 0, w, h);

  if (img && img.naturalWidth > 0) {
    g.drawImage(
      img,
      0,
      0,
      Math.max(2, img.naturalWidth * 0.14),
      img.naturalHeight,
      0,
      0,
      w,
      h,
    );
  }

  // Dark contrast scrim + clear jewel-case side bevel
  g.fillStyle = "rgba(0, 0, 0, 0.44)";
  g.fillRect(0, 0, w, h);

  const bevel = g.createLinearGradient(0, 0, w, 0);
  bevel.addColorStop(0, "rgba(255,255,255,0.42)");
  bevel.addColorStop(0.1, "rgba(255,255,255,0.06)");
  bevel.addColorStop(0.88, "rgba(0,0,0,0.06)");
  bevel.addColorStop(1, "rgba(255,255,255,0.28)");
  g.fillStyle = bevel;
  g.fillRect(0, 0, w, h);

  // Subtle horizontal polycarbonate ridge glints
  g.fillStyle = "rgba(255,255,255,0.12)";
  for (let y = 18; y < h - 18; y += 22) {
    g.fillRect(0, y, 4, 1);
    g.fillRect(w - 4, y, 4, 1);
  }

  // Unplayed shrink-wrap sheen
  if ((album.play_count ?? 0) === 0) {
    const sheen = g.createLinearGradient(0, 0, w, h * 0.7);
    sheen.addColorStop(0, "rgba(255,255,255,0.0)");
    sheen.addColorStop(0.45, "rgba(255,255,255,0.18)");
    sheen.addColorStop(0.55, "rgba(255,255,255,0.04)");
    sheen.addColorStop(1, "rgba(255,255,255,0.0)");
    g.fillStyle = sheen;
    g.fillRect(0, 0, w, h);
  }

  // Rotated crisp Artist + Title typography
  g.save();
  g.translate(w / 2, 0);
  g.rotate(Math.PI / 2);
  const k = w / 64;
  g.scale(k, k);
  g.textBaseline = "middle";
  g.shadowColor = "rgba(0,0,0,0.85)";
  g.shadowBlur = 4;

  const font = '"Segoe UI Variable", "Segoe UI", system-ui, sans-serif';
  let yearReserve = 0;
  let yearText = "";
  if (album.year) {
    yearText = String(album.year);
    g.font = `700 20px ${font}`;
    yearReserve = g.measureText(yearText).width + 24;
  }
  const totalLen = Math.max(80, h / k - 64 - yearReserve);
  g.font = `800 30px ${font}`;
  const artist = fitText(g, album.artist.toUpperCase(), totalLen * 0.44);
  g.fillStyle = "#ffffff";
  g.fillText(artist, 40, 1);
  const used = g.measureText(artist).width;

  g.font = `600 28px ${font}`;
  g.fillStyle = "rgba(255,255,255,0.84)";
  const title = fitText(g, album.title, Math.max(40, totalLen - used - 22));
  g.fillText(title, 40 + used + 16, 1);

  if (yearText) {
    g.save();
    g.textAlign = "right";
    g.font = `700 20px ${font}`;
    g.fillStyle = "rgba(255,255,255,0.58)";
    g.fillText(yearText, h / k - 24, 1);
    g.restore();
  }
  g.restore();

  // Playing LED indicator dot
  if (isPlaying) {
    const cx = w / 2;
    const cy = 18;
    const glow = g.createRadialGradient(cx, cy, 1, cx, cy, 12);
    glow.addColorStop(0, "rgba(74, 222, 128, 1)");
    glow.addColorStop(0.45, "rgba(34, 197, 94, 0.55)");
    glow.addColorStop(1, "rgba(34, 197, 94, 0)");
    g.fillStyle = glow;
    g.beginPath();
    g.arc(cx, cy, 12, 0, Math.PI * 2);
    g.fill();
    g.fillStyle = "#dcfce7";
    g.beginPath();
    g.arc(cx, cy, 3.5, 0, Math.PI * 2);
    g.fill();
  }
}

export function createDividerTexture(
  label: string,
  theme: ShelfLookTheme,
): THREE.CanvasTexture {
  const c = document.createElement("canvas");
  c.width = 192;
  c.height = 128;
  const g = c.getContext("2d")!;

  g.fillStyle = theme.dividerBg;
  g.fillRect(0, 0, c.width, c.height);

  // Subtle kraft fiber grain
  const rand = rng(hashString(label) + 99);
  g.fillStyle = "rgba(0,0,0,0.045)";
  for (let i = 0; i < 180; i++) {
    g.fillRect(rand() * c.width, rand() * c.height, 2 + rand() * 8, 1);
  }

  g.strokeStyle = "rgba(0,0,0,0.22)";
  g.lineWidth = 4;
  g.strokeRect(2, 2, c.width - 4, c.height - 4);

  g.fillStyle = theme.dividerInk;
  g.font = '800 48px "Segoe UI Variable", "Segoe UI", system-ui, sans-serif';
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.fillText(label.toUpperCase(), c.width / 2, c.height * 0.42);

  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  return tex;
}
