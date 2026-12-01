//! `sherlock-app`: Sherlock's application. `--new` opens a new conversation, `--open <id>` a
//! conversation of the list; an application already open is handed the ask and shows it.

use std::process::ExitCode;

use sherlock_app::instance::{self, Asked};

fn main() -> ExitCode {
    // Before anything else: the renderer is chosen through the environment (ADR 0018).
    let renderer = sherlock_ui::gpu::Choice::detect();
    // SAFETY: first statement of `main`, no other thread exists yet.
    unsafe { renderer.apply() };
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    tracing::info!(?renderer, "renderer");
    sherlock_ui::i18n::init();
    let Some(asked) = Asked::from_args(std::env::args().skip(1)) else {
        tracing::error!("usage: sherlock-app [--new | --open <conversation>]");
        return ExitCode::FAILURE;
    };
    if instance::hand_over(instance::socket_path().as_deref(), &asked) {
        tracing::info!(?asked, "Sherlock is already open: handed over");
        return ExitCode::SUCCESS;
    }
    match sherlock_app::shell::run(asked) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "Sherlock's application stopped");
            ExitCode::FAILURE
        }
    }
}
