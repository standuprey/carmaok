import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import App from "./App";

function renderApp() {
  return render(
    <div className="carma-dark">
      <App />
    </div>,
  );
}

describe("carmaok prototype", () => {
  it("records, validates the name, converts and shows the song in the library", () => {
    vi.useFakeTimers();
    renderApp();
    fireEvent.click(screen.getByRole("button", { name: /record/i }));
    act(() => vi.advanceTimersByTime(2000));
    expect(screen.getByText("00:02")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /stop/i }));
    const dialog = screen.getByRole("dialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Convert" }));
    expect(within(dialog).getByText("Song name is required")).toBeInTheDocument();
    fireEvent.change(within(dialog).getByLabelText("Song name"), { target: { value: "midnight drive" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Convert" }));
    expect(within(dialog).getByText("A song with this name already exists")).toBeInTheDocument();
    fireEvent.change(within(dialog).getByLabelText("Song name"), { target: { value: "My Song" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Convert" }));
    expect(screen.getByText("My Song")).toBeInTheDocument();
    expect(screen.getByText("Converting")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /record/i })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Retry" })).toBeDisabled();
    act(() => vi.advanceTimersByTime(2500));
    expect(screen.getAllByText("Ready").length).toBeGreaterThan(1);
    vi.useRealTimers();
  });

  it("shows the player and fullscreen cue with gap and escape", () => {
    vi.useFakeTimers();
    renderApp();
    fireEvent.click(screen.getByText("Midnight Drive"));
    expect(screen.getByText("Back to library")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Play" }));
    expect(screen.getByTestId("fullscreen")).toBeInTheDocument();
    act(() => vi.advanceTimersByTime(1500));
    expect(screen.getByText("Woke up to the city humming")).toBeInTheDocument();
    const seek = screen.queryByLabelText("Seek");
    expect(seek).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByText("Back to library")).toBeInTheDocument();
    const slider = screen.getByLabelText("Seek");
    fireEvent.change(slider, { target: { value: "14" } });
    expect(screen.getByText("00:14")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Full screen" }));
    expect(screen.queryByText("Woke up to the city humming")).not.toBeInTheDocument();
    vi.useRealTimers();
  });

  it("filters the library with full text search", () => {
    renderApp();
    const search = screen.getByLabelText("Search songs");
    fireEvent.change(search, { target: { value: "rain" } });
    expect(screen.getByText("Neon Rain")).toBeInTheDocument();
    expect(screen.queryByText("Midnight Drive")).not.toBeInTheDocument();
    fireEvent.change(search, { target: { value: "failed" } });
    expect(screen.getByText("Neon Rain")).toBeInTheDocument();
    fireEvent.change(search, { target: { value: "nothing matches" } });
    expect(screen.getByText("No songs match this search.")).toBeInTheDocument();
  });

  it("removes songs and shows the empty library", () => {
    renderApp();
    while (screen.queryAllByRole("button", { name: /remove/i }).length > 0) {
      fireEvent.click(screen.getAllByRole("button", { name: /remove/i })[0]);
    }
    expect(screen.getByText("No songs yet")).toBeInTheDocument();
  });
});
