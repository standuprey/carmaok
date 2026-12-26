import type { Cue } from "@/lib/types";

const TIMING = /^(\d+):(\d{2}):(\d{2})[,.](\d{1,3})\s*-->\s*(\d+):(\d{2}):(\d{2})[,.](\d{1,3})/;
const MAX_CUE_CHARS = 90;
const MAX_CUE_WORDS = 18;

function splitClauses(text: string): string[] {
  const clauses: string[] = [];
  let current = "";
  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i];
    current += ch;
    const next = text[i + 1];
    if ((ch === "," || ch === ";") && (next === undefined || /\s/.test(next))) {
      const clause = current.trim();
      if (clause) clauses.push(clause);
      current = "";
    }
  }
  const tail = current.trim();
  if (tail) clauses.push(tail);
  return clauses;
}

function splitWords(text: string, maxChars: number, maxWords: number): string[] {
  const chunks: string[] = [];
  let line = "";
  let count = 0;
  for (const word of text.split(/\s+/)) {
    const candidate = line ? `${line} ${word}` : word;
    if (line && (candidate.length > maxChars || count >= maxWords)) {
      chunks.push(line);
      line = word;
      count = 1;
    } else {
      line = candidate;
      count += 1;
    }
  }
  if (line) chunks.push(line);
  return chunks;
}

export function splitCueText(raw: string): string[] {
  const trimmed = raw.trim();
  if (!trimmed) return [];
  const initialWords = trimmed.split(/\s+/);
  if (trimmed.length <= MAX_CUE_CHARS && initialWords.length <= MAX_CUE_WORDS) return [trimmed];
  const phrases: string[] = [];
  for (const rawLine of trimmed.split("\n")) {
    for (const part of rawLine.split(/ {2,}/)) {
      const cleaned = part.trim();
      if (!cleaned) continue;
      let current = "";
      for (let i = 0; i < cleaned.length; i += 1) {
        const ch = cleaned[i];
        current += ch;
        const next = cleaned[i + 1];
        if (/[.!?;]/.test(ch) && (next === undefined || /\s/.test(next))) {
          const sentence = current.trim();
          if (sentence) phrases.push(sentence);
          current = "";
        }
      }
      const tail = current.trim();
      if (tail) phrases.push(tail);
    }
  }
  const chunks: string[] = [];
  for (const phrase of phrases) {
    if (phrase.length <= MAX_CUE_CHARS && phrase.split(/\s+/).length <= MAX_CUE_WORDS) {
      chunks.push(phrase);
      continue;
    }
    for (const clause of splitClauses(phrase)) {
      if (clause.length <= MAX_CUE_CHARS && clause.split(/\s+/).length <= MAX_CUE_WORDS) {
        chunks.push(clause);
      } else {
        chunks.push(...splitWords(clause, MAX_CUE_CHARS, MAX_CUE_WORDS));
      }
    }
  }
  return chunks;
}

function splitLongCue(cue: Cue): Cue[] {
  const chunks = splitCueText(cue.text);
  if (chunks.length <= 1) return chunks.length === 1 ? [{ ...cue, text: chunks[0] }] : [];
  const weights = chunks.map((chunk) => Math.max(1, chunk.replace(/\s+/g, "").length));
  const total = weights.reduce((sum, weight) => sum + weight, 0) || 1;
  const span = Math.max(0, cue.end - cue.start);
  const cues: Cue[] = [];
  let cursor = cue.start;
  for (let i = 0; i < chunks.length; i += 1) {
    const end = i + 1 === chunks.length ? Math.max(cue.end, cursor) : cursor + (span * weights[i]) / total;
    cues.push({ start: cursor, end, text: chunks[i] });
    cursor = end;
  }
  return cues;
}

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
    // Preserve musical markers by normalizing separators only for long cues.
    for (const chunk of splitLongCue({ start, end, text })) {
      cues.push(chunk);
    }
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

export function upcomingCue(cues: Cue[], position: number, leadSeconds = 0.8): Cue | null {
  let lastStarted = -1;
  for (let index = 0; index < cues.length; index += 1) {
    if (cues[index].start <= position) lastStarted = index;
  }
  const next = cues[lastStarted + 1];
  if (!next || next.start < position) return null;
  return next.start - position <= leadSeconds + 1e-9 ? next : null;
}
