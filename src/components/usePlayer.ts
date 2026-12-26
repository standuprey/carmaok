import { useCallback, useEffect, useRef, useState } from "react";
import { loadInstrumental, loadOriginal, loadSubtitles, loadWords } from "@/components/playerBackend";
import { parseSrt } from "@/lib/srt";
import type { Cue, Song, WordTiming } from "@/lib/types";

function message(error: unknown): string {
  return typeof error === "string" ? error : error instanceof Error ? error.message : "Something went wrong";
}

export function usePlayer(song: Song | null, withVocals = false) {
  const [playing, setPlaying] = useState(false);
  const [position, setPosition] = useState(0);
  const [duration, setDuration] = useState(0);
  const [cues, setCues] = useState<Cue[]>([]);
  const [words, setWords] = useState<WordTiming[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const pendingPlay = useRef(false);
  const songId = song?.id ?? null;
  const songDuration = song?.duration ?? 0;

  useEffect(() => {
    setPlaying(false);
    setPosition(0);
    setCues([]);
    setWords(null);
    setError(null);
    setDuration(songDuration);
    pendingPlay.current = false;
    if (!songId) return;

    let cancelled = false;
    let loadedAudio: HTMLAudioElement | null = null;
    let objectUrl: string | null = null;

    Promise.all([
      loadSubtitles(songId),
      withVocals ? loadOriginal(songId) : loadInstrumental(songId),
      loadWords(songId).catch(() => null),
    ])
      .then(([srt, bytes, loadedWords]) => {
        if (cancelled) return;
        setCues(parseSrt(srt));
        setWords(loadedWords);
        objectUrl = URL.createObjectURL(new Blob([bytes], { type: "audio/wav" }));
        const audio = new Audio(objectUrl);
        audio.preload = "auto";
        audio.addEventListener("loadedmetadata", () => {
          if (Number.isFinite(audio.duration) && audio.duration > 0) setDuration(audio.duration);
        });
        audio.addEventListener("timeupdate", () => setPosition(audio.currentTime));
        audio.addEventListener("ended", () => {
          setPosition(audio.currentTime);
          setPlaying(false);
        });
        loadedAudio = audio;
        audioRef.current = audio;
        pendingPlay.current = false;
        setPlaying(true);
        const result = audio.play();
        if (result && typeof result.catch === "function") {
          result.catch((err) => {
            setPlaying(false);
            setError(message(err));
          });
        }
      })
      .catch((err) => {
        if (!cancelled) setError(message(err));
      });

    return () => {
      cancelled = true;
      loadedAudio?.pause();
      if (audioRef.current === loadedAudio) audioRef.current = null;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [songId, songDuration, withVocals]);

  useEffect(() => {
    if (!playing) return;
    const timer = window.setInterval(() => {
      const audio = audioRef.current;
      if (audio) setPosition(audio.currentTime);
    }, 100);
    return () => window.clearInterval(timer);
  }, [playing]);

  const play = useCallback(() => {
    const audio = audioRef.current;
    if (!audio) {
      pendingPlay.current = true;
      setPlaying(true);
      return;
    }
    if (duration > 0 && audio.currentTime >= duration) {
      audio.currentTime = 0;
      setPosition(0);
    }
    setPlaying(true);
    const result = audio.play();
    if (result && typeof result.catch === "function") {
      result.catch((err) => {
        setPlaying(false);
        setError(message(err));
      });
    }
  }, [duration]);

  const pause = useCallback(() => {
    pendingPlay.current = false;
    audioRef.current?.pause();
    setPlaying(false);
  }, []);

  const togglePlay = useCallback(() => {
    if (playing) pause();
    else play();
  }, [playing, pause, play]);

  const seek = useCallback((value: number) => {
    const audio = audioRef.current;
    if (audio) audio.currentTime = value;
    setPosition(value);
  }, []);

  const reset = useCallback(() => {
    pendingPlay.current = false;
    const audio = audioRef.current;
    if (audio) {
      audio.pause();
      audio.currentTime = 0;
    }
    setPlaying(false);
    setPosition(0);
  }, []);

  return {
    playing,
    position,
    duration,
    cues,
    words,
    error,
    play,
    pause,
    togglePlay,
    seek,
    reset,
  };
}
