use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::store;

pub const DEFAULT_STT_MODEL: &str = "inworld/inworld-stt-1.5";
pub const OPENROUTER_TRANSCRIPTIONS_URL: &str = "https://openrouter.ai/api/v1/audio/transcriptions";

pub const MAX_UPLOAD_BYTES: u64 = 25 * 1024 * 1024;

pub trait SpeechToText: Send + Sync {
    fn transcribe(
        &self,
        audio: &Path,
        model: &str,
        api_key: &str,
        prompt: Option<&str>,
    ) -> Result<Value, String>;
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
    fn transcribe(
        &self,
        audio: &Path,
        model: &str,
        api_key: &str,
        prompt: Option<&str>,
    ) -> Result<Value, String> {
        let mut command = Command::new("curl");
        command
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
            .arg("--form-string")
            .arg("timestamp_granularities[]=word");
        if let Some(prompt) = prompt.map(str::trim).filter(|value| !value.is_empty()) {
            command.arg("--form-string").arg(format!("prompt={prompt}"));
        }
        let output = command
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
        let model = std::env::var("CARMAOKE_STT_MODEL")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_STT_MODEL.to_string());
        let api_key = crate::settings::api_key();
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

const MAX_CUE_CHARS: usize = 90;
const MAX_CUE_WORDS: usize = 18;

fn split_clauses(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut clauses = Vec::new();
    let mut current = String::new();
    for (index, ch) in chars.iter().enumerate() {
        current.push(*ch);
        let next_is_space = chars.get(index + 1).map(|next| next.is_whitespace()).unwrap_or(true);
        if matches!(ch, ',' | ';') && next_is_space {
            let clause = current.trim();
            if !clause.is_empty() {
                clauses.push(clause.to_string());
            }
            current.clear();
        }
    }
    let tail = current.trim();
    if !tail.is_empty() {
        clauses.push(tail.to_string());
    }
    clauses
}

fn split_words(text: &str, max_chars: usize, max_words: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut line = String::new();
    let mut words = 0usize;
    for word in text.split_whitespace() {
        let candidate_len = if line.is_empty() {
            word.chars().count()
        } else {
            line.chars().count() + 1 + word.chars().count()
        };
        if !line.is_empty() && (candidate_len > max_chars || words >= max_words) {
            chunks.push(std::mem::take(&mut line));
            words = 0;
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
        words += 1;
    }
    if !line.is_empty() {
        chunks.push(line);
    }
    chunks
}

fn split_long_text(text: &str) -> Vec<String> {
    let mut cues = Vec::new();
    for clause in split_clauses(text) {
        if clause.chars().count() <= MAX_CUE_CHARS && clause.split_whitespace().count() <= MAX_CUE_WORDS {
            cues.push(clause);
        } else {
            cues.extend(split_words(&clause, MAX_CUE_CHARS, MAX_CUE_WORDS));
        }
    }
    cues
}

pub fn split_cue_text(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.chars().count() <= MAX_CUE_CHARS && trimmed.split_whitespace().count() <= MAX_CUE_WORDS {
        return vec![trimmed.to_string()];
    }
    let mut phrases: Vec<String> = Vec::new();
    for raw_line in trimmed.split('\n') {
        for part in raw_line.split("  ") {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let chars: Vec<char> = part.chars().collect();
            let mut current = String::new();
            for (index, ch) in chars.iter().enumerate() {
                current.push(*ch);
                let next_is_space = chars.get(index + 1).map(|next| next.is_whitespace()).unwrap_or(true);
                if matches!(ch, '.' | '!' | '?' | ';') && next_is_space {
                    let sentence = current.trim();
                    if !sentence.is_empty() {
                        phrases.push(sentence.to_string());
                    }
                    current.clear();
                }
            }
            let tail = current.trim();
            if !tail.is_empty() {
                phrases.push(tail.to_string());
            }
        }
    }
    let mut chunks = Vec::new();
    for phrase in phrases {
        if phrase.chars().count() <= MAX_CUE_CHARS && phrase.split_whitespace().count() <= MAX_CUE_WORDS {
            chunks.push(phrase);
        } else {
            chunks.extend(split_long_text(&phrase));
        }
    }
    chunks
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WordTiming {
    pub word: String,
    pub start: f64,
    pub end: f64,
}

pub fn sanitize_word_timings(words: Vec<WordTiming>) -> Vec<WordTiming> {
    let mut clean: Vec<WordTiming> = Vec::with_capacity(words.len());
    for word in words {
        if word.end <= word.start + 0.001 {
            continue;
        }
        if let Some(previous) = clean.last() {
            if word.start < previous.start - 0.05 {
                continue;
            }
            if (word.start - previous.start).abs() < 0.002
                && (word.end - previous.end).abs() < 0.002
            {
                continue;
            }
        }
        clean.push(word);
    }
    clean
}

pub fn extract_word_timings(response: &Value, offset: f64) -> Vec<WordTiming> {
    let Some(entries) = response.get("words").and_then(|value| value.as_array()) else {
        return Vec::new();
    };
    let mut words = Vec::new();
    for entry in entries {
        let Some(word) = entry
            .get("word")
            .or_else(|| entry.get("text"))
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|word| !word.is_empty())
        else {
            continue;
        };
        let Some(start) = entry.get("start").and_then(|value| value.as_f64()) else {
            continue;
        };
        let Some(end) = entry.get("end").and_then(|value| value.as_f64()) else {
            continue;
        };
        if end < start {
            continue;
        }
        words.push(WordTiming {
            word: word.to_string(),
            start: start + offset,
            end: end + offset,
        });
    }
    sanitize_word_timings(words)
}

#[cfg(test)]
pub fn build_srt(response: &Value) -> Result<String, String> {
    build_srt_with_offset(response, 0.0)
}

#[cfg(test)]
pub fn build_srt_with_offset(response: &Value, offset: f64) -> Result<String, String> {
    build_srt_with_words(response, &[], offset)
}

fn normalize_word_key(word: &str) -> String {
    word.chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '\'')
        .flat_map(|ch| ch.to_lowercase())
        .collect()
}

pub fn build_srt_with_words(
    response: &Value,
    words: &[WordTiming],
    offset: f64,
) -> Result<String, String> {
    let segments = response
        .get("segments")
        .and_then(|value| value.as_array())
        .filter(|segments| !segments.is_empty())
        .ok_or_else(|| {
            "Transcription failed: OpenRouter response did not contain subtitle segments"
                .to_string()
        })?;
    let mut entries: Vec<(f64, f64, String)> = Vec::with_capacity(segments.len());
    for (index, segment) in segments.iter().enumerate() {
        let mut start = segment
            .get("start")
            .and_then(|value| value.as_f64())
            .ok_or_else(|| {
                format!(
                    "Transcription failed: OpenRouter returned an invalid segment at position {}",
                    index + 1
                )
            })?;
        let mut end = segment
            .get("end")
            .and_then(|value| value.as_f64())
            .ok_or_else(|| {
                format!(
                    "Transcription failed: OpenRouter returned an invalid segment at position {}",
                    index + 1
                )
            })?;
        start += offset;
        end += offset;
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
        let chunks = split_cue_text(text);
        if chunks.is_empty() {
            continue;
        }
        let weights: Vec<usize> = chunks
            .iter()
            .map(|chunk| {
                chunk
                    .chars()
                    .filter(|ch| !ch.is_whitespace())
                    .count()
                    .max(1)
            })
            .collect();
        let total_weight: usize = weights.iter().sum::<usize>().max(1);
        let span = (end - start).max(0.0);
        let mut cursor = start;
        for (chunk_index, chunk) in chunks.iter().enumerate() {
            let share = span * weights[chunk_index] as f64 / total_weight as f64;
            let piece_end = if chunk_index + 1 == chunks.len() {
                end.max(cursor)
            } else {
                cursor + share
            };
            entries.push((cursor, piece_end, chunk.clone()));
            cursor = piece_end;
        }
    }
    if !words.is_empty() {
        let normalized: Vec<(String, &WordTiming)> = words
            .iter()
            .map(|word| (normalize_word_key(&word.word), word))
            .filter(|(key, _)| !key.is_empty())
            .collect();
        let mut cursor = 0usize;
        let mut last_start = 0.0;
        for entry in &mut entries {
            let keys: Vec<String> = entry
                .2
                .split_whitespace()
                .map(normalize_word_key)
                .filter(|key| !key.is_empty())
                .collect();
            if keys.is_empty() {
                continue;
            }
            let mut matched: Vec<&WordTiming> = Vec::new();
            let mut probe = cursor;
            let mut ok = true;
            for key in &keys {
                let mut found = None;
                while probe < normalized.len() {
                    let (candidate_key, timing) = &normalized[probe];
                    probe += 1;
                    if candidate_key == key {
                        found = Some(*timing);
                        break;
                    }
                }
                match found {
                    Some(timing) => matched.push(timing),
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && !matched.is_empty() {
                let first_start = matched.first().unwrap().start;
                let last_end = matched.last().unwrap().end;
                if first_start >= 0.0 && last_end >= first_start && first_start + 0.001 >= last_start {
                    entry.0 = first_start;
                    entry.1 = last_end;
                    cursor = probe;
                    last_start = first_start;
                }
            }
        }
    }
    let cues: Vec<String> = entries
        .iter()
        .enumerate()
        .map(|(index, (start, end, text))| {
            format!(
                "{}\n{} --> {}\n{}",
                index + 1,
                format_timestamp(*start),
                format_timestamp(*end),
                text
            )
        })
        .collect();
    Ok(format!("{}\n", cues.join("\n\n")))
}

fn parse_timestamp(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let hours: f64 = parts[0].parse().ok()?;
    let minutes: f64 = parts[1].parse().ok()?;
    let seconds: f64 = parts[2].replace(',', ".").parse().ok()?;
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

fn parse_silence_value(line: &str, key: &str) -> Option<f64> {
    let pos = line.find(key)?;
    let rest = line[pos + key.len()..].trim_start();
    let token = rest.split(|c: char| c.is_whitespace() || c == '|').next()?;
    token.parse().ok()
}

pub fn detect_leading_silence(ffmpeg: &Path, audio: &Path) -> (f64, f64) {
    let Ok(output) = Command::new(ffmpeg)
        .args(["-hide_banner", "-nostats", "-i"])
        .arg(audio)
        .args(["-af", "silencedetect=noise=-35dB:d=0.3", "-f", "null", "-"])
        .output()
    else {
        return (0.0, 0.0);
    };
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut duration = 0.0;
    for line in stderr.lines() {
        if let Some(pos) = line.find("Duration: ") {
            let rest = &line[pos + "Duration: ".len()..];
            if let Some(token) = rest.split(',').next() {
                if let Some(seconds) = parse_timestamp(token) {
                    duration = seconds;
                }
            }
            break;
        }
    }
    let mut leading = false;
    for line in stderr.lines() {
        if let Some(start) = parse_silence_value(line, "silence_start:") {
            leading = start <= 0.05;
        } else if let Some(end) = parse_silence_value(line, "silence_end:") {
            if leading {
                let end = end.max(0.0);
                if duration > 0.0 && end >= duration - 0.2 {
                    return (0.0, duration);
                }
                return (end, duration);
            }
        }
    }
    (0.0, duration)
}

pub fn repair_subtitle_start(srt: &str, ffmpeg: &Path, vocals: &Path) -> Option<String> {
    let timing_line = srt.lines().find(|line| line.contains("-->"))?;
    let (start_raw, end_raw) = timing_line.split_once("-->")?;
    let start = parse_timestamp(start_raw)?;
    let end = parse_timestamp(end_raw)?;
    if start > 0.05 {
        return None;
    }
    let (offset, duration) = detect_leading_silence(ffmpeg, vocals);
    if offset <= start + 0.2 || end <= offset + 0.2 {
        return None;
    }
    if duration > 0.0 && offset >= duration - 0.2 {
        return None;
    }
    let shifted = if offset > 0.15 { offset - 0.15 } else { offset };
    let replacement = format!("{} --> {}", format_timestamp(shifted), end_raw.trim());
    Some(srt.replacen(timing_line, &replacement, 1))
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptionCue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

fn parse_vtt_time(value: &str) -> Option<f64> {
    let parts: Vec<&str> = value.trim().split(':').collect();
    let (hours, minutes, seconds) = match parts.as_slice() {
        [h, m, s] => (h.parse::<f64>().ok()?, m.parse::<f64>().ok()?, *s),
        [m, s] => (0.0, m.parse::<f64>().ok()?, *s),
        _ => return None,
    };
    let (secs, millis) = seconds.split_once('.').or_else(|| seconds.split_once(','))?;
    let secs = secs.parse::<f64>().ok()?;
    let millis = millis.chars().take(3).collect::<String>();
    let millis = millis.parse::<f64>().ok()? / 10f64.powi(millis.len() as i32);
    Some(hours * 3600.0 + minutes * 60.0 + secs + millis)
}

fn clean_caption_text(raw: &str) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    for ch in raw.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            text.push(ch);
        }
    }
    let cleaned = text.replace('♪', " ");
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse_vtt_captions(body: &str) -> Vec<CaptionCue> {
    let normalized = body.replace("\r\n", "\n").replace('\r', "\n");
    let mut cues = Vec::new();
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
        let Some(timing_index) = lines.iter().position(|line| line.contains("-->")) else {
            continue;
        };
        let timing = lines[timing_index];
        let Some((start_raw, rest)) = timing.split_once("-->") else {
            continue;
        };
        let end_raw = rest.split_whitespace().next().unwrap_or("");
        let (Some(start), Some(end)) = (parse_vtt_time(start_raw), parse_vtt_time(end_raw)) else {
            continue;
        };
        if end <= start {
            continue;
        }
        let text = clean_caption_text(&lines[timing_index + 1..].join(" "));
        if text.is_empty() || !text.chars().any(|ch| ch.is_alphanumeric()) {
            continue;
        }
        if (text.starts_with('(') && text.ends_with(')'))
            || (text.starts_with('[') && text.ends_with(']'))
        {
            continue;
        }
        cues.push(CaptionCue { start, end, text });
    }
    cues.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    cues
}

#[cfg(test)]
fn caption_word_timings(cues: &[CaptionCue]) -> Vec<WordTiming> {
    let mut words = Vec::new();
    for cue in cues {
        let tokens: Vec<&str> = cue
            .text
            .split_whitespace()
            .filter(|token| token.chars().any(|ch| ch.is_alphanumeric()))
            .collect();
        if tokens.is_empty() {
            continue;
        }
        let weights: Vec<usize> = tokens
            .iter()
            .map(|token| {
                token
                    .chars()
                    .filter(|ch| ch.is_alphanumeric())
                    .count()
                    .max(1)
            })
            .collect();
        let total: usize = weights.iter().sum::<usize>().max(1);
        let span = (cue.end - cue.start).max(0.0);
        let mut cursor = cue.start;
        for (token, weight) in tokens.iter().zip(weights.iter()) {
            let duration = span * *weight as f64 / total as f64;
            words.push(WordTiming {
                word: token.to_string(),
                start: cursor,
                end: cursor + duration,
            });
            cursor += duration;
        }
    }
    sanitize_word_timings(words)
}

#[cfg(test)]
fn build_srt_from_captions(cues: &[CaptionCue]) -> String {
    let blocks: Vec<String> = cues
        .iter()
        .enumerate()
        .map(|(index, cue)| {
            format!(
                "{}\n{} --> {}\n{}",
                index + 1,
                format_timestamp(cue.start),
                format_timestamp(cue.end),
                cue.text
            )
        })
        .collect();
    format!("{}\n", blocks.join("\n\n"))
}

fn fetch_youtube_captions(song_dir: &Path) -> Option<Vec<CaptionCue>> {
    let doc = fs::read_to_string(song_dir.join("song.json")).ok()?;
    let value: Value = serde_json::from_str(&doc).ok()?;
    let url = value.get("youtubeUrl").and_then(|value| value.as_str())?.trim();
    if url.is_empty() {
        return None;
    }
    let tmp_dir = song_dir.join("tmp").join("youtube-subs");
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).ok()?;
    let template = tmp_dir.join("captions.%(ext)s");
    let output = Command::new("yt-dlp")
        .args([
            "--skip-download",
            "--write-subs",
            "--no-playlist",
            "--no-warnings",
            "--sub-format",
            "vtt",
            "--sub-langs",
            "en,en-.*,orig",
        ])
        .args(crate::import::ytdlp_auth_args())
        .arg("-o")
        .arg(&template)
        .arg(url)
        .output();
    let vtt_text = output.ok().and_then(|_output| {
        let entries = fs::read_dir(&tmp_dir).ok()?;
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("vtt"))
            .collect();
        files.sort();
        files.first().and_then(|path| fs::read_to_string(path).ok())
    });
    let _ = fs::remove_dir_all(&tmp_dir);
    let body = vtt_text?;
    let cues = parse_vtt_captions(&body);
    if cues.is_empty() {
        None
    } else {
        Some(cues)
    }
}

fn caption_prompt(cues: &[CaptionCue]) -> String {
    let mut prompt = String::new();
    for cue in cues {
        if !prompt.is_empty() {
            prompt.push(' ');
        }
        prompt.push_str(&cue.text);
        if prompt.chars().count() > 800 {
            break;
        }
    }
    prompt.chars().take(800).collect()
}

fn normalized_tokens(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(normalize_word_key)
        .filter(|token| !token.is_empty())
        .collect()
}

fn transcript_text(response: &Value) -> String {
    if let Some(segments) = response.get("segments").and_then(|value| value.as_array()) {
        let joined = segments
            .iter()
            .filter_map(|segment| segment.get("text").and_then(|value| value.as_str()))
            .collect::<Vec<_>>()
            .join(" ");
        if !joined.trim().is_empty() {
            return joined;
        }
    }
    response
        .get("text")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string()
}

fn lcs_len(a: &[String], b: &[String]) -> usize {
    let mut previous = vec![0usize; b.len() + 1];
    let mut current = vec![0usize; b.len() + 1];
    for left in a {
        for (index, right) in b.iter().enumerate() {
            current[index + 1] = if left == right {
                previous[index] + 1
            } else {
                previous[index + 1].max(current[index])
            };
        }
        std::mem::swap(&mut previous, &mut current);
        current.fill(0);
    }
    previous[b.len()]
}

pub fn flag_bad_transcript(response: &Value, captions: &[CaptionCue]) -> Option<String> {
    let mut caption_words = Vec::new();
    for cue in captions {
        caption_words.extend(normalized_tokens(&cue.text));
    }
    if caption_words.len() < 4 {
        return None;
    }
    let transcript_words = normalized_tokens(&transcript_text(response));
    let longest = caption_words.len().max(transcript_words.len()).max(1);
    let similarity = lcs_len(&caption_words, &transcript_words) as f64 / longest as f64;
    if similarity < 0.55 {
        Some(format!(
            "Bad transcription: only {}% of words match the YouTube captions",
            (similarity * 100.0).round()
        ))
    } else {
        None
    }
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
) -> Result<Option<String>, String> {
    let song_dir = store::song_dir(base, slug)?;
    let vocals = song_dir.join("vocals.wav");
    if !vocals.exists() {
        return Err("Transcription failed: vocals.wav is missing".to_string());
    }
    let captions = fetch_youtube_captions(&song_dir);
    let prompt = captions.as_deref().map(caption_prompt);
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

    let result = (|| -> Result<Option<String>, String> {
        let offset = 0.0;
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
        let response = runner
            .client
            .transcribe(&temp_audio, &runner.model, api_key, prompt.as_deref())?;
        let words = extract_word_timings(&response, offset);
        let srt = build_srt_with_words(&response, &words, offset)?;
        store::write_subtitles(base, slug, &srt)?;
        let words_path = song_dir.join("words.json");
        if words.is_empty() {
            let _ = fs::remove_file(&words_path);
        } else {
            let body = serde_json::to_string(&words)
                .map_err(|err| format!("Transcription failed: could not serialize word timings: {err}"))?;
            fs::write(&words_path, body)
                .map_err(|err| format!("Transcription failed: could not write word timings: {err}"))?;
        }
        let bad = captions
            .as_deref()
            .and_then(|cues| flag_bad_transcript(&response, cues));
        Ok(bad)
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
            "carmaoke_transcribe_{label}_{}_{}",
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
        let temp = path.with_extension("tmp");
        fs::write(&temp, body).unwrap();
        let mut perms = fs::metadata(&temp).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&temp, perms).unwrap();
        fs::rename(&temp, path).unwrap();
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
case "$*" in
  *silencedetect*)
    if [ -f "$dir/silence_offset" ]; then
      off=$(cat "$dir/silence_offset")
      printf '  Duration: 00:04:00.00, start: 0.000000, bitrate: 1536 kb/s\n[silencedetect @ 0x1] silence_start: 0\n[silencedetect @ 0x1] silence_end: %s | silence_duration: %s\n' "$off" "$off" >&2
    fi
    exit 0;;
esac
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
        fn transcribe(
            &self,
            audio: &Path,
            model: &str,
            api_key: &str,
            _prompt: Option<&str>,
        ) -> Result<Value, String> {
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
    fn splits_long_segments_at_sentence_boundaries_without_cutting_sentences() {
        let text = "I threw a wish in the well, don't ask me, I'll never tell. I looked at you as it fell, and now you're in my way. I traded my soul for a wish, pennies and diamonds for a kiss.";
        let response = json!({
            "segments": [{ "start": 6.0, "end": 30.0, "text": text }]
        });
        let srt = build_srt(&response).unwrap();
        let blocks: Vec<&str> = srt.trim().split("\n\n").collect();
        assert_eq!(blocks.len(), 3, "{srt}");
        let texts: Vec<&str> = blocks.iter().map(|block| block.lines().nth(2).unwrap()).collect();
        assert_eq!(
            texts,
            vec![
                "I threw a wish in the well, don't ask me, I'll never tell.",
                "I looked at you as it fell, and now you're in my way.",
                "I traded my soul for a wish, pennies and diamonds for a kiss.",
            ]
        );
        assert!(blocks[0].contains("00:00:06,000 -->"));
        assert!(blocks.last().unwrap().contains("--> 00:00:30,000"));
    }

    #[test]
    fn parses_vtt_captions_and_builds_caption_cues() {
        let body = "WEBVTT\n\n00:00:05.000 --> 00:00:08.500\n<v Singer>Hello ♪ world</v>\nsecond line\n\n00:09.000 --> 00:10.000\n(MUSIC)\n\n00:11.000 --> 00:12.000\n\n";
        let cues = parse_vtt_captions(body);
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].start, 5.0);
        assert_eq!(cues[0].end, 8.5);
        assert_eq!(cues[0].text, "Hello world second line");
        let words = caption_word_timings(&cues);
        assert_eq!(words.len(), 4);
        assert_eq!(words[0].word, "Hello");
        assert!(words[0].start == 5.0);
        assert_eq!(words[3].end, 8.5);
        assert!(build_srt_from_captions(&cues).contains("1\n00:00:05,000 --> 00:00:08,500\nHello world second line"));
    }

    #[test]
    fn flags_dissimilar_transcript_against_captions() {
        let captions = vec![CaptionCue {
            start: 1.0,
            end: 4.0,
            text: "High time we made a stand and shook up the views of the common man".into(),
        }];
        let matching = json!({"segments":[{"start":1.0,"end":4.0,"text":"High time we made a stand and shook up the views of the common man"}]});
        assert_eq!(flag_bad_transcript(&matching, &captions), None);
        let wrong = json!({"segments":[{"start":1.0,"end":4.0,"text":"Completely unrelated words about something else entirely"}]});
        assert!(flag_bad_transcript(&wrong, &captions)
            .unwrap()
            .starts_with("Bad transcription"));
    }

    #[test]
    fn drops_zero_duration_and_duplicate_word_timings() {
        let words = vec![
            WordTiming { word: "One".into(), start: 1.0, end: 1.4 },
            WordTiming { word: "bad".into(), start: 2.0, end: 2.0 },
            WordTiming { word: "dup".into(), start: 1.0, end: 1.4 },
            WordTiming { word: "Two".into(), start: 3.0, end: 3.5 },
        ];
        let clean = sanitize_word_timings(words);
        assert_eq!(
            clean,
            vec![
                WordTiming { word: "One".into(), start: 1.0, end: 1.4 },
                WordTiming { word: "Two".into(), start: 3.0, end: 3.5 },
            ]
        );
    }

    #[test]
    fn splits_double_space_separated_lyric_lines_without_breaking_phrases() {
        let text = "I threw a wish in the well, don't ask me, I'll never tell  I looked at you as it fell, and now you're in my way  Hot night wind was blowing, where you think you're going baby?";
        let chunks = split_cue_text(text);
        assert_eq!(
            chunks,
            vec![
                "I threw a wish in the well, don't ask me, I'll never tell",
                "I looked at you as it fell, and now you're in my way",
                "Hot night wind was blowing, where you think you're going baby?",
            ]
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
    fn extracts_and_offsets_word_timings() {
        let response = json!({
            "words": [
                { "word": "Hello", "start": 1.0, "end": 1.5 },
                { "word": "  ", "start": 1.5, "end": 1.6 },
                { "word": "world.", "start": 1.8, "end": 2.2 },
                { "word": "bad", "start": 3.0, "end": 2.0 }
            ]
        });
        let words = extract_word_timings(&response, 5.0);
        assert_eq!(
            words,
            vec![
                WordTiming { word: "Hello".to_string(), start: 6.0, end: 6.5 },
                WordTiming { word: "world.".to_string(), start: 6.8, end: 7.2 },
            ]
        );
    }

    #[test]
    fn aligns_cue_times_to_word_timestamps_instead_of_segment_start() {
        let response = json!({
            "segments": [
                { "start": 0.0, "end": 14.96, "text": "Young man, there's no need to feel down." }
            ]
        });
        let words = vec![
            WordTiming { word: "Young".into(), start: 11.8, end: 12.0 },
            WordTiming { word: "man,".into(), start: 12.1, end: 12.4 },
            WordTiming { word: "there's".into(), start: 13.2, end: 13.5 },
            WordTiming { word: "no".into(), start: 13.5, end: 13.7 },
            WordTiming { word: "need".into(), start: 13.7, end: 14.0 },
            WordTiming { word: "to".into(), start: 14.0, end: 14.2 },
            WordTiming { word: "feel".into(), start: 14.2, end: 14.5 },
            WordTiming { word: "down.".into(), start: 14.5, end: 14.9 },
        ];
        let srt = build_srt_with_words(&response, &words, 0.0).unwrap();
        assert!(srt.starts_with("1\n00:00:11,800 --> 00:00:14,900\n"), "{srt}");
    }

    #[test]
    fn repairs_existing_subtitles_that_start_at_zero_before_leading_silence() {
        let dir = std::env::temp_dir().join(format!(
            "carmaoke_repair_{}_{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("silence_offset"), "10.674").unwrap();
        let ffmpeg = fake_ffmpeg(&dir);
        let vocals = dir.join("vocals.wav");
        fs::write(&vocals, b"vocals").unwrap();
        let srt = "1\n00:00:00,000 --> 00:00:14,960\nYoung man\n\n2\n00:00:15,080 --> 00:00:18,680\nNext\n";
        let repaired = repair_subtitle_start(srt, &ffmpeg, &vocals).unwrap();
        assert!(repaired.starts_with("1\n00:00:10,524 --> 00:00:14,960\n"));
        assert!(repaired.contains("00:00:15,080 --> 00:00:18,680"));
        let started_later = "1\n00:00:05,000 --> 00:00:08,000\nHi\n";
        assert!(repair_subtitle_start(started_later, &ffmpeg, &vocals).is_none());
        let _ = fs::remove_dir_all(&dir);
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
            "carmaoke_curl_{}_{}",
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
            .transcribe(&audio, "openai/whisper-large-v3", "secret-key", None)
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
            "carmaoke_curl_err_{}_{}",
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
            .transcribe(&audio, "openai/whisper-large-v3", "bad-key", None)
            .unwrap_err();
        assert!(err.contains("Invalid API key"), "{err}");
        server.join().unwrap();
        let _ = fs::remove_dir_all(&dir);
    }


}
