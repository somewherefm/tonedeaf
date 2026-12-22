export type LibrarySection =
  | "home"
  | "stats"
  | "recent"
  | "albums"
  | "artists"
  | "tracks"
  | "favourites"
  | "history"
  | "playlists"
  | "radio"
  | "gdrive"
  | "settings";

export type RightDrawerTab = "queue" | "lyrics";

export type TrackSortField =
  | "title"
  | "artist"
  | "album"
  | "codec"
  | "play_count"
  | "duration";

export type SortDirection = "asc" | "desc";

export interface LibraryStats {
  total_tracks: number;
  total_albums: number;
  total_artists: number;
  total_duration_ms: number;
}

export interface HomeFeed {
  stats: LibraryStats;
  recently_added_albums: AlbumSummary[];
  heavy_rotation_albums: AlbumSummary[];
  recently_played_tracks: LibraryTrack[];
  most_played_tracks: LibraryTrack[];
}

export interface LyricLine {
  time_ms: number | null;
  text: string;
}

export interface LyricsResult {
  synced: boolean;
  lines: LyricLine[];
  source: string;
  offset_ms?: number;
}

export type ThemeMode = "system" | "light" | "dark";

export type ThemePalette =
  | "clean"
  | "rose-pine"
  | "catppuccin"
  | "gruvbox"
  | "tokyo-night";

export type GridDensity = "comfortable" | "compact";

export type AlbumSort = "title" | "artist" | "year" | "recent";

export interface AppInfo {
  name: string;
  version: string;
  cover_dir: string;
  auto_rescan_on_launch: boolean;
  auto_watch_folders: boolean;
  musicbrainz_enabled: boolean;
}

export interface TrackMetadataUpdate {
  title: string;
  artist: string;
  album_artist: string | null;
  album: string;
  genre: string | null;
  year: number | null;
  track_number: number | null;
  disc_number: number | null;
  cover_image_path: string | null;
  remove_cover: boolean;
}

export interface AlbumMetadataUpdate {
  album: string;
  album_artist: string;
  year: number | null;
  genre: string | null;
  cover_image_path: string | null;
  remove_cover: boolean;
}

export interface MusicBrainzMatch {
  recording_mbid: string;
  release_mbid: string | null;
  release_group_mbid: string | null;
  title: string;
  artist: string;
  album: string;
  genre: string | null;
  year: number | null;
  track_number: number | null;
  score: number;
  direct_cover_url: string | null;
  source: string;
}

export interface FetchedCoverPreview {
  cover_hash: string;
  image_path: string;
}

export interface MusicFolder {
  id: number;
  path: string;
  last_scanned_at: number | null;
  source_kind: "local" | "gdrive";
  remote_id: string | null;
  display_name: string | null;
}

export interface AlbumSummary {
  id: number;
  title: string;
  artist_id: number;
  artist: string;
  year: number | null;
  cover_hash: string | null;
  track_count: number;
  total_duration_ms: number;
  source_kind: "local" | "gdrive" | "mixed";
  is_pinned_offline: boolean;
  play_count?: number;
}

export interface ArtistSummary {
  id: number;
  name: string;
  album_count: number;
  track_count: number;
  cover_hash: string | null;
}

export interface LibraryTrack {
  id: number;
  album_id: number;
  artist_id: number;
  path: string;
  title: string;
  artist: string;
  album: string;
  genre: string | null;
  codec: string;
  bitrate_kbps: number | null;
  sample_rate: number | null;
  channels: number | null;
  track_number: number | null;
  disc_number: number | null;
  duration_ms: number;
  cover_hash: string | null;
  play_count: number;
  is_favourite: boolean;
  source_kind: "local" | "gdrive";
  remote_id: string | null;
  cache_state: "local" | "remote" | "cached" | "pinned";
}

export interface GdriveStatus {
  enabled: boolean;
  client_id_configured: boolean;
  client_id: string;
  has_client_secret: boolean;
  connected: boolean;
  session_expired: boolean;
  account_email: string | null;
  cache_bytes_used: number;
  cache_pinned_bytes: number;
  cache_limit_bytes: number;
}

export interface GdriveFolderItem {
  id: string;
  name: string;
}

export interface GdrivePinProgress {
  active: boolean;
  completed: number;
  total: number;
  label: string;
  album_id?: number | null;
  track_id?: number | null;
}

export type TrackSummary = LibraryTrack;

export interface AlbumDetail {
  album: AlbumSummary;
  tracks: LibraryTrack[];
}

export interface ArtistDetail {
  artist: ArtistSummary;
  albums: AlbumSummary[];
  tracks: LibraryTrack[];
}

export interface SearchResults {
  albums: AlbumSummary[];
  artists: ArtistSummary[];
  tracks: LibraryTrack[];
}

export interface ScanProgress {
  scanned: number;
  total: number;
  current_file: string;
}

export interface ScanSummary {
  total_files: number;
  added: number;
  updated: number;
  unchanged: number;
  relinked: number;
  marked_missing: number;
  errors: number;
}

export type PlaybackStatus = "stopped" | "playing" | "paused";

export interface PlaybackStatePayload {
  status: PlaybackStatus;
  track: LibraryTrack | null;
  position_ms: number;
  duration_ms: number;
  volume: number;
}

export interface PlaybackPositionPayload {
  position_ms: number;
  duration_ms: number;
}

export interface AudioDeviceInfo {
  id: string;
  name: string;
  is_default: boolean;
}

export type RepeatMode = "off" | "all" | "one";

export interface QueueSnapshot {
  items: LibraryTrack[];
  active_order: number[];
  cursor: number | null;
  current_track: LibraryTrack | null;
  shuffle_enabled: boolean;
  repeat_mode: RepeatMode;
  queue_source: string | null;
  mix_start_index?: number | null;
}

export interface PlaylistSummary {
  id: number;
  name: string;
  track_count: number;
  total_duration_ms: number;
  cover_hash: string | null;
  has_custom_cover?: boolean;
}

export interface PlaylistDetail {
  playlist: PlaylistSummary;
  tracks: LibraryTrack[];
}

export interface HistoryEntry {
  history_id: number;
  played_at: number;
  track: LibraryTrack;
}

export type ReplayGainMode = "off" | "track" | "album";

export type EqMode = "graphic" | "parametric";

export type EqFilterType =
  | "peaking"
  | "low_shelf"
  | "high_shelf"
  | "low_pass"
  | "high_pass"
  | "band_pass";

export type EqChannel = "stereo" | "left" | "right";

export interface ParametricBand {
  enabled: boolean;
  filter_type: EqFilterType;
  freq_hz: number;
  gain_db: number;
  q: number;
  channel: EqChannel;
}

export interface StoredParametricPreset {
  preamp_db: number;
  bands: ParametricBand[];
}

export interface AutoEqPresetDescriptor {
  id: string;
  name: string;
  category: string;
  target: string;
  preamp_db: number;
  bands: ParametricBand[];
}

export interface ParsedAutoEqProfile {
  name: string;
  preamp_db: number;
  bands: ParametricBand[];
  warnings: string[];
}

export interface SignalPathSnapshot {
  source_codec: string | null;
  source_sample_rate: number | null;
  source_bit_depth: number | null;
  source_channels: number | null;
  resampled: boolean;
  output_sample_rate: number;
  output_device: string;
  output_sample_format: string;
  eq_active: boolean;
  eq_mode: string;
  eq_band_count: number;
  preamp_db: number;
  replaygain_db: number | null;
  playback_speed: number;
  limiter_active: boolean;
  output_mode: string;
  bit_perfect: boolean;
}

export interface AutoEqIndexEntry {
  name: string;
  source: string;
  rig: string;
  form_factor: string;
  rel_path: string;
}

export interface AutoEqSearchResponse {
  entries: AutoEqIndexEntry[];
  total_indexed: number;
  from_cache: boolean;
  stale_warning: string | null;
}

export interface EqSettingsPayload {
  enabled: boolean;
  gains_db: number[];
  preset: string;
  device_key?: string;
  device_label?: string;
  custom_presets?: Record<string, number[]>;
  mode?: EqMode;
  preamp_db?: number;
  parametric_bands?: ParametricBand[];
  parametric_preset?: string;
  custom_parametric_presets?: Record<string, StoredParametricPreset>;
}

export interface AudioPrefsPayload {
  playback_speed: number;
  crossfade_ms: number;
  exponential_volume: boolean;
  auto_mix_enabled: boolean;
  audiophile_mode?: boolean;
  exclusive_mode?: boolean;
}

export interface UnparsableFile {
  id: number;
  path: string;
  reason: string;
  detected_at: number;
}

export interface LoudnessProgress {
  analyzed: number;
  total: number;
  current_title: string;
}

export interface M3uImportSummary {
  playlist: PlaylistSummary;
  imported_count: number;
  skipped_count: number;
}

export interface DailyPlayCount {
  date: string;
  count: number;
}

export interface ArtistPlayStat {
  artist_id: number;
  name: string;
  plays: number;
}

export interface ListeningStats {
  total_plays: number;
  total_listening_ms: number;
  daily_counts: DailyPlayCount[];
  hourly_counts: number[];
  weekday_counts: number[];
  top_artists: ArtistPlayStat[];
}

export interface MetadataUpdateResult {
  deferred: boolean;
}

export interface ArtworkAccent {
  light_hex: string;
  dark_hex: string;
  mesh_hexes?: string[];
}

export interface ThemeSettingsPayload {
  mode: ThemeMode;
  palette: ThemePalette;
  density: GridDensity;
  artwork_accent: boolean;
}

export interface SkinParameterSpec {
  id: string;
  label: string;
  type: "boolean" | "select" | "range";
  default: boolean | string | number;
  options?: string[];
  min?: number;
  max?: number;
  step?: number;
}

export interface SkinSchemeInfo {
  id: string;
  name: string;
  modes: string[];
}

export interface SkinSummary {
  id: string;
  name: string;
  author: string;
  version: string;
  description?: string | null;
  base_layout: string;
  builtin: boolean;
  sha256: string;
  cache_dir?: string | null;
  schemes: SkinSchemeInfo[];
  parameters: SkinParameterSpec[];
}

export interface LocalSkinInspection {
  id: string;
  name: string;
  author: string;
  version: string;
  description?: string | null;
  base_layout: string;
  sha256: string;
  asset_count: number;
}

export interface ActiveSkinPayload {
  skinId: string;
  schemeId: string;
  schemeModes: string[];
  baseLayout: string;
  params: Record<string, boolean | string | number>;
  cssTemplate: string;
  assetFiles: Record<string, string>;
  warnings: string[];
}

export interface NetworkLogEntry {
  id: number;
  timestamp: number;
  host: string;
  purpose: string;
  bytes: number;
  blocked: boolean;
}

export interface NetworkSettingsSnapshot {
  offline_mode: boolean;
  plugin_allowlists: Record<string, string[]>;
}

export interface SidebarItemContribution {
  id: string;
  label: string;
  icon: string;
  section: string;
  shortcut_hint?: string | null;
}

export interface ViewContribution {
  id: string;
  title: string;
}

export interface PluginContributions {
  sidebar_items: SidebarItemContribution[];
  views: ViewContribution[];
  settings_sections: { id: string; label: string }[];
  context_menu_actions: { id: string; label: string; target: string }[];
  now_playing_badges: { id: string; label: string }[];
}

export interface PluginDescriptor {
  id: string;
  name: string;
  version: string;
  author: string;
  description: string;
  module?: string;
  builtin: boolean;
  enabled: boolean;
  default_allowed_hosts: string[];
  contributions: PluginContributions;
}

export interface LocalPluginInspection {
  id: string;
  name: string;
  author: string;
  version: string;
  description: string;
  module: string;
  sha256: string;
  default_allowed_hosts: string[];
}

export interface RadioStation {
  stationuuid: string;
  name: string;
  url_resolved: string;
  country: string;
  tags: string;
  favicon: string;
  bitrate: number;
  codec: string;
  votes: number;
  clickcount: number;
}

export interface RadioFavourite {
  stationuuid: string;
  name: string;
  country: string;
  tags: string;
  favicon: string;
  last_url: string;
  bitrate: number;
  codec: string;
  unavailable: boolean;
  added_at: number;
}

export interface RadioHistoryEntry {
  id: number;
  stationuuid: string;
  name: string;
  country: string;
  tags: string;
  stream_title?: string | null;
  played_at: number;
}

export interface LocalResumeSnapshot {
  track_id: number;
  title: string;
  artist: string;
  album: string;
  position_ms: number;
}

export interface RadioStatePayload {
  active: boolean;
  stream_state: string;
  station: RadioStation | null;
  stream_title: string | null;
  error: string | null;
  reconnect_attempt: number;
  resume_snapshot: LocalResumeSnapshot | null;
}

export type MarketplaceItemType = "skin" | "plugin" | "snippet";

export interface MarketplaceEntry {
  id: string;
  name: string;
  author: string;
  version: string;
  description: string;
  type: MarketplaceItemType;
  download_url: string;
  sha256: string;
  size: number;
  min_app_version: string;
  api_version: number;
  base_layout?: string | null;
  module?: string | null;
  tags: string[];
  repo_url?: string | null;
}

export interface MarketplaceCatalogItem {
  entry: MarketplaceEntry;
  compatible: boolean;
  incompatibility_reason?: string | null;
  installed: boolean;
  installed_version?: string | null;
  update_available: boolean;
}

export interface MarketplaceCatalogResponse {
  items: MarketplaceCatalogItem[];
  last_updated_unix?: number | null;
  from_cache: boolean;
  stale_warning?: string | null;
  etag?: string | null;
  index_url: string;
}

export interface GithubRepoResolution {
  repo_full_name: string;
  release_tag: string;
  asset_name: string;
  download_url: string;
  size: number;
  sha256: string;
  inspection: LocalSkinInspection;
  staged_path: string;
}
