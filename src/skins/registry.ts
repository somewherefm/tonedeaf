import { CleanDesktopShell } from "./CleanSkinShell";
import {
  RetroWindowDesktopShell,
  RetroWindowMiniPlayerShell,
} from "./RetroWindowSkinShell";
import {
  handleTuiKeyDown,
  TuiDesktopShell,
  TuiMiniPlayerShell,
} from "./TuiSkinShell";
import type { SkinShell } from "./types";

export const SKIN_SHELLS: Record<string, SkinShell> = {
  clean: {
    id: "clean",
    DesktopShell: CleanDesktopShell,
  },
  tui: {
    id: "tui",
    DesktopShell: TuiDesktopShell,
    MiniPlayerShell: TuiMiniPlayerShell,
    handleKeyDown: handleTuiKeyDown,
  },
  "retro-window": {
    id: "retro-window",
    DesktopShell: RetroWindowDesktopShell,
    MiniPlayerShell: RetroWindowMiniPlayerShell,
  },
};

export function getSkinShell(layoutId: string): SkinShell {
  return SKIN_SHELLS[layoutId] ?? SKIN_SHELLS.clean;
}
