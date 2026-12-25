import { invoke } from "@tauri-apps/api/core";
import type { Song } from "@/lib/types";

export function initApp(): Promise<Song[]> {
  return invoke<Song[]>("init_app");
}

export function checkCapture(): Promise<void> {
  return invoke<void>("check_capture");
}

export function startRecording(): Promise<void> {
  return invoke<void>("start_recording");
}

export function stopRecording(): Promise<void> {
  return invoke<void>("stop_recording");
}

export function convertRecording(name: string): Promise<Song[]> {
  return invoke<Song[]>("convert_recording", { name });
}

export function discardRecording(): Promise<void> {
  return invoke<void>("discard_recording");
}
