from __future__ import annotations

import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path
from typing import Callable

MODEL = "htdemucs_ft"
PERCENT_RE = re.compile(r"(\d{1,3})%")
BAG_RE = re.compile(r"bag of (\d+) models?", re.IGNORECASE)


class SeparationError(Exception):
    """Raised when demucs cannot produce both stems."""


class _ProgressTracker:
    def __init__(self) -> None:
        self.total_passes = 4
        self.pass_index = 0
        self.previous: int | None = None
        self.last_reported = -1

    def feed(self, segment: str) -> list[int]:
        bag = BAG_RE.search(segment)
        if bag:
            self.total_passes = max(1, int(bag.group(1)))
        values: list[int] = []
        for match in PERCENT_RE.finditer(segment):
            percent = min(100, max(0, int(match.group(1))))
            if (
                self.previous is not None
                and percent + 10 < self.previous
                and self.pass_index + 1 < self.total_passes
            ):
                self.pass_index += 1
            self.previous = percent
            overall = int(((self.pass_index + percent / 100) / self.total_passes) * 100)
            overall = min(99, overall)
            if overall > 0 and overall > self.last_reported:
                self.last_reported = overall
                values.append(overall)
        return values


def _last_error_line(recent: list[str]) -> str:
    for line in reversed(recent):
        if line.strip():
            return line.strip()
    return ""


def separate(
    input_path: Path,
    output_dir: Path,
    demucs: str = "demucs",
    progress: Callable[[int], None] | None = None,
) -> None:
    if not input_path.is_file():
        raise SeparationError(f"Recording not found: {input_path}")
    output_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="carmaoke-separation-") as tmp:
        work = Path(tmp)
        command = [
            demucs,
            "-n",
            MODEL,
            "--two-stems",
            "vocals",
            "-o",
            str(work),
            str(input_path),
        ]
        try:
            proc = subprocess.Popen(
                command,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                bufsize=0,
            )
        except FileNotFoundError as err:
            raise SeparationError(
                "demucs was not found. Install the separation environment with Poetry."
            ) from err
        if proc.stdout is None:
            raise SeparationError("could not read demucs output")
        tracker = _ProgressTracker()
        report = progress or (lambda _value: None)
        recent: list[str] = []
        buffer = ""

        def handle(segment: str) -> None:
            if not segment.strip():
                return
            if "%" not in segment:
                recent.append(segment.strip())
            for value in tracker.feed(segment):
                report(value)

        while True:
            chunk = os.read(proc.stdout.fileno(), 4096)
            if not chunk:
                break
            buffer += chunk.decode("utf-8", errors="replace")
            parts = re.split(r"[\r\n]", buffer)
            buffer = parts.pop()
            for segment in parts:
                handle(segment)
        if buffer.strip():
            handle(buffer)
        proc.stdout.close()
        returncode = proc.wait()
        if returncode != 0:
            detail = _last_error_line(recent) or f"demucs exited with code {returncode}"
            raise SeparationError(detail)
        stem_dir = work / MODEL / input_path.stem
        vocals = stem_dir / "vocals.wav"
        instrumental = stem_dir / "no_vocals.wav"
        if not vocals.is_file() or not instrumental.is_file():
            raise SeparationError("demucs did not produce vocals and instrumental stems")
        for source, target_name in ((vocals, "vocals.wav"), (instrumental, "instrumental.wav")):
            staged = output_dir / f".{target_name}.tmp"
            shutil.copyfile(source, staged)
            os.replace(staged, output_dir / target_name)
        report(100)
