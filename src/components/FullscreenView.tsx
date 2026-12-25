import { useEffect } from "react";
import { activeCue } from "@/lib/srt";
import type { Cue } from "@/lib/types";

interface FullscreenViewProps {
  cues: Cue[];
  position: number;
  onTogglePlay: () => void;
  onExit: () => void;
}

export default function FullscreenView({ cues, position, onTogglePlay, onExit }: FullscreenViewProps) {
  const cue = activeCue(cues, position);

  useEffect(() => {
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onExit();
      } else if (event.key === " ") {
        event.preventDefault();
        onTogglePlay();
      }
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [onTogglePlay, onExit]);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-background px-10" data-testid="fullscreen">
      {cue ? (
        <p className="max-w-6xl text-center text-5xl font-medium leading-tight tracking-tight text-foreground md:text-7xl">
          {cue.text}
        </p>
      ) : null}
    </div>
  );
}
