//! `visual-check`: the visual tests of the desktop (lot Q-05, `docs/ci.md`).
//!
//! - `visual-check check`: compares each picture of `references/` with the capture the tests
//!   wrote; a capture that differs beyond the tolerance, has another size or is missing fails,
//!   and the capture and the picture of the difference go to `target/visual-check/`.
//! - `visual-check accept [NAME...]`: the current captures become the references: every
//!   reference without a name, or those named, which also adds a new one.
//! - `--captures DIR`, repeated: where the captures are, instead of the target's `tmp` folders
//!   (an artifact of the CI, for instance). `--references DIR` and `--out DIR` likewise.

use std::error::Error;
use std::path::{Path, PathBuf};

use visual_check::{Failure, SUFFIX};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Options {
    accept: bool,
    names: Vec<String>,
    captures: Vec<PathBuf>,
    references: PathBuf,
    out: PathBuf,
}

/// The workspace's root, two folders above this crate.
fn workspace() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().unwrap_or(root)
}

fn options() -> Result<Options> {
    let mut args = std::env::args().skip(1);
    let accept = match args.next().as_deref() {
        Some("check") => false,
        Some("accept") => true,
        other => {
            return Err(
                format!("usage: visual-check check|accept [options], not {other:?}").into(),
            );
        }
    };
    let mut options = Options {
        accept,
        names: Vec::new(),
        captures: Vec::new(),
        references: Path::new(env!("CARGO_MANIFEST_DIR")).join("references"),
        out: workspace().join("target/visual-check"),
    };
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .map(PathBuf::from)
                .ok_or(format!("{arg} needs a folder"))
        };
        match arg.as_str() {
            "--captures" => options.captures.push(value()?),
            "--references" => options.references = value()?,
            "--out" => options.out = value()?,
            name if !name.starts_with('-') => options.names.push(name.to_owned()),
            _ => return Err(format!("unknown option {arg}").into()),
        }
    }
    if options.captures.is_empty() {
        // Integration tests write into Cargo's target, `CARGO_TARGET_DIR` when it is set; the
        // tests inside the crates of Evidence and Control Room into the workspace's.
        if let Some(target) = std::env::var_os("CARGO_TARGET_DIR") {
            options.captures.push(PathBuf::from(target).join("tmp"));
        }
        options.captures.push(workspace().join("target/tmp"));
    }
    Ok(options)
}

fn check(options: &Options, out: &mut impl std::io::Write) -> Result<bool> {
    let names = visual_check::references(&options.references)?;
    let mut failed = Vec::new();
    for name in &names {
        // What an earlier check left of this reference.
        for left in [format!("{name}-diff.png"), format!("{name}{SUFFIX}")] {
            let _ = std::fs::remove_file(options.out.join(left));
        }
        let capture = visual_check::find(&options.captures, name);
        let reference = options.references.join(format!("{name}.png"));
        let tolerance = visual_check::tolerance(&options.references, name)?;
        match visual_check::check(
            &reference,
            capture.as_deref(),
            name,
            &options.out,
            tolerance,
        ) {
            Ok(d) => writeln!(
                out,
                "ok    {name}: {} pixels differ, by up to {}",
                d.pixels, d.largest
            )?,
            Err(failure) => {
                writeln!(out, "FAIL  {name}: {failure}")?;
                failed.push((name, failure));
            }
        }
    }
    writeln!(out, "{} references, {} failed", names.len(), failed.len())?;
    if !failed.is_empty() {
        writeln!(
            out,
            "The captures and their differences are in {}. If the change is wanted: just accept-screenshots",
            options.out.display()
        )?;
    }
    if failed.iter().any(|(_, f)| matches!(f, Failure::Missing)) {
        writeln!(
            out,
            "A capture is missing: run its test first (just test-visual), or remove its reference"
        )?;
    }
    Ok(failed.is_empty())
}

fn accept(options: &Options, out: &mut impl std::io::Write) -> Result<bool> {
    let names = if options.names.is_empty() {
        visual_check::references(&options.references)?
    } else {
        options.names.clone()
    };
    let mut done = true;
    for name in &names {
        let name = name.strip_suffix(SUFFIX).unwrap_or(name);
        match visual_check::find(&options.captures, name) {
            Some(capture) => {
                std::fs::copy(&capture, options.references.join(format!("{name}.png")))?;
                writeln!(out, "accepted {name}")?;
            }
            None => {
                writeln!(out, "no capture of {name}: run its test first")?;
                done = false;
            }
        }
    }
    Ok(done)
}

fn main() -> Result<()> {
    let options = options()?;
    let mut out = std::io::stdout().lock();
    let passed = if options.accept {
        accept(&options, &mut out)?
    } else {
        check(&options, &mut out)?
    };
    if passed {
        Ok(())
    } else {
        std::process::exit(1)
    }
}
