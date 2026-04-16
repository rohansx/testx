#!/usr/bin/env python3
"""Capture 10 benchmark screenshots for Phase 0 validation."""

import asyncio
import sys
from pathlib import Path

try:
    from playwright.async_api import async_playwright
except ImportError:
    print("Installing playwright...")
    import subprocess
    subprocess.run([sys.executable, "-m", "pip", "install", "playwright"], check=True)
    subprocess.run([sys.executable, "-m", "playwright", "install", "chromium"], check=True)
    from playwright.async_api import async_playwright

SCREENSHOT_DIR = Path(__file__).parent / "screenshots"

# Test cases: (filename, url, viewport_width, viewport_height, wait_for_selector_or_delay)
CASES = [
    ("01_google.png", "https://www.google.com", 1280, 720, "textarea, input[name='q']"),
    ("02_github_login.png", "https://github.com/login", 1280, 720, "input#login_field"),
    ("03_dashboard.png", "https://app.supabase.com/sign-in", 1280, 720, None),  # complex dashboard-like UI
    ("04_ecommerce.png", "https://www.amazon.com/dp/B0D1XD1ZV3", 1280, 720, None),  # product page
    ("05_form.png", "https://httpbin.org/forms/post", 1280, 720, None),  # multi-input form
    ("06_modal.png", "https://getbootstrap.com/docs/5.3/components/modal/#live-demo", 1280, 720, None),
    ("07_dropdown.png", "https://getbootstrap.com/docs/5.3/components/dropdowns/", 1280, 720, None),
    ("08_dark_theme.png", "https://github.com", 1280, 720, None),  # dark theme if user has it
    ("09_data_table.png", "https://datatables.net/examples/basic_init/zero_configuration.html", 1280, 720, None),
    ("10_mobile.png", "https://github.com", 375, 812, None),  # mobile viewport
]


async def capture():
    SCREENSHOT_DIR.mkdir(exist_ok=True)

    async with async_playwright() as p:
        browser = await p.chromium.launch(headless=True)

        for filename, url, width, height, wait_sel in CASES:
            filepath = SCREENSHOT_DIR / filename
            if filepath.exists():
                print(f"  SKIP {filename} (already exists)")
                continue

            print(f"  Capturing {filename} from {url}...")
            try:
                context = await browser.new_context(
                    viewport={"width": width, "height": height},
                    color_scheme="dark" if "08_" in filename else "light",
                )
                page = await context.new_page()
                await page.goto(url, timeout=15000, wait_until="domcontentloaded")

                if wait_sel:
                    try:
                        await page.wait_for_selector(wait_sel, timeout=5000)
                    except Exception:
                        pass

                # Extra wait for JS rendering
                await page.wait_for_timeout(2000)
                await page.screenshot(path=str(filepath), full_page=False)
                await context.close()
                print(f"  OK {filename}")
            except Exception as e:
                print(f"  FAIL {filename}: {e}")

        await browser.close()

    print(f"\nScreenshots saved to {SCREENSHOT_DIR}")


if __name__ == "__main__":
    asyncio.run(capture())
