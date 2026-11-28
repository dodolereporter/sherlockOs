# Site

Lot W-01. The public site of the project, published by GitHub Pages. It is one static page, HTML
and CSS without a framework or JavaScript, in French at `/` (the default) and in English at
`/en/`. A FR/EN link in the header leads to the same page in the other language. Its theme follows
the system (`prefers-color-scheme`). The reference for its layout, copy and palette is
`docs/design/site/Site.dc.html`. The light palette comes from `docs/design/THEME-CLAIR.md`.

## Layout

| Path | Content |
| --- | --- |
| `site/index.html` | The template of both pages, written in English. Text in double square brackets is translated; `{{name}}` is filled per language (`lang`, `root`, the address of the page, the FR/EN link). Each capture is written as `<img data-capture="<name>" alt="…" data-sizes="…">`, and the build replaces it with a `<picture>` |
| `site/i18n.json` | The two languages (path, Open Graph locale and image, tagline, FR/EN link) and the French of every English text of the template |
| `site/style.css` | Styles, inlined into the page by the build. Colors are tokens on `:root`, redefined for the light theme |
| `site/captures-brutes/` | The raw captures, as PNG: `<name>-dark.png`, and `<name>-light.png` when there is one. They are never published as they are |
| `site/tools/build.py` | Builds the page into `_site/` |
| `site/tools/screenshots.py` | Full-page screenshots of both pages at 1440 and 390 px, dark and light. It also checks that no width from 360 to 2560 px scrolls sideways |
| `site/tools/requirements.txt` | Pinned Python packages of the two tools: Pillow (images), fontTools and Brotli (WOFF2), Playwright (screenshots) |
| `.github/workflows/site.yml` | Checks a pull request, and publishes the site from main |

What the build takes from outside `site/`:

- the fonts and their OFL licences, from `desktop/sherlock-ui/fonts/`, as WOFF2 files cut down to
  Latin characters and punctuation;
- the favicon, from `desktop/sherlock-ui/logo/`;
- the pictures of Sherlock, from `docs/design/images/`, copied unchanged.

Those files are reserved (`TRADEMARKS.md`).

What the build makes:

- each raw capture in AVIF, WebP and PNG, at the widths 480, 800, 1120, 1600 and 2240 px that fit
  in the original;
- the Open Graph images `og.png` (French) and `og-en.png` (English), 1200 × 630, from the logo, the
  tagline and the dark capture `evidence`;
- the two pages, `index.html` and `en/index.html`, with the styles inline.

The build fails if a text of the template has no French in `site/i18n.json`. To change a text,
change it in `index.html` and change its key and its French in `i18n.json` with it.

The pictures in the hero load first. Every other capture loads lazily. In the light theme the page
shows the `-light` capture, and the `-dark` one when there is no light one. The build fails if a
published image weighs more than 300 KB. A format that stays heavier at one width, even at a
lower quality, is left out at that width.

## Captures in use

| Name | Taken from | Light version |
| --- | --- | --- |
| `evidence` | `docs/evidence/evidence.png`, `docs/evidence/evidence-light.png` | Yes |
| `workspaces` | `desktop/compositor/screenshots/mission-control-dark.png`, `mission-control-light.png` | Yes |
| `consent` | `desktop/compositor/screenshots/consent-plan-1920x1080.png`, cut to the 800 × 500 px around the window | No |

The Gaming and Developers sections have no capture yet. The Games app and the terminal are
planned, and the page says so.

## Replace a capture

1. Take the capture with the headless tests of the program it shows, at 1440 × 900 or larger.
   Check that it shows no personal data: no real name, email, machine name or path of a personal
   folder.
2. Overwrite `site/captures-brutes/<name>-dark.png`, and `<name>-light.png` if there is one. Keep
   the name. Both themes need the same proportions.
3. If what the capture shows has changed, update its `alt` in `site/index.html`, and its French
   in `site/i18n.json`.
4. Open a pull request. The `Site` workflow builds the page, runs Lighthouse and takes the
   screenshots. Its reports, its screenshots and the built site are the `site-reports` artifact of the run.
5. Once the pull request is merged into main, the workflow publishes the site again.

A new capture follows the same path. Add `<img data-capture="<new name>" alt="…"
data-sizes="…">` where it goes in `index.html`. `data-sizes` is the `sizes` attribute of the
picture.

## Build it locally

```sh
python3 -m venv /path/to/venv
/path/to/venv/bin/pip install -r site/tools/requirements.txt
/path/to/venv/bin/python site/tools/build.py --out _site
python3 -m http.server 8000 --directory _site
```

The screenshots need Google Chrome:
`/path/to/venv/bin/python site/tools/screenshots.py http://localhost:8000/ reports`.

## Publish

The workflow runs only when `site/` or the workflow itself changes. A push to main builds the site
and publishes it. To publish again without a change, go to Actions, then Site, then
Run workflow.

On a pull request it does not publish. It builds the site, then runs Lighthouse with the desktop
and mobile presets, on both pages, three runs each, and keeps the run with the median
performance score. It fails if performance, accessibility or best practices score under 95. It
also checks the widths from 360 to 2560 px and keeps the reports and screenshots for 14 days.

Before the first publication, enable Pages once, in the settings of the repository:

1. Go to Settings, then Pages, then Build and deployment, then Source, and choose
   **GitHub Actions**.
2. The workflow publishes through the `github-pages` environment that this creates. Main must be
   allowed to deploy to it, which is the default.

Until Pages is enabled, the `build` job of a push to main fails at « Read the Pages settings ».
Once it is enabled, run the workflow again by hand. The site is then at
`https://dodolereporter.github.io/sherlockOs/`, and in English at
`https://dodolereporter.github.io/sherlockOs/en/`.
