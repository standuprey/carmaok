use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use engine::CarmaEngine;
use interfaces::Engine;

use crate::convert::{self, ConversionState};
use crate::library::{self, Song};
use crate::store;

struct ActiveRecording {
    slug: String,
    out_path: PathBuf,
    engine: CarmaEngine,
}

#[derive(Default)]
pub struct RecordingState {
    active: Mutex<Option<ActiveRecording>>,
}

pub fn recording_slug(state: &RecordingState) -> Option<String> {
    state
        .active
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|active| active.slug.clone()))
}

pub fn start(
    base: &Path,
    slug: &str,
    state: &RecordingState,
    conversion: &ConversionState,
) -> Result<(), String> {
    if convert::is_busy(conversion) {
        return Err("Wait for the current conversion to finish before recording".to_string());
    }
    let mut active = state
        .active
        .lock()
        .map_err(|_| "Recording state is unavailable".to_string())?;
    if active.is_some() {
        return Err("A recording is already in progress".to_string());
    }
    let songs = library::scan_songs(base)?;
    let song = songs
        .iter()
        .find(|song| song.id == slug)
        .ok_or_else(|| "Song not found".to_string())?;
    if song.status == "ready" || song.status == "converting" {
        return Err("Only failed songs can be re-recorded".to_string());
    }
    let url = song
        .youtube_url
        .clone()
        .ok_or_else(|| "Add a YouTube URL before recording".to_string())?;
    let project = library::ensure_project(base)?;
    fs::create_dir_all(base.join("tmp"))
        .map_err(|e| format!("Could not create temp folder: {e}"))?;
    let out_path = base.join("tmp").join(format!("{slug}-take.wav"));
    let _ = fs::remove_file(&out_path);
    let mut plan = CarmaEngine::plan_record(&project, Some("out"), Some(&out_path), false)
        .map_err(|err| format!("Could not plan carma recording: {err}"))?;
    Command::new("xdg-open")
        .arg(&url)
        .spawn()
        .map_err(|err| format!("Could not open YouTube in the browser: {err}"))?;
    plan.engine
        .start(&plan.out_path)
        .map_err(|err| format!("Could not start carma recording: {err}"))?;
    *active = Some(ActiveRecording {
        slug: slug.to_string(),
        out_path: plan.out_path,
        engine: plan.engine,
    });
    Ok(())
}

pub fn stop(
    base: &Path,
    state: &RecordingState,
    conversion: &ConversionState,
) -> Result<Vec<Song>, String> {
    let mut active = state
        .active
        .lock()
        .map_err(|_| "Recording state is unavailable".to_string())?
        .take()
        .ok_or_else(|| "No recording is in progress".to_string())?;
    active
        .engine
        .stop()
        .map_err(|err| format!("Could not stop carma recording: {err}"))?;
    let raw = active.out_path;
    if !raw.exists() {
        return Err("carma did not write a recording".to_string());
    }
    let trimmed = raw.with_extension("trimmed.wav");
    trim_silence(&raw, &trimmed)?;
    let destination = store::original_path(base, &active.slug)?;
    if let Err(err) = fs::rename(&trimmed, &destination) {
        let _ = fs::remove_file(&trimmed);
        return Err(format!("Could not save trimmed recording: {err}"));
    }
    let _ = fs::remove_file(&raw);
    convert::convert_song(base, &active.slug, conversion)?;
    library::scan_songs(base)
}

fn trim_silence(input: &Path, output: &Path) -> Result<(), String> {
    let _ = fs::remove_file(output);
    let output_status = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(input)
        .args([
            "-af",
            "silenceremove=start_periods=1:start_duration=0.05:start_threshold=-45dB:start_silence=0.05",
            "-c:a",
            "pcm_s24le",
        ])
        .arg(output)
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                "ffmpeg was not found on PATH".to_string()
            } else {
                format!("Could not run ffmpeg: {err}")
            }
        })?;
    if !output_status.status.success() {
        let stderr = String::from_utf8_lossy(&output_status.stderr);
        let detail = stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .map(|line| line.trim().to_string())
            .unwrap_or_else(|| "ffmpeg failed".to_string());
        return Err(format!("Could not trim leading silence: {detail}"));
    }
    if !output.exists() {
        return Err("ffmpeg did not write the trimmed recording".to_string());
    }
    Ok(())
}
