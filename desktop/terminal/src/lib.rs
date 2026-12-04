//! Inquiry, the terminal of SherlockOS (lot T-01): alacritty's engine under an interface of
//! ours, with tabs, split panes, the search of the scrollback, links, and Sherlock's help on
//! the last error. See `docs/terminal.md`.

pub mod app;
pub mod args;
pub mod blocks;
pub mod colors;
pub mod context;
pub mod explain;
pub mod grid;
pub mod help;
pub mod history;
pub mod input;
pub mod integration;
pub mod marks;
pub mod menubar;
pub mod output;
pub mod paint;
pub mod pane;
pub mod project;
pub mod reader;
pub mod recipes;
pub mod shell;
pub mod urls;
pub mod view;

/// The fonts and the text size of the window, for the runtime and the captures.
pub fn settings() -> iced::Settings {
    use sherlock_ui::typography;
    iced::Settings {
        fonts: typography::FONTS
            .into_iter()
            .chain(typography::CODE_FACES)
            .map(std::borrow::Cow::Borrowed)
            .collect(),
        default_font: typography::UI,
        default_text_size: typography::UI_SIZE.into(),
        ..iced::Settings::default()
    }
}
