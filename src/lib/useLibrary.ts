import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  checkCapture,
  convertRecording,
  discardRecording,
  initApp,
  removeSong as removeSongBackend,
  retryConversion,
  scanLibrary,
  startRecording as startRecordingBackend,
  stopRecording as stopRecordingBackend,
} from "@/lib/backend";
import type { Song, View } from "@/lib/types";

function message(error: unknown): string {
  return typeof error === "string" ? error : error instanceof Error ? error.message : "Something went wrong";
}

export function useLibrary() {
  const [songs, setSongs] = useState<Song[]>([]);
  const [recording, setRecording] = useState(false);
  const [elapsed, setElapsed] = useState(0);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [view, setView] = useState<View>("library");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [fullscreen, setFullscreen] = useState(false);
  const [playing, setPlaying] = useState(false);
  const [position, setPosition] = useState(0);
  const mounted = useRef(true);

  const converting = useMemo(() => songs.some((song) => song.status === "converting"), [songs]);
  const selectedSong = songs.find((song) => song.id === selectedId) ?? null;

  useEffect(() => {
    mounted.current = true;
    initApp()
      .then((loaded) => {
        if (mounted.current) setSongs(loaded);
      })
      .catch((err) => {
        if (mounted.current) setError(message(err));
      });
    checkCapture().catch((err) => {
      if (mounted.current) setError(message(err));
    });
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    if (!recording) return;
    const timer = window.setInterval(() => setElapsed((value) => value + 1), 1000);
    return () => window.clearInterval(timer);
  }, [recording]);

  useEffect(() => {
    if (!converting) return;
    let cancelled = false;
    const timer = window.setInterval(() => {
      scanLibrary()
        .then((loaded) => {
          if (!cancelled && mounted.current) setSongs(loaded);
        })
        .catch((err) => {
          if (!cancelled && mounted.current) setError(message(err));
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [converting]);

  useEffect(() => {
    if (!playing) return;
    const timer = window.setInterval(() => {
      setPosition((current) => {
        const next = current + 0.1;
        if (selectedSong && next >= selectedSong.duration) {
          setPlaying(false);
          return selectedSong.duration;
        }
        return next;
      });
    }, 100);
    return () => window.clearInterval(timer);
  }, [playing, selectedSong]);

  const startRecording = useCallback(async () => {
    if (converting) return;
    setError(null);
    try {
      await checkCapture();
      await startRecordingBackend();
      setElapsed(0);
      setRecording(true);
    } catch (err) {
      setError(message(err));
    }
  }, [converting]);

  const stopRecording = useCallback(async () => {
    try {
      await stopRecordingBackend();
      setRecording(false);
      setDialogOpen(true);
    } catch (err) {
      setRecording(false);
      setError(message(err));
    }
  }, []);

  const convert = useCallback(async (name: string): Promise<string | null> => {
    try {
      const updated = await convertRecording(name);
      setSongs(updated);
      setDialogOpen(false);
      setElapsed(0);
      setError(null);
      return null;
    } catch (err) {
      return message(err);
    }
  }, []);

  const discard = useCallback(async () => {
    try {
      await discardRecording();
    } catch (err) {
      setError(message(err));
    }
    setDialogOpen(false);
    setElapsed(0);
  }, []);

  const retrySong = useCallback(async (song: Song) => {
    setError(null);
    try {
      setSongs(await retryConversion(song.id));
    } catch (err) {
      setError(message(err));
    }
  }, []);

  const removeSong = useCallback(async (song: Song) => {
    setError(null);
    try {
      setSongs(await removeSongBackend(song.id));
    } catch (err) {
      setError(message(err));
    }
  }, []);

  const openPlayer = (song: Song) => {
    if (song.status !== "ready") return;
    setSelectedId(song.id);
    setPosition(0);
    setPlaying(false);
    setFullscreen(false);
    setView("player");
  };

  const backToLibrary = () => {
    setPlaying(false);
    setFullscreen(false);
    setView("library");
  };

  const togglePlay = () => {
    if (playing) {
      setPlaying(false);
      return;
    }
    if (selectedSong && position >= selectedSong.duration) setPosition(0);
    setPlaying(true);
    setFullscreen(true);
  };

  return {
    songs,
    converting,
    recording,
    elapsed,
    dialogOpen,
    error,
    view,
    selectedSong,
    fullscreen,
    playing,
    position,
    startRecording,
    stopRecording,
    convert,
    discard,
    retrySong,
    removeSong,
    openPlayer,
    backToLibrary,
    togglePlay,
    setFullscreen,
    setPosition,
    setDialogOpen,
  };
}
