mod bridge;
mod convert;
mod import;
mod library;
mod recording;
mod settings;
mod store;
mod transcribe;
mod youtube;

use convert::ConversionState;
use library::Song;
use std::path::Path;
use tauri::State;

fn read_subtitles_at(base: &Path, slug: &str) -> Result<String, String> {
    let path = store::subtitles_path(base, slug)?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Could not load subtitles: {e}"))?;
    let vocals = store::song_dir(base, slug)?.join("vocals.wav");
    if vocals.exists() {
        if let Some(repaired) = transcribe::repair_subtitle_start(&text, Path::new("ffmpeg"), &vocals) {
            let _ = store::write_subtitles(base, slug, &repaired);
            return Ok(repaired);
        }
    }
    Ok(text)
}

fn read_instrumental_at(base: &Path, slug: &str) -> Result<Vec<u8>, String> {
    let path = store::song_dir(base, slug)?.join("instrumental.wav");
    std::fs::read(&path).map_err(|e| format!("Could not load instrumental: {e}"))
}

fn read_original_at(base: &Path, slug: &str) -> Result<Vec<u8>, String> {
    let path = store::song_dir(base, slug)?.join("original.wav");
    std::fs::read(&path).map_err(|e| format!("Could not load original audio: {e}"))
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
fn add_youtube(
    url: String,
    import_state: State<'_, import::ImportState>,
    conversion_state: State<'_, ConversionState>,
) -> Result<import::ImportProgress, String> {
    if import::progress(&import_state).active {
        return Err("A YouTube import is already in progress".to_string());
    }
    let normalized = library::normalize_youtube_url(&url)?
        .ok_or_else(|| "Enter a YouTube URL".to_string())?;
    let entries = if import::is_playlist_url(&normalized) {
        import::fetch_playlist(&normalized)?
    } else {
        let title = youtube::fetch_title(&normalized)?;
        vec![import::ImportEntry {
            title,
            url: normalized,
        }]
    };
    let base = library::data_dir()?;
    library::init(&base)?;
    import::start_import(
        base,
        entries,
        import_state.inner().clone(),
        conversion_state.inner().clone(),
    );
    Ok(import::progress(&import_state))
}

#[tauri::command]
fn import_status(state: State<'_, import::ImportState>) -> import::ImportProgress {
    import::progress(&state)
}

#[tauri::command]
fn youtube_bridge_port() -> u16 {
    bridge::port()
}

#[tauri::command]
fn start_song_recording(
    slug: String,
    recording_state: State<'_, recording::RecordingState>,
    conversion_state: State<'_, ConversionState>,
) -> Result<(), String> {
    let base = library::data_dir()?;
    library::init(&base)?;
    recording::start(
        &base,
        &slug,
        recording_state.inner(),
        conversion_state.inner(),
    )
}

#[tauri::command]
fn stop_song_recording(
    recording_state: State<'_, recording::RecordingState>,
    conversion_state: State<'_, ConversionState>,
) -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    recording::stop(
        &base,
        recording_state.inner(),
        conversion_state.inner(),
    )
}

#[tauri::command]
fn recording_slug(state: State<'_, recording::RecordingState>) -> Option<String> {
    recording::recording_slug(&state)
}

#[tauri::command]
fn get_settings() -> Result<settings::AppSettings, String> {
    settings::get_app_settings()
}

#[tauri::command]
fn save_settings(
    openrouter_api_key: String,
    ytdlp_cookies_browser: String,
) -> Result<settings::AppSettings, String> {
    settings::save_app_settings(&openrouter_api_key, &ytdlp_cookies_browser)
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
fn update_song(
    slug: String,
    name: String,
    youtube_url: Option<String>,
) -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    library::update_song(&base, &slug, &name, youtube_url.as_deref())
}

#[tauri::command]
fn retry_all_failed(
    state: State<'_, ConversionState>,
    retry_state: State<'_, convert::RetryState>,
) -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    convert::retry_all_failed(&base, &state, retry_state.inner())
}

#[tauri::command]
fn retry_status(state: State<'_, convert::RetryState>) -> convert::RetryProgress {
    convert::retry_progress(&state)
}

#[tauri::command]
fn remove_song(slug: String, state: State<'_, ConversionState>) -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    convert::remove_song(&base, &slug, &state)
}

#[tauri::command]
fn song_words(slug: String) -> Result<Option<Vec<transcribe::WordTiming>>, String> {
    let base = library::data_dir()?;
    let path = store::song_dir(&base, &slug)?.join("words.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    let words = serde_json::from_str::<Vec<transcribe::WordTiming>>(&text).map_err(|err| {
        format!("Could not read word timings: {err}")
    })?;
    Ok(Some(transcribe::sanitize_word_timings(words)))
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

#[tauri::command]
fn song_original(slug: String) -> Result<tauri::ipc::Response, String> {
    let base = library::data_dir()?;
    read_original_at(&base, &slug).map(tauri::ipc::Response::new)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if let Err(message) = bridge::start() {
        eprintln!("carmaoke: {message}");
    }
    if let Err(message) = convert::install_separation(&convert::SeparationRunner::from_env()) {
        eprintln!("carmaoke: {message}");
        std::process::exit(1);
    }
    tauri::Builder::default()
        .manage(ConversionState::default())
        .manage(convert::RetryState::default())
        .manage(import::ImportState::default())
        .manage(recording::RecordingState::default())
        .invoke_handler(tauri::generate_handler![
            init_app,
            scan_library,
            add_youtube,
            import_status,
            youtube_bridge_port,
            start_song_recording,
            stop_song_recording,
            recording_slug,
            get_settings,
            save_settings,
            retry_conversion,
            retry_all_failed,
            retry_status,
            update_song,
            remove_song,
            song_subtitles,
            song_words,
            song_instrumental,
            song_original
        ])
        .run(tauri::generate_context!())
        .expect("error while running carmaoke");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reads_song_subtitles_and_instrumental_without_leaving_the_song_folder() {
        let base = std::env::temp_dir().join(format!("carmaoke_assets_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let dir = base.join("songs/my-song");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("subtitles.srt"), "1\n00:00:00,000 --> 00:00:01,000\nHi\n").unwrap();
        fs::write(dir.join("instrumental.wav"), b"RIFF-data").unwrap();
        fs::write(dir.join("original.wav"), b"RIFF-data").unwrap();

        assert_eq!(
            read_subtitles_at(&base, "my-song").unwrap(),
            "1\n00:00:00,000 --> 00:00:01,000\nHi\n"
        );
        assert_eq!(read_instrumental_at(&base, "my-song").unwrap(), b"RIFF-data");
        assert_eq!(read_original_at(&base, "my-song").unwrap(), b"RIFF-data");
        assert!(read_subtitles_at(&base, "../escape").is_err());
        assert!(read_instrumental_at(&base, "missing").is_err());
        assert!(read_original_at(&base, "missing").is_err());
        let _ = fs::remove_dir_all(&base);
    }
}
