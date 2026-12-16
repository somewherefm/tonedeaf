import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { useEffect, useRef } from "react";
import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { resolveEffectiveMode, useThemeStore } from "../core/themeStore";
import { ContextMenu } from "./ContextMenu";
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

  const prevMiniRef = useRef(false);
  const savedSizeRef = useRef<{ width: number; height: number } | null>(null);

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
      const target = e.target as HTMLElement | null;
      const tag = target?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
        return;
      }

      const state = usePlayerStore.getState();
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "m") {
        e.preventDefault();
        state.toggleMiniPlayer();
      } else if (e.code === "Escape" && state.nowPlayingOpen) {
        e.preventDefault();
        state.toggleNowPlaying();
      } else if (e.code === "Space" && state.currentTrack) {
        e.preventDefault();
        void state.togglePlayPause();
      } else if (e.code === "ArrowRight" && state.currentTrack) {
        e.preventDefault();
        void state.seekMs(state.positionMs + 5000);
      } else if (e.code === "ArrowLeft" && state.currentTrack) {
        e.preventDefault();
        void state.seekMs(Math.max(0, state.positionMs - 5000));
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    const apply = () => {
      const root = document.documentElement;
      root.dataset.mode = resolveEffectiveMode(mode);
      root.dataset.palette = palette;
    };

    apply();

    if (mode === "system") {
      const mq = window.matchMedia("(prefers-color-scheme: dark)");
      mq.addEventListener("change", apply);
      return () => mq.removeEventListener("change", apply);
    }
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
      <ContextMenu />
      <MetadataEditorModal />
    </div>
  );
}
