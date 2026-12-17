import { EqualizerPopover } from "../ui/EqualizerPopover";
import { MainContent } from "../ui/MainContent";
import { NowPlayingView } from "../ui/NowPlayingView";
import { PlayerBar } from "../ui/PlayerBar";
import { QueueDrawer } from "../ui/QueueDrawer";
import { Sidebar } from "../ui/Sidebar";
import { TitleBar } from "../ui/TitleBar";

export function CleanDesktopShell() {
  return (
    <div
      data-slot="shell"
      className="flex h-screen w-screen flex-col overflow-hidden"
    >
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main
          data-slot="main-content"
          className="min-w-0 flex-1 overflow-hidden"
        >
          <MainContent />
        </main>
        <QueueDrawer />
      </div>
      <PlayerBar />
      <NowPlayingView />
      <EqualizerPopover />
    </div>
  );
}
