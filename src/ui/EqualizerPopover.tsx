import { usePlayerStore } from "../core/playerStore";
import { EqualizerPanel } from "./EqualizerPanel";

export function EqualizerPopover() {
  const eqOpen = usePlayerStore((s) => s.eqOpen);
  const nowPlayingOpen = usePlayerStore((s) => s.nowPlayingOpen);
  const toggleEq = usePlayerStore((s) => s.toggleEq);

  if (!eqOpen || !nowPlayingOpen) return null;

  return (
    <div
      className="animate-panel-in fixed top-14 right-5 z-[60] w-[470px] rounded-xl border p-4 shadow-2xl"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <EqualizerPanel compact onClose={toggleEq} />
    </div>
  );
}
