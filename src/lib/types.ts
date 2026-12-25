export type SongStatus = "ready" | "converting" | "failed" | "recorded";

export interface Song {
  id: string;
  name: string;
  status: SongStatus;
  duration: number;
  error?: string;
  progress?: number;
}

export interface Cue {
  start: number;
  end: number;
  text: string;
}

export type View = "library" | "player";
