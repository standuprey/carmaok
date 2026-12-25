import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { initialSongs, MOCK_DURATION } from "@/data/mock";
import type { Song, View } from "@/lib/types";

export function useMockLibrary() {
  const [songs, setSongs] = useState<Song[]>(initialSongs);
  const [recording, setRecording] = useState(false);
  const [elapsed, setElapsed] = useState(0);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [view, setView] = useState<View>("library");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [fullscreen, setFullscreen] = useState(false);
  const [playing, setPlaying] = useState(false);
  const [position, setPosition] = useState(0);
  const timers = useRef<Map<string, number>>(new Map());

  const converting = useMemo(() => songs.some((song) => song.status === "converting"), [songs]);
  const selectedSong = songs.find((song) => song.id === selectedId) ?? null;

  useEffect(() => {
    if (!recording) return;
    const timer = window.setInterval(() => setElapsed((value) => value + 1), 1000);
    return () => window.clearInterval(timer);
  }, [recording]);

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

  useEffect(() => {
    const pending = timers.current;
    return () => {
      pending.forEach((timer) => window.clearTimeout(timer));
      pending.clear();
    };
  }, []);

  const startConversion = useCallback((id: string) => {
    setSongs((current) =>
      current.map((song) =>
        song.id === id ? { ...song, status: "converting", error: undefined } : song,
      ),
    );
    const timer = window.setTimeout(() => {
      timers.current.delete(id);
      setSongs((current) =>
        current.map((song) =>
          song.id === id ? { ...song, status: "ready", duration: MOCK_DURATION } : song,
        ),
      );
    }, 2500);
    timers.current.set(id, timer);
  }, []);

  const stopRecording = () => {
    setRecording(false);
    setDialogOpen(true);
  };

  const startRecording = () => {
    if (converting) return;
    setElapsed(0);
    setRecording(true);
  };

  const convert = (name: string): string | null => {
    const trimmed = name.trim();
    if (!trimmed) return "Song name is required";
    if (songs.some((song) => song.name.toLowerCase() === trimmed.toLowerCase())) {
      return "A song with this name already exists";
    }
    const slug = trimmed.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
    const id = slug || `song-${Date.now()}`;
    setSongs((current) => [
      { id, name: trimmed, status: "converting", duration: 0 },
      ...current,
    ]);
    setDialogOpen(false);
    startConversion(id);
    return null;
  };

  const discard = () => {
    setDialogOpen(false);
    setElapsed(0);
  };

  const retry = (id: string) => {
    if (converting) return;
    startConversion(id);
  };

  const remove = (id: string) => {
    const timer = timers.current.get(id);
    if (timer) window.clearTimeout(timer);
    timers.current.delete(id);
    setSongs((current) => current.filter((song) => song.id !== id));
  };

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
    view,
    selectedSong,
    fullscreen,
    playing,
    position,
    startRecording,
    stopRecording,
    convert,
    discard,
    retry,
    remove,
    openPlayer,
    backToLibrary,
    togglePlay,
    setFullscreen,
    setPosition,
    setDialogOpen,
  };
}
