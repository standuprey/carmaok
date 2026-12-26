export function youtubeVideoId(raw: string | null | undefined): string | null {
  const value = raw?.trim();
  if (!value) return null;
  let url: URL;
  try {
    url = new URL(value);
  } catch {
    return null;
  }
  const host = url.hostname.toLowerCase().replace(/^www\./, "");
  let id: string | null = null;
  if (host === "youtu.be") {
    id = url.pathname.split("/").filter(Boolean)[0] ?? null;
  } else if (host === "youtube.com" || host.endsWith(".youtube.com")) {
    if (url.pathname === "/watch") {
      id = url.searchParams.get("v");
    } else {
      const parts = url.pathname.split("/").filter(Boolean);
      if (["embed", "shorts", "live", "v"].includes(parts[0] ?? "")) {
        id = parts[1] ?? null;
      }
    }
  }
  if (!id || !/^[A-Za-z0-9_-]+$/.test(id)) return null;
  return id;
}

export function youtubeEmbedUrl(raw: string | null | undefined, origin?: string): string | null {
  const id = youtubeVideoId(raw);
  if (!id) return null;
  const params = new URLSearchParams({
    autoplay: "1",
    mute: "1",
    controls: "0",
    rel: "0",
    playsinline: "1",
    enablejsapi: "1",
    iv_load_policy: "3",
    cc_load_policy: "0",
  });
  // Only pass origin for http(s) origins; custom schemes like tauri:// break YouTube embeds.
  if (origin && /^https?:/.test(origin)) params.set("origin", origin);
  return `https://www.youtube.com/embed/${id}?${params.toString()}`;
}
