import { Circle, Square } from "lucide-react";
import { Button } from "@/components/ui/button";
import { formatTime } from "@/lib/utils";

interface RecordButtonProps {
  recording: boolean;
  elapsed: number;
  disabled: boolean;
  onStart: () => void;
  onStop: () => void;
}

export default function RecordButton({ recording, elapsed, disabled, onStart, onStop }: RecordButtonProps) {
  return (
    <div className="flex items-center gap-3">
      {recording ? (
        <span className="font-mono text-sm tabular-nums text-muted-foreground" aria-live="polite">
          {formatTime(elapsed)}
        </span>
      ) : null}
      {recording ? (
        <Button variant="secondary" size="lg" onClick={onStop}>
          <Square className="fill-current" /> Stop
        </Button>
      ) : (
        <Button variant="destructive" size="lg" disabled={disabled} onClick={onStart}>
          <Circle className="fill-current" /> Record
        </Button>
      )}
    </div>
  );
}
