"""Full-page screenshots of both pages of the built site (French at the root, English in en/),
and a check that no width scrolls sideways.

Usage: python3 site/tools/screenshots.py <url> <output folder>
Needs Playwright (site/tools/requirements.txt) and an installed Google Chrome.
"""

import sys
from pathlib import Path

from playwright.sync_api import sync_playwright

SHOTS = {"1440": (1440, 900), "390": (390, 844)}
WIDTHS = (360, 390, 768, 1024, 1440, 1920, 2560)


def main():
    base, out = sys.argv[1].rstrip("/") + "/", Path(sys.argv[2])
    pages = {"fr": base, "en": base + "en/"}
    out.mkdir(parents=True, exist_ok=True)
    failures = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="chrome")
        for (lang, url), scheme in [(page, scheme) for page in pages.items() for scheme in ("dark", "light")]:
            for label, (width, height) in SHOTS.items():
                page = browser.new_page(viewport={"width": width, "height": height}, color_scheme=scheme)
                page.goto(url, wait_until="networkidle")
                # Lazy pictures load only near the viewport: load them all for the full page.
                page.evaluate("document.querySelectorAll('img[loading=lazy]').forEach(i => i.loading = 'eager')")
                page.wait_for_load_state("networkidle")
                page.evaluate("document.fonts.ready.then(() => true)")
                name = f"site-{lang}-{label}-{scheme}.jpg"
                page.screenshot(path=str(out / name), full_page=True, type="jpeg", quality=85)
                page.close()
            for width in WIDTHS:
                page = browser.new_page(viewport={"width": width, "height": 900}, color_scheme=scheme)
                page.goto(url, wait_until="networkidle")
                overflow = page.evaluate("document.documentElement.scrollWidth - window.innerWidth")
                if overflow > 0:
                    failures.append(f"{lang}, {width} px, {scheme}: {overflow} px of sideways scrolling")
                page.close()
        browser.close()
    if failures:
        print("\n".join(failures), file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
