mod capture;
mod library;

use capture::AppState;
use library::Song;
use tauri::State;

#[tauri::command]
fn init_app() -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    library::init(&base)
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
fn convert_recording(name: String) -> Result<Vec<Song>, String> {
    let base = library::data_dir()?;
    capture::convert_recording(&base, &name)
}

#[tauri::command]
fn discard_recording() -> Result<(), String> {
    let base = library::data_dir()?;
    capture::discard_recording(&base)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState {
            child: std::sync::Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            init_app,
            scan_library,
            check_capture,
            start_recording,
            stop_recording,
            convert_recording,
            discard_recording
        ])
        .run(tauri::generate_context!())
        .expect("error while running carmaok");
}
