//! Launcher: `cargo run -p launcher`, in a Wayland session that supports layer-shell. Run it
//! again to close it. `launcher --resident` stays for the whole session, hidden; `launcher`
//! then shows or hides it at once (lot P-02, `docs/launcher.md`).

use std::process::ExitCode;

use launcher::instance::{self, Claim};
use launcher::service::{self, Request};
use launcher::startup;
use tracing_subscriber::EnvFilter;

/// The option that starts the resident service.
const RESIDENT: &str = "--resident";

/// `launcher --ask <request>` writes the request in the field of Sherlock's panel through the
/// resident service and leaves (lot A-32): what the shell scripts use, the update notifier's
/// « Expliquer » and « Réparer ».
const ASK: &str = "--ask";

fn main() -> ExitCode {
    // Before anything else: the renderer is chosen through the environment (ADR 0018). It only
    // reads a few files of /sys, well under a millisecond.
    let renderer = sherlock_ui::gpu::Choice::detect();
    // SAFETY: first statements of `main`, no other thread exists yet.
    unsafe { renderer.apply() };
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|a| a == ASK) {
        let request: Vec<String> = args.map(|a| a.to_string_lossy().into_owned()).collect();
        let socket = sherlock_ui::ask::session_socket();
        let sent = socket
            .ok_or_else(|| std::io::Error::other("no XDG_RUNTIME_DIR"))
            .and_then(|socket| sherlock_ui::ask::send(&socket, &request.join(" ")));
        return match sent {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                let _ = std::io::Write::write_all(
                    &mut std::io::stderr(),
                    format!("launcher --ask: {error}\n").as_bytes(),
                );
                ExitCode::FAILURE
            }
        };
    }
    startup::begin();
    let resident = std::env::args_os().nth(1).is_some_and(|a| a == RESIDENT);
    let dir = instance::runtime_dir();
    // A press while the service runs: handed over before anything that costs, and done.
    if !resident
        && let Some(dir) = &dir
        && service::send(&service::socket(dir, service::LAUNCHER), Request::Toggle).is_ok()
    {
        return ExitCode::SUCCESS;
    }
    // Log level from RUST_LOG (for example `RUST_LOG=launcher=debug`), info otherwise.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    // The session's language and regional formats (ADR 0047), before anything is drawn.
    sherlock_ui::i18n::init();
    startup::step("renderer chosen", startup::elapsed());
    tracing::info!(?renderer, "renderer");
    if resident {
        return serve(dir.as_deref());
    }
    // Held until the end of `main`: the kernel releases it with the process.
    let lock = match dir.as_deref().map(instance::claim) {
        Some(Ok(Claim::First(lock))) => Some(lock),
        Some(Ok(Claim::Second(closed))) => {
            tracing::info!(?closed, "a launcher was open: closed instead");
            return ExitCode::SUCCESS;
        }
        Some(Err(error)) => {
            tracing::warn!(%error, "cannot take the launcher lock: running anyway");
            None
        }
        None => {
            tracing::warn!("no XDG_RUNTIME_DIR: running without the launcher lock");
            None
        }
    };
    let result = launcher::run(launcher::Mode::OnDemand);
    // A normal close (Escape, a start) leaves no process id behind.
    if let Some(lock) = lock {
        instance::release(lock);
    }
    ended(result)
}

/// The resident service, for the whole session.
fn serve(dir: Option<&std::path::Path>) -> ExitCode {
    let Some(dir) = dir else {
        tracing::error!("no XDG_RUNTIME_DIR: no place for the service's socket");
        return ExitCode::FAILURE;
    };
    let inbox = match service::listen(dir, service::LAUNCHER)
        .and_then(|s| s.map(|s| s.spawn()).transpose())
    {
        Ok(Some(inbox)) => inbox,
        Ok(None) => {
            tracing::info!("the launcher service already runs");
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            tracing::error!(%error, "cannot listen as the launcher service");
            return ExitCode::FAILURE;
        }
    };
    tracing::info!("launcher service listening");
    ended(launcher::run(launcher::Mode::Resident(inbox)))
}

fn ended(result: Result<(), iced_exwlshell::Error>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "the launcher stopped");
            ExitCode::FAILURE
        }
    }
}
