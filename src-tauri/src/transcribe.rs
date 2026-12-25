use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use serde_json::Value;

use crate::store;

pub const DEFAULT_STT_MODEL: &str = "openai/whisper-large-v3";
pub const OPENROUTER_TRANSCRIPTIONS_URL: &str = "https://openrouter.ai/api/v1/audio/transcriptions";
pub const MAX_UPLOAD_BYTES: u64 = 25 * 1024 * 1024;

pub trait SpeechToText: Send + Sync {
    fn transcribe(&self, audio: &Path, model: &str, api_key: &str) -> Result<Value, String>;
}

pub struct CurlSpeechToText {
    pub endpoint: String,
}

impl CurlSpeechToText {
    pub fn openrouter() -> Self {
        Self {
            endpoint: OPENROUTER_TRANSCRIPTIONS_URL.to_string(),
        }
    }
}

fn provider_error_detail(stdout: &[u8], stderr: &[u8]) -> String {
    let body = String::from_utf8_lossy(stdout);
    if let Ok(value) = serde_json::from_str::<Value>(body.trim()) {
        if let Some(message) = value
            .pointer("/error/message")
            .and_then(|entry| entry.as_str())
            .map(str::trim)
            .filter(|text| !text.is_empty())
        {
            return message.to_string();
        }
    }
    let body = body.trim();
    if !body.is_empty() {
        return body.to_string();
    }
    let stderr = String::from_utf8_lossy(stderr);
    let stderr = stderr.trim();
    if !stderr.is_empty() {
        return stderr.to_string();
    }
    "request failed".to_string()
}

impl SpeechToText for CurlSpeechToText {
    fn transcribe(&self, audio: &Path, model: &str, api_key: &str) -> Result<Value, String> {
        let output = Command::new("curl")
            .arg("--silent")
            .arg("--show-error")
            .arg("--fail-with-body")
            .arg("-H")
            .arg(format!("Authorization: Bearer {api_key}"))
            .arg("--form-string")
            .arg(format!("model={model}"))
            .arg("--form-string")
            .arg("response_format=verbose_json")
            .arg("--form-string")
            .arg("timestamp_granularities[]=segment")
            .arg("-F")
            .arg(format!("file=@{}", audio.display()))
            .arg(&self.endpoint)
            .stdin(Stdio::null())
            .output()
            .map_err(|err| {
                if err.kind() == std::io::ErrorKind::NotFound {
                    "Transcription failed: curl was not found on PATH".to_string()
                } else {
                    format!("Transcription failed: could not run curl: {err}")
                }
            })?;
        if !output.status.success() {
            let detail = provider_error_detail(&output.stdout, &output.stderr);
            return Err(format!(
                "Transcription failed: OpenRouter returned {detail}"
            ));
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|err| format!("Transcription failed: OpenRouter returned invalid JSON: {err}"))
    }
}

#[derive(Clone)]
pub struct TranscribeRunner {
    pub ffmpeg: PathBuf,
    pub api_key: Option<String>,
    pub model: String,
    pub client: Arc<dyn SpeechToText>,
    pub max_upload_bytes: u64,
}

impl TranscribeRunner {
    pub fn from_env() -> Self {
        let model = std::env::var("CARMAOK_STT_MODEL")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_STT_MODEL.to_string());
        let api_key = std::env::var("OPENROUTER_API_KEY").ok();
        Self {
            ffmpeg: PathBuf::from("ffmpeg"),
            api_key,
            model,
            client: Arc::new(CurlSpeechToText::openrouter()),
            max_upload_bytes: MAX_UPLOAD_BYTES,
        }
    }
}

pub fn format_timestamp(seconds: f64) -> String {
    let total_ms = (seconds.max(0.0) * 1000.0).round() as u64;
    let hours = total_ms / 3_600_000;
    let minutes = (total_ms % 3_600_000) / 60_000;
    let secs = (total_ms % 60_000) / 1000;
    let millis = total_ms % 1000;
    format!("{hours:02}:{minutes:02}:{secs:02},{millis:03}")
}

pub fn build_srt(response: &Value) -> Result<String, String> {
    let segments = response
        .get("segments")
        .and_then(|value| value.as_array())
        .filter(|segments| !segments.is_empty())
        .ok_or_else(|| {
            "Transcription failed: OpenRouter response did not contain subtitle segments"
                .to_string()
        })?;
    let mut cues = Vec::with_capacity(segments.len());
    for (index, segment) in segments.iter().enumerate() {
        let start = segment
            .get("start")
            .and_then(|value| value.as_f64())
            .ok_or_else(|| {
                format!(
                    "Transcription failed: OpenRouter returned an invalid segment at position {}",
                    index + 1
                )
            })?;
        let end = segment
            .get("end")
            .and_then(|value| value.as_f64())
            .ok_or_else(|| {
                format!(
                    "Transcription failed: OpenRouter returned an invalid segment at position {}",
                    index + 1
                )
            })?;
        let text = segment
            .get("text")
            .and_then(|value| value.as_str())
            .ok_or_else(|| {
                format!(
                    "Transcription failed: OpenRouter returned an invalid segment at position {}",
                    index + 1
                )
            })?
            .trim();
        cues.push(format!(
            "{}\n{} --> {}\n{}",
            index + 1,
            format_timestamp(start),
            format_timestamp(end),
            text
        ));
    }
    Ok(format!("{}\n", cues.join("\n\n")))
}

fn last_line(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

pub fn transcribe_song(
    runner: &TranscribeRunner,
    base: &Path,
    slug: &str,
) -> Result<(), String> {
    let song_dir = store::song_dir(base, slug)?;
    let vocals = song_dir.join("vocals.wav");
    if !vocals.exists() {
        return Err("Transcription failed: vocals.wav is missing".to_string());
    }
    let api_key = runner
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "OPENROUTER_API_KEY is not set".to_string())?;
    let tmp_dir = song_dir.join("tmp");
    fs::create_dir_all(&tmp_dir)
        .map_err(|err| format!("Transcription failed: could not create temp folder: {err}"))?;
    let temp_audio = tmp_dir.join("transcription.mp3");
    let _ = fs::remove_file(&temp_audio);

    let result = (|| -> Result<(), String> {
        let output = Command::new(&runner.ffmpeg)
            .arg("-y")
            .arg("-loglevel")
            .arg("error")
            .arg("-i")
            .arg(&vocals)
            .arg("-vn")
            .arg("-ac")
            .arg("1")
            .arg("-ar")
            .arg("16000")
            .arg("-c:a")
            .arg("libmp3lame")
            .arg("-b:a")
            .arg("64k")
            .arg(&temp_audio)
            .stdin(Stdio::null())
            .output()
            .map_err(|err| {
                if err.kind() == std::io::ErrorKind::NotFound {
                    "Transcription failed: ffmpeg was not found on PATH".to_string()
                } else {
                    format!("Transcription failed: could not run ffmpeg: {err}")
                }
            })?;
        if !output.status.success() {
            let detail = last_line(&output.stderr)
                .or_else(|| last_line(&output.stdout))
                .unwrap_or_else(|| "ffmpeg exited with an error".to_string());
            return Err(format!(
                "Transcription failed: could not transcode vocals: {detail}"
            ));
        }
        let size = fs::metadata(&temp_audio)
            .map_err(|err| format!("Transcription failed: could not inspect transcoded audio: {err}"))?
            .len();
        if size > runner.max_upload_bytes {
            return Err(format!(
                "Transcription failed: transcoded audio is {size} bytes and exceeds the 25 MB OpenRouter upload limit"
            ));
        }
        let response = runner.client.transcribe(&temp_audio, &runner.model, api_key)?;
        let srt = build_srt(&response)?;
        store::write_subtitles(base, slug, &srt)
    })();

    let _ = fs::remove_file(&temp_audio);
    let _ = fs::remove_dir(&tmp_dir);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;
    use crate::store;
    use serde_json::json;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    fn temp_song(label: &str) -> (PathBuf, String) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "carmaok_transcribe_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        let _ = fs::remove_dir_all(&dir);
        let base = dir.join("data");
        library::init(&base).unwrap();
        fs::write(library::recording_path(&base), b"RIFF....WAVE").unwrap();
        let songs = library::convert(&base, "My Song").unwrap();
        let slug = songs[0].id.clone();
        fs::write(base.join("songs").join(&slug).join("vocals.wav"), b"vocals").unwrap();
        (base, slug)
    }

    fn write_script(path: &Path, body: &str) {
        fs::write(path, body).unwrap();
        let mut perms = fs::metadata(path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).unwrap();
    }

    fn fake_ffmpeg(dir: &Path) -> PathBuf {
        let script = dir.join("ffmpeg");
        write_script(
            &script,
            r#"#!/bin/sh
dir=$(dirname "$0")
if [ -f "$dir/ffmpeg_fail" ]; then
  printf 'invalid audio stream' >&2
  exit 1
fi
for last; do :; done
if [ -f "$dir/ffmpeg_size" ]; then
  bytes=$(cat "$dir/ffmpeg_size")
  i=0
  while [ "$i" -lt "$bytes" ]; do
    printf 'x'
    i=$((i + 1))
  done > "$last"
else
  printf 'mp3' > "$last"
fi
exit 0
"#,
        );
        script
    }

    struct FakeClient {
        response: Mutex<Result<Value, String>>,
        calls: Mutex<Vec<(String, String, String)>>,
    }

    impl FakeClient {
        fn new(response: Result<Value, String>) -> Self {
            Self {
                response: Mutex::new(response),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn calls(&self) -> Vec<(String, String, String)> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl SpeechToText for FakeClient {
        fn transcribe(&self, audio: &Path, model: &str, api_key: &str) -> Result<Value, String> {
            self.calls.lock().unwrap().push((
                audio.display().to_string(),
                model.to_string(),
                api_key.to_string(),
            ));
            self.response.lock().unwrap().clone()
        }
    }

    fn segments_response() -> Value {
        json!({
            "text": "Hello",
            "segments": [
                { "start": 1.2, "end": 3.4, "text": "Hello" }
            ]
        })
    }

    fn runner(dir: &Path, client: Arc<FakeClient>) -> TranscribeRunner {
        TranscribeRunner {
            ffmpeg: fake_ffmpeg(dir),
            api_key: Some("test-key".to_string()),
            model: DEFAULT_STT_MODEL.to_string(),
            client,
            max_upload_bytes: MAX_UPLOAD_BYTES,
        }
    }

    #[test]
    fn formats_timestamps_and_builds_srt_cues() {
        assert_eq!(format_timestamp(1.2), "00:00:01,200");
        assert_eq!(format_timestamp(3.4), "00:00:03,400");
        assert_eq!(format_timestamp(3723.4567), "01:02:03,457");
        assert_eq!(format_timestamp(0.0), "00:00:00,000");

        let response = json!({
            "segments": [
                { "start": 1.2, "end": 3.4, "text": " Hello " },
                { "start": 3723.4567, "end": 3725.0, "text": "World" }
            ]
        });
        assert_eq!(
            build_srt(&response).unwrap(),
            "1\n00:00:01,200 --> 00:00:03,400\nHello\n\n2\n01:02:03,457 --> 01:02:05,000\nWorld\n"
        );
    }

    #[test]
    fn rejects_missing_empty_and_malformed_segments() {
        for response in [
            json!({ "text": "Hello" }),
            json!({ "text": "Hello", "segments": [] }),
            json!({ "segments": "nope" }),
            json!({ "segments": [{ "start": 1.0, "end": 2.0 }] }),
        ] {
            let err = build_srt(&response).unwrap_err();
            assert!(err.contains("segments") || err.contains("segment"), "{err}");
        }
    }

    #[test]
    fn transcribes_vocals_and_writes_subtitles_atomically() {
        let (base, slug) = temp_song("write");
        let dir = base.parent().unwrap().to_path_buf();
        let client = Arc::new(FakeClient::new(Ok(segments_response())));
        let runner = runner(&dir, client.clone());

        transcribe_song(&runner, &base, &slug).unwrap();

        let subtitles = store::subtitles_path(&base, &slug).unwrap();
        assert_eq!(
            fs::read_to_string(&subtitles).unwrap(),
            "1\n00:00:01,200 --> 00:00:03,400\nHello\n"
        );
        let song_dir = base.join("songs").join(&slug);
        assert!(!song_dir.join("tmp/transcription.mp3").exists());
        assert!(!song_dir.join("tmp").exists());
        let calls = client.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, song_dir.join("tmp/transcription.mp3").display().to_string());
        assert_eq!(calls[0].1, DEFAULT_STT_MODEL);
        assert_eq!(calls[0].2, "test-key");
    }

    #[test]
    fn missing_key_fails_before_transcoding_or_calling_the_provider() {
        let (base, slug) = temp_song("missing_key");
        let dir = base.parent().unwrap().to_path_buf();
        let client = Arc::new(FakeClient::new(Ok(segments_response())));
        let mut config = runner(&dir, client.clone());
        config.api_key = None;

        assert_eq!(
            transcribe_song(&config, &base, &slug).unwrap_err(),
            "OPENROUTER_API_KEY is not set"
        );
        assert!(client.calls().is_empty());
        assert!(!store::subtitles_path(&base, &slug).unwrap().exists());
    }

    #[test]
    fn rejects_transcoded_audio_over_upload_limit_and_cleans_temp() {
        let (base, slug) = temp_song("limit");
        let dir = base.parent().unwrap().to_path_buf();
        let client = Arc::new(FakeClient::new(Ok(segments_response())));
        let mut config = runner(&dir, client.clone());
        config.max_upload_bytes = 2;

        let err = transcribe_song(&config, &base, &slug).unwrap_err();
        assert!(err.contains("25 MB"), "{err}");
        assert!(client.calls().is_empty());
        assert!(!store::subtitles_path(&base, &slug).unwrap().exists());
        assert!(!base.join("songs").join(&slug).join("tmp/transcription.mp3").exists());
    }

    #[test]
    fn cleans_temp_file_when_provider_fails() {
        let (base, slug) = temp_song("provider_fail");
        let dir = base.parent().unwrap().to_path_buf();
        let client = Arc::new(FakeClient::new(Err(
            "Transcription failed: Invalid API key".to_string(),
        )));
        let config = runner(&dir, client.clone());

        let err = transcribe_song(&config, &base, &slug).unwrap_err();
        assert!(err.contains("Invalid API key"), "{err}");
        assert!(!store::subtitles_path(&base, &slug).unwrap().exists());
        assert!(!base.join("songs").join(&slug).join("tmp/transcription.mp3").exists());
    }

    #[test]
    fn curl_client_posts_multipart_request_to_endpoint() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "carmaok_curl_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("vocals.mp3");
        fs::write(&audio, b"mp3-bytes").unwrap();

        let server = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        if Instant::now() > deadline {
                            return None;
                        }
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => return None,
                }
            };
            stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let read = stream.read(&mut buf).unwrap_or(0);
                if read == 0 {
                    break;
                }
                raw.extend_from_slice(&buf[..read]);
                let text = String::from_utf8_lossy(&raw).to_string();
                if let Some(index) = text.find("\r\n\r\n") {
                    let head = &text[..index];
                    let length = head
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            if name.eq_ignore_ascii_case("content-length") {
                                value.trim().parse::<usize>().ok()
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0);
                    if raw.len() >= index + 4 + length {
                        break;
                    }
                }
            }
            let request = String::from_utf8_lossy(&raw).to_string();
            let body = r#"{"segments":[{"start":0.5,"end":1.0,"text":"Hi"}]}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
            Some(request)
        });

        let client = CurlSpeechToText {
            endpoint: format!("http://{addr}/api/v1/audio/transcriptions"),
        };
        let response = client
            .transcribe(&audio, "openai/whisper-large-v3", "secret-key")
            .unwrap();
        assert_eq!(response["segments"][0]["text"], "Hi");
        let request = server.join().unwrap().unwrap_or_default();
        let lower = request.to_lowercase();
        assert!(request.starts_with("POST /api/v1/audio/transcriptions "), "{request}");
        assert!(lower.contains("authorization: bearer secret-key"), "{request}");
        assert!(request.contains("openai/whisper-large-v3"), "{request}");
        assert!(request.contains("verbose_json"), "{request}");
        assert!(request.contains("timestamp_granularities"), "{request}");
        assert!(request.contains("mp3-bytes"), "{request}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn curl_client_reports_provider_error_message() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let _ = listener.set_nonblocking(true);
        let dir = std::env::temp_dir().join(format!(
            "carmaok_curl_err_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("vocals.mp3");
        fs::write(&audio, b"mp3-bytes").unwrap();
        let server = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            let (mut stream, _) = loop {
                match listener.accept() {
                    Ok(pair) => break pair,
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        if Instant::now() > deadline {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => return,
                }
            };
            let mut raw = [0u8; 4096];
            let _ = stream.read(&mut raw);
            let body = r#"{"error":{"message":"Invalid API key"}}"#;
            let response = format!(
                "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        });
        let client = CurlSpeechToText {
            endpoint: format!("http://{addr}/api/v1/audio/transcriptions"),
        };
        let err = client
            .transcribe(&audio, "openai/whisper-large-v3", "bad-key")
            .unwrap_err();
        assert!(err.contains("Invalid API key"), "{err}");
        server.join().unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}
