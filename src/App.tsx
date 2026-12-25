import FullscreenView from "@/components/FullscreenView";
import LibraryView from "@/components/LibraryView";
import PlayerView from "@/components/PlayerView";
import StopDialog from "@/components/StopDialog";
import { usePlayer } from "@/components/usePlayer";
import { useLibrary } from "@/lib/useLibrary";
import type { Song } from "@/lib/types";

export default function App() {
  const state = useLibrary();
  const player = usePlayer(state.selectedSong);

  const openPlayer = (song: Song) => {
    player.reset();
    state.openPlayer(song);
  };

  const backToLibrary = () => {
    player.reset();
    state.backToLibrary();
  };

  if (player.fullscreen && state.selectedSong) {
    return (
      <FullscreenView
        cues={player.cues}
        position={player.position}
        onTogglePlay={player.togglePlay}
        onExit={player.exitFullscreen}
      />
    );
  }

  return (
    <>
      {state.view === "player" && state.selectedSong ? (
        <PlayerView
          song={state.selectedSong}
          playing={player.playing}
          position={player.position}
          duration={player.duration}
          error={player.error}
          onBack={backToLibrary}
          onTogglePlay={player.toggleFromPlayer}
          onSeek={player.seek}
          onFullscreen={player.enterFullscreen}
        />
      ) : (
        <LibraryView
          songs={state.songs}
          converting={state.converting}
          recording={state.recording}
          elapsed={state.elapsed}
          error={state.error}
          onStartRecording={state.startRecording}
          onStopRecording={state.stopRecording}
          onRetry={state.retrySong}
          onRemove={state.removeSong}
          onOpen={openPlayer}
        />
      )}
      <StopDialog
        open={state.dialogOpen}
        onOpenChange={state.setDialogOpen}
        onConvert={state.convert}
        onDiscard={state.discard}
      />
    </>
  );
}
