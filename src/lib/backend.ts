import { invoke } from "@tauri-apps/api/core";
import type { AppSettings, ImportProgress, RetryProgress, Song } from "@/lib/types";

export function initApp(): Promise<Song[]> {
  return invoke<Song[]>("init_app");
}

export function scanLibrary(): Promise<Song[]> {
  return invoke<Song[]>("scan_library");
}

export function retryAllFailed(): Promise<Song[]> {
  return invoke<Song[]>("retry_all_failed");
}

export function retryStatus(): Promise<RetryProgress> {
  return invoke<RetryProgress>("retry_status");
}

export function retryConversion(slug: string): Promise<Song[]> {
  return invoke<Song[]>("retry_conversion", { slug });
}

export function getSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("get_settings");
}

export function saveSettings(openrouterApiKey: string, ytdlpCookiesBrowser: string): Promise<AppSettings> {
  return invoke<AppSettings>("save_settings", { openrouterApiKey, ytdlpCookiesBrowser });
}

export function addYoutube(url: string): Promise<ImportProgress> {
  return invoke<ImportProgress>("add_youtube", { url });
}

export function startSongRecording(slug: string): Promise<void> {
  return invoke<void>("start_song_recording", { slug });
}

export function stopSongRecording(): Promise<Song[]> {
  return invoke<Song[]>("stop_song_recording");
}

export function recordingSlug(): Promise<string | null> {
  return invoke<string | null>("recording_slug");
}

export function youtubeBridgePort(): Promise<number> {
  return invoke<number>("youtube_bridge_port");
}

export function importStatus(): Promise<ImportProgress> {
  return invoke<ImportProgress>("import_status");
}

export function updateSong(slug: string, name: string, youtubeUrl: string): Promise<Song[]> {
  return invoke<Song[]>("update_song", { slug, name, youtubeUrl: youtubeUrl.trim() || null });
}

export function removeSong(slug: string): Promise<Song[]> {
  return invoke<Song[]>("remove_song", { slug });
}
