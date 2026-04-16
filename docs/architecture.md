# testx Architecture

## Overview

testx is a Rust CLI that executes E2E tests written in natural language. It uses a vision-language model (UI-TARS) to find UI elements in screenshots and Playwright to perform browser actions.

```
User: testx run "go to myapp.com, click login, enter test@test.com"
                    │
                    ▼
            ┌──────────────┐
            │  CLI (Rust)   │  parse steps, orchestrate loop
            └──────┬───────┘
                   │
         ┌─────────┴─────────┐
         ▼                   ▼
  ┌─────────────┐    ┌──────────────┐
  │  Cache (SQLite) │    │  Playwright    │  browser control
  │  check first │    │  (headless)    │
  └──────┬──────┘    └──────┬───────┘
         │ miss              │
         ▼                   ▼
  ┌──────────────┐    screenshot (PNG)
  │  UI-TARS API  │◄────────┘
  │  (OpenRouter)  │
  └──────┬───────┘
         │ (x, y) coordinates
         ▼
  ┌──────────────┐
  │  Execute action │  click / type / assert
  │  + cache result │
  └──────────────┘
```

## Core Loop (per step)

```
1. Check cache: step_hash + url → cached action?
   ├─ HIT:  replay cached action (zero inference cost)
   └─ MISS: continue to step 2

2. Take screenshot via Playwright

3. Send screenshot + step description to UI-TARS
   → Prompt: "What is the bounding box of <element>?"
   → Response: "(x, y)" coordinates

4. Execute action via Playwright:
   - click: page.mouse.click(x, y)
   - type:  page.mouse.click(x, y) + page.keyboard.type(text)
   - verify: ask model "Can you see <element>?" → yes/no

5. Cache successful action: {step_hash, url, action, coords}

6. Screenshot after action → next step
```

## Project Structure

```
testx/
├── Cargo.toml
├── src/
│   ├── main.rs          # CLI entry point (clap)
│   │                      Commands: run, cache {stats, clear}
│   │
│   ├── config.rs        # Configuration (env vars)
│   │                      TESTX_OLLAMA_URL, TESTX_MODEL,
│   │                      TESTX_PLAYWRIGHT_URL, cache/screenshot dirs
│   │
│   ├── inference.rs     # Vision model API client
│   │                      Sends screenshot (base64) + prompt to ollama/OpenRouter
│   │                      Parses (x, y) coordinates from response
│   │
│   ├── playwright.rs    # Browser control via Playwright subprocess
│   │                      navigate_and_screenshot(), click(), type_text()
│   │                      Spawns Node.js inline scripts
│   │
│   ├── cache.rs         # SQLite action cache
│   │                      Schema: action_cache table
│   │                      Operations: lookup, store, print_stats, clear
│   │
│   └── runner.rs        # Test orchestration
│                          parse_inline_steps() — split on comma/newline
│                          parse_test_file() — YAML-like step format
│                          execute() — the core loop
│
├── benchmarks/
│   ├── screenshots/           # 10 benchmark screenshots
│   ├── run_openrouter_benchmark.py  # Phase 0 accuracy benchmark
│   ├── e2e_test.py            # Real E2E test runner (Python prototype)
│   ├── capture_screenshots.py # Screenshot capture utility
│   └── openrouter_results.json
│
├── scripts/
│   └── setup_model.sh   # Local model import (ollama)
│
├── models/
│   ├── Modelfile         # ollama model definition
│   ├── ui-tars-1.5-7b-q4_k_m.gguf   # (gitignored, 4.47GB)
│   └── mmproj-*.gguf                  # (gitignored, 1.29GB)
│
├── tests/
│   └── example_login.txt  # Sample test file
│
└── docs/
    ├── phase0-validation.md  # Validation results
    └── architecture.md       # This file
```

## Inference Provider System (planned)

```
testx run "..." --provider openrouter   # default (Phase 1)
testx run "..." --provider ollama       # local via ollama, needs 8GB+ VRAM
testx run "..." --provider local        # llama.cpp direct (Phase 3)
```

Each provider implements the same interface:
- Input: screenshot bytes + element description
- Output: (x, y) coordinates + confidence

## Test Driver System (planned)

```
testx run "..."                          # web (default, Playwright)
testx run --app /path/to/binary "..."    # desktop app (Phase 2, any framework)
testx run --platform android "..."       # mobile (Phase 4)
```

Each driver implements the `TestDriver` trait:
- `launch(target)` — open browser/app/emulator
- `screenshot()` — capture current screen
- `click(x, y)` — tap/click at coordinates
- `type_text(text)` — keyboard input
- `get_context()` — URL for web, window title for desktop, activity for mobile
- `shutdown()` — cleanup

Drivers planned:
- **WebDriver** — Playwright (Phase 1)
- **DesktopDriver** — screenshot + platform-native input (Phase 2)
  - Works on ANY desktop app: Tauri, Wails, Electron, Flutter, Iced, egui, Qt, native
  - No framework plugin required — pure vision-based
  - Platform input via `PlatformInput` trait (xdotool / ydotool / cliclick / Win32)
- **MobileDriver** — adb/XCUITest + screenshots (Phase 4)

See `docs/roadmap.md` for the full phased plan, competitive landscape, and framework coverage matrix.

## Cache Schema (SQLite)

```sql
CREATE TABLE action_cache (
    id INTEGER PRIMARY KEY,
    test_hash TEXT NOT NULL,        -- SHA256 of step text
    url_pattern TEXT NOT NULL,       -- URL at time of action
    a11y_fingerprint TEXT NOT NULL,  -- hash of a11y tree (future)
    action_type TEXT NOT NULL,       -- click | type | navigate | assert
    action_data TEXT NOT NULL,       -- JSON: coordinates, text, etc.
    confidence REAL,
    created_at TEXT NOT NULL,
    last_used_at TEXT NOT NULL,
    hit_count INTEGER DEFAULT 0
);
```

Cache lookup: `step_hash + url_pattern → action_data`
Cache invalidation: URL changes or a11y fingerprint changes (future).

## Test File Format

```yaml
name: login flow
url: https://staging.myapp.com

steps:
  - go to the login page
  - enter "test@example.com" in the email field
  - enter "password123" in the password field
  - click the sign in button
  - verify the dashboard page loads
```

## Dependencies

### Runtime
- Node.js (for Playwright)
- Chromium (auto-installed by Playwright)
- OpenRouter API key (for UI-TARS inference)

### Build
- Rust toolchain
- SQLite (bundled via rusqlite)

### Rust Crates
- clap — CLI argument parsing
- tokio — async runtime
- reqwest — HTTP client (ollama/OpenRouter API)
- rusqlite — SQLite cache (bundled)
- serde/serde_json — JSON serialization
- base64 — screenshot encoding
- sha2 — step hashing for cache
- anyhow — error handling
- tracing — logging

## UI-TARS Model Details

- **Full name**: UI-TARS 1.5 7B (ByteDance-Seed)
- **Architecture**: ViT + mmproj + Qwen2-7B (single fused model)
- **Training**: Fine-tuned on millions of UI screenshots + human interaction data
- **Specialty**: GUI element grounding — given a screenshot + element description, returns pixel coordinates
- **Prompt format**: `"What is the bounding box of <element>?"` → `"(x, y)"`
- **OpenRouter ID**: `bytedance/ui-tars-1.5-7b`
- **Pricing**: $0.10/M input tokens, $0.20/M output tokens
- **Per query cost**: ~$0.00012 (one screenshot + prompt)
- **Local requirements**: 8GB+ VRAM (Q4_K_M weights 4.47GB + mmproj 1.29GB)
