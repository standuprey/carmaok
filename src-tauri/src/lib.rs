mod capture;
mod convert;
mod library;
mod store;
mod transcribe;

use capture::AppState;
use convert::ConversionState;
use library::Song;
use std::path::Path;
use tauri::State;

fn read_subtitles_at(base: &Path, slug: &str) -> Result<String, String> {
    let path = store::subtitles_path(base, slug)?;
    std::fs::read_to_string(&path).map_err(|e| format!("Could not load subtitles: {e}"))
}

fn read_instrumental_at(base: &Path, slug: &str) -> Result<Vec<u8>, String> {
    let path = store::song_dir(base, slug)?.join("instrumental.wav");
    std::fs::read(&path).map_err(|e| format!("Could not load instrumental: {e}"))
}

#[tauri::command]
fn init_app() -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    library::init(&base)?;
    convert::recover_interrupted(&base)?;
    library::scan_songs(&base)
}

#[tauri::command]
fn scan_library() -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    library::scan_songs(&base)
}

#[tauri::command]
fn check_capture() -> Result<(), String> {
    capture::check_capture()
}

#[tauri::command]
fn start_recording(state: State<'_, AppState>) -> Result<(), String> {
    let base = library::data_dir()?;
    capture::start_recording(&base, &state)
}

#[tauri::command]
fn stop_recording(state: State<'_, AppState>) -> Result<(), String> {
    let base = library::data_dir()?;
    capture::stop_recording(&base, &state)
}

#[tauri::command]
fn convert_recording(
    name: String,
    state: State<'_, ConversionState>,
) -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    convert::convert_recording(&base, &name, &state)
}

#[tauri::command]
fn retry_conversion(
    slug: String,
    state: State<'_, ConversionState>,
) -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    convert::retry_conversion(&base, &slug, &state)
}

#[tauri::command]
fn remove_song(slug: String, state: State<'_, ConversionState>) -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    convert::remove_song(&base, &slug, &state)
}

#[tauri::command]
fn discard_recording() -> Result<(), String> {
    let base = library::data_dir()?;
    capture::discard_recording(&base)
}

#[tauri::command]
fn song_subtitles(slug: String) -> Result<String, String> {
    let base = library::data_dir()?;
    read_subtitles_at(&base, &slug)
}

#[tauri::command]
fn song_instrumental(slug: String) -> Result<tauri::ipc::Response, String> {
    let base = library::data_dir()?;
    read_instrumental_at(&base, &slug).map(tauri::ipc::Response::new)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState {
            child: std::sync::Mutex::new(None),
        })
        .manage(ConversionState::default())
        .invoke_handler(tauri::generate_handler![
            init_app,
            scan_library,
            check_capture,
            start_recording,
            stop_recording,
            convert_recording,
            retry_conversion,
            remove_song,
            discard_recording,
            song_subtitles,
            song_instrumental
        ])
        .run(tauri::generate_context!())
        .expect("error while running carmaok");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reads_song_subtitles_and_instrumental_without_leaving_the_song_folder() {
        let base = std::env::temp_dir().join(format!("carmaok_assets_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let dir = base.join("songs/my-song");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("subtitles.srt"), "1\n00:00:00,000 --> 00:00:01,000\nHi\n").unwrap();
        fs::write(dir.join("instrumental.wav"), b"RIFF-data").unwrap();

        assert_eq!(
            read_subtitles_at(&base, "my-song").unwrap(),
            "1\n00:00:00,000 --> 00:00:01,000\nHi\n"
        );
        assert_eq!(read_instrumental_at(&base, "my-song").unwrap(), b"RIFF-data");
        assert!(read_subtitles_at(&base, "../escape").is_err());
        assert!(read_instrumental_at(&base, "missing").is_err());
        let _ = fs::remove_dir_all(&base);
    }
}
