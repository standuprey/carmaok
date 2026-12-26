use std::io::{BufRead, BufReader, ErrorKind, Read};

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use crate::library::{self, Song};
use crate::store;
use crate::transcribe::{self, TranscribeRunner};

const INTERRUPTED_ERROR: &str =
    "Conversion interrupted: the app closed before conversion finished";

#[derive(Clone)]
pub struct SeparationRunner {
    pub poetry: PathBuf,
    pub separation_dir: PathBuf,
}

impl SeparationRunner {
    pub fn from_env() -> Self {
        let separation_dir = std::env::var("CARMAOKE_SEPARATION_DIR")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../separation"));
        Self {
            poetry: PathBuf::from("poetry"),
            separation_dir,
        }
    }
}

#[derive(Clone)]
pub struct ConversionRunner {
    pub separation: SeparationRunner,
    pub transcription: TranscribeRunner,
}

impl ConversionRunner {
    pub fn from_env() -> Self {
        Self {
            separation: SeparationRunner::from_env(),
            transcription: TranscribeRunner::from_env(),
        }
    }
}

#[derive(Clone, Default)]
pub struct ConversionState {
    running: Arc<Mutex<bool>>,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct RetryProgress {
    pub active: bool,
    pub total: usize,
    pub completed: usize,
    pub current: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Default)]
pub struct RetryState {
    status: Arc<Mutex<RetryProgress>>,
}

pub fn retry_progress(state: &RetryState) -> RetryProgress {
    state.status.lock().map(|guard| guard.clone()).unwrap_or_default()
}

fn update_retry_status(state: &RetryState, update: impl FnOnce(&mut RetryProgress)) {
    if let Ok(mut guard) = state.status.lock() {
        update(&mut guard);
    }
}

pub fn is_busy(state: &ConversionState) -> bool {
    state.running.lock().map(|guard| *guard).unwrap_or(false)
}

pub fn wait_until_idle(state: &ConversionState) {
    while is_busy(state) {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

pub fn convert_song(
    base: &Path,
    slug: &str,
    state: &ConversionState,
) -> Result<Vec<Song>, String> {
    convert_song_with(base, slug, state, &ConversionRunner::from_env())
}

pub fn convert_song_with(
    base: &Path,
    slug: &str,
    state: &ConversionState,
    runner: &ConversionRunner,
) -> Result<Vec<Song>, String> {
    let mut guard = lock_idle(state)?;
    let songs = library::scan_songs(base)?;
    let song = songs
        .iter()
        .find(|song| song.id == slug)
        .ok_or_else(|| "Song not found".to_string())?;
    if song.status == "converting" {
        return Err("A conversion is already in progress".to_string());
    }
    if !store::original_path(base, slug)?.exists() {
        return Err("The original recording is missing".to_string());
    }
    store::set_status(base, slug, "converting", None)?;
    *guard = true;
    drop(guard);
    spawn_conversion(base, slug, state, runner.clone());
    library::scan_songs(base)
}

pub fn recover_interrupted(base: &Path) -> Result<(), String> {
    for song in library::scan_songs(base)? {
        if song.status == "converting" {
            store::set_status(base, &song.id, "failed", Some(INTERRUPTED_ERROR))?;
        }
    }
    Ok(())
}

fn lock_idle(state: &ConversionState) -> Result<std::sync::MutexGuard<'_, bool>, String> {
    let guard = state
        .running
        .lock()
        .map_err(|_| "Conversion state is unavailable".to_string())?;
    if *guard {
        return Err("A conversion is already in progress".to_string());
    }
    Ok(guard)
}

fn spawn_conversion(base: &Path, slug: &str, state: &ConversionState, runner: ConversionRunner) {
    let slot = state.running.clone();
    let worker_slot = slot.clone();
    let base_buf = base.to_path_buf();
    let slug_buf = slug.to_string();
    let spawned = std::thread::Builder::new()
        .name("separation".to_string())
        .spawn(move || {
            let result = run_conversion(&runner, &base_buf, &slug_buf);
            let update = match result {
                Ok(None) => store::set_status(&base_buf, &slug_buf, "ready", None),
                Ok(Some(detail)) => {
                    store::set_status(&base_buf, &slug_buf, "bad_transcription", Some(&detail))
                }
                Err(detail) => store::set_status(&base_buf, &slug_buf, "failed", Some(&detail)),
            };
            let _ = update;
            if let Ok(mut running) = worker_slot.lock() {
                *running = false;
            }
        });
    if let Err(err) = spawned {
        if let Ok(mut running) = slot.lock() {
            *running = false;
        }
        let _ = store::set_status(
            base,
            slug,
            "failed",
            Some(&format!("Conversion failed: could not start worker: {err}")),
        );
    }
}

fn run_conversion(
    runner: &ConversionRunner,
    base: &Path,
    slug: &str,
) -> Result<Option<String>, String> {
    let song_dir = store::song_dir(base, slug)?;
    let stems_exist =
        song_dir.join("vocals.wav").exists() && song_dir.join("instrumental.wav").exists();
    if !stems_exist {
        separate(&runner.separation, base, slug)
            .map_err(|detail| format!("Separation failed: {detail}"))?;
    }
    for name in ["vocals.wav", "instrumental.wav"] {
        if !song_dir.join(name).exists() {
            return Err(format!(
                "Separation failed: separation helper did not write {name}"
            ));
        }
    }
    store::set_status(base, slug, "converting", None)?;
    let bad = transcribe::transcribe_song(&runner.transcription, base, slug)?;
    for name in ["vocals.wav", "instrumental.wav", "subtitles.srt"] {
        if !song_dir.join(name).exists() {
            return Err(format!("Conversion failed: missing {name} after conversion"));
        }
    }
    Ok(bad)
}

pub fn install_separation(runner: &SeparationRunner) -> Result<(), String> {
    let status = Command::new(&runner.poetry)
        .args(["install", "--no-interaction"])
        .current_dir(&runner.separation_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|err| {
            if err.kind() == ErrorKind::NotFound {
                "Poetry was not found on PATH. Install Poetry to set up the separation environment."
                    .to_string()
            } else {
                format!("could not run poetry install: {err}")
            }
        })?;
    if status.success() {
        return Ok(());
    }
    Err(match status.code() {
        Some(code) => format!("poetry install failed with code {code}"),
        None => "poetry install was interrupted".to_string(),
    })
}

fn parse_progress_line(line: &str) -> Option<u8> {
    let value = line.strip_prefix("PROGRESS ")?.trim().parse::<u8>().ok()?;
    Some(value.min(100))
}

fn separate(runner: &SeparationRunner, base: &Path, slug: &str) -> Result<(), String> {
    let original = store::original_path(base, slug)?;
    let song_dir = base.join("songs").join(slug);
    let mut child = Command::new(&runner.poetry)
        .arg("run")
        .arg("python")
        .arg("-m")
        .arg("carmaoke_separation")
        .arg(&original)
        .arg(&song_dir)
        .current_dir(&runner.separation_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| {
            if err.kind() == ErrorKind::NotFound {
                "Poetry was not found on PATH or the separation helper folder is missing."
                    .to_string()
            } else {
                format!("could not run the separation helper: {err}")
            }
        })?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "could not read separation helper output".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "could not read separation helper errors".to_string())?;
    let stderr_handle = std::thread::spawn(move || {
        let mut text = String::new();
        let mut reader = BufReader::new(stderr);
        let _ = reader.read_to_string(&mut text);
        text
    });
    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        if let Some(percent) = parse_progress_line(&line) {
            let _ = store::set_progress(base, slug, percent);
        }
    }
    let status = child
        .wait()
        .map_err(|err| format!("could not wait for the separation helper: {err}"))?;
    let stderr = stderr_handle.join().unwrap_or_default();
    if !status.success() {
        let last_line = stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .map(|line| line.trim().to_string());
        return Err(match last_line {
            Some(line) => line,
            None => match status.code() {
                Some(code) => format!("separation helper exited with code {code}"),
                None => "separation helper was interrupted".to_string(),
            },
        });
    }
    for name in ["vocals.wav", "instrumental.wav"] {
        if !song_dir.join(name).exists() {
            return Err(format!("separation helper did not write {name}"));
        }
    }
    Ok(())
}

#[cfg(test)]
pub fn convert_recording_with(
    base: &Path,
    name: &str,
    youtube_url: Option<&str>,
    state: &ConversionState,
    runner: &ConversionRunner,
) -> Result<Vec<Song>, String> {
    let mut guard = lock_idle(state)?;
    let songs = library::convert_with_youtube(base, name, youtube_url)?;
    let trimmed = name.trim();
    let slug = songs
        .iter()
        .find(|song| song.name.eq_ignore_ascii_case(trimmed))
        .map(|song| song.id.clone())
        .ok_or_else(|| "Could not find the saved song".to_string())?;
    store::set_status(base, &slug, "converting", None)?;
    *guard = true;
    drop(guard);
    spawn_conversion(base, &slug, state, runner.clone());
    library::scan_songs(base)
}

pub fn retry_conversion(
    base: &Path,
    slug: &str,
    state: &ConversionState,
) -> Result<Vec<Song>, String> {
    retry_conversion_with(base, slug, state, &ConversionRunner::from_env())
}

pub fn retry_conversion_with(
    base: &Path,
    slug: &str,
    state: &ConversionState,
    runner: &ConversionRunner,
) -> Result<Vec<Song>, String> {
    let mut guard = lock_idle(state)?;
    let songs = library::scan_songs(base)?;
    let song = songs
        .into_iter()
        .find(|song| song.id == slug)
        .ok_or_else(|| "Song not found".to_string())?;
    if song.status != "failed" && song.status != "recorded" && song.status != "bad_transcription" {
        return Err("Only failed songs can be retried".to_string());
    }
    if !store::original_path(base, slug)?.exists() {
        return Err("The original recording is missing".to_string());
    }
    store::set_status(base, slug, "converting", None)?;
    *guard = true;
    drop(guard);
    spawn_conversion(base, slug, state, runner.clone());
    library::scan_songs(base)
}

pub fn retry_all_failed(
    base: &Path,
    state: &ConversionState,
    retry_state: &RetryState,
) -> Result<Vec<Song>, String> {
    let mut guard = lock_idle(state)?;
    let songs = library::scan_songs(base)?;
    let entries: Vec<(String, String)> = songs
        .iter()
        .filter(|song| {
            song.status == "failed"
                || song.status == "recorded"
                || song.status == "bad_transcription"
        })
        .map(|song| (song.id.clone(), song.name.clone()))
        .collect();
    if entries.is_empty() {
        return Ok(songs);
    }
    let first_slug = entries[0].0.clone();
    store::set_status(base, &first_slug, "converting", None)?;
    *guard = true;
    drop(guard);
    update_retry_status(retry_state, |status| {
        *status = RetryProgress {
            active: true,
            total: entries.len(),
            completed: 0,
            current: Some(entries[0].1.clone()),
            error: None,
        };
    });
    let worker_state = state.clone();
    let retry_worker = retry_state.clone();
    let base_buf = base.to_path_buf();
    let worker_entries = entries.clone();
    let spawned = std::thread::Builder::new()
        .name("retry-failed".to_string())
        .spawn(move || {
            let runner = ConversionRunner::from_env();
            for (index, (slug, name)) in worker_entries.iter().enumerate() {
                update_retry_status(&retry_worker, |status| {
                    status.current = Some(name.clone());
                    status.completed = index;
                });
                if index > 0 {
                    if store::set_status(&base_buf, slug, "converting", None).is_err() {
                        continue;
                    }
                    if let Ok(mut running) = worker_state.running.lock() {
                        *running = true;
                    }
                }
                spawn_conversion(&base_buf, slug, &worker_state, runner.clone());
                wait_until_idle(&worker_state);
                update_retry_status(&retry_worker, |status| {
                    status.completed = index + 1;
                });
            }
            update_retry_status(&retry_worker, |status| {
                status.active = false;
                status.current = None;
            });
        });
    if let Err(err) = spawned {
        if let Ok(mut running) = state.running.lock() {
            *running = false;
        }
        let _ = store::set_status(
            base,
            &first_slug,
            "failed",
            Some(&format!("Retry failed to start: {err}")),
        );
        update_retry_status(retry_state, |status| {
            status.active = false;
            status.current = None;
            status.error = Some(format!("Could not start retrying failed songs: {err}"));
        });
        return Err(format!("Could not start retrying failed songs: {err}"));
    }
    library::scan_songs(base)
}

pub fn remove_song(
    base: &Path,
    slug: &str,
    _state: &ConversionState,
) -> Result<Vec<Song>, String> {
    let songs = library::scan_songs(base)?;
    let song = songs
        .iter()
        .find(|song| song.id == slug)
        .ok_or_else(|| "Song not found".to_string())?;
    if song.status == "converting" {
        return Err("Cannot remove a song while it is converting".to_string());
    }
    store::remove_song(base, slug)?;
    library::scan_songs(base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;
    use crate::store;
    use crate::transcribe::{SpeechToText, TranscribeRunner, DEFAULT_STT_MODEL, MAX_UPLOAD_BYTES};
    use serde_json::{json, Value};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn temp_base(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "carmaoke_convert_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_script(path: &Path, body: &str) {
        let temp = path.with_extension("tmp");
        fs::write(&temp, body).unwrap();
        let mut perms = fs::metadata(&temp).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&temp, perms).unwrap();
        fs::rename(&temp, path).unwrap();
    }

    fn fake_separation(dir: &Path) -> SeparationRunner {
        let script = dir.join("poetry");
        write_script(
            &script,
            r#"#!/bin/sh
dir=$(dirname "$0")
printf 'run\n' >> "$dir/separations"
if [ -f "$dir/fail" ]; then
  printf 'htdemucs_ft model not available' >&2
  exit 1
fi
if [ -f "$dir/progress" ]; then
  printf 'PROGRESS 40\n'
fi
if [ -f "$dir/hold" ]; then
  while [ -f "$dir/hold" ]; do sleep 0.02; done
fi
if [ -f "$dir/missing" ]; then
  exit 0
fi
printf 'vocals' > "$6/vocals.wav"
printf 'instrumental' > "$6/instrumental.wav"
exit 0
"#,
        );
        SeparationRunner {
            poetry: script,
            separation_dir: dir.to_path_buf(),
        }
    }

    #[test]
    fn install_runs_poetry_install_in_separation_dir() {
        let dir = temp_base("install_ok");
        let script = dir.join("poetry");
        write_script(
            &script,
            r#"#!/bin/sh
printf '%s|%s\n' "$*" "$PWD" > "$(dirname "$0")/install_call"
exit 0
"#,
        );
        let runner = SeparationRunner {
            poetry: script,
            separation_dir: dir.clone(),
        };
        install_separation(&runner).unwrap();
        let call = fs::read_to_string(dir.join("install_call")).unwrap();
        let expected_dir = fs::canonicalize(&dir).unwrap();
        assert_eq!(
            call.trim(),
            format!("install --no-interaction|{}", expected_dir.display())
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_reports_poetry_failure() {
        let dir = temp_base("install_fail");
        let runner = SeparationRunner {
            poetry: PathBuf::from("/nonexistent/poetry"),
            separation_dir: dir.clone(),
        };
        let err = install_separation(&runner).unwrap_err();
        assert!(err.contains("Poetry was not found on PATH"), "{err}");
        let _ = fs::remove_dir_all(&dir);
    }

    fn fake_ffmpeg(dir: &Path) -> PathBuf {
        let script = dir.join("ffmpeg");
        write_script(
            &script,
            r#"#!/bin/sh
dir=$(dirname "$0")
if [ -f "$dir/hold_ffmpeg" ]; then
  while [ -f "$dir/hold_ffmpeg" ]; do sleep 0.02; done
fi
for last; do :; done
printf 'mp3' > "$last"
exit 0
"#,
        );
        script
    }

    fn segments_response() -> Value {
        json!({
            "text": "Hello",
            "segments": [
                { "start": 1.2, "end": 3.4, "text": "Hello" }
            ]
        })
    }

    #[derive(Clone)]
    struct SttControl {
        response: Arc<Mutex<Result<Value, String>>>,
        calls: Arc<Mutex<usize>>,
    }

    impl SttControl {
        fn new(response: Result<Value, String>) -> Self {
            Self {
                response: Arc::new(Mutex::new(response)),
                calls: Arc::new(Mutex::new(0)),
            }
        }

        fn set_response(&self, response: Result<Value, String>) {
            *self.response.lock().unwrap() = response;
        }

        fn calls(&self) -> usize {
            *self.calls.lock().unwrap()
        }
    }

    struct FakeStt(SttControl);

    impl SpeechToText for FakeStt {
        fn transcribe(
            &self,
            _audio: &Path,
            _model: &str,
            _api_key: &str,
            _prompt: Option<&str>,
        ) -> Result<Value, String> {
            *self.0.calls.lock().unwrap() += 1;
            self.0.response.lock().unwrap().clone()
        }
    }

    fn test_runner(dir: &Path) -> (ConversionRunner, SttControl) {
        let control = SttControl::new(Ok(segments_response()));
        let runner = ConversionRunner {
            separation: fake_separation(dir),
            transcription: TranscribeRunner {
                ffmpeg: fake_ffmpeg(dir),
                api_key: Some("test-key".to_string()),
                model: DEFAULT_STT_MODEL.to_string(),
                client: Arc::new(FakeStt(control.clone())),
                max_upload_bytes: MAX_UPLOAD_BYTES,
            },
        };
        (runner, control)
    }

    fn separation_runs(dir: &Path) -> usize {
        fs::read_to_string(dir.join("separations"))
            .map(|text| text.lines().count())
            .unwrap_or(0)
    }

    fn wait_for_status(base: &Path, slug: &str, expected: &str) -> Song {
        for _ in 0..200 {
            let songs = library::scan_songs(base).unwrap();
            if let Some(song) = songs.into_iter().find(|song| song.id == slug) {
                if song.status == expected {
                    return song;
                }
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!(
            "timed out waiting for {slug} to become {expected}: {:?}",
            library::scan_songs(base).unwrap()
        );
    }

    fn wait_for_progress(base: &Path, slug: &str, expected: u8) -> Song {
        for _ in 0..200 {
            let songs = library::scan_songs(base).unwrap();
            if let Some(song) = songs
                .into_iter()
                .find(|song| song.id == slug && song.progress == Some(expected))
            {
                return song;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!(
            "timed out waiting for {slug} progress {expected}: {:?}",
            library::scan_songs(base).unwrap()
        );
    }

    #[test]
    fn converts_recording_into_ready_with_stems_and_subtitles() {
        let dir = temp_base("ready");
        let base = dir.join("data");
        library::init(&base).unwrap();
        fs::write(library::recording_path(&base), b"RIFF....WAVE").unwrap();
        let (runner, stt) = test_runner(&dir);
        fs::write(dir.join("hold"), b"1").unwrap();
        fs::write(dir.join("progress"), b"1").unwrap();
        let state = ConversionState::default();

        assert_eq!(
            convert_recording_with(&base, "  ", None, &state, &runner).unwrap_err(),
            "Song name is required"
        );
        let songs = convert_recording_with(&base, "My Song", None, &state, &runner).unwrap();
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].status, "converting");
        let working = wait_for_progress(&base, "my-song", 40);
        assert_eq!(working.status, "converting");
        assert!(convert_recording_with(&base, "Other Song", None, &state, &runner)
            .unwrap_err()
            .contains("already in progress"));
        assert!(retry_conversion_with(&base, "my-song", &state, &runner).is_err());

        fs::remove_file(dir.join("hold")).unwrap();
        wait_for_status(&base, "my-song", "ready");
        let songs = library::scan_songs(&base).unwrap();
        assert_eq!(songs[0].status, "ready");
        assert_eq!(songs[0].error, None);
        assert_eq!(songs[0].progress, None);
        assert_eq!(stt.calls(), 1);
        assert_eq!(
            fs::read(base.join("songs/my-song/original.wav")).unwrap(),
            b"RIFF....WAVE"
        );
        assert_eq!(
            fs::read(base.join("songs/my-song/vocals.wav")).unwrap(),
            b"vocals"
        );
        assert_eq!(
            fs::read(base.join("songs/my-song/instrumental.wav")).unwrap(),
            b"instrumental"
        );
        assert_eq!(
            fs::read_to_string(base.join("songs/my-song/subtitles.srt")).unwrap(),
            "1\n00:00:01,200 --> 00:00:03,400\nHello\n"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_original_and_retries_after_separation_failure() {
        let dir = temp_base("failed");
        let base = dir.join("data");
        library::init(&base).unwrap();
        fs::write(library::recording_path(&base), b"RIFF....WAVE").unwrap();
        let (runner, stt) = test_runner(&dir);
        fs::write(dir.join("fail"), b"1").unwrap();
        let state = ConversionState::default();

        convert_recording_with(&base, "My Song", None, &state, &runner).unwrap();
        let failed = wait_for_status(&base, "my-song", "failed");
        assert_eq!(
            failed.error.as_deref(),
            Some("Separation failed: htdemucs_ft model not available")
        );
        assert_eq!(stt.calls(), 0);
        assert_eq!(
            fs::read(base.join("songs/my-song/original.wav")).unwrap(),
            b"RIFF....WAVE"
        );
        assert!(!base.join("songs/my-song/vocals.wav").exists());
        assert!(!base.join("songs/my-song/subtitles.srt").exists());

        fs::remove_file(dir.join("fail")).unwrap();
        let retried = retry_conversion_with(&base, "my-song", &state, &runner).unwrap();
        assert_eq!(retried[0].status, "converting");
        let ready = wait_for_status(&base, "my-song", "ready");
        assert_eq!(ready.error, None);
        assert!(base.join("songs/my-song/vocals.wav").exists());
        assert!(base.join("songs/my-song/instrumental.wav").exists());
        assert!(base.join("songs/my-song/subtitles.srt").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reports_missing_outputs_and_removes_song_folder() {
        let dir = temp_base("remove");
        let base = dir.join("data");
        library::init(&base).unwrap();
        fs::write(library::recording_path(&base), b"RIFF....WAVE").unwrap();
        let (runner, _stt) = test_runner(&dir);
        fs::write(dir.join("missing"), b"1").unwrap();
        let state = ConversionState::default();

        convert_recording_with(&base, "Neon Rain", None, &state, &runner).unwrap();
        let failed = wait_for_status(&base, "neon-rain", "failed");
        assert!(failed
            .error
            .as_deref()
            .unwrap_or("")
            .contains("did not write"));
        assert!(base.join("songs/neon-rain/original.wav").exists());

        let songs = remove_song(&base, "neon-rain", &state).unwrap();
        assert!(songs.is_empty());
        assert!(!base.join("songs/neon-rain").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn marks_converting_song_failed_on_start_and_allows_retry() {
        let dir = temp_base("interrupted");
        let base = dir.join("data");
        library::init(&base).unwrap();
        fs::write(library::recording_path(&base), b"RIFF....WAVE").unwrap();
        library::convert(&base, "Long Take").unwrap();
        store::set_status(&base, "long-take", "converting", None).unwrap();

        recover_interrupted(&base).unwrap();
        let songs = library::scan_songs(&base).unwrap();
        assert_eq!(songs[0].status, "failed");
        assert!(songs[0]
            .error
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("interrupted"));
        assert_eq!(
            fs::read(base.join("songs/long-take/original.wav")).unwrap(),
            b"RIFF....WAVE"
        );

        let (runner, _stt) = test_runner(&dir);
        let state = ConversionState::default();
        retry_conversion_with(&base, "long-take", &state, &runner).unwrap();
        wait_for_status(&base, "long-take", "ready");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_key_keeps_stems_and_retry_skips_separation() {
        let dir = temp_base("missing_key");
        let base = dir.join("data");
        library::init(&base).unwrap();
        fs::write(library::recording_path(&base), b"RIFF....WAVE").unwrap();
        let (mut runner, stt) = test_runner(&dir);
        runner.transcription.api_key = None;
        let state = ConversionState::default();

        convert_recording_with(&base, "My Song", None, &state, &runner).unwrap();
        let failed = wait_for_status(&base, "my-song", "failed");
        assert_eq!(failed.error.as_deref(), Some("OPENROUTER_API_KEY is not set"));
        assert_eq!(stt.calls(), 0);
        assert_eq!(separation_runs(&dir), 1);
        assert_eq!(
            fs::read(base.join("songs/my-song/original.wav")).unwrap(),
            b"RIFF....WAVE"
        );
        assert_eq!(
            fs::read(base.join("songs/my-song/vocals.wav")).unwrap(),
            b"vocals"
        );
        assert_eq!(
            fs::read(base.join("songs/my-song/instrumental.wav")).unwrap(),
            b"instrumental"
        );
        assert!(!base.join("songs/my-song/subtitles.srt").exists());

        runner.transcription.api_key = Some("test-key".to_string());
        let retried = retry_conversion_with(&base, "my-song", &state, &runner).unwrap();
        assert_eq!(retried[0].status, "converting");
        let ready = wait_for_status(&base, "my-song", "ready");
        assert_eq!(ready.error, None);
        assert_eq!(separation_runs(&dir), 1);
        assert_eq!(stt.calls(), 1);
        assert_eq!(
            fs::read_to_string(base.join("songs/my-song/subtitles.srt")).unwrap(),
            "1\n00:00:01,200 --> 00:00:03,400\nHello\n"
        );
        assert_eq!(
            fs::read(base.join("songs/my-song/vocals.wav")).unwrap(),
            b"vocals"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn response_without_segments_fails_without_subtitles_and_retry_reuses_stems() {
        let dir = temp_base("no_segments");
        let base = dir.join("data");
        library::init(&base).unwrap();
        fs::write(library::recording_path(&base), b"RIFF....WAVE").unwrap();
        let (runner, stt) = test_runner(&dir);
        stt.set_response(Ok(json!({ "text": "Hello" })));
        let state = ConversionState::default();

        convert_recording_with(&base, "My Song", None, &state, &runner).unwrap();
        let failed = wait_for_status(&base, "my-song", "failed");
        assert!(failed
            .error
            .as_deref()
            .unwrap_or("")
            .contains("segment"));
        assert!(!base.join("songs/my-song/subtitles.srt").exists());
        assert!(base.join("songs/my-song/vocals.wav").exists());
        assert!(base.join("songs/my-song/instrumental.wav").exists());
        assert_eq!(separation_runs(&dir), 1);
        assert_eq!(stt.calls(), 1);

        stt.set_response(Ok(segments_response()));
        retry_conversion_with(&base, "my-song", &state, &runner).unwrap();
        let ready = wait_for_status(&base, "my-song", "ready");
        assert_eq!(ready.error, None);
        assert_eq!(separation_runs(&dir), 1);
        assert_eq!(stt.calls(), 2);
        assert!(base.join("songs/my-song/subtitles.srt").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn provider_error_fails_keeps_stems_and_allows_retry() {
        let dir = temp_base("api_error");
        let base = dir.join("data");
        library::init(&base).unwrap();
        fs::write(library::recording_path(&base), b"RIFF....WAVE").unwrap();
        let (runner, stt) = test_runner(&dir);
        stt.set_response(Err(
            "Transcription failed: OpenRouter returned Invalid API key".to_string(),
        ));
        let state = ConversionState::default();

        convert_recording_with(&base, "My Song", None, &state, &runner).unwrap();
        let failed = wait_for_status(&base, "my-song", "failed");
        assert_eq!(
            failed.error.as_deref(),
            Some("Transcription failed: OpenRouter returned Invalid API key")
        );
        assert!(!base.join("songs/my-song/subtitles.srt").exists());
        assert_eq!(
            fs::read(base.join("songs/my-song/original.wav")).unwrap(),
            b"RIFF....WAVE"
        );
        assert_eq!(
            fs::read(base.join("songs/my-song/vocals.wav")).unwrap(),
            b"vocals"
        );
        assert_eq!(
            fs::read(base.join("songs/my-song/instrumental.wav")).unwrap(),
            b"instrumental"
        );

        stt.set_response(Ok(segments_response()));
        retry_conversion_with(&base, "my-song", &state, &runner).unwrap();
        wait_for_status(&base, "my-song", "ready");
        assert_eq!(separation_runs(&dir), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clears_separation_progress_when_transcription_starts() {
        let dir = temp_base("progress_reset");
        let base = dir.join("data");
        library::init(&base).unwrap();
        fs::write(library::recording_path(&base), b"RIFF....WAVE").unwrap();
        let (runner, _stt) = test_runner(&dir);
        fs::write(dir.join("progress"), b"1").unwrap();
        fs::write(dir.join("hold"), b"1").unwrap();
        fs::write(dir.join("hold_ffmpeg"), b"1").unwrap();
        let state = ConversionState::default();

        convert_recording_with(&base, "My Song", None, &state, &runner).unwrap();
        wait_for_progress(&base, "my-song", 40);
        fs::remove_file(dir.join("hold")).unwrap();
        for _ in 0..200 {
            let songs = library::scan_songs(&base).unwrap();
            if songs[0].status == "converting" && songs[0].progress.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let songs = library::scan_songs(&base).unwrap();
        assert_eq!(songs[0].status, "converting");
        assert_eq!(songs[0].progress, None);
        fs::remove_file(dir.join("hold_ffmpeg")).unwrap();
        wait_for_status(&base, "my-song", "ready");
        let _ = fs::remove_dir_all(&dir);
    }



}
