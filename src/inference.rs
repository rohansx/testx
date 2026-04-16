use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::config::{Config, Provider};

#[derive(Debug)]
pub struct InferenceResult {
    pub coords: Option<(i32, i32)>,
    pub raw_response: String,
    pub cost: f64,
}

/// Ask the vision model to locate an element in a screenshot.
pub async fn locate_element(
    cfg: &Config,
    screenshot_png: &[u8],
    element_description: &str,
) -> Result<InferenceResult> {
    let prompt = format!("What is the bounding box of {element_description}?");

    match cfg.provider {
        Provider::OpenRouter => query_openrouter(cfg, screenshot_png, &prompt).await,
        Provider::Ollama => query_ollama(cfg, screenshot_png, &prompt).await,
    }
}

/// Ask the vision model to verify something is visible.
pub async fn verify_element(
    cfg: &Config,
    screenshot_png: &[u8],
    description: &str,
) -> Result<(bool, String)> {
    let prompt = format!(
        "Can you see {description} in this screenshot? Answer yes or no, then briefly describe what you see."
    );

    let result = match cfg.provider {
        Provider::OpenRouter => query_openrouter(cfg, screenshot_png, &prompt).await?,
        Provider::Ollama => query_ollama(cfg, screenshot_png, &prompt).await?,
    };

    let found = result.raw_response.to_lowercase().starts_with("yes");
    Ok((found, result.raw_response))
}

/// Parse (x, y) coordinates from UI-TARS response.
fn parse_coords(text: &str) -> Option<(i32, i32)> {
    let re = Regex::new(r"\((\d+)\s*,\s*(\d+)\)").unwrap();
    re.captures(text).map(|caps| {
        (
            caps[1].parse::<i32>().unwrap(),
            caps[2].parse::<i32>().unwrap(),
        )
    })
}

// --- OpenRouter ---

#[derive(Serialize)]
struct OpenRouterRequest {
    model: String,
    messages: Vec<Message>,
    temperature: f32,
    max_tokens: u32,
}

#[derive(Serialize)]
struct Message {
    role: String,
    content: Vec<Content>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum Content {
    #[serde(rename = "image_url")]
    Image { image_url: ImageUrl },
    #[serde(rename = "text")]
    Text { text: String },
}

#[derive(Serialize)]
struct ImageUrl {
    url: String,
}

#[derive(Deserialize)]
struct OpenRouterResponse {
    choices: Vec<Choice>,
    #[serde(default)]
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Choice {
    message: ChoiceMessage,
}

#[derive(Deserialize)]
struct ChoiceMessage {
    content: String,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
}

async fn query_openrouter(
    cfg: &Config,
    screenshot_png: &[u8],
    prompt: &str,
) -> Result<InferenceResult> {
    let b64 = STANDARD.encode(screenshot_png);

    let req = OpenRouterRequest {
        model: cfg.model.clone(),
        messages: vec![Message {
            role: "user".into(),
            content: vec![
                Content::Image {
                    image_url: ImageUrl {
                        url: format!("data:image/png;base64,{b64}"),
                    },
                },
                Content::Text {
                    text: prompt.to_string(),
                },
            ],
        }],
        temperature: 0.1,
        max_tokens: 150,
    };

    let client = reqwest::Client::new();
    let resp = client
        .post(&cfg.api_url)
        .header("Authorization", format!("Bearer {}", cfg.api_key))
        .header("Content-Type", "application/json")
        .json(&req)
        .send()
        .await
        .context("Failed to connect to OpenRouter")?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("OpenRouter returned {status}: {body}");
    }

    let body: OpenRouterResponse = resp.json().await.context("Failed to parse response")?;
    let content = &body.choices[0].message.content;

    let cost = body
        .usage
        .as_ref()
        .map(|u| (u.prompt_tokens as f64 * 0.10 + u.completion_tokens as f64 * 0.20) / 1_000_000.0)
        .unwrap_or(0.0);

    Ok(InferenceResult {
        coords: parse_coords(content),
        raw_response: content.clone(),
        cost,
    })
}

// --- Ollama ---

#[derive(Serialize)]
struct OllamaRequest {
    model: String,
    prompt: String,
    images: Vec<String>,
    stream: bool,
}

#[derive(Deserialize)]
struct OllamaResponse {
    response: String,
}

async fn query_ollama(
    cfg: &Config,
    screenshot_png: &[u8],
    prompt: &str,
) -> Result<InferenceResult> {
    let b64 = STANDARD.encode(screenshot_png);

    let req = OllamaRequest {
        model: cfg.model.clone(),
        prompt: prompt.to_string(),
        images: vec![b64],
        stream: false,
    };

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{}/api/generate", cfg.ollama_url))
        .json(&req)
        .send()
        .await
        .context("Failed to connect to ollama")?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Ollama returned {status}: {body}");
    }

    let body: OllamaResponse = resp.json().await?;

    Ok(InferenceResult {
        coords: parse_coords(&body.response),
        raw_response: body.response,
        cost: 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_coords() {
        assert_eq!(parse_coords("(643, 347)"), Some((643, 347)));
        assert_eq!(parse_coords("(643,347)"), Some((643, 347)));
        assert_eq!(parse_coords("The element is at (100, 200)."), Some((100, 200)));
        assert_eq!(parse_coords("no coords here"), None);
    }
}
