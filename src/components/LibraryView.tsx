import { useState } from "react";
import { Search } from "lucide-react";
import Header from "@/components/Header";
import RecordButton from "@/components/RecordButton";
import SongRow from "@/components/SongRow";
import { Input } from "@/components/ui/input";
import type { Song } from "@/lib/types";

interface LibraryViewProps {
  songs: Song[];
  converting: boolean;
  recording: boolean;
  elapsed: number;
  error: string | null;
  onStartRecording: () => void;
  onStopRecording: () => void;
  onRetry: (song: Song) => void;
  onRemove: (song: Song) => void;
  onOpen: (song: Song) => void;
}

export default function LibraryView({
  songs,
  converting,
  recording,
  elapsed,
  error,
  onStartRecording,
  onStopRecording,
  onRetry,
  onRemove,
  onOpen,
}: LibraryViewProps) {
  const [query, setQuery] = useState("");
  const needle = query.trim().toLowerCase();
  const visibleSongs = needle
    ? songs.filter((song) =>
        [song.name, song.status, song.error ?? ""].some((value) => value.toLowerCase().includes(needle)),
      )
    : songs;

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
            onStart={() => void onStartRecording()}
            onStop={() => void onStopRecording()}
          />
        </div>
        {error ? (
          <div
            role="alert"
            className="mb-4 rounded-lg border border-destructive/40 bg-destructive/10 px-4 py-3 text-sm text-destructive"
          >
            {error}
          </div>
        ) : null}
        {converting ? (
          <p className="mb-4 text-xs text-muted-foreground">Recording and retries are disabled while a song converts.</p>
        ) : null}
        {songs.length > 0 ? (
          <div className="relative mb-4">
            <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              aria-label="Search songs"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Search songs"
              className="pl-9"
            />
          </div>
        ) : null}
        {songs.length === 0 ? (
          <div className="rounded-xl border border-dashed border-border bg-card/50 px-6 py-16 text-center">
            <p className="text-base font-medium">No songs yet</p>
            <p className="mt-1 text-sm text-muted-foreground">Press Record to capture your first take.</p>
          </div>
        ) : visibleSongs.length === 0 ? (
          <div className="rounded-xl border border-dashed border-border bg-card/50 px-6 py-10 text-center">
            <p className="text-sm text-muted-foreground">No songs match this search.</p>
          </div>
        ) : (
          <div className="flex flex-col gap-2">
            {visibleSongs.map((song) => (
              <SongRow
                key={song.id}
                song={song}
                converting={converting}
                onRetry={onRetry}
                onRemove={onRemove}
                onOpen={onOpen}
              />
            ))}
          </div>
        )}
      </main>
    </div>
  );
}
