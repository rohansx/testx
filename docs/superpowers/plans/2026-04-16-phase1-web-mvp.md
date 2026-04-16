# Phase 1: Web MVP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship a working `testx run` command that executes plain-English web E2E tests via OpenRouter + UI-TARS, with caching, installable via `cargo install`.

**Architecture:** The core pipeline (parse steps → screenshot → inference → action → cache) is already implemented. The remaining work is: (1) embed the Node.js helper so the binary is self-contained, (2) add CLI flags for provider/headless, (3) harden with tests, (4) write README, (5) make first git commit.

**Tech Stack:** Rust (clap, tokio, reqwest, rusqlite, serde), Node.js (Playwright), OpenRouter API (UI-TARS 1.5 7B)

---

## Current State Assessment

The codebase is ~80% complete. What already works:

| Component | File | Status |
|-----------|------|--------|
| CLI (run + cache subcommands) | `src/main.rs` | Done |
| Config (OpenRouter + Ollama, env vars) | `src/config.rs` | Done |
| OpenRouter inference (locate + verify) | `src/inference.rs` | Done |
| Ollama inference | `src/inference.rs` | Done |
| Persistent browser session | `src/playwright.rs` | Done |
| Browser helper (Node.js, JSON-line IPC) | `src/browser_helper.js` | Done |
| SQLite cache (lookup, store, stats, clear) | `src/cache.rs` | Done |
| Test runner loop (cache → screenshot → inference → action) | `src/runner.rs` | Done |
| Step parsing (inline + YAML file) | `src/runner.rs` | Done |
| Unit tests (6 passing) | `src/runner.rs`, `src/inference.rs` | Done |

What's missing:

| Gap | Impact |
|-----|--------|
| `browser_helper.js` not embedded in binary | `cargo install` breaks — can't find the JS file |
| No `--provider` CLI flag | Must use env var `TESTX_PROVIDER` — poor UX |
| No `--headed` flag for debugging | Can't watch tests run visually |
| No integration tests | Can't verify the pipeline works end-to-end without a real API key |
| No README | Can't ship without docs |
| Nothing committed to git | Can't push/release |

## File Structure

```
src/
├── main.rs          — MODIFY: add --provider and --headed CLI flags
├── config.rs        — MODIFY: accept provider/headed from CLI args, not just env
├── inference.rs     — NO CHANGE (already complete)
├── playwright.rs    — MODIFY: embed browser_helper.js via include_str!, support headed mode
├── cache.rs         — NO CHANGE (already complete)
├── runner.rs        — MODIFY: add --headed passthrough, improve error output
└── browser_helper.js — NO CHANGE (embedded at compile time)

tests/
├── example_login.txt     — NO CHANGE
├── example_login.yaml    — CREATE: proper YAML test file for testing
├── step_parsing_test.rs  — CREATE: integration tests for step parsing edge cases
└── runner_mock_test.rs   — CREATE: integration test with mock HTTP server

README.md — CREATE
```

---

### Task 1: Embed browser_helper.js in the Rust Binary

**Files:**
- Modify: `src/playwright.rs:236-258` (replace `find_helper_script`)

The biggest blocker for `cargo install testx`: the Node.js helper script needs to be findable. Currently `find_helper_script()` searches relative paths that won't exist after install. Fix: embed the JS at compile time with `include_str!`, write to a temp file at runtime.

- [ ] **Step 1: Write the failing test**

Add to `src/playwright.rs` tests module:

```rust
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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test test_helper_script_is_embedded 2>&1`
Expected: FAIL — `BROWSER_HELPER_JS` not defined.

- [ ] **Step 3: Implement the embed + temp file approach**

Replace the bottom of `src/playwright.rs` (the `find_helper_script` function) with:

```rust
/// The browser helper JS, embedded at compile time.
const BROWSER_HELPER_JS: &str = include_str!("browser_helper.js");

/// Write the embedded helper to a temp file and return its path.
fn write_helper_script() -> Result<String> {
    let dir = std::env::temp_dir().join("testx");
    std::fs::create_dir_all(&dir).ok();
    let path = dir.join("browser_helper.js");
    // Only write if missing or stale (different content)
    let needs_write = match std::fs::read_to_string(&path) {
        Ok(existing) => existing != BROWSER_HELPER_JS,
        Err(_) => true,
    };
    if needs_write {
        std::fs::write(&path, BROWSER_HELPER_JS)
            .context("Failed to write browser_helper.js to temp dir")?;
    }
    Ok(path.to_string_lossy().to_string())
}
```

Update `Browser::launch` to call `write_helper_script()` instead of `find_helper_script()`:

```rust
pub async fn launch(viewport_width: u32, viewport_height: u32, headed: bool) -> Result<Self> {
    let helper_path = write_helper_script()?;

    let mut child = tokio::process::Command::new("node")
        .arg(&helper_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Failed to start browser helper. Is Node.js installed?")?;
    // ... rest unchanged, except pass headed to launch command ...
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test test_helper_script_is_embedded 2>&1`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/playwright.rs
git commit -m "feat: embed browser_helper.js in binary via include_str"
```

---

### Task 2: Add --provider and --headed CLI Flags

**Files:**
- Modify: `src/main.rs` (add CLI args)
- Modify: `src/config.rs` (accept overrides from CLI)

- [ ] **Step 1: Write the failing test**

Add to `src/config.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_defaults() {
        // With no env vars set (except removing TESTX_PROVIDER to force default),
        // config should fail because no API key is set.
        std::env::remove_var("TESTX_API_KEY");
        std::env::remove_var("OPENROUTER_API_KEY");
        std::env::remove_var("TESTX_PROVIDER");
        let result = Config::load(None, false);
        assert!(result.is_err()); // No API key
    }

    #[test]
    fn test_config_ollama_no_key_required() {
        std::env::remove_var("TESTX_API_KEY");
        std::env::remove_var("OPENROUTER_API_KEY");
        let result = Config::load(Some("ollama"), false);
        assert!(result.is_ok());
        let cfg = result.unwrap();
        assert_eq!(cfg.provider, Provider::Ollama);
    }

    #[test]
    fn test_config_headed_flag() {
        std::env::set_var("TESTX_API_KEY", "test-key");
        let cfg = Config::load(None, true).unwrap();
        assert!(cfg.headed);
        std::env::remove_var("TESTX_API_KEY");
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test test_config_ 2>&1`
Expected: FAIL — `Config::load` doesn't accept these parameters.

- [ ] **Step 3: Update config.rs to accept CLI overrides**

Modify `Config` struct — add `headed` field:

```rust
pub struct Config {
    pub provider: Provider,
    pub api_key: String,
    pub api_url: String,
    pub model: String,
    pub ollama_url: String,
    pub cache_db: PathBuf,
    pub screenshot_dir: PathBuf,
    pub viewport_width: u32,
    pub viewport_height: u32,
    pub headed: bool,
}
```

Change `Config::load` signature to accept CLI overrides:

```rust
impl Config {
    pub fn load(provider_override: Option<&str>, headed: bool) -> Result<Self> {
        let data_dir = dirs_or_default();

        let provider_str = provider_override
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                std::env::var("TESTX_PROVIDER").unwrap_or_else(|_| "openrouter".into())
            });

        let provider = match provider_str.to_lowercase().as_str() {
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
```

- [ ] **Step 4: Update main.rs CLI args and pass to Config::load**

```rust
#[derive(Subcommand)]
enum Commands {
    /// Run a test described in natural language
    Run {
        /// Test description: "go to myapp.com, click login, enter user@test.com"
        description: Option<String>,

        /// Path to a test file (.txt/.yaml)
        #[arg(short, long)]
        file: Option<String>,

        /// Starting URL (prepended as "go to <url>" step)
        #[arg(short, long)]
        url: Option<String>,

        /// Inference provider: openrouter (default) or ollama
        #[arg(short, long)]
        provider: Option<String>,

        /// Run browser in headed mode (visible window)
        #[arg(long, default_value_t = false)]
        headed: bool,
    },
    /// Manage the action cache
    Cache {
        #[command(subcommand)]
        action: CacheAction,
    },
}
```

Update the match arm in `main()`:

```rust
Commands::Run {
    description,
    file,
    url,
    provider,
    headed,
} => {
    let cfg = config::Config::load(provider.as_deref(), headed)?;

    let mut steps = match (description, file) {
        (Some(desc), _) => runner::parse_inline_steps(&desc),
        (_, Some(path)) => runner::parse_test_file(&path)?,
        _ => anyhow::bail!("Provide a test description or use -f <file>"),
    };

    if let Some(url) = url {
        steps.insert(0, format!("go to {url}"));
    }

    runner::execute(&cfg, &steps).await?;
}
Commands::Cache { action } => {
    let cfg = config::Config::load(None, false)?;
    match action {
        CacheAction::Stats => cache::print_stats(&cfg)?,
        CacheAction::Clear { test } => cache::clear(&cfg, test.as_deref())?,
    }
}
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test 2>&1`
Expected: All tests pass (existing + new config tests).

- [ ] **Step 6: Commit**

```bash
git add src/main.rs src/config.rs
git commit -m "feat: add --provider and --headed CLI flags"
```

---

### Task 3: Support Headed Mode in Browser

**Files:**
- Modify: `src/playwright.rs` (pass headed flag to launch)
- Modify: `src/browser_helper.js` (accept headless option)
- Modify: `src/runner.rs` (pass headed from config)

- [ ] **Step 1: Update browser_helper.js to accept headless option**

Change the launch handler in `browser_helper.js`:

```javascript
} else if (action === 'launch') {
    browser = await chromium.launch({ headless: cmd.headless !== false });
    page = await browser.newPage({
        viewport: { width: cmd.width || 1280, height: cmd.height || 720 },
    });
    respond(id, { ok: true });
```

- [ ] **Step 2: Update Browser::launch to accept and pass headed flag**

In `src/playwright.rs`, update `BrowserCommand` to include headless field:

```rust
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
```

Update `Browser::launch` signature and the launch command:

```rust
pub async fn launch(viewport_width: u32, viewport_height: u32, headed: bool) -> Result<Self> {
    let helper_path = write_helper_script()?;
    // ... spawn child ...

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
```

- [ ] **Step 3: Update runner.rs to pass headed flag**

In `src/runner.rs`, change `execute` to read `cfg.headed`:

```rust
pub async fn execute(cfg: &Config, steps: &[String]) -> Result<()> {
    println!("testx — running {} step(s)\n", steps.len());

    let browser = Browser::launch(cfg.viewport_width, cfg.viewport_height, cfg.headed).await?;
```

- [ ] **Step 4: Verify build succeeds**

Run: `cargo build 2>&1`
Expected: 0 errors.

- [ ] **Step 5: Run all tests**

Run: `cargo test 2>&1`
Expected: All tests pass.

- [ ] **Step 6: Commit**

```bash
git add src/playwright.rs src/browser_helper.js src/runner.rs
git commit -m "feat: add --headed mode for visible browser debugging"
```

---

### Task 4: Add Integration Tests with Mock HTTP Server

**Files:**
- Create: `tests/integration_test.rs`
- Modify: `Cargo.toml` (add dev-dependency: wiremock)

These tests verify the inference client works by mocking the OpenRouter API.

- [ ] **Step 1: Add wiremock dev-dependency**

Add to `Cargo.toml` under `[dev-dependencies]`:

```toml
[dev-dependencies]
tempfile = "3"
wiremock = "0.6"
tokio = { version = "1", features = ["full", "test-util"] }
```

- [ ] **Step 2: Create the integration test file**

Create `tests/integration_test.rs`:

```rust
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Test that OpenRouter inference correctly parses (x, y) from response.
#[tokio::test]
async fn test_openrouter_locate_element() {
    let mock_server = MockServer::start().await;

    let response_body = serde_json::json!({
        "choices": [{
            "message": {
                "content": "(643, 347)"
            }
        }],
        "usage": {
            "prompt_tokens": 1200,
            "completion_tokens": 10
        }
    });

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&response_body))
        .mount(&mock_server)
        .await;

    // Set env vars for config
    std::env::set_var("TESTX_API_KEY", "test-key");
    std::env::set_var("TESTX_API_URL", format!("{}/v1/chat/completions", mock_server.uri()));
    std::env::set_var("TESTX_PROVIDER", "openrouter");

    // Load config and call inference
    let cfg = testx::config::Config::load(None, false).unwrap();

    // Create a tiny 1x1 PNG for the screenshot
    let png_bytes = tiny_png();
    let result = testx::inference::locate_element(&cfg, &png_bytes, "the Sign In button").await.unwrap();

    assert_eq!(result.coords, Some((643, 347)));
    assert!(result.raw_response.contains("643"));
    assert!(result.cost > 0.0);

    // Cleanup env
    std::env::remove_var("TESTX_API_KEY");
    std::env::remove_var("TESTX_API_URL");
    std::env::remove_var("TESTX_PROVIDER");
}

/// Test that verify_element parses yes/no from response.
#[tokio::test]
async fn test_openrouter_verify_element() {
    let mock_server = MockServer::start().await;

    let response_body = serde_json::json!({
        "choices": [{
            "message": {
                "content": "Yes, I can see the dashboard with a list of DAGs."
            }
        }],
        "usage": {
            "prompt_tokens": 1200,
            "completion_tokens": 20
        }
    });

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&response_body))
        .mount(&mock_server)
        .await;

    std::env::set_var("TESTX_API_KEY", "test-key");
    std::env::set_var("TESTX_API_URL", format!("{}/v1/chat/completions", mock_server.uri()));
    std::env::set_var("TESTX_PROVIDER", "openrouter");

    let cfg = testx::config::Config::load(None, false).unwrap();
    let png_bytes = tiny_png();
    let (found, response) = testx::inference::verify_element(&cfg, &png_bytes, "the dashboard").await.unwrap();

    assert!(found);
    assert!(response.contains("DAGs"));

    std::env::remove_var("TESTX_API_KEY");
    std::env::remove_var("TESTX_API_URL");
    std::env::remove_var("TESTX_PROVIDER");
}

/// Test OpenRouter returns error on 401.
#[tokio::test]
async fn test_openrouter_auth_error() {
    let mock_server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(401).set_body_string("Unauthorized"))
        .mount(&mock_server)
        .await;

    std::env::set_var("TESTX_API_KEY", "bad-key");
    std::env::set_var("TESTX_API_URL", format!("{}/v1/chat/completions", mock_server.uri()));
    std::env::set_var("TESTX_PROVIDER", "openrouter");

    let cfg = testx::config::Config::load(None, false).unwrap();
    let png_bytes = tiny_png();
    let result = testx::inference::locate_element(&cfg, &png_bytes, "button").await;

    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("401"));

    std::env::remove_var("TESTX_API_KEY");
    std::env::remove_var("TESTX_API_URL");
    std::env::remove_var("TESTX_PROVIDER");
}

/// Minimal valid PNG (1x1 white pixel).
fn tiny_png() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, // PNG signature
        0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, // IHDR chunk
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, // 1x1
        0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, // 8-bit RGB
        0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, // IDAT chunk
        0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00, // compressed data
        0x00, 0x00, 0x02, 0x00, 0x01, 0xE2, 0x21, 0xBC, // ...
        0x33, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, // IEND chunk
        0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}
```

- [ ] **Step 3: Make modules public for integration test access**

In `src/main.rs`, change the module declarations to `pub mod`:

```rust
pub mod cache;
pub mod config;
pub mod inference;
pub mod playwright;
pub mod runner;
```

And add a lib.rs for the library target. Create `src/lib.rs`:

```rust
pub mod cache;
pub mod config;
pub mod inference;
pub mod playwright;
pub mod runner;
```

Update `src/main.rs` to remove module declarations and use the library:

```rust
use anyhow::Result;
use clap::{Parser, Subcommand};

// ... CLI structs unchanged ...

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "testx=info".into()),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Run {
            description,
            file,
            url,
            provider,
            headed,
        } => {
            let cfg = testx::config::Config::load(provider.as_deref(), headed)?;

            let mut steps = match (description, file) {
                (Some(desc), _) => testx::runner::parse_inline_steps(&desc),
                (_, Some(path)) => testx::runner::parse_test_file(&path)?,
                _ => anyhow::bail!("Provide a test description or use -f <file>"),
            };

            if let Some(url) = url {
                steps.insert(0, format!("go to {url}"));
            }

            testx::runner::execute(&cfg, &steps).await?;
        }
        Commands::Cache { action } => {
            let cfg = testx::config::Config::load(None, false)?;
            match action {
                CacheAction::Stats => testx::cache::print_stats(&cfg)?,
                CacheAction::Clear { test } => testx::cache::clear(&cfg, test.as_deref())?,
            }
        }
    }

    Ok(())
}
```

Add lib target to `Cargo.toml`:

```toml
[lib]
name = "testx"
path = "src/lib.rs"

[[bin]]
name = "testx"
path = "src/main.rs"
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test 2>&1`
Expected: All tests pass (unit + integration).

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock src/lib.rs src/main.rs tests/integration_test.rs
git commit -m "test: add integration tests with mock OpenRouter API"
```

---

### Task 5: Add More Step Parsing Tests

**Files:**
- Modify: `src/runner.rs` (add test cases to existing module)

- [ ] **Step 1: Add edge case tests**

Add these tests to the `#[cfg(test)] mod tests` block in `src/runner.rs`:

```rust
#[test]
fn test_parse_inline_steps_newlines() {
    let steps = parse_inline_steps("go to google.com\nclick search\ntype hello");
    assert_eq!(steps.len(), 3);
    assert_eq!(steps[2], "type hello");
}

#[test]
fn test_parse_inline_steps_empty_segments() {
    let steps = parse_inline_steps("go to google.com,,, click search");
    assert_eq!(steps.len(), 2);
}

#[test]
fn test_is_verify_step_variants() {
    assert!(is_verify_step("verify the dashboard is visible"));
    assert!(is_verify_step("check that login succeeded"));
    assert!(is_verify_step("assert error message appears"));
    assert!(is_verify_step("confirm user is logged in"));
    assert!(!is_verify_step("click the verify button"));
}

#[test]
fn test_is_type_step_variants() {
    assert!(is_type_step("type hello in the search box"));
    assert!(is_type_step("enter admin in the username field"));
    assert!(is_type_step("fill the form with test data"));
    assert!(!is_type_step("click the type selector"));
}

#[test]
fn test_extract_text_to_type_quoted() {
    assert_eq!(extract_text_to_type(r#"enter "test@example.com" in the email field"#), "test@example.com");
    assert_eq!(extract_text_to_type(r#"type 'password123' in the password field"#), "password123");
}

#[test]
fn test_extract_navigation_url_variants() {
    assert_eq!(extract_navigation_url("navigate to github.com"), Some("https://github.com".into()));
    assert_eq!(extract_navigation_url("open https://example.com"), Some("https://example.com".into()));
    assert_eq!(extract_navigation_url("visit localhost:3000"), Some("https://localhost:3000".into()));
}
```

- [ ] **Step 2: Run tests to verify they pass**

Run: `cargo test 2>&1`
Expected: All pass. These test existing functionality — they should pass immediately. If any fail, fix the implementation.

- [ ] **Step 3: Commit**

```bash
git add src/runner.rs
git commit -m "test: add edge case tests for step parsing"
```

---

### Task 6: Create a Proper YAML Test File

**Files:**
- Create: `tests/example_login.yaml`

- [ ] **Step 1: Write the test to verify YAML parsing**

Add to `src/runner.rs` tests:

```rust
#[test]
fn test_parse_test_file_yaml() {
    let dir = std::env::temp_dir().join("testx_test");
    std::fs::create_dir_all(&dir).ok();
    let path = dir.join("test.yaml");
    std::fs::write(&path, r#"
name: login test
url: https://github.com/login

steps:
  - enter "test@example.com" in the email field
  - enter "password123" in the password field
  - click the sign in button
  - verify an error message appears
"#).unwrap();

    let steps = parse_test_file(path.to_str().unwrap()).unwrap();
    assert_eq!(steps.len(), 5); // url step + 4 yaml steps
    assert_eq!(steps[0], "go to https://github.com/login");
    assert_eq!(steps[1], r#"enter "test@example.com" in the email field"#);
    assert_eq!(steps[4], "verify an error message appears");
}
```

- [ ] **Step 2: Run test to verify it passes**

Run: `cargo test test_parse_test_file_yaml 2>&1`
Expected: PASS (the parser already handles this format).

- [ ] **Step 3: Create the example YAML file**

Create `tests/example_login.yaml`:

```yaml
name: github login flow
url: https://github.com/login

steps:
  - enter "test@example.com" in the username or email field
  - enter "testpassword123" in the password field
  - click the sign in button
  - verify an error message appears
```

- [ ] **Step 4: Commit**

```bash
git add tests/example_login.yaml src/runner.rs
git commit -m "test: add YAML test file and parsing test"
```

---

### Task 7: Write README

**Files:**
- Create: `README.md`

- [ ] **Step 1: Create README.md**

```markdown
# testx

AI QA agent. Plain-English tests. $0.001 per run.

testx runs E2E tests described in natural language. It uses a vision model (UI-TARS) to find UI elements in screenshots and Playwright to drive the browser. No selectors, no page objects — just say what you want tested.

## Quick Start

```bash
# Install
cargo install testx

# Set your API key (get one at https://openrouter.ai/keys)
export OPENROUTER_API_KEY=sk-or-...

# Run a test
testx run "go to github.com/login, enter test@test.com in the email field, click sign in, verify an error appears"
```

## Usage

### Inline tests

```bash
testx run "go to myapp.com, click login, enter admin in the username, enter admin in the password, click sign in, verify the dashboard loads"
```

### File-based tests

```yaml
# tests/login.yaml
name: login flow
url: https://staging.myapp.com

steps:
  - enter "admin@example.com" in the email field
  - enter "password123" in the password field
  - click the sign in button
  - verify the dashboard page loads
```

```bash
testx run -f tests/login.yaml
```

### With a starting URL

```bash
testx run -u https://myapp.com "click login, enter admin in the email, click sign in"
```

### Headed mode (watch the browser)

```bash
testx run --headed "go to google.com, type hello in the search bar"
```

### Provider selection

```bash
# OpenRouter (default) — $0.001 per test
testx run "..." --provider openrouter

# Ollama (local) — requires 8GB+ VRAM
testx run "..." --provider ollama
```

## Cache

testx caches element locations. Second runs are free (zero inference cost).

```bash
testx cache stats    # Show hit/miss stats
testx cache clear    # Clear all cached actions
```

## How It Works

1. Parse natural-language steps (comma or newline separated)
2. Launch headless Chromium via Playwright
3. For each step:
   - Check the cache (step + URL → cached coordinates)
   - If miss: take screenshot → send to UI-TARS → get (x, y) coordinates
   - Execute action (click, type, verify)
   - Cache the result
4. Report pass/fail and total cost

## Model

testx uses [UI-TARS 1.5 7B](https://huggingface.co/bytedance-research/UI-TARS-1.5-7B) by ByteDance — a vision-language model purpose-built for GUI element detection. It takes a screenshot and returns pixel coordinates for any described element.

Via OpenRouter: ~$0.00012 per query ($0.10/M input tokens).

## Requirements

- [Rust](https://rustup.rs/) (for building)
- [Node.js](https://nodejs.org/) 18+ (Playwright runs in a Node.js subprocess)
- Playwright Chromium: `npx playwright install chromium`
- An [OpenRouter API key](https://openrouter.ai/keys) (or local ollama with UI-TARS)

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `OPENROUTER_API_KEY` | (required) | Your OpenRouter API key |
| `TESTX_PROVIDER` | `openrouter` | Inference provider (`openrouter` or `ollama`) |
| `TESTX_MODEL` | `bytedance/ui-tars-1.5-7b` | Model ID |
| `TESTX_API_URL` | `https://openrouter.ai/api/v1/chat/completions` | API endpoint |
| `TESTX_OLLAMA_URL` | `http://localhost:11434` | Ollama base URL |

## Step Syntax

testx understands natural language. These patterns are recognized:

| Pattern | Action |
|---------|--------|
| `go to <url>` / `navigate to` / `open` / `visit` | Navigate |
| `click <element>` / `click on` / `press` / `tap` | Click |
| `enter "text" in <element>` / `type` / `fill` | Type |
| `verify <condition>` / `check` / `assert` / `confirm` | Assert (vision) |

## License

MIT
```

- [ ] **Step 2: Commit**

```bash
git add README.md
git commit -m "docs: add README with usage examples"
```

---

### Task 8: Initial Git Commit and Cleanup

**Files:**
- Modify: `.gitignore` (ensure completeness)

- [ ] **Step 1: Review and update .gitignore**

Current `.gitignore` is:

```
/target
/models/*.gguf
/models/.cache/
/benchmarks/screenshots/
/benchmarks/results.json
*.db
```

Add `node_modules/` if missing:

```
/target
/node_modules
/models/*.gguf
/models/.cache/
/benchmarks/screenshots/
/benchmarks/results.json
*.db
```

- [ ] **Step 2: Check for compiler warnings and fix them**

Run: `cargo build 2>&1`
Fix any warnings (unused imports, dead code).

- [ ] **Step 3: Run the full test suite**

Run: `cargo test 2>&1`
Expected: All tests pass.

- [ ] **Step 4: Verify cargo install works locally**

Run: `cargo install --path . 2>&1`
Then: `testx --help`
Expected: Shows the help output with run and cache subcommands.

- [ ] **Step 5: Create the initial git commit**

Stage all files (but NOT `node_modules/`, `target/`, models, screenshots, .db files — .gitignore handles this):

```bash
git add .gitignore Cargo.toml Cargo.lock src/ tests/ docs/ benchmarks/*.py benchmarks/*.sh benchmarks/*.json scripts/ package.json package-lock.json README.md
git commit -m "feat: testx v0.1.0 — AI QA agent with plain-English E2E tests

Phase 1 web MVP: OpenRouter + UI-TARS for element detection,
Playwright for browser control, SQLite cache for zero-cost reruns.

Validated: 11/11 element detection accuracy, 6/6 E2E steps on live Airflow."
```

- [ ] **Step 6: Create and push to remote**

```bash
git remote add origin git@github.com:rohansx/testx.git
git branch -M main
git push -u origin main
```

(Note: user confirms before push — this creates a public repo.)

---

## Self-Review Checklist

| Roadmap Item | Task | Status |
|-------------|------|--------|
| 1.1 Wire OpenRouter into Rust | Already done in code | N/A |
| 1.2 Persistent Browser Session | Already done in code | N/A |
| 1.3 Test Runner | Already done in code | N/A |
| 1.4 Cache Integration | Already done in code | N/A |
| 1.5 Driver Trait | Deferred — not needed for MVP, adds complexity | Intentionally skipped |
| 1.6 Ship It | Tasks 7 (README) + 8 (commit) | Covered |
| `--provider` flag | Task 2 | Covered |
| `--headed` flag | Tasks 2 + 3 | Covered |
| Embed browser_helper.js | Task 1 | Covered |
| Integration tests | Task 4 | Covered |
| Step parsing tests | Task 5 | Covered |
| YAML test file | Task 6 | Covered |
| README | Task 7 | Covered |
| Initial commit | Task 8 | Covered |

### Deferred: Driver Trait (1.5)

The `TestDriver` trait from the roadmap is intentionally deferred. Adding it now would mean refactoring working code for a hypothetical Phase 2 need. YAGNI — we'll add the trait when Phase 2 starts and we have a concrete `DesktopDriver` to implement alongside `WebDriver`.
