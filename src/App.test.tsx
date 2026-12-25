import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import type { Song } from "@/lib/types";

const fake = vi.hoisted(() => ({
  songs: [] as Song[],
  tempPresent: false,
  captureError: null as string | null,
  recording: false,
  startCalls: 0,
  failStop: false,
  progress: null as number | null,
  finish: null as { status: Song["status"]; error?: string } | null,
  reset() {
    this.songs = [];
    this.tempPresent = false;
    this.captureError = null;
    this.recording = false;
    this.startCalls = 0;
    this.failStop = false;
    this.progress = null;
    this.finish = null;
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
  checkCapture: vi.fn(async () => {
    if (fake.captureError) throw fake.captureError;
  }),
  startRecording: vi.fn(async () => {
    fake.startCalls += 1;
    if (fake.captureError) throw fake.captureError;
    fake.recording = true;
    fake.tempPresent = true;
  }),
  stopRecording: vi.fn(async () => {
    fake.recording = false;
    if (fake.failStop) {
      fake.tempPresent = false;
      throw "Recording failed: carma exited with code 1";
    }
  }),
  convertRecording: vi.fn(async (name: string) => {
    const trimmed = name.trim();
    if (!trimmed) throw "Song name is required";
    if (fake.songs.some((song) => song.name.toLowerCase() === trimmed.toLowerCase())) {
      throw "A song with this name already exists";
    }
    const slug = trimmed
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "");
    fake.songs = [
      ...fake.songs,
      { id: slug, name: trimmed, status: "converting", duration: 0 },
    ];
    fake.tempPresent = false;
    return [...fake.songs];
  }),
  discardRecording: vi.fn(async () => {
    fake.tempPresent = false;
  }),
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
  retryConversion: vi.fn(async (slug: string) => {
    fake.songs = fake.songs.map((song) =>
      song.id === slug ? { ...song, status: "converting", error: undefined } : song,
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

async function recordAndStop() {
  await waitFor(() => expect(screen.getByRole("button", { name: /record/i })).toBeEnabled());
  fireEvent.click(screen.getByRole("button", { name: /record/i }));
  await waitFor(() => expect(screen.getByRole("button", { name: /stop/i })).toBeInTheDocument());
  fireEvent.click(screen.getByRole("button", { name: /stop/i }));
  return waitFor(() => screen.getByRole("dialog"));
}

describe("carmaok library", () => {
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

  it("records a take, validates names, converts it and keeps it after restart", async () => {
    const view = renderApp();
    await waitFor(() => expect(screen.getByText("No songs yet")).toBeInTheDocument());
    const dialog = await recordAndStop();

    fireEvent.click(within(dialog).getByRole("button", { name: "Convert" }));
    expect(await within(dialog).findByText("Song name is required")).toBeInTheDocument();
    expect(screen.getByRole("dialog")).toBeInTheDocument();

    fireEvent.change(within(dialog).getByLabelText("Song name"), { target: { value: "My Song" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Convert" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(screen.getByText("My Song")).toBeInTheDocument();
    expect(screen.getByText("Converting")).toBeInTheDocument();
    expect(fake.tempPresent).toBe(false);

    fake.finish = { status: "ready" };
    expect(await screen.findByText("Ready")).toBeInTheDocument();

    view.unmount();
    renderApp();
    await waitFor(() => expect(screen.getByText("My Song")).toBeInTheDocument());
    expect(screen.getByText("Ready")).toBeInTheDocument();
  });

  it("rejects a case-insensitive duplicate name in the open dialog", async () => {
    fake.songs = [{ id: "my-song", name: "My Song", status: "recorded", duration: 0 }];
    renderApp();
    const dialog = await recordAndStop();
    fireEvent.change(within(dialog).getByLabelText("Song name"), { target: { value: "my song" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Convert" }));
    expect(await within(dialog).findByText("A song with this name already exists")).toBeInTheDocument();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(fake.tempPresent).toBe(true);
  });

  it("discards a take without creating a song folder", async () => {
    renderApp();
    const dialog = await recordAndStop();
    fireEvent.click(within(dialog).getByRole("button", { name: "Discard" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(fake.tempPresent).toBe(false);
    expect(fake.songs).toHaveLength(0);
    expect(screen.getByText("No songs yet")).toBeInTheDocument();
  });

  it("shows an error and starts no recording when carma output is unavailable", async () => {
    fake.captureError = "carma output port 'out' is not bound.";
    renderApp();
    expect(await screen.findByRole("alert")).toHaveTextContent("carma output port 'out' is not bound.");
    await waitFor(() => expect(screen.getByRole("button", { name: /record/i })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: /record/i }));
    await waitFor(() => expect(fake.startCalls).toBe(0));
    expect(screen.getByRole("button", { name: /record/i })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /stop/i })).not.toBeInTheDocument();
  });

  it("disables Record and other Retry buttons while a song converts", async () => {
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
    await waitFor(() => expect(screen.getByText("Neon Rain")).toBeInTheDocument());
    const dialog = await recordAndStop();
    fireEvent.change(within(dialog).getByLabelText("Song name"), { target: { value: "My Song" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Convert" }));

    expect(await screen.findByText("Converting")).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /record/i })).toBeDisabled();
    expect(screen.getByRole("button", { name: /retry/i })).toBeDisabled();

    fake.progress = 42;
    expect(await screen.findByText("Converting 42%")).toBeInTheDocument();
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "42");

    fake.progress = null;
    fake.finish = { status: "ready" };
    expect(await screen.findByText("Ready")).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("button", { name: /retry/i })).toBeEnabled());
    expect(screen.getByRole("button", { name: /record/i })).toBeEnabled();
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
    const retry = screen.getByRole("button", { name: /retry/i });
    expect(retry).toBeEnabled();
    fireEvent.click(retry);

    await waitFor(() => expect(screen.getByRole("button", { name: /record/i })).toBeDisabled());
    expect(screen.getByText("Converting")).toBeInTheDocument();
    fake.finish = { status: "ready" };
    expect(await screen.findByText("Ready")).toBeInTheDocument();
    expect(screen.queryByText("Separation failed: htdemucs_ft model not available")).not.toBeInTheDocument();
  });

  it("removes a failed song from the library", async () => {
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
    await waitFor(() => expect(screen.getByText("Neon Rain")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: /remove/i }));
    await waitFor(() => expect(screen.queryByText("Neon Rain")).not.toBeInTheDocument());
    expect(screen.getByText("No songs yet")).toBeInTheDocument();
  });

  it("plays a ready song in fullscreen with synced cues and space/escape controls", async () => {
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
    expect(await screen.findByRole("heading", { name: "Neon Rain" })).toBeInTheDocument();
    await waitFor(() => expect(audios).toHaveLength(1));
    const audio = audios[0];

    fireEvent.click(screen.getByRole("button", { name: "Play" }));
    const fullscreen = await screen.findByTestId("fullscreen");
    expect(audio.paused).toBe(false);
    expect(within(fullscreen).queryByText("Hello")).not.toBeInTheDocument();

    act(() => {
      audio.currentTime = 1.5;
      audio.dispatchEvent(new Event("timeupdate"));
    });
    expect(within(fullscreen).getByText("Hello")).toBeInTheDocument();

    act(() => {
      audio.currentTime = 3.5;
      audio.dispatchEvent(new Event("timeupdate"));
    });
    expect(within(fullscreen).queryByText("Hello")).not.toBeInTheDocument();

    fireEvent.keyDown(window, { key: " " });
    expect(audio.paused).toBe(true);
    fireEvent.keyDown(window, { key: " " });
    expect(audio.paused).toBe(false);

    act(() => {
      audio.currentTime = 4.2;
      audio.dispatchEvent(new Event("timeupdate"));
    });
    expect(within(fullscreen).getByText("World")).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId("fullscreen")).not.toBeInTheDocument();
    expect(audio.paused).toBe(false);
    expect(screen.getByLabelText("Seek")).toHaveValue("4.2");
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
    fireEvent.click(screen.getByRole("button", { name: /full screen/i }));
    expect(within(screen.getByTestId("fullscreen")).getByText("Hello")).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.change(screen.getByLabelText("Seek"), { target: { value: "3.5" } });
    fireEvent.click(screen.getByRole("button", { name: /full screen/i }));
    expect(within(screen.getByTestId("fullscreen")).queryByText("Hello")).not.toBeInTheDocument();

    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.change(screen.getByLabelText("Seek"), { target: { value: "4.5" } });
    fireEvent.click(screen.getByRole("button", { name: /full screen/i }));
    expect(within(screen.getByTestId("fullscreen")).getByText("World")).toBeInTheDocument();
  });

  it("keeps the take out of the library and shows an error when carma fails on stop", async () => {
    fake.failStop = true;
    renderApp();
    await waitFor(() => expect(screen.getByRole("button", { name: /record/i })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: /record/i }));
    await waitFor(() => expect(screen.getByRole("button", { name: /stop/i })).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: /stop/i }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Recording failed: carma exited with code 1");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
