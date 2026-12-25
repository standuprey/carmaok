use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Song {
    pub id: String,
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub duration: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<u8>,
}

pub fn data_dir() -> Result<PathBuf, String> {
    if let Ok(root) = env::var("XDG_DATA_HOME") {
        if !root.trim().is_empty() {
            return Ok(PathBuf::from(root).join("carmaok"));
        }
    }
    let home = env::var("HOME").map_err(|_| "HOME is not set".to_string())?;
    Ok(PathBuf::from(home).join(".local/share/carmaok"))
}

pub fn recording_path(base: &Path) -> PathBuf {
    base.join("tmp").join("recording.wav")
}

pub fn slugify(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn simple_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}{:x}", nanos, std::process::id())
}

pub fn ensure_project(base: &Path) -> Result<PathBuf, String> {
    let dir = base.join("carma");
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create project folder: {e}"))?;
    let path = dir.join("project.json");
    if path.exists() {
        return Ok(path);
    }
    let doc = json!({
        "format": "carma.project",
        "version": { "major": 1, "minor": 0 },
        "sample_rate": 48000,
        "ticks_per_second": 282_240_000u64,
        "subdivisions_per_quarter_note": 960,
        "folder": dir.display().to_string(),
        "ports": {
            "inputs": [ { "alias": "in" } ],
            "outputs": [ { "alias": "out" } ]
        },
        "sources": [],
        "tracks": [],
        "buses": [{
            "id": simple_id(),
            "name": "Master",
            "channel": { "output": { "port": "out" } }
        }],
        "playback": { "start": { "audio": 0 }, "loops": [] },
        "history": { "limit": 100 },
        "metronome": {
            "enabled": false,
            "count_off_bars": 1,
            "first_beat": { "frequency_hz": 880, "gain": 0.8 },
            "other_beats": { "frequency_hz": 440, "gain": 0.6 },
            "output": { "port": "out" }
        },
        "tempo": [ { "at": { "beats": 0 }, "bpm": 120.0 } ],
        "meter": [ { "at": { "beats": 0 }, "numerator": 4, "denominator": 4 } ]
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("Could not write project file: {e}"))?;
    Ok(path)
}

pub fn init(base: &Path) -> Result<Vec<Song>, String> {
    fs::create_dir_all(base.join("songs")).map_err(|e| format!("Could not create songs folder: {e}"))?;
    fs::create_dir_all(base.join("tmp")).map_err(|e| format!("Could not create temp folder: {e}"))?;
    ensure_project(base)?;
    Ok(scan_songs(base)?)
}

pub fn scan_songs(base: &Path) -> Result<Vec<Song>, String> {
    let root = base.join("songs");
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut songs = Vec::new();
    let entries = fs::read_dir(&root).map_err(|e| format!("Could not read songs folder: {e}"))?;
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let Ok(text) = fs::read_to_string(entry.path().join("song.json")) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let Some(name) = value.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let slug = value
            .get("slug")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| entry.file_name().to_string_lossy().to_string());
        let status = value
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("recorded")
            .to_string();
        let duration = value.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let error = value.get("error").and_then(|v| v.as_str()).map(|s| s.to_string());
        let progress = value
            .get("progress")
            .and_then(|v| v.as_u64())
            .map(|v| v.min(100) as u8);
        songs.push(Song {
            id: slug,
            name: name.to_string(),
            status,
            duration,
            error,
            progress,
        });
    }
    songs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(songs)
}

pub fn convert(base: &Path, raw_name: &str) -> Result<Vec<Song>, String> {
    let name = raw_name.trim();
    if name.is_empty() {
        return Err("Song name is required".to_string());
    }
    let songs = scan_songs(base)?;
    let lowered = name.to_lowercase();
    if songs.iter().any(|song| song.name.to_lowercase() == lowered) {
        return Err("A song with this name already exists".to_string());
    }
    let mut slug = slugify(name);
    if slug.is_empty() {
        slug = format!("song-{}", simple_id());
    }
    let song_dir = base.join("songs").join(&slug);
    if song_dir.exists() {
        return Err("A song with this name already exists".to_string());
    }
    let temp = recording_path(base);
    if !temp.exists() {
        return Err("The recording file is missing".to_string());
    }
    fs::create_dir_all(&song_dir).map_err(|e| format!("Could not create song folder: {e}"))?;
    let destination = song_dir.join("original.wav");
    if fs::rename(&temp, &destination).is_err() {
        fs::copy(&temp, &destination).map_err(|e| format!("Could not save recording: {e}"))?;
        let _ = fs::remove_file(&temp);
    }
    let doc = json!({
        "name": name,
        "slug": slug,
        "status": "recorded"
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    fs::write(song_dir.join("song.json"), text)
        .map_err(|e| format!("Could not write song details: {e}"))?;
    scan_songs(base)
}

pub fn discard(base: &Path) -> Result<(), String> {
    let temp = recording_path(base);
    if temp.exists() {
        fs::remove_file(&temp).map_err(|e| format!("Could not remove recording: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base(label: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("carmaok_{label}_{}", simple_id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn creates_project_with_metronome_disabled() {
        let base = temp_base("project");
        init(&base).unwrap();
        let doc: Value =
            serde_json::from_str(&fs::read_to_string(base.join("carma/project.json")).unwrap()).unwrap();
        assert_eq!(doc["metronome"]["enabled"], false);
        assert!(base.join("songs").is_dir());
        assert!(base.join("tmp").is_dir());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn converts_recording_and_survives_rescan() {
        let base = temp_base("convert");
        init(&base).unwrap();
        fs::write(recording_path(&base), b"wav-data").unwrap();
        let songs = convert(&base, "  My Song  ").unwrap();
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].name, "My Song");
        assert_eq!(songs[0].status, "recorded");
        assert_eq!(songs[0].id, "my-song");
        assert_eq!(fs::read(base.join("songs/my-song/original.wav")).unwrap(), b"wav-data");
        assert!(!recording_path(&base).exists());
        assert_eq!(scan_songs(&base).unwrap(), songs);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn rejects_empty_and_duplicate_names_without_touching_dialog_state() {
        let base = temp_base("validate");
        init(&base).unwrap();
        fs::write(recording_path(&base), b"wav-data").unwrap();
        assert_eq!(convert(&base, "   ").unwrap_err(), "Song name is required");
        convert(&base, "My Song").unwrap();
        fs::write(recording_path(&base), b"second").unwrap();
        assert_eq!(
            convert(&base, "my song").unwrap_err(),
            "A song with this name already exists"
        );
        assert!(recording_path(&base).exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn discard_removes_temp_recording_and_leaves_library_unchanged() {
        let base = temp_base("discard");
        init(&base).unwrap();
        fs::write(recording_path(&base), b"wav-data").unwrap();
        discard(&base).unwrap();
        assert!(!recording_path(&base).exists());
        assert!(!base.join("songs/my-song").exists());
        let _ = fs::remove_dir_all(base);
    }
}
