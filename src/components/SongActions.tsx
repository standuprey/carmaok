import { Pencil, RotateCw, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { Song } from "@/lib/types";

interface SongActionsProps {
  song: Song;
  converting: boolean;
  onRetry: (song: Song) => void;
  onEdit: (song: Song) => void;
  onRemove: (song: Song) => void;
}

export default function SongActions({ song, converting, onRetry, onEdit, onRemove }: SongActionsProps) {
  return (
    <div className="flex shrink-0 items-center gap-1">
      <Button variant="ghost" size="sm" aria-label={`Edit ${song.name}`} onClick={() => onEdit(song)}>
        <Pencil /> Edit
      </Button>
      <Button variant="outline" size="sm" disabled={converting} onClick={() => onRetry(song)}>
        <RotateCw /> Retry
      </Button>
      <Button variant="ghost" size="sm" onClick={() => onRemove(song)}>
        <Trash2 /> Remove
      </Button>
    </div>
  );
}
