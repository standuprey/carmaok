import { invoke } from "@tauri-apps/api/core";
import type { WordTiming } from "@/lib/types";

export function loadSubtitles(slug: string): Promise<string> {
  return invoke<string>("song_subtitles", { slug });
}

export function loadInstrumental(slug: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("song_instrumental", { slug });
}

export function loadOriginal(slug: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("song_original", { slug });
}

export function loadWords(slug: string): Promise<WordTiming[] | null> {
  return invoke<WordTiming[] | null>("song_words", { slug });
}

