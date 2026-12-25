import type { Cue, Song } from "@/lib/types";

export const initialSongs: Song[] = [
  { id: "midnight-drive", name: "Midnight Drive", status: "ready", duration: 128 },
  {
    id: "neon-rain",
    name: "Neon Rain",
    status: "failed",
    duration: 0,
    error: "Separation failed: htdemucs_ft model not available",
  },
];

export const mockCues: Cue[] = [
  { start: 0.8, end: 3.6, text: "Woke up to the city humming" },
  { start: 4.4, end: 7.8, text: "Neon signs and steady drums" },
  { start: 8.6, end: 12.0, text: "Every street remembers something" },
  { start: 15.2, end: 18.4, text: "Hold the line, the night is young" },
  { start: 19.0, end: 22.6, text: "Sing it back until it's done" },
  { start: 26.0, end: 29.4, text: "Carma, carma, let it play" },
  { start: 30.2, end: 33.8, text: "Turn the world the other way" },
  { start: 36.0, end: 39.5, text: "Nothing left to hide today" },
];

export const MOCK_DURATION = 128;
