use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::library::data_dir;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct StoredSettings {
    #[serde(default, rename = "openrouterApiKey", skip_serializing_if = "Option::is_none")]
    pub openrouter_api_key: Option<String>,
    #[serde(default, rename = "ytdlpCookiesBrowser", skip_serializing_if = "Option::is_none")]
    pub ytdlp_cookies_browser: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AppSettings {
    #[serde(rename = "openrouterApiKey")]
    pub openrouter_api_key: String,
    #[serde(rename = "ytdlpCookiesBrowser")]
    pub ytdlp_cookies_browser: String,
}

fn settings_path(base: &Path) -> PathBuf {
    base.join("settings.json")
}

pub fn load_for(base: &Path) -> StoredSettings {
    let Ok(text) = fs::read_to_string(settings_path(base)) else {
        return StoredSettings::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_stored(base: &Path, settings: &StoredSettings) -> Result<(), String> {
    fs::create_dir_all(base).map_err(|e| format!("Could not create settings folder: {e}"))?;
    let body = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    let path = settings_path(base);
    let temp = base.join("settings.json.tmp");
    fs::write(&temp, body).map_err(|e| format!("Could not write settings: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&temp, fs::Permissions::from_mode(0o600));
    }
    if let Err(err) = fs::rename(&temp, &path) {
        let _ = fs::remove_file(&temp);
        return Err(format!("Could not write settings: {err}"));
    }
    Ok(())
}

pub fn api_key_for(base: &Path) -> Option<String> {
    let stored = load_for(base);
    match stored.openrouter_api_key {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        None => env::var("OPENROUTER_API_KEY")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
    }
}

pub fn cookies_browser_for(base: &Path) -> Option<String> {
    let stored = load_for(base);
    match stored.ytdlp_cookies_browser {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        None => match env::var("CARMAOKE_YTDLP_COOKIES_FROM_BROWSER") {
            Ok(value) => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            }
            Err(_) => Some("firefox".to_string()),
        },
    }
}

pub fn api_key() -> Option<String> {
    data_dir().ok().and_then(|base| api_key_for(&base))
}

pub fn cookies_browser() -> Option<String> {
    data_dir().ok().and_then(|base| cookies_browser_for(&base))
}

pub fn get_app_settings() -> Result<AppSettings, String> {
    let base = data_dir()?;
    Ok(AppSettings {
        openrouter_api_key: api_key_for(&base).unwrap_or_default(),
        ytdlp_cookies_browser: cookies_browser_for(&base).unwrap_or_default(),
    })
}

pub fn save_app_settings(
    openrouter_api_key: &str,
    ytdlp_cookies_browser: &str,
) -> Result<AppSettings, String> {
    let base = data_dir()?;
    let stored = StoredSettings {
        openrouter_api_key: Some(openrouter_api_key.trim().to_string()),
        ytdlp_cookies_browser: Some(ytdlp_cookies_browser.trim().to_string()),
    };
    save_stored(&base, &stored)?;
    Ok(AppSettings {
        openrouter_api_key: api_key_for(&base).unwrap_or_default(),
        ytdlp_cookies_browser: cookies_browser_for(&base).unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_base(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = env::temp_dir().join(format!("carmaoke_settings_{label}_{}_{nanos}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn saves_and_loads_settings_and_overrides_env() {
        let base = temp_base("roundtrip");
        assert_eq!(cookies_browser_for(&base).as_deref(), Some("firefox"));
        save_stored(
            &base,
            &StoredSettings {
                openrouter_api_key: Some(" sk-or-test ".to_string()),
                ytdlp_cookies_browser: Some("chrome".to_string()),
            },
        )
        .unwrap();
        let loaded = load_for(&base);
        assert_eq!(loaded.openrouter_api_key.as_deref(), Some(" sk-or-test "));
        assert_eq!(api_key_for(&base).as_deref(), Some("sk-or-test"));
        assert_eq!(cookies_browser_for(&base).as_deref(), Some("chrome"));
        save_stored(
            &base,
            &StoredSettings {
                openrouter_api_key: Some("".to_string()),
                ytdlp_cookies_browser: Some("".to_string()),
            },
        )
        .unwrap();
        assert_eq!(api_key_for(&base), None);
        assert_eq!(cookies_browser_for(&base), None);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn falls_back_to_env_when_settings_were_never_saved() {
        let base = temp_base("env_fallback");
        env::set_var("OPENROUTER_API_KEY", " env-key ");
        let key = api_key_for(&base);
        env::remove_var("OPENROUTER_API_KEY");
        assert_eq!(key.as_deref(), Some("env-key"));
        let _ = fs::remove_dir_all(&base);
    }
}
