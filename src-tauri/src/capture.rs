use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use serde_json::Value;

use crate::library::{self, Song};

pub struct AppState {
    pub child: Mutex<Option<Child>>,
}

pub fn check_capture() -> Result<(), String> {
    let output = Command::new("carma")
        .args(["port", "list"])
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "carma was not found on PATH. Install carma to record.".to_string()
            } else {
                format!("Could not run carma: {e}")
            }
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("carma port list failed: {}", stderr.trim()));
    }
    parse_port_list(&output.stdout)
}

pub fn parse_port_list(raw: &[u8]) -> Result<(), String> {
    let value: Value =
        serde_json::from_slice(raw).map_err(|_| "carma port list returned invalid output".to_string())?;
    match value.pointer("/outputs/out") {
        Some(entry) if !entry.is_null() => Ok(()),
        _ => Err("carma output port 'out' is not bound. Bind an output device to 'out' to record.".to_string()),
    }
}

pub fn start_recording(base: &Path, state: &AppState) -> Result<(), String> {
    let mut guard = state.child.lock().map_err(|_| "Recording state is unavailable".to_string())?;
    if guard.is_some() {
        return Err("A recording is already in progress".to_string());
    }
    check_capture()?;
    let project = library::ensure_project(base)?;
    fs::create_dir_all(base.join("tmp")).map_err(|e| format!("Could not create temp folder: {e}"))?;
    let temp = library::recording_path(base);
    if temp.exists() {
        let _ = fs::remove_file(&temp);
    }
    let child = Command::new("carma")
        .arg("record")
        .arg("-c")
        .arg(&project)
        .arg("-p")
        .arg("out")
        .arg("-o")
        .arg(&temp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not start carma record: {e}"))?;
    *guard = Some(child);
    Ok(())
}

fn stop_child(child: &mut Child, temp: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        let status = Command::new("kill")
            .args(["-INT", &child.id().to_string()])
            .status()
            .map_err(|e| format!("Could not stop carma: {e}"))?;
        if !status.success() {
            return Err("Could not stop carma".to_string());
        }
    }
    let status = child.wait().map_err(|e| format!("Could not wait for carma: {e}"))?;
    if !status.success() {
        let _ = fs::remove_file(temp);
        return Err(match status.code() {
            Some(code) => format!("Recording failed: carma exited with code {code}"),
            None => "Recording failed: carma was interrupted".to_string(),
        });
    }
    if !temp.exists() {
        return Err("Recording failed: no audio file was written".to_string());
    }
    Ok(())
}

pub fn stop_recording(base: &Path, state: &AppState) -> Result<(), String> {
    let child = state
        .child
        .lock()
        .map_err(|_| "Recording state is unavailable".to_string())?
        .take();
    let Some(mut child) = child else {
        return Err("No recording is in progress".to_string());
    };
    stop_child(&mut child, &library::recording_path(base))
}

pub fn convert_recording(base: &Path, name: &str) -> Result<Vec<Song>, String> {
    library::convert(base, name)
}

pub fn discard_recording(base: &Path) -> Result<(), String> {
    library::discard(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_bound_out_port() {
        let raw = br#"{"inputs":{"in":{}},"outputs":{"out":{"channels":[1]}}}"#;
        assert!(parse_port_list(raw).is_ok());
    }

    #[test]
    fn rejects_missing_out_port() {
        assert!(parse_port_list(br#"{"inputs":{"in":{}},"outputs":{}}"#).is_err());
    }

    #[test]
    fn reports_carma_failure_cleanly() {
        let mut child = Command::new("sh").arg("-c").arg("exit 1").spawn().unwrap();
        let temp = std::env::temp_dir().join("carmaok_never_written.wav");
        let _ = fs::remove_file(&temp);
        assert!(stop_child(&mut child, &temp).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn records_and_stops_with_fake_carma() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("carmaok_fake_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let script = dir.join("carma");
        fs::write(
            &script,
            r#"#!/bin/sh
if [ "$1" = "port" ]; then
  printf '{"inputs":{},"outputs":{"out":{"channels":[1]}}}'
  exit 0
fi
if [ "$1" = "record" ]; then
  out=""
  while [ $# -gt 0 ]; do
    if [ "$1" = "-o" ]; then out="$2"; fi
    shift
  done
  trap 'printf "RIFF....WAVE" > "$out"; exit 0' INT TERM
  while true; do sleep 0.05; done
fi
exit 1
"#,
        )
        .unwrap();
        let mut perms = fs::metadata(&script).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script, perms).unwrap();
        let old_path = std::env::var("PATH").unwrap_or_default();
        std::env::set_var("PATH", format!("{}:/usr/bin:/bin", dir.display()));

        let state = AppState {
            child: Mutex::new(None),
        };
        let base = dir.join("data");
        library::init(&base).unwrap();
        let result = (|| -> Result<(), String> {
            start_recording(&base, &state)?;
            std::thread::sleep(std::time::Duration::from_millis(150));
            stop_recording(&base, &state)?;
            if !library::recording_path(&base).exists() {
                return Err("missing take".to_string());
            }
            let songs = convert_recording(&base, "My Song")?;
            if songs.len() != 1 || songs[0].name != "My Song" {
                return Err("song not saved".to_string());
            }
            Ok(())
        })();
        std::env::set_var("PATH", old_path);
        let _ = fs::remove_dir_all(&dir);
        result.unwrap();
    }
}
