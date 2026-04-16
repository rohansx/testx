use anyhow::{Context, Result};
use regex::Regex;

use crate::{cache, config::Config, inference, playwright::Browser};

/// Parse inline test description into steps (split on comma or newline).
pub fn parse_inline_steps(desc: &str) -> Vec<String> {
    desc.split([',', '\n'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Parse a test file (simple YAML-like format).
pub fn parse_test_file(path: &str) -> Result<Vec<String>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read test file: {path}"))?;

    let mut steps = Vec::new();
    let mut in_steps = false;
    let mut base_url = String::new();

    for line in content.lines() {
        let trimmed = line.trim();

        if let Some(url) = trimmed.strip_prefix("url:") {
            base_url = url.trim().to_string();
        }

        if trimmed == "steps:" {
            in_steps = true;
            continue;
        }

        if in_steps {
            if let Some(step) = trimmed.strip_prefix("- ") {
                steps.push(step.trim().to_string());
            } else if !trimmed.is_empty() && !trimmed.starts_with('#') {
                break;
            }
        }
    }

    if !base_url.is_empty() {
        steps.insert(0, format!("go to {base_url}"));
    }

    if steps.is_empty() {
        steps = content
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.contains(':'))
            .collect();
    }

    Ok(steps)
}

/// Execute test steps against a live browser.
pub async fn execute(cfg: &Config, steps: &[String]) -> Result<()> {
    println!("testx — running {} step(s)\n", steps.len());

    let browser = Browser::launch(cfg.viewport_width, cfg.viewport_height, cfg.headed).await?;
    let mut passed = 0;
    let mut failed = 0;
    let mut total_cost = 0.0;

    for (i, step) in steps.iter().enumerate() {
        let step_num = i + 1;
        let step_lower = step.to_lowercase();
        print!("  [{step_num}/{}] {step}", steps.len());

        let current_url = browser.current_url.lock().await.clone();

        // --- Cache check ---
        if let Ok(Some(cached)) = cache::lookup(cfg, step, &current_url) {
            if let Ok(action) = serde_json::from_str::<CachedAction>(&cached) {
                let result = replay_cached(&browser, &action).await;
                match result {
                    Ok(()) => {
                        println!(" => CACHED");
                        passed += 1;
                        continue;
                    }
                    Err(_) => {
                        // Cache stale, fall through to live inference
                    }
                }
            }
        }

        // --- Navigation ---
        if let Some(url) = extract_navigation_url(step) {
            match browser.goto(&url).await {
                Ok(_) => {
                    let title = browser.current_title.lock().await.clone();
                    println!(" => OK ({title})");
                    passed += 1;
                }
                Err(e) => {
                    println!(" => FAIL: {e}");
                    failed += 1;
                }
            }
            continue;
        }

        // --- Verify/Assert ---
        if is_verify_step(&step_lower) {
            let screenshot = browser.screenshot().await?;
            let target = extract_verify_target(step);
            match inference::verify_element(cfg, &screenshot, &target).await {
                Ok((found, response)) => {
                    total_cost += 0.00012; // approx
                    if found {
                        println!(" => PASS");
                        passed += 1;
                    } else {
                        println!(" => FAIL: {}", response.chars().take(80).collect::<String>());
                        failed += 1;
                    }
                }
                Err(e) => {
                    println!(" => FAIL (inference): {e}");
                    failed += 1;
                }
            }
            continue;
        }

        // --- Type/Enter ---
        if is_type_step(&step_lower) {
            let text_to_type = extract_text_to_type(step);
            let target = extract_type_target(step);
            let screenshot = browser.screenshot().await?;

            match inference::locate_element(cfg, &screenshot, &target).await {
                Ok(result) => {
                    total_cost += result.cost;
                    if let Some((x, y)) = result.coords {
                        match browser.type_text(x, y, &text_to_type).await {
                            Ok(_) => {
                                cache_action(cfg, step, &current_url, "type", x, y, Some(&text_to_type));
                                println!(" => ({x}, {y}) typed '{text_to_type}'");
                                passed += 1;
                            }
                            Err(e) => {
                                println!(" => FAIL (type): {e}");
                                failed += 1;
                            }
                        }
                    } else {
                        println!(" => FAIL (no coords): {}", result.raw_response.chars().take(60).collect::<String>());
                        failed += 1;
                    }
                }
                Err(e) => {
                    println!(" => FAIL (inference): {e}");
                    failed += 1;
                }
            }
            continue;
        }

        // --- Click (default) ---
        {
            let screenshot = browser.screenshot().await?;
            let target = extract_click_target(step);

            match inference::locate_element(cfg, &screenshot, &target).await {
                Ok(result) => {
                    total_cost += result.cost;
                    if let Some((x, y)) = result.coords {
                        match browser.click(x, y).await {
                            Ok(_) => {
                                let title = browser.current_title.lock().await.clone();
                                cache_action(cfg, step, &current_url, "click", x, y, None);
                                println!(" => ({x}, {y}) OK ({title})");
                                passed += 1;
                            }
                            Err(e) => {
                                println!(" => FAIL (click): {e}");
                                failed += 1;
                            }
                        }
                    } else {
                        println!(" => FAIL (no coords): {}", result.raw_response.chars().take(60).collect::<String>());
                        failed += 1;
                    }
                }
                Err(e) => {
                    println!(" => FAIL (inference): {e}");
                    failed += 1;
                }
            }
        }
    }

    browser.close().await.ok();

    println!("\n  --- Results ---");
    println!("  Passed: {passed}");
    println!("  Failed: {failed}");
    println!("  Total:  {}", steps.len());
    println!("  Cost:   ${total_cost:.6}");

    if failed > 0 {
        std::process::exit(1);
    }

    Ok(())
}

// --- Step classification helpers ---

fn extract_navigation_url(step: &str) -> Option<String> {
    let lower = step.to_lowercase();
    let prefixes = ["go to ", "navigate to ", "open ", "visit "];
    for prefix in prefixes {
        if lower.starts_with(prefix) {
            let url = step[prefix.len()..].trim().trim_matches('"');
            return Some(if url.starts_with("http") {
                url.to_string()
            } else {
                format!("https://{url}")
            });
        }
    }
    None
}

fn is_verify_step(lower: &str) -> bool {
    lower.starts_with("verify")
        || lower.starts_with("check")
        || lower.starts_with("assert")
        || lower.starts_with("confirm")
        || lower.starts_with("see ")
}

fn is_type_step(lower: &str) -> bool {
    lower.starts_with("type ") || lower.starts_with("enter ") || lower.starts_with("fill ") || lower.starts_with("input ")
}

fn extract_verify_target(step: &str) -> String {
    let lower = step.to_lowercase();
    let prefixes = ["verify ", "check ", "assert ", "confirm ", "see "];
    for prefix in prefixes {
        if lower.starts_with(prefix) {
            return step[prefix.len()..].trim().to_string();
        }
    }
    step.to_string()
}

fn extract_click_target(step: &str) -> String {
    let lower = step.to_lowercase();
    let prefixes = ["click on ", "click ", "press ", "tap ", "select "];
    for prefix in prefixes {
        if lower.starts_with(prefix) {
            return step[prefix.len()..].trim().to_string();
        }
    }
    step.to_string()
}

fn extract_type_target(step: &str) -> String {
    // "enter admin in the username field" → "the username field"
    let re = Regex::new(r"(?i)(?:enter|type|fill|input)\s+.+?\s+(?:in|into)\s+(.+)").unwrap();
    if let Some(caps) = re.captures(step) {
        return caps[1].trim().to_string();
    }
    // "type admin" — no target, use the whole step
    step.to_string()
}

fn extract_text_to_type(step: &str) -> String {
    // Match quoted text first: enter "admin" in ...
    let re_quoted = Regex::new(r#"["'](.+?)["']"#).unwrap();
    if let Some(caps) = re_quoted.captures(step) {
        return caps[1].to_string();
    }
    // Match: enter X in the Y
    let re_unquoted = Regex::new(r"(?i)(?:enter|type|fill|input)\s+(\S+)\s+(?:in|into)").unwrap();
    if let Some(caps) = re_unquoted.captures(step) {
        return caps[1].to_string();
    }
    // Match: type X (at end)
    let re_end = Regex::new(r"(?i)(?:enter|type|fill|input)\s+(.+)$").unwrap();
    if let Some(caps) = re_end.captures(step) {
        return caps[1].trim().to_string();
    }
    step.to_string()
}

// --- Cache helpers ---

#[derive(serde::Serialize, serde::Deserialize)]
struct CachedAction {
    action_type: String,
    x: i32,
    y: i32,
    text: Option<String>,
}

fn cache_action(cfg: &Config, step: &str, url: &str, action_type: &str, x: i32, y: i32, text: Option<&str>) {
    let cached = CachedAction {
        action_type: action_type.into(),
        x,
        y,
        text: text.map(String::from),
    };
    if let Ok(data) = serde_json::to_string(&cached) {
        cache::store(cfg, step, url, "", action_type, &data, None).ok();
    }
}

async fn replay_cached(browser: &Browser, action: &CachedAction) -> Result<()> {
    match action.action_type.as_str() {
        "click" => {
            browser.click(action.x, action.y).await?;
        }
        "type" => {
            let text = action.text.as_deref().unwrap_or("");
            browser.type_text(action.x, action.y, text).await?;
        }
        other => anyhow::bail!("Unknown cached action: {other}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_inline_steps() {
        let steps = parse_inline_steps("go to google.com, click search, type hello");
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[0], "go to google.com");
    }

    #[test]
    fn test_extract_navigation_url() {
        assert_eq!(extract_navigation_url("go to google.com"), Some("https://google.com".into()));
        assert_eq!(extract_navigation_url("go to http://localhost:8081"), Some("http://localhost:8081".into()));
        assert_eq!(extract_navigation_url("click the button"), None);
    }

    #[test]
    fn test_extract_text_to_type() {
        assert_eq!(extract_text_to_type(r#"enter "admin" in the username field"#), "admin");
        assert_eq!(extract_text_to_type("enter admin in the username field"), "admin");
        assert_eq!(extract_text_to_type("type hello"), "hello");
    }

    #[test]
    fn test_extract_type_target() {
        assert_eq!(extract_type_target("enter admin in the username field"), "the username field");
        assert_eq!(extract_type_target("enter admin into the password box"), "the password box");
    }

    #[test]
    fn test_extract_click_target() {
        assert_eq!(extract_click_target("click the Sign In button"), "the Sign In button");
        assert_eq!(extract_click_target("click on DAGs"), "DAGs");
    }

    #[test]
    fn test_parse_test_file_yaml() {
        let dir = std::env::temp_dir().join("testx_test");
        std::fs::create_dir_all(&dir).ok();
        let path = dir.join("test.yaml");
        std::fs::write(&path, "name: login test\nurl: https://github.com/login\n\nsteps:\n  - enter \"test@example.com\" in the email field\n  - enter \"password123\" in the password field\n  - click the sign in button\n  - verify an error message appears\n").unwrap();

        let steps = parse_test_file(path.to_str().unwrap()).unwrap();
        assert_eq!(steps.len(), 5); // url step + 4 yaml steps
        assert_eq!(steps[0], "go to https://github.com/login");
        assert_eq!(steps[1], "enter \"test@example.com\" in the email field");
        assert_eq!(steps[4], "verify an error message appears");
    }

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
}
