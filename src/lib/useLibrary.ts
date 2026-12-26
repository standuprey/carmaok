import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  addYoutube,
  importStatus,
  initApp,
  recordingSlug as recordingSlugBackend,
  removeSong as removeSongBackend,
  retryAllFailed as retryAllFailedBackend,
  retryConversion,
  retryStatus,
  scanLibrary,
  startSongRecording,
  stopSongRecording,
  updateSong as updateSongBackend,
} from "@/lib/backend";
import type { ImportProgress, RetryProgress, Song } from "@/lib/types";

function message(error: unknown): string {
  return typeof error === "string" ? error : error instanceof Error ? error.message : "Something went wrong";
}

export function useLibrary() {
  const [songs, setSongs] = useState<Song[]>([]);
  const [importProgress, setImportProgress] = useState<ImportProgress | null>(null);
  const [retryProgress, setRetryProgress] = useState<RetryProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [recordingSlug, setRecordingSlug] = useState<string | null>(null);
  const mounted = useRef(true);

  const converting = useMemo(() => songs.some((song) => song.status === "converting"), [songs]);
  const importing = importProgress?.active ?? false;
  const retrying = retryProgress?.active ?? false;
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
    recordingSlugBackend()
      .then((slug) => {
        if (mounted.current) setRecordingSlug(slug);
      })
      .catch(() => {});
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    if (!converting && !importing && !retrying) return;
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
  }, [converting, importing, retrying]);

  useEffect(() => {
    if (!importing) return;
    let cancelled = false;
    const tick = () => {
      importStatus()
        .then((status) => {
          if (cancelled || !mounted.current) return;
          setImportProgress(status.active || status.error ? status : null);
          return scanLibrary().then((loaded) => {
            if (!cancelled && mounted.current) setSongs(loaded);
          });
        })
        .catch((err) => {
          if (!cancelled && mounted.current) setError(message(err));
        });
    };
    const timer = window.setInterval(tick, 500);
    tick();
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [importing]);

  useEffect(() => {
    if (!retrying) return;
    let cancelled = false;
    const tick = () => {
      retryStatus()
        .then((status) => {
          if (cancelled || !mounted.current) return;
          setRetryProgress(status.active || status.error ? status : null);
          return scanLibrary().then((loaded) => {
            if (!cancelled && mounted.current) setSongs(loaded);
          });
        })
        .catch((err) => {
          if (!cancelled && mounted.current) setError(message(err));
        });
    };
    const timer = window.setInterval(tick, 500);
    tick();
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [retrying]);

  const addYoutubeUrl = useCallback(async (url: string): Promise<string | null> => {
    setError(null);
    try {
      const progress = await addYoutube(url);
      setImportProgress(progress);
      return null;
    } catch (err) {
      return message(err);
    }
  }, []);

  const toggleRecording = useCallback(async (song: Song) => {
    setError(null);
    if (recordingSlug === song.id) {
      try {
        const updated = await stopSongRecording();
        setSongs(updated);
      } catch (err) {
        setError(message(err));
      } finally {
        setRecordingSlug(null);
      }
      return;
    }
    if (recordingSlug !== null) return;
    try {
      await startSongRecording(song.id);
      setRecordingSlug(song.id);
    } catch (err) {
      setError(message(err));
    }
  }, [recordingSlug]);

  const retrySong = useCallback(async (song: Song) => {
    setError(null);
    try {
      setSongs(await retryConversion(song.id));
    } catch (err) {
      setError(message(err));
    }
  }, []);

  const retryAllFailed = useCallback(async () => {
    setError(null);
    try {
      const updated = await retryAllFailedBackend();
      setSongs(updated);
      const status = await retryStatus();
      if (status.active) setRetryProgress(status);
    } catch (err) {
      setError(message(err));
    }
  }, []);

  const editSong = useCallback(async (slug: string, name: string, youtubeUrl: string): Promise<string | null> => {
    setError(null);
    try {
      setSongs(await updateSongBackend(slug, name, youtubeUrl));
      return null;
    } catch (err) {
      return message(err);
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

  const deleteSong = useCallback(async (slug: string): Promise<string | null> => {
    setError(null);
    try {
      setSongs(await removeSongBackend(slug));
      if (selectedId === slug) setSelectedId(null);
      return null;
    } catch (err) {
      return message(err);
    }
  }, [selectedId]);

  const openPlayer = (song: Song) => {
    if (song.status !== "ready") return;
    setSelectedId(song.id);
  };

  const backToLibrary = () => {
    setSelectedId(null);
  };

  return {
    songs,
    converting,
    importing,
    importProgress,
    retrying,
    retryProgress,
    error,
    selectedSong,
    recordingSlug,
    toggleRecording,
    addYoutubeUrl,
    retrySong,
    retryAllFailed,
    editSong,
    deleteSong,
    removeSong,
    openPlayer,
    backToLibrary,
  };
}
