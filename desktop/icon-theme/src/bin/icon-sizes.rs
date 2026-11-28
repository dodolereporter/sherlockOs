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
//!   A rounded square (`Family::Squircle`) is then cut again with the continuous corners of the
//!   desktop (lot UI-13c, `sherlock_ui::corner`): its corner radius is measured on its
//!   diagonals, and the superellipse of the same apparent radius replaces the circular arc. Each
//!   pixel of a corner takes the colour of the point of the old shape as far from its edge, on
//!   the same ray from the centre: where the new corner goes past the old one it is filled with
//!   the colour of the edge, and the rim, the light and the gradient follow the new edge. The
//!   edge is anti-aliased from the exact distance to the new shape. The SVG
//!   sources' rounded rectangles become the same corners as paths.
//! - `icon-sizes report <source folder>`: each source's drawing and where it goes.
//! - `icon-sizes corner <source.png> <output.png>`: a corner of the source before and after the
//!   new cut, enlarged three times, side by side.
//! - `icon-sizes board <theme folder> <output.png> [sizes]`: every icon of the theme side by
//!   side, at each size (128 then 64 by default), on the dark desktop then on the light one.

use std::{error::Error, fs, io::Write as _, path::Path};

use icon_theme::sherlockos::{self, SHARPEN_UP_TO, SIZES, SOURCE_SIDE};
use image::{RgbaImage, imageops};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// How deep under the edge of a rounded square its drawing follows the new corner (the rim,
/// the light, the gradient of the ground), on a canvas of 1024: deeper, it stays in place.
const WARPED: f32 = 40.0;

/// A pixel whose alpha is above this belongs to the drawing.
const DRAWN: u8 = 8;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    let (source, theme) = match args.as_slice() {
        [report, source] if report == "report" => return report_sources(Path::new(source)),
        [corner, source, output] if corner == "corner" => {
            return draw_corner(Path::new(source), Path::new(output));
        }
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
        let family = sherlockos::family(name);
        let mut picture = normalized(&source_picture(&path)?, family)
            .ok_or_else(|| format!("{}: nothing drawn", path.display()))?;
        if family == sherlockos::Family::Squircle && !recut(&mut picture) {
            tracing_note(&format!("{name}: no rounded square found, left as drawn"));
        }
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
            let placed = placed_svg(&continuous_rects(&text), sherlockos::family(name))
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

/// A note on standard error.
fn tracing_note(note: &str) {
    let _ = writeln!(std::io::stderr().lock(), "{note}");
}

/// The corner radius of the rounded square drawn in `picture` at `bounds` (left, top, width,
/// height), from where its diagonals cross half coverage: a circular arc of radius `r` crosses
/// the diagonal at `r (1 - 1/√2)` from the corner on each axis. The mean of the four corners.
fn measured_radius(picture: &RgbaImage, (x, y, w, h): (u32, u32, u32, u32)) -> Option<f32> {
    let alpha = |px: i64, py: i64| -> f32 {
        let inside = px >= 0
            && py >= 0
            && px < i64::from(picture.width())
            && py < i64::from(picture.height());
        if inside {
            f32::from(picture.get_pixel(px as u32, py as u32)[3]) / 255.0
        } else {
            0.0
        }
    };
    let corners = [
        (i64::from(x), i64::from(y), 1, 1),
        (i64::from(x + w - 1), i64::from(y), -1, 1),
        (i64::from(x), i64::from(y + h - 1), 1, -1),
        (i64::from(x + w - 1), i64::from(y + h - 1), -1, -1),
    ];
    let mut radii = Vec::new();
    for (cx, cy, dx, dy) in corners {
        let mut last = alpha(cx, cy);
        for k in 1..i64::from(w.min(h) / 2) {
            let now = alpha(cx + dx * k, cy + dy * k);
            if now >= 0.5 {
                // Between the last pixel under half and this one.
                let t = if now > last {
                    (0.5 - last) / (now - last)
                } else {
                    1.0
                };
                let along = (k - 1) as f32 + t + 0.5;
                radii.push(along / (1.0 - std::f32::consts::FRAC_1_SQRT_2));
                break;
            }
            last = now;
        }
    }
    (radii.len() == 4).then(|| radii.iter().sum::<f32>() / 4.0)
}

/// Cuts the rounded square drawn in `picture` again with continuous corners of the same
/// apparent radius; `false` when no rounded square is found (its sides not drawn).
fn recut(picture: &mut RgbaImage) -> bool {
    use sherlock_ui::corner;
    let Some((x, y, w, h)) = drawing(picture) else {
        return false;
    };
    // A rounded square: the middle of each side drawn.
    let drawn = |px: u32, py: u32| picture.get_pixel(px, py)[3] > 128;
    let sides = drawn(x + w / 2, y + 4)
        && drawn(x + 4, y + h / 2)
        && drawn(x + w - 5, y + h / 2)
        && drawn(x + w / 2, y + h - 5);
    // A disc or a pill is not one: its corners take half its side.
    let square = |r: &f32| *r < 0.35 * w.min(h) as f32;
    let Some(radius) = measured_radius(picture, (x, y, w, h))
        .filter(square)
        .filter(|_| sides)
    else {
        return false;
    };
    let half = (w as f32 / 2.0, h as f32 / 2.0);
    let center = (x as f32 + half.0, y as f32 + half.1);
    let extent = corner::corner(radius, half.0.min(half.1), corner::CORNER_SMOOTHING).extent;
    let reach = (extent.ceil() as u32 + 2).min(w / 2);
    let original = picture.clone();
    let old = |q: (f32, f32)| corner::signed_distance(q, half, radius, 0.0);
    for (cx, cy) in [
        (x, y),
        (x + w - reach, y),
        (x, y + h - reach),
        (x + w - reach, y + h - reach),
    ] {
        for py in cy..cy + reach {
            for px in cx..cx + reach {
                let p = (px as f32 + 0.5 - center.0, py as f32 + 0.5 - center.1);
                let distance = corner::signed_distance(p, half, radius, corner::CORNER_SMOOTHING);
                let coverage = (0.5 - distance).clamp(0.0, 1.0);
                if coverage <= 0.0 {
                    picture.put_pixel(px, py, image::Rgba([0, 0, 0, 0]));
                    continue;
                }
                // The point of the old shape as far from its edge, on the same ray from the
                // centre: the rim, the light and the gradient follow the new edge.
                // Deeper than `WARPED`, the drawing stays where it is; the shift fades out over
                // the band, so that nothing tears.
                let mapped = matching(p, distance, &old);
                let depth = (-distance / WARPED).clamp(0.0, 1.0);
                let keep = depth * depth * (3.0 - 2.0 * depth);
                let q = (
                    mapped.0 + (p.0 - mapped.0) * keep,
                    mapped.1 + (p.1 - mapped.1) * keep,
                );
                let mut pixel = bilinear(&original, (q.0 + center.0 - 0.5, q.1 + center.1 - 0.5));
                pixel[3] = (coverage * 255.0).round() as u8;
                picture.put_pixel(px, py, pixel);
            }
        }
    }
    true
}

/// The point on the ray from the centre through `p` whose distance to the old edge (`old`) is
/// `distance`: found by halving, the distance growing outward along the ray.
fn matching(p: (f32, f32), distance: f32, old: &impl Fn((f32, f32)) -> f32) -> (f32, f32) {
    let length = p.0.hypot(p.1).max(1e-3);
    let unit = (p.0 / length, p.1 / length);
    let (mut low, mut high) = (0.0_f32, length * 2.0);
    for _ in 0..32 {
        let mid = (low + high) / 2.0;
        if old((unit.0 * mid, unit.1 * mid)) < distance {
            low = mid;
        } else {
            high = mid;
        }
    }
    let t = (low + high) / 2.0;
    (unit.0 * t, unit.1 * t)
}

/// The colour of `picture` at `at`, between its pixels: their colours weighted by their
/// coverage, so that a transparent neighbour does not darken the edge; opaque.
fn bilinear(picture: &RgbaImage, at: (f32, f32)) -> image::Rgba<u8> {
    let (fx, fy) = (at.0.max(0.0), at.1.max(0.0));
    let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let mut sum = [0.0_f32; 3];
    let mut weight = 0.0_f32;
    for (dx, dy, w) in [
        (0, 0, (1.0 - tx) * (1.0 - ty)),
        (1, 0, tx * (1.0 - ty)),
        (0, 1, (1.0 - tx) * ty),
        (1, 1, tx * ty),
    ] {
        let px = (x0 + dx).min(picture.width() - 1);
        let py = (y0 + dy).min(picture.height() - 1);
        let pixel = picture.get_pixel(px, py);
        let w = w * f32::from(pixel[3]) / 255.0;
        for c in 0..3 {
            sum[c] += f32::from(pixel[c]) * w;
        }
        weight += w;
    }
    let weight = weight.max(1e-4);
    image::Rgba([
        (sum[0] / weight).round() as u8,
        (sum[1] / weight).round() as u8,
        (sum[2] / weight).round() as u8,
        255,
    ])
}

/// The rounded rectangles of an SVG source (`<rect … rx="…"/>`) as paths with continuous
/// corners of the same radius; the other rectangles, and anything else, as they are.
fn continuous_rects(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("<rect") {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('>') else {
            break;
        };
        let tag = &rest[at..=at + end];
        out.push_str(&rect_as_path(tag).unwrap_or_else(|| tag.to_owned()));
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    out
}

/// `<rect x y width height rx …/>` as `<path d="…" …/>` with continuous corners; `None`
/// without `rx`.
fn rect_as_path(tag: &str) -> Option<String> {
    let attribute = |name: &str| -> Option<&str> {
        let key = format!(" {name}=\"");
        let start = tag.find(&key)? + key.len();
        Some(&tag[start..start + tag[start..].find('"')?])
    };
    let number = |name: &str| attribute(name).and_then(|v| v.parse::<f32>().ok());
    let rx = number("rx")?;
    let (x, y) = (number("x").unwrap_or(0.0), number("y").unwrap_or(0.0));
    let (w, h) = (number("width")?, number("height")?);
    let points = sherlock_ui::corner::outline(w, h, rx, sherlock_ui::corner::CORNER_SMOOTHING, 12);
    let mut d = String::new();
    for (i, (px, py)) in points.iter().enumerate() {
        d.push_str(&format!(
            "{}{:.3} {:.3}",
            if i == 0 { "M" } else { "L" },
            px + x,
            py + y
        ));
    }
    d.push('Z');
    // Every other attribute kept: fill, stroke, opacity.
    let kept: String = [
        "fill",
        "stroke",
        "stroke-opacity",
        "stroke-width",
        "opacity",
        "fill-opacity",
    ]
    .iter()
    .filter_map(|name| attribute(name).map(|v| format!(" {name}=\"{v}\"")))
    .collect();
    Some(format!("<path d=\"{d}\"{kept}/>"))
}

/// A corner of the source at `source`, normalized, before and after the new cut: its top left
/// 280 pixels, enlarged three times, side by side, written to `output`.
fn draw_corner(source: &Path, output: &Path) -> Result<()> {
    const CROP: u32 = 280;
    const ZOOM: u32 = 3;
    let before = normalized(&source_picture(source)?, sherlockos::Family::Squircle)
        .ok_or("nothing drawn")?;
    let mut after = before.clone();
    if !recut(&mut after) {
        return Err("no rounded square found".into());
    }
    let (x, y, _, _) = drawing(&before).ok_or("nothing drawn")?;
    let side = CROP * ZOOM;
    let mut board = RgbaImage::from_pixel(2 * side + 16, side, image::Rgba([255, 255, 255, 255]));
    for (index, picture) in [&before, &after].into_iter().enumerate() {
        let cut = imageops::crop_imm(
            picture,
            x.saturating_sub(8),
            y.saturating_sub(8),
            CROP,
            CROP,
        )
        .to_image();
        let big = imageops::resize(&cut, side, side, imageops::FilterType::Nearest);
        imageops::overlay(&mut board, &big, i64::from(index as u32 * (side + 16)), 0);
    }
    board.save(output)?;
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A rounded square of radius `radius` with circular corners, `side` wide in the middle of
    /// a canvas of 1024, drawn with coverage.
    fn rounded_square(side: f32, radius: f32) -> RgbaImage {
        let half = (side / 2.0, side / 2.0);
        RgbaImage::from_fn(SOURCE_SIDE, SOURCE_SIDE, |x, y| {
            let p = (x as f32 + 0.5 - 512.0, y as f32 + 0.5 - 512.0);
            let d = sherlock_ui::corner::signed_distance(p, half, radius, 0.0);
            let a = ((0.5 - d).clamp(0.0, 1.0) * 255.0).round() as u8;
            image::Rgba([40, 90, 130, a])
        })
    }

    #[test]
    fn a_rounded_square_is_measured_and_cut_again_with_continuous_corners() {
        let mut picture = rounded_square(824.0, 180.0);
        let bounds = drawing(&picture).unwrap();
        let radius = measured_radius(&picture, bounds).unwrap();
        assert!((radius - 180.0).abs() < 3.0, "{radius}");
        assert!(recut(&mut picture));
        // On the diagonal, about where the arc was; near the side, inside it (the corner starts
        // further from the angle); the sides untouched.
        let alpha = |x: u32, y: u32| picture.get_pixel(x, y)[3];
        let diagonal = 100 + (180.0 * (1.0 - std::f32::consts::FRAC_1_SQRT_2)) as u32;
        assert!(alpha(diagonal + 8, diagonal + 8) > 200);
        assert!(alpha(diagonal - 4, diagonal - 4) < 60);
        assert!(
            alpha(100, 100 + 200) < 128,
            "the corner now reaches further down the side"
        );
        assert_eq!(alpha(100, 512), 255);
        // Not a rounded square: left alone.
        let mut disc = RgbaImage::from_fn(SOURCE_SIDE, SOURCE_SIDE, |x, y| {
            let d = (x as f32 - 512.0).hypot(y as f32 - 512.0);
            image::Rgba([0, 0, 0, if d < 400.0 { 255 } else { 0 }])
        });
        assert!(!recut(&mut disc));
    }

    #[test]
    fn the_rounded_rectangles_of_an_svg_become_continuous_paths() {
        let svg = "<svg><clipPath id=\"t\"><rect width=\"24\" height=\"24\" rx=\"5.28\"/></clipPath>\
                   <rect width=\"24\" height=\"24\" fill=\"#2B5F86\"/>\
                   <rect x=\".09\" y=\".09\" width=\"23.82\" height=\"23.82\" rx=\"5.19\" \
                   fill=\"none\" stroke=\"white\" stroke-opacity=\".1\" stroke-width=\".18\"/></svg>";
        let out = continuous_rects(svg);
        assert_eq!(out.matches("<path d=\"M").count(), 2);
        assert!(out.contains("<rect width=\"24\" height=\"24\" fill=\"#2B5F86\"/>"));
        assert!(out.contains("stroke=\"white\" stroke-opacity=\".1\" stroke-width=\".18\"/>"));
        assert!(!out.contains("rx="));
    }
}
