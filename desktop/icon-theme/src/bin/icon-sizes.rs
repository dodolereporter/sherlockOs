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
//! - `icon-sizes interface <folder>`: the picture icons of sherlock-ui (lot E-20b), each
//!   `<folder>/<name>.png` reduced to `<folder>/<side>/<name>.png`, as drawn.
//! - `icon-sizes manifest <source folder>`: the SHA-256 of every source's pixels (`pixels.txt`).
//! - `--only <names>` and `--sizes <sizes>` after the two folders: some icons at some sizes.
//! - `icon-sizes board <theme folder> <output.png> [sizes]`: every icon of the theme side by
//!   side, at each size (128 then 64 by default), on the dark desktop then on the light one.

use std::{io::Write as _, path::Path};

use icon_theme::make::{self, Result};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    let (source, theme, only) = match args.as_slice() {
        [report, source] if report == "report" => return make::report_sources(Path::new(source)),
        [corner, source, output] if corner == "corner" => {
            return make::draw_corner(Path::new(source), Path::new(output));
        }
        [board, theme, output] if board == "board" => {
            return make::draw_board(Path::new(theme), Path::new(output), &[128, 64]);
        }
        [board, theme, output, sizes] if board == "board" => {
            let sizes = sizes
                .split(',')
                .map(str::parse)
                .collect::<std::result::Result<Vec<u32>, _>>()?;
            return make::draw_board(Path::new(theme), Path::new(output), &sizes);
        }
        [interface, folder] if interface == "interface" => {
            let folder = Path::new(folder);
            let made = make::interface_icons(folder, folder)?;
            writeln!(out, "{} picture icons made", made.len())?;
            return Ok(());
        }
        [manifest, source] if manifest == "manifest" => {
            write!(out, "{}", make::pixel_manifest(Path::new(source))?)?;
            return Ok(());
        }
        [source, theme, rest @ ..] => {
            let mut only = make::Only::default();
            let list = |value: &String| value.split(',').map(str::to_owned).collect::<Vec<_>>();
            for pair in rest.chunks(2) {
                match pair {
                    [flag, value] if flag == "--only" => only.names = Some(list(value)),
                    [flag, value] if flag == "--sizes" => {
                        let sizes = list(value)
                            .iter()
                            .map(|s| s.parse())
                            .collect::<std::result::Result<_, _>>()?;
                        only.sizes = Some(sizes);
                    }
                    _ => return Err(format!("unknown option {pair:?}").into()),
                }
            }
            (source, theme, only)
        }
        _ => {
            return Err("usage: icon-sizes <source folder> <theme folder> [--only names] [--sizes sizes]\n       \
                        icon-sizes manifest <source folder>\n       \
                        icon-sizes interface <folder>\n       \
                        icon-sizes report <source folder>\n       \
                        icon-sizes board <theme folder> <output.png> [sizes]"
                .into());
        }
    };
    let report = make::build(Path::new(source), Path::new(theme), &only)?;
    writeln!(out, "{} icons made", report.made.len())?;
    if !report.missing.is_empty() {
        writeln!(out, "without a source yet: {}", report.missing.join(", "))?;
    }
    Ok(())
}
