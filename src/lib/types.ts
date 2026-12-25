export type SongStatus = "ready" | "converting" | "failed";

export interface Song {
  id: string;
  name: string;
  status: SongStatus;
  duration: number;
  error?: string;
}

export interface Cue {
  start: number;
  end: number;
  text: string;
}

export type View = "library" | "player";
