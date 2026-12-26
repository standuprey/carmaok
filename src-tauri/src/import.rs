use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;

use crate::convert::{self, ConversionState};
use crate::library;

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct ImportProgress {
    pub active: bool,
    pub total: usize,
    pub completed: usize,
    pub current: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Default)]
pub struct ImportState {
    status: Arc<Mutex<ImportProgress>>,
}

pub fn progress(state: &ImportState) -> ImportProgress {
    state.status.lock().map(|guard| guard.clone()).unwrap_or_default()
}

fn update_status(state: &ImportState, update: impl FnOnce(&mut ImportProgress)) {
    if let Ok(mut guard) = state.status.lock() {
        update(&mut guard);
    }
}

pub fn auth_args_from(
    cookies_from_browser: Option<String>,
    cookies_file: Option<String>,
) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(browser) = cookies_from_browser
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        args.push("--cookies-from-browser".to_string());
        args.push(browser);
    }
    if let Some(path) = cookies_file
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        args.push("--cookies".to_string());
        args.push(path);
    }
    args
}

pub fn ytdlp_auth_args() -> Vec<String> {
    auth_args_from(
        crate::settings::cookies_browser(),
        std::env::var("CARMAOKE_YTDLP_COOKIES").ok(),
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportEntry {
    pub title: String,
    pub url: String,
}

pub fn is_playlist_url(url: &str) -> bool {
    url.contains("/playlist") || (url.contains("list=") && !url.contains("v="))
}

pub fn parse_playlist_json(body: &str) -> Result<Vec<ImportEntry>, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|e| format!("Could not read playlist response: {e}"))?;
    let entries = value
        .get("entries")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "That URL is not a playlist".to_string())?;
    let mut songs = Vec::new();
    for entry in entries {
        let Some(id) = entry.get("id").and_then(|v| v.as_str()).filter(|v| !v.is_empty()) else {
            continue;
        };
        let Some(title) = entry
            .get("title")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|v| !v.is_empty())
        else {
            continue;
        };
        let url = entry
            .get("url")
            .and_then(|v| v.as_str())
            .filter(|v| v.starts_with("http"))
            .map(|v| v.to_string())
            .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={id}"));
        songs.push(ImportEntry {
            title: title.to_string(),
            url,
        });
    }
    if songs.is_empty() {
        return Err("No songs found in this playlist".to_string());
    }
    Ok(songs)
}

pub fn fetch_playlist(url: &str) -> Result<Vec<ImportEntry>, String> {
    let output = Command::new("yt-dlp")
        .args(["--flat-playlist", "--dump-single-json", "--no-warnings"])
        .args(ytdlp_auth_args())
        .arg("--")
        .arg(url)
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                "yt-dlp was not found on PATH. Install yt-dlp to import playlists.".to_string()
            } else {
                format!("Could not run yt-dlp: {err}")
            }
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .map(|line| line.trim().to_string())
            .unwrap_or_else(|| format!("yt-dlp exited with {}", output.status));
        return Err(format!("Could not read YouTube playlist: {detail}"));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_playlist_json(&stdout)
}

pub fn start_import(
    base: PathBuf,
    entries: Vec<ImportEntry>,
    state: ImportState,
    conversion: ConversionState,
) {
    let first_title = entries.first().map(|entry| entry.title.clone());
    update_status(&state, |status| {
        *status = ImportProgress {
            active: true,
            total: entries.len(),
            completed: 0,
            current: first_title,
            error: None,
        };
    });
    let worker_state = state.clone();
    let spawned = thread::Builder::new()
        .name("youtube-import".to_string())
        .spawn(move || {
            let mut last_error = None;
            for (index, entry) in entries.iter().enumerate() {
                update_status(&worker_state, |status| {
                    status.current = Some(entry.title.clone());
                });
                match import_video(&base, &entry.title, &entry.url, &conversion) {
                    Ok(()) => {
                        convert::wait_until_idle(&conversion);
                    }
                    Err(err) => {
                        last_error = Some(format!("Skipped \"{}\": {err}", entry.title));
                    }
                }
                update_status(&worker_state, |status| {
                    status.completed = index + 1;
                    if last_error.is_some() {
                        status.error = last_error.clone();
                    }
                });
            }
            update_status(&worker_state, |status| {
                status.active = false;
                status.current = None;
            });
        });
    if let Err(err) = spawned {
        update_status(&state, |status| {
            status.active = false;
            status.error = Some(format!("Could not start YouTube import: {err}"));
        });
    }
}

fn import_video(
    base: &Path,
    title: &str,
    url: &str,
    conversion: &ConversionState,
) -> Result<(), String> {
    let dir_name = format!(
        "youtube-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let temp_dir = base.join("tmp").join(dir_name);
    fs::create_dir_all(&temp_dir).map_err(|e| format!("Could not create download folder: {e}"))?;
    let result = (|| -> Result<(), String> {
        let template = temp_dir.join("track.%(ext)s");
        let output = Command::new("yt-dlp")
            .args([
                "--no-playlist",
                "--no-warnings",
                "-x",
                "--audio-format",
                "wav",
                "--audio-quality",
                "0",
            ])
            .args(ytdlp_auth_args())
            .arg("-o")
            .arg(&template)
            .arg(url)
            .output()
            .map_err(|err| {
                if err.kind() == std::io::ErrorKind::NotFound {
                    "yt-dlp was not found on PATH. Install yt-dlp to import videos.".to_string()
                } else {
                    format!("could not run yt-dlp: {err}")
                }
            })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = stderr
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .map(|line| line.trim().to_string())
                .unwrap_or_else(|| format!("yt-dlp exited with {}", output.status));
            return Err(detail);
        }
        let track = find_wav(&temp_dir)?
            .ok_or_else(|| "yt-dlp did not write an audio file".to_string())?;
        let name = unique_name(base, title)?;
        let songs = library::import_song(base, &name, &track, Some(url))?;
        let slug = songs
            .iter()
            .find(|song| song.name.eq_ignore_ascii_case(&name))
            .map(|song| song.id.clone())
            .ok_or_else(|| "Could not find the imported song".to_string())?;
        convert::wait_until_idle(conversion);
        convert::convert_song(base, &slug, conversion)?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&temp_dir);
    result
}

fn find_wav(dir: &Path) -> Result<Option<PathBuf>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("Could not read download folder: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("wav") {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

fn unique_name(base: &Path, title: &str) -> Result<String, String> {
    let base_title = title.trim();
    let base_title = if base_title.is_empty() { "YouTube Song" } else { base_title };
    let songs = library::scan_songs(base)?;
    let taken = |candidate: &str| {
        songs
            .iter()
            .any(|song| song.name.to_lowercase() == candidate.to_lowercase())
    };
    if !taken(base_title) {
        return Ok(base_title.to_string());
    }
    for n in 2..1000 {
        let candidate = format!("{base_title} ({n})");
        if !taken(&candidate) {
            return Ok(candidate);
        }
    }
    Err("Could not find a unique name for the imported song".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_playlist_urls_and_parses_entries() {
        assert!(is_playlist_url("https://www.youtube.com/playlist?list=PL123"));
        assert!(is_playlist_url("https://www.youtube.com/watch?list=PL123"));
        assert!(!is_playlist_url("https://www.youtube.com/watch?v=abc&list=PL123"));
        assert!(!is_playlist_url("https://youtu.be/abc"));

        let body = r#"{
            "entries": [
                {"id": "abc123", "title": "First Song", "url": "https://www.youtube.com/watch?v=abc123"},
                {"id": "def456", "title": "Second Song"},
                {"id": null, "title": "Broken"}
            ]
        }"#;
        let entries = parse_playlist_json(body).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].title, "First Song");
        assert_eq!(entries[0].url, "https://www.youtube.com/watch?v=abc123");
        assert_eq!(entries[1].url, "https://www.youtube.com/watch?v=def456");
        assert_eq!(
            parse_playlist_json(r#"{"entries":[]}"#).unwrap_err(),
            "No songs found in this playlist"
        );
        assert_eq!(parse_playlist_json("{}").unwrap_err(), "That URL is not a playlist");
    }

    #[test]
    fn auth_args_are_trimmed_and_empty_means_anonymous() {
        assert!(auth_args_from(None, None).is_empty());
        assert!(auth_args_from(Some("   ".to_string()), Some(String::new())).is_empty());
        assert_eq!(
            auth_args_from(Some(" firefox ".to_string()), None),
            vec!["--cookies-from-browser", "firefox"]
        );
        assert_eq!(
            auth_args_from(None, Some(" /tmp/cookies.txt ".to_string())),
            vec!["--cookies", "/tmp/cookies.txt"]
        );
    }

    #[test]
    fn unique_name_appends_counter_for_duplicates() {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let base = std::env::temp_dir().join(format!(
            "carmaoke_import_{}_{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        library::init(&base).unwrap();
        let source = base.join("tmp/a.wav");
        fs::write(&source, b"wav").unwrap();
        library::import_song(&base, "Same Title", &source, None).unwrap();
        assert_eq!(unique_name(&base, "Same Title").unwrap(), "Same Title (2)");
        assert_eq!(unique_name(&base, "New Title").unwrap(), "New Title");
        let _ = fs::remove_dir_all(&base);
    }
}
