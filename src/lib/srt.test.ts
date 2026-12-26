import { describe, expect, it } from "vitest";
import { activeCue, parseSrt } from "@/lib/srt";

describe("parseSrt", () => {
  it("parses comma timestamps, multi-line cues and text", () => {
    const cues = parseSrt(`\uFEFF1\r
00:00:01,200 --> 00:00:03,400\r
Hello there\r
second line\r
\r
2\r
00:00:04,000 --> 00:00:05,500\r
Next\r
`);
    expect(cues).toEqual([
      { start: 1.2, end: 3.4, text: "Hello there\nsecond line" },
      { start: 4, end: 5.5, text: "Next" },
    ]);
  });

  it("splits long cues at sentence boundaries spread across the original timing", () => {
    const cues = parseSrt(`1
00:00:06,000 --> 00:00:30,000
I threw a wish in the well, don't ask me, I'll never tell. I looked at you as it fell, and now you're in my way. I traded my soul for a wish, pennies and diamonds for a kiss.
`);
    expect(cues.map((cue) => cue.text)).toEqual([
      "I threw a wish in the well, don't ask me, I'll never tell.",
      "I looked at you as it fell, and now you're in my way.",
      "I traded my soul for a wish, pennies and diamonds for a kiss.",
    ]);
    expect(cues[0].start).toBe(6);
    expect(cues[cues.length - 1].end).toBe(30);
    for (const cue of cues) {
      expect(cue.end).toBeGreaterThanOrEqual(cue.start);
    }
    for (let i = 1; i < cues.length; i += 1) {
      expect(cues[i].start).toBeCloseTo(cues[i - 1].end, 5);
    }
  });

  it("skips malformed blocks and accepts dot millisecond separators", () => {
    const cues = parseSrt(`not a cue

1
00:00:10.250 --> 00:00:12.000
Dot separator

2
bad timing
Ignored
`);
    expect(cues).toEqual([{ start: 10.25, end: 12, text: "Dot separator" }]);
  });
});

describe("activeCue", () => {
  const cues = parseSrt(`1
00:00:01,000 --> 00:00:03,000
First

2
00:00:03,000 --> 00:00:05,000
Second

3
00:00:02,000 --> 00:00:06,000
Overlapping later start

4
00:00:08,000 --> 00:00:09,000
Later
`);

  it("uses start inclusive and end exclusive boundaries", () => {
    expect(activeCue(cues, 0.999)).toBeNull();
    expect(activeCue(cues, 1)?.text).toBe("First");
    expect(activeCue(cues, 3)?.text).toBe("Second");
    expect(activeCue(cues, 6)).toBeNull();
  });

  it("picks the latest cue whose start is at or before the position", () => {
    expect(activeCue(cues, 2.5)?.text).toBe("Overlapping later start");
    expect(activeCue(cues, 8)?.text).toBe("Later");
    expect(activeCue(cues, 9)).toBeNull();
  });

  it("returns null in gaps and after the end", () => {
    expect(activeCue(cues, 7)).toBeNull();
    expect(activeCue(cues, 100)).toBeNull();
  });
});
