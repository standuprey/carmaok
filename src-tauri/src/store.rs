use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub fn song_dir(base: &Path, slug: &str) -> Result<PathBuf, String> {
    if slug.is_empty()
        || !slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("Invalid song id".to_string());
    }
    Ok(base.join("songs").join(slug))
}

pub fn original_path(base: &Path, slug: &str) -> Result<PathBuf, String> {
    Ok(song_dir(base, slug)?.join("original.wav"))
}

pub fn subtitles_path(base: &Path, slug: &str) -> Result<PathBuf, String> {
    Ok(song_dir(base, slug)?.join("subtitles.srt"))
}

pub fn write_subtitles(base: &Path, slug: &str, contents: &str) -> Result<(), String> {
    let dir = song_dir(base, slug)?;
    let path = subtitles_path(base, slug)?;
    let temp = dir.join("subtitles.srt.tmp");
    fs::write(&temp, contents).map_err(|e| format!("Could not write subtitles: {e}"))?;
    if let Err(err) = fs::rename(&temp, &path) {
        let _ = fs::remove_file(&temp);
        return Err(format!("Could not write subtitles: {err}"));
    }
    Ok(())
}

pub fn set_status(
    base: &Path,
    slug: &str,
    status: &str,
    error: Option<&str>,
) -> Result<(), String> {
    let dir = song_dir(base, slug)?;
    let path = dir.join("song.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("Could not read song details: {e}"))?;
    let mut value: Value =
        serde_json::from_str(&text).map_err(|e| format!("Could not parse song details: {e}"))?;
    {
        let object = value
            .as_object_mut()
            .ok_or_else(|| "Song details are invalid".to_string())?;
        object.insert("status".to_string(), Value::String(status.to_string()));
        object.remove("progress");
        match error {
            Some(message) => {
                object.insert("error".to_string(), Value::String(message.to_string()));
            }
            None => {
                object.remove("error");
            }
        }
    }
    write_song(&dir, &path, &value)
}

pub fn set_progress(base: &Path, slug: &str, percent: u8) -> Result<(), String> {
    let dir = song_dir(base, slug)?;
    let path = dir.join("song.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("Could not read song details: {e}"))?;
    let mut value: Value =
        serde_json::from_str(&text).map_err(|e| format!("Could not parse song details: {e}"))?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| "Song details are invalid".to_string())?;
    object.insert(
        "progress".to_string(),
        Value::Number(serde_json::Number::from(percent.min(100))),
    );
    write_song(&dir, &path, &value)
}

pub fn set_details(
    base: &Path,
    slug: &str,
    name: &str,
    youtube_url: Option<&str>,
) -> Result<(), String> {
    let dir = song_dir(base, slug)?;
    let path = dir.join("song.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("Could not read song details: {e}"))?;
    let mut value: Value =
        serde_json::from_str(&text).map_err(|e| format!("Could not parse song details: {e}"))?;
    {
        let object = value
            .as_object_mut()
            .ok_or_else(|| "Song details are invalid".to_string())?;
        object.insert("name".to_string(), Value::String(name.to_string()));
        match youtube_url {
            Some(url) => {
                object.insert("youtubeUrl".to_string(), Value::String(url.to_string()));
            }
            None => {
                object.remove("youtubeUrl");
            }
        }
    }
    write_song(&dir, &path, &value)
}

fn write_song(dir: &Path, path: &Path, value: &Value) -> Result<(), String> {
    let body = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let temp = dir.join("song.json.tmp");
    fs::write(&temp, body).map_err(|e| format!("Could not write song details: {e}"))?;
    if let Err(err) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(format!("Could not write song details: {err}"));
    }
    Ok(())
}

pub fn remove_song(base: &Path, slug: &str) -> Result<(), String> {
    let dir = song_dir(base, slug)?;
    if !dir.exists() {
        return Err("Song folder not found".to_string());
    }
    fs::remove_dir_all(&dir).map_err(|e| format!("Could not remove song: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_status_and_error_without_dropping_song_fields() {
        let dir = std::env::temp_dir().join(format!("carmaoke_store_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let base = dir.join("data");
        fs::create_dir_all(base.join("songs/my-song")).unwrap();
        fs::write(
            base.join("songs/my-song/song.json"),
            r#"{"name":"My Song","slug":"my-song","status":"converting"}"#,
        )
        .unwrap();

        set_progress(&base, "my-song", 42).unwrap();
        let working: Value =
            serde_json::from_str(&fs::read_to_string(base.join("songs/my-song/song.json")).unwrap())
                .unwrap();
        assert_eq!(working["progress"], 42);

        set_status(&base, "my-song", "failed", Some("Separation failed: boom")).unwrap();
        let failed: Value =
            serde_json::from_str(&fs::read_to_string(base.join("songs/my-song/song.json")).unwrap())
                .unwrap();
        assert_eq!(failed["name"], "My Song");
        assert_eq!(failed["status"], "failed");
        assert_eq!(failed["error"], "Separation failed: boom");
        assert!(failed.get("progress").is_none());

        set_status(&base, "my-song", "converting", None).unwrap();
        set_progress(&base, "my-song", 70).unwrap();
        set_status(&base, "my-song", "ready", None).unwrap();
        let ready: Value =
            serde_json::from_str(&fs::read_to_string(base.join("songs/my-song/song.json")).unwrap())
                .unwrap();
        assert_eq!(ready["status"], "ready");
        assert!(ready.get("error").is_none());
        assert!(ready.get("progress").is_none());

        remove_song(&base, "my-song").unwrap();
        assert!(!base.join("songs/my-song").exists());
        assert!(remove_song(&base, "my-song").is_err());
        assert!(set_status(&base, "../escape", "ready", None).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
