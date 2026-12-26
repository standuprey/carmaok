export type SongStatus = "ready" | "converting" | "failed" | "recorded" | "bad_transcription";

export interface Song {
  id: string;
  name: string;
  status: SongStatus;
  duration: number;
  error?: string;
  progress?: number;
  youtubeUrl?: string;
}

export interface Cue {
  start: number;
  end: number;
  text: string;
}


export interface ImportProgress {
  active: boolean;
  total: number;
  completed: number;
  current?: string | null;
  error?: string | null;
}

export interface AppSettings {
  openrouterApiKey: string;
  ytdlpCookiesBrowser: string;
}

export interface WordTiming {
  word: string;
  start: number;
  end: number;
}

export interface RetryProgress {
  active: boolean;
  total: number;
  completed: number;
  current?: string | null;
  error?: string | null;
}
