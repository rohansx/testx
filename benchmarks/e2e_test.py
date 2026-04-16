#!/usr/bin/env python3
"""
testx E2E test runner — UI-TARS (OpenRouter) + Playwright.
The real deal: screenshot → infer → act → repeat.
"""

import base64
import json
import os
import re
import time
from pathlib import Path

import requests
from playwright.sync_api import sync_playwright

API_KEY = os.environ.get("OPENROUTER_API_KEY", "")
API_URL = "https://openrouter.ai/api/v1/chat/completions"
MODEL = "bytedance/ui-tars-1.5-7b"
SCREENSHOT_DIR = Path("/tmp/testx_run")


def ask_uitars(screenshot_png: bytes, instruction: str) -> dict:
    """Send screenshot + instruction to UI-TARS, get action coordinates."""
    b64 = base64.b64encode(screenshot_png).decode()

    # Determine what kind of action this is
    if any(kw in instruction.lower() for kw in ["click", "press", "tap", "select"]):
        prompt = f"What is the bounding box of {instruction.replace('click ', '').replace('click on ', '')}?"
    elif any(kw in instruction.lower() for kw in ["type", "enter", "input", "fill"]):
        # Extract the target element
        # "enter admin in the username field" → find "the username field"
        prompt = f"What is the bounding box of {extract_target(instruction)}?"
    elif any(kw in instruction.lower() for kw in ["verify", "check", "assert", "see", "confirm"]):
        prompt = f"Can you see {extract_target(instruction)} in this screenshot? Answer yes or no, then describe what you see."
    else:
        prompt = f"What is the bounding box of {instruction}?"

    resp = requests.post(API_URL,
        headers={"Authorization": f"Bearer {API_KEY}", "Content-Type": "application/json"},
        json={
            "model": MODEL,
            "messages": [{"role": "user", "content": [
                {"type": "image_url", "image_url": {"url": f"data:image/png;base64,{b64}"}},
                {"type": "text", "text": prompt},
            ]}],
            "temperature": 0.1,
            "max_tokens": 150,
        },
        timeout=60,
    )
    resp.raise_for_status()
    data = resp.json()
    content = data["choices"][0]["message"]["content"]
    usage = data.get("usage", {})
    cost = (usage.get("prompt_tokens", 0) * 0.10 + usage.get("completion_tokens", 0) * 0.20) / 1_000_000

    coords = parse_coords(content)
    return {"response": content, "coords": coords, "cost": cost, "prompt": prompt}


def extract_target(instruction: str) -> str:
    """Extract the target element from an instruction like 'enter admin in the username field'."""
    # Match "in the X" or "in X" or "into the X"
    m = re.search(r'(?:in|into)\s+(?:the\s+)?(.+?)(?:\s+field|\s+input|\s+box)?$', instruction, re.I)
    if m:
        return "the " + m.group(1).strip() + " field"
    return instruction


def extract_text_to_type(instruction: str) -> str:
    """Extract the text to type from instructions like 'enter admin in the username field' or 'type "admin"'."""
    # Match quoted text
    m = re.search(r'["\'](.+?)["\']', instruction)
    if m:
        return m.group(1)
    # Match 'enter X in' or 'type X in'
    m = re.search(r'(?:enter|type|input|fill)\s+(\S+)\s+(?:in|into)', instruction, re.I)
    if m:
        return m.group(1)
    # Match 'enter X' at end
    m = re.search(r'(?:enter|type|input|fill)\s+(.+?)$', instruction, re.I)
    if m:
        return m.group(1).strip()
    return instruction


def parse_coords(text: str) -> tuple[int, int] | None:
    m = re.search(r'\((\d+)\s*,\s*(\d+)\)', text)
    if m:
        return int(m.group(1)), int(m.group(2))
    return None


def run_test(url: str, steps: list[str]):
    SCREENSHOT_DIR.mkdir(exist_ok=True)
    total_cost = 0.0

    print("=" * 65)
    print(f"  testx E2E run")
    print(f"  URL: {url}")
    print(f"  Steps: {len(steps)}")
    print("=" * 65)

    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True)
        page = browser.new_page(viewport={"width": 1280, "height": 720})

        # Navigate to starting URL
        print(f"\n  [0] Navigating to {url}...")
        page.goto(url, timeout=15000, wait_until="domcontentloaded")
        page.wait_for_timeout(2000)

        for i, step in enumerate(steps, 1):
            print(f"\n  [{i}] {step}")

            # Take screenshot
            ss_path = SCREENSHOT_DIR / f"step_{i:02d}_before.png"
            screenshot = page.screenshot()
            with open(ss_path, "wb") as f:
                f.write(screenshot)

            step_lower = step.lower().strip()

            # Handle navigation
            if step_lower.startswith(("go to ", "navigate to ", "open ", "visit ")):
                target = step.split(" ", 2)[-1].strip().strip('"')
                if not target.startswith("http"):
                    target = f"https://{target}"
                page.goto(target, timeout=15000, wait_until="domcontentloaded")
                page.wait_for_timeout(2000)
                print(f"       => Navigated to {target}")
                continue

            # Handle verify/assert
            if any(step_lower.startswith(kw) for kw in ["verify", "check", "assert", "confirm"]):
                result = ask_uitars(screenshot, step)
                total_cost += result["cost"]
                print(f"       => Model says: {result['response'][:100]}")
                if "yes" in result["response"].lower():
                    print(f"       => PASS")
                else:
                    print(f"       => FAIL (element not found)")
                continue

            # Handle type/enter
            if any(kw in step_lower for kw in ["type ", "enter ", "input ", "fill "]):
                text_to_type = extract_text_to_type(step)
                result = ask_uitars(screenshot, step)
                total_cost += result["cost"]

                if result["coords"]:
                    x, y = result["coords"]
                    print(f"       => Found target at ({x}, {y}), typing '{text_to_type}'")
                    page.mouse.click(x, y)
                    page.wait_for_timeout(300)
                    # Clear any existing text
                    page.keyboard.press("Control+a")
                    page.keyboard.type(text_to_type, delay=30)
                    page.wait_for_timeout(500)
                else:
                    print(f"       => FAIL: couldn't locate element. Raw: {result['response'][:80]}")
                continue

            # Handle click (default)
            result = ask_uitars(screenshot, step)
            total_cost += result["cost"]

            if result["coords"]:
                x, y = result["coords"]
                print(f"       => Clicking at ({x}, {y})")
                page.mouse.click(x, y)
                page.wait_for_timeout(2000)

                # Screenshot after action
                after_ss = page.screenshot()
                after_path = SCREENSHOT_DIR / f"step_{i:02d}_after.png"
                with open(after_path, "wb") as f:
                    f.write(after_ss)
                print(f"       => Page title: {page.title()}")
                print(f"       => URL: {page.url}")
            else:
                print(f"       => FAIL: no coords. Raw: {result['response'][:80]}")

        # Final screenshot
        final_ss = page.screenshot()
        final_path = SCREENSHOT_DIR / "final.png"
        with open(final_path, "wb") as f:
            f.write(final_ss)

        browser.close()

    print(f"\n{'=' * 65}")
    print(f"  Done! Total API cost: ${total_cost:.6f}")
    print(f"  Screenshots saved to {SCREENSHOT_DIR}")
    print(f"{'=' * 65}")


if __name__ == "__main__":
    steps = [
        'enter admin in the username field',
        'enter admin in the password field',
        'click the Sign In button',
        'verify the DAGs page or dashboard is visible',
        'click on DAGs in the navigation bar',
        'verify a list of DAGs is shown',
    ]

    run_test("http://localhost:8081/", steps)
