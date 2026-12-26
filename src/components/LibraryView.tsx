import { useState } from "react";
import { MicVocal, RotateCw, Search } from "lucide-react";
import AddYoutubeDialog from "@/components/AddYoutubeDialog";
import Header from "@/components/Header";
import SongEditDialog from "@/components/SongEditDialog";
import SongRow from "@/components/SongRow";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import type { ImportProgress, RetryProgress, Song } from "@/lib/types";

interface LibraryViewProps {
  songs: Song[];
  converting: boolean;
  importing: boolean;
  importProgress: ImportProgress | null;
  retrying: boolean;
  retryProgress: RetryProgress | null;
  error: string | null;
  recordingSlug: string | null;
  onAddYoutube: (url: string) => Promise<string | null>;
  onToggleRecording: (song: Song) => void;
  onOpenSettings: () => void;
  onRetry: (song: Song) => void;
  onRetryAllFailed: () => void;
  onEditSong: (slug: string, name: string, youtubeUrl: string) => Promise<string | null>;
  onDeleteSong: (slug: string) => Promise<string | null>;
  onRemove: (song: Song) => void;
  onOpen: (song: Song) => void;
}

export default function LibraryView({
  songs,
  converting,
  importing,
  importProgress,
  retrying,
  retryProgress,
  error,
  recordingSlug,
  onAddYoutube,
  onToggleRecording,
  onOpenSettings,
  onRetry,
  onRetryAllFailed,
  onEditSong,
  onDeleteSong,
  onRemove,
  onOpen,
}: LibraryViewProps) {
  const [query, setQuery] = useState("");
  const [editingSong, setEditingSong] = useState<Song | null>(null);
  const [addOpen, setAddOpen] = useState(false);
  const failedCount = songs.filter(
    (song) =>
      song.status === "failed" ||
      song.status === "recorded" ||
      song.status === "bad_transcription",
  ).length;
  const needle = query.trim().toLowerCase();
  const visibleSongs = needle
    ? songs.filter((song) =>
        [song.name, song.status, song.error ?? ""].some((value) => value.toLowerCase().includes(needle)),
      )
    : songs;

  return (
    <div className="min-h-full bg-background text-foreground">
      <Header onOpenSettings={onOpenSettings} />
      <main className="mx-auto w-full max-w-3xl px-6 py-8">
        <div className="mb-6 flex flex-wrap items-center justify-end gap-4">
          {failedCount > 0 ? (
            <Button
              variant="secondary"
              size="lg"
              disabled={converting || importing || retrying}
              onClick={onRetryAllFailed}
            >
              <RotateCw /> Retry all failed
            </Button>
          ) : null}
          <Button
            variant="destructive"
            size="lg"
            disabled={converting || importing}
            onClick={() => setAddOpen(true)}
          >
            <MicVocal /> YouTube 2 Carmaoke
          </Button>
        </div>
        {error ? (
          <div
            role="alert"
            className="mb-4 rounded-lg border border-destructive/40 bg-destructive/10 px-4 py-3 text-sm text-destructive"
          >
            {error}
          </div>
        ) : null}
        {retryProgress && (retryProgress.active || retryProgress.error) ? (
          <div
            role="status"
            data-testid="retry-progress"
            className="mb-4 rounded-lg border border-border bg-card px-4 py-3 text-sm"
          >
            {retryProgress.active ? (
              <p>
                {Math.min(retryProgress.completed + 1, retryProgress.total)}/{retryProgress.total} -{" "}
                {retryProgress.current ?? ""}...
              </p>
            ) : null}
            {retryProgress.error ? <p className="mt-1 text-xs text-destructive">{retryProgress.error}</p> : null}
          </div>
        ) : null}
        {importProgress && (importProgress.active || importProgress.error) ? (
          <div
            role="status"
            className="mb-4 rounded-lg border border-border bg-card px-4 py-3 text-sm"
          >
            {importProgress.active ? (
              <p>
                Importing YouTube: {importProgress.completed}/{importProgress.total}
                {importProgress.current ? ` — ${importProgress.current}` : ""}
              </p>
            ) : null}
            {importProgress.error ? <p className="mt-1 text-xs text-destructive">{importProgress.error}</p> : null}
          </div>
        ) : null}
        {converting || importing ? (
          <p className="mb-4 text-xs text-muted-foreground">
            YouTube import and retries are disabled while work is in progress.
          </p>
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
            <p className="mt-1 text-sm text-muted-foreground">Press YouTube 2 Carmaoke to add your first song.</p>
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
                recordingSlug={recordingSlug}
                onRetry={onRetry}
                onToggleRecording={onToggleRecording}
                onEdit={setEditingSong}
                onRemove={onRemove}
                onOpen={onOpen}
              />
            ))}
          </div>
        )}
      </main>
      <AddYoutubeDialog open={addOpen} onOpenChange={setAddOpen} onAdd={onAddYoutube} />
      <SongEditDialog
        song={editingSong}
        onOpenChange={(open) => !open && setEditingSong(null)}
        onSave={onEditSong}
        onDelete={onDeleteSong}
      />
    </div>
  );
}
