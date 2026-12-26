import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import type { Song } from "@/lib/types";

const fake = vi.hoisted(() => ({
  songs: [] as Song[],
  finish: null as { status: Song["status"]; error?: string } | null,
  progress: null as number | null,
  importProgress: { active: false, total: 0, completed: 0, current: null as string | null, error: null as string | null },
  settings: { openrouterApiKey: "test-key", ytdlpCookiesBrowser: "firefox" },
  reset() {
    this.songs = [];
    this.finish = null;
    this.progress = null;
    this.importProgress = { active: false, total: 0, completed: 0, current: null, error: null };
    this.settings = { openrouterApiKey: "test-key", ytdlpCookiesBrowser: "firefox" };
  },
}));

const fakePlayer = vi.hoisted(() => ({
  subtitles: "",
  audio: new Uint8Array([1, 2, 3, 4]).buffer,
  reset() {
    this.subtitles = "";
    this.audio = new Uint8Array([1, 2, 3, 4]).buffer;
  },
}));

vi.mock("@/components/playerBackend", () => ({
  loadSubtitles: vi.fn(async () => fakePlayer.subtitles),
  loadInstrumental: vi.fn(async () => fakePlayer.audio),
  loadWords: vi.fn(async () => null),
}));

class FakeAudio extends EventTarget {
  src: string;
  currentTime = 0;
  duration = 30;
  paused = true;
  plays = 0;
  pauses = 0;
  constructor(src = "") {
    super();
    this.src = src;
    audios.push(this);
  }
  play() {
    this.paused = false;
    this.plays += 1;
    return Promise.resolve();
  }
  pause() {
    this.paused = true;
    this.pauses += 1;
  }
}

const audios: FakeAudio[] = [];

vi.mock("@/lib/backend", () => ({
  initApp: vi.fn(async () => [...fake.songs]),
  scanLibrary: vi.fn(async () => {
    if (fake.finish) {
      const { status, error } = fake.finish;
      fake.songs = fake.songs.map((song) =>
        song.status === "converting" ? { ...song, status, error, progress: undefined } : song,
      );
      fake.finish = null;
    }
    if (fake.progress !== null) {
      fake.songs = fake.songs.map((song) =>
        song.status === "converting" ? { ...song, progress: fake.progress ?? undefined } : song,
      );
    }
    return [...fake.songs];
  }),
  addYoutube: vi.fn(async (url: string) => {
    if (!/youtu\.?be/.test(url)) throw "Enter a valid YouTube URL";
    if (url.includes("missing")) throw "Could not fetch YouTube title: Video unavailable";
    if (url.includes("/playlist")) {
      fake.importProgress = {
        active: true,
        total: 2,
        completed: 0,
        current: "First Playlist Song",
        error: null,
      };
      return { ...fake.importProgress };
    }
    const title = "Derived YouTube Title";
    const slug = "derived-youtube-title";
    fake.songs = [
      ...fake.songs,
      { id: slug, name: title, status: "converting", duration: 0, youtubeUrl: url },
    ];
    fake.importProgress = { active: true, total: 1, completed: 0, current: title, error: null };
    return { ...fake.importProgress };
  }),
  importStatus: vi.fn(async () => ({ ...fake.importProgress })),
  youtubeBridgePort: vi.fn(async () => 45678),
  getSettings: vi.fn(async () => ({ ...fake.settings })),
  saveSettings: vi.fn(async (openrouterApiKey: string, ytdlpCookiesBrowser: string) => {
    fake.settings = { openrouterApiKey, ytdlpCookiesBrowser };
    return { ...fake.settings };
  }),
  retryConversion: vi.fn(async (slug: string) => {
    fake.songs = fake.songs.map((song) =>
      song.id === slug ? { ...song, status: "converting", error: undefined } : song,
    );
    return [...fake.songs];
  }),
  updateSong: vi.fn(async (slug: string, name: string, youtubeUrl: string | null) => {
    const trimmed = name.trim();
    if (!trimmed) throw "Song name is required";
    if (fake.songs.some((song) => song.id !== slug && song.name.toLowerCase() === trimmed.toLowerCase())) {
      throw "A song with this name already exists";
    }
    fake.songs = fake.songs.map((song) =>
      song.id === slug ? { ...song, name: trimmed, youtubeUrl: youtubeUrl ?? undefined } : song,
    );
    return [...fake.songs];
  }),
  removeSong: vi.fn(async (slug: string) => {
    fake.songs = fake.songs.filter((song) => song.id !== slug);
    return [...fake.songs];
  }),
}));

function renderApp() {
  return render(
    <div className="carma-dark">
      <App />
    </div>,
  );
}

describe("carmaoke library", () => {
  beforeEach(() => {
    fake.reset();
    fakePlayer.reset();
    audios.length = 0;
    vi.stubGlobal("Audio", FakeAudio);
    URL.createObjectURL = vi.fn(() => "blob:fake-audio");
    URL.revokeObjectURL = vi.fn();
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("adds a single youtube url, shows import progress, and fills the library", async () => {
    renderApp();
    await waitFor(() => expect(screen.getByText("No songs yet")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: /youtube 2 carmaoke/i }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("YouTube URL"), {
      target: { value: "https://youtu.be/dQw4w9WgXcQ" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Add" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(await screen.findByRole("status")).toHaveTextContent("Importing YouTube: 0/1 — Derived YouTube Title");
    expect(await screen.findByText("Derived YouTube Title")).toBeInTheDocument();
    expect(screen.getByText("Converting")).toBeInTheDocument();

    fake.progress = 42;
    expect(await screen.findByText("Converting 42%")).toBeInTheDocument();
    fake.progress = null;
    fake.finish = { status: "ready" };
    expect(await screen.findByRole("button", { name: "Open Derived YouTube Title" })).toBeInTheDocument();
    expect(screen.queryByText("Ready")).not.toBeInTheDocument();
    fake.importProgress = { active: false, total: 1, completed: 1, current: null, error: null };
    await waitFor(() => expect(screen.queryByRole("status")).not.toBeInTheDocument());
  });

  it("imports a playlist url and shows progress across songs", async () => {
    renderApp();
    fireEvent.click(await screen.findByRole("button", { name: /youtube 2 carmaoke/i }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("YouTube URL"), {
      target: { value: "https://www.youtube.com/playlist?list=PL123" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Add" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(await screen.findByRole("status")).toHaveTextContent("Importing YouTube: 0/2 — First Playlist Song");
    fake.importProgress = { active: false, total: 2, completed: 2, current: null, error: null };
    await waitFor(() => expect(screen.queryByRole("status")).not.toBeInTheDocument());
  });

  it("shows add-youtube errors in the dialog", async () => {
    renderApp();
    fireEvent.click(await screen.findByRole("button", { name: /youtube 2 carmaoke/i }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("YouTube URL"), { target: { value: "https://example.com" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Add" }));
    expect(await within(dialog).findByText("Enter a valid YouTube URL")).toBeInTheDocument();
    fireEvent.change(within(dialog).getByLabelText("YouTube URL"), {
      target: { value: "https://youtu.be/missing" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Add" }));
    expect(await within(dialog).findByText(/Video unavailable/)).toBeInTheDocument();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("shows a failed song with its error and retries it to Ready", async () => {
    fake.songs = [
      {
        id: "neon-rain",
        name: "Neon Rain",
        status: "failed",
        duration: 0,
        error: "Separation failed: htdemucs_ft model not available",
      },
    ];
    renderApp();
    expect(await screen.findByText("Separation failed: htdemucs_ft model not available")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /retry/i }));
    await waitFor(() => expect(screen.getByText("Converting")).toBeInTheDocument());
    expect(screen.getByRole("button", { name: /youtube 2 carmaoke/i })).toBeDisabled();
    fake.finish = { status: "ready" };
    expect(await screen.findByRole("button", { name: "Open Neon Rain" })).toBeInTheDocument();
    expect(screen.queryByText("Ready")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /youtube 2 carmaoke/i })).toBeEnabled();
  });

  it("removes a failed song from the library", async () => {
    fake.songs = [
      {
        id: "neon-rain",
        name: "Neon Rain",
        status: "failed",
        duration: 0,
        error: "Separation failed: boom",
      },
    ];
    renderApp();
    await waitFor(() => expect(screen.getByText("Neon Rain")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: /remove/i }));
    await waitFor(() => expect(screen.queryByText("Neon Rain")).not.toBeInTheDocument());
    expect(screen.getByText("No songs yet")).toBeInTheDocument();
  });

  it("edits a song name and youtube url and shows the video behind fullscreen lyrics", async () => {
    fakePlayer.subtitles = `1
00:00:01,000 --> 00:00:03,000
Hello
`;
    fake.songs = [{ id: "neon-rain", name: "Neon Rain", status: "ready", duration: 30 }];
    renderApp();
    fireEvent.click(await screen.findByRole("button", { name: "Edit Neon Rain" }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("Song name"), { target: { value: "Renamed Song" } });
    fireEvent.change(within(dialog).getByLabelText("YouTube URL (optional)"), {
      target: { value: "https://youtu.be/dQw4w9WgXcQ" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: "Open Renamed Song" }));
    await waitFor(() => expect(audios).toHaveLength(1));
    const audio = audios[0];
    const fullscreen = await screen.findByTestId("fullscreen");
    const frame = await within(fullscreen).findByTestId("youtube-background");
    expect(frame).toHaveAttribute("src", "http://localhost:45678/player?video=dQw4w9WgXcQ");
    act(() => {
      audio.currentTime = 1.5;
      audio.dispatchEvent(new Event("timeupdate"));
    });
    const lyric = within(fullscreen).getByTestId("lyric-text");
    expect(lyric).toHaveTextContent("Hello");
    expect(lyric).toHaveClass("bg-[rgba(0,0,0,0.7)]");
    expect(lyric).toHaveClass("text-white");
  });

  it("shows an edit error for a duplicate song name and deletes after confirmation", async () => {
    fake.songs = [
      { id: "a", name: "Alpha", status: "ready", duration: 30 },
      { id: "b", name: "Beta", status: "ready", duration: 30 },
    ];
    renderApp();
    fireEvent.click(await screen.findByRole("button", { name: "Edit Beta" }));
    let dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("Song name"), { target: { value: "alpha" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await within(dialog).findByText("A song with this name already exists")).toBeInTheDocument();

    fireEvent.click(within(dialog).getByLabelText("Song name"));
    fireEvent.change(within(dialog).getByLabelText("Song name"), { target: { value: "Beta" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    const dialogs = await screen.findAllByRole("dialog");
    const confirm = dialogs[dialogs.length - 1];
    fireEvent.click(within(confirm).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(screen.queryByText("Beta")).not.toBeInTheDocument());
  });

  it("plays a ready song directly in fullscreen with synced cues, progress bar and controls", async () => {
    fakePlayer.subtitles = `1
00:00:01,000 --> 00:00:03,000
Hello

2
00:00:04,000 --> 00:00:06,000
World
`;
    fake.songs = [{ id: "neon-rain", name: "Neon Rain", status: "ready", duration: 30 }];
    renderApp();
    fireEvent.click(await screen.findByRole("button", { name: "Open Neon Rain" }));
    const fullscreen = await screen.findByTestId("fullscreen");
    await waitFor(() => expect(audios).toHaveLength(1));
    const audio = audios[0];
    await waitFor(() => expect(audio.paused).toBe(false));
    act(() => {
      audio.currentTime = 1.5;
      audio.dispatchEvent(new Event("timeupdate"));
    });
    expect(within(fullscreen).getByTestId("lyric-text")).toHaveTextContent("Hello");
    fireEvent.keyDown(window, { key: " " });
    expect(audio.paused).toBe(true);
    fireEvent.keyDown(window, { key: " " });
    expect(audio.paused).toBe(false);
    fireEvent.click(fullscreen);
    await waitFor(() => expect(audio.paused).toBe(true));
    fireEvent.click(fullscreen);
    await waitFor(() => expect(audio.paused).toBe(false));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId("fullscreen")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open Neon Rain" })).toBeInTheDocument();
  });

  it("seeks to a new position and shows blank between cues", async () => {
    fakePlayer.subtitles = `1
00:00:01,000 --> 00:00:03,000
Hello

2
00:00:04,000 --> 00:00:06,000
World
`;
    fake.songs = [{ id: "neon-rain", name: "Neon Rain", status: "ready", duration: 30 }];
    renderApp();
    fireEvent.click(await screen.findByRole("button", { name: "Open Neon Rain" }));
    await waitFor(() => expect(audios).toHaveLength(1));
    const audio = audios[0];
    fireEvent.change(screen.getByLabelText("Seek"), { target: { value: "1.5" } });
    expect(audio.currentTime).toBe(1.5);
    expect(within(screen.getByTestId("fullscreen")).getByTestId("lyric-text")).toHaveTextContent("Hello");
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.click(await screen.findByRole("button", { name: "Open Neon Rain" }));
    await waitFor(() => expect(audios).toHaveLength(2));
    fireEvent.change(screen.getByLabelText("Seek"), { target: { value: "3.5" } });
    expect(within(screen.getByTestId("fullscreen")).queryByTestId("lyric-text")).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.click(await screen.findByRole("button", { name: "Open Neon Rain" }));
    await waitFor(() => expect(audios).toHaveLength(3));
    fireEvent.change(screen.getByLabelText("Seek"), { target: { value: "4.5" } });
    expect(within(screen.getByTestId("fullscreen")).getByTestId("lyric-text")).toHaveTextContent("World");
  });

  it("opens settings on startup when the openrouter key is missing and saves the browser choice", async () => {
    fake.settings = { openrouterApiKey: "", ytdlpCookiesBrowser: "firefox" };
    renderApp();
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("OpenRouter API key"), { target: { value: "sk-or-new" } });
    fireEvent.change(within(dialog).getByLabelText("YouTube cookies from browser"), { target: { value: "chrome" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(fake.settings).toEqual({ openrouterApiKey: "sk-or-new", ytdlpCookiesBrowser: "chrome" });
  });

  it("opens settings from the header icon when a key is already configured", async () => {
    renderApp();
    await waitFor(() => expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument());
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByLabelText("OpenRouter API key")).toHaveValue("test-key");
    expect(within(dialog).getByLabelText("YouTube cookies from browser")).toHaveValue("firefox");
  });
});
