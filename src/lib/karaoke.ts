import type { WordTiming } from "@/lib/types";

export interface KaraokeSyllable {
  text: string;
  charStart: number;
  charEnd: number;
  start: number;
  end: number;
  wordIndex: number;
}

export interface KaraokeState {
  syllables: KaraokeSyllable[];
  activeSyllable: number;
  activeWord: number;
  withinSyllable: number;
  charProgress: number;
  started: boolean;
  holding: boolean;
  timed: boolean;
}

export function estimateSyllables(word: string): number {
  return splitIntoSyllables(word).length;
}

function isVowel(ch: string): boolean {
  return /[aeiouy]/.test(ch.toLowerCase());
}

export function splitIntoSyllables(word: string): string[] {
  const groups: number[] = [];
  for (let i = 0; i < word.length; ) {
    if (isVowel(word[i])) {
      groups.push(i);
      while (i < word.length && isVowel(word[i])) i += 1;
    } else {
      i += 1;
    }
  }
  if (groups.length <= 1) return [word];
  const starts = [0];
  for (let g = 1; g < groups.length; g += 1) {
    let previousEnd = groups[g - 1];
    while (previousEnd < word.length && isVowel(word[previousEnd])) previousEnd += 1;
    const nextStart = groups[g];
    const clusterLength = Math.max(0, nextStart - previousEnd);
    starts.push(previousEnd + Math.floor(clusterLength / 2));
  }
  const pieces: string[] = [];
  for (let i = 0; i < starts.length; i += 1) {
    const start = starts[i];
    const end = starts[i + 1] ?? word.length;
    if (start < end) pieces.push(word.slice(start, end));
  }
  return pieces.length ? pieces : [word];
}

function normalizeWord(word: string): string {
  return word.toLowerCase().replace(/[^a-z0-9']/g, "");
}

function buildWordTimedSyllables(
  words: { text: string; charStart: number; charEnd: number; wordIndex: number; pieces: { text: string; charStart: number; charEnd: number }[] }[],
  timings: WordTiming[],
  cueStart: number,
  cueEnd: number,
): KaraokeSyllable[] | null {
  const normalizedTimings = timings
    .filter((timing) => timing.end > cueStart - 0.2 && timing.start < cueEnd + 0.2)
    .map((timing) => ({ timing, key: normalizeWord(timing.word) }))
    .filter((entry) => entry.key !== "");
  if (normalizedTimings.length === 0) return null;
  const result: KaraokeSyllable[] = [];
  let timingIndex = 0;
  for (const word of words) {
    const key = normalizeWord(word.text);
    let found: WordTiming | null = null;
    for (let j = timingIndex; j < normalizedTimings.length; j += 1) {
      if (normalizedTimings[j].key === key) {
        found = normalizedTimings[j].timing;
        timingIndex = j + 1;
        break;
      }
    }
    if (!found) return null;
    const count = word.pieces.length;
    const duration = Math.max(0, found.end - found.start) / count;
    word.pieces.forEach((piece, index) => {
      const start = found!.start + duration * index;
      const end = index === count - 1 ? found!.end : start + duration;
      result.push({
        text: piece.text,
        charStart: piece.charStart,
        charEnd: piece.charEnd,
        start,
        end,
        wordIndex: word.wordIndex,
      });
    });
  }
  return result.length ? result : null;
}

export function karaokeState(
  text: string,
  start: number,
  end: number,
  position: number,
  wordTimings?: WordTiming[] | null,
): KaraokeState {
  const rawWords: {
    text: string;
    charStart: number;
    charEnd: number;
    wordIndex: number;
    pieces: { text: string; charStart: number; charEnd: number }[];
  }[] = [];
  const rawSyllables: { text: string; charStart: number; charEnd: number; wordIndex: number }[] = [];
  let charIndex = 0;
  for (const token of text.split(/(\s+)/)) {
    if (!token) continue;
    if (token.trim()) {
      const wordIndex = rawWords.length;
      const pieces: { text: string; charStart: number; charEnd: number }[] = [];
      let pieceOffset = charIndex;
      for (const piece of splitIntoSyllables(token)) {
        const entry = {
          text: piece,
          charStart: pieceOffset,
          charEnd: pieceOffset + piece.length,
          wordIndex,
        };
        rawSyllables.push(entry);
        pieces.push(entry);
        pieceOffset += piece.length;
      }
      rawWords.push({
        text: token,
        charStart: charIndex,
        charEnd: charIndex + token.length,
        wordIndex,
        pieces,
      });
    }
    charIndex += token.length;
  }
  const totalChars = Math.max(1, text.length);
  const count = rawSyllables.length;
  const clamped = Math.min(end, position);
  if (count === 0) {
    return {
      syllables: [],
      activeSyllable: 0,
      activeWord: 0,
      withinSyllable: 0,
      charProgress: 0,
      started: false,
      holding: false,
      timed: false,
    };
  }

  const timed =
    wordTimings && wordTimings.length
      ? buildWordTimedSyllables(rawWords, wordTimings, start, end)
      : null;
  if (timed) {
    const syllables = timed.sort((a, b) => a.start - b.start);
    const active = syllables.findIndex((syllable) => clamped >= syllable.start && clamped < syllable.end);
    if (active !== -1) {
      const syllable = syllables[active];
      const withinSyllable = syllable.end > syllable.start ? (clamped - syllable.start) / (syllable.end - syllable.start) : 1;
      return {
        syllables,
        activeSyllable: active,
        activeWord: syllable.wordIndex,
        withinSyllable: Math.min(1, Math.max(0, withinSyllable)),
        charProgress:
          (syllable.charStart + withinSyllable * (syllable.charEnd - syllable.charStart)) / totalChars,
        started: true,
        holding: false,
        timed: true,
      };
    }
    if (clamped < syllables[0].start) {
      return {
        syllables,
        activeSyllable: 0,
        activeWord: syllables[0].wordIndex,
        withinSyllable: 0,
        charProgress: syllables[0].charStart / totalChars,
        started: false,
        holding: false,
        timed: true,
      };
    }
    let previous = 0;
    for (let i = 0; i < syllables.length; i += 1) {
      if (syllables[i].end <= clamped) previous = i;
    }
    const syllable = syllables[previous];
    return {
      syllables,
      activeSyllable: previous,
      activeWord: syllable.wordIndex,
      withinSyllable: 1,
      charProgress: (syllable.charStart + syllable.charEnd) / 2 / totalChars,
      started: true,
      holding: true,
      timed: true,
    };
  }

  const span = Math.max(0, end - start);
  const duration = span / count;
  const syllables: KaraokeSyllable[] = rawSyllables.map((syllable, index) => ({
    ...syllable,
    start: start + duration * index,
    end: index === count - 1 ? end : start + duration * (index + 1),
  }));
  let activeSyllable = Math.floor((clamped - start) / (duration || 1));
  activeSyllable = Math.min(count - 1, Math.max(0, activeSyllable));
  const syllable = syllables[activeSyllable];
  const withinSyllable =
    syllable.end > syllable.start
      ? Math.min(1, Math.max(0, (clamped - syllable.start) / (syllable.end - syllable.start)))
      : 0;
  const charProgress =
    (syllable.charStart + withinSyllable * (syllable.charEnd - syllable.charStart)) / totalChars;
  return {
    syllables,
    activeSyllable,
    activeWord: syllable.wordIndex,
    withinSyllable,
    charProgress,
    started: clamped >= start,
    holding: false,
    timed: false,
  };
}
