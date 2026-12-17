import { CleanDesktopShell } from "./CleanSkinShell";
import type { SkinShell } from "./types";

export const SKIN_SHELLS: Record<string, SkinShell> = {
  clean: {
    id: "clean",
    DesktopShell: CleanDesktopShell,
  },
};

export function getSkinShell(layoutId: string): SkinShell {
  return SKIN_SHELLS[layoutId] ?? SKIN_SHELLS.clean;
}
