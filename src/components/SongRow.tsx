import { Loader2, Pencil } from "lucide-react";
import SongActions from "@/components/SongActions";
import { Button } from "@/components/ui/button";
import { formatTime } from "@/lib/utils";
import type { Song } from "@/lib/types";

interface SongRowProps {
  song: Song;
  converting: boolean;
  onRetry: (song: Song) => void;
  onEdit: (song: Song) => void;
  onRemove: (song: Song) => void;
  onOpen: (song: Song) => void;
}

const STATUS_LABELS: Record<Song["status"], string> = {
  ready: "Ready",
  converting: "Converting",
  failed: "Failed",
  recorded: "Recorded",
};

export default function SongRow({ song, converting, onRetry, onEdit, onRemove, onOpen }: SongRowProps) {
  const ready = song.status === "ready";
  return (
    <div
      role={ready ? "button" : undefined}
      aria-label={ready ? `Open ${song.name}` : undefined}
      tabIndex={ready ? 0 : undefined}
      onClick={() => ready && onOpen(song)}
      onKeyDown={(event) => {
        if (ready && (event.key === "Enter" || event.key === " ")) onOpen(song);
      }}
      className={`flex items-center justify-between gap-2 rounded-lg border border-border bg-card px-4 py-3 transition-colors ${
        ready ? "cursor-pointer hover:border-primary/60" : ""
      }`}
    >
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <span className="truncate font-medium">{song.name}</span>
          {song.status !== "ready" ? (
            <span
              className={`rounded-full px-2 py-0.5 text-[11px] font-medium ${
                song.status === "failed"
                  ? "bg-destructive/15 text-destructive"
                  : "bg-secondary text-muted-foreground"
              }`}
            >
              {song.status === "converting" && song.progress != null
                ? `Converting ${song.progress}%`
                : STATUS_LABELS[song.status]}
            </span>
          ) : null}
        </div>
        {song.status === "failed" && song.error ? (
          <p className="mt-1 text-xs text-destructive">{song.error}</p>
        ) : null}
        {ready ? <p className="mt-1 text-xs text-muted-foreground">{formatTime(song.duration)}</p> : null}
      </div>
      {song.status === "converting" && song.progress == null ? (
        <span className="flex items-center gap-2 text-xs text-muted-foreground">
          <Loader2 className="size-4 animate-spin" /> Working
        </span>
      ) : null}
      {song.status === "converting" && song.progress != null ? (
        <div
          role="progressbar"
          aria-label="Conversion progress"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={song.progress}
          className="h-1.5 w-28 shrink-0 overflow-hidden rounded-full bg-secondary"
        >
          <div className="h-full rounded-full bg-primary" style={{ width: `${song.progress}%` }} />
        </div>
      ) : null}
      {ready ? (
        <Button
          variant="ghost"
          size="icon"
          aria-label={`Edit ${song.name}`}
          onClick={(event) => {
            event.stopPropagation();
            onEdit(song);
          }}
          onKeyDown={(event) => event.stopPropagation()}
        >
          <Pencil />
        </Button>
      ) : null}
      {song.status === "failed" ? (
        <SongActions
          song={song}
          converting={converting}
          onRetry={onRetry}
          onEdit={onEdit}
          onRemove={onRemove}
        />
      ) : null}
    </div>
  );
}
