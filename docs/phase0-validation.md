# Phase 0 — Validation Results

> Date: 2025-04-14
> GPU: NVIDIA GeForce RTX 4050 Laptop GPU (6141 MiB)

## Goal

Answer one question: **Can UI-TARS 7B accurately detect web UI elements from screenshots?**

## Model

- **UI-TARS 1.5 7B** by ByteDance (`bytedance/ui-tars-1.5-7b`)
- Architecture: ViT (vision encoder) + mmproj (multimodal projector) + Qwen2-7B (language model)
- All three components are a single model — one API call, screenshot in, coordinates out
- Tested via OpenRouter API (not local GPU — see Local GPU section below)

## Benchmark: Element Detection (11 tests)

Sent 10 screenshots of real web pages to UI-TARS with prompts like:
`"What is the bounding box of the Sign in button?"`

Model returns coordinates as `(x, y)` tuples.

| # | Screenshot | Element | Coords | Difficulty | Result |
|---|-----------|---------|--------|------------|--------|
| 1 | Google homepage | search bar | (636, 275) | easy | PASS |
| 2 | GitHub login | Sign in button | (643, 347) | easy | PASS |
| 3 | GitHub login | email input | (658, 209) | easy | PASS |
| 4 | Supabase sign-in | email input | (251, 413) | medium | PASS |
| 5 | Amazon product | add to cart | (1130, 568) | medium | PASS |
| 6 | httpbin form | text input | (210, 25) | medium | PASS |
| 7 | Bootstrap modal | launch button | (370, 236) | medium | PASS |
| 8 | Bootstrap dropdown | toggle button | (1123, 372) | medium | PASS |
| 9 | GitHub dark theme | Sign up button | (1218, 36) | easy | PASS |
| 10 | DataTables | Next pagination | (1093, 541) | medium | PASS |
| 11 | Mobile viewport | hamburger menu | (28, 31) | hard | PASS |

**Result: 11/11 PASS (100%). Threshold was 7/10.**

- Avg latency: 1.3s per query
- Total cost: $0.001296 (one tenth of a cent)

## E2E Test: Airflow Login (6 steps)

Ran a real end-to-end test against a local Apache Airflow instance at `localhost:8081`:

```
Steps:
1. enter admin in the username field
2. enter admin in the password field
3. click the Sign In button
4. verify the DAGs page or dashboard is visible
5. click on DAGs in the navigation bar
6. verify a list of DAGs is shown
```

| Step | Action | UI-TARS Coords | Result |
|------|--------|---------------|--------|
| 1 | Type "admin" in username | (650, 275) | OK — typed correctly |
| 2 | Type "admin" in password | (653, 336) | OK — typed correctly |
| 3 | Click Sign In | (644, 390) | OK — logged in, landed on DAGs page |
| 4 | Verify dashboard | — | PASS — "Yes, the screenshot shows the DAGs page" |
| 5 | Click DAGs nav | (181, 30) | OK — navigated |
| 6 | Verify DAG list | — | PASS — "Yes... a list of Directed Acyclic Graphs" |

**Result: 6/6 PASS. Full login + navigation + verification.**

- Total cost: $0.000795
- Screenshots saved in `/tmp/testx_run/`

## Local GPU Attempt

Attempted to run UI-TARS locally on RTX 4050 (6GB VRAM):

- Downloaded UI-TARS 1.5 7B Q4_K_M GGUF (4.47 GB)
- Downloaded mmproj vision projector (1.29 GB)
- Imported into ollama via directory-based Modelfile (`FROM .`)
- **Failed: OOM.** Model weights (4.47GB) + projector (1.29GB) = 5.76GB. Only 4.2GB VRAM free (desktop compositor uses ~1.5GB).
- The llama runner process terminates immediately on load.

### Local GPU Requirements

To run UI-TARS 1.5 7B locally:

| Quantization | Weights | + mmproj | + KV cache | Total VRAM needed |
|-------------|---------|----------|-----------|-------------------|
| Q4_K_M | 4.47 GB | 1.29 GB | ~0.3 GB | ~6.1 GB |
| Q3_K_M | ~3.7 GB | 1.29 GB | ~0.3 GB | ~5.3 GB |
| Q8_0 | ~7.5 GB | 1.29 GB | ~0.5 GB | ~9.3 GB |

**Minimum: 8GB VRAM** (with headroom). 6GB is not enough unless running headless without a desktop compositor.

### Alternative Local Models

| Model | Params | VRAM needed | UI detection quality |
|-------|--------|-------------|---------------------|
| UI-TARS 1.5 7B Q4 | 7B | ~6GB min | Best (purpose-built for GUI) |
| Qwen2.5-VL 7B | 7B | ~6GB | Good (strong OCR/UI) |
| Moondream 2 | 1.9B | ~2GB | Decent (lightweight) |
| Gemma 3 4B | 4B | ~3GB | Moderate (general multimodal) |

## Decision

**Go API-first.** Ship with OpenRouter as default provider. Local model support is opt-in for users with 8GB+ VRAM.

The pitch shifts from "zero API keys" to "cheapest AI test runner that exists" ($0.001 per test run, cached reruns are free).

## Key Technical Findings

1. **UI-TARS returns `(x, y)` tuples**, not JSON. Prompt format: `"What is the bounding box of <element>?"` → `"(643, 347)"`
2. **The model is one unit** — ViT + mmproj + Qwen2 are fine-tuned together. No model chaining needed.
3. **Caching works** — same page + same step = same coordinates. Cache invalidation triggers when URL or a11y fingerprint changes.
4. **Playwright headless** works for screenshots + actions. Node.js subprocess from Rust is the MVP approach.
5. **OpenRouter pricing**: $0.10/M input, $0.20/M output tokens. A screenshot + prompt is ~1200 input tokens.
