//! `sherlockos-installer`: the installer's window, started on the install key over the session
//! (lot S-21, `docs/installer.md`). It never writes a disk itself: the engine does, as root.

fn main() -> iced::Result {
    // Before anything else: the renderer is chosen through the environment (ADR 0018).
    let renderer = sherlock_ui::gpu::Choice::detect();
    // SAFETY: first statement of `main`, no other thread exists yet.
    unsafe { renderer.apply() };
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    tracing::info!(?renderer, "renderer");
    // On the processor, lavapipe included: Sherlock's stills, not his animation (each of its 30
    // frames a second redraws the whole window).
    let on_processor = matches!(
        renderer,
        sherlock_ui::gpu::Choice::Software(_)
            | sherlock_ui::gpu::Choice::Vulkan {
                software: Some(_),
                ..
            }
    );
    installer::app::set_software(on_processor);
    sherlock_ui::i18n::init();
    installer::run()
}
