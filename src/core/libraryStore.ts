import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { create } from "zustand";
import type {
  AlbumDetail,
  AlbumMetadataUpdate,
  AlbumSort,
  AlbumSummary,
  AppInfo,
  ArtistDetail,
  ArtistSummary,
  FetchedCoverPreview,
  HistoryEntry,
  HomeFeed,
  LibraryTrack,
  ListeningStats,
  LoudnessProgress,
  LyricsResult,
  M3uImportSummary,
  MusicBrainzMatch,
  MusicFolder,
  PlaylistDetail,
  PlaylistSummary,
  ScanProgress,
  ScanSummary,
  SearchResults,
  SortDirection,
  TrackMetadataUpdate,
  TrackSortField,
  UnparsableFile,
} from "./types";

export type EditorTarget =
  | { type: "track"; track: LibraryTrack }
  | { type: "album"; detail: AlbumDetail };

interface LibraryState {
  initialized: boolean;
  appVersion: string;
  coverDir: string;
  autoRescanOnLaunch: boolean;
  autoWatchFolders: boolean;
  musicbrainzEnabled: boolean;
  folders: MusicFolder[];
  scanning: boolean;
  scanProgress: ScanProgress | null;
  lastScanSummary: ScanSummary | null;
  editorTarget: EditorTarget | null;

  albumSort: AlbumSort;
  albums: AlbumSummary[];
  recentAlbums: AlbumSummary[];
  selectedAlbum: AlbumDetail | null;

  artists: ArtistSummary[];
  selectedArtistId: number | null;
  selectedArtist: ArtistDetail | null;

  tracks: LibraryTrack[];
  favourites: LibraryTrack[];
  trackSortBy: TrackSortField;
  trackSortDir: SortDirection;
  homeFeed: HomeFeed | null;
  history: HistoryEntry[];
  listeningStats: ListeningStats | null;
  unparsableFiles: UnparsableFile[];
  analyzingLoudness: boolean;
  loudnessProgress: LoudnessProgress | null;
  playlists: PlaylistSummary[];
  selectedPlaylist: PlaylistDetail | null;
  searchResults: SearchResults | null;

  init: () => Promise<void>;
  setAutoRescan: (enabled: boolean) => Promise<void>;
  setDesktopSettings: (partial: {
    autoRescanOnLaunch?: boolean;
    autoWatchFolders?: boolean;
    musicbrainzEnabled?: boolean;
  }) => Promise<void>;
  addFolderDialog: () => Promise<void>;
  removeFolder: (folderId: number) => Promise<void>;
  reloadFolders: () => Promise<void>;
  reloadLibraryViews: () => Promise<void>;
  startScan: () => Promise<void>;

  setAlbumSort: (sort: AlbumSort) => Promise<void>;
  loadAlbums: () => Promise<void>;
  openAlbum: (albumId: number) => Promise<void>;
  closeAlbum: () => void;

  loadArtists: () => Promise<void>;
  selectArtist: (artistId: number) => Promise<void>;

  loadHomeFeed: () => Promise<void>;
  setTrackSort: (field: TrackSortField) => Promise<void>;
  loadTracks: () => Promise<void>;
  loadFavourites: () => Promise<void>;
  loadHistory: () => Promise<void>;
  loadListeningStats: () => Promise<void>;
  loadUnparsableFiles: () => Promise<void>;
  dismissUnparsableFile: (id: number) => Promise<void>;
  retryUnparsableFiles: () => Promise<void>;
  revealInExplorer: (path: string) => Promise<void>;
  startLoudnessAnalysis: () => Promise<void>;
  getLyrics: (trackId: number) => Promise<LyricsResult | null>;
  fetchOnlineLyrics: (trackId: number) => Promise<LyricsResult | null>;
  setLyricsOffset: (trackId: number, offsetMs: number) => Promise<number>;

  loadPlaylists: () => Promise<void>;
  openPlaylist: (playlistId: number) => Promise<void>;
  closePlaylist: () => void;
  createPlaylist: (name: string) => Promise<PlaylistSummary>;
  renamePlaylist: (playlistId: number, name: string) => Promise<void>;
  pickPlaylistCover: (playlistId: number) => Promise<boolean>;
  removePlaylistCover: (playlistId: number) => Promise<void>;
  deletePlaylist: (playlistId: number) => Promise<void>;
  addTrackToPlaylist: (playlistId: number, trackId: number) => Promise<void>;
  removePlaylistTrack: (playlistId: number, position: number) => Promise<void>;
  movePlaylistTrack: (playlistId: number, fromPos: number, toPos: number) => Promise<void>;
  exportPlaylistM3u8: (playlistId: number, defaultName: string) => Promise<number | null>;
  importPlaylistM3u8: () => Promise<M3uImportSummary | null>;

  openTrackEditor: (track: LibraryTrack) => void;
  openAlbumEditor: (albumId: number) => Promise<void>;
  closeEditor: () => void;
  updateTrackMetadata: (trackId: number, update: TrackMetadataUpdate) => Promise<void>;
  updateAlbumMetadata: (albumId: number, update: AlbumMetadataUpdate) => Promise<void>;
  searchMusicBrainz: (title: string, artist: string, album: string) => Promise<MusicBrainzMatch[]>;
  fetchMusicBrainzCover: (
    releaseMbid: string | null,
    releaseGroupMbid: string | null,
    directCoverUrl: string | null
  ) => Promise<FetchedCoverPreview | null>;

  toggleFavourite: (trackId: number) => Promise<void>;
  runSearch: (query: string) => Promise<void>;
}

let listenersAttached = false;

export function getCoverUrl(coverDir: string, hash: string | null, size: 300 | 800): string | null {
  if (!coverDir || !hash) return null;
  const sep = coverDir.includes("\\") ? "\\" : "/";
  const fullPath = `${coverDir}${sep}${size}${sep}${hash}.webp`;
  return convertFileSrc(fullPath);
}

export const useLibraryStore = create<LibraryState>((set, get) => ({
  initialized: false,
  appVersion: "",
  coverDir: "",
  autoRescanOnLaunch: true,
  autoWatchFolders: true,
  musicbrainzEnabled: false,
  folders: [],
  scanning: false,
  scanProgress: null,
  lastScanSummary: null,
  editorTarget: null,

  albumSort: "title",
  albums: [],
  recentAlbums: [],
  selectedAlbum: null,

  artists: [],
  selectedArtistId: null,
  selectedArtist: null,

  tracks: [],
  favourites: [],
  trackSortBy: "title",
  trackSortDir: "asc",
  homeFeed: null,
  history: [],
  listeningStats: null,
  unparsableFiles: [],
  analyzingLoudness: false,
  loudnessProgress: null,
  playlists: [],
  selectedPlaylist: null,
  searchResults: null,

  init: async () => {
    if (!listenersAttached) {
      listenersAttached = true;
      await listen<ScanProgress>("library:scan_progress", (event) => {
        set({ scanning: true, scanProgress: event.payload });
      });
      await listen<ScanSummary | null>("library:updated", async (event) => {
        const payload = event.payload;
        if (payload && typeof payload === "object") {
          set({ scanning: false, scanProgress: null, lastScanSummary: payload });
        } else {
          set({ scanning: false, scanProgress: null });
        }
        const curAlbumId = get().selectedAlbum?.album.id ?? null;
        const curArtistId = get().selectedArtistId;
        const curPlaylistId = get().selectedPlaylist?.playlist.id ?? null;
        await Promise.all([
          get().loadHomeFeed(),
          get().loadAlbums(),
          get().loadArtists(),
          get().loadTracks(),
          get().loadFavourites(),
          get().loadPlaylists(),
          get().loadHistory(),
          get().loadListeningStats(),
          get().loadUnparsableFiles(),
          curAlbumId !== null ? get().openAlbum(curAlbumId) : Promise.resolve(),
          curArtistId !== null ? get().selectArtist(curArtistId) : Promise.resolve(),
          curPlaylistId !== null ? get().openPlaylist(curPlaylistId) : Promise.resolve(),
        ]);
      });
      await listen<string>("library:scan_error", () => {
        set({ scanning: false, scanProgress: null });
      });
      await listen<number>("history:updated", () => {
        void get().loadHistory();
        void get().loadListeningStats();
        void get().loadHomeFeed();
      });
      await listen<LoudnessProgress>("loudness:progress", (event) => {
        set({ analyzingLoudness: true, loudnessProgress: event.payload });
      });
      await listen<number>("loudness:done", () => {
        set({ analyzingLoudness: false, loudnessProgress: null });
      });
    }

    const [info, folders] = await Promise.all([
      invoke<AppInfo>("get_app_info"),
      invoke<MusicFolder[]>("cmd_list_folders"),
    ]);

    set({
      initialized: true,
      appVersion: info.version,
      coverDir: info.cover_dir,
      autoRescanOnLaunch: info.auto_rescan_on_launch,
      autoWatchFolders: info.auto_watch_folders,
      musicbrainzEnabled: info.musicbrainz_enabled,
      folders,
    });

    await Promise.all([
      get().loadHomeFeed(),
      get().loadAlbums(),
      get().loadArtists(),
      get().loadTracks(),
      get().loadFavourites(),
      get().loadPlaylists(),
      get().loadHistory(),
      get().loadListeningStats(),
      get().loadUnparsableFiles(),
    ]);
  },

  setAutoRescan: async (enabled) => {
    await get().setDesktopSettings({ autoRescanOnLaunch: enabled });
  },

  setDesktopSettings: async (partial) => {
    const nextAutoRescan = partial.autoRescanOnLaunch ?? get().autoRescanOnLaunch;
    const nextAutoWatch = partial.autoWatchFolders ?? get().autoWatchFolders;
    const nextMb = partial.musicbrainzEnabled ?? get().musicbrainzEnabled;

    await invoke("cmd_set_desktop_settings", {
      settings: {
        auto_rescan_on_launch: nextAutoRescan,
        auto_watch_folders: nextAutoWatch,
        musicbrainz_enabled: nextMb,
      },
    });

    set({
      autoRescanOnLaunch: nextAutoRescan,
      autoWatchFolders: nextAutoWatch,
      musicbrainzEnabled: nextMb,
    });
  },

  addFolderDialog: async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Select Music Folder",
    });
    if (typeof selected !== "string" || !selected) return;
    await invoke<MusicFolder>("cmd_add_folder", { path: selected });
    const folders = await invoke<MusicFolder[]>("cmd_list_folders");
    set({ folders });
    await get().startScan();
  },

  removeFolder: async (folderId) => {
    await invoke("cmd_remove_folder", { folderId });
    const folders = await invoke<MusicFolder[]>("cmd_list_folders");
    set({ folders, selectedAlbum: null, selectedArtist: null });
    await Promise.all([
      get().loadHomeFeed(),
      get().loadAlbums(),
      get().loadArtists(),
      get().loadTracks(),
      get().loadFavourites(),
      get().loadPlaylists(),
      get().loadHistory(),
      get().loadListeningStats(),
      get().loadUnparsableFiles(),
    ]);
  },

  reloadFolders: async () => {
    const folders = await invoke<MusicFolder[]>("cmd_list_folders");
    set({ folders });
  },

  reloadLibraryViews: async () => {
    await Promise.all([
      get().reloadFolders(),
      get().loadAlbums(),
      get().loadArtists(),
      get().loadTracks(),
      get().loadFavourites(),
      get().loadHomeFeed(),
      get().loadHistory(),
      get().loadListeningStats(),
    ]);
  },

  startScan: async () => {
    const started = await invoke<boolean>("cmd_start_scan");
    if (started) {
      set({ scanning: true });
    }
  },

  setAlbumSort: async (sort) => {
    set({ albumSort: sort });
    await get().loadAlbums();
  },

  loadAlbums: async () => {
    const sort = get().albumSort;
    const [albums, recentAlbums] = await Promise.all([
      invoke<AlbumSummary[]>("cmd_get_albums", {
        offset: 0,
        limit: 5000,
        sort,
      }),
      sort === "recent"
        ? Promise.resolve<AlbumSummary[] | null>(null)
        : invoke<AlbumSummary[]>("cmd_get_albums", {
            offset: 0,
            limit: 5000,
            sort: "recent",
          }),
    ]);
    set({ albums, recentAlbums: recentAlbums ?? albums });
  },

  openAlbum: async (albumId) => {
    const detail = await invoke<AlbumDetail | null>("cmd_get_album_detail", { albumId });
    set({ selectedAlbum: detail });
  },

  closeAlbum: () => set({ selectedAlbum: null }),

  loadArtists: async () => {
    const artists = await invoke<ArtistSummary[]>("cmd_get_artists", {
      offset: 0,
      limit: 5000,
    });
    set({ artists });
    const currentId = get().selectedArtistId;
    if (artists.length > 0 && (currentId === null || !artists.some((a) => a.id === currentId))) {
      await get().selectArtist(artists[0].id);
    } else if (artists.length === 0) {
      set({ selectedArtistId: null, selectedArtist: null });
    }
  },

  selectArtist: async (artistId) => {
    set({ selectedArtistId: artistId });
    const detail = await invoke<ArtistDetail | null>("cmd_get_artist_detail", { artistId });
    set({ selectedArtist: detail });
  },

  loadHomeFeed: async () => {
    const homeFeed = await invoke<HomeFeed>("cmd_get_home_feed");
    set({ homeFeed });
  },

  setTrackSort: async (field) => {
    const { trackSortBy, trackSortDir } = get();
    const nextDir: SortDirection =
      trackSortBy === field
        ? trackSortDir === "asc"
          ? "desc"
          : "asc"
        : field === "play_count" || field === "duration"
        ? "desc"
        : "asc";
    set({ trackSortBy: field, trackSortDir: nextDir });
    await Promise.all([get().loadTracks(), get().loadFavourites()]);
  },

  loadTracks: async () => {
    const { trackSortBy, trackSortDir } = get();
    const tracks = await invoke<LibraryTrack[]>("cmd_get_tracks", {
      offset: 0,
      limit: 20000,
      onlyFavourites: false,
      sortBy: trackSortBy,
      sortDir: trackSortDir,
    });
    set({ tracks });
  },

  loadFavourites: async () => {
    const { trackSortBy, trackSortDir } = get();
    const favourites = await invoke<LibraryTrack[]>("cmd_get_tracks", {
      offset: 0,
      limit: 20000,
      onlyFavourites: true,
      sortBy: trackSortBy,
      sortDir: trackSortDir,
    });
    set({ favourites });
  },

  getLyrics: async (trackId) => {
    return invoke<LyricsResult | null>("cmd_get_lyrics", { trackId });
  },

  fetchOnlineLyrics: async (trackId) => {
    return invoke<LyricsResult | null>("cmd_fetch_online_lyrics", { trackId });
  },

  setLyricsOffset: async (trackId, offsetMs) => {
    return invoke<number>("cmd_set_lyrics_offset", { trackId, offsetMs });
  },

  loadHistory: async () => {
    const history = await invoke<HistoryEntry[]>("cmd_get_history", { limit: 100 });
    set({ history });
  },

  loadListeningStats: async () => {
    const listeningStats = await invoke<ListeningStats>("cmd_get_listening_stats");
    set({ listeningStats });
  },

  loadUnparsableFiles: async () => {
    const unparsableFiles = await invoke<UnparsableFile[]>("cmd_list_unparsable_files");
    set({ unparsableFiles });
  },

  dismissUnparsableFile: async (id) => {
    await invoke("cmd_dismiss_unparsable_file", { id });
    await get().loadUnparsableFiles();
  },

  retryUnparsableFiles: async () => {
    const started = await invoke<boolean>("cmd_retry_unparsable_files");
    if (started) set({ scanning: true });
  },

  revealInExplorer: async (path) => {
    await invoke("cmd_reveal_in_explorer", { path });
  },

  startLoudnessAnalysis: async () => {
    const started = await invoke<boolean>("cmd_analyze_library_loudness");
    if (started) set({ analyzingLoudness: true });
  },

  loadPlaylists: async () => {
    const playlists = await invoke<PlaylistSummary[]>("cmd_list_playlists");
    set({ playlists });
  },

  openPlaylist: async (playlistId) => {
    const detail = await invoke<PlaylistDetail | null>("cmd_get_playlist_detail", {
      playlistId,
    });
    set({ selectedPlaylist: detail });
  },

  closePlaylist: () => set({ selectedPlaylist: null }),

  createPlaylist: async (name) => {
    const created = await invoke<PlaylistSummary>("cmd_create_playlist", { name });
    await get().loadPlaylists();
    return created;
  },

  renamePlaylist: async (playlistId, name) => {
    await invoke("cmd_rename_playlist", { playlistId, name });
    await get().loadPlaylists();
    if (get().selectedPlaylist?.playlist.id === playlistId) {
      await get().openPlaylist(playlistId);
    }
  },

  pickPlaylistCover: async (playlistId) => {
    const selected = await open({
      multiple: false,
      title: "Choose Playlist Cover Image",
      filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    if (!selected || Array.isArray(selected)) return false;
    await invoke("cmd_set_playlist_cover", {
      playlistId,
      imagePath: selected,
    });
    await get().loadPlaylists();
    if (get().selectedPlaylist?.playlist.id === playlistId) {
      await get().openPlaylist(playlistId);
    }
    return true;
  },

  removePlaylistCover: async (playlistId) => {
    await invoke("cmd_set_playlist_cover", {
      playlistId,
      imagePath: null,
    });
    await get().loadPlaylists();
    if (get().selectedPlaylist?.playlist.id === playlistId) {
      await get().openPlaylist(playlistId);
    }
  },

  deletePlaylist: async (playlistId) => {
    await invoke("cmd_delete_playlist", { playlistId });
    if (get().selectedPlaylist?.playlist.id === playlistId) {
      set({ selectedPlaylist: null });
    }
    await get().loadPlaylists();
  },

  addTrackToPlaylist: async (playlistId, trackId) => {
    await invoke("cmd_add_tracks_to_playlist", { playlistId, trackIds: [trackId] });
    await get().loadPlaylists();
    if (get().selectedPlaylist?.playlist.id === playlistId) {
      await get().openPlaylist(playlistId);
    }
  },

  removePlaylistTrack: async (playlistId, position) => {
    await invoke("cmd_remove_playlist_track", { playlistId, position });
    await get().loadPlaylists();
    if (get().selectedPlaylist?.playlist.id === playlistId) {
      await get().openPlaylist(playlistId);
    }
  },

  movePlaylistTrack: async (playlistId, fromPos, toPos) => {
    if (fromPos === toPos) return;
    await invoke("cmd_move_playlist_track", { playlistId, fromPos, toPos });
    await get().loadPlaylists();
    if (get().selectedPlaylist?.playlist.id === playlistId) {
      await get().openPlaylist(playlistId);
    }
  },

  exportPlaylistM3u8: async (playlistId, defaultName) => {
    const safeName = defaultName.replace(/[\\/:*?"<>|]/g, "_");
    const targetPath = await save({
      defaultPath: `${safeName}.m3u8`,
      filters: [{ name: "M3U8 Playlist", extensions: ["m3u8", "m3u"] }],
      title: "Export Playlist",
    });
    if (!targetPath) return null;
    return invoke<number>("cmd_export_playlist_m3u8", {
      playlistId,
      outPath: targetPath,
    });
  },

  importPlaylistM3u8: async () => {
    const selected = await open({
      multiple: false,
      filters: [{ name: "M3U Playlists", extensions: ["m3u8", "m3u"] }],
      title: "Import M3U8 Playlist",
    });
    if (typeof selected !== "string" || !selected) return null;
    const summary = await invoke<M3uImportSummary>("cmd_import_playlist_m3u8", {
      m3uPath: selected,
    });
    await get().loadPlaylists();
    return summary;
  },

  openTrackEditor: (track) => {
    set({ editorTarget: { type: "track", track } });
  },

  openAlbumEditor: async (albumId) => {
    const detail = await invoke<AlbumDetail | null>("cmd_get_album_detail", { albumId });
    if (detail) {
      set({ editorTarget: { type: "album", detail } });
    }
  },

  closeEditor: () => {
    set({ editorTarget: null });
  },

  updateTrackMetadata: async (trackId, update) => {
    await invoke("cmd_update_track_metadata", { trackId, update });
  },

  updateAlbumMetadata: async (albumId, update) => {
    await invoke("cmd_update_album_metadata", { albumId, update });
  },

  searchMusicBrainz: async (title, artist, album) => {
    return invoke<MusicBrainzMatch[]>("cmd_search_musicbrainz", { title, artist, album });
  },

  fetchMusicBrainzCover: async (releaseMbid, releaseGroupMbid, directCoverUrl) => {
    return invoke<FetchedCoverPreview | null>("cmd_fetch_musicbrainz_cover", {
      releaseMbid,
      releaseGroupMbid,
      directCoverUrl,
    });
  },

  toggleFavourite: async (trackId) => {
    const nextFav = await invoke<boolean>("cmd_toggle_favourite", { trackId });
    const patch = (list: LibraryTrack[]) =>
      list.map((t) => (t.id === trackId ? { ...t, is_favourite: nextFav } : t));

    set((s) => ({
      tracks: patch(s.tracks),
      selectedAlbum: s.selectedAlbum
        ? { ...s.selectedAlbum, tracks: patch(s.selectedAlbum.tracks) }
        : null,
      selectedArtist: s.selectedArtist
        ? { ...s.selectedArtist, tracks: patch(s.selectedArtist.tracks) }
        : null,
      selectedPlaylist: s.selectedPlaylist
        ? { ...s.selectedPlaylist, tracks: patch(s.selectedPlaylist.tracks) }
        : null,
      searchResults: s.searchResults
        ? { ...s.searchResults, tracks: patch(s.searchResults.tracks) }
        : null,
      homeFeed: s.homeFeed
        ? {
            ...s.homeFeed,
            recently_played_tracks: patch(s.homeFeed.recently_played_tracks),
            most_played_tracks: patch(s.homeFeed.most_played_tracks),
          }
        : null,
    }));
    await Promise.all([get().loadFavourites(), get().loadHistory()]);
  },

  runSearch: async (query) => {
    const trimmed = query.trim();
    if (!trimmed) {
      set({ searchResults: null });
      return;
    }
    const results = await invoke<SearchResults>("cmd_search_library", {
      query: trimmed,
      limit: 40,
    });
    set({ searchResults: results });
  },
}));
