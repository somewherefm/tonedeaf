import type React from "react";
import { create } from "zustand";
import type { LibraryTrack } from "./types";

export type ContextMenuTarget =
  | { type: "track"; track: LibraryTrack }
  | { type: "album"; albumId: number; albumTitle: string };

interface ContextMenuState {
  target: ContextMenuTarget | null;
  x: number;
  y: number;
  openTrackMenu: (e: React.MouseEvent, track: LibraryTrack) => void;
  openAlbumMenu: (e: React.MouseEvent, albumId: number, albumTitle: string) => void;
  close: () => void;
}

export const useContextMenuStore = create<ContextMenuState>((set) => ({
  target: null,
  x: 0,
  y: 0,
  openTrackMenu: (e, track) => {
    e.preventDefault();
    e.stopPropagation();
    set({ target: { type: "track", track }, x: e.clientX, y: e.clientY });
  },
  openAlbumMenu: (e, albumId, albumTitle) => {
    e.preventDefault();
    e.stopPropagation();
    set({ target: { type: "album", albumId, albumTitle }, x: e.clientX, y: e.clientY });
  },
  close: () => set({ target: null }),
}));
