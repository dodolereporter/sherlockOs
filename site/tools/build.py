"""Build the SherlockOS site from site/ into a folder ready for GitHub Pages.

What it does (docs/site.md):
- renders the template site/index.html twice, in French at the root and in English in en/: text
  in double square brackets is translated through site/i18n.json, {{name}} is filled per language,
  style.css goes inline;
- turns every raw capture of site/captures-brutes/ (<name>-dark.png, and <name>-light.png when
  there is one) into AVIF, WebP and PNG at several widths, and replaces each
  <img data-capture="<name>"> of index.html by the matching <picture>;
- converts the fonts of desktop/sherlock-ui/fonts/ to WOFF2, cut down to the characters the site
  uses, and copies their licences;
- copies the favicon from desktop/sherlock-ui/logo/ and the pictures of Sherlock from
  docs/design/images/, unchanged;
- draws the Open Graph image (1200 x 630) of each language from the main capture and the logo;
- fails if a published image weighs more than 300 KB.

Usage: python3 site/tools/build.py [--out _site] [--site-url https://.../]
Needs the packages of site/tools/requirements.txt.
"""

import argparse
import html
import io
import json
import re
import shutil
import sys
from pathlib import Path

from fontTools import subset
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
SITE = ROOT / "site"
RAW = SITE / "captures-brutes"
FONTS = ROOT / "desktop" / "sherlock-ui" / "fonts"
LOGO = ROOT / "desktop" / "sherlock-ui" / "logo"
MASCOT = ROOT / "docs" / "design" / "images"

DEFAULT_URL = "https://dodolereporter.github.io/sherlockOs/"
MAX_BYTES = 300 * 1024
WIDTHS = (480, 800, 1120, 1600, 2240)
# The capture of the Open Graph image, and the one shown first on the page.
MAIN_CAPTURE = "evidence"
NIGHT, DISC, CREAM, TEXT = "#0E1A2E", "#12233D", "#F4EBE3", "#EEF2F7"

# Basic Latin, Latin-1, general punctuation, arrows, the minus sign and the prompt arrow.
UNICODES = [
    *range(0x20, 0x7F),
    *range(0xA0, 0x100),
    *range(0x2010, 0x2028),
    *range(0x2030, 0x203B),
    *range(0x2190, 0x2194),
    0x2212,
    0x276F,
]
FONT_FILES = {
    "inter.woff2": ("InterVariable.ttf", "Inter-OFL.txt"),
    "space-grotesk.woff2": ("SpaceGrotesk-Variable.ttf", "SpaceGrotesk-OFL.txt"),
    "jetbrains-mono.woff2": ("JetBrainsMono-Regular.ttf", "JetBrainsMono-OFL.txt"),
}


class BuildError(Exception):
    pass


def encode(image, fmt, quality):
    """One image in one format, as bytes."""
    buf = io.BytesIO()
    if fmt == "avif":
        image.save(buf, "AVIF", quality=quality, speed=4, subsampling="4:4:4")
    elif fmt == "webp":
        image.save(buf, "WEBP", quality=quality, method=6)
    elif quality >= 100:
        image.save(buf, "PNG", optimize=True)
    else:
        # Palette PNG: the fallback of browsers without AVIF and WebP, kept under the limit.
        method = Image.Quantize.FASTOCTREE if image.mode == "RGBA" else Image.Quantize.MEDIANCUT
        image.quantize(colors=256, method=method).save(buf, "PNG", optimize=True)
    return buf.getvalue()


def encode_under_limit(image, fmt):
    """The best quality of a format that stays under MAX_BYTES, or None."""
    qualities = {"avif": (60, 50, 40, 30), "webp": (82, 72, 62, 50), "png": (100, 0)}[fmt]
    for quality in qualities:
        data = encode(image, fmt, quality)
        if len(data) <= MAX_BYTES:
            return data
    return None


def build_capture(path, out_dir):
    """All the files of one raw capture. Returns {format: [(width, height, file name)]}."""
    with Image.open(path) as source:
        source.load()
        image = source.convert("RGBA" if "A" in source.getbands() else "RGB")
    widths = sorted({w for w in WIDTHS if w < image.width} | {min(image.width, WIDTHS[-1])})
    stem = path.stem
    result = {"avif": [], "webp": [], "png": []}
    for width in widths:
        height = round(image.height * width / image.width)
        resized = image if width == image.width else image.resize((width, height), Image.LANCZOS)
        for fmt in result:
            data = encode_under_limit(resized, fmt)
            if data is None:
                print(f"note: {stem} at {width} px stays over 300 KB in {fmt}, left out")
                continue
            name = f"{stem}-{width}.{fmt}"
            (out_dir / name).write_bytes(data)
            result[fmt].append((width, height, name))
    for fmt, files in result.items():
        if not files:
            raise BuildError(f"{path.name}: no {fmt} under 300 KB")
    return result


def srcset(files, root):
    return ", ".join(f"{root}img/{name} {width}w" for width, _, name in files)


def picture(name, captures, attrs, root):
    """The <picture> of one capture, in the dark and light themes."""
    if name not in captures:
        raise BuildError(f'index.html asks for the capture "{name}": no {name}-dark.png in {RAW}')
    dark = captures[name]["dark"]
    light = captures[name].get("light")
    sizes = attrs.get("data-sizes", "100vw")
    eager = "data-eager" in attrs
    lines = ["<picture>"]
    if light:
        for fmt in ("avif", "webp", "png"):
            w, h, _ = light[fmt][-1]
            lines.append(
                f'<source media="(prefers-color-scheme: light)" type="image/{fmt}" '
                f'srcset="{srcset(light[fmt], root)}" sizes="{sizes}" width="{w}" height="{h}">'
            )
    for fmt in ("avif", "webp"):
        w, h, _ = dark[fmt][-1]
        lines.append(
            f'<source type="image/{fmt}" srcset="{srcset(dark[fmt], root)}" sizes="{sizes}" '
            f'width="{w}" height="{h}">'
        )
    fallback = [f for f in dark["png"] if f[0] <= 1120] or dark["png"][:1]
    w, h, src = fallback[-1]
    loading = 'fetchpriority="high"' if eager else 'loading="lazy"'
    lines.append(
        f'<img src="{root}img/{src}" srcset="{srcset(dark["png"], root)}" sizes="{sizes}" width="{w}" '
        f'height="{h}" alt="{html.escape(attrs.get("alt", ""), quote=True)}" {loading} '
        f'decoding="async">'
    )
    lines.append("</picture>")
    return "\n".join(lines)


def parse_attrs(text):
    return {key: html.unescape(value or "") for key, value in re.findall(r'([\w-]+)(?:="([^"]*)")?', text)}


def translate(page, lang, strings):
    """The text in double square brackets, in one language."""
    missing = []

    def one(match):
        text = match.group(1)
        if lang == "en":
            return text
        if text not in strings:
            missing.append(text)
            return text
        return strings[text]

    page = re.sub(r"\[\[(.*?)\]\]", one, page, flags=re.S)
    if missing:
        raise BuildError(f"site/i18n.json has no {lang} for:\n" + "\n".join(missing))
    return page


def build_page(out, captures, site_url, i18n):
    template = (SITE / "index.html").read_text(encoding="utf-8")
    # The comment that explains the template is not for the published pages.
    template = re.sub(r"<!-- Template.*?-->\n", "", template, count=1, flags=re.S)
    styles = (SITE / "style.css").read_text(encoding="utf-8")
    link = '<link rel="stylesheet" href="style.css">'
    if link not in template:
        raise BuildError(f"index.html: {link} not found")
    for lang, meta in i18n["languages"].items():
        root = "../" * meta["path"].count("/")
        page = translate(template, lang, i18n.get(lang, {}))

        def expand(match, root=root):
            return picture(match.group(1), captures, parse_attrs(match.group(2)), root)

        page = re.sub(r'<img data-capture="([\w-]+)"([^>]*)>', expand, page)
        values = {
            "lang": lang,
            "root": root,
            "site_url": site_url,
            "page_url": site_url + meta["path"],
            "locale": meta["locale"],
            "og_image": meta["og_image"],
            "switch_href": meta["switch"]["href"],
            "switch_lang": meta["switch"]["lang"],
            "switch_label": meta["switch"]["label"],
            "switch_aria": meta["switch"]["aria"],
        }
        page = re.sub(r"\{\{(\w+)\}\}", lambda m: values.get(m.group(1), m.group(0)), page)
        # The styles go inline: one request less before the first paint on a slow phone.
        page = page.replace(link, "<style>\n" + styles.replace('url("fonts/', f'url("{root}fonts/') + "</style>")
        left = re.findall(r"\{\{\w+\}\}|\[\[|\]\]", page)
        if left:
            raise BuildError(f"{lang} page: left in the template: {sorted(set(left))}")
        target = out / meta["path"]
        target.mkdir(parents=True, exist_ok=True)
        (target / "index.html").write_text(page, encoding="utf-8")


def build_fonts(out):
    fonts = out / "fonts"
    fonts.mkdir()
    for target, (source, licence) in FONT_FILES.items():
        options = subset.Options()
        options.flavor = "woff2"
        options.layout_features = ["*"]
        options.notdef_outline = True
        font = subset.load_font(str(FONTS / source), options)
        subsetter = subset.Subsetter(options)
        subsetter.populate(unicodes=UNICODES)
        subsetter.subset(font)
        subset.save_font(font, str(fonts / target), options)
        shutil.copy(FONTS / licence, fonts / licence)


def build_icons(out):
    shutil.copy(LOGO / "logo-32.svg", out / "favicon.svg")
    shutil.copy(LOGO / "png" / "logo-32.png", out / "favicon-32.png")
    with Image.open(LOGO / "png" / "logo-512.png") as logo:
        logo.resize((180, 180), Image.LANCZOS).save(out / "apple-touch-icon.png", optimize=True)
    images = out / "images"
    images.mkdir()
    for name in ("sherlock-loupe.png", "sherlock-content.png"):
        shutil.copy(MASCOT / name, images / name)


def variable_font(path, size, weight):
    font = ImageFont.truetype(str(path), size)
    try:
        axes = font.get_variation_axes()
    except OSError:
        return font
    values = []
    for axis in axes:
        label = axis["name"].decode() if isinstance(axis["name"], bytes) else str(axis["name"])
        values.append(weight if label.lower() == "weight" else axis["default"])
    font.set_variation_by_axes(values)
    return font


def build_open_graph(out, name, tagline_text):
    """1200 x 630: the logo, the name and the tagline above the main capture."""
    canvas = Image.new("RGB", (1200, 630), NIGHT)
    draw = ImageDraw.Draw(canvas)
    draw.ellipse((560, -380, 1460, 520), fill=DISC)
    with Image.open(LOGO / "png" / "logo-transparent-512.png") as logo:
        mark = logo.convert("RGBA").resize((84, 84), Image.LANCZOS)
    canvas.paste(mark, (72, 60), mark)
    title = variable_font(FONTS / "SpaceGrotesk-Variable.ttf", 58, 600)
    tagline = variable_font(FONTS / "InterVariable.ttf", 30, 500)
    draw.text((176, 62), "SherlockOS", font=title, fill=TEXT)
    draw.text((178, 128), tagline_text, font=tagline, fill=CREAM)
    with Image.open(RAW / f"{MAIN_CAPTURE}-dark.png") as shot:
        shot = shot.convert("RGB")
    width = 1056
    shot = shot.resize((width, round(shot.height * width / shot.width)), Image.LANCZOS)
    mask = Image.new("L", shot.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, shot.width - 1, shot.height + 40), radius=18, fill=255)
    top = 212
    draw.rounded_rectangle((71, top - 1, 72 + width, 700), radius=19, outline="#2A3850", width=1)
    canvas.paste(shot, (72, top), mask)
    data = io.BytesIO()
    canvas.save(data, "PNG", optimize=True)
    if len(data.getvalue()) > MAX_BYTES:
        data = io.BytesIO()
        canvas.quantize(colors=256, method=Image.Quantize.MEDIANCUT).save(data, "PNG", optimize=True)
    (out / name).write_bytes(data.getvalue())


def check_sizes(out):
    heavy = [
        f"{path.relative_to(out)}: {path.stat().st_size // 1024} KB"
        for path in out.rglob("*")
        if path.suffix in {".png", ".avif", ".webp", ".jpg", ".svg"} and path.stat().st_size > MAX_BYTES
    ]
    if heavy:
        raise BuildError("images over 300 KB:\n" + "\n".join(heavy))


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=ROOT / "_site")
    parser.add_argument("--site-url", default=DEFAULT_URL)
    args = parser.parse_args()
    site_url = args.site_url if args.site_url.endswith("/") else args.site_url + "/"

    out = args.out.resolve()
    if out.exists():
        shutil.rmtree(out)
    (out / "img").mkdir(parents=True)

    captures = {}
    for raw in sorted(RAW.glob("*.png")):
        match = re.fullmatch(r"([a-z0-9-]+)-(dark|light)", raw.stem)
        if not match:
            raise BuildError(f"{raw.name}: name it <capture>-dark.png or <capture>-light.png")
        captures.setdefault(match.group(1), {})[match.group(2)] = build_capture(raw, out / "img")
    for name, variants in captures.items():
        if "dark" not in variants:
            raise BuildError(f"{name}: {name}-light.png has no {name}-dark.png")

    i18n = json.loads((SITE / "i18n.json").read_text(encoding="utf-8"))
    build_page(out, captures, site_url, i18n)
    build_fonts(out)
    build_icons(out)
    for meta in i18n["languages"].values():
        build_open_graph(out, meta["og_image"], meta["tagline"])
    check_sizes(out)
    print(f"site built in {out}")


if __name__ == "__main__":
    try:
        main()
    except BuildError as error:
        print(f"error: {error}", file=sys.stderr)
        sys.exit(1)
