//! Makes SherlockOS's icon theme from its sources (lots UI-13, UI-13b).
//!
//! - `icon-sizes <source folder> <theme folder>`: for each `<source>/<name>.png` whose name the
//!   theme expects (`sherlockos::CONTEXTS`), a square picture on a transparent ground (1024
//!   pixels, or any side from 512 to 4096, with or without a margin).
//!   Its drawing (what is not transparent) is first brought to the room of its family on the
//!   grid of the theme (`sherlockos::Family`, as macOS's icons: a rounded square 824 wide, a
//!   folder 880, a sheet 720 by 880, an object 820, a round avatar 900), centred: the sources
//!   stay as they are, drawn edge to edge. Then one PNG per size of `SIZES`, at scale 1 and 2,
//!   reduced with Lanczos and sharpened a little up to `SHARPEN_UP_TO` pixels, where a reduced
//!   picture blurs; `<name>.svg` beside it, when there is one, goes to `scalable/`, placed the
//!   same way. Then the theme's `index.theme`. A source the theme does not expect is refused; an
//!   icon without a source is listed, and left to the themes after it.
//! - `icon-sizes report <source folder>`: each source's drawing and where it goes.
//! - `icon-sizes board <theme folder> <output.png> [sizes]`: every icon of the theme side by
//!   side, at each size (128 then 64 by default), on the dark desktop then on the light one.

use std::{error::Error, fs, io::Write as _, path::Path};

use icon_theme::sherlockos::{self, SHARPEN_UP_TO, SIZES, SOURCE_SIDE};
use image::{RgbaImage, imageops};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// A pixel whose alpha is above this belongs to the drawing.
const DRAWN: u8 = 8;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    let (source, theme) = match args.as_slice() {
        [report, source] if report == "report" => return report_sources(Path::new(source)),
        [board, theme, output] if board == "board" => {
            return draw_board(Path::new(theme), Path::new(output), &[128, 64]);
        }
        [board, theme, output, sizes] if board == "board" => {
            let sizes = sizes
                .split(',')
                .map(str::parse)
                .collect::<std::result::Result<Vec<u32>, _>>()?;
            return draw_board(Path::new(theme), Path::new(output), &sizes);
        }
        [source, theme] => (source, theme),
        _ => {
            return Err("usage: icon-sizes <source folder> <theme folder>\n       \
                        icon-sizes report <source folder>\n       \
                        icon-sizes board <theme folder> <output.png> [sizes]"
                .into());
        }
    };
    let report = build(Path::new(source), Path::new(theme))?;
    writeln!(out, "{} icons made", report.made.len())?;
    if !report.missing.is_empty() {
        writeln!(out, "without a source yet: {}", report.missing.join(", "))?;
    }
    Ok(())
}

/// What `build` did.
struct Report {
    made: Vec<String>,
    missing: Vec<&'static str>,
}

fn build(source: &Path, theme: &Path) -> Result<Report> {
    let mut made = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(source)?.collect::<std::result::Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "png") {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("{}: not a name", path.display()))?;
        let context = sherlockos::context_of(name)
            .ok_or_else(|| format!("{}: not an icon of the theme", path.display()))?;
        let picture = normalized(&source_picture(&path)?, sherlockos::family(name))
            .ok_or_else(|| format!("{}: nothing drawn", path.display()))?;
        for size in SIZES {
            for &scale in sherlockos::scales(size) {
                let folder = theme
                    .join(sherlockos::size_folder(size, scale))
                    .join(context.folder);
                fs::create_dir_all(&folder)?;
                save_png(
                    &reduced(&picture, size * scale),
                    &folder.join(format!("{name}.png")),
                )?;
            }
        }
        let svg = path.with_extension("svg");
        if svg.is_file() {
            let folder = theme.join("scalable").join(context.folder);
            fs::create_dir_all(&folder)?;
            let text = fs::read_to_string(&svg)?;
            let placed = placed_svg(&text, sherlockos::family(name))
                .ok_or_else(|| format!("{}: a root of 1024 by 1024 expected", svg.display()))?;
            fs::write(folder.join(format!("{name}.svg")), placed)?;
        }
        made.push(name.to_owned());
    }
    fs::write(theme.join("index.theme"), sherlockos::index_theme())?;
    let missing = sherlockos::CONTEXTS
        .iter()
        .flat_map(|c| c.icons.iter().copied())
        .filter(|n| !made.iter().any(|m| m == n))
        .collect();
    Ok(Report { made, missing })
}

/// The longest side of a source taken: larger, it is refused rather than decoded.
const MAX_SOURCE_SIDE: u32 = 4096;

/// The source at `path`: a square picture of any size up to `MAX_SOURCE_SIDE`, with or without
/// a margin around its drawing; what is drawn is measured, never assumed.
fn source_picture(path: &Path) -> Result<RgbaImage> {
    let picture = image::open(path)
        .map_err(|err| format!("{}: {err}", path.display()))?
        .to_rgba8();
    let (width, height) = picture.dimensions();
    if width != height || !(SOURCE_SIDE / 2..=MAX_SOURCE_SIDE).contains(&width) {
        return Err(format!(
            "{}: a square picture of {} to {MAX_SOURCE_SIDE} pixels expected, not {width} by {height}",
            path.display(),
            SOURCE_SIDE / 2
        )
        .into());
    }
    Ok(picture)
}

/// The box of what is drawn in `picture`: left, top, width, height; `None` when nothing is.
fn drawing(picture: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, pixel) in picture.enumerate_pixels() {
        if pixel[3] > DRAWN {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
        }
    }
    (left <= right).then(|| (left, top, right - left + 1, bottom - top + 1))
}

/// `picture`'s drawing brought to the room of `family`, centred on a transparent canvas.
fn normalized(picture: &RgbaImage, family: sherlockos::Family) -> Option<RgbaImage> {
    let (x, y, w, h) = drawing(picture)?;
    let cut = imageops::crop_imm(picture, x, y, w, h).to_image();
    let (left, top, width, height) = sherlockos::placement(family, w, h);
    let sized = imageops::resize(&cut, width, height, imageops::FilterType::Lanczos3);
    let mut canvas = RgbaImage::new(SOURCE_SIDE, SOURCE_SIDE);
    imageops::overlay(&mut canvas, &sized, i64::from(left), i64::from(top));
    Some(canvas)
}

/// An SVG source, its root drawn edge to edge on 1024 by 1024, placed in the room of `family`
/// inside a new root of the same size: the vector picture matches the PNGs.
fn placed_svg(text: &str, family: sherlockos::Family) -> Option<String> {
    let (left, top, width, height) = sherlockos::placement(family, SOURCE_SIDE, SOURCE_SIDE);
    let start = text.find("<svg")?;
    let end = start + text[start..].find('>')?;
    let root = &text[start..end];
    let side = format!("\"{SOURCE_SIDE}\"");
    if !root.contains(&format!("width={side}")) || !root.contains(&format!("height={side}")) {
        return None;
    }
    let inner_root = root
        .replace(
            &format!("width={side}"),
            &format!("x=\"{left}\" y=\"{top}\" width=\"{width}\""),
        )
        .replace(&format!("height={side}"), &format!("height=\"{height}\""));
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width={side} height={side} \
         viewBox=\"0 0 {SOURCE_SIDE} {SOURCE_SIDE}\">{inner_root}{}</svg>",
        &text[end..]
    ))
}

/// Prints each source's drawing and where it goes.
fn report_sources(source: &Path) -> Result<()> {
    let mut out = std::io::stdout().lock();
    let mut paths: Vec<_> = fs::read_dir(source)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let family = sherlockos::family(name);
        let drawn = drawing(&source_picture(&path)?);
        let placed = drawn.map(|(_, _, w, h)| sherlockos::placement(family, w, h));
        writeln!(
            out,
            "{name:42} {family:?} drawn {drawn:?} placed {placed:?}"
        )?;
    }
    Ok(())
}

/// Every icon of the theme at `theme`, at each of `sizes`, on the dark desktop then on the
/// light one, written to `output`.
fn draw_board(theme: &Path, output: &Path, sizes: &[u32]) -> Result<()> {
    use sherlock_ui::color::Theme;
    const COLUMNS: u32 = 12;
    const MARGIN: u32 = 32;
    let names: Vec<(&str, &str)> = sherlockos::CONTEXTS
        .iter()
        .flat_map(|c| c.icons.iter().map(move |n| (c.folder, *n)))
        .filter(|(folder, n)| theme.join(format!("128x128/{folder}/{n}.png")).is_file())
        .collect();
    let rows = (names.len() as u32).div_ceil(COLUMNS);
    let block = |size: u32| rows * (size + MARGIN / 2) + MARGIN;
    let width = COLUMNS * (128 + MARGIN / 2) + MARGIN;
    let half: u32 = sizes.iter().map(|&size| block(size)).sum();
    let mut board = RgbaImage::new(width, 2 * half);
    for (index, which) in [Theme::Dark, Theme::Light].into_iter().enumerate() {
        let ground = which.palette().desktop;
        let top = index as u32 * half;
        for y in top..top + half {
            for x in 0..width {
                board.put_pixel(x, y, image::Rgba([ground.r, ground.g, ground.b, 255]));
            }
        }
        let mut y0 = top + MARGIN;
        for &size in sizes {
            for (i, (folder, name)) in names.iter().enumerate() {
                let file = theme.join(format!("{size}x{size}/{folder}/{name}.png"));
                let icon = image::open(&file)?.to_rgba8();
                let (col, row) = (i as u32 % COLUMNS, i as u32 / COLUMNS);
                let x = MARGIN + col * (128 + MARGIN / 2) + (128 - size) / 2;
                let y = y0 + row * (size + MARGIN / 2);
                imageops::overlay(&mut board, &icon, i64::from(x), i64::from(y));
            }
            y0 += block(size);
        }
    }
    board.save(output)?;
    Ok(())
}

/// Writes `picture` as a PNG compressed as much as the encoder can: the theme is committed.
fn save_png(picture: &RgbaImage, path: &Path) -> Result<()> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let file = std::io::BufWriter::new(fs::File::create(path)?);
    let encoder = PngEncoder::new_with_quality(file, CompressionType::Best, FilterType::Adaptive);
    picture.write_with_encoder(encoder)?;
    Ok(())
}

/// `picture` reduced to `side` pixels; sharpened a little when small.
fn reduced(picture: &RgbaImage, side: u32) -> RgbaImage {
    if side == picture.width() {
        return picture.clone();
    }
    let small = imageops::resize(picture, side, side, imageops::FilterType::Lanczos3);
    if side <= SHARPEN_UP_TO {
        imageops::unsharpen(&small, 0.6, 2)
    } else {
        small
    }
}
