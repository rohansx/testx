# testx Roadmap

> Last updated: 2026-04-16

## Positioning

**testx** — AI QA agent that tests any app you can see. Web apps, desktop apps, mobile apps. If UI-TARS can see a screenshot, testx can test it.

The key insight: **screenshot + vision model = framework-agnostic testing.** No selectors, no DOM, no framework plugins. Works on Tauri, Wails, Electron, Flutter, Iced, egui, native apps — anything with pixels.

The pitch evolves per phase:

| Phase | Pitch |
|-------|-------|
| 1 (MVP) | "AI QA agent. Plain-English tests. $0.001 per run." |
| 2 (Desktop) | "First AI testing tool for desktop apps — Tauri, Wails, Electron, any framework. Including macOS." |
| 3 (Local) | "Runs on your laptop. No API keys. 6GB GPU. Zero marginal cost." |
| 4 (Mobile) | "One tool. Web, desktop, mobile. Plain English. Any app you can see." |

---

## Competitive Landscape

### Web AI Testing (crowded)

| Tool | Model | Local? | Open Source? | Cost/test |
|------|-------|--------|-------------|-----------|
| Shortest (Antiwork) | Claude Sonnet | No | Yes (MIT) | $0.01-0.10 |
| Momentic | GPT-4V | No | No (SaaS) | SaaS plans |
| Octomind | Proprietary | No | No (SaaS) | SaaS plans |
| Skyvern | GPT-4V/Claude | No | Yes | API costs |
| QA Wolf | Human + AI | No | No (service) | $4k+/month |
| Midscene.js | Qwen/UI-TARS/Gemini | No | Yes | API costs |

### Mobile AI Testing (sparse)

| Tool | Platform | Model | Notes |
|------|----------|-------|-------|
| Maestro | iOS + Android | None (deterministic) | MaestroGPT for generation only |
| Arbigent | Android only | GPT-4V/Gemini | Goal-based, pluggable |
| AppAgent (Tencent) | Android | GPT-4V | Research prototype, stale |

### Desktop App AI Testing

**Nobody.** This is the gap. No AI testing tool targets desktop apps.

Nascent MCP-based tools are appearing per-framework:
- `mcp-tauri-automation` — Tauri only
- `electron-test-mcp` — Electron only
- `tauri-plugin-mcp` (95 stars) — debugging, not testing

None of these are testing tools. They're MCP bridges for AI agents to poke at individual apps.

### What NO tool offers today

| Capability | Status |
|-----------|--------|
| Local-first AI testing (no cloud API) | Unserved |
| Desktop app AI testing (any framework) | Unserved |
| Sub-$0.001 per test pricing | Unserved (only possible with local models) |
| UI-TARS as inference backbone | Nobody using it for testing |
| Cross-platform: web + desktop + mobile | Unserved |
| Framework-agnostic (Tauri + Wails + Electron + Flutter + native) | Unserved |

---

## The Desktop App Testing Gap

### The Problem

Desktop app frameworks have no unified testing story. Every framework is on its own:

| Framework | Language | Stars | Rendering | E2E Testing Today | Pain Level |
|-----------|---------|-------|-----------|-------------------|------------|
| **Electron** | JS | 121k | Chromium (bundled) | Playwright via CDP. Best story. | Low |
| **Tauri** | Rust | 105k | System WebView (WRY) | `tauri-driver` — broken on macOS. | High |
| **Wails** | Go | 34k | System WebView | No official E2E story at all. | Very High |
| **Dioxus** | Rust | 36k | WebView or custom | No E2E story. Immature. | Very High |
| **Flutter Desktop** | Dart | 176k | Custom (Impeller/Skia) | Widget tests + golden files. No browser tools work. | Medium |
| **Compose Multiplatform** | Kotlin | 19k | Custom (Skia) | ComposeTestRule. Desktop lags Android. | High |
| **Iced** | Rust | 30k | Custom (wgpu) | No UI testing story. | Very High |
| **egui** | Rust | 24k | Immediate-mode GPU | Fundamentally hard to test (no widget tree). | Very High |
| **Avalonia** | C# | 31k | Custom (Skia) | Headless testing. No E2E. | Medium |
| **Qt** | C++ | 3k* | Native/QML Scene Graph | Squish (commercial, expensive). | Medium |
| **Neutralinojs** | C++ | 8.5k | System WebView | Nothing. | Very High |
| **PyWebView** | Python | 5.8k | System WebView | Nothing. | Very High |
| **NW.js** | JS | 41k | Chromium (bundled) | Selenium via ChromeDriver. | Medium |
| **CEF** | C++ | 4.2k* | Chromium (embedded) | TestComplete (commercial). 100M+ installs. | Medium |
| **.NET MAUI** | C# | 23k | Native controls | Appium + WinAppDriver (unmaintained). | High |

\* Qt and CEF star counts are mirrors; real usage is massive.

### The WebView Engine Map

Critical insight — **5 frameworks share the SAME underlying engines**:

| Platform | Engine | Shared by |
|----------|--------|-----------|
| Linux | WebKitGTK | Tauri, Wails, Neutralinojs, PyWebView, Dioxus |
| Windows | WebView2 (Chromium) | Tauri, Wails, Neutralinojs, PyWebView, Dioxus |
| macOS | WKWebView (WebKit) | Tauri, Wails, Neutralinojs, PyWebView, Dioxus |

This means the macOS WKWebView gap affects ALL of them, not just Tauri.

### Why Screenshot-Based Testing Wins

Traditional automation (WebDriver, CDP, accessibility APIs) requires:
- Framework-specific drivers
- Platform-specific implementations
- The app to expose testable interfaces (a11y tree, DOM, etc.)

Screenshot + vision model requires:
- A screen. That's it.

This makes testx the **only approach that works across ALL frameworks** — WebView-based, Chromium-based, custom-renderer, and native. If a human can see it and click it, testx can test it.

### Popular Desktop Apps by Framework (validation targets)

**Tauri:**
| App | Stars | Description |
|-----|-------|-------------|
| Clash Verge Rev | 111k | Network proxy GUI |
| NextChat | 88k | ChatGPT frontend |
| Spacedrive | 38k | Cross-platform file explorer |
| GitButler | 20k | Version control client |
| Yaak | 18k | API client |
| Pot Desktop | 18k | Translation/OCR |

**Wails:**
| App | Stars | Description |
|-----|-------|-------------|
| Wails itself | 34k | The framework |
| CyberChef Desktop | — | Security tool (Wails port) |
| Various Go desktop apps | — | Growing ecosystem |

**Electron:**
| App | Users | Description |
|-----|-------|-------------|
| VS Code | 40M+ MAU | Code editor |
| Slack | — | Messaging |
| Discord | — | Messaging |
| Notion | — | Docs/wiki |
| Obsidian | — | Knowledge base |
| Figma (desktop) | — | Design tool |
| 1Password | — | Password manager |
| Signal Desktop | — | Encrypted messaging |

**Flutter Desktop:**
| App | Stars | Description |
|-----|-------|-------------|
| LocalSend | 78k | File sharing |
| AppFlowy | 70k | Notion alternative |

**Custom Renderer (Rust):**
| App | Stars | Framework |
|-----|-------|-----------|
| Zed | 60k+ | Custom (gpui) |
| Various | — | Iced, egui, Slint |

---

## Phase 0 — Validation (DONE)

> Completed: 2025-04-14

- [x] UI-TARS element detection: 11/11 accuracy on web screenshots
- [x] E2E test on live Airflow: 6/6 steps passed
- [x] Local GPU attempt: OOM on 6GB VRAM (RTX 4050)
- [x] Pivot to API-first (OpenRouter)
- [x] Rust CLI scaffold: builds, 3/3 unit tests pass
- [x] Cost validated: $0.001 per test run, cached reruns free

**Key finding**: UI-TARS returns `(x, y)` tuples with prompt `"What is the bounding box of <element>?"`. Works on web, desktop, and mobile screenshots. Proven on OSWorld benchmark (desktop environments).

---

## Phase 1 — Web MVP (CURRENT)

> Goal: Ship a working `testx run` command for web apps.

### 1.1 Wire OpenRouter into Rust

`inference.rs` currently targets ollama. Switch to OpenRouter as default:
- OpenRouter endpoint: `https://openrouter.ai/api/v1/chat/completions`
- Model: `bytedance/ui-tars-1.5-7b`
- Auth: `OPENROUTER_API_KEY` env var
- Keep ollama as `--provider ollama` fallback

### 1.2 Persistent Browser Session

Current `playwright.rs` spawns a new Node.js process per action. Fix:
- Launch one Playwright browser session at start
- Reuse across all steps
- Communicate via stdio/IPC (or switch to Playwright MCP)

### 1.3 Test Runner

- `testx run "go to X, click Y, type Z"` — inline steps
- `testx run -f tests/login.yaml` — file-based steps
- Step parsing already works (3/3 tests pass)
- Wire: parse steps -> screenshot -> inference -> action -> repeat

### 1.4 Cache Integration

SQLite cache layer exists. Wire it into the runner loop:
- Before inference: check cache (step_hash + url)
- After inference: store result
- `testx cache stats` / `testx cache clear` already scaffolded

### 1.5 Driver Trait (future-proofing)

Abstract all app interaction behind a trait so Phase 2 (desktop) is drop-in:

```rust
trait TestDriver: Send + Sync {
    async fn launch(&mut self, target: &str) -> Result<()>;
    async fn screenshot(&self) -> Result<Vec<u8>>;
    async fn click(&self, x: u32, y: u32) -> Result<()>;
    async fn type_text(&self, text: &str) -> Result<()>;
    async fn get_context(&self) -> Result<String>; // URL for web, window title for desktop
    async fn shutdown(&mut self) -> Result<()>;
}
```

### 1.6 Ship It

- `cargo install testx` works
- README with usage examples
- First GitHub release

### Phase 1 Exit Criteria

- [ ] `testx run "go to httpbin.org, type hello in the text input, click submit"` passes
- [ ] `testx run -f tests/example_login.yaml` runs from file
- [ ] Cache hit on second run (zero inference cost)
- [ ] `cargo install testx` installs cleanly
- [ ] README exists with demo

---

## Phase 2 — Desktop App Testing

> Goal: First AI testing tool that works on ANY desktop app — Tauri, Wails, Electron, Flutter, native, anything.

This is the differentiator. Not "Tauri testing tool" — **universal desktop app testing via vision.**

### 2.1 Validate UI-TARS on Desktop Screenshots

Before building anything:
- Take screenshots of apps from 3+ frameworks:
  - Tauri: Spacedrive, GitButler, Yaak
  - Wails: CyberChef Desktop or another Wails app
  - Electron: VS Code, Obsidian
  - Flutter: LocalSend, AppFlowy
  - Native: any GTK/Qt app
- Run UI-TARS element detection benchmark on each
- Target: 80%+ accuracy across all frameworks
- If custom-renderer apps (Flutter, Iced) score lower, investigate prompt tuning

### 2.2 DesktopDriver Implementation (Screenshot-Only)

The vision-first approach — works on ANY app, zero plugins required:

1. **Launch**: spawn the app binary as a child process
2. **Screenshot**: platform-native screen capture of the app window
3. **Detect**: send screenshot to UI-TARS -> get (x, y) coordinates
4. **Act**: platform-native input (click, type) at coordinates
5. **Verify**: screenshot again, ask UI-TARS "can you see X?"

No framework plugins. No WebDriver. No DOM. Just pixels.

### 2.3 Platform Input/Screenshot Layer

| Platform | Screenshot | Click/Type | Window Management |
|----------|-----------|------------|-------------------|
| Linux (X11) | `xdotool` / `import` | `xdotool mousemove --click` / `xdotool type` | `xdotool` window focus |
| Linux (Wayland) | `grim` + `slurp` | `ydotool` / `wtype` | `swaymsg` / `hyprctl` |
| macOS | `screencapture -l <winid>` | `cliclick` / AppleScript | `osascript` |
| Windows | Win32 `PrintWindow` | Win32 `SendInput` | Win32 `SetForegroundWindow` |

Start with Linux (your dev machine), add macOS and Windows iteratively.

### 2.4 Test Syntax for Desktop

```yaml
name: spacedrive file explorer
app: /usr/bin/spacedrive          # binary path
# or
app: Spacedrive                   # find by name in PATH / Applications

steps:
  - wait for the main window to load
  - click on the "New Library" button
  - type "test-library" in the name field
  - click Create
  - verify the library appears in the sidebar
```

New field: `app` (binary path or app name). No `url` needed. Everything else is identical to web tests.

### 2.5 Optional: WebDriver Bridge for WebView Apps

For Tauri/Wails/Electron users who want richer integration:
- Connect via WebDriver (tauri-driver, ChromeDriver) when available
- Use WebDriver for URL tracking, JS execution, DOM assertions
- Still use UI-TARS for element finding (not CSS selectors)
- This is an enhancement, not the primary approach

### Phase 2 Exit Criteria

- [ ] `testx run --app /path/to/app "click the settings button"` works
- [ ] Validated on apps from 3+ frameworks (Tauri, Wails, Electron, Flutter)
- [ ] Works on Linux (X11 and Wayland)
- [ ] macOS support
- [ ] Blog post: "AI-powered testing for desktop apps — any framework"

---

## Phase 3 — Local-First Inference

> Goal: Zero API keys. Runs entirely on your laptop.

### 3.1 Local Model Integration

- llama.cpp or ollama backend for UI-TARS 7B
- Minimum: 8GB VRAM (Q4_K_M quantization)
- `--provider local` flag
- Auto-detect GPU VRAM and recommend quantization level

### 3.2 Smaller Model Options

For users with <8GB VRAM:
- Moondream 2 (1.9B, ~2GB VRAM) — lighter but less accurate
- Gemma 3 4B (~3GB VRAM) — moderate
- UI-TARS 2B (if available) — ideal
- UI-TARS-2 (Sep 2025) — enhanced capabilities

### 3.3 Hybrid Mode

- Use local model for cached/known patterns
- Fall back to OpenRouter for novel/complex elements
- `--provider hybrid` — tries local first, API fallback

### Phase 3 Exit Criteria

- [ ] `testx run "..." --provider local` works with no internet
- [ ] Documented GPU requirements per model
- [ ] Benchmark: local vs API accuracy comparison

---

## Phase 4 — Mobile + Full Cross-Platform

> Goal: One tool for web, desktop, and mobile.

### 4.1 Mobile Driver

- Android via adb + screenshots (same vision approach)
- iOS via XCUITest or WebDriverAgent for screenshots
- Or integrate with Maestro as the execution layer

### 4.2 Unified Test Format

```yaml
name: cross-platform login test
targets:
  - web: https://app.example.com
  - desktop: /path/to/app
  - android: com.example.app
  - ios: com.example.app

steps:
  - enter "user@test.com" in the email field
  - enter "password" in the password field
  - click sign in
  - verify the dashboard loads
```

Same steps, different drivers. UI-TARS sees screenshots regardless of platform.

### 4.3 Expanded Desktop Coverage

By this phase, desktop should cover:
- WebView apps: Tauri, Wails, Neutralinojs, PyWebView, Dioxus
- Chromium apps: Electron, NW.js, CEF
- Custom renderer: Flutter Desktop, Compose Multiplatform, Iced, egui, Avalonia, Slint
- Native: Qt, GTK, SwiftUI, WinUI

All via the same screenshot-based approach.

### Phase 4 Exit Criteria

- [ ] `testx run --platform android "..."` works on emulator
- [ ] Same test file runs on web + desktop + mobile
- [ ] Validated on 2+ mobile apps

---

## Architecture

```
testx (Rust CLI)
|
+-- CLI Layer (clap)
|   +-- testx run "..." [--provider X] [--app /path] [--platform Y]
|   +-- testx run -f test.yaml
|   +-- testx cache {stats, clear}
|
+-- Runner (orchestration loop)
|   +-- Step parser (inline / YAML)
|   +-- Cache check (SQLite)
|   +-- Step executor: screenshot -> inference -> action -> cache
|
+-- Inference Providers (trait InferenceProvider)
|   +-- OpenRouter    (default, Phase 1)
|   +-- Ollama        (Phase 1, --provider ollama)
|   +-- Local llama.cpp (Phase 3, --provider local)
|   +-- Hybrid        (Phase 3, --provider hybrid)
|
+-- Test Drivers (trait TestDriver)
|   +-- WebDriver      -- Playwright          (Phase 1)
|   +-- DesktopDriver  -- screenshot + input   (Phase 2, any framework)
|   +-- MobileDriver   -- adb / XCUITest       (Phase 4)
|
+-- Platform Layer (trait PlatformInput)
|   +-- X11Input       -- xdotool              (Phase 2)
|   +-- WaylandInput   -- ydotool / wtype      (Phase 2)
|   +-- MacInput       -- cliclick / osascript (Phase 2)
|   +-- WindowsInput   -- Win32 SendInput      (Phase 2)
|
+-- Cache (SQLite)
    +-- step_hash + context -> cached action
    +-- Stats tracking
    +-- Invalidation on context change
```

---

## Key Technical Decisions

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Core approach | Screenshot + vision model | Framework-agnostic. Works on anything with pixels. |
| Model | UI-TARS 1.5 7B | Purpose-built for GUI. SOTA on OSWorld (desktop). Open weights. |
| Default provider | OpenRouter | $0.10/M input. ~$0.001/test. No GPU needed. |
| Desktop approach | Screenshot-only first | No plugin needed. Works on ANY app. Vision-first is the moat. |
| Cache backend | SQLite | Embedded, zero config, fast. Bundled via rusqlite. |
| Browser automation | Playwright (Phase 1) | Most reliable for web. Headless. |
| Desktop automation | Platform-native input | No framework dependency. xdotool/cliclick/Win32. |
| Language | Rust | Performance, single binary, community overlap with Tauri/Wails/Iced/Dioxus. |

---

## Risk Register

| Risk | Severity | Mitigation |
|------|----------|------------|
| UI-TARS accuracy on custom-renderer apps (Flutter, Iced) | High | Validate in Phase 2.1. Prompt tuning. These apps render differently than web. |
| Platform input fragility (xdotool, ydotool, cliclick) | Medium | Start with Linux X11. Abstract behind PlatformInput trait. Add platforms iteratively. |
| macOS screenshot permissions | Medium | Requires Screen Recording permission. Document clearly. |
| Window focus / multi-monitor issues | Medium | Capture specific window, not full screen. Platform APIs support this. |
| Wayland security model (restricted input injection) | Medium | ydotool requires root or uinput group. Document. Hyprland/Sway have workarounds. |
| OpenRouter rate limits / downtime | Low | Cache reduces API calls. Local fallback in Phase 3. |
| Competitor ships desktop AI testing | Medium | Move fast. Framework-agnostic approach is harder to replicate than framework-specific. |
| UI-TARS model deprecated/stale | Low | Open weights. Can fine-tune. UI-TARS-2 exists. Midscene supports multiple models. |

---

## Why testx Wins

The moat is the combination:

1. **Framework-agnostic** — screenshot-based, not tied to any WebView/DOM/a11y API
2. **Rust** — fast, single binary, same community as Tauri/Wails/Dioxus/Iced
3. **UI-TARS** — purpose-built GUI model, not a general-purpose LLM doing OCR
4. **Cache** — second run is free (zero inference cost)
5. **Local-first roadmap** — the only path to truly free testing at scale
6. **Plain English** — no selectors, no page objects, no framework-specific DSL

No existing tool combines all six. Most have zero or one.
