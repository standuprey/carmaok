# carmaoke UI reference

Accepted prototype screens captured from the Tauri frontend at 1040 × 720.
Palette follows the Carma anthracite theme. Header uses the Carma mark and Carma-style `carma` wordmark with a thinner `ok`.

| State | Capture | Notes |
| --- | --- | --- |
| Populated library | `01-library-populated.png` | Ready row opens the player; Failed row shows error, Retry and Remove. |
| Recording in progress | `02-recording.png` | Red Record becomes Stop with elapsed timer. |
| Stop dialog validation | `03-stop-dialog-validation.png` | Song name required error keeps the dialog open. |
| Converting row | `04-converting.png` | Record and Retry disabled while converting. |
| Converted library | `05-library-ready.png` | Successful conversion moves the row to Ready. |
| Player view | `06-player.png` | Song title, Back to library, play/pause, seek bar, times and Full screen. |
| Fullscreen active cue | `07-fullscreen-active-cue.png` | Only the active subtitle cue, very large and centered. |
| Fullscreen between cues | `08-fullscreen-gap.png` | Blank screen when no cue is active. |
| Full text search | `10-library-search.png` | Search filters songs by name, status and error text. |
| Empty library | `09-library-empty.png` | Empty message plus Record action. |

## Agreed differences
- Prototype includes Remove on Ready rows so the empty library can be demonstrated; later songs keep Remove on Failed rows.
- Palette and header follow the Carma desktop app; `carma` keeps the Carma wordmark weight and `ok` is extralight.
- Library rows can be filtered with a full text search across name, status and error text.
- All recording, conversion, playback and subtitle states use local mock data only.

## Acceptance
Human acceptance pending.
