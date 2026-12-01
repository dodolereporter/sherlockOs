//! `sherlockos-install`: checks a plan of installation, or runs it (`docs/installer.md`).
//!
//! ```text
//! sherlockos-install check <plan.json | ->               the steps, as JSON, nothing written
//! sherlockos-install run <plan.json | -> [--system <image>]   installs, events on stdout
//! sherlockos-install probe <disk>                       Windows on the disk, as JSON (ADR 0049)
//! ```

use std::{
    io::{self, Read, Write},
    path::PathBuf,
    process::ExitCode,
};

use install_engine::{Paths, Plan, install, operations_from};
use tracing_subscriber::EnvFilter;

const USAGE: &str =
    "usage: sherlockos-install check|run <plan.json | -> [--system <image>] | probe <disk>";

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr)
        .init();
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tracing::error!("sherlockos-install: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut args = args.into_iter();
    let command = args.next().ok_or(USAGE)?;
    let source = args.next().ok_or(USAGE)?;
    if command == "probe" {
        // Read only, for the window: the disk must be one of /dev's.
        if !source.starts_with("/dev/") || source.contains("..") {
            return Err(USAGE.to_owned());
        }
        let probe = install_engine::probe::probe(std::path::Path::new(&source))?;
        let json = serde_json::to_string(&probe).map_err(|e| e.to_string())?;
        return writeln!(io::stdout().lock(), "{json}").map_err(|err| err.to_string());
    }
    let mut paths = Paths::default();
    while let Some(option) = args.next() {
        match option.as_str() {
            "--system" => paths.system_image = PathBuf::from(args.next().ok_or(USAGE)?),
            _ => return Err(USAGE.to_owned()),
        }
    }
    // The window gives the plan on the standard input, so that it is never left in a file.
    let mut text = String::new();
    if source == "-" {
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|err| format!("standard input: {err}"))?;
    } else {
        text = std::fs::read_to_string(&source).map_err(|err| format!("{source}: {err}"))?;
    }
    let plan = Plan::parse(&text).map_err(|err| err.to_string())?;
    let mut stdout = io::stdout().lock();
    match command.as_str() {
        "check" => {
            let list = serde_json::to_string_pretty(&operations_from(&plan, paths.payload()))
                .map_err(|e| e.to_string())?;
            writeln!(stdout, "{list}").map_err(|err| err.to_string())
        }
        "run" => {
            tracing::info!(device = %plan.target.device.display(), "installation starts");
            install(&plan, &paths, &mut stdout).map_err(|err| err.to_string())?;
            tracing::info!("installation done");
            Ok(())
        }
        _ => Err(USAGE.to_owned()),
    }
}
