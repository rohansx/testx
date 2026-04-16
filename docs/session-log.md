# Session Log — 2025-04-14

## What we did (chronological)

### 1. Project setup
- Created `~/Desktop/projx/testx/` project directory
- Initialized git repo and Rust project (`cargo init`)
- Set up directory structure: `src/`, `benchmarks/`, `scripts/`, `models/`, `tests/`, `docs/`

### 2. Model research
- Researched UI-TARS 1.5 7B availability:
  - Not in official ollama library
  - Community upload exists at `0000/ui-tars-1.5-7b` (but FP16, 15GB — too large)
  - GGUF quants available on HuggingFace from mradermacher, adriabama06, Mungert
  - `adriabama06/UI-TARS-1.5-7B-Q4_K_M-GGUF` chosen (includes mmproj)
- Identified fallback models: Qwen2.5-VL 7B, Moondream 2, Gemma 3 4B

### 3. Model download
- Downloaded Q4_K_M GGUF (4.47GB) via curl with resume
- Downloaded mmproj vision projector (1.29GB) via huggingface-cli
- Download issues: HF CLI kept dying due to lock contention, switched to nohup curl
- Installed `hf_transfer` for faster downloads (Rust-based multi-connection)
- Final speed: ~12MB/s via curl

### 4. Benchmark screenshots
- Installed Playwright + Chromium
- Captured 10 screenshots of real web pages:
  1. Google homepage
  2. GitHub login
  3. Supabase sign-in
  4. Amazon product page
  5. httpbin form
  6. Bootstrap modal page
  7. Bootstrap dropdown page
  8. GitHub (dark theme)
  9. DataTables pagination
  10. GitHub (mobile viewport 375x812)

### 5. Rust CLI scaffold (Phase 1)
- Wrote all 6 source files:
  - `main.rs` — CLI with clap (run + cache subcommands)
  - `config.rs` — env-based configuration
  - `inference.rs` — ollama API client with base64 image encoding
  - `playwright.rs` — browser control via Node.js subprocess
  - `cache.rs` — SQLite action cache with schema, lookup, store, stats, clear
  - `runner.rs` — test orchestration loop with step parsing
- Build: **0 errors, 2 warnings**
- Tests: **3/3 pass** (parse_inline_steps, extract_navigation_url, extract_json)

### 6. Local GPU attempt (FAILED)
- Imported both GGUF files into ollama using `FROM .` directory approach
  - ollama auto-detected the mmproj file alongside the main weights
  - Model listed as 6.0GB in ollama
- Attempted to load with `ollama run ui-tars-1.5-7b "hello"`
  - **OOM: llama runner process terminated**
  - GPU: 6141 MiB total, only 4245 MiB free (desktop compositor uses ~1.5GB)
  - Model needs ~5.76GB (4.47GB weights + 1.29GB projector)
- Tried reducing context to 2048, setting OLLAMA_MAX_VRAM — still OOM
- Conclusion: 6GB VRAM is not enough for UI-TARS 7B with vision

### 7. OpenRouter pivot
- Discovered UI-TARS 1.5 7B available on OpenRouter: `bytedance/ui-tars-1.5-7b`
- Pricing: $0.10/M input, $0.20/M output (~$0.00012 per query)

### 8. Phase 0 benchmark (OpenRouter)

**First attempt — wrong prompt format:**
- Used JSON-response prompts, got 0/11 parseable results
- But model WAS detecting elements — just returning malformed JSON

**Discovery — UI-TARS native format:**
- Tested 3 prompt styles on GitHub login screenshot
- Found that `"What is the bounding box of <element>?"` returns clean `(x, y)` tuples
- Consistent: (643, 347) for Sign In button across all prompt variants

**Second attempt — correct format:**
- 11/11 PASS, 100% accuracy
- All elements correctly located across easy/medium/hard difficulty
- Avg latency: 1.3s, total cost: $0.001296

### 9. Real E2E test (Airflow)
- Built `e2e_test.py` — full Playwright + UI-TARS integration
- Tested against local Apache Airflow at `localhost:8081`
- Steps: login (admin/admin) → verify dashboard → navigate DAGs → verify list
- **6/6 steps passed**
- Total cost: $0.000795
- Screenshots captured at each step as proof

### 10. Strategic decision
- **Dropped local-first positioning** — 6GB VRAM insufficient
- **Adopted API-first approach** — OpenRouter default, local opt-in
- New pitch: "cheapest AI test runner" not "local AI test runner"
- Local model support planned as Phase 3 feature for 8GB+ VRAM users

## Files created

```
testx/
├── Cargo.toml                          # Rust project config
├── Cargo.lock
├── .gitignore                          # excludes models, screenshots, db
├── src/
│   ├── main.rs                         # CLI entry point
│   ├── config.rs                       # Configuration
│   ├── inference.rs                    # Vision model API client
│   ├── playwright.rs                   # Browser control
│   ├── cache.rs                        # SQLite cache
│   └── runner.rs                       # Test orchestration
├── benchmarks/
│   ├── screenshots/                    # 10 benchmark screenshots
│   ├── run_openrouter_benchmark.py     # Accuracy benchmark
│   ├── e2e_test.py                     # Real E2E test runner
│   ├── capture_screenshots.py          # Screenshot utility
│   ├── run_benchmark.py                # Local ollama benchmark (unused)
│   ├── phase0_benchmark.sh             # Bash benchmark (unused)
│   ├── quick_test.sh                   # Quick smoke test (unused)
│   └── openrouter_results.json         # Benchmark results
├── scripts/
│   └── setup_model.sh                  # Local model import
├── models/
│   ├── Modelfile                       # ollama model definition
│   ├── ui-tars-1.5-7b-q4_k_m.gguf    # 4.47GB (gitignored)
│   └── mmproj-*.gguf                   # 1.29GB (gitignored)
├── tests/
│   └── example_login.txt               # Sample test file
└── docs/
    ├── phase0-validation.md            # Validation results
    ├── architecture.md                 # System architecture
    └── session-log.md                  # This file
```

## Key numbers

| Metric | Value |
|--------|-------|
| Element detection accuracy | 11/11 (100%) |
| E2E test pass rate | 6/6 (100%) |
| Cost per inference query | ~$0.00012 |
| Cost per full test run (6 steps) | $0.0008 |
| Avg latency per query | 1.3s |
| Rust build | 0 errors, 2 warnings |
| Unit tests | 3/3 pass |

## Next steps (Phase 1 MVP)

1. Wire OpenRouter into Rust `inference.rs` (currently points to ollama)
2. Implement persistent browser session in `playwright.rs` (not spawn-per-action)
3. Multi-provider system: `--provider openrouter|ollama|local`
4. Test file runner: `testx run -f tests/login.txt`
5. Cache integration in the live runner
6. `cargo install testx` — make it installable
7. README with demo GIF

---

# Session Log — 2026-04-16

## What we did

### 11. Competitive landscape research

Researched the AI testing tool landscape to find testx's positioning:

**Web AI testing (crowded):**
- Shortest (Antiwork) — Claude Sonnet, $0.01-0.10/test, open source
- Momentic — GPT-4V, SaaS
- Octomind — proprietary AI, SaaS
- Skyvern — GPT-4V/Claude, open source
- QA Wolf — human + AI service, $4k+/month

**Mobile AI testing (sparse):**
- Maestro — deterministic YAML, MaestroGPT for generation only
- Arbigent — Android only, GPT-4V/Gemini
- AppAgent (Tencent) — research prototype, stale

**Desktop / Tauri AI testing: NOBODY.**

Every existing tool requires cloud LLM API keys. No tool offers local-first. No tool targets Tauri.

### 12. Tauri testing gap discovery

The macOS gap is critical:
- Tauri's official `tauri-driver` wraps native WebDriver servers
- macOS has NO WKWebView WebDriver from Apple → `tauri-driver` doesn't work on Mac
- Most Tauri devs are on Mac
- Two small projects trying to fill the gap:
  - `danielraffel/tauri-webdriver` (14 stars) — embeds W3C WebDriver in Tauri app
  - `Choochmeque/tauri-plugin-webdriver` (11 stars) — same idea, claims 5-platform support

**Key insight**: testx's screenshot + UI-TARS approach bypasses the macOS gap entirely. No WebDriver needed — just take a screenshot and ask the vision model where elements are.

### 13. Strategic decision: Tauri as Phase 2 differentiator

- Tauri is Rust (same community as testx)
- UI-TARS works on desktop screenshots (proven on OSWorld benchmark)
- Zero competition in the Tauri AI testing space
- The "no API keys" pitch resonates harder with Tauri devs (they chose Rust to avoid bloat)

**New positioning**: "AI QA agent for web apps and Tauri desktop apps. First-class macOS support."

### 14. Created phased roadmap

See `docs/roadmap.md` for the full plan:
- Phase 0 (DONE): Validation — UI-TARS accuracy + E2E proof
- Phase 1 (CURRENT): Web MVP — wire up Rust CLI, ship `testx run`
- Phase 2: Tauri desktop app support — the differentiator
- Phase 3: Local-first inference — no API keys, runs offline
- Phase 4: Mobile + Electron + cross-platform

### 15. Updated architecture

Added `TestDriver` trait design to `docs/architecture.md`:
- WebDriver (Playwright) -> Phase 1
- DesktopDriver (screenshot + platform input) -> Phase 2
- MobileDriver -> Phase 4

### 16. Broadened from "Tauri testing" to "any desktop app testing"

Key realization: the screenshot + vision model approach is framework-agnostic. Not just Tauri — works on:
- **WebView-based**: Tauri, Wails, Neutralinojs, PyWebView, Dioxus (all share same engines)
- **Chromium-based**: Electron, NW.js, CEF (100M+ installs)
- **Custom renderer**: Flutter Desktop, Compose Multiplatform, Iced, egui, Avalonia, Slint
- **Native**: Qt, GTK, SwiftUI, WinUI

Critical finding: 5 WebView frameworks (Tauri, Wails, Neutralinojs, PyWebView, Dioxus) share the exact same engines per platform:
- Linux: WebKitGTK
- Windows: WebView2 (Chromium)
- macOS: WKWebView (WebKit) — ALL have the same macOS testing gap

No existing AI testing tool covers desktop apps. testx's vision-first approach is the only one that works across all frameworks because it only needs screenshots — no DOM, no selectors, no framework plugins.

Updated `docs/roadmap.md` with:
- Full desktop framework landscape (15+ frameworks mapped)
- Phase 2 renamed from "Tauri Desktop App Support" to "Desktop App Testing"
- DesktopDriver replaces TauriDriver (framework-agnostic)
- PlatformInput trait for cross-platform input injection
- Validation targets across Tauri, Wails, Electron, Flutter, and native apps
