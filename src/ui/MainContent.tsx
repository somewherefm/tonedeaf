import { useLibraryStore } from "../core/libraryStore";
import { usePlayerStore } from "../core/playerStore";
import { isPluginEnabledInList, usePluginStore } from "../core/pluginStore";
import { AlbumDetail } from "./AlbumDetail";
import { AlbumGrid } from "./AlbumGrid";
import { ArtistView } from "./ArtistView";
import { HistoryView } from "./HistoryView";
import { HomeView } from "./HomeView";
import { PlaylistsView } from "./PlaylistsView";
import { RadioView } from "./RadioView";
import { SearchView } from "./SearchView";
import { SettingsView } from "./SettingsView";
import { StatsView } from "./StatsView";
import { TrackTable } from "./TrackTable";

export function MainContent() {
  const activeSection = usePlayerStore((s) => s.activeSection);
  const searchQuery = usePlayerStore((s) => s.searchQuery);
  const selectedAlbum = useLibraryStore((s) => s.selectedAlbum);
  const tracks = useLibraryStore((s) => s.tracks);
  const favourites = useLibraryStore((s) => s.favourites);
  const plugins = usePluginStore((s) => s.plugins);
  const radioEnabled = isPluginEnabledInList(plugins, "online-radio");
  const gdriveEnabled = isPluginEnabledInList(plugins, "google-drive");

  if (searchQuery.trim().length > 0) {
    return <SearchView query={searchQuery.trim()} />;
  }

  switch (activeSection) {
    case "home":
      return <HomeView />;
    case "stats":
      return <StatsView />;
    case "recent":
      return selectedAlbum ? <AlbumDetail /> : <AlbumGrid mode="recent" />;
    case "albums":
      return selectedAlbum ? <AlbumDetail /> : <AlbumGrid mode="all" />;
    case "gdrive":
      return gdriveEnabled ? (
        selectedAlbum ? <AlbumDetail /> : <AlbumGrid mode="gdrive" />
      ) : (
        <HomeView />
      );
    case "artists":
      return <ArtistView />;
    case "tracks":
      return (
        <TrackTable
          title="Songs"
          tracks={tracks}
          emptyMessage="No tracks indexed yet. Add a music folder in Settings."
        />
      );
    case "favourites":
      return (
        <TrackTable
          title="Favourite Songs"
          tracks={favourites}
          emptyMessage="Click the heart icon on any track to add it to Favourite Songs."
        />
      );
    case "history":
      return <HistoryView />;
    case "playlists":
      return <PlaylistsView />;
    case "radio":
      return radioEnabled ? <RadioView /> : <HomeView />;
    case "settings":
      return <SettingsView />;
  }
}
