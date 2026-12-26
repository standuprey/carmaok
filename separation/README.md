# carmaoke separation helper

Separates a song WAV into `vocals.wav` and `instrumental.wav` inside the song folder using `demucs -n htdemucs_ft --two-stems vocals`.

Install once with Poetry (Python 3.12+ and the `demucs` 4.x dependency):

```sh
cd separation
poetry install
```

Run it against a recording and an output folder:

```sh
poetry run python -m carmaoke_separation /path/to/original.wav /path/to/song-folder
```

Model weights download on the first conversion. While demucs runs, the helper prints `PROGRESS <percent>` lines to stdout for the app to display.
