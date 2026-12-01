//! `sherlockos-autostart`: starts the applications of the autostart folders, once, at the start
//! of the session (lot D-44, `docs/autostart.md`), and first the applications of the last
//! session unless `session.conf` says not to (lot D-49). It stops once the last one is started.

use std::{
    process::{ExitCode, Stdio},
    time::Instant,
};

use autostart::{Context, Launch, plan, reopen_plan};
use desktop_config::session::{self, SessionConfig};
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    // Log level from RUST_LOG, info otherwise. The session copies it to its log.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    let context = Context::from_env();
    let start = Instant::now();
    let autostart = plan(&context);
    // The applications of the last session, at once, before the delayed autostart entries.
    let environment = |key: &str| std::env::var_os(key);
    let reopen = SessionConfig::path(environment)
        .map(|path| SessionConfig::read(&path))
        .unwrap_or_default()
        .reopen_apps;
    // Taken even when turned off: the dock of this session writes its own list once it is.
    let last = match session::last_session_path(environment).map(|p| session::take_apps(&p)) {
        Some(Ok(apps)) if reopen => apps,
        Some(Err(error)) => {
            tracing::warn!(%error, "reopen: the last session's list is not taken");
            Vec::new()
        }
        _ => Vec::new(),
    };
    let started: Vec<String> = (autostart.iter())
        .filter(|(_, decision)| decision.is_ok())
        .map(|(id, _)| id.clone())
        .collect();
    for (id, decision) in reopen_plan(&context, &last, &started) {
        match decision {
            Ok(launch) => spawn(&id, &launch, "reopen"),
            Err(skip) => tracing::info!(id, ?skip, "reopen: left out"),
        }
    }
    for (id, decision) in autostart {
        let launch = match decision {
            Ok(launch) => launch,
            Err(skip) => {
                tracing::info!(id, ?skip, "autostart: left out");
                continue;
            }
        };
        if let Some(wait) = launch.delay.checked_sub(start.elapsed()) {
            std::thread::sleep(wait);
        }
        spawn(&id, &launch, "autostart");
    }
    ExitCode::SUCCESS
}

/// Starts `launch`, logged under `what`. Nothing goes through a shell. The child does not
/// inherit a choice of renderer. It runs in a systemd scope of its own, its output in the
/// user's journal under its id (`mime_apps::launch`, lot D-53), no longer in the session's log.
fn spawn(id: &str, launch: &Launch, what: &str) {
    let mut command = mime_apps::launch::command(id, &launch.program);
    command.args(&launch.args).stdin(Stdio::null());
    if let Some(dir) = &launch.working_dir {
        command.current_dir(dir);
    }
    sherlock_ui::gpu::for_child(&mut command);
    match command.spawn() {
        Ok(child) => tracing::info!(id, pid = child.id(), "{what}: started"),
        Err(err) => tracing::warn!(id, program = ?launch.program, "{what}: {err}"),
    }
}
