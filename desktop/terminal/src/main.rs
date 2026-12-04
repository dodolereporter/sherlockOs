//! `sherlockos-terminal`: Inquiry. `-e <program> [arguments…]` runs a program instead of the
//! shell, `--working-directory <folder>` starts in a folder: the options of
//! `x-terminal-emulator` and `xdg-terminal-exec`.

use std::process::ExitCode;

use terminal::args;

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
    terminal::menubar::enable();
    let launch = match args::parse(std::env::args().skip(1)) {
        Ok(launch) => launch,
        Err(error) => {
            tracing::error!(%error, "usage: {}", args::USAGE);
            return ExitCode::FAILURE;
        }
    };
    // The theme of the file before the first frame; the subscription follows it afterwards.
    if let Some(path) = appearance_config::path() {
        sherlock_ui::color::set_active(appearance_config::theme_now(&path));
    }
    match terminal::shell::run(launch) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "the terminal stopped");
            ExitCode::FAILURE
        }
    }
}
