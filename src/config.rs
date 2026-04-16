use anyhow::{bail, Result};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub enum Provider {
    OpenRouter,
    Ollama,
}

pub struct Config {
    pub provider: Provider,
    /// API key for OpenRouter
    pub api_key: String,
    /// OpenRouter API URL
    pub api_url: String,
    /// Model ID
    pub model: String,
    /// Ollama base URL (for local mode)
    pub ollama_url: String,
    /// SQLite cache database path
    pub cache_db: PathBuf,
    /// Screenshots directory (used by benchmarks)
    pub screenshot_dir: PathBuf,
    /// Viewport dimensions
    pub viewport_width: u32,
    pub viewport_height: u32,
    /// Run browser in headed (visible) mode
    pub headed: bool,
}

impl Config {
    pub fn load(provider_override: Option<&str>, headed: bool) -> Result<Self> {
        let data_dir = dirs_or_default();

        let provider_str = match provider_override {
            Some(p) => p.to_lowercase(),
            None => std::env::var("TESTX_PROVIDER")
                .unwrap_or_else(|_| "openrouter".into())
                .to_lowercase(),
        };

        let provider = match provider_str.as_str() {
            "openrouter" => Provider::OpenRouter,
            "ollama" => Provider::Ollama,
            other => bail!("Unknown provider: {other}. Use 'openrouter' or 'ollama'."),
        };

        let api_key = std::env::var("TESTX_API_KEY")
            .or_else(|_| std::env::var("OPENROUTER_API_KEY"))
            .unwrap_or_default();

        if provider == Provider::OpenRouter && api_key.is_empty() {
            bail!(
                "API key required. Set TESTX_API_KEY or OPENROUTER_API_KEY.\n\
                 Get one at https://openrouter.ai/keys"
            );
        }

        Ok(Self {
            provider,
            api_key,
            api_url: std::env::var("TESTX_API_URL")
                .unwrap_or_else(|_| "https://openrouter.ai/api/v1/chat/completions".into()),
            model: std::env::var("TESTX_MODEL")
                .unwrap_or_else(|_| "bytedance/ui-tars-1.5-7b".into()),
            ollama_url: std::env::var("TESTX_OLLAMA_URL")
                .unwrap_or_else(|_| "http://localhost:11434".into()),
            cache_db: data_dir.join("cache.db"),
            screenshot_dir: data_dir.join("screenshots"),
            viewport_width: 1280,
            viewport_height: 720,
            headed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_defaults() {
        unsafe {
            std::env::remove_var("TESTX_API_KEY");
            std::env::remove_var("OPENROUTER_API_KEY");
            std::env::remove_var("TESTX_PROVIDER");
        }
        let result = Config::load(None, false);
        assert!(result.is_err()); // No API key
    }

    #[test]
    fn test_config_ollama_no_key_required() {
        unsafe {
            std::env::remove_var("TESTX_API_KEY");
            std::env::remove_var("OPENROUTER_API_KEY");
        }
        let result = Config::load(Some("ollama"), false);
        assert!(result.is_ok());
        let cfg = result.unwrap();
        assert_eq!(cfg.provider, Provider::Ollama);
    }

    #[test]
    fn test_config_headed_flag() {
        let cfg = Config::load(Some("ollama"), true).unwrap();
        assert!(cfg.headed);
    }
}

fn dirs_or_default() -> PathBuf {
    let dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("testx");
    std::fs::create_dir_all(&dir).ok();
    dir
}
