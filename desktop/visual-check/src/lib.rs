//! The visual tests of the desktop (lot Q-05, `docs/ci.md`).
//!
//! The headless rendering tests of the shell already write their captures, `<name>-tiny-skia.png`
//! in the `tmp` folder of the cargo target. Each picture of `references/` names one of them: the
//! capture must match it within a tolerance, the room left to anti-aliasing. A capture that
//! differs more, has another size, or was not written fails the check, and the difference is
//! drawn beside it.

use std::fmt;
use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};

/// The suffix iced's simulator gives the captures of the software renderer.
pub const SUFFIX: &str = "-tiny-skia.png";

/// How far a capture may stray from its reference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    /// A pixel differs when one of its channels moves by more than this, out of 255: below it,
    /// the shade of an anti-aliased edge.
    pub channel: u8,
    /// The share of differing pixels a capture may have, out of all of its pixels.
    pub share: f64,
}

/// The tolerance of every reference. A rendering change of a widget moves hundreds of pixels by
/// far more than the channel's room; a shade of anti-aliasing moves a few by little.
pub const TOLERANCE: Tolerance = Tolerance {
    channel: 24,
    share: 0.000_5,
};

/// What a comparison found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difference {
    /// Pixels beyond the channel's room.
    pub pixels: u64,
    /// All the pixels of the capture.
    pub total: u64,
    /// The largest move of a channel, out of 255.
    pub largest: u8,
}

impl Difference {
    pub fn within(&self, tolerance: Tolerance) -> bool {
        self.pixels as f64 <= tolerance.share * self.total as f64
    }
}

/// Why a capture fails its reference.
#[derive(Debug)]
pub enum Failure {
    /// No capture was written for that reference: its test is gone, or did not run.
    Missing,
    /// The capture has another size than its reference.
    Size {
        reference: (u32, u32),
        capture: (u32, u32),
    },
    /// Too many pixels differ.
    Pixels(Difference),
    /// A picture could not be read or written.
    Image(PathBuf, image::ImageError),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Missing => write!(f, "no capture written"),
            Failure::Size { reference, capture } => write!(
                f,
                "size {}x{}, the reference is {}x{}",
                capture.0, capture.1, reference.0, reference.1
            ),
            Failure::Pixels(d) => write!(
                f,
                "{} of {} pixels differ ({:.3} %), by up to {}",
                d.pixels,
                d.total,
                100.0 * d.pixels as f64 / d.total.max(1) as f64,
                d.largest
            ),
            Failure::Image(path, error) => write!(f, "{}: {error}", path.display()),
        }
    }
}

/// Compares two pictures of the same size, pixel by pixel.
pub fn compare(reference: &RgbaImage, capture: &RgbaImage, tolerance: Tolerance) -> Difference {
    let mut difference = Difference {
        pixels: 0,
        total: u64::from(capture.width()) * u64::from(capture.height()),
        largest: 0,
    };
    for (a, b) in reference.pixels().zip(capture.pixels()) {
        let moved = delta(a, b);
        difference.largest = difference.largest.max(moved);
        if moved > tolerance.channel {
            difference.pixels += 1;
        }
    }
    difference
}

fn delta(a: &Rgba<u8>, b: &Rgba<u8>) -> u8 {
    a.0.iter()
        .zip(b.0.iter())
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0)
}

/// The picture of the differences: the reference dimmed to grey, each differing pixel in red,
/// the brighter the more it moved.
pub fn draw(reference: &RgbaImage, capture: &RgbaImage, tolerance: Tolerance) -> RgbaImage {
    RgbaImage::from_fn(capture.width(), capture.height(), |x, y| {
        let b = capture.get_pixel(x, y);
        let a = reference.get_pixel(x, y);
        let moved = delta(a, b);
        if moved > tolerance.channel {
            Rgba([128 + moved / 2, 0, 0, 255])
        } else {
            let [r, g, bl, _] = a.0;
            let grey = (u16::from(r) + u16::from(g) + u16::from(bl)) / 3;
            let dim = u8::try_from(grey / 3).unwrap_or(u8::MAX);
            Rgba([dim, dim, dim, 255])
        }
    })
}

/// The tolerance of `name`: `TOLERANCE`, or the share of pixels `tolerances.txt` gives it, one
/// `<name> <share>` per line, `#` for comments. A reference earns its own share only for what
/// its test cannot hold still, such as the time of the run it shows, said in a comment.
pub fn tolerance(folder: &Path, name: &str) -> Result<Tolerance, String> {
    let path = folder.join("tolerances.txt");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(TOLERANCE);
    };
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default();
        let mut words = line.split_whitespace();
        if let (Some(key), Some(share)) = (words.next(), words.next())
            && key == name
        {
            let share: f64 = share
                .parse()
                .map_err(|_| format!("{}: not a share: {line}", path.display()))?;
            if !(0.0..=0.01).contains(&share) {
                return Err(format!("{}: {name} beyond 1 %", path.display()));
            }
            return Ok(Tolerance { share, ..TOLERANCE });
        }
    }
    Ok(TOLERANCE)
}

/// The references, by name: `references/<name>.png`, sorted.
pub fn references(folder: &Path) -> std::io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "png")
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        {
            names.push(stem.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// The capture of `name`: the most recent `<name>-tiny-skia.png` of `folders`, as two target
/// folders may hold one each (a test writes into the workspace's, another into Cargo's).
pub fn find(folders: &[PathBuf], name: &str) -> Option<PathBuf> {
    folders
        .iter()
        .map(|folder| folder.join(format!("{name}{SUFFIX}")))
        .filter_map(|path| {
            let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
            Some((modified, path))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, path)| path)
}

fn open(path: &Path) -> Result<RgbaImage, Failure> {
    image::open(path)
        .map(|picture| picture.to_rgba8())
        .map_err(|error| Failure::Image(path.to_owned(), error))
}

/// Checks the capture of `name` against `reference`. When it fails, writes into `out` the
/// capture itself (`<name>-tiny-skia.png`, which `accept` takes back) and, sizes matching, the
/// difference (`<name>-diff.png`).
pub fn check(
    reference: &Path,
    capture: Option<&Path>,
    name: &str,
    out: &Path,
    tolerance: Tolerance,
) -> Result<Difference, Failure> {
    let Some(capture) = capture else {
        return Err(Failure::Missing);
    };
    let expected = open(reference)?;
    let actual = open(capture)?;
    let failure = if expected.dimensions() != actual.dimensions() {
        Failure::Size {
            reference: expected.dimensions(),
            capture: actual.dimensions(),
        }
    } else {
        let difference = compare(&expected, &actual, tolerance);
        if difference.within(tolerance) {
            return Ok(difference);
        }
        let diff = out.join(format!("{name}-diff.png"));
        save(&draw(&expected, &actual, tolerance), &diff)?;
        Failure::Pixels(difference)
    };
    // The capture's own file, as the test wrote it: `accept` may take it back unchanged.
    let kept = out.join(format!("{name}{SUFFIX}"));
    std::fs::create_dir_all(out)
        .and_then(|()| std::fs::copy(capture, &kept))
        .map_err(|error| Failure::Image(kept, error.into()))?;
    Err(failure)
}

fn save(picture: &RgbaImage, path: &Path) -> Result<(), Failure> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| Failure::Image(path.to_owned(), error.into()))?;
    }
    picture
        .save(path)
        .map_err(|error| Failure::Image(path.to_owned(), error))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(width: u32, height: u32, value: u8) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba([value, value, value, 255]))
    }

    /// A folder of its own under the system's temporary one, emptied first.
    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("visual-check-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn a_shade_of_anti_aliasing_passes() {
        let reference = plain(100, 100, 100);
        let mut capture = reference.clone();
        // Every pixel moves a little, as a smoothed edge does.
        for pixel in capture.pixels_mut() {
            pixel.0[0] += TOLERANCE.channel;
        }
        let difference = compare(&reference, &capture, TOLERANCE);
        assert_eq!(difference.pixels, 0);
        assert_eq!(difference.largest, TOLERANCE.channel);
        assert!(difference.within(TOLERANCE));
    }

    #[test]
    fn a_changed_widget_fails() {
        let reference = plain(200, 100, 30);
        let mut capture = reference.clone();
        // A button of 20 by 10 in another color: 1 % of the pixels.
        for y in 40..50 {
            for x in 90..110 {
                capture.put_pixel(x, y, Rgba([133, 197, 149, 255]));
            }
        }
        let difference = compare(&reference, &capture, TOLERANCE);
        assert_eq!(difference.pixels, 200);
        assert_eq!(difference.total, 20_000);
        assert!(!difference.within(TOLERANCE));
        let diff = draw(&reference, &capture, TOLERANCE);
        assert_eq!(diff.get_pixel(100, 45).0[1], 0);
        assert!(diff.get_pixel(100, 45).0[0] >= 128);
        assert_eq!(diff.get_pixel(0, 0).0, [10, 10, 10, 255]);
    }

    #[test]
    fn a_few_stray_pixels_pass() {
        let reference = plain(200, 100, 30);
        let mut capture = reference.clone();
        // Ten pixels, 0.05 % of 20 000.
        for x in 0..10 {
            capture.put_pixel(x, 0, Rgba([255, 255, 255, 255]));
        }
        assert!(compare(&reference, &capture, TOLERANCE).within(TOLERANCE));
        capture.put_pixel(10, 0, Rgba([255, 255, 255, 255]));
        assert!(!compare(&reference, &capture, TOLERANCE).within(TOLERANCE));
    }

    #[test]
    fn check_keeps_the_capture_and_its_difference_when_it_fails() {
        let root = folder("check");
        let (references, captures, out) = (root.join("ref"), root.join("cap"), root.join("out"));
        std::fs::create_dir_all(&references).unwrap();
        std::fs::create_dir_all(&captures).unwrap();
        plain(40, 20, 50).save(references.join("bar.png")).unwrap();
        plain(40, 20, 50).save(references.join("dock.png")).unwrap();
        plain(40, 20, 50).save(references.join("gone.png")).unwrap();
        plain(40, 20, 50)
            .save(captures.join("bar-tiny-skia.png"))
            .unwrap();
        plain(40, 20, 200)
            .save(captures.join("dock-tiny-skia.png"))
            .unwrap();
        assert_eq!(
            super::references(&references).unwrap(),
            ["bar", "dock", "gone"].map(String::from)
        );
        let folders = vec![captures.clone()];
        let run = |name: &str| {
            let capture = find(&folders, name);
            check(
                &references.join(format!("{name}.png")),
                capture.as_deref(),
                name,
                &out,
                TOLERANCE,
            )
        };
        assert!(run("bar").is_ok());
        assert!(!out.join("bar-tiny-skia.png").exists());
        assert!(matches!(run("dock"), Err(Failure::Pixels(d)) if d.pixels == 800));
        assert!(out.join("dock-diff.png").exists());
        assert!(out.join("dock-tiny-skia.png").exists());
        assert!(matches!(run("gone"), Err(Failure::Missing)));
        plain(41, 20, 50)
            .save(captures.join("bar-tiny-skia.png"))
            .unwrap();
        let failure = run("bar").unwrap_err();
        assert_eq!(failure.to_string(), "size 41x20, the reference is 40x20");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_reference_may_have_its_own_share() {
        let root = folder("tolerances");
        assert_eq!(tolerance(&root, "bar"), Ok(TOLERANCE));
        let text = "# the time of the run\nevidence 0.002 # its dates\nbar\nbig 0.5\n";
        std::fs::write(root.join("tolerances.txt"), text).unwrap();
        let own = tolerance(&root, "evidence").unwrap();
        assert_eq!(own.share, 0.002);
        assert_eq!(own.channel, TOLERANCE.channel);
        assert_eq!(tolerance(&root, "bar"), Ok(TOLERANCE));
        assert_eq!(tolerance(&root, "dock"), Ok(TOLERANCE));
        assert!(tolerance(&root, "big").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_most_recent_capture_is_taken() {
        let root = folder("find");
        let (old, new) = (root.join("old"), root.join("new"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        plain(4, 4, 1).save(old.join("bar-tiny-skia.png")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        plain(4, 4, 2).save(new.join("bar-tiny-skia.png")).unwrap();
        let folders = vec![new.clone(), old.clone(), root.join("none")];
        assert_eq!(find(&folders, "bar"), Some(new.join("bar-tiny-skia.png")));
        assert_eq!(find(&folders, "dock"), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
