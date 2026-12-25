use std::env;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(Self(trimmed.to_string()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey([REDACTED])")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub base_url: String,
    pub api_key: Option<ApiKey>,
}

impl Config {
    pub fn parse_file_content(raw: &str) -> (Option<String>, Option<ApiKey>) {
        let mut url = None;
        let mut key = None;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some(v) = trimmed.strip_prefix("MULTICLOCK_URL=") {
                let cleaned = v.trim().trim_end_matches('/');
                if !cleaned.is_empty() {
                    url = Some(cleaned.to_string());
                }
            } else if let Some(v) = trimmed.strip_prefix("MULTICLOCK_API_KEY=") {
                key = ApiKey::parse(v);
            }
        }
        (url, key)
    }

    pub fn resolve(
        env_url: Option<&str>,
        env_key: Option<&str>,
        file_content: Option<&str>,
    ) -> Result<Self, String> {
        let (file_url, file_key) = file_content
            .map(Self::parse_file_content)
            .unwrap_or((None, None));

        let base_url = env_url
            .map(|s| s.trim().trim_end_matches('/'))
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .or(file_url)
            .ok_or_else(|| {
                "MULTICLOCK_URL is not set (export MULTICLOCK_URL or configure config.txt)"
                    .to_string()
            })?;

        let api_key = env_key.and_then(ApiKey::parse).or(file_key);
        Ok(Self { base_url, api_key })
    }

    pub fn default_config_path() -> Option<PathBuf> {
        if let Ok(custom) = env::var("MULTICLOCK_CONFIG") {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed));
            }
        }
        if let Ok(appdata) = env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return Some(PathBuf::from(appdata).join("multiclock").join("config.txt"));
            }
        }
        if let Ok(home) = env::var("HOME") {
            if !home.trim().is_empty() {
                return Some(
                    PathBuf::from(home)
                        .join(".config")
                        .join("multiclock")
                        .join("config.txt"),
                );
            }
        }
        None
    }

    pub fn load_from_env_and_disk() -> Result<Self, String> {
        let env_url = env::var("MULTICLOCK_URL").ok();
        let env_key = env::var("MULTICLOCK_API_KEY").ok();
        let file_content = Self::default_config_path()
            .as_deref()
            .and_then(|p| read_config_file(p));
        Self::resolve(
            env_url.as_deref(),
            env_key.as_deref(),
            file_content.as_deref(),
        )
    }
}

fn read_config_file(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_overrides_file_per_field_and_redacts_key() {
        let file = "MULTICLOCK_URL=https://clock.example.com/\nMULTICLOCK_API_KEY=file_secret\n";
        let cfg = Config::resolve(None, Some("env_secret"), Some(file)).unwrap();
        assert_eq!(cfg.base_url, "https://clock.example.com");
        assert_eq!(cfg.api_key.as_ref().unwrap().as_str(), "env_secret");
        assert!(!format!("{cfg:?}").contains("env_secret"));
    }
}
