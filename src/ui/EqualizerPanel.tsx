import {
  Activity,
  BookmarkPlus,
  ClipboardPaste,
  Copy,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { usePlayerStore } from "../core/playerStore";
import type { EqChannel, EqFilterType, ParametricBand } from "../core/types";
import { CustomSelect, Slider } from "./CustomControls";
import { SignalPathCard } from "./SignalPathCard";

const BAND_LABELS = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
const MAX_PARAMETRIC_BANDS = 32;

export const EQ_BUILTIN_PRESETS: Record<string, number[]> = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  Acoustic: [3, 2, 1, 0, 1, 1, 2, 3, 2, 1],
  "Bass Boost": [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
  "Bass Reducer": [-5, -4, -3, -1, 0, 0, 0, 0, 0, 0],
  Classical: [4, 3, 2, 1, -1, -1, 0, 2, 3, 4],
  Dance: [5, 4, 2, 0, 0, 2, 3, 3, 2, 1],
  Deep: [5, 4, 2, 1, 2, 1, -1, -2, -2, -3],
  Electronic: [4, 3, 1, 0, -1, 1, 2, 3, 4, 4],
  "Hip-Hop": [5, 4, 2, 2, -1, -1, 1, 0, 2, 3],
  Jazz: [3, 2, 1, 2, -1, -1, 0, 1, 2, 3],
  "Late Night": [2, 1, 0, -1, 0, 1, 2, 1, -1, -2],
  Pop: [-1, 1, 3, 4, 3, 0, -1, -1, 1, 2],
  "R&B": [3, 5, 4, 1, -1, -1, 2, 2, 3, 2],
  Rock: [4, 3, 1, -1, -1, 0, 2, 3, 4, 4],
  "Treble Boost": [0, 0, 0, 0, 0, 1, 2, 4, 5, 6],
  Vocal: [-2, -1, 0, 2, 4, 4, 3, 1, 0, -1],
};

const FILTER_TYPE_OPTIONS: { value: EqFilterType; label: string }[] = [
  { value: "peaking", label: "PK" },
  { value: "low_shelf", label: "LS" },
  { value: "high_shelf", label: "HS" },
  { value: "low_pass", label: "LP" },
  { value: "high_pass", label: "HP" },
  { value: "band_pass", label: "BP" },
];

const CHANNEL_OPTIONS: { value: EqChannel; label: string }[] = [
  { value: "stereo", label: "L+R" },
  { value: "left", label: "L" },
  { value: "right", label: "R" },
];

function filterUsesGain(ft: EqFilterType): boolean {
  return ft === "peaking" || ft === "low_shelf" || ft === "high_shelf";
}

function buildGraphicCurvePath(
  gains: number[],
  width: number,
  height: number,
): { line: string; area: string } {
  const padX = 12;
  const padY = 8;
  const innerW = width - padX * 2;
  const innerH = height - padY * 2;
  const pts = BAND_LABELS.map((_, idx) => {
    const x = padX + (idx / (BAND_LABELS.length - 1)) * innerW;
    const g = Math.max(-12, Math.min(12, gains[idx] ?? 0));
    const y = padY + ((12 - g) / 24) * innerH;
    return [x, y] as const;
  });

  if (pts.length === 0) return { line: "", area: "" };

  let line = `M ${pts[0][0].toFixed(1)} ${pts[0][1].toFixed(1)}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const [x0, y0] = pts[i];
    const [x1, y1] = pts[i + 1];
    const mx = ((x0 + x1) / 2).toFixed(1);
    line += ` C ${mx} ${y0.toFixed(1)}, ${mx} ${y1.toFixed(1)}, ${x1.toFixed(1)} ${y1.toFixed(1)}`;
  }

  const baseY = (padY + innerH / 2).toFixed(1);
  const area = `${line} L ${pts[pts.length - 1][0].toFixed(1)} ${baseY} L ${pts[0][0].toFixed(1)} ${baseY} Z`;
  return { line, area };
}

/** True RBJ biquad magnitude response (dB) at frequency f. */
function biquadMagnitudeDb(band: ParametricBand, f: number, fs = 48000): number {
  if (!band.enabled) return 0;
  if (filterUsesGain(band.filter_type) && Math.abs(band.gain_db) < 0.01) return 0;

  const fc = Math.max(10, Math.min(fs * 0.45, band.freq_hz));
  const q = Math.max(0.1, Math.min(18, band.q));
  const A = Math.pow(10, Math.max(-24, Math.min(24, band.gain_db)) / 40);
  const w0 = (2 * Math.PI * fc) / fs;
  const sinW0 = Math.sin(w0);
  const cosW0 = Math.cos(w0);
  const alpha = sinW0 / (2 * q);

  let b0 = 1, b1 = 0, b2 = 0, a0 = 1, a1 = 0, a2 = 0;
  switch (band.filter_type) {
    case "peaking":
      b0 = 1 + alpha * A;
      b1 = -2 * cosW0;
      b2 = 1 - alpha * A;
      a0 = 1 + alpha / A;
      a1 = -2 * cosW0;
      a2 = 1 - alpha / A;
      break;
    case "low_shelf": {
      const t = 2 * Math.sqrt(A) * alpha;
      b0 = A * (A + 1 - (A - 1) * cosW0 + t);
      b1 = 2 * A * (A - 1 - (A + 1) * cosW0);
      b2 = A * (A + 1 - (A - 1) * cosW0 - t);
      a0 = A + 1 + (A - 1) * cosW0 + t;
      a1 = -2 * (A - 1 + (A + 1) * cosW0);
      a2 = A + 1 + (A - 1) * cosW0 - t;
      break;
    }
    case "high_shelf": {
      const t = 2 * Math.sqrt(A) * alpha;
      b0 = A * (A + 1 + (A - 1) * cosW0 + t);
      b1 = -2 * A * (A - 1 + (A + 1) * cosW0);
      b2 = A * (A + 1 + (A - 1) * cosW0 - t);
      a0 = A + 1 - (A - 1) * cosW0 + t;
      a1 = 2 * (A - 1 - (A + 1) * cosW0);
      a2 = A + 1 - (A - 1) * cosW0 - t;
      break;
    }
    case "low_pass":
      b0 = (1 - cosW0) * 0.5;
      b1 = 1 - cosW0;
      b2 = (1 - cosW0) * 0.5;
      a0 = 1 + alpha;
      a1 = -2 * cosW0;
      a2 = 1 - alpha;
      break;
    case "high_pass":
      b0 = (1 + cosW0) * 0.5;
      b1 = -(1 + cosW0);
      b2 = (1 + cosW0) * 0.5;
      a0 = 1 + alpha;
      a1 = -2 * cosW0;
      a2 = 1 - alpha;
      break;
    case "band_pass":
      b0 = alpha;
      b1 = 0;
      b2 = -alpha;
      a0 = 1 + alpha;
      a1 = -2 * cosW0;
      a2 = 1 - alpha;
      break;
  }

  b0 /= a0;
  b1 /= a0;
  b2 /= a0;
  a1 /= a0;
  a2 /= a0;

  const w = (2 * Math.PI * f) / fs;
  const cw = Math.cos(w);
  const sw = Math.sin(w);
  const c2w = Math.cos(2 * w);
  const s2w = Math.sin(2 * w);

  const numRe = b0 + b1 * cw + b2 * c2w;
  const numIm = -(b1 * sw + b2 * s2w);
  const denRe = 1 + a1 * cw + a2 * c2w;
  const denIm = -(a1 * sw + a2 * s2w);

  const magSq = (numRe * numRe + numIm * numIm) / Math.max(1e-12, denRe * denRe + denIm * denIm);
  return 10 * Math.log10(Math.max(1e-12, magSq));
}

function buildParametricCurvePath(
  bands: ParametricBand[],
  preampDb: number,
  width: number,
  height: number,
): { line: string; area: string } {
  const padX = 12;
  const padY = 8;
  const innerW = width - padX * 2;
  const innerH = height - padY * 2;
  const steps = 96;
  const fMin = 20;
  const fMax = 20000;
  const logSpan = Math.log10(fMax / fMin);

  const pts: [number, number][] = [];
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const freq = fMin * Math.pow(10, t * logSpan);
    let totalDb = preampDb;
    for (const b of bands) {
      totalDb += biquadMagnitudeDb(b, freq);
    }
    const clamped = Math.max(-18, Math.min(18, totalDb));
    const x = padX + t * innerW;
    const y = padY + ((18 - clamped) / 36) * innerH;
    pts.push([x, y]);
  }

  let line = `M ${pts[0][0].toFixed(1)} ${pts[0][1].toFixed(1)}`;
  for (let i = 1; i < pts.length; i++) {
    line += ` L ${pts[i][0].toFixed(1)} ${pts[i][1].toFixed(1)}`;
  }
  const baseY = (padY + innerH / 2).toFixed(1);
  const area = `${line} L ${pts[pts.length - 1][0].toFixed(1)} ${baseY} L ${pts[0][0].toFixed(1)} ${baseY} Z`;
  return { line, area };
}

function formatAutoEqExport(name: string, preampDb: number, bands: ParametricBand[]): string {
  const tokenMap: Record<EqFilterType, string> = {
    peaking: "PK",
    low_shelf: "LSC",
    high_shelf: "HSC",
    low_pass: "LP",
    high_pass: "HP",
    band_pass: "BP",
  };
  const lines = [`# ${name || "tonedeaf Parametric EQ"}`, `Preamp: ${preampDb.toFixed(1)} dB`];
  bands.forEach((b, idx) => {
    const st = b.enabled ? "ON" : "OFF";
    const ft = tokenMap[b.filter_type];
    if (filterUsesGain(b.filter_type)) {
      lines.push(
        `Filter ${idx + 1}: ${st} ${ft} Fc ${b.freq_hz.toFixed(1)} Hz Gain ${b.gain_db.toFixed(1)} dB Q ${b.q.toFixed(2)}`,
      );
    } else {
      lines.push(`Filter ${idx + 1}: ${st} ${ft} Fc ${b.freq_hz.toFixed(1)} Hz Q ${b.q.toFixed(2)}`);
    }
  });
  return lines.join("\n");
}

interface EqualizerPanelProps {
  compact?: boolean;
  onClose?: () => void;
}

export function EqualizerPanel({ compact = false, onClose }: EqualizerPanelProps) {
  const eqEnabled = usePlayerStore((s) => s.eqEnabled);
  const eqGains = usePlayerStore((s) => s.eqGains);
  const eqPreset = usePlayerStore((s) => s.eqPreset);
  const eqDeviceLabel = usePlayerStore((s) => s.eqDeviceLabel);
  const eqCustomPresets = usePlayerStore((s) => s.eqCustomPresets);
  const audiophileMode = usePlayerStore((s) => s.audiophileMode);
  const eqMode = usePlayerStore((s) => s.eqMode);
  const eqPreampDb = usePlayerStore((s) => s.eqPreampDb);
  const parametricBands = usePlayerStore((s) => s.parametricBands);
  const parametricPreset = usePlayerStore((s) => s.parametricPreset);
  const customParametricPresets = usePlayerStore((s) => s.customParametricPresets);
  const autoeqPresets = usePlayerStore((s) => s.autoeqPresets);
  const autoeqSearchResults = usePlayerStore((s) => s.autoeqSearchResults);
  const autoeqTotalIndexed = usePlayerStore((s) => s.autoeqTotalIndexed);
  const autoeqSearching = usePlayerStore((s) => s.autoeqSearching);
  const autoeqStaleWarning = usePlayerStore((s) => s.autoeqStaleWarning);
  const autoeqFetchingPath = usePlayerStore((s) => s.autoeqFetchingPath);

  const setEq = usePlayerStore((s) => s.setEq);
  const saveEqPreset = usePlayerStore((s) => s.saveEqPreset);
  const deleteEqPreset = usePlayerStore((s) => s.deleteEqPreset);
  const setEqMode = usePlayerStore((s) => s.setEqMode);
  const setParametricEq = usePlayerStore((s) => s.setParametricEq);
  const saveParametricPreset = usePlayerStore((s) => s.saveParametricPreset);
  const deleteParametricPreset = usePlayerStore((s) => s.deleteParametricPreset);
  const loadAutoEqPresets = usePlayerStore((s) => s.loadAutoEqPresets);
  const importAutoEqFile = usePlayerStore((s) => s.importAutoEqFile);
  const importAutoEqText = usePlayerStore((s) => s.importAutoEqText);
  const searchAutoEqDb = usePlayerStore((s) => s.searchAutoEqDb);
  const applyAutoEqEntry = usePlayerStore((s) => s.applyAutoEqEntry);

  const [savingPreset, setSavingPreset] = useState(false);
  const [presetName, setPresetName] = useState("");
  const [showPasteBox, setShowPasteBox] = useState(false);
  const [pasteDraft, setPasteDraft] = useState("");
  const [pasteName, setPasteName] = useState("");
  const [showAutoEqSearch, setShowAutoEqSearch] = useState(false);
  const [autoeqQuery, setAutoeqQuery] = useState("");
  const [feedback, setFeedback] = useState<{ kind: "ok" | "warn" | "err"; text: string } | null>(
    null,
  );
  const [showSignalPathInCompact, setShowSignalPathInCompact] = useState(false);
  const [cellDrafts, setCellDrafts] = useState<Record<string, string>>({});

  const commitBandCell = (
    idx: number,
    field: "freq_hz" | "gain_db" | "q",
    raw: string,
  ) => {
    const key = `${idx}:${field}`;
    setCellDrafts((prev) => {
      if (!(key in prev)) return prev;
      const next = { ...prev };
      delete next[key];
      return next;
    });
    const v = Number(raw);
    if (!Number.isFinite(v)) return;
    if (field === "freq_hz") {
      updateBand(idx, { freq_hz: Math.max(10, Math.min(22000, v)) });
    } else if (field === "gain_db") {
      updateBand(idx, { gain_db: Math.max(-24, Math.min(24, Number(v.toFixed(1)))) });
    } else {
      updateBand(idx, { q: Math.max(0.1, Math.min(18, Number(v.toFixed(2)))) });
    }
  };

  useEffect(() => {
    if (audiophileMode && autoeqPresets.length === 0) {
      void loadAutoEqPresets();
    }
  }, [audiophileMode, autoeqPresets.length, loadAutoEqPresets]);

  const effectiveMode = audiophileMode ? eqMode : "graphic";
  const svgHeight = compact ? 56 : 78;

  const graphicCurve = useMemo(
    () => buildGraphicCurvePath(eqGains, 420, svgHeight),
    [eqGains, svgHeight],
  );
  const parametricCurve = useMemo(
    () => buildParametricCurvePath(parametricBands, eqPreampDb, 420, svgHeight),
    [parametricBands, eqPreampDb, svgHeight],
  );

  const isCustomSaved = eqPreset in eqCustomPresets;
  const isCustomUnsaved = !(eqPreset in EQ_BUILTIN_PRESETS) && !isCustomSaved;
  const customPresetNames = Object.keys(eqCustomPresets);

  const isCustomParamSaved = parametricPreset in customParametricPresets;
  const builtinParamMap = useMemo(
    () => new Map(autoeqPresets.map((p) => [p.name, p])),
    [autoeqPresets],
  );
  const customParamNames = Object.keys(customParametricPresets);

  const applyAutoHeadroom = () => {
    const maxBoost = parametricBands.reduce((acc, b) => {
      if (!b.enabled || !filterUsesGain(b.filter_type)) return acc;
      return Math.max(acc, b.gain_db);
    }, 0);
    const recommended = maxBoost > 0 ? Number((-maxBoost).toFixed(1)) : 0;
    void setParametricEq(eqEnabled, recommended, parametricBands, parametricPreset);
  };

  const updateBand = (idx: number, patch: Partial<ParametricBand>) => {
    const next = parametricBands.map((b, i) => (i === idx ? { ...b, ...patch } : b));
    void setParametricEq(true, eqPreampDb, next, "Custom");
  };

  const addBand = () => {
    if (parametricBands.length >= MAX_PARAMETRIC_BANDS) return;
    const next: ParametricBand[] = [
      ...parametricBands,
      {
        enabled: true,
        filter_type: "peaking",
        freq_hz: 1000,
        gain_db: 0,
        q: 1.4,
        channel: "stereo",
      },
    ];
    void setParametricEq(eqEnabled, eqPreampDb, next, "Custom");
  };

  const removeBand = (idx: number) => {
    const next = parametricBands.filter((_, i) => i !== idx);
    void setParametricEq(eqEnabled, eqPreampDb, next, "Custom");
  };

  const handleCopyAutoEq = async () => {
    const text = formatAutoEqExport(parametricPreset, eqPreampDb, parametricBands);
    try {
      await navigator.clipboard.writeText(text);
      setFeedback({ kind: "ok", text: "Copied AutoEq preset to clipboard." });
    } catch {
      setFeedback({ kind: "err", text: "Could not access clipboard." });
    }
  };

  return (
    <div className="space-y-3">
      {/* Header row */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2.5">
          <h3 className="text-sm font-semibold">Equalizer</h3>
          <label className="flex cursor-pointer items-center gap-1.5 text-xs">
            <input
              type="checkbox"
              checked={eqEnabled}
              onChange={(e) => {
                if (effectiveMode === "parametric") {
                  void setParametricEq(
                    e.target.checked,
                    eqPreampDb,
                    parametricBands,
                    parametricPreset,
                  );
                } else {
                  void setEq(e.target.checked, eqGains, eqPreset);
                }
              }}
              className="h-3.5 w-3.5 accent-[var(--accent)]"
            />
            <span style={{ color: eqEnabled ? "var(--accent)" : "var(--text-secondary)" }}>
              {eqEnabled ? "Active" : "Bypassed"}
            </span>
          </label>
          <span
            className="max-w-[140px] truncate rounded px-1.5 py-0.5 text-[10px]"
            style={{
              backgroundColor: "var(--bg-sidebar)",
              color: "var(--text-secondary)",
            }}
            title={`Device profile: ${eqDeviceLabel}`}
          >
            {eqDeviceLabel}
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          {compact && audiophileMode && (
            <button
              type="button"
              onClick={() => setShowSignalPathInCompact((v) => !v)}
              className="cursor-pointer rounded p-1.5 opacity-75 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
              style={{
                color: showSignalPathInCompact ? "var(--accent)" : "var(--text-secondary)",
              }}
              title="Toggle Signal Path"
              aria-label="Toggle Signal Path"
            >
              <Activity className="h-3.5 w-3.5" />
            </button>
          )}

          {effectiveMode === "graphic" && (
            <>
              <CustomSelect
                value={eqPreset}
                align="right"
                ariaLabel="Equalizer preset"
                className="w-36"
                options={[
                  ...Object.keys(EQ_BUILTIN_PRESETS).map((name) => ({ value: name, label: name })),
                  ...customPresetNames.map((name) => ({
                    value: name,
                    label: `${name} ★`,
                  })),
                  ...(isCustomUnsaved ? [{ value: "Custom", label: "Custom" }] : []),
                ]}
                onChange={(name) => {
                  const next = EQ_BUILTIN_PRESETS[name] ?? eqCustomPresets[name] ?? eqGains;
                  void setEq(true, [...next], name);
                }}
              />

              <button
                type="button"
                onClick={() => {
                  setPresetName("");
                  setSavingPreset((v) => !v);
                }}
                className="cursor-pointer rounded p-1.5 opacity-70 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
                title="Save current curve as custom preset"
              >
                <BookmarkPlus className="h-3.5 w-3.5" />
              </button>

              {isCustomSaved && (
                <button
                  type="button"
                  onClick={() => void deleteEqPreset(eqPreset)}
                  className="cursor-pointer rounded p-1.5 opacity-70 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
                  title={`Delete custom preset "${eqPreset}"`}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              )}

              <button
                type="button"
                onClick={() => void setEq(eqEnabled, [...EQ_BUILTIN_PRESETS.Flat], "Flat")}
                className="cursor-pointer rounded p-1.5 opacity-70 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
                title="Reset Flat"
              >
                <RotateCcw className="h-3.5 w-3.5" />
              </button>
            </>
          )}

          {onClose && (
            <button
              type="button"
              onClick={onClose}
              className="cursor-pointer rounded p-1.5 opacity-70 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
              title="Close Equalizer"
            >
              <X className="h-4 w-4" />
            </button>
          )}
        </div>
      </div>

      {/* Mode tabs (only visible in Audiophile Mode) */}
      {audiophileMode && (
        <div
          className="inline-flex rounded-lg border p-0.5 text-xs"
          style={{
            backgroundColor: "var(--bg-canvas)",
            borderColor: "var(--border-subtle)",
          }}
        >
          {(
            [
              { id: "graphic", label: "Graphic (10-band)" },
              { id: "parametric", label: "Parametric / AutoEq" },
            ] as const
          ).map((m) => {
            const active = eqMode === m.id;
            return (
              <button
                key={m.id}
                type="button"
                onClick={() => {
                  setFeedback(null);
                  void setEqMode(m.id);
                }}
                className="cursor-pointer rounded-md px-2.5 py-1 font-medium transition-colors"
                style={{
                  backgroundColor: active ? "var(--accent)" : "transparent",
                  color: active ? "var(--accent-foreground)" : "var(--text-secondary)",
                }}
              >
                {m.label}
              </button>
            );
          })}
        </div>
      )}

      {/* Save custom preset form */}
      {savingPreset && (
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            const trimmed = presetName.trim();
            if (!trimmed) return;
            const collidesBuiltin =
              effectiveMode === "parametric"
                ? autoeqPresets.some((p) => p.name.toLowerCase() === trimmed.toLowerCase())
                : Object.keys(EQ_BUILTIN_PRESETS).some(
                    (k) => k.toLowerCase() === trimmed.toLowerCase(),
                  );
            if (collidesBuiltin) {
              setFeedback({
                kind: "warn",
                text: `"${trimmed}" matches a built-in preset name. Please choose a different name.`,
              });
              return;
            }
            if (effectiveMode === "parametric") {
              await saveParametricPreset(trimmed, eqPreampDb, parametricBands);
            } else {
              await saveEqPreset(trimmed, eqGains);
              await setEq(true, eqGains, trimmed);
            }
            setSavingPreset(false);
          }}
          className="flex items-center gap-2"
        >
          <input
            type="text"
            autoFocus
            value={presetName}
            onChange={(e) => setPresetName(e.target.value)}
            placeholder="Custom preset name..."
            className="flex-1 rounded-lg border px-2.5 py-1 text-xs outline-none"
            style={{
              backgroundColor: "var(--bg-canvas)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          />
          <button
            type="submit"
            className="cursor-pointer rounded-lg px-2.5 py-1 text-xs font-medium"
            style={{
              backgroundColor: "var(--accent)",
              color: "var(--accent-foreground)",
            }}
          >
            Save
          </button>
        </form>
      )}

      {/* Feedback banner */}
      {feedback && (
        <div
          className="flex items-center justify-between gap-2 rounded-lg border px-2.5 py-1.5 text-[11px]"
          style={{
            borderColor:
              feedback.kind === "err"
                ? "var(--status-error)"
                : feedback.kind === "warn"
                  ? "var(--status-warning)"
                  : "var(--border-subtle)",
            color:
              feedback.kind === "err"
                ? "var(--status-error)"
                : feedback.kind === "warn"
                  ? "var(--status-warning)"
                  : "var(--text-secondary)",
          }}
        >
          <span>{feedback.text}</span>
          <button
            type="button"
            onClick={() => setFeedback(null)}
            className="cursor-pointer opacity-70 hover:opacity-100"
          >
            <X className="h-3 w-3" />
          </button>
        </div>
      )}

      {/* Live SVG frequency response curve */}
      <div
        className="overflow-hidden rounded-lg border px-2 py-1"
        style={{
          backgroundColor: "var(--bg-canvas)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <svg viewBox={`0 0 420 ${svgHeight}`} className="h-auto w-full" preserveAspectRatio="none">
          <line
            x1="12"
            y1={svgHeight / 2}
            x2="408"
            y2={svgHeight / 2}
            stroke="var(--border-subtle)"
            strokeDasharray="3 3"
          />
          <path
            d={effectiveMode === "parametric" ? parametricCurve.area : graphicCurve.area}
            fill="var(--accent)"
            fillOpacity={eqEnabled ? 0.16 : 0.06}
          />
          <path
            d={effectiveMode === "parametric" ? parametricCurve.line : graphicCurve.line}
            fill="none"
            stroke={eqEnabled ? "var(--accent)" : "var(--text-secondary)"}
            strokeWidth="2"
            strokeLinecap="round"
          />
        </svg>
      </div>

      {/* Graphic 10-band UI */}
      {effectiveMode === "graphic" ? (
        <>
          <div className="grid grid-cols-10 gap-1.5 pt-1">
            {BAND_LABELS.map((label, idx) => {
              const val = eqGains[idx] ?? 0;
              return (
                <div key={label} className="flex flex-col items-center gap-1">
                  <span
                    className="text-[10px] tabular-nums"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {val > 0 ? `+${val.toFixed(0)}` : val.toFixed(0)}
                  </span>

                  <div
                    className={`flex items-center justify-center ${compact ? "h-24" : "h-28"}`}
                    onDoubleClick={() => {
                      const next = [...eqGains];
                      next[idx] = 0;
                      void setEq(true, next, "Custom");
                    }}
                    title="Double-click to reset band to 0 dB"
                  >
                    <Slider
                      vertical
                      min={-12}
                      max={12}
                      step={0.5}
                      value={val}
                      alwaysShowThumb
                      ariaLabel={`${label} Hz gain`}
                      onChange={(nextVal) => {
                        const next = [...eqGains];
                        next[idx] = nextVal;
                        void setEq(true, next, "Custom");
                      }}
                    />
                  </div>

                  <span
                    className="text-[10px] font-medium"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {label}
                  </span>
                </div>
              );
            })}
          </div>

          {customPresetNames.length > 0 && (
            <div
              className="flex flex-wrap items-center gap-1.5 border-t pt-2.5"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <span
                className="text-[10px] font-semibold uppercase tracking-wider"
                style={{ color: "var(--text-secondary)" }}
              >
                Saved:
              </span>
              {customPresetNames.map((name) => {
                const active = eqPreset === name;
                return (
                  <div
                    key={name}
                    className="inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px]"
                    style={{
                      backgroundColor: active ? "var(--accent-soft)" : "var(--bg-canvas)",
                      borderColor: active ? "var(--accent)" : "var(--border-subtle)",
                      color: active ? "var(--accent)" : "var(--text-primary)",
                    }}
                  >
                    <button
                      type="button"
                      onClick={() => void setEq(true, [...eqCustomPresets[name]], name)}
                      className="cursor-pointer font-medium"
                    >
                      {name}
                    </button>
                    <button
                      type="button"
                      onClick={() => void deleteEqPreset(name)}
                      className="cursor-pointer opacity-60 hover:opacity-100"
                      title={`Delete ${name}`}
                    >
                      <X className="h-2.5 w-2.5" />
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </>
      ) : (
        /* Parametric / AutoEq UI */
        <div className="space-y-3">
          {/* Preset + AutoEq actions bar */}
          <div className="flex flex-wrap items-center gap-1.5">
            <CustomSelect
              value={parametricPreset}
              ariaLabel="Parametric / AutoEq preset"
              className="min-w-[180px] flex-1"
              options={[
                ...autoeqPresets.map((p) => ({
                  value: p.name,
                  label: `${p.name} · ${p.category}`,
                })),
                ...customParamNames.map((name) => ({
                  value: name,
                  label: `${name} ★`,
                })),
                ...(!builtinParamMap.has(parametricPreset) && !isCustomParamSaved
                  ? [{ value: parametricPreset, label: parametricPreset }]
                  : []),
              ]}
              onChange={(name) => {
                const builtin = builtinParamMap.get(name);
                if (builtin) {
                  setFeedback(null);
                  void setParametricEq(true, builtin.preamp_db, [...builtin.bands], builtin.name);
                  return;
                }
                const saved = customParametricPresets[name];
                if (saved) {
                  setFeedback(null);
                  void setParametricEq(true, saved.preamp_db, [...saved.bands], name);
                }
              }}
            />
            <button
              type="button"
              onClick={() => {
                setFeedback(null);
                const next = !showAutoEqSearch;
                setShowAutoEqSearch(next);
                if (next && autoeqSearchResults.length === 0) {
                  void searchAutoEqDb(autoeqQuery, false);
                }
              }}
              className="inline-flex cursor-pointer items-center gap-1 rounded-lg border px-2 py-1 text-[11px] font-medium hover:bg-[var(--bg-surface-hover)]"
              style={{
                borderColor: showAutoEqSearch ? "var(--accent)" : "var(--border-subtle)",
                color: showAutoEqSearch ? "var(--accent)" : "var(--text-primary)",
              }}
              title="Search full AutoEq IEM & headphone database"
            >
              <Search className="h-3 w-3" />
              AutoEq DB
            </button>
            <button
              type="button"
              onClick={async () => {
                setFeedback(null);
                try {
                  const res = await importAutoEqFile();
                  if (!res) return;
                  if (res.warnings.length > 0) {
                    setFeedback({
                      kind: "warn",
                      text: `Imported "${res.name}" (${res.bands.length} bands). ${res.warnings[0]}`,
                    });
                  } else {
                    setFeedback({
                      kind: "ok",
                      text: `Imported "${res.name}" (${res.bands.length} bands, Preamp ${res.preamp_db.toFixed(1)} dB).`,
                    });
                  }
                } catch (err) {
                  setFeedback({ kind: "err", text: String(err) });
                }
              }}
              className="inline-flex cursor-pointer items-center gap-1 rounded-lg border px-2 py-1 text-[11px] font-medium hover:bg-[var(--bg-surface-hover)]"
              style={{ borderColor: "var(--border-subtle)" }}
              title="Import AutoEq / squig.link .txt file"
            >
              <Upload className="h-3 w-3" />
              Import .txt
            </button>
            <button
              type="button"
              onClick={() => {
                setFeedback(null);
                setShowPasteBox((v) => !v);
              }}
              className="inline-flex cursor-pointer items-center gap-1 rounded-lg border px-2 py-1 text-[11px] font-medium hover:bg-[var(--bg-surface-hover)]"
              style={{ borderColor: "var(--border-subtle)" }}
              title="Paste AutoEq / Equalizer APO text"
            >
              <ClipboardPaste className="h-3 w-3" />
              Paste
            </button>
            <button
              type="button"
              onClick={() => void handleCopyAutoEq()}
              className="cursor-pointer rounded p-1.5 opacity-75 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
              title="Copy preset as AutoEq .txt"
            >
              <Copy className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => {
                setPresetName("");
                setSavingPreset((v) => !v);
              }}
              className="cursor-pointer rounded p-1.5 opacity-75 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
              title="Save custom parametric preset"
            >
              <BookmarkPlus className="h-3.5 w-3.5" />
            </button>
            {isCustomParamSaved && (
              <button
                type="button"
                onClick={() => void deleteParametricPreset(parametricPreset)}
                className="cursor-pointer rounded p-1.5 opacity-75 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
                title={`Delete "${parametricPreset}"`}
              >
                <Trash2 className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          {/* Searchable AutoEq DB drawer */}
          {showAutoEqSearch && (
            <div
              className="space-y-2 rounded-lg border p-2.5 text-xs"
              style={{
                backgroundColor: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void searchAutoEqDb(autoeqQuery, false);
                }}
                className="flex items-center gap-1.5"
              >
                <input
                  type="text"
                  value={autoeqQuery}
                  onChange={(e) => setAutoeqQuery(e.target.value)}
                  placeholder="Search IEM or headphone (e.g. Moondrop Chu, HD 600)..."
                  className="min-w-0 flex-1 rounded border px-2 py-1 text-xs outline-none"
                  style={{
                    backgroundColor: "var(--bg-surface)",
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-primary)",
                  }}
                />
                <button
                  type="submit"
                  disabled={autoeqSearching}
                  className="cursor-pointer rounded px-2.5 py-1 text-[11px] font-medium disabled:opacity-50"
                  style={{
                    backgroundColor: "var(--accent)",
                    color: "var(--accent-foreground)",
                  }}
                >
                  {autoeqSearching ? "..." : "Search"}
                </button>
                <button
                  type="button"
                  disabled={autoeqSearching}
                  onClick={() => void searchAutoEqDb(autoeqQuery, true)}
                  className="cursor-pointer rounded border p-1 opacity-75 hover:bg-[var(--bg-surface-hover)] hover:opacity-100 disabled:opacity-40"
                  style={{ borderColor: "var(--border-subtle)" }}
                  title="Refresh AutoEq index from GitHub"
                  aria-label="Refresh AutoEq index"
                >
                  <RefreshCw className={`h-3 w-3 ${autoeqSearching ? "animate-spin" : ""}`} />
                </button>
              </form>

              <div className="flex items-center justify-between text-[10px]" style={{ color: "var(--text-secondary)" }}>
                <span>
                  {autoeqTotalIndexed > 0
                    ? `${autoeqTotalIndexed.toLocaleString()} profiles indexed (cached offline)`
                    : "Click Search to download & cache the AutoEq index."}
                </span>
              </div>

              {autoeqStaleWarning && (
                <p className="text-[11px]" style={{ color: "var(--status-warning)" }}>
                  {autoeqStaleWarning}
                </p>
              )}

              {autoeqSearchResults.length > 0 && (
                <div className="max-h-44 space-y-1 overflow-y-auto pr-0.5">
                  {autoeqSearchResults.map((entry) => {
                    const busy = autoeqFetchingPath === entry.rel_path;
                    return (
                      <div
                        key={entry.rel_path}
                        className="flex items-center justify-between gap-2 rounded border px-2 py-1"
                        style={{
                          backgroundColor: "var(--bg-surface)",
                          borderColor: "var(--border-subtle)",
                        }}
                      >
                        <div className="min-w-0">
                          <div className="truncate text-[11px] font-medium">{entry.name}</div>
                          <div className="truncate text-[10px]" style={{ color: "var(--text-secondary)" }}>
                            {entry.form_factor} · {entry.source}
                          </div>
                        </div>
                        <button
                          type="button"
                          disabled={busy}
                          onClick={async () => {
                            try {
                              const parsed = await applyAutoEqEntry(entry);
                              setFeedback({
                                kind: parsed.warnings.length > 0 ? "warn" : "ok",
                                text: `Applied "${parsed.name}" (${parsed.bands.length} bands, Preamp ${parsed.preamp_db.toFixed(1)} dB).`,
                              });
                            } catch (err) {
                              setFeedback({ kind: "err", text: String(err) });
                            }
                          }}
                          className="shrink-0 cursor-pointer rounded border px-2 py-0.5 text-[10px] font-medium hover:bg-[var(--bg-surface-hover)] disabled:opacity-50"
                          style={{ borderColor: "var(--border-subtle)" }}
                        >
                          {busy ? "..." : "Apply"}
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}

          {/* Paste AutoEq drawer */}
          {showPasteBox && (
            <div
              className="space-y-2 rounded-lg border p-2.5 text-xs"
              style={{
                backgroundColor: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <input
                type="text"
                value={pasteName}
                onChange={(e) => setPasteName(e.target.value)}
                placeholder="Profile name (optional, e.g. My IEM)"
                className="w-full rounded border px-2 py-1 text-xs outline-none"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
              <textarea
                rows={4}
                value={pasteDraft}
                onChange={(e) => setPasteDraft(e.target.value)}
                placeholder={"Preamp: -4.0 dB\nFilter 1: ON LSC Fc 105 Hz Gain 4.0 dB Q 0.70"}
                className="w-full rounded border px-2 py-1.5 font-mono text-[11px] outline-none"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              />
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setShowPasteBox(false)}
                  className="cursor-pointer rounded border px-2.5 py-1 text-[11px]"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    try {
                      const res = await importAutoEqText(pasteDraft, pasteName || undefined);
                      setShowPasteBox(false);
                      setPasteDraft("");
                      setPasteName("");
                      setFeedback({
                        kind: res.warnings.length > 0 ? "warn" : "ok",
                        text: `Applied "${res.name}" (${res.bands.length} bands).${res.warnings[0] ? ` ${res.warnings[0]}` : ""}`,
                      });
                    } catch (err) {
                      setFeedback({ kind: "err", text: String(err) });
                    }
                  }}
                  className="cursor-pointer rounded px-2.5 py-1 text-[11px] font-medium"
                  style={{
                    backgroundColor: "var(--accent)",
                    color: "var(--accent-foreground)",
                  }}
                >
                  Apply AutoEq
                </button>
              </div>
            </div>
          )}

          {/* Preamp slider + Auto Headroom */}
          <div className="flex items-center gap-3 text-xs">
            <span className="w-14 shrink-0 font-medium" style={{ color: "var(--text-secondary)" }}>
              Preamp
            </span>
            <div className="flex-1">
              <Slider
                min={-18}
                max={6}
                step={0.1}
                value={eqPreampDb}
                ariaLabel="Preamp gain"
                onChange={(val) =>
                  void setParametricEq(
                    eqEnabled,
                    Number(val.toFixed(1)),
                    parametricBands,
                    parametricPreset,
                  )
                }
              />
            </div>
            <span className="w-14 shrink-0 text-right font-mono text-[11px] tabular-nums">
              {eqPreampDb > 0 ? `+${eqPreampDb.toFixed(1)}` : eqPreampDb.toFixed(1)} dB
            </span>
            <button
              type="button"
              onClick={applyAutoHeadroom}
              className="shrink-0 cursor-pointer rounded border px-2 py-1 text-[10px] font-medium hover:bg-[var(--bg-surface-hover)]"
              style={{ borderColor: "var(--border-subtle)" }}
              title="Set preamp negative to match highest enabled boost"
            >
              Auto Headroom
            </button>
          </div>

          {/* Parametric Band Table */}
          <div
            className={`space-y-1 overflow-y-auto rounded-lg border p-2 ${
              compact ? "max-h-48" : "max-h-72"
            }`}
            style={{
              backgroundColor: "var(--bg-canvas)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div
              className="grid grid-cols-[20px_62px_68px_60px_54px_56px_24px] items-center gap-1.5 px-1 pb-1 text-[10px] font-semibold uppercase tracking-wide"
              style={{ color: "var(--text-secondary)" }}
            >
              <span />
              <span>Type</span>
              <span>Freq (Hz)</span>
              <span>Gain</span>
              <span>Q</span>
              <span>Ch</span>
              <span />
            </div>

            {parametricBands.map((b, idx) => {
              const usesGain = filterUsesGain(b.filter_type);
              return (
                <div
                  key={idx}
                  className="grid grid-cols-[20px_62px_68px_60px_54px_56px_24px] items-center gap-1.5 rounded px-1 py-0.5 text-[11px]"
                  style={{ opacity: b.enabled ? 1 : 0.55 }}
                >
                  <input
                    type="checkbox"
                    checked={b.enabled}
                    onChange={(e) => updateBand(idx, { enabled: e.target.checked })}
                    className="h-3.5 w-3.5 accent-[var(--accent)]"
                    aria-label={`Toggle band ${idx + 1}`}
                  />
                  <select
                    value={b.filter_type}
                    onChange={(e) =>
                      updateBand(idx, { filter_type: e.target.value as EqFilterType })
                    }
                    className="rounded border px-1 py-0.5 text-[11px] outline-none"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                      color: "var(--text-primary)",
                    }}
                  >
                    {FILTER_TYPE_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {opt.label}
                      </option>
                    ))}
                  </select>
                  <input
                    type="number"
                    min={10}
                    max={22000}
                    step={1}
                    value={cellDrafts[`${idx}:freq_hz`] ?? String(Math.round(b.freq_hz))}
                    onChange={(e) => {
                      const v = e.target.value;
                      setCellDrafts((prev) => ({ ...prev, [`${idx}:freq_hz`]: v }));
                    }}
                    onBlur={(e) => commitBandCell(idx, "freq_hz", e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.currentTarget.blur();
                      }
                    }}
                    className="w-full rounded border px-1.5 py-0.5 font-mono text-[11px] tabular-nums outline-none"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                      color: "var(--text-primary)",
                    }}
                  />
                  <input
                    type="number"
                    min={-24}
                    max={24}
                    step={0.1}
                    disabled={!usesGain}
                    value={usesGain ? (cellDrafts[`${idx}:gain_db`] ?? String(b.gain_db)) : "0"}
                    onChange={(e) => {
                      const v = e.target.value;
                      setCellDrafts((prev) => ({ ...prev, [`${idx}:gain_db`]: v }));
                    }}
                    onBlur={(e) => commitBandCell(idx, "gain_db", e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.currentTarget.blur();
                      }
                    }}
                    className="w-full rounded border px-1.5 py-0.5 font-mono text-[11px] tabular-nums outline-none disabled:opacity-40"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                      color: "var(--text-primary)",
                    }}
                  />
                  <input
                    type="number"
                    min={0.1}
                    max={18}
                    step={0.05}
                    value={cellDrafts[`${idx}:q`] ?? String(b.q)}
                    onChange={(e) => {
                      const v = e.target.value;
                      setCellDrafts((prev) => ({ ...prev, [`${idx}:q`]: v }));
                    }}
                    onBlur={(e) => commitBandCell(idx, "q", e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.currentTarget.blur();
                      }
                    }}
                    className="w-full rounded border px-1.5 py-0.5 font-mono text-[11px] tabular-nums outline-none"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                      color: "var(--text-primary)",
                    }}
                  />
                  <select
                    value={b.channel}
                    onChange={(e) => updateBand(idx, { channel: e.target.value as EqChannel })}
                    className="rounded border px-1 py-0.5 text-[11px] outline-none"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                      color: "var(--text-primary)",
                    }}
                  >
                    {CHANNEL_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {opt.label}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    onClick={() => removeBand(idx)}
                    aria-label={`Remove band ${idx + 1}`}
                    className="cursor-pointer rounded p-0.5 opacity-60 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
                    style={{ color: "var(--status-error)" }}
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </div>
              );
            })}
          </div>

          <div className="flex items-center justify-between text-[11px]">
            <button
              type="button"
              disabled={parametricBands.length >= MAX_PARAMETRIC_BANDS}
              onClick={addBand}
              className="inline-flex cursor-pointer items-center gap-1 rounded-lg border px-2.5 py-1 font-medium hover:bg-[var(--bg-surface-hover)] disabled:opacity-45"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <Plus className="h-3 w-3" />
              Add Band ({parametricBands.length}/{MAX_PARAMETRIC_BANDS})
            </button>
            <button
              type="button"
              onClick={() =>
                void setParametricEq(
                  eqEnabled,
                  0,
                  [
                    { enabled: true, filter_type: "peaking", freq_hz: 60, gain_db: 0, q: 1.0, channel: "stereo" },
                    { enabled: true, filter_type: "peaking", freq_hz: 250, gain_db: 0, q: 1.0, channel: "stereo" },
                    { enabled: true, filter_type: "peaking", freq_hz: 1000, gain_db: 0, q: 1.0, channel: "stereo" },
                    { enabled: true, filter_type: "peaking", freq_hz: 4000, gain_db: 0, q: 1.0, channel: "stereo" },
                    { enabled: true, filter_type: "peaking", freq_hz: 12000, gain_db: 0, q: 1.0, channel: "stereo" },
                  ],
                  "Custom",
                )
              }
              className="inline-flex cursor-pointer items-center gap-1 opacity-75 hover:opacity-100"
            >
              <RotateCcw className="h-3 w-3" />
              Reset Flat
            </button>
          </div>
        </div>
      )}

      {/* Signal Path Card (Audiophile Mode only) */}
      {audiophileMode && (!compact || showSignalPathInCompact) && <SignalPathCard />}
    </div>
  );
}
