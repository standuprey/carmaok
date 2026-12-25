import FullscreenView from "@/components/FullscreenView";
import LibraryView from "@/components/LibraryView";
import PlayerView from "@/components/PlayerView";
import StopDialog from "@/components/StopDialog";
import { useLibrary } from "@/lib/useLibrary";

export default function App() {
  const state = useLibrary();

  if (state.fullscreen && state.selectedSong) {
    return (
      <FullscreenView
        position={state.position}
        onTogglePlay={state.togglePlay}
        onExit={() => state.setFullscreen(false)}
      />
    );
  }

  return (
    <>
      {state.view === "player" && state.selectedSong ? (
        <PlayerView
          song={state.selectedSong}
          playing={state.playing}
          position={state.position}
          onBack={state.backToLibrary}
          onTogglePlay={state.togglePlay}
          onSeek={state.setPosition}
          onFullscreen={() => state.setFullscreen(true)}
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
          onOpen={state.openPlayer}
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
