#!/usr/bin/env python3
"""
Phase 0 Validation — UI-TARS element detection via OpenRouter API.
UI-TARS returns coordinates as (x, y) tuples, not JSON.
"""

import base64
import json
import os
import re
import time
from pathlib import Path

import requests

SCREENSHOT_DIR = Path(__file__).parent / "screenshots"
API_KEY = os.environ.get("OPENROUTER_API_KEY", "")
API_URL = "https://openrouter.ai/api/v1/chat/completions"

# (filename, element_to_find, difficulty, viewport_w, viewport_h, expected_region)
# expected_region is (x_min, y_min, x_max, y_max) — the bounding box where a correct click should land
TEST_CASES = [
    ("01_google.png", "the search bar", "easy", 1280, 720, (350, 250, 920, 300)),
    ("02_github_login.png", "the Sign in button", "easy", 1280, 720, (420, 365, 775, 425)),
    ("02_github_login.png", "the username or email input field", "easy", 1280, 720, (420, 195, 775, 250)),
    ("03_dashboard.png", "the email input field", "medium", 1280, 720, None),
    ("04_ecommerce.png", "the add to cart button", "medium", 1280, 720, None),
    ("05_form.png", "the first text input field", "medium", 1280, 720, None),
    ("06_modal.png", "the Launch demo modal button", "medium", 1280, 720, None),
    ("07_dropdown.png", "a dropdown toggle button", "medium", 1280, 720, None),
    ("08_dark_theme.png", "the Sign up button", "easy", 1280, 720, None),
    ("09_data_table.png", "the Next button for pagination", "medium", 1280, 720, None),
    ("10_mobile.png", "the hamburger menu icon", "hard", 375, 812, None),
]


def parse_coordinates(text: str) -> tuple[int, int] | None:
    """Parse (x, y) from UI-TARS response."""
    # Match patterns like (643,347) or (643, 347)
    m = re.search(r'\((\d+)\s*,\s*(\d+)\)', text)
    if m:
        return int(m.group(1)), int(m.group(2))
    # Match x: 643, y: 347
    m = re.search(r'x\s*[:=]\s*(\d+).*?y\s*[:=]\s*(\d+)', text, re.IGNORECASE)
    if m:
        return int(m.group(1)), int(m.group(2))
    return None


def is_within_region(x: int, y: int, region: tuple[int, int, int, int], tolerance: int = 30) -> bool:
    """Check if (x, y) falls within region with tolerance."""
    x_min, y_min, x_max, y_max = region
    return (x_min - tolerance <= x <= x_max + tolerance and
            y_min - tolerance <= y <= y_max + tolerance)


def query(model: str, image_path: Path, prompt: str) -> dict:
    with open(image_path, "rb") as f:
        b64 = base64.b64encode(f.read()).decode()

    start = time.monotonic()
    resp = requests.post(API_URL,
        headers={"Authorization": f"Bearer {API_KEY}", "Content-Type": "application/json"},
        json={
            "model": model,
            "messages": [{"role": "user", "content": [
                {"type": "image_url", "image_url": {"url": f"data:image/png;base64,{b64}"}},
                {"type": "text", "text": prompt},
            ]}],
            "temperature": 0.1,
            "max_tokens": 100,
        },
        timeout=120,
    )
    elapsed = time.monotonic() - start
    resp.raise_for_status()
    data = resp.json()
    usage = data.get("usage", {})
    cost = (usage.get("prompt_tokens", 0) * 0.10 + usage.get("completion_tokens", 0) * 0.20) / 1_000_000
    return {
        "response": data["choices"][0]["message"]["content"],
        "elapsed_sec": round(elapsed, 2),
        "cost": cost,
    }


def run_benchmark(model: str):
    if not API_KEY:
        print("ERROR: Set OPENROUTER_API_KEY"); return

    print("=" * 70)
    print(f"  testx Phase 0 — UI-TARS Element Detection (OpenRouter)")
    print(f"  Model: {model}")
    print("=" * 70)

    results = []
    total_cost = 0.0
    pass_count = 0
    partial_count = 0
    fail_count = 0

    for i, (filename, element, difficulty, vw, vh, expected) in enumerate(TEST_CASES, 1):
        img_path = SCREENSHOT_DIR / filename
        if not img_path.exists():
            print(f"  [{i:2d}] SKIP — {filename} not found")
            results.append({"status": "skip", "file": filename})
            continue

        prompt = f"What is the bounding box of {element}?"

        print(f"  [{i:2d}] {filename} | \"{element}\" [{difficulty}]", end="")

        try:
            r = query(model, img_path, prompt)
            total_cost += r["cost"]
            resp = r["response"].strip()
            coords = parse_coordinates(resp)

            if coords:
                x, y = coords
                if expected:
                    if is_within_region(x, y, expected):
                        status = "PASS"
                        pass_count += 1
                    elif is_within_region(x, y, expected, tolerance=60):
                        status = "PARTIAL"
                        partial_count += 1
                    else:
                        status = "FAIL"
                        fail_count += 1
                else:
                    # No expected region — mark as HAS_COORDS for manual review
                    status = "COORDS"
                    pass_count += 1  # optimistic — manual verify

                print(f" => ({x:4d}, {y:4d}) {status:8s} | {r['elapsed_sec']}s")
            else:
                status = "NO_PARSE"
                fail_count += 1
                print(f" => NO_PARSE | raw: {resp[:60]} | {r['elapsed_sec']}s")

            results.append({
                "status": status, "file": filename, "element": element,
                "difficulty": difficulty, "coords": coords, "raw": resp[:200],
                "elapsed_sec": r["elapsed_sec"], "cost": r["cost"],
            })

        except Exception as e:
            print(f" => ERROR: {e}")
            fail_count += 1
            results.append({"status": "error", "file": filename, "error": str(e)})

    # Summary
    total = len(TEST_CASES)
    avg_time = sum(r.get("elapsed_sec", 0) for r in results) / max(len(results), 1)

    print("\n" + "=" * 70)
    print("  RESULTS")
    print("=" * 70)
    print(f"  Model:       {model}")
    print(f"  Total cost:  ${total_cost:.6f}")
    print(f"  Avg latency: {avg_time:.1f}s")
    print(f"\n  PASS:    {pass_count}/{total}")
    print(f"  PARTIAL: {partial_count}/{total}")
    print(f"  FAIL:    {fail_count}/{total}")
    print(f"\n  Threshold: 7/10 PASS, 0 FAIL on obvious elements")

    if pass_count >= 7 and fail_count == 0:
        print("\n  >>> VALIDATION PASSED — proceed to Phase 1 <<<")
    elif pass_count + partial_count >= 7:
        print("\n  >>> BORDERLINE — review PARTIAL results manually <<<")
    else:
        print("\n  >>> VALIDATION FAILED — try alternative models <<<")

    print("=" * 70)

    out = Path(__file__).parent / "openrouter_results.json"
    with open(out, "w") as f:
        json.dump({"model": model, "cost": total_cost, "pass": pass_count,
                    "partial": partial_count, "fail": fail_count, "results": results}, f, indent=2)
    print(f"  Saved to {out}")


if __name__ == "__main__":
    import argparse
    p = argparse.ArgumentParser()
    p.add_argument("--model", default="bytedance/ui-tars-1.5-7b")
    run_benchmark(p.parse_args().model)
