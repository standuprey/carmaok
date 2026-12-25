import { useCallback, useEffect, useRef, useState } from "react";
import { loadInstrumental, loadSubtitles } from "@/components/playerBackend";
import { parseSrt } from "@/lib/srt";
import type { Cue, Song } from "@/lib/types";

function message(error: unknown): string {
  return typeof error === "string" ? error : error instanceof Error ? error.message : "Something went wrong";
}

export function usePlayer(song: Song | null) {
  const [playing, setPlaying] = useState(false);
  const [position, setPosition] = useState(0);
  const [duration, setDuration] = useState(0);
  const [fullscreen, setFullscreen] = useState(false);
  const [cues, setCues] = useState<Cue[]>([]);
  const [error, setError] = useState<string | null>(null);
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const pendingPlay = useRef(false);
  const songId = song?.id ?? null;
  const songDuration = song?.duration ?? 0;

  useEffect(() => {
    setPlaying(false);
    setPosition(0);
    setFullscreen(false);
    setCues([]);
    setError(null);
    setDuration(songDuration);
    pendingPlay.current = false;
    if (!songId) return;

    let cancelled = false;
    let loadedAudio: HTMLAudioElement | null = null;
    let objectUrl: string | null = null;

    Promise.all([loadSubtitles(songId), loadInstrumental(songId)])
      .then(([srt, bytes]) => {
        if (cancelled) return;
        setCues(parseSrt(srt));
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
        if (pendingPlay.current) {
          pendingPlay.current = false;
          setPlaying(true);
          const result = audio.play();
          if (result && typeof result.catch === "function") {
            result.catch((err) => {
              setPlaying(false);
              setError(message(err));
            });
          }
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
  }, [songId, songDuration]);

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

  const toggleFromPlayer = useCallback(() => {
    if (playing) {
      pause();
      return;
    }
    play();
    setFullscreen(true);
  }, [playing, pause, play]);

  const seek = useCallback((value: number) => {
    const audio = audioRef.current;
    if (audio) audio.currentTime = value;
    setPosition(value);
  }, []);

  const enterFullscreen = useCallback(() => setFullscreen(true), []);
  const exitFullscreen = useCallback(() => setFullscreen(false), []);

  const reset = useCallback(() => {
    pendingPlay.current = false;
    const audio = audioRef.current;
    if (audio) {
      audio.pause();
      audio.currentTime = 0;
    }
    setPlaying(false);
    setPosition(0);
    setFullscreen(false);
  }, []);

  return {
    playing,
    position,
    duration,
    fullscreen,
    cues,
    error,
    play,
    pause,
    togglePlay,
    toggleFromPlayer,
    seek,
    enterFullscreen,
    exitFullscreen,
    reset,
  };
}
