use std::process::Command;

use crate::library::normalize_youtube_url;

pub fn parse_oembed_title(body: &str) -> Result<String, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("Could not read YouTube response: {e}"))?;
    let title = value
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .ok_or_else(|| "YouTube video has no title".to_string())?;
    Ok(crate::library::clean_title(title))
}

pub fn fetch_title(raw: &str) -> Result<String, String> {
    let url = normalize_youtube_url(raw)?
        .ok_or_else(|| "Enter a YouTube URL".to_string())?;
    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "15",
            "--get",
            "--data-urlencode",
            &format!("url={url}"),
            "--data-urlencode",
            "format=json",
            "https://www.youtube.com/oembed",
        ])
        .output()
        .map_err(|err| format!("Could not run curl to fetch the YouTube title: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .map(|line| line.trim().to_string())
            .unwrap_or_else(|| "request failed".to_string());
        return Err(format!("Could not fetch YouTube title: {detail}"));
    }
    let body = String::from_utf8_lossy(&output.stdout);
    parse_oembed_title(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_title_from_oembed_response() {
        let body = r#"{"title":"Brenda Lee - Rockin' Around The Christmas Tree","author_name":"BrendaLeeVEVO"}"#;
        assert_eq!(
            parse_oembed_title(body).unwrap(),
            "Brenda Lee - Rockin' Around The Christmas Tree"
        );
        assert_eq!(
            parse_oembed_title(r#"{"title":"Song (Official Music Video) [HD]"}"#).unwrap(),
            "Song"
        );
        assert_eq!(
            parse_oembed_title(r#"{"title":"   "}"#).unwrap_err(),
            "YouTube video has no title"
        );
        assert!(parse_oembed_title("not json").is_err());
    }
}
