use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::store;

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
    #[serde(default, rename = "youtubeUrl", skip_serializing_if = "Option::is_none")]
    pub youtube_url: Option<String>,
}

fn migrate_legacy_data_dir(base: &Path) -> PathBuf {
    let new_dir = base.join("carmaoke");
    let old_dir = base.join("carmaok");
    if !new_dir.exists() && old_dir.exists() {
        let _ = fs::rename(&old_dir, &new_dir);
    }
    new_dir
}

pub fn data_dir() -> Result<PathBuf, String> {
    if let Ok(root) = env::var("XDG_DATA_HOME") {
        if !root.trim().is_empty() {
            return Ok(migrate_legacy_data_dir(Path::new(&root)));
        }
    }
    let home = env::var("HOME").map_err(|_| "HOME is not set".to_string())?;
    Ok(migrate_legacy_data_dir(&PathBuf::from(home).join(".local/share")))
}

#[cfg(test)]
pub fn recording_path(base: &Path) -> PathBuf {
    base.join("tmp").join("recording.wav")
}

pub fn clean_title(raw: &str) -> String {
    let mut out = String::new();
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    for ch in raw.chars() {
        match ch {
            '(' => paren_depth += 1,
            ')' => {
                if paren_depth > 0 {
                    paren_depth -= 1;
                }
            }
            '[' => bracket_depth += 1,
            ']' => {
                if bracket_depth > 0 {
                    bracket_depth -= 1;
                }
            }
            _ if paren_depth == 0 && bracket_depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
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

fn wav_duration(path: &Path) -> Option<f64> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = fs::File::open(path).ok()?;
    let mut header = [0u8; 12];
    file.read_exact(&mut header).ok()?;
    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return None;
    }
    let mut byte_rate: Option<f64> = None;
    let mut data_size: Option<u64> = None;
    loop {
        let mut chunk = [0u8; 8];
        if file.read_exact(&mut chunk).is_err() {
            break;
        }
        let id = &chunk[0..4];
        let size = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
        let pos = file.stream_position().ok()?;
        if id == b"fmt " {
            let mut fmt = [0u8; 16];
            file.read_exact(&mut fmt).ok()?;
            let rate = u32::from_le_bytes([fmt[8], fmt[9], fmt[10], fmt[11]]) as f64;
            if rate > 0.0 {
                byte_rate = Some(rate);
            }
        } else if id == b"data" {
            data_size = Some(size);
        }
        if byte_rate.is_some() && data_size.is_some() {
            break;
        }
        let padded = (size + 1) & !1;
        let next = pos.checked_add(padded)?;
        file.seek(SeekFrom::Start(next)).ok()?;
    }
    match (byte_rate, data_size) {
        (Some(rate), Some(size)) => Some(size as f64 / rate),
        _ => None,
    }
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
        let Some(raw_name) = value.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let name = clean_title(raw_name);
        if name.is_empty() {
            continue;
        }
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
        let mut duration = value.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
        if duration <= 0.0 {
            if let Some(calculated) = wav_duration(&entry.path().join("original.wav")) {
                duration = calculated;
            }
        }
        let error = value.get("error").and_then(|v| v.as_str()).map(|s| s.to_string());
        let progress = value
            .get("progress")
            .and_then(|v| v.as_u64())
            .map(|v| v.min(100) as u8);
        let youtube_url = value
            .get("youtubeUrl")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        songs.push(Song {
            id: slug,
            name,
            status,
            duration,
            error,
            progress,
            youtube_url,
        });
    }
    let failed = |status: &str| {
        status == "failed" || status == "recorded" || status == "bad_transcription"
    };
    songs.sort_by(|a, b| {
        failed(&a.status)
            .cmp(&failed(&b.status))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(songs)
}

#[cfg(test)]
pub fn convert(base: &Path, raw_name: &str) -> Result<Vec<Song>, String> {
    convert_with_youtube(base, raw_name, None)
}

#[cfg(test)]
pub fn convert_with_youtube(
    base: &Path,
    raw_name: &str,
    raw_youtube_url: Option<&str>,
) -> Result<Vec<Song>, String> {
    let cleaned = clean_title(raw_name);
    let name = cleaned.trim();
    if name.is_empty() {
        return Err("Song name is required".to_string());
    }
    let youtube_url = normalize_youtube_url(raw_youtube_url.unwrap_or(""))?;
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
    let mut doc = json!({
        "name": name,
        "slug": slug,
        "status": "recorded"
    });
    if let Some(url) = youtube_url {
        doc["youtubeUrl"] = Value::String(url);
    }
    let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    fs::write(song_dir.join("song.json"), text)
        .map_err(|e| format!("Could not write song details: {e}"))?;
    scan_songs(base)
}

pub fn import_song(
    base: &Path,
    raw_name: &str,
    source: &Path,
    raw_youtube_url: Option<&str>,
) -> Result<Vec<Song>, String> {
    let cleaned = clean_title(raw_name);
    let name = cleaned.trim();
    if name.is_empty() {
        return Err("Song name is required".to_string());
    }
    let youtube_url = normalize_youtube_url(raw_youtube_url.unwrap_or(""))?;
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
    if !source.exists() {
        return Err("The imported audio file is missing".to_string());
    }
    fs::create_dir_all(&song_dir).map_err(|e| format!("Could not create song folder: {e}"))?;
    let destination = song_dir.join("original.wav");
    if fs::rename(source, &destination).is_err() {
        fs::copy(source, &destination).map_err(|e| format!("Could not save imported audio: {e}"))?;
        let _ = fs::remove_file(source);
    }
    let mut doc = json!({
        "name": name,
        "slug": slug,
        "status": "recorded"
    });
    if let Some(url) = youtube_url {
        doc["youtubeUrl"] = Value::String(url);
    }
    let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    fs::write(song_dir.join("song.json"), text)
        .map_err(|e| format!("Could not write song details: {e}"))?;
    scan_songs(base)
}

pub(crate) fn normalize_youtube_url(raw: &str) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or_else(|| "Enter a valid YouTube URL".to_string())?;
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if host == "youtu.be" || host == "youtube.com" || host.ends_with(".youtube.com") {
        Ok(Some(trimmed.to_string()))
    } else {
        Err("Enter a valid YouTube URL".to_string())
    }
}

pub fn update_song(
    base: &Path,
    slug: &str,
    raw_name: &str,
    raw_youtube_url: Option<&str>,
) -> Result<Vec<Song>, String> {
    let cleaned = clean_title(raw_name);
    let name = cleaned.trim();
    if name.is_empty() {
        return Err("Song name is required".to_string());
    }
    let youtube_url = normalize_youtube_url(raw_youtube_url.unwrap_or(""))?;
    let songs = scan_songs(base)?;
    let lowered = name.to_lowercase();
    if songs
        .iter()
        .any(|song| song.id != slug && song.name.to_lowercase() == lowered)
    {
        return Err("A song with this name already exists".to_string());
    }
    if !songs.iter().any(|song| song.id == slug) {
        return Err("Song not found".to_string());
    }
    store::set_details(base, slug, name, youtube_url.as_deref())?;
    scan_songs(base)
}

#[cfg(test)]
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
        let dir = env::temp_dir().join(format!("carmaoke_{label}_{}", simple_id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cleans_parenthesized_and_bracketed_parts_from_titles() {
        assert_eq!(clean_title("Song (Official Music Video)"), "Song");
        assert_eq!(clean_title("  Song (Live) [HD]  "), "Song");
        assert_eq!(clean_title("Rockin' Around The Christmas Tree (Official Music Video)"), "Rockin' Around The Christmas Tree");
        assert_eq!(clean_title("No Parens Here"), "No Parens Here");
        assert_eq!(clean_title("(Only Parens)"), "");
    }

    #[test]
    fn reads_duration_from_wav_when_song_json_has_none() {
        let base = temp_base("duration");
        init(&base).unwrap();
        let dir = base.join("songs/one-second");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("song.json"),
            r#"{"name":"One Second","slug":"one-second","status":"ready"}"#,
        )
        .unwrap();
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&38u32.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&48000u32.to_le_bytes());
        wav.extend_from_slice(&192000u32.to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&192000u32.to_le_bytes());
        fs::write(dir.join("original.wav"), wav).unwrap();
        let songs = scan_songs(&base).unwrap();
        assert_eq!(songs[0].duration, 1.0);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn init_creates_library_folders_without_carma_project() {
        let base = temp_base("project");
        init(&base).unwrap();
        assert!(base.join("songs").is_dir());
        assert!(base.join("tmp").is_dir());
        assert!(!base.join("carma").exists());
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
    fn sorts_ready_before_failed_and_recorded_songs() {
        let base = temp_base("sort_failed");
        init(&base).unwrap();
        for (dir, name, status) in [
            ("ready", "Ready", "ready"),
            ("recorded", "Zeta", "recorded"),
            ("failed", "Alpha", "failed"),
        ] {
            let song_dir = base.join("songs").join(dir);
            fs::create_dir_all(&song_dir).unwrap();
            fs::write(
                song_dir.join("song.json"),
                format!(r#"{{"name":"{name}","slug":"{dir}","status":"{status}"}}"#),
            )
            .unwrap();
        }
        let songs = scan_songs(&base).unwrap();
        let ids: Vec<&str> = songs.iter().map(|song| song.id.as_str()).collect();
        assert_eq!(ids, vec!["ready", "failed", "recorded"]);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn imports_audio_file_as_song_with_youtube_url() {
        let base = temp_base("import_song");
        init(&base).unwrap();
        let source = base.join("downloaded.wav");
        fs::write(&source, b"wav-data").unwrap();
        let songs = import_song(&base, "Imported", &source, Some("https://youtu.be/xyz987")).unwrap();
        assert_eq!(songs[0].id, "imported");
        assert_eq!(songs[0].youtube_url.as_deref(), Some("https://youtu.be/xyz987"));
        assert!(!source.exists());
        assert_eq!(fs::read(base.join("songs/imported/original.wav")).unwrap(), b"wav-data");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn convert_can_attach_a_youtube_url() {
        let base = temp_base("convert_youtube");
        init(&base).unwrap();
        fs::write(recording_path(&base), b"wav-data").unwrap();
        let songs = convert_with_youtube(&base, "My Song", Some("https://youtu.be/abc123")).unwrap();
        assert_eq!(songs[0].youtube_url.as_deref(), Some("https://youtu.be/abc123"));
        assert_eq!(scan_songs(&base).unwrap(), songs);

        fs::write(recording_path(&base), b"wav-data").unwrap();
        assert_eq!(
            convert_with_youtube(&base, "Bad Link", Some("https://example.com/x")).unwrap_err(),
            "Enter a valid YouTube URL"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn updates_name_and_youtube_url_keeping_id_and_status() {
        let base = temp_base("edit");
        init(&base).unwrap();
        fs::write(recording_path(&base), b"wav-data").unwrap();
        convert(&base, "My Song").unwrap();
        fs::write(recording_path(&base), b"other").unwrap();
        convert(&base, "Other Song").unwrap();

        let songs = update_song(&base, "my-song", "  Renamed  ", Some("https://youtu.be/abc123")).unwrap();
        let edited = songs.iter().find(|song| song.id == "my-song").unwrap();
        assert_eq!(edited.name, "Renamed");
        assert_eq!(edited.youtube_url.as_deref(), Some("https://youtu.be/abc123"));
        assert_eq!(edited.status, "recorded");
        assert_eq!(scan_songs(&base).unwrap(), songs);

        assert_eq!(update_song(&base, "my-song", "  ", None).unwrap_err(), "Song name is required");
        assert_eq!(
            update_song(&base, "my-song", "other song", None).unwrap_err(),
            "A song with this name already exists"
        );
        assert_eq!(
            update_song(&base, "my-song", "Renamed", Some("https://example.com/watch?v=1")).unwrap_err(),
            "Enter a valid YouTube URL"
        );
        let cleared = update_song(&base, "my-song", "Renamed", None).unwrap();
        assert_eq!(cleared.iter().find(|song| song.id == "my-song").unwrap().youtube_url, None);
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
