import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { useEffect, useRef } from "react";
import { useLibraryStore } from "../core/libraryStore";
import { useNavigationStore } from "../core/navigationStore";
import { usePlayerStore } from "../core/playerStore";
import { resolveEffectiveMode, useThemeStore } from "../core/themeStore";
import { ContextMenu } from "./ContextMenu";
import { EqualizerPopover } from "./EqualizerPopover";
import { MainContent } from "./MainContent";
import { MetadataEditorModal } from "./MetadataEditorModal";
import { MiniPlayer } from "./MiniPlayer";
import { NowPlayingView } from "./NowPlayingView";
import { PlayerBar } from "./PlayerBar";
import { QueueDrawer } from "./QueueDrawer";
import { Sidebar } from "./Sidebar";
import { TitleBar } from "./TitleBar";

export function Shell() {
  const mode = useThemeStore((s) => s.mode);
  const palette = useThemeStore((s) => s.palette);
  const artworkAccent = useThemeStore((s) => s.artworkAccent);
  const initTheme = useThemeStore((s) => s.initTheme);
  const loadAlbumAccent = useThemeStore((s) => s.loadAlbumAccent);
  const initLibrary = useLibraryStore((s) => s.init);
  const initPlayback = usePlayerStore((s) => s.initPlayback);
  const currentAlbumId = usePlayerStore((s) => s.currentTrack?.album_id ?? null);
  const miniPlayer = usePlayerStore((s) => s.miniPlayer);
  const miniAlwaysOnTop = usePlayerStore((s) => s.miniAlwaysOnTop);
  const activeSection = usePlayerStore((s) => s.activeSection);
  const searchQuery = usePlayerStore((s) => s.searchQuery);
  const selectedAlbumId = useLibraryStore((s) => s.selectedAlbum?.album.id ?? null);
  const selectedArtistId = useLibraryStore((s) => s.selectedArtistId);
  const selectedPlaylistId = useLibraryStore((s) => s.selectedPlaylist?.playlist.id ?? null);

  const prevMiniRef = useRef(false);
  const savedSizeRef = useRef<{ width: number; height: number } | null>(null);
  const prevSearchRef = useRef(searchQuery);

  useEffect(() => {
    const searchChanged = prevSearchRef.current !== searchQuery;
    prevSearchRef.current = searchQuery;
    const delay = searchChanged ? 400 : 120;
    const timer = window.setTimeout(() => {
      useNavigationStore.getState().record({
        section: activeSection,
        albumId: activeSection === "albums" ? selectedAlbumId : null,
        artistId: activeSection === "artists" ? selectedArtistId : null,
        playlistId: activeSection === "playlists" ? selectedPlaylistId : null,
        searchQuery,
      });
    }, delay);
    return () => window.clearTimeout(timer);
  }, [activeSection, searchQuery, selectedAlbumId, selectedArtistId, selectedPlaylistId]);

  useEffect(() => {
    void initTheme();
    void initLibrary();
    void initPlayback();
  }, [initTheme, initLibrary, initPlayback]);

  useEffect(() => {
    void loadAlbumAccent(currentAlbumId);
  }, [currentAlbumId, artworkAccent, loadAlbumAccent]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const state = usePlayerStore.getState();
      const ctrlOrMeta = e.ctrlKey || e.metaKey;

      // Alt+Left / Alt+Right browser-style Back & Forward (even when search input is focused)
      if (e.altKey && !ctrlOrMeta && !e.shiftKey && e.code === "ArrowLeft") {
        e.preventDefault();
        if (state.nowPlayingOpen) {
          state.toggleNowPlaying();
        } else {
          void useNavigationStore.getState().goBack();
        }
        return;
      }
      if (e.altKey && !ctrlOrMeta && !e.shiftKey && e.code === "ArrowRight") {
        e.preventDefault();
        void useNavigationStore.getState().goForward();
        return;
      }

      const target = e.target as HTMLElement | null;
      const tag = target?.tagName;
      if (
        tag === "INPUT" ||
        tag === "TEXTAREA" ||
        tag === "SELECT" ||
        target?.isContentEditable
      ) {
        return;
      }

      if (ctrlOrMeta && e.key.toLowerCase() === "m") {
        e.preventDefault();
        state.toggleMiniPlayer();
      } else if (ctrlOrMeta && e.key.toLowerCase() === "l") {
        e.preventDefault();
        if (state.miniPlayer) {
          state.toggleMiniLyrics();
        } else {
          state.toggleNowPlaying();
        }
      } else if (ctrlOrMeta && e.code === "ArrowRight" && state.currentTrack) {
        e.preventDefault();
        void state.playNext();
      } else if (ctrlOrMeta && e.code === "ArrowLeft" && state.currentTrack) {
        e.preventDefault();
        void state.playPrev();
      } else if (e.code === "Escape" && state.nowPlayingOpen) {
        e.preventDefault();
        state.toggleNowPlaying();
      } else if (e.code === "Space" && state.currentTrack) {
        e.preventDefault();
        void state.togglePlayPause();
      } else if (e.code === "ArrowRight" && !ctrlOrMeta && !e.altKey && state.currentTrack) {
        e.preventDefault();
        void state.seekMs(state.positionMs + 5000);
      } else if (e.code === "ArrowLeft" && !ctrlOrMeta && !e.altKey && state.currentTrack) {
        e.preventDefault();
        void state.seekMs(Math.max(0, state.positionMs - 5000));
      } else if (e.code === "ArrowUp" && !ctrlOrMeta && !e.altKey) {
        e.preventDefault();
        void state.adjustVolume(0.05);
      } else if (e.code === "ArrowDown" && !ctrlOrMeta && !e.altKey) {
        e.preventDefault();
        void state.adjustVolume(-0.05);
      } else if (e.code === "KeyM" && !ctrlOrMeta && !e.altKey) {
        e.preventDefault();
        void state.toggleMute();
      } else if (e.code === "KeyS" && !ctrlOrMeta && !e.altKey) {
        e.preventDefault();
        void state.toggleShuffle();
      } else if (e.code === "KeyR" && !ctrlOrMeta && !e.altKey) {
        e.preventDefault();
        void state.cycleRepeat();
      }
    };

    const onMouseUp = (e: MouseEvent) => {
      if (e.button === 3) {
        e.preventDefault();
        const state = usePlayerStore.getState();
        if (state.nowPlayingOpen) state.toggleNowPlaying();
        else void useNavigationStore.getState().goBack();
      } else if (e.button === 4) {
        e.preventDefault();
        void useNavigationStore.getState().goForward();
      }
    };

    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("mouseup", onMouseUp);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("mouseup", onMouseUp);
    };
  }, []);

  useEffect(() => {
    let raf1 = 0;
    let raf2 = 0;
    const apply = () => {
      const root = document.documentElement;
      root.dataset.transitions = "suspended";
      root.dataset.mode = resolveEffectiveMode(mode);
      root.dataset.palette = palette;
      raf1 = requestAnimationFrame(() => {
        raf2 = requestAnimationFrame(() => {
          delete root.dataset.transitions;
        });
      });
    };

    apply();

    if (mode === "system") {
      const mq = window.matchMedia("(prefers-color-scheme: dark)");
      mq.addEventListener("change", apply);
      return () => {
        cancelAnimationFrame(raf1);
        cancelAnimationFrame(raf2);
        mq.removeEventListener("change", apply);
      };
    }
    return () => {
      cancelAnimationFrame(raf1);
      cancelAnimationFrame(raf2);
    };
  }, [mode, palette]);

  useEffect(() => {
    if (prevMiniRef.current === miniPlayer) return;
    prevMiniRef.current = miniPlayer;
    const win = getCurrentWindow();

    const applyWindowMode = async () => {
      if (miniPlayer) {
        const isMax = await win.isMaximized();
        if (isMax) {
          await win.unmaximize();
        }
        const phys = await win.innerSize();
        const factor = window.devicePixelRatio || 1;
        const logical = phys.toLogical(factor);
        if (logical.width >= 500 && logical.height >= 400) {
          savedSizeRef.current = { width: logical.width, height: logical.height };
        }
        await win.setMinSize(new LogicalSize(340, 176));
        await win.setSize(new LogicalSize(400, 198));
        await win.setAlwaysOnTop(usePlayerStore.getState().miniAlwaysOnTop);
      } else {
        await win.setAlwaysOnTop(false);
        await win.setMinSize(new LogicalSize(900, 600));
        const restore = savedSizeRef.current ?? { width: 1240, height: 820 };
        await win.setSize(new LogicalSize(restore.width, restore.height));
      }
    };

    void applyWindowMode();
  }, [miniPlayer]);

  useEffect(() => {
    if (!miniPlayer) return;
    void getCurrentWindow().setAlwaysOnTop(miniAlwaysOnTop);
  }, [miniPlayer, miniAlwaysOnTop]);

  if (miniPlayer) {
    return (
      <>
        <MiniPlayer />
        <ContextMenu />
        <MetadataEditorModal />
      </>
    );
  }

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden">
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main className="min-w-0 flex-1 overflow-hidden">
          <MainContent />
        </main>
        <QueueDrawer />
      </div>
      <PlayerBar />
      <NowPlayingView />
      <EqualizerPopover />
      <ContextMenu />
      <MetadataEditorModal />
    </div>
  );
}
