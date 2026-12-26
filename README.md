# Carmaoke

A desktop karaoke app for Linux: add a YouTube song or playlist, split it into vocals and instrumental stems with Demucs, transcribe the lyrics with word timings, and play the instrumental with synced lyrics over the original YouTube video.

## Features

- Add a single YouTube video URL or a playlist URL; each track is downloaded as WAV, attached to the library with its YouTube URL, and converted sequentially.
- Stem separation with Demucs (`htdemucs_ft`, two stems: vocals / instrumental).
- Lyric transcription through OpenRouter Whisper with word-level timings for karaoke highlighting.
- YouTube captions (when available) are used as an STT prompt and as a sanity check; a low match flags the song as **Bad transcription** so it can be retried.
- Fullscreen player: YouTube background video, synced lyrics, karaoke word highlighting, progress bar and seek.
- Library search, edit name / YouTube URL, delete, retry single failed song, or retry all failed songs with progress.
- Settings for OpenRouter API key and browser cookies for yt-dlp.
- **Shift** in the library shows a yellow “With vocals” pill; starting a song while holding Shift plays `original.wav` (with vocals) instead of the instrumental.
- Recover old `recorded` / failed entries by clicking the **Failed** pill, which opens the video on YouTube and records system audio through carma, trims leading silence, and reconverts.

## Supported OS

**Linux only.** It relies on WebKitGTK (Tauri on Linux), GStreamer, Poetry/Python, ffmpeg, yt-dlp and PipeWire/carma audio.

Primary target is Arch/Omarchy, but any Linux distribution with the packages below should work.

## Requirements

### System packages

On Arch/Omarchy:

```sh
sudo pacman -S base-devel cmake pkgconf nodejs pnpm rust ffmpeg yt-dlp poetry python \
  webkit2gtk-4.1 gtk3 libsoup3 \
  gst-plugins-base gst-plugins-good gst-plugins-bad gst-plugins-ugly gst-libav \
  pipewire
```

Key pieces:

- **Rust toolchain** (stable, edition 2021) for the Tauri backend.
- **Node.js + pnpm** for the React frontend.
- **ffmpeg** – audio transcode/trim and silence trimming.
- **yt-dlp** – YouTube video/audio download, playlist expansion, and optional subtitle lookup.
- **Poetry + Python >= 3.12, < 4.0** – separation helper environment. Dependencies (`demucs ^4.0.1`, `numpy`) are declared in `separation/pyproject.toml` / `poetry.lock`; the app runs `poetry install` on startup.
- **GStreamer codec plugins** – required for YouTube playback in WebKitGTK (`gst-plugins-base` provides `opusdec`; `gst-plugins-bad`, `gst-plugins-ugly`, `gst-libav` provide the remaining decoders). Without these, videos show “This video is unavailable”/fail to decode.
- **PipeWire + libpipewire** – used by the `carma` engine crate to record system audio when re-recording failed entries.

### Project dependency: carma

`src-tauri/Cargo.toml` depends on the carma crates by relative path:

```toml
engine = { path = "../../carma/crates/engine" }
interfaces = { path = "../../carma/crates/interfaces" }
```

This expects a carma checkout at `~/Projects/carma` alongside this repo (`carmaok` and `carma` under `~/Projects`). Recording failed entries uses a carma project at `~/.local/share/carmaoke/carma/project.json` and the device binding for output alias `out` (`carma port bind output out --device ...`, stored in `~/.carma/devices/ports.json`).

## Configuration

Settings are stored in `~/.local/share/carmaoke/settings.json` (mode `0600`) and edited from the Settings dialog (gear icon, or automatically opens at startup if no API key is configured).

| Setting / env var | Default | Purpose |
| --- | --- | --- |
| `OpenRouter API key` / `OPENROUTER_API_KEY` | none | Required for lyric transcription through OpenRouter. A saved key overrides the env var; a saved blank value disables the fallback. |
| `YouTube cookies from browser` / `CARMAOKE_YTDLP_COOKIES_FROM_BROWSER` | `firefox` | Passed to yt-dlp as `--cookies-from-browser <value>`. Choose **None (anonymous)** (empty value) to disable cookies. Needed for private/account-only/age-restricted videos. |
| `CARMAOKE_YTDLP_COOKIES` | unset | Path to a `cookies.txt` file passed as `--cookies <path>`. |
| `CARMAOKE_STT_MODEL` | `openai/whisper-large-v3` | Override the STT model used on OpenRouter. |
| `CARMAOKE_SEPARATION_DIR` | `<repo>/separation` | Override the Demucs separation helper directory. |

Notes:

- If the selected browser is running/locked, yt-dlp may fail reading cookies; export a `cookies.txt` and use `CARMAOKE_YTDLP_COOKIES` instead.
- The transcription and verification logic uses YouTube regular captions if present (English/original). They are only used as a prompt and for similarity checking — STT still supplies word timings. If the transcript matches less than 55% of caption words (LCS over normalized words), the song gets a **Bad transcription** pill and can be retried.

Data location: `$XDG_DATA_HOME/carmaoke` or `~/.local/share/carmaoke`.

```text
~/.local/share/carmaoke/
├── settings.json
├── carma/project.json          # only needed for re-recording failed entries
└── songs/<slug>/
    ├── song.json               # name, status, youtubeUrl, error/progress
    ├── original.wav            # downloaded / re-recorded audio
    ├── instrumental.wav        # Demucs stem (no vocals)
    ├── vocals.wav              # Demucs stem
    ├── subtitles.srt
    └── words.json              # word-level timings (when available)
```

## Development

```sh
pnpm install
cd separation && poetry install && cd ..
OPENROUTER_API_KEY=sk-or-... pnpm run tauri:dev
```

The key can also be entered in Settings; it does not have to be passed in the environment. If `carma` is expected at a path other than the sibling `../carma`, adjust the path dependencies in `src-tauri/Cargo.toml`.

### Tests

```sh
pnpm run typecheck
pnpm test
cd src-tauri && cargo test --no-default-features
```

### Production build

Use the Tauri CLI so the frontend is embedded (plain `cargo build --release` builds against `devUrl` and shows “localhost connection refused”):

```sh
pnpm run build
./node_modules/.bin/tauri build --no-bundle
```

The binary is at `src-tauri/target/release/carmaoke`.

## Install for the Omarchy launcher

```sh
mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/512x512/apps
cp src-tauri/target/release/carmaoke ~/.local/bin/carmaoke
cp src-tauri/icons/icon.png ~/.local/share/icons/hicolor/512x512/apps/carmaoke.png
cat > ~/.local/share/applications/carmaoke.desktop <<'EOF'
[Desktop Entry]
Type=Application
Name=Carmaoke
Comment=YouTube karaoke library with stem separation and synced lyrics
Exec=$HOME/.local/bin/carmaoke
Icon=carmaoke
Terminal=false
Categories=AudioVideo;Audio;Player;
StartupWMClass=carmaoke
EOF
update-desktop-database ~/.local/share/applications
```

The app then appears in the app launcher.

## Keyboard shortcuts (fullscreen playback)

| Key | Action |
| --- | --- |
| `Space` | Play / pause (audio, lyrics and YouTube background together) |
| `←` | Seek backward 10s |
| `→` | Seek forward 10s |
| `Esc` | Stop and return to the library |
| Hold `Shift` (library) | Show “With vocals”; opening a song starts `original.wav` instead of the instrumental |

Clicking the fullscreen background also toggles play/pause.

## Known limitations

- Whisper word timestamps on sung vocals can be noisy on long instrumental or heavily processed tracks; corrupt zero-duration/duplicate timings are filtered, cues with unreliable word timings fall back to plain white subtitle text, and caption similarity can flag bad transcriptions for retry.
- YouTube background video is driven through a small local HTTP bridge (`http://localhost:<port>/player`) because Tauri's production `tauri://` origin has no valid HTTP referrer for YouTube embeds; it syncs to the audio clock every 5 seconds.
- The UI itself is English-only; songs/lyrics can be any language supported by Whisper.
- Re-recording failed entries records through carma's `out` monitor alias and requires the output port to be bound in the carma device catalog.
