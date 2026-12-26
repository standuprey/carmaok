import { describe, expect, it } from "vitest";
import { youtubeEmbedUrl, youtubeVideoId } from "@/lib/youtube";

describe("youtube urls", () => {
  it("extracts ids from common youtube url shapes", () => {
    expect(youtubeVideoId("https://www.youtube.com/watch?v=dQw4w9WgXcQ")).toBe("dQw4w9WgXcQ");
    expect(youtubeVideoId("https://youtu.be/dQw4w9WgXcQ?t=12")).toBe("dQw4w9WgXcQ");
    expect(youtubeVideoId("https://www.youtube.com/shorts/abcDEF12345")).toBe("abcDEF12345");
    expect(youtubeVideoId("https://m.youtube.com/embed/abcDEF12345")).toBe("abcDEF12345");
  });

  it("rejects non-youtube or incomplete urls", () => {
    expect(youtubeVideoId("")).toBeNull();
    expect(youtubeVideoId("https://example.com/watch?v=abc")).toBeNull();
    expect(youtubeVideoId("not a url")).toBeNull();
    expect(youtubeVideoId("https://www.youtube.com/watch")).toBeNull();
  });

  it("builds a muted autoplay embed url", () => {
    const url = youtubeEmbedUrl("https://youtu.be/dQw4w9WgXcQ");
    expect(url).toContain("https://www.youtube.com/embed/dQw4w9WgXcQ");
    expect(url).toContain("autoplay=1");
    expect(url).toContain("mute=1");
    expect(url).toContain("cc_load_policy=0");
  });
});
