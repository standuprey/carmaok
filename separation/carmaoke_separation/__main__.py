import sys
from pathlib import Path

from .separate import SeparationError, separate


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print("Usage: python -m carmaoke_separation <original.wav> <song_dir>", file=sys.stderr)
        return 2
    def emit(value: int) -> None:
        print(f"PROGRESS {value}", flush=True)

    try:
        separate(Path(argv[0]), Path(argv[1]), progress=emit)
    except SeparationError as err:
        print(str(err), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
