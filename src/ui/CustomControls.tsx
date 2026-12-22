import { useEffect, useRef, useState } from "react";

interface SliderProps {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  onChange: (value: number) => void;
  onChangeEnd?: (value: number) => void;
  vertical?: boolean;
  disabled?: boolean;
  ariaLabel?: string;
  className?: string;
  alwaysShowThumb?: boolean;
  trackColor?: string;
  fillColor?: string;
}

export function Slider({
  value,
  min = 0,
  max = 1,
  step,
  onChange,
  onChangeEnd,
  vertical = false,
  disabled = false,
  ariaLabel,
  className = "",
  alwaysShowThumb = false,
  trackColor = "var(--border-subtle)",
  fillColor = "var(--accent)",
}: SliderProps) {
  const trackRef = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState(false);

  const range = max - min;
  const clampedValue = Math.min(max, Math.max(min, value));
  const ratio = range > 0 ? (clampedValue - min) / range : 0;
  const pct = Math.min(100, Math.max(0, ratio * 100));

  const computeValueFromPointer = (clientX: number, clientY: number) => {
    const el = trackRef.current;
    if (!el || range <= 0) return min;
    const rect = el.getBoundingClientRect();
    let t: number;
    if (vertical) {
      t = rect.height > 0 ? 1 - (clientY - rect.top) / rect.height : 0;
    } else {
      t = rect.width > 0 ? (clientX - rect.left) / rect.width : 0;
    }
    t = Math.min(1, Math.max(0, t));
    let raw = min + t * range;
    if (step && step > 0) {
      raw = Math.round((raw - min) / step) * step + min;
    }
    return Math.min(max, Math.max(min, raw));
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (disabled) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragging(true);
    onChange(computeValueFromPointer(e.clientX, e.clientY));
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging || disabled) return;
    onChange(computeValueFromPointer(e.clientX, e.clientY));
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    setDragging(false);
    const next = computeValueFromPointer(e.clientX, e.clientY);
    onChange(next);
    onChangeEnd?.(next);
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (disabled || range <= 0) return;
    const delta = step && step > 0 ? step : range / 20;
    let next: number | null = null;
    if (e.key === "ArrowRight" || e.key === "ArrowUp") next = clampedValue + delta;
    else if (e.key === "ArrowLeft" || e.key === "ArrowDown") next = clampedValue - delta;
    else if (e.key === "Home") next = min;
    else if (e.key === "End") next = max;
    if (next !== null) {
      e.preventDefault();
      const clamped = Math.min(max, Math.max(min, next));
      onChange(clamped);
      onChangeEnd?.(clamped);
    }
  };

  if (vertical) {
    return (
      <div
        ref={trackRef}
        role="slider"
        tabIndex={disabled ? -1 : 0}
        aria-label={ariaLabel}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={clampedValue}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerUp}
        onKeyDown={handleKeyDown}
        className={`group relative flex h-24 w-5 cursor-pointer touch-none select-none items-center justify-center rounded-sm focus-visible:outline-2 focus-visible:outline-[var(--accent)] focus-visible:outline-offset-2 ${
          disabled ? "opacity-45 cursor-not-allowed" : ""
        } ${className}`}
      >
        <div
          className="relative h-full w-1.5 overflow-hidden rounded-full"
          style={{ backgroundColor: "var(--border-subtle)" }}
        >
          <div
            className="absolute bottom-0 left-0 right-0 rounded-full"
            style={{
              height: `${pct}%`,
              backgroundColor: "var(--accent)",
            }}
          />
        </div>
        <div
          className={`pointer-events-none absolute left-1/2 h-3 w-3 -translate-x-1/2 translate-y-1/2 rounded-full shadow-sm transition-transform ${
            alwaysShowThumb || dragging
              ? "scale-100 opacity-100"
              : "scale-75 opacity-0 group-hover:scale-100 group-hover:opacity-100"
          }`}
          style={{
            bottom: `${pct}%`,
            backgroundColor: "var(--accent)",
            border: "2px solid var(--bg-surface)",
          }}
        />
      </div>
    );
  }

  return (
    <div
      ref={trackRef}
      role="slider"
      tabIndex={disabled ? -1 : 0}
      aria-label={ariaLabel}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={clampedValue}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onKeyDown={handleKeyDown}
      className={`group relative flex h-5 w-full cursor-pointer touch-none select-none items-center rounded-sm focus-visible:outline-2 focus-visible:outline-[var(--accent)] focus-visible:outline-offset-2 ${
        disabled ? "opacity-45 cursor-not-allowed" : ""
      } ${className}`}
    >
      <div
        className="relative h-1 w-full overflow-hidden rounded-full transition-[height] group-hover:h-1.5"
        style={{ backgroundColor: trackColor }}
      >
        <div
          className="h-full rounded-full"
          style={{
            width: `${pct}%`,
            backgroundColor: fillColor,
          }}
        />
      </div>
      <div
        className={`pointer-events-none absolute top-1/2 h-3 w-3 -translate-x-1/2 -translate-y-1/2 rounded-full shadow-sm transition-[opacity,transform] ${
          alwaysShowThumb || dragging
            ? "scale-100 opacity-100"
            : "scale-75 opacity-0 group-hover:scale-100 group-hover:opacity-100"
        }`}
        style={{
          left: `${pct}%`,
          backgroundColor: fillColor,
          border: "2px solid rgba(15, 23, 42, 0.35)",
        }}
      />
    </div>
  );
}

export interface SelectOption<T extends string> {
  value: T;
  label: string;
  sublabel?: string;
}

interface CustomSelectProps<T extends string> {
  value: T;
  options: SelectOption<T>[];
  onChange: (value: T) => void;
  ariaLabel?: string;
  className?: string;
  align?: "left" | "right";
  disabled?: boolean;
}

export function CustomSelect<T extends string>({
  value,
  options,
  onChange,
  ariaLabel,
  className = "",
  align = "left",
  disabled = false,
}: CustomSelectProps<T>) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  const selected = options.find((o) => o.value === value) ?? options[0];

  useEffect(() => {
    if (!open) return;
    const onMouseDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("mousedown", onMouseDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  return (
    <div ref={rootRef} className={`relative inline-block ${className}`}>
      <button
        type="button"
        disabled={disabled}
        aria-label={ariaLabel}
        aria-expanded={open}
        onClick={() => !disabled && setOpen((o) => !o)}
        className="flex w-full items-center justify-between gap-2.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors hover:brightness-95 disabled:cursor-not-allowed disabled:opacity-50 disabled:hover:brightness-100"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: open ? "var(--accent)" : "var(--border-subtle)",
          color: "var(--text-primary)",
        }}
      >
        <span className="truncate">{selected?.label ?? value}</span>
        <svg
          viewBox="0 0 24 24"
          className={`h-3.5 w-3.5 shrink-0 transition-transform ${open ? "rotate-180" : ""}`}
          fill="none"
          stroke="currentColor"
          strokeWidth={2}
          strokeLinecap="round"
          strokeLinejoin="round"
          style={{ color: "var(--text-secondary)" }}
        >
          <path d="M6 9l6 6 6-6" />
        </svg>
      </button>

      {open && (
        <div
          className={`animate-panel-in absolute z-50 mt-1.5 max-h-64 min-w-full w-max max-w-xs overflow-y-auto rounded-xl border p-1 shadow-xl ${
            align === "right" ? "right-0" : "left-0"
          }`}
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          {options.map((opt) => {
            const active = opt.value === value;
            return (
              <button
                key={opt.value}
                type="button"
                onClick={() => {
                  onChange(opt.value);
                  setOpen(false);
                }}
                className="flex w-full items-center justify-between gap-3 rounded-lg px-2.5 py-1.5 text-left text-xs transition-colors hover:bg-[var(--bg-surface-hover)]"
                style={{
                  backgroundColor: active ? "var(--accent-soft)" : undefined,
                  color: active ? "var(--accent)" : "var(--text-primary)",
                  fontWeight: active ? 600 : 500,
                }}
              >
                <div className="min-w-0 flex-1">
                  <div className="truncate">{opt.label}</div>
                  {opt.sublabel && (
                    <div
                      className="truncate text-[10px]"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {opt.sublabel}
                    </div>
                  )}
                </div>
                {active && (
                  <svg
                    viewBox="0 0 24 24"
                    className="h-3.5 w-3.5 shrink-0"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth={2.5}
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  >
                    <path d="M20 6L9 17l-5-5" />
                  </svg>
                )}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
