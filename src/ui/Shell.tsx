import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { useEffect, useRef } from "react";
import { useGdriveStore } from "../core/gdriveStore";
import { useLibraryStore } from "../core/libraryStore";
import { useNavigationStore } from "../core/navigationStore";
import { usePlayerStore } from "../core/playerStore";
import { usePluginStore } from "../core/pluginStore";
import { useRadioStore } from "../core/radioStore";
import { useSkinStore } from "../core/skinStore";
import { resolveEffectiveMode, useThemeStore } from "../core/themeStore";
import { getSkinShell } from "../skins/registry";
import { ContextMenu } from "./ContextMenu";
import { MetadataEditorModal } from "./MetadataEditorModal";
import { MiniPlayer } from "./MiniPlayer";

export function Shell() {
  const mode = useThemeStore((s) => s.mode);
  const palette = useThemeStore((s) => s.palette);
  const artworkAccent = useThemeStore((s) => s.artworkAccent);
  const initTheme = useThemeStore((s) => s.initTheme);
  const loadAlbumAccent = useThemeStore((s) => s.loadAlbumAccent);
  const initSkins = useSkinStore((s) => s.initSkins);
  const initPlugins = usePluginStore((s) => s.initPlugins);
  const initRadio = useRadioStore((s) => s.initRadio);
  const initGdrive = useGdriveStore((s) => s.initGdrive);
  const activeSkinId = useSkinStore((s) => s.activeSkinId);
  const activeLayout = useSkinStore((s) => s.activeLayout);
  const activeSchemeModes = useSkinStore((s) => s.activeSchemeModes);
  const activeParams = useSkinStore((s) => s.activeParams);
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
        albumId:
          activeSection === "albums" ||
          activeSection === "recent" ||
          activeSection === "gdrive"
            ? selectedAlbumId
            : null,
        artistId: activeSection === "artists" ? selectedArtistId : null,
        playlistId: activeSection === "playlists" ? selectedPlaylistId : null,
        searchQuery,
      });
    }, delay);
    return () => window.clearTimeout(timer);
  }, [activeSection, searchQuery, selectedAlbumId, selectedArtistId, selectedPlaylistId]);

  useEffect(() => {
    void initTheme();
    void initSkins();
    void initPlugins();
    void initRadio();
    void initGdrive();
    void initLibrary();
    void initPlayback();
  }, [initTheme, initSkins, initPlugins, initRadio, initGdrive, initLibrary, initPlayback]);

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

      if (getSkinShell(useSkinStore.getState().activeLayout).handleKeyDown?.(e)) {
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
      } else if (e.code === "Escape" && !e.defaultPrevented && state.nowPlayingOpen) {
        e.preventDefault();
        state.toggleNowPlaying();
      } else if (e.code === "Space") {
        if (e.defaultPrevented || target?.closest('button, [role="button"]')) {
          return;
        }
        if (useRadioStore.getState().active) {
          e.preventDefault();
          void useRadioStore.getState().stopRadio();
        } else if (state.currentTrack) {
          e.preventDefault();
          void state.togglePlayPause();
        }
      } else if (e.code === "ArrowRight" && !e.defaultPrevented && !ctrlOrMeta && !e.altKey && state.currentTrack) {
        e.preventDefault();
        void state.seekMs(state.positionMs + 5000);
      } else if (e.code === "ArrowLeft" && !e.defaultPrevented && !ctrlOrMeta && !e.altKey && state.currentTrack) {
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
      const darkOnly =
        activeSchemeModes.length === 1 && activeSchemeModes[0] === "dark";
      root.dataset.transitions = "suspended";
      root.dataset.mode = darkOnly ? "dark" : resolveEffectiveMode(mode);
      root.dataset.palette = activeSkinId === "clean" ? palette : "clean";
      root.dataset.skin = activeSkinId;
      root.dataset.layout = activeLayout;
      root.dataset.tuiCover = String(activeParams.cover ?? "off");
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
  }, [mode, palette, activeSkinId, activeLayout, activeSchemeModes, activeParams]);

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

  const activeShell = getSkinShell(activeLayout);
  const DesktopShellComponent = activeShell.DesktopShell;
  const MiniShellComponent = activeShell.MiniPlayerShell ?? MiniPlayer;

  if (miniPlayer) {
    return (
      <>
        <MiniShellComponent />
        <ContextMenu />
        <MetadataEditorModal />
      </>
    );
  }

  return (
    <>
      <DesktopShellComponent />
      <ContextMenu />
      <MetadataEditorModal />
    </>
  );
}
