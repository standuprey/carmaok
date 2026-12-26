import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";

interface AddYoutubeDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onAdd: (url: string) => Promise<string | null>;
}

export default function AddYoutubeDialog({ open, onOpenChange, onAdd }: AddYoutubeDialogProps) {
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const reset = () => {
    setUrl("");
    setError(null);
    setBusy(false);
  };

  const handleAdd = async () => {
    if (busy) return;
    setBusy(true);
    const result = await onAdd(url.trim());
    setBusy(false);
    if (result) {
      setError(result);
      return;
    }
    reset();
    onOpenChange(false);
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) reset();
        onOpenChange(next);
      }}
    >
      <DialogContent>
        <DialogTitle>Add YouTube URL</DialogTitle>
        <DialogDescription>
          Add a song or playlist URL. Each song is downloaded, split into stems, and transcribed.
        </DialogDescription>
        <div className="mt-5 flex flex-col gap-2">
          <label htmlFor="youtube-url" className="text-sm font-medium">
            YouTube URL
          </label>
          <Input
            id="youtube-url"
            autoFocus
            value={url}
            aria-invalid={Boolean(error)}
            onChange={(event) => {
              setUrl(event.target.value);
              if (error) setError(null);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") void handleAdd();
            }}
            placeholder="https://www.youtube.com/watch?v=..."
          />
          {error ? <p className="text-xs text-destructive">{error}</p> : null}
        </div>
        <div className="mt-6 flex justify-end gap-2">
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button disabled={busy || !url.trim()} onClick={() => void handleAdd()}>
            Add
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
