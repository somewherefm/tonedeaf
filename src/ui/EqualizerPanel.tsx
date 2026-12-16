import { BookmarkPlus, RotateCcw, Trash2, X } from "lucide-react";
import { useMemo, useState } from "react";
import { usePlayerStore } from "../core/playerStore";
import { CustomSelect, Slider } from "./CustomControls";

const BAND_LABELS = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];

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

function buildCurvePath(gains: number[], width: number, height: number): { line: string; area: string } {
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
  const setEq = usePlayerStore((s) => s.setEq);
  const saveEqPreset = usePlayerStore((s) => s.saveEqPreset);
  const deleteEqPreset = usePlayerStore((s) => s.deleteEqPreset);

  const [savingPreset, setSavingPreset] = useState(false);
  const [presetName, setPresetName] = useState("");

  const isCustomSaved = eqPreset in eqCustomPresets;
  const isCustomUnsaved = !(eqPreset in EQ_BUILTIN_PRESETS) && !isCustomSaved;
  const customPresetNames = Object.keys(eqCustomPresets);

  const curve = useMemo(() => buildCurvePath(eqGains, 420, compact ? 52 : 68), [eqGains, compact]);
  const svgHeight = compact ? 52 : 68;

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
              onChange={(e) => void setEq(e.target.checked, eqGains, eqPreset)}
              className="h-3.5 w-3.5 accent-[var(--accent)]"
            />
            <span style={{ color: eqEnabled ? "var(--accent)" : "var(--text-secondary)" }}>
              {eqEnabled ? "Active" : "Bypassed"}
            </span>
          </label>
          <span
            className="max-w-[130px] truncate rounded px-1.5 py-0.5 text-[10px]"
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
            className="rounded p-1.5 opacity-70 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
            title="Save current curve as custom preset"
          >
            <BookmarkPlus className="h-3.5 w-3.5" />
          </button>

          {isCustomSaved && (
            <button
              type="button"
              onClick={() => void deleteEqPreset(eqPreset)}
              className="rounded p-1.5 opacity-70 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
              title={`Delete custom preset "${eqPreset}"`}
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          )}

          <button
            type="button"
            onClick={() => void setEq(eqEnabled, [...EQ_BUILTIN_PRESETS.Flat], "Flat")}
            className="rounded p-1.5 opacity-70 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
            title="Reset Flat"
          >
            <RotateCcw className="h-3.5 w-3.5" />
          </button>

          {onClose && (
            <button
              type="button"
              onClick={onClose}
              className="rounded p-1.5 opacity-70 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
              title="Close Equalizer"
            >
              <X className="h-4 w-4" />
            </button>
          )}
        </div>
      </div>

      {/* Save custom preset form */}
      {savingPreset && (
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (!presetName.trim()) return;
            await saveEqPreset(presetName.trim(), eqGains);
            await setEq(true, eqGains, presetName.trim());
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
            }}
          />
          <button
            type="submit"
            className="rounded-lg px-2.5 py-1 text-xs font-medium text-white"
            style={{ backgroundColor: "var(--accent)" }}
          >
            Save
          </button>
        </form>
      )}

      {/* Live SVG frequency response curve */}
      <div
        className="overflow-hidden rounded-lg border px-2 py-1"
        style={{
          backgroundColor: "var(--bg-canvas)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <svg
          viewBox={`0 0 420 ${svgHeight}`}
          className="h-auto w-full"
          preserveAspectRatio="none"
        >
          <line
            x1="12"
            y1={svgHeight / 2}
            x2="408"
            y2={svgHeight / 2}
            stroke="var(--border-subtle)"
            strokeDasharray="3 3"
          />
          <path
            d={curve.area}
            fill="var(--accent)"
            fillOpacity={eqEnabled ? 0.16 : 0.06}
          />
          <path
            d={curve.line}
            fill="none"
            stroke={eqEnabled ? "var(--accent)" : "var(--text-secondary)"}
            strokeWidth="2"
            strokeLinecap="round"
          />
        </svg>
      </div>

      {/* 10-band sliders */}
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

      {/* Saved custom preset chips */}
      {customPresetNames.length > 0 && (
        <div
          className="flex flex-wrap items-center gap-1.5 border-t pt-2.5"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <span className="text-[10px] font-semibold uppercase tracking-wider" style={{ color: "var(--text-secondary)" }}>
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
                  className="font-medium"
                >
                  {name}
                </button>
                <button
                  type="button"
                  onClick={() => void deleteEqPreset(name)}
                  className="opacity-60 hover:opacity-100"
                  title={`Delete ${name}`}
                >
                  <X className="h-2.5 w-2.5" />
                </button>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
