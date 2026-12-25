from __future__ import annotations

import os
import shutil
import subprocess
import tempfile
from pathlib import Path

MODEL = "htdemucs_ft"


class SeparationError(Exception):
    """Raised when demucs cannot produce both stems."""


def _last_line(text: str) -> str:
    lines = [line.strip() for line in text.splitlines() if line.strip()]
    return lines[-1] if lines else ""


def separate(input_path: Path, output_dir: Path, demucs: str = "demucs") -> None:
    if not input_path.is_file():
        raise SeparationError(f"Recording not found: {input_path}")
    output_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="carmaok-separation-") as tmp:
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
            completed = subprocess.run(command, capture_output=True, text=True)
        except FileNotFoundError as err:
            raise SeparationError(
                "demucs was not found. Install the separation environment with Poetry."
            ) from err
        if completed.returncode != 0:
            detail = _last_line(completed.stderr) or _last_line(completed.stdout)
            if not detail:
                detail = f"demucs exited with code {completed.returncode}"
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
