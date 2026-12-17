import type { ComponentType } from "react";

export type SkinLayoutId = "clean" | "tui";

export type SkinKeymapHandler = (e: KeyboardEvent) => boolean;

export interface SkinShell {
  id: SkinLayoutId;
  DesktopShell: ComponentType;
  NowPlayingOverlay?: ComponentType;
  MiniPlayerShell?: ComponentType;
  handleKeyDown?: SkinKeymapHandler;
}
