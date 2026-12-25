import type { Cue } from "@/lib/types";

const TIMING = /^(\d+):(\d{2}):(\d{2})[,.](\d{1,3})\s*-->\s*(\d+):(\d{2}):(\d{2})[,.](\d{1,3})/;

function toSeconds(hours: string, minutes: string, seconds: string, millis: string): number {
  return (
    Number(hours) * 3600 +
    Number(minutes) * 60 +
    Number(seconds) +
    Number(millis.padEnd(3, "0")) / 1000
  );
}

export function parseSrt(contents: string): Cue[] {
  const normalized = contents.replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n");
  const blocks = normalized.split(/\n{2,}/);
  const cues: Cue[] = [];

  for (const block of blocks) {
    const lines = block.split("\n");
    const timingIndex = lines.findIndex((line) => TIMING.test(line.trim()));
    if (timingIndex === -1) continue;
    const match = TIMING.exec(lines[timingIndex].trim());
    if (!match) continue;
    const start = toSeconds(match[1], match[2], match[3], match[4]);
    const end = toSeconds(match[5], match[6], match[7], match[8]);
    const text = lines
      .slice(timingIndex + 1)
      .map((line) => line.trimEnd())
      .join("\n")
      .trim();
    if (!text) continue;
    cues.push({ start, end, text });
  }

  return cues;
}

export function activeCue(cues: Cue[], position: number): Cue | null {
  let active: Cue | null = null;
  for (const cue of cues) {
    if (cue.start <= position && position < cue.end) {
      if (!active || cue.start >= active.start) active = cue;
    }
  }
  return active;
}
