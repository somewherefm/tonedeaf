import { create } from "zustand";
import { useLibraryStore } from "./libraryStore";
import { usePlayerStore } from "./playerStore";
import type { LibrarySection } from "./types";

export interface NavSnapshot {
  section: LibrarySection;
  albumId: number | null;
  artistId: number | null;
  playlistId: number | null;
  searchQuery: string;
}

const MAX_HISTORY = 50;

function snapshotsEqual(a: NavSnapshot, b: NavSnapshot): boolean {
  return (
    a.section === b.section &&
    a.albumId === b.albumId &&
    a.artistId === b.artistId &&
    a.playlistId === b.playlistId &&
    a.searchQuery === b.searchQuery
  );
}

interface NavigationState {
  stack: NavSnapshot[];
  index: number;
  restoring: boolean;
  record: (snap: NavSnapshot) => void;
  goBack: () => Promise<void>;
  goForward: () => Promise<void>;
}

let restoreTimer: number | null = null;

async function applySnapshot(snap: NavSnapshot, setRestoring: (v: boolean) => void) {
  if (restoreTimer !== null) {
    window.clearTimeout(restoreTimer);
    restoreTimer = null;
  }
  setRestoring(true);

  const player = usePlayerStore.getState();
  const lib = useLibraryStore.getState();

  player.setSearchQuery(snap.searchQuery);
  player.setActiveSection(snap.section);

  try {
    if (snap.section === "albums" || snap.section === "recent" || snap.section === "gdrive") {
      if (snap.albumId !== null) {
        await lib.openAlbum(snap.albumId);
      } else {
        lib.closeAlbum();
      }
    } else if (snap.section === "artists" && snap.artistId !== null) {
      await lib.selectArtist(snap.artistId);
    } else if (snap.section === "playlists") {
      if (snap.playlistId !== null) {
        await lib.openPlaylist(snap.playlistId);
      } else {
        lib.closePlaylist();
      }
    }
  } finally {
    restoreTimer = window.setTimeout(() => {
      setRestoring(false);
      restoreTimer = null;
    }, 180);
  }
}

export const useNavigationStore = create<NavigationState>((set, get) => ({
  stack: [
    {
      section: "home",
      albumId: null,
      artistId: null,
      playlistId: null,
      searchQuery: "",
    },
  ],
  index: 0,
  restoring: false,

  record: (snap) => {
    const { stack, index, restoring } = get();
    if (restoring) return;
    const current = stack[index];
    if (current && snapshotsEqual(current, snap)) return;

    const nextStack = [...stack.slice(0, index + 1), snap];
    if (nextStack.length > MAX_HISTORY) {
      nextStack.shift();
    }
    set({
      stack: nextStack,
      index: nextStack.length - 1,
    });
  },

  goBack: async () => {
    const { stack, index } = get();
    if (index <= 0) return;
    const nextIndex = index - 1;
    set({ index: nextIndex });
    await applySnapshot(stack[nextIndex], (restoring) => set({ restoring }));
  },

  goForward: async () => {
    const { stack, index } = get();
    if (index >= stack.length - 1) return;
    const nextIndex = index + 1;
    set({ index: nextIndex });
    await applySnapshot(stack[nextIndex], (restoring) => set({ restoring }));
  },
}));
