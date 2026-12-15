import { RotateCcw, X } from "lucide-react";
import { usePlayerStore } from "../core/playerStore";
import { CustomSelect, Slider } from "./CustomControls";

const BAND_LABELS = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];

const PRESETS: Record<string, number[]> = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  Acoustic: [3, 2, 1, 0, 1, 1, 2, 3, 2, 1],
  "Bass Boost": [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
  Electronic: [4, 3, 1, 0, -1, 1, 2, 3, 4, 4],
  Rock: [4, 3, 1, -1, -1, 0, 2, 3, 4, 4],
  Vocal: [-2, -1, 0, 2, 4, 4, 3, 1, 0, -1],
  "Treble Boost": [0, 0, 0, 0, 0, 1, 2, 4, 5, 6],
};

export function EqualizerPopover() {
  const eqOpen = usePlayerStore((s) => s.eqOpen);
  const eqEnabled = usePlayerStore((s) => s.eqEnabled);
  const eqGains = usePlayerStore((s) => s.eqGains);
  const eqPreset = usePlayerStore((s) => s.eqPreset);
  const toggleEq = usePlayerStore((s) => s.toggleEq);
  const setEq = usePlayerStore((s) => s.setEq);

  if (!eqOpen) return null;

  return (
    <div
      className="animate-panel-in absolute right-4 bottom-22 z-40 w-[440px] rounded-xl border p-4 shadow-xl"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="mb-3 flex items-center justify-between">
        <div className="flex items-center gap-3">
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
        </div>

        <div className="flex items-center gap-2">
          <CustomSelect
            value={eqPreset}
            align="right"
            ariaLabel="Equalizer preset"
            className="w-32"
            options={[
              ...Object.keys(PRESETS).map((name) => ({ value: name, label: name })),
              ...(!(eqPreset in PRESETS) ? [{ value: "Custom", label: "Custom" }] : []),
            ]}
            onChange={(name) => {
              const next = PRESETS[name] ?? eqGains;
              void setEq(true, [...next], name);
            }}
          />

          <button
            type="button"
            onClick={() => void setEq(eqEnabled, [...PRESETS.Flat], "Flat")}
            className="rounded p-1 opacity-65 hover:opacity-100"
            title="Reset Flat"
          >
            <RotateCcw className="h-3.5 w-3.5" />
          </button>

          <button
            type="button"
            onClick={toggleEq}
            className="rounded p-1 opacity-65 hover:opacity-100"
            title="Close Equalizer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div className="grid grid-cols-10 gap-2 pt-2">
        {BAND_LABELS.map((label, idx) => {
          const val = eqGains[idx] ?? 0;
          return (
            <div key={label} className="flex flex-col items-center gap-1.5">
              <span
                className="text-[10px] tabular-nums"
                style={{ color: "var(--text-secondary)" }}
              >
                {val > 0 ? `+${val.toFixed(0)}` : val.toFixed(0)}
              </span>

              <div
                className="flex h-28 items-center justify-center"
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
    </div>
  );
}
