import { useEffect, useState } from "react";
import FullscreenView from "@/components/FullscreenView";
import LibraryView from "@/components/LibraryView";
import SettingsDialog from "@/components/SettingsDialog";
import { usePlayer } from "@/components/usePlayer";
import { getSettings } from "@/lib/backend";
import { useLibrary } from "@/lib/useLibrary";
import type { Song } from "@/lib/types";

export default function App() {
  const state = useLibrary();
  const [settingsOpen, setSettingsOpen] = useState(false);

  useEffect(() => {
    let cancelled = false;
    getSettings()
      .then((settings) => {
        if (!cancelled && !settings.openrouterApiKey.trim()) setSettingsOpen(true);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);
  const player = usePlayer(state.selectedSong);

  const openPlayer = (song: Song) => {
    player.reset();
    state.openPlayer(song);
  };

  const backToLibrary = () => {
    player.reset();
    state.backToLibrary();
  };

  if (state.selectedSong) {
    return (
      <>
        <FullscreenView
          cues={player.cues}
          words={player.words}
          youtubeUrl={state.selectedSong.youtubeUrl}
          playing={player.playing}
          position={player.position}
          duration={player.duration}
          onSeek={player.seek}
          onTogglePlay={player.togglePlay}
          onExit={backToLibrary}
        />
        {player.error ? (
          <div
            role="alert"
            className="fixed left-1/2 top-4 z-[60] -translate-x-1/2 rounded-lg border border-destructive/40 bg-destructive/10 px-4 py-3 text-sm text-destructive backdrop-blur"
          >
            {player.error}
          </div>
        ) : null}
      </>
    );
  }

  return (
    <>
      <LibraryView
        songs={state.songs}
        converting={state.converting}
        importing={state.importing}
        importProgress={state.importProgress}
        error={state.error}
        onAddYoutube={state.addYoutubeUrl}
        onOpenSettings={() => setSettingsOpen(true)}
        onRetry={state.retrySong}
        onEditSong={state.editSong}
        onDeleteSong={state.deleteSong}
        onRemove={state.removeSong}
        onOpen={openPlayer}
      />
      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />
    </>
  );
}
