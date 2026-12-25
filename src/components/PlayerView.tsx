import { ArrowLeft, Maximize2, Pause, Play } from "lucide-react";
import Header from "@/components/Header";
import { Button } from "@/components/ui/button";
import { formatTime } from "@/lib/utils";
import type { Song } from "@/lib/types";

interface PlayerViewProps {
  song: Song;
  playing: boolean;
  position: number;
  duration: number;
  error?: string | null;
  onBack: () => void;
  onTogglePlay: () => void;
  onSeek: (position: number) => void;
  onFullscreen: () => void;
}

export default function PlayerView({
  song,
  playing,
  position,
  duration,
  error,
  onBack,
  onTogglePlay,
  onSeek,
  onFullscreen,
}: PlayerViewProps) {
  return (
    <div className="min-h-full bg-background text-foreground">
      <Header />
      <main className="mx-auto flex w-full max-w-3xl flex-col gap-8 px-6 py-10">
        <Button variant="ghost" size="sm" className="w-fit" onClick={onBack}>
          <ArrowLeft /> Back to library
        </Button>
        <div>
          <p className="text-xs uppercase tracking-[0.2em] text-muted-foreground">Now playing</p>
          <h1 className="mt-2 text-3xl font-semibold tracking-tight">{song.name}</h1>
        </div>
        {error ? (
          <div
            role="alert"
            className="rounded-lg border border-destructive/40 bg-destructive/10 px-4 py-3 text-sm text-destructive"
          >
            {error}
          </div>
        ) : null}
        <div className="rounded-xl border border-border bg-card p-6">
          <input
            type="range"
            aria-label="Seek"
            min={0}
            max={duration || song.duration}
            step={0.1}
            value={position}
            onChange={(event) => onSeek(Number(event.target.value))}
            className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-muted accent-[#9fbfa9]"
          />
          <div className="mt-2 flex justify-between font-mono text-xs tabular-nums text-muted-foreground">
            <span>{formatTime(position)}</span>
            <span>{formatTime(duration || song.duration)}</span>
          </div>
          <div className="mt-5 flex items-center justify-between">
            <Button size="icon" variant="default" aria-label={playing ? "Pause" : "Play"} onClick={onTogglePlay}>
              {playing ? <Pause /> : <Play />}
            </Button>
            <Button variant="outline" onClick={onFullscreen}>
              <Maximize2 /> Full screen
            </Button>
          </div>
        </div>
      </main>
    </div>
  );
}
