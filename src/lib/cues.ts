import type { Cue } from "@/lib/types";

export function activeCue(cues: Cue[], position: number): Cue | null {
  return cues.find((cue) => cue.start <= position && position < cue.end) ?? null;
}
