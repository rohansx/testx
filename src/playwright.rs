use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::Mutex;

/// The browser helper JS embedded at compile time.
const BROWSER_HELPER_JS: &str = include_str!("browser_helper.js");

static CMD_ID: AtomicU64 = AtomicU64::new(1);

/// Persistent browser session backed by a Node.js child process.
pub struct Browser {
    stdin: Mutex<ChildStdin>,
    stdout: Mutex<BufReader<ChildStdout>>,
    _child: Child,
    pub current_url: Mutex<String>,
    pub current_title: Mutex<String>,
}

#[derive(Serialize)]
struct BrowserCommand {
    id: u64,
    action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    x: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    headless: Option<bool>,
}

#[derive(Deserialize)]
struct BrowserResponse {
    #[allow(dead_code)]
    id: u64,
    ok: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    screenshot: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    title: Option<String>,
}

impl Browser {
    /// Launch a persistent browser session.
    pub async fn launch(viewport_width: u32, viewport_height: u32, headed: bool) -> Result<Self> {
        let helper_path = write_helper_script()?;

        let mut child = tokio::process::Command::new("node")
            .arg(&helper_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Failed to start browser helper. Is Node.js installed?")?;

        let stdin = child.stdin.take().context("No stdin")?;
        let stdout = child.stdout.take().context("No stdout")?;

        let browser = Self {
            stdin: Mutex::new(stdin),
            stdout: Mutex::new(BufReader::new(stdout)),
            _child: child,
            current_url: Mutex::new(String::new()),
            current_title: Mutex::new(String::new()),
        };

        // Launch chromium
        browser
            .send_command(BrowserCommand {
                id: 0,
                action: "launch".into(),
                url: None,
                x: None,
                y: None,
                text: None,
                width: Some(viewport_width),
                height: Some(viewport_height),
                headless: Some(!headed),
            })
            .await?;

        Ok(browser)
    }

    async fn send_command(&self, mut cmd: BrowserCommand) -> Result<BrowserResponse> {
        cmd.id = CMD_ID.fetch_add(1, Ordering::Relaxed);
        let mut line = serde_json::to_string(&cmd)?;
        line.push('\n');

        let mut stdin = self.stdin.lock().await;
        stdin
            .write_all(line.as_bytes())
            .await
            .context("Failed to write to browser helper")?;
        stdin.flush().await?;
        drop(stdin);

        let mut stdout = self.stdout.lock().await;
        let mut response_line = String::new();
        stdout
            .read_line(&mut response_line)
            .await
            .context("Failed to read from browser helper")?;
        drop(stdout);

        let resp: BrowserResponse =
            serde_json::from_str(&response_line).context("Failed to parse browser response")?;

        if !resp.ok {
            let err = resp.error.unwrap_or_else(|| "Unknown error".into());
            anyhow::bail!("Browser error: {err}");
        }

        // Update current URL/title
        if let Some(ref url) = resp.url {
            *self.current_url.lock().await = url.clone();
        }
        if let Some(ref title) = resp.title {
            *self.current_title.lock().await = title.clone();
        }

        Ok(resp)
    }

    /// Navigate to a URL. Returns screenshot PNG bytes.
    pub async fn goto(&self, url: &str) -> Result<Vec<u8>> {
        let resp = self
            .send_command(BrowserCommand {
                id: 0,
                action: "goto".into(),
                url: Some(url.to_string()),
                x: None,
                y: None,
                text: None,
                width: None,
                height: None,
                headless: None,
            })
            .await?;

        decode_screenshot(&resp)
    }

    /// Take a screenshot of the current page.
    pub async fn screenshot(&self) -> Result<Vec<u8>> {
        let resp = self
            .send_command(BrowserCommand {
                id: 0,
                action: "screenshot".into(),
                url: None,
                x: None,
                y: None,
                text: None,
                width: None,
                height: None,
                headless: None,
            })
            .await?;

        decode_screenshot(&resp)
    }

    /// Click at (x, y). Returns screenshot after click.
    pub async fn click(&self, x: i32, y: i32) -> Result<Vec<u8>> {
        let resp = self
            .send_command(BrowserCommand {
                id: 0,
                action: "click".into(),
                url: None,
                x: Some(x),
                y: Some(y),
                text: None,
                width: None,
                height: None,
                headless: None,
            })
            .await?;

        decode_screenshot(&resp)
    }

    /// Click at (x, y) and type text. Returns screenshot after typing.
    pub async fn type_text(&self, x: i32, y: i32, text: &str) -> Result<Vec<u8>> {
        let resp = self
            .send_command(BrowserCommand {
                id: 0,
                action: "type".into(),
                url: None,
                x: Some(x),
                y: Some(y),
                text: Some(text.to_string()),
                width: None,
                height: None,
                headless: None,
            })
            .await?;

        decode_screenshot(&resp)
    }

    /// Close the browser.
    pub async fn close(&self) -> Result<()> {
        self.send_command(BrowserCommand {
            id: 0,
            action: "close".into(),
            url: None,
            x: None,
            y: None,
            text: None,
            width: None,
            height: None,
            headless: None,
        })
        .await
        .ok();
        Ok(())
    }
}

fn decode_screenshot(resp: &BrowserResponse) -> Result<Vec<u8>> {
    let b64 = resp
        .screenshot
        .as_deref()
        .context("No screenshot in response")?;
    STANDARD
        .decode(b64)
        .context("Failed to decode screenshot base64")
}

/// Write the embedded browser_helper.js to a temp file and return its path.
/// Only writes if the file is missing or its content differs.
fn write_helper_script() -> Result<String> {
    let dir = std::env::temp_dir().join("testx");
    std::fs::create_dir_all(&dir).context("Failed to create testx temp dir")?;
    let path = dir.join("browser_helper.js");

    let needs_write = match std::fs::read_to_string(&path) {
        Ok(existing) => existing != BROWSER_HELPER_JS,
        Err(_) => true,
    };

    if needs_write {
        let mut f = std::fs::File::create(&path).context("Failed to write browser_helper.js")?;
        f.write_all(BROWSER_HELPER_JS.as_bytes())
            .context("Failed to write browser_helper.js content")?;
    }

    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_helper_script_is_embedded() {
        let content = BROWSER_HELPER_JS;
        assert!(content.contains("chromium"));
        assert!(content.contains("handleCommand"));
        assert!(content.len() > 100);
    }
}
