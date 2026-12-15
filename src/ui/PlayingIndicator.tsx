interface PlayingIndicatorProps {
  playing: boolean;
  className?: string;
}

export function PlayingIndicator({ playing, className = "" }: PlayingIndicatorProps) {
  return (
    <span
      className={`inline-flex h-3 w-3 items-end justify-center gap-[2px] ${className}`}
      aria-label={playing ? "Playing" : "Paused"}
    >
      <span
        className={playing ? "eq-bar w-[2.5px] rounded-full" : "w-[2.5px] rounded-full"}
        style={{
          height: playing ? "100%" : "40%",
          backgroundColor: "var(--accent)",
          animationDelay: "0ms",
        }}
      />
      <span
        className={playing ? "eq-bar w-[2.5px] rounded-full" : "w-[2.5px] rounded-full"}
        style={{
          height: playing ? "100%" : "70%",
          backgroundColor: "var(--accent)",
          animationDelay: "180ms",
        }}
      />
      <span
        className={playing ? "eq-bar w-[2.5px] rounded-full" : "w-[2.5px] rounded-full"}
        style={{
          height: playing ? "100%" : "50%",
          backgroundColor: "var(--accent)",
          animationDelay: "340ms",
        }}
      />
    </span>
  );
}
