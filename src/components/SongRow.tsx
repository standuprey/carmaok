import { Loader2, RotateCw, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { formatTime } from "@/lib/utils";
import type { Song } from "@/lib/types";

interface SongRowProps {
  song: Song;
  retryDisabled: boolean;
  onOpen: (song: Song) => void;
  onRetry: (id: string) => void;
  onRemove: (id: string) => void;
}

export default function SongRow({ song, retryDisabled, onOpen, onRetry, onRemove }: SongRowProps) {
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
      className={`flex flex-col gap-2 rounded-lg border border-border bg-card px-4 py-3 transition-colors sm:flex-row sm:items-center sm:justify-between ${
        ready ? "cursor-pointer hover:border-primary/60" : ""
      }`}
    >
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <span className="truncate font-medium">{song.name}</span>
          <span
            className={`rounded-full px-2 py-0.5 text-[11px] font-medium ${
              song.status === "ready"
                ? "bg-primary/15 text-primary"
                : song.status === "converting"
                  ? "bg-secondary text-muted-foreground"
                  : "bg-destructive/15 text-destructive"
            }`}
          >
            {song.status === "ready" ? "Ready" : song.status === "converting" ? "Converting" : "Failed"}
          </span>
        </div>
        {song.status === "failed" && song.error ? (
          <p className="mt-1 text-xs text-destructive">{song.error}</p>
        ) : null}
        {ready ? (
          <p className="mt-1 text-xs text-muted-foreground">{formatTime(song.duration)} · Tap to play</p>
        ) : null}
      </div>
      {song.status === "converting" ? (
        <span className="flex items-center gap-2 text-xs text-muted-foreground">
          <Loader2 className="size-4 animate-spin" /> Working
        </span>
      ) : null}
      {song.status !== "converting" ? (
        <div className="flex items-center gap-2" onClick={(event) => event.stopPropagation()}>
          {song.status === "failed" ? (
            <Button size="sm" variant="outline" disabled={retryDisabled} onClick={() => onRetry(song.id)}>
              <RotateCw /> Retry
            </Button>
          ) : null}
          <Button size="sm" variant="ghost" onClick={() => onRemove(song.id)}>
            <Trash2 /> Remove
          </Button>
        </div>
      ) : null}
    </div>
  );
}
