//! `sherlockos-games`: the Games interface of the game mode (ADR 0062), a full-screen window
//! driven by a controller. `--session` when the game mode's session starts it: « Bureau » then
//! switches the session back to the desktop instead of closing the window.

use std::process::ExitCode;

mod app;
#[cfg(test)]
mod captures;
mod favorites;
mod focus;
mod motion;
mod offload;
mod osk;
mod pad;
mod picture;
mod shell;
mod surroundings;
mod view;

fn main() -> ExitCode {
    // Before anything else: the renderer is chosen through the environment (ADR 0018).
    let renderer = sherlock_ui::gpu::Choice::detect();
    // SAFETY: first statements of `main`, no other thread exists yet.
    unsafe { renderer.apply() };
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();
    tracing::info!(?renderer, "renderer");
    sherlock_ui::i18n::init();
    let session = std::env::args().skip(1).any(|a| a == "--session");
    match shell::run(session) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "the Games interface stopped");
            ExitCode::FAILURE
        }
    }
}
