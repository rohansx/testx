#!/usr/bin/env python3
"""
Phase 0 Validation Benchmark — UI-TARS element detection accuracy.

Usage:
    python3 benchmarks/run_benchmark.py [--model ui-tars-1.5-7b] [--ollama-url http://localhost:11434]
"""

import argparse
import base64
import json
import subprocess
import time
from pathlib import Path

import requests

SCREENSHOT_DIR = Path(__file__).parent / "screenshots"

# (filename, element_to_find, difficulty)
TEST_CASES = [
    ("01_google.png", "the search bar / search input field", "easy"),
    ("02_github_login.png", "the Sign in button (green button)", "easy"),
    ("02_github_login.png", "the username or email input field", "easy"),
    ("03_dashboard.png", "the email input field", "medium"),
    ("04_ecommerce.png", "the add to cart button", "medium"),
    ("05_form.png", "the email input field", "medium"),
    ("06_modal.png", "the Launch demo modal button", "medium"),
    ("07_dropdown.png", "a dropdown toggle button", "medium"),
    ("08_dark_theme.png", "the Sign up button", "easy"),
    ("09_data_table.png", "the Next page button", "medium"),
    ("10_mobile.png", "the hamburger/menu icon (three lines)", "hard"),
]


def get_vram_info() -> dict:
    """Get current GPU VRAM usage via nvidia-smi."""
    try:
        out = subprocess.check_output(
            ["nvidia-smi", "--query-gpu=memory.used,memory.free,memory.total",
             "--format=csv,noheader,nounits"],
            text=True,
        ).strip()
        used, free, total = [int(x.strip()) for x in out.split(",")]
        return {"used_mib": used, "free_mib": free, "total_mib": total}
    except Exception:
        return {"used_mib": 0, "free_mib": 0, "total_mib": 0}


def query_ollama(ollama_url: str, model: str, image_path: Path, prompt: str) -> dict:
    """Send an image + prompt to ollama and return the response with timing."""
    with open(image_path, "rb") as f:
        b64_img = base64.b64encode(f.read()).decode()

    payload = {
        "model": model,
        "prompt": prompt,
        "images": [b64_img],
        "stream": False,
        "options": {"temperature": 0.1, "num_ctx": 4096},
    }

    start = time.monotonic()
    resp = requests.post(f"{ollama_url}/api/generate", json=payload, timeout=300)
    elapsed = time.monotonic() - start

    resp.raise_for_status()
    data = resp.json()

    eval_count = data.get("eval_count", 0)
    eval_duration_ns = data.get("eval_duration", 0)
    tps = (eval_count / (eval_duration_ns / 1e9)) if eval_duration_ns > 0 else 0

    return {
        "response": data.get("response", ""),
        "elapsed_sec": round(elapsed, 2),
        "tokens_per_sec": round(tps, 1),
        "eval_tokens": eval_count,
        "prompt_eval_count": data.get("prompt_eval_count", 0),
    }


def run_benchmark(ollama_url: str, model: str) -> None:
    print("=" * 60)
    print("  testx Phase 0 — UI-TARS Element Detection Benchmark")
    print("=" * 60)

    # Pre-flight: VRAM baseline
    vram_before = get_vram_info()
    print(f"\nGPU VRAM before: {vram_before['used_mib']} / {vram_before['total_mib']} MiB used")

    # Warm up model (forces load into VRAM)
    print(f"\nWarming up model '{model}'...")
    try:
        warmup = requests.post(
            f"{ollama_url}/api/generate",
            json={"model": model, "prompt": "Hello", "stream": False},
            timeout=120,
        )
        warmup.raise_for_status()
        print("  Model loaded OK")
    except Exception as e:
        print(f"  FATAL: Cannot reach ollama or load model: {e}")
        return

    vram_after_load = get_vram_info()
    vram_model = vram_after_load["used_mib"] - vram_before["used_mib"]
    print(f"  VRAM after load: {vram_after_load['used_mib']} / {vram_after_load['total_mib']} MiB")
    print(f"  Model VRAM footprint: ~{vram_model} MiB")

    # Run test cases
    print(f"\nRunning {len(TEST_CASES)} test cases...\n")

    prompt_template = (
        "You are a QA testing agent. Given this screenshot, locate the element "
        "described below and return its bounding box coordinates.\n\n"
        "Element: \"{element}\"\n\n"
        "Return ONLY a JSON object: {{\"x\": <center_x_pixel>, \"y\": <center_y_pixel>, "
        "\"description\": \"<what you found>\"}}\n"
        "The screenshot is 1280x720 pixels (or 375x812 for mobile). "
        "Return pixel coordinates, not normalized."
    )

    results = []
    for i, (filename, element, difficulty) in enumerate(TEST_CASES, 1):
        img_path = SCREENSHOT_DIR / filename
        if not img_path.exists():
            print(f"  [{i:2d}] SKIP — {filename} not found")
            results.append({"status": "skip", "file": filename, "element": element})
            continue

        print(f"  [{i:2d}] {filename} | \"{element}\" [{difficulty}]")

        prompt = prompt_template.format(element=element)
        try:
            result = query_ollama(ollama_url, model, img_path, prompt)
            resp_text = result["response"].strip()

            # Try to extract JSON from response
            has_coords = False
            try:
                # Handle cases where model wraps JSON in markdown
                clean = resp_text
                if "```" in clean:
                    clean = clean.split("```")[1]
                    if clean.startswith("json"):
                        clean = clean[4:]
                parsed = json.loads(clean.strip())
                has_coords = "x" in parsed and "y" in parsed
                coords_str = f"({parsed.get('x')}, {parsed.get('y')})"
                desc = parsed.get("description", "")
            except (json.JSONDecodeError, IndexError):
                coords_str = "?"
                desc = resp_text[:80]

            status = "HAS_COORDS" if has_coords else "NO_COORDS"
            print(f"       {status} | {coords_str} | {result['elapsed_sec']}s | {result['tokens_per_sec']} tok/s")
            if desc:
                print(f"       desc: {desc[:100]}")

            results.append({
                "status": status,
                "file": filename,
                "element": element,
                "difficulty": difficulty,
                "response": resp_text[:200],
                "coords": coords_str,
                "elapsed_sec": result["elapsed_sec"],
                "tokens_per_sec": result["tokens_per_sec"],
                "has_coords": has_coords,
            })

        except Exception as e:
            print(f"       ERROR: {e}")
            results.append({"status": "error", "file": filename, "element": element, "error": str(e)})

    # Summary
    print("\n" + "=" * 60)
    print("  Summary")
    print("=" * 60)

    vram_final = get_vram_info()
    has_coords_count = sum(1 for r in results if r.get("has_coords"))
    no_coords_count = sum(1 for r in results if r.get("status") == "NO_COORDS")
    error_count = sum(1 for r in results if r.get("status") == "error")
    skip_count = sum(1 for r in results if r.get("status") == "skip")
    total_run = len(results) - skip_count

    avg_tps = 0
    tps_values = [r["tokens_per_sec"] for r in results if "tokens_per_sec" in r]
    if tps_values:
        avg_tps = sum(tps_values) / len(tps_values)

    avg_time = 0
    time_values = [r["elapsed_sec"] for r in results if "elapsed_sec" in r]
    if time_values:
        avg_time = sum(time_values) / len(time_values)

    print(f"\n  Model:          {model}")
    print(f"  GPU VRAM:       {vram_final['used_mib']} / {vram_final['total_mib']} MiB")
    print(f"  Model footprint: ~{vram_model} MiB")
    print(f"  Avg tok/s:      {avg_tps:.1f}")
    print(f"  Avg latency:    {avg_time:.1f}s per query")
    print(f"\n  Results ({total_run} run):")
    print(f"    HAS_COORDS: {has_coords_count}")
    print(f"    NO_COORDS:  {no_coords_count}")
    print(f"    ERROR:      {error_count}")
    print(f"    SKIP:       {skip_count}")
    print(f"\n  NOTE: HAS_COORDS means the model returned coordinate-like output.")
    print(f"  Manual review needed to verify coordinates are actually correct.")
    print(f"  Threshold: 7/10 correct for obvious elements (buttons, inputs)")

    # Save results
    results_file = Path(__file__).parent / "results.json"
    with open(results_file, "w") as f:
        json.dump({
            "model": model,
            "gpu": subprocess.check_output(
                ["nvidia-smi", "--query-gpu=name", "--format=csv,noheader"], text=True
            ).strip(),
            "vram_model_mib": vram_model,
            "avg_tokens_per_sec": round(avg_tps, 1),
            "avg_latency_sec": round(avg_time, 1),
            "results": results,
        }, f, indent=2)
    print(f"\n  Results saved to {results_file}")
    print("=" * 60)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="testx Phase 0 benchmark")
    parser.add_argument("--model", default="ui-tars-1.5-7b", help="Ollama model name")
    parser.add_argument("--ollama-url", default="http://localhost:11434", help="Ollama API URL")
    args = parser.parse_args()

    run_benchmark(args.ollama_url, args.model)
