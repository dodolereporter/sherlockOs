//! Sherlock's application (ADR 0058, lot A-28d): a window of its own for the conversations
//! with Sherlock, kept by the conversations' service of the session
//! (`sherlock/sherlock-conversations`). See `docs/sherlock-app.md`.

pub mod app;
pub mod conversations;
pub mod instance;
pub mod journal;
pub mod markdown;
pub mod outside;
pub mod project;
pub mod shell;
pub mod thread;
pub mod view;

/// The fonts and the text size of the window, for the runtime and the captures.
pub fn settings() -> iced::Settings {
    use sherlock_ui::typography;
    iced::Settings {
        fonts: typography::FONTS.map(std::borrow::Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: typography::UI_SIZE.into(),
        ..iced::Settings::default()
    }
}
