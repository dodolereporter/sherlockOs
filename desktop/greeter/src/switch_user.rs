//! `sherlockos-switch-user`: « Changer d'utilisateur » (ADR 0056, lot D-24m). Run by the lock
//! screen's button and the session menu's entry, as the user of the session, unprivileged: it
//! locks that session, then shows a second login screen on a free console from 8 to 12,
//! starting it if none waits there (`system_services::seats`). The session stays open, locked.
//!
//! Exit codes: 0 once the login screen is started or shown, `seats::NO_ROOM` (3) when every
//! console holds a session, 1 when logind, systemd or polkit refused (the reason on standard
//! error).

use std::process::ExitCode;

use system_services::seats::{self, Seats};
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    // It draws nothing, but its crate reaches iced: like every program of such a crate, the
    // renderer is chosen first (ADR 0018, `renderer_choice.rs`).
    let renderer = sherlock_ui::gpu::Choice::detect();
    // SAFETY: first statements of `main`, no other thread exists yet.
    unsafe { renderer.apply() };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    match Seats::system().and_then(|seats| seats.switch_user()) {
        Ok(Some(_)) => ExitCode::SUCCESS,
        Ok(None) => {
            tracing::warn!("switch user: a session is open on every console");
            ExitCode::from(seats::NO_ROOM)
        }
        Err(problem) => {
            tracing::error!(%problem, "switch user");
            ExitCode::FAILURE
        }
    }
}
