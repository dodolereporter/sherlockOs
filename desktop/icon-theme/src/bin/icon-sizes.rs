//! Makes SherlockOS's icon theme from its sources (lot UI-13):
//! `icon-sizes <source folder> <theme folder>`.
//!
//! For each `<source>/<name>.png` whose name the theme expects (`sherlockos::CONTEXTS`), a
//! picture of 1024 pixels on a transparent ground: one PNG per size of `SIZES`, at scale 1 and
//! 2, reduced with Lanczos and sharpened a little up to `SHARPEN_UP_TO` pixels, where a reduced
//! picture blurs; `<name>.svg` beside it, when there is one, goes to `scalable/`. Then the
//! theme's `index.theme`. A source the theme does not expect is refused; an icon without a
//! source is listed, and left to the themes after it.

use std::{error::Error, fs, io::Write as _, path::Path};

use icon_theme::sherlockos::{self, SHARPEN_UP_TO, SIZES};
use image::{RgbaImage, imageops};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Side of a source picture.
const SOURCE_SIDE: u32 = 1024;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [source, theme] = args.as_slice() else {
        return Err("usage: icon-sizes <source folder> <theme folder>".into());
    };
    let report = build(Path::new(source), Path::new(theme))?;
    let mut out = std::io::stdout().lock();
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
        let picture = image::open(&path)
            .map_err(|err| format!("{}: {err}", path.display()))?
            .to_rgba8();
        if picture.dimensions() != (SOURCE_SIDE, SOURCE_SIDE) {
            return Err(format!("{}: {SOURCE_SIDE} pixels square expected", path.display()).into());
        }
        for size in SIZES {
            for scale in [1, 2] {
                let folder = theme
                    .join(sherlockos::size_folder(size, scale))
                    .join(context.folder);
                fs::create_dir_all(&folder)?;
                reduced(&picture, size * scale).save(folder.join(format!("{name}.png")))?;
            }
        }
        let svg = path.with_extension("svg");
        if svg.is_file() {
            let folder = theme.join("scalable").join(context.folder);
            fs::create_dir_all(&folder)?;
            fs::copy(&svg, folder.join(format!("{name}.svg")))?;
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
