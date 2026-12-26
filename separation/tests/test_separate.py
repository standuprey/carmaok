import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from carmaoke_separation import SeparationError, separate

FAKE_DEMUCS = """#!/bin/sh
out=""
model=""
stems=""
input=""
while [ $# -gt 0 ]; do
  if [ "$1" = "-o" ]; then out="$2"; shift 2; continue; fi
  if [ "$1" = "-n" ]; then model="$2"; shift 2; continue; fi
  if [ "$1" = "--two-stems" ]; then stems="$2"; shift 2; continue; fi
  input="$1"
  shift
done
if [ -f "$(dirname "$0")/fail" ]; then
  printf 'torch: model download failed\\n' >&2
  exit 1
fi
if [ -f "$(dirname "$0")/missing" ]; then
  exit 0
fi
if [ -f "$(dirname "$0")/progress" ]; then
  printf 'Selected model is a bag of 4 models. You will see that many progress bars per track.\n' >&2
  for pass in 1 2 3 4; do
    printf '  0%%| | 0/2\r 50%%|#| 1/2\r100%%|##| 2/2\r' >&2
  done
fi
name=$(basename "$input" .wav)
target="$out/$model/$name"
mkdir -p "$target"
printf 'vocals' > "$target/vocals.wav"
printf 'instrumental' > "$target/no_vocals.wav"
"""


def fake_demucs(directory: Path, name: str = "demucs") -> Path:
    script = directory / name
    script.write_text(FAKE_DEMUCS)
    script.chmod(0o755)
    return script


class SeparateTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.input = self.dir / "original.wav"
        self.input.write_bytes(b"RIFF....WAVE")
        self.output = self.dir / "song"
        self.demucs = fake_demucs(self.dir)

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def test_writes_vocals_and_instrumental_stems(self) -> None:
        separate(self.input, self.output, demucs=str(self.demucs))
        self.assertEqual((self.output / "vocals.wav").read_bytes(), b"vocals")
        self.assertEqual((self.output / "instrumental.wav").read_bytes(), b"instrumental")

    def test_reports_demucs_failure(self) -> None:
        (self.dir / "fail").write_text("1")
        with self.assertRaisesRegex(SeparationError, "model download failed"):
            separate(self.input, self.output, demucs=str(self.demucs))
        self.assertFalse((self.output / "vocals.wav").exists())

    def test_reports_missing_outputs(self) -> None:
        (self.dir / "missing").write_text("1")
        with self.assertRaisesRegex(SeparationError, "did not produce"):
            separate(self.input, self.output, demucs=str(self.demucs))

    def test_reports_normalized_progress_across_model_passes(self) -> None:
        (self.dir / "progress").write_text("1")
        seen: list[int] = []
        separate(self.input, self.output, demucs=str(self.demucs), progress=seen.append)
        self.assertEqual(seen, sorted(seen))
        self.assertEqual(seen[-1], 100)
        self.assertIn(12, seen)
        self.assertIn(25, seen)
        self.assertIn(50, seen)
        self.assertIn(75, seen)

    def test_cli_reports_progress_lines(self) -> None:
        (self.dir / "progress").write_text("1")
        env = os.environ.copy()
        env["PATH"] = f"{self.dir}:{env.get('PATH', '')}"
        env["PYTHONPATH"] = str(Path(__file__).resolve().parents[1])
        completed = subprocess.run(
            [
                sys.executable,
                "-m",
                "carmaoke_separation",
                str(self.input),
                str(self.output),
            ],
            capture_output=True,
            text=True,
            env=env,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        lines = [line for line in completed.stdout.splitlines() if line.startswith("PROGRESS ")]
        self.assertTrue(lines)
        self.assertEqual(lines[-1], "PROGRESS 100")


if __name__ == "__main__":
    unittest.main()
