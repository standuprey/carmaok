import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import type { Song } from "@/lib/types";

interface SongEditDialogProps {
  song: Song | null;
  onOpenChange: (open: boolean) => void;
  onSave: (slug: string, name: string, youtubeUrl: string) => Promise<string | null>;
  onDelete: (slug: string) => Promise<string | null>;
}

export default function SongEditDialog({ song, onOpenChange, onSave, onDelete }: SongEditDialogProps) {
  const [name, setName] = useState("");
  const [youtubeUrl, setYoutubeUrl] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  const [deleting, setDeleting] = useState(false);

  useEffect(() => {
    if (!song) return;
    setName(song.name);
    setYoutubeUrl(song.youtubeUrl ?? "");
    setError(null);
    setBusy(false);
    setConfirmingDelete(false);
    setDeleting(false);
  }, [song]);

  const handleSave = async () => {
    if (!song || busy) return;
    setBusy(true);
    const result = await onSave(song.id, name, youtubeUrl);
    setBusy(false);
    if (result) {
      setError(result);
      return;
    }
    onOpenChange(false);
  };

  const handleDelete = async () => {
    if (!song || deleting) return;
    setDeleting(true);
    const result = await onDelete(song.id);
    setDeleting(false);
    if (result) {
      setConfirmingDelete(false);
      setError(result);
      return;
    }
    setConfirmingDelete(false);
    onOpenChange(false);
  };

  return (
    <>
    <Dialog
      open={song !== null}
      onOpenChange={(next) => {
        if (!next) {
          setError(null);
          setConfirmingDelete(false);
        }
        onOpenChange(next);
      }}
    >
      <DialogContent>
        <DialogTitle>Edit song</DialogTitle>
        <DialogDescription>Rename the song and optionally link a YouTube video for fullscreen playback.</DialogDescription>
        <div className="mt-5 flex flex-col gap-4">
          <div className="flex flex-col gap-2">
            <label htmlFor="edit-song-name" className="text-sm font-medium">
              Song name
            </label>
            <Input
              id="edit-song-name"
              autoFocus
              value={name}
              aria-invalid={Boolean(error)}
              onChange={(event) => {
                setName(event.target.value);
                if (error) setError(null);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") void handleSave();
              }}
              placeholder="My Song"
            />
          </div>
          <div className="flex flex-col gap-2">
            <label htmlFor="edit-youtube-url" className="text-sm font-medium">
              YouTube URL (optional)
            </label>
            <Input
              id="edit-youtube-url"
              value={youtubeUrl}
              onChange={(event) => {
                setYoutubeUrl(event.target.value);
                if (error) setError(null);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") void handleSave();
              }}
              placeholder="https://www.youtube.com/watch?v=..."
            />
          </div>
          {error ? <p className="text-xs text-destructive">{error}</p> : null}
        </div>
        <div className="mt-6 flex items-center justify-between gap-2">
          <Button
            variant="ghost"
            className="text-destructive hover:text-destructive"
            onClick={() => setConfirmingDelete(true)}
          >
            Delete
          </Button>
          <div className="flex gap-2">
            <Button variant="ghost" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button disabled={busy} onClick={() => void handleSave()}>
              Save
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
    <Dialog
      open={confirmingDelete}
      onOpenChange={(next) => {
        if (!deleting) setConfirmingDelete(next);
      }}
    >
      <DialogContent>
        <DialogTitle>Delete {song?.name}?</DialogTitle>
        <DialogDescription>
          This permanently removes the audio, stems, lyrics, and song details.
        </DialogDescription>
        <div className="mt-6 flex justify-end gap-2">
          <Button variant="ghost" disabled={deleting} onClick={() => setConfirmingDelete(false)}>
            Cancel
          </Button>
          <Button variant="destructive" disabled={deleting} onClick={() => void handleDelete()}>
            Delete
          </Button>
        </div>
      </DialogContent>
    </Dialog>
    </>
  );
}
