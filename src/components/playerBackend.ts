import { invoke } from "@tauri-apps/api/core";

export function loadSubtitles(slug: string): Promise<string> {
  return invoke<string>("song_subtitles", { slug });
}

export function loadInstrumental(slug: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("song_instrumental", { slug });
}
