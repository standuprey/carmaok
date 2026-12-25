import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";

interface StopDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onConvert: (name: string) => string | null;
  onDiscard: () => void;
}

export default function StopDialog({ open, onOpenChange, onConvert, onDiscard }: StopDialogProps) {
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);

  const reset = () => {
    setName("");
    setError(null);
  };

  const handleConvert = () => {
    const result = onConvert(name);
    if (result) {
      setError(result);
      return;
    }
    reset();
  };

  const handleDiscard = () => {
    reset();
    onDiscard();
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) {
          reset();
          onDiscard();
        } else onOpenChange(next);
      }}
    >
      <DialogContent>
        <DialogTitle>Save this take?</DialogTitle>
        <DialogDescription>Name the song, convert it to stems, or discard the recording.</DialogDescription>
        <div className="mt-5 flex flex-col gap-2">
          <label htmlFor="song-name" className="text-sm font-medium">
            Song name
          </label>
          <Input
            id="song-name"
            autoFocus
            value={name}
            aria-invalid={Boolean(error)}
            onChange={(event) => {
              setName(event.target.value);
              if (error) setError(null);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") handleConvert();
            }}
            placeholder="My Song"
          />
          {error ? <p className="text-xs text-destructive">{error}</p> : null}
        </div>
        <div className="mt-6 flex justify-end gap-2">
          <Button variant="ghost" onClick={handleDiscard}>
            Discard
          </Button>
          <Button onClick={handleConvert}>Convert</Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
