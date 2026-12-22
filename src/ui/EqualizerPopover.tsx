import { usePlayerStore } from "../core/playerStore";
import { EqualizerPanel } from "./EqualizerPanel";

export function EqualizerPopover() {
  const eqOpen = usePlayerStore((s) => s.eqOpen);
  const nowPlayingOpen = usePlayerStore((s) => s.nowPlayingOpen);
  const audiophileMode = usePlayerStore((s) => s.audiophileMode);
  const eqMode = usePlayerStore((s) => s.eqMode);
  const toggleEq = usePlayerStore((s) => s.toggleEq);

  if (!eqOpen) return null;

  const wide = audiophileMode && eqMode === "parametric";

  return (
    <div
      className={`animate-panel-in fixed right-5 z-[60] max-h-[82vh] overflow-y-auto rounded-xl border p-4 shadow-2xl ${
        nowPlayingOpen ? "top-14" : "bottom-24"
      } ${wide ? "w-[560px]" : "w-[470px]"}`}
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <EqualizerPanel compact onClose={toggleEq} />
    </div>
  );
}
