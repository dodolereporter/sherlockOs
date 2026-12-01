//! `sherlockos-greeter`: the login screen. greetd starts it inside the compositor of the login
//! screen (`compositor --greeter -- sherlockos-greeter`); it ends once someone logged in, and
//! greetd then starts the session.

use std::process::ExitCode;

use system_services::journal;
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    // Before anything else: the renderer is chosen through the environment (ADR 0018).
    // Without a usable GPU, tiny-skia rather than lavapipe (lot D-24r).
    let renderer = sherlock_ui::gpu::Choice::detect().for_login_screens(false);
    // SAFETY: first statements of `main`, no other thread exists yet.
    unsafe { renderer.apply() };
    // The machine's language and formats first; then the one chosen on the screen (lot I-05).
    sherlock_ui::i18n::init();
    // A panic aborts: the connection to greetd closes with the process, greetd drops the session
    // being created, the compositor stops with this program and greetd starts both again.
    std::panic::set_hook(Box::new(|info| {
        tracing::error!("panic: {info}");
        std::process::abort();
    }));
    // The journal, as `sherlockos-greeter`, through a stream of its own when the compositor of
    // the login screen gives it its own (lot D-24i).
    let journal = journal::take_stderr(
        journal::GREETER,
        std::env::var(journal::STREAM_VAR).ok().as_deref(),
        journal::When::Journal,
    );
    // Log level from RUST_LOG, info otherwise. The password is never logged, nor any key.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let logs = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(journal::Stderr::new(journal));
    // The journal dates each line itself.
    match journal {
        true => logs.without_time().init(),
        false => logs.init(),
    }
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        journal,
        "login screen starting"
    );
    tracing::info!(?renderer, "renderer");
    match greeter::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "the login screen stopped");
            ExitCode::FAILURE
        }
    }
}
