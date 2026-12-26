import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { karaokeState } from "@/lib/karaoke";
import { activeCue, upcomingCue } from "@/lib/srt";
import type { Cue, WordTiming } from "@/lib/types";
import { youtubeBridgePort } from "@/lib/backend";
import { formatTime } from "@/lib/utils";
import { youtubeVideoId } from "@/lib/youtube";

interface FullscreenViewProps {
  cues: Cue[];
  words?: WordTiming[] | null;
  youtubeUrl?: string;
  playing: boolean;
  position: number;
  duration: number;
  onSeek: (position: number) => void;
  onTogglePlay: () => void;
  onExit: () => void;
}

export default function FullscreenView({
  cues,
  words,
  youtubeUrl,
  playing,
  position,
  duration,
  onSeek,
  onTogglePlay,
  onExit,
}: FullscreenViewProps) {
  const cue = activeCue(cues, position) ?? upcomingCue(cues, position);
  const videoId = youtubeVideoId(youtubeUrl);
  const [bridgePort, setBridgePort] = useState<number | null>(null);
  useEffect(() => {
    if (!videoId) {
      setBridgePort(null);
      return;
    }
    let cancelled = false;
    youtubeBridgePort()
      .then((port) => {
        if (!cancelled) setBridgePort(port);
      })
      .catch(() => {
        if (!cancelled) setBridgePort(null);
      });
    return () => {
      cancelled = true;
    };
  }, [videoId]);
  const embedUrl =
    videoId && bridgePort ? `http://localhost:${bridgePort}/player?video=${encodeURIComponent(videoId)}` : null;
  const karaoke = useMemo(
    () => (cue ? karaokeState(cue.text, cue.start, cue.end, position, words) : null),
    [cue, position, words],
  );
  const cueLength = cue ? cue.text.replace(/\s+/g, " ").trim().length : 0;
  const cueSize =
    cueLength <= 30
      ? "text-2xl md:text-4xl"
      : cueLength <= 70
        ? "text-xl md:text-3xl"
        : cueLength <= 140
          ? "text-lg md:text-2xl"
          : "text-base md:text-xl";
  const rootRef = useRef<HTMLDivElement | null>(null);
  const iframeRef = useRef<HTMLIFrameElement | null>(null);
  const playingRef = useRef(playing);
  const positionRef = useRef(position);
  playingRef.current = playing;
  positionRef.current = position;

  const sendToBridge = useCallback((action: string, extra?: Record<string, unknown>) => {
    iframeRef.current?.contentWindow?.postMessage({ carmaoke: true, action, ...extra }, "*");
  }, []);

  useEffect(() => {
    if (!embedUrl) return;
    return () => {
      sendToBridge("pause");
    };
  }, [embedUrl, sendToBridge]);

  useEffect(() => {
    if (!embedUrl) return;
    sendToBridge(playing ? "play" : "pause");
  }, [playing, embedUrl, sendToBridge]);

  useEffect(() => {
    if (!embedUrl || !playing) return;
    const timer = window.setInterval(() => {
      sendToBridge("sync", { time: positionRef.current });
    }, 5000);
    return () => window.clearInterval(timer);
  }, [embedUrl, playing, sendToBridge]);

  const handleSeek = useCallback(
    (value: number) => {
      onSeek(value);
      sendToBridge("seek", { time: value });
    },
    [onSeek, sendToBridge],
  );

  useEffect(() => {
    rootRef.current?.focus();
  }, []);

  useEffect(() => {
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onExit();
      } else if (event.key === " ") {
        event.preventDefault();
        onTogglePlay();
      } else if (event.key === "ArrowRight") {
        event.preventDefault();
        const max = duration > 0 ? duration : Number.MAX_SAFE_INTEGER;
        handleSeek(Math.min(max, positionRef.current + 10));
      } else if (event.key === "ArrowLeft") {
        event.preventDefault();
        handleSeek(Math.max(0, positionRef.current - 10));
      }
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [onTogglePlay, onExit, handleSeek, duration]);

  const lyricGroups: { wordIndex: number; gap: string; syllables: { index: number; text: string }[] }[] = [];
  let trailing = "";
  if (cue && karaoke && karaoke.syllables.length) {
    let lastCharEnd = 0;
    for (let index = 0; index < karaoke.syllables.length; index += 1) {
      const syllable = karaoke.syllables[index];
      const gap = cue.text.slice(lastCharEnd, syllable.charStart);
      const current = lyricGroups[lyricGroups.length - 1];
      if (!current || current.wordIndex !== syllable.wordIndex) {
        lyricGroups.push({ wordIndex: syllable.wordIndex, gap, syllables: [] });
      }
      lyricGroups[lyricGroups.length - 1].syllables.push({ index, text: syllable.text });
      lastCharEnd = syllable.charEnd;
    }
    trailing = cue.text.slice(lastCharEnd);
  }

  return (
    <div
      ref={rootRef}
      tabIndex={-1}
      onClick={onTogglePlay}
      className={`fixed inset-0 z-50 flex items-center justify-center overflow-hidden px-6 focus:outline-none md:px-16 ${
        embedUrl ? "bg-black" : "bg-background"
      }`}
      data-testid="fullscreen"
    >
      {embedUrl ? (
        <iframe
          ref={iframeRef}
          title="YouTube video"
          data-testid="youtube-background"
          src={embedUrl}
          allow="autoplay; encrypted-media; picture-in-picture"
          referrerPolicy="strict-origin-when-cross-origin"
          onLoad={() => {
            sendToBridge("mute");
            if (positionRef.current > 0) sendToBridge("seek", { time: positionRef.current });
            sendToBridge(playingRef.current ? "play" : "pause");
          }}
          className="pointer-events-none absolute inset-0 h-full w-full border-0"
        />
      ) : null}
      {cue ? (
        <div className="pointer-events-none absolute inset-x-0 bottom-[70px] z-10 flex justify-center px-6 md:px-16">
          <div className="relative max-w-full">
            <p
              data-testid="lyric-text"
              className={`max-h-[calc(100vh-180px)] max-w-[min(90vw,72rem)] overflow-hidden whitespace-pre-line break-words rounded-2xl bg-[rgba(0,0,0,0.7)] px-5 py-3 text-center font-medium uppercase leading-snug tracking-tight text-white md:px-8 md:py-4 ${cueSize}`}
            >
              {words && words.length > 0 && karaoke && karaoke.timed && karaoke.syllables.length
                ? (
                    <>
                      {lyricGroups.map((group) => (
                        <Fragment key={group.wordIndex}>
                          {group.gap}
                          <span data-word-index={group.wordIndex}>
                            {group.syllables.map((syllable) => (
                              <span
                                key={syllable.index}
                                data-syllable-index={syllable.index}
                                className={
                                  syllable.index < karaoke.activeSyllable ||
                                  (syllable.index === karaoke.activeSyllable && karaoke.started)
                                    ? "text-yellow-300 transition-colors duration-150"
                                    : "text-white transition-colors duration-150"
                                }
                              >
                                {syllable.text}
                              </span>
                            ))}
                          </span>
                        </Fragment>
                      ))}
                      {trailing}
                    </>
                  )
                : cue.text}
            </p>
          </div>
        </div>
      ) : null}
      <div
        className="absolute inset-x-0 bottom-0 z-20 bg-gradient-to-t from-black/80 to-transparent px-8 pb-5 pt-16"
        data-testid="fullscreen-controls"
        onClick={(event) => event.stopPropagation()}
      >
        <input
          type="range"
          aria-label="Seek"
          min={0}
          max={duration || 1}
          step={0.1}
          value={position}
          onChange={(event) => handleSeek(Number(event.target.value))}
          className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-white/25 accent-[#9fbfa9]"
        />
        <div className="mt-2 flex justify-between font-mono text-xs tabular-nums text-white/80">
          <span>{formatTime(position)}</span>
          <span>{formatTime(duration)}</span>
        </div>
      </div>
    </div>
  );
}
