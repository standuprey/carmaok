import Header from "@/components/Header";
import RecordButton from "@/components/RecordButton";
import SongRow from "@/components/SongRow";
import type { Song } from "@/lib/types";

interface LibraryViewProps {
  songs: Song[];
  converting: boolean;
  recording: boolean;
  elapsed: number;
  onStartRecording: () => void;
  onStopRecording: () => void;
  onOpen: (song: Song) => void;
  onRetry: (id: string) => void;
  onRemove: (id: string) => void;
}

export default function LibraryView({
  songs,
  converting,
  recording,
  elapsed,
  onStartRecording,
  onStopRecording,
  onOpen,
  onRetry,
  onRemove,
}: LibraryViewProps) {
  return (
    <div className="min-h-full bg-background text-foreground">
      <Header />
      <main className="mx-auto w-full max-w-3xl px-6 py-8">
        <div className="mb-6 flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">Library</h1>
            <p className="mt-1 text-sm text-muted-foreground">Sing a take, split the stems, read the lyrics.</p>
          </div>
          <RecordButton
            recording={recording}
            elapsed={elapsed}
            disabled={converting}
            onStart={onStartRecording}
            onStop={onStopRecording}
          />
        </div>
        {converting ? (
          <p className="mb-4 text-xs text-muted-foreground">Recording and retries are disabled while a song converts.</p>
        ) : null}
        {songs.length === 0 ? (
          <div className="rounded-xl border border-dashed border-border bg-card/50 px-6 py-16 text-center">
            <p className="text-base font-medium">No songs yet</p>
            <p className="mt-1 text-sm text-muted-foreground">Press Record to capture your first take.</p>
          </div>
        ) : (
          <div className="flex flex-col gap-2">
            {songs.map((song) => (
              <SongRow
                key={song.id}
                song={song}
                retryDisabled={converting}
                onOpen={onOpen}
                onRetry={onRetry}
                onRemove={onRemove}
              />
            ))}
          </div>
        )}
      </main>
    </div>
  );
}
