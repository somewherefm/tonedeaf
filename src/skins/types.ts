import type { ComponentType } from "react";

export type SkinLayoutId = "clean" | "tui" | "retro-window";

export type SkinKeymapHandler = (e: KeyboardEvent) => boolean;

export interface SkinShell {
  id: SkinLayoutId;
  DesktopShell: ComponentType;
  NowPlayingOverlay?: ComponentType;
  MiniPlayerShell?: ComponentType;
  handleKeyDown?: SkinKeymapHandler;
}
