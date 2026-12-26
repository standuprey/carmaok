import { describe, expect, it } from "vitest";
import { estimateSyllables, karaokeState, splitIntoSyllables } from "@/lib/karaoke";

describe("karaoke timing", () => {
  it("splits words into syllable pieces without dropping characters", () => {
    expect(splitIntoSyllables("hello")).toEqual(["hel", "lo"]);
    expect(splitIntoSyllables("beautiful")).toEqual(["beau", "ti", "ful"]);
    expect(splitIntoSyllables("world")).toEqual(["world"]);
    expect(splitIntoSyllables("maybe")).toEqual(["may", "be"]);
    expect(splitIntoSyllables("rhythm")).toEqual(["rhythm"]);
    expect(splitIntoSyllables("hello").join("")).toBe("hello");
    expect(estimateSyllables("beautiful")).toBe(3);
    expect(estimateSyllables("123")).toBe(1);
  });

  it("tracks the active syllable and character progress across the cue", () => {
    const state = karaokeState("Hello world", 1, 3, 1.5);
    expect(state.syllables.map((syllable) => syllable.text)).toEqual(["Hel", "lo", "world"]);
    expect(state.syllables[0].start).toBe(1);
    expect(state.syllables[0].end).toBeCloseTo(1.667, 2);
    expect(state.activeSyllable).toBe(0);
    expect(state.withinSyllable).toBeCloseTo(0.75, 2);
    expect(state.charProgress).toBeCloseTo((0.75 * 3) / 11, 3);

    const late = karaokeState("Hello world", 1, 3, 2.7);
    expect(late.activeSyllable).toBe(2);
    expect(late.withinSyllable).toBeCloseTo(0.55, 2);
    expect(late.charProgress).toBeGreaterThan(state.charProgress);
  });

  it("uses real word timings to hold syllables during pauses", () => {
    const timings = [
      { word: "Hello", start: 1.2, end: 1.7 },
      { word: "world,", start: 2.4, end: 3.0 },
    ];
    const before = karaokeState("Hello world,", 1, 3.2, 1.1, timings);
    expect(before.started).toBe(false);
    const first = karaokeState("Hello world,", 1, 3.2, 1.3, timings);
    expect(first.started).toBe(true);
    expect(first.activeSyllable).toBe(0);
    const second = karaokeState("Hello world,", 1, 3.2, 1.6, timings);
    expect(second.activeSyllable).toBe(1);
    const gap = karaokeState("Hello world,", 1, 3.2, 2.0, timings);
    expect(gap.activeSyllable).toBe(1);
    expect(gap.withinSyllable).toBe(1);
    expect(gap.holding).toBe(true);
    expect(gap.activeWord).toBe(0);
    const nextWord = karaokeState("Hello world,", 1, 3.2, 2.5, timings);
    expect(nextWord.activeSyllable).toBe(2);
    const wrongCue = karaokeState("Hello world,", 10, 12, 10.5, timings);
    expect(wrongCue.started).toBe(true);
    expect(wrongCue.syllables[0].start).toBe(10);
  });

  it("clamps positions at the cue edges", () => {
    const before = karaokeState("One two", 2, 4, 0);
    expect(before.activeSyllable).toBe(0);
    expect(before.withinSyllable).toBe(0);
    const after = karaokeState("One two", 2, 4, 10);
    expect(after.activeSyllable).toBe(after.syllables.length - 1);
    expect(after.withinSyllable).toBe(1);
  });
});
