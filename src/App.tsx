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
  const [shiftPressed, setShiftPressed] = useState(false);
  const [withVocals, setWithVocals] = useState(false);

  useEffect(() => {
    const down = (event: KeyboardEvent) => {
      if (event.key === "Shift") setShiftPressed(true);
    };
    const up = (event: KeyboardEvent) => {
      if (event.key === "Shift") setShiftPressed(false);
    };
    const blur = () => setShiftPressed(false);
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("blur", blur);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("blur", blur);
    };
  }, []);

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
  const player = usePlayer(state.selectedSong, withVocals);

  const openPlayer = (song: Song) => {
    setWithVocals(shiftPressed);
    player.reset();
    state.openPlayer(song);
  };

  const backToLibrary = () => {
    setWithVocals(false);
    player.reset();
    state.backToLibrary();
  };

  const vocalsPill = shiftPressed ? (
    <div
      data-testid="with-vocals-pill"
      className="pointer-events-none fixed left-4 top-[66px] z-[70] rounded-full border border-yellow-300 bg-yellow-300 px-3 py-1 text-xs font-medium text-[#121518] shadow"
    >
      With vocals
    </div>
  ) : null;

  if (state.selectedSong) {
    return (
      <>
        {vocalsPill}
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
      {vocalsPill}
      <LibraryView
        songs={state.songs}
        converting={state.converting}
        importing={state.importing}
        importProgress={state.importProgress}
        retrying={state.retrying}
        retryProgress={state.retryProgress}
        error={state.error}
        recordingSlug={state.recordingSlug}
        onAddYoutube={state.addYoutubeUrl}
        onToggleRecording={(song) => void state.toggleRecording(song)}
        onOpenSettings={() => setSettingsOpen(true)}
        onRetry={state.retrySong}
        onRetryAllFailed={() => void state.retryAllFailed()}
        onEditSong={state.editSong}
        onDeleteSong={state.deleteSong}
        onRemove={state.removeSong}
        onOpen={openPlayer}
      />
      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />
    </>
  );
}
