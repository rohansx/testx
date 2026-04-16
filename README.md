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
