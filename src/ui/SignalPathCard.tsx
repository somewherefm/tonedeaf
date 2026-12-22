import { Activity, ArrowRight, RefreshCw, ShieldAlert } from "lucide-react";
import { useEffect } from "react";
import { usePlayerStore } from "../core/playerStore";

function formatSampleRate(hz: number | null | undefined): string {
  if (!hz || hz <= 0) return "—";
  const khz = hz / 1000;
  return Number.isInteger(khz) ? `${khz} kHz` : `${khz.toFixed(1)} kHz`;
}

function formatChannels(ch: number | null | undefined): string {
  if (!ch) return "";
  if (ch === 1) return "Mono";
  if (ch === 2) return "Stereo";
  return `${ch}ch`;
}

export function SignalPathCard() {
  const signalPath = usePlayerStore((s) => s.signalPath);
  const currentTrackId = usePlayerStore((s) => s.currentTrack?.id ?? null);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const refreshSignalPath = usePlayerStore((s) => s.refreshSignalPath);

  useEffect(() => {
    void refreshSignalPath();
  }, [currentTrackId, isPlaying, refreshSignalPath]);

  const sp = signalPath;

  const sourceLine = sp?.source_codec
    ? [
        sp.source_codec,
        sp.source_bit_depth ? `${sp.source_bit_depth}-bit` : null,
        formatSampleRate(sp.source_sample_rate),
        formatChannels(sp.source_channels),
      ]
        .filter(Boolean)
        .join(" · ")
    : "No track loaded";

  const dspParts: string[] = [];
  if (sp) {
    dspParts.push(sp.resampled ? "Resampled" : "Native rate");
    if (sp.eq_active) {
      const modeLabel = sp.eq_mode === "parametric" ? "Parametric EQ" : "Graphic EQ";
      dspParts.push(`${modeLabel} (${sp.eq_band_count}b)`);
      if (Math.abs(sp.preamp_db) >= 0.05) {
        dspParts.push(`Preamp ${sp.preamp_db > 0 ? "+" : ""}${sp.preamp_db.toFixed(1)} dB`);
      }
    } else {
      dspParts.push("EQ Bypassed");
    }
    if (sp.replaygain_db !== null) {
      dspParts.push(`RG ${sp.replaygain_db > 0 ? "+" : ""}${sp.replaygain_db.toFixed(1)} dB`);
    }
    if (Math.abs(sp.playback_speed - 1.0) > 0.005) {
      dspParts.push(`Speed ${sp.playback_speed.toFixed(2)}×`);
    }
  }

  const outputLine = sp
    ? `${sp.output_device || "Default Device"} · ${formatSampleRate(sp.output_sample_rate)} · ${sp.output_sample_format}`
    : "Waiting for output device…";

  return (
    <div
      className="space-y-2 rounded-lg border p-3 text-xs"
      style={{
        backgroundColor: "var(--bg-canvas)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="flex items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-1.5 font-semibold">
          <Activity className="h-3.5 w-3.5" style={{ color: "var(--accent)" }} />
          <span>Signal Path</span>
          {sp?.bit_perfect && (
            <span
              className="rounded px-1.5 py-0.5 text-[10px] font-medium"
              style={{
                backgroundColor: "color-mix(in srgb, var(--status-success) 16%, transparent)",
                color: "var(--status-success)",
              }}
              title="Exclusive mode active with native sample rate and zero DSP alteration."
            >
              Bit-Perfect
            </span>
          )}
          {sp?.output_mode && (
            <span
              className="rounded px-1.5 py-0.5 text-[10px] font-normal"
              style={{
                backgroundColor: "var(--bg-surface)",
                color: "var(--text-secondary)",
              }}
            >
              {sp.output_mode}
            </span>
          )}
          {sp?.limiter_active && (
            <span
              className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-medium"
              style={{
                backgroundColor: "color-mix(in srgb, var(--status-warning) 16%, transparent)",
                color: "var(--status-warning)",
              }}
              title="Soft limiter is reducing peaks to prevent clipping. Try lowering Preamp."
            >
              <ShieldAlert className="h-3 w-3" />
              Limiting
            </span>
          )}
        </div>
        <button
          type="button"
          onClick={() => void refreshSignalPath()}
          className="cursor-pointer rounded p-1 opacity-70 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
          title="Refresh signal path"
          aria-label="Refresh signal path"
        >
          <RefreshCw className="h-3 w-3" />
        </button>
      </div>

      <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
        <span
          className="rounded border px-2 py-1 font-medium"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
            color: "var(--text-primary)",
          }}
        >
          Source: {sourceLine}
        </span>
        <ArrowRight className="h-3 w-3 shrink-0" style={{ color: "var(--text-secondary)" }} />
        <span
          className="rounded border px-2 py-1"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
            color: !sp
              ? "var(--text-secondary)"
              : sp.resampled
                ? "var(--status-warning)"
                : "var(--status-success)",
          }}
        >
          {!sp ? "No active stream" : dspParts.length > 0 ? dspParts.join(" · ") : "DSP idle"}
        </span>
        <ArrowRight className="h-3 w-3 shrink-0" style={{ color: "var(--text-secondary)" }} />
        <span
          className="rounded border px-2 py-1"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
            color: "var(--text-primary)",
          }}
        >
          Output: {outputLine}
        </span>
      </div>
    </div>
  );
}
