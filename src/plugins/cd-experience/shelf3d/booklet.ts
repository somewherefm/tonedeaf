// Adapted from WhiteRafalicu/spotify-reimagined (MIT License) for tonedeaf.
import { formatDurationMs } from "../../../core/format";
import type { AlbumDetail, LibraryTrack, RepeatMode } from "../../../core/types";

export type BookletTab = "tracks" | "notes";

const SIZE = 1024;
const MARGIN = 76;
const TOP = 250;
const BOTTOM = SIZE - 96;
const MAX_ROWS = 40;
const SINGLE_COLUMN = 14;
const SCROLL_ROW = 48;
const VIEW = BOTTOM - TOP;
const ROW_HIT_END = BOTTOM - 10;

const CTL_Y = 166;
const CTL_GAP = 24;
const CTL_R = SIZE - MARGIN - 30;
const CONTROLS = [
  { id: "shuffle" as const, x: CTL_R - 30 - CTL_GAP - 30 - CTL_GAP - 40 - 40 - CTL_GAP - 30, r: 28 },
  { id: "play" as const, x: CTL_R - 30 - CTL_GAP - 30 - CTL_GAP - 40, r: 38 },
  { id: "skip" as const, x: CTL_R - 30 - CTL_GAP - 30, r: 28 },
  { id: "repeat" as const, x: CTL_R, r: 28 },
];
const CONTROLS_W = SIZE - MARGIN - (CONTROLS[0].x - 30) + 20;

export type BookletControlId = (typeof CONTROLS)[number]["id"];

export interface BookletRow {
  i: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface BookletLayout {
  rows: BookletRow[];
  scrollable: boolean;
  scroll: number;
  maxScroll: number;
  rowAt: (x: number, y: number) => number;
}

export interface BookletControlsState {
  playing: boolean;
  live: boolean;
  shuffle: boolean;
  repeatMode: RepeatMode;
  activeTrackId: number | null;
  accent: string;
}

const FONT = '"Segoe UI Variable", "Segoe UI", system-ui, sans-serif';

function clamp(x: number, a: number, b: number) {
  return Math.min(b, Math.max(a, x));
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

export function controlAt(x: number, y: number): BookletControlId | null {
  for (const c of CONTROLS) {
    if (Math.hypot(x - c.x, y - CTL_Y) <= c.r + 8) return c.id;
  }
  return null;
}

export function tabAt(x: number, y: number): BookletTab | null {
  const tabY = SIZE - 56;
  if (Math.abs(y - tabY) > 28) return null;
  const cx = SIZE - MARGIN - 110;
  if (x >= cx - 72 && x <= cx + 10) return "tracks";
  if (x >= cx + 18 && x <= cx + 100) return "notes";
  return null;
}

export function bookletLayout(tracks: LibraryTrack[], scroll: number): BookletLayout {
  if (tracks.length > MAX_ROWS) {
    const maxScroll = Math.max(0, tracks.length * SCROLL_ROW - VIEW);
    const sc = clamp(scroll, 0, maxScroll);
    const first = Math.floor(sc / SCROLL_ROW);
    const last = Math.min(tracks.length - 1, Math.ceil((sc + VIEW) / SCROLL_ROW));
    const rows: BookletRow[] = [];
    for (let i = first; i <= last; i++) {
      rows.push({
        i,
        x: MARGIN,
        y: TOP + i * SCROLL_ROW - sc,
        w: SIZE - MARGIN * 2 - 18,
        h: SCROLL_ROW,
      });
    }
    return {
      rows,
      scrollable: true,
      scroll: sc,
      maxScroll,
      rowAt: (x, y) => {
        if (y < TOP || y >= ROW_HIT_END) return -1;
        for (const row of rows) {
          if (x >= row.x - 10 && x < row.x + row.w + 10 && y >= row.y && y < row.y + row.h) {
            return row.i;
          }
        }
        return -1;
      },
    };
  }

  const twoCol = tracks.length > SINGLE_COLUMN;
  const perCol = twoCol ? Math.ceil(tracks.length / 2) : tracks.length;
  const colGap = 44;
  const colW = twoCol ? (SIZE - MARGIN * 2 - colGap) / 2 : SIZE - MARGIN * 2;
  const rowH = clamp(Math.floor(VIEW / Math.max(perCol, 1)), 28, 52);
  const rows: BookletRow[] = [];
  for (let i = 0; i < tracks.length; i++) {
    const col = twoCol ? Math.floor(i / perCol) : 0;
    const r = twoCol ? i % perCol : i;
    rows.push({
      i,
      x: MARGIN + col * (colW + colGap),
      y: TOP + r * rowH,
      w: colW,
      h: rowH,
    });
  }
  return {
    rows,
    scrollable: false,
    scroll: 0,
    maxScroll: 0,
    rowAt: (x, y) => {
      if (y < TOP || y >= ROW_HIT_END) return -1;
      for (const row of rows) {
        if (x >= row.x - 8 && x < row.x + row.w + 8 && y >= row.y && y < row.y + row.h) {
          return row.i;
        }
      }
      return -1;
    },
  };
}

function drawControls(
  g: CanvasRenderingContext2D,
  ctl: BookletControlsState,
  hover: string | null,
) {
  for (const c of CONTROLS) {
    const off = c.id === "skip" && !ctl.live;
    const on =
      (c.id === "shuffle" && ctl.shuffle) ||
      (c.id === "repeat" && ctl.repeatMode !== "off");

    g.save();
    g.translate(c.x, CTL_Y);

    if (c.id === "play") {
      g.fillStyle = hover === "play" ? "#ffffff" : ctl.accent;
      g.beginPath();
      g.arc(0, 0, c.r, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = "#0e0e11";
      if (ctl.live && ctl.playing) {
        g.fillRect(-10, -13, 7, 26);
        g.fillRect(3, -13, 7, 26);
      } else {
        g.beginPath();
        g.moveTo(-7, -14);
        g.lineTo(14, 0);
        g.lineTo(-7, 14);
        g.closePath();
        g.fill();
      }
      g.restore();
      continue;
    }

    if (hover === c.id && !off) {
      g.fillStyle = "rgba(255,255,255,0.12)";
      g.beginPath();
      g.arc(0, 0, c.r, 0, Math.PI * 2);
      g.fill();
    }

    const ink = off
      ? "rgba(255,255,255,0.24)"
      : on
      ? ctl.accent
      : hover === c.id
      ? "#ffffff"
      : "rgba(255,255,255,0.78)";
    g.strokeStyle = ink;
    g.fillStyle = ink;
    g.lineWidth = 2.8;
    g.lineCap = "round";
    g.lineJoin = "round";

    if (c.id === "shuffle") {
      g.beginPath();
      g.moveTo(-11, -7);
      g.lineTo(-4, -7);
      g.lineTo(4, 7);
      g.lineTo(11, 7);
      g.moveTo(-11, 7);
      g.lineTo(-4, 7);
      g.lineTo(4, -7);
      g.lineTo(11, -7);
      g.stroke();
    } else if (c.id === "skip") {
      g.beginPath();
      g.moveTo(-8, -10);
      g.lineTo(6, 0);
      g.lineTo(-8, 10);
      g.closePath();
      g.fill();
      g.fillRect(7, -10, 3.2, 20);
    } else if (c.id === "repeat") {
      g.beginPath();
      g.moveTo(-10, 2);
      g.lineTo(-10, -7);
      g.lineTo(8, -7);
      g.stroke();
      g.beginPath();
      g.moveTo(4, -11);
      g.lineTo(9, -7);
      g.lineTo(4, -3);
      g.stroke();
      g.beginPath();
      g.moveTo(10, -2);
      g.lineTo(10, 7);
      g.lineTo(-8, 7);
      g.stroke();
      g.beginPath();
      g.moveTo(-4, 3);
      g.lineTo(-9, 7);
      g.lineTo(-4, 11);
      g.stroke();
      if (ctl.repeatMode === "one") {
        g.fillStyle = ctl.accent;
        g.beginPath();
        g.arc(9, -9, 7.5, 0, Math.PI * 2);
        g.fill();
        g.fillStyle = "#0e0e11";
        g.font = `800 11px ${FONT}`;
        g.textAlign = "center";
        g.textBaseline = "middle";
        g.fillText("1", 9, -8.5);
      }
    }
    g.restore();
  }
}

export function drawBooklet(
  canvas: HTMLCanvasElement,
  detail: AlbumDetail,
  ctl: BookletControlsState,
  opts: {
    tab: BookletTab;
    hoverRow: number;
    hoverControl: string | null;
    hoverTab: BookletTab | null;
    scroll: number;
  },
): BookletLayout {
  canvas.width = SIZE;
  canvas.height = SIZE;
  const g = canvas.getContext("2d")!;

  // Matte charcoal printed booklet stock
  const bg = g.createLinearGradient(0, 0, SIZE, SIZE);
  bg.addColorStop(0, "#17171b");
  bg.addColorStop(1, "#0f0f12");
  g.fillStyle = bg;
  g.fillRect(0, 0, SIZE, SIZE);

  // Subtle paper fiber noise
  g.fillStyle = "rgba(255,255,255,0.018)";
  for (let i = 0; i < 650; i++) {
    const x = (i * 197) % SIZE;
    const y = (i * 353) % SIZE;
    g.fillRect(x, y, 2, 1);
  }

  // Eyebrow
  g.fillStyle = "rgba(255,255,255,0.48)";
  g.font = `700 20px ${FONT}`;
  g.textBaseline = "top";
  g.textAlign = "left";
  g.fillText("ALBUM", MARGIN, 68);

  // Title & Artist
  const titleMaxW = SIZE - MARGIN * 2 - CONTROLS_W;
  g.fillStyle = "#ffffff";
  g.font = `800 50px ${FONT}`;
  g.fillText(fitText(g, detail.album.title.toUpperCase(), titleMaxW), MARGIN, 102);

  g.fillStyle = "rgba(255,255,255,0.72)";
  g.font = `600 26px ${FONT}`;
  g.fillText(fitText(g, detail.album.artist, titleMaxW), MARGIN, 168);

  drawControls(g, ctl, opts.hoverControl);

  // Thin rule
  g.fillStyle = "rgba(255,255,255,0.12)";
  g.fillRect(MARGIN, TOP - 20, SIZE - MARGIN * 2, 2);

  const layout = bookletLayout(detail.tracks, opts.scroll);

  if (opts.tab === "tracks") {
    g.save();
    g.beginPath();
    g.rect(0, TOP - 4, SIZE, VIEW + 8);
    g.clip();

    for (const row of layout.rows) {
      const tr = detail.tracks[row.i];
      const isActive = ctl.activeTrackId !== null && tr.id === ctl.activeTrackId;
      const isHover = opts.hoverRow === row.i;

      if (isHover || isActive) {
        g.fillStyle = isActive ? "rgba(255,255,255,0.10)" : "rgba(255,255,255,0.06)";
        g.beginPath();
        g.roundRect(row.x - 10, row.y + 2, row.w + 20, row.h - 4, 8);
        g.fill();
      }

      const midY = row.y + row.h / 2;
      g.textBaseline = "middle";
      g.textAlign = "right";
      g.fillStyle = isActive ? ctl.accent : "rgba(255,255,255,0.42)";
      g.font = `600 22px ${FONT}`;
      g.fillText(String(tr.track_number ?? row.i + 1), row.x + 28, midY);

      g.textAlign = "left";
      g.fillStyle = isActive ? ctl.accent : "#f4f4f5";
      g.font = `${isActive ? "700" : "500"} 23px ${FONT}`;
      const maxTitleW = row.w - 118;
      g.fillText(fitText(g, tr.title, maxTitleW), row.x + 44, midY);

      g.textAlign = "right";
      g.fillStyle = "rgba(255,255,255,0.48)";
      g.font = `500 20px ${FONT}`;
      g.fillText(formatDurationMs(tr.duration_ms), row.x + row.w - 4, midY);
    }

    if (layout.scrollable && layout.maxScroll > 0) {
      const barH = Math.max(40, (VIEW / (layout.maxScroll + VIEW)) * VIEW);
      const barY = TOP + (layout.scroll / layout.maxScroll) * (VIEW - barH);
      g.fillStyle = "rgba(255,255,255,0.28)";
      g.beginPath();
      g.roundRect(SIZE - MARGIN - 6, barY, 6, barH, 3);
      g.fill();
    }
    g.restore();
  } else {
    const first = detail.tracks[0];
    const lines: [string, string][] = [
      ["Album", detail.album.title],
      ["Artist", detail.album.artist],
      ["Year", detail.album.year ? String(detail.album.year) : "Unknown"],
      ["Tracks", `${detail.tracks.length}`],
      ["Duration", formatDurationMs(detail.album.total_duration_ms)],
      ["Format", first ? `${first.codec.toUpperCase()}${first.sample_rate ? ` · ${(first.sample_rate / 1000).toFixed(1)} kHz` : ""}` : "—"],
      ["Genre", first?.genre || "—"],
      ["Plays", String(detail.album.play_count ?? 0)],
      ["Source", detail.album.source_kind === "gdrive" ? "Google Drive" : "Local Library"],
    ];

    let y = TOP + 22;
    for (const [k, v] of lines) {
      g.textAlign = "left";
      g.textBaseline = "top";
      g.fillStyle = "rgba(255,255,255,0.45)";
      g.font = `700 18px ${FONT}`;
      g.fillText(k.toUpperCase(), MARGIN, y);

      g.fillStyle = "#f4f4f5";
      g.font = `500 26px ${FONT}`;
      g.fillText(fitText(g, v, SIZE - MARGIN * 2 - 200), MARGIN + 190, y - 4);
      y += 62;
    }
  }

  // Footer summary & page tabs
  const footY = SIZE - 56;
  g.textAlign = "left";
  g.textBaseline = "middle";
  g.fillStyle = "rgba(255,255,255,0.45)";
  g.font = `500 20px ${FONT}`;
  g.fillText(
    `${detail.tracks.length} track${detail.tracks.length === 1 ? "" : "s"} · ${formatDurationMs(detail.album.total_duration_ms)}`,
    MARGIN,
    footY,
  );

  const cx = SIZE - MARGIN - 110;
  for (const [id, label, x, w] of [
    ["tracks", "Tracks", cx - 72, 82],
    ["notes", "Notes", cx + 18, 82],
  ] as const) {
    const active = opts.tab === id;
    const hovered = opts.hoverTab === id;
    g.fillStyle = active
      ? "rgba(255,255,255,0.16)"
      : hovered
      ? "rgba(255,255,255,0.08)"
      : "transparent";
    g.beginPath();
    g.roundRect(x, footY - 22, w, 44, 22);
    g.fill();
    g.fillStyle = active ? "#ffffff" : "rgba(255,255,255,0.58)";
    g.font = `${active ? "700" : "500"} 21px ${FONT}`;
    g.textAlign = "center";
    g.fillText(label, x + w / 2, footY);
  }

  return layout;
}
