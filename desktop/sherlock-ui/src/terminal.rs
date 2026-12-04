//! Inquiry, the terminal (lot T-01): its sizes, its colors and its texts. The Terminal board
//! gives the window, the tab bar and the colors of the text; the sixteen colors of the programs
//! are drawn from the identity (the green, amber, salmon, blues and cream) for both themes. See
//! `docs/terminal.md`.

use crate::color::{self, Color, Theme};
use crate::i18n::Tr;

/// Default size of the window, and its smallest.
pub const WINDOW: (f32, f32) = (980.0, 620.0);
pub const MIN_WINDOW: (f32, f32) = (420.0, 260.0);
/// The text: JetBrains Mono at 13, a cell of 1.4 times its size, as the interface's lines.
pub const FONT_SIZE: f32 = 13.0;
pub const LINE_RATIO: f32 = 1.4;
/// What Ctrl + plus and Ctrl + minus reach, and their step.
pub const FONT_SIZE_RANGE: (f32, f32) = (8.0, 28.0);
pub const FONT_SIZE_STEP: f32 = 1.0;
/// Advance of a JetBrains Mono glyph, in em: 600 units of its 1000. The renderer measures it;
/// this is what a test compares that measure with.
pub const ADVANCE: f32 = 0.6;
/// How far the second pass of a bold text lies to the right, in pixels.
pub const BOLD_OFFSET: f32 = 0.6;
/// Room around the cells, as the blocks of the board.
pub const PADDING: f32 = 8.0;
/// The tab bar of the board: its height, a tab's padding, the line under the active one and
/// its dot.
pub const TAB_BAR_HEIGHT: f32 = 38.0;
pub const TAB_PADDING: f32 = 14.0;
pub const TAB_MAX_WIDTH: f32 = 220.0;
pub const TAB_LINE: f32 = 2.0;
pub const TAB_DOT: f32 = 7.0;
/// What the button that opens a tab shows: no icon draws a plus yet.
pub const NEW_TAB_MARK: &str = "+";
/// Gap between two panes, which a drag resizes.
pub const PANE_GAP: f32 = 2.0;
/// Lines kept above the screen.
pub const SCROLLBACK: usize = 10_000;
/// Lines a turn of the wheel scrolls.
pub const WHEEL_LINES: i32 = 3;
/// The underline of a link, a cursor beam or underline, in pixels.
pub const STROKE: f32 = 1.0;
pub const CURSOR_BEAM: f32 = 2.0;
/// The search bar: its width and height.
pub const SEARCH_WIDTH: f32 = 320.0;
pub const SEARCH_HEIGHT: f32 = 44.0;
/// The context menu's width.
pub const MENU_WIDTH: f32 = 300.0;
/// Sherlock's panel beside the panes, and its padding.
pub const PANEL_WIDTH: f32 = 380.0;
pub const PANEL_PADDING: f32 = 16.0;
/// What « Expliquer la dernière erreur » sends at most: lines of output, bytes in all.
pub const EXPLAIN_LINES: usize = 120;
pub const EXPLAIN_BYTES: usize = 8 * 1024;

/// The colors of a terminal in one theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub background: Color,
    pub foreground: Color,
    pub cursor: Color,
    /// The text under the block cursor.
    pub cursor_text: Color,
    pub selection: Color,
    pub search_match: Color,
    pub search_current: Color,
    pub search_current_text: Color,
    pub link: Color,
    /// Black, red, green, yellow, blue, magenta, cyan, white, then their bright versions.
    pub ansi: [Color; 16],
}

/// The dark theme: the board's terminal on the darkest background, its text `#DCE4EE`.
pub const DARK: Colors = Colors {
    background: color::DEEPEST,
    foreground: Color::rgb(0xDC, 0xE4, 0xEE),
    cursor: color::ACCENT,
    cursor_text: color::DEEPEST,
    selection: Color::rgba(91, 163, 208, 0.36),
    search_match: Color::rgba(240, 196, 138, 0.30),
    search_current: color::AMBER,
    search_current_text: color::DEEPEST,
    link: color::BLUE_LIGHT,
    ansi: [
        Color::rgb(0x1B, 0x26, 0x3A),
        Color::rgb(0xE8, 0x87, 0x7A),
        color::ACCENT,
        color::AMBER,
        color::BLUE_BRIGHT,
        Color::rgb(0xC3, 0x9F, 0xE0),
        Color::rgb(0x6F, 0xC6, 0xC8),
        color::TEXT_SECONDARY,
        Color::rgb(0x84, 0x92, 0xA8),
        color::SALMON,
        Color::rgb(0xA9, 0xDD, 0xB6),
        Color::rgb(0xF7, 0xDA, 0xB1),
        color::BLUE_LIGHT,
        Color::rgb(0xDA, 0xC4, 0xEE),
        Color::rgb(0xA3, 0xDF, 0xE0),
        color::TEXT_PRIMARY,
    ],
};

/// The light theme: night blue on the light background, each color darkened to keep a
/// contrast of 4.5 to 1.
pub const LIGHT: Colors = Colors {
    background: Color::rgb(0xF6, 0xF8, 0xFB),
    foreground: Color::rgb(0x14, 0x23, 0x3B),
    cursor: Color::rgb(0x2F, 0x7A, 0x52),
    cursor_text: Color::rgb(0xFF, 0xFF, 0xFF),
    selection: Color::rgba(91, 163, 208, 0.32),
    search_match: Color::rgba(240, 196, 138, 0.55),
    search_current: Color::rgb(0x94, 0x57, 0x0A),
    search_current_text: Color::rgb(0xFF, 0xFF, 0xFF),
    link: color::BLUE_DARK,
    ansi: [
        Color::rgb(0x14, 0x23, 0x3B),
        Color::rgb(0xB0, 0x3A, 0x2A),
        Color::rgb(0x24, 0x6E, 0x45),
        Color::rgb(0x85, 0x55, 0x00),
        color::BLUE_DARK,
        Color::rgb(0x7A, 0x4A, 0xA8),
        Color::rgb(0x16, 0x6C, 0x72),
        Color::rgb(0x5C, 0x6A, 0x80),
        Color::rgb(0x4F, 0x5E, 0x75),
        Color::rgb(0xA0, 0x30, 0x22),
        Color::rgb(0x1E, 0x60, 0x3C),
        Color::rgb(0x75, 0x4A, 0x00),
        Color::rgb(0x23, 0x55, 0x7A),
        Color::rgb(0x6A, 0x3E, 0x96),
        Color::rgb(0x12, 0x5E, 0x63),
        Color::rgb(0x0B, 0x12, 0x20),
    ],
};

/// The colors of `theme`.
pub const fn colors_of(theme: Theme) -> &'static Colors {
    match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

/// The colors of the active theme (`color::active`).
pub fn colors() -> &'static Colors {
    colors_of(color::active())
}

/// The 256 colors of xterm: the sixteen of the theme, a cube of 6 × 6 × 6, 24 greys.
pub fn indexed(colors: &Colors, index: u8) -> Color {
    const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    match index {
        0..=15 => colors.ansi[usize::from(index)],
        16..=231 => {
            let i = index - 16;
            let step = |n: u8| STEPS[usize::from(n)];
            Color::rgb(step(i / 36), step((i / 6) % 6), step(i % 6))
        }
        _ => {
            let grey = 8 + (index - 232) * 10;
            Color::rgb(grey, grey, grey)
        }
    }
}

/// The height of a cell for a text `size`, in whole pixels: the lines never blur.
pub fn cell_height(size: f32) -> f32 {
    (size * LINE_RATIO).round()
}

/// « Onglet 2 »: a tab without title.
pub fn tab_number(number: usize) -> String {
    crate::t!("terminal-tab-number", number = number)
}

/// « 3 résultats »: what the search found.
pub fn matches(count: usize) -> String {
    crate::t!("terminal-matches", count = count)
}

/// « Le programme s'est arrêté (code 1). »
pub fn exited(code: i32) -> String {
    crate::t!("terminal-exited", code = code)
}

/// The texts of the terminal (`terminal.ftl`).
pub mod text {
    use super::Tr;

    pub const APP_NAME: Tr = Tr("terminal-name");
    pub const MINIMIZE: Tr = Tr("terminal-minimize");
    pub const MAXIMIZE: Tr = Tr("terminal-maximize");
    pub const CLOSE: Tr = Tr("terminal-close");
    pub const NEW_TAB: Tr = Tr("terminal-new-tab");
    pub const CLOSE_TAB: Tr = Tr("terminal-close-tab");
    pub const COPY: Tr = Tr("terminal-copy");
    pub const PASTE: Tr = Tr("terminal-paste");
    pub const SELECT_ALL: Tr = Tr("terminal-select-all");
    pub const OPEN_LINK: Tr = Tr("terminal-open-link");
    pub const COPY_LINK: Tr = Tr("terminal-copy-link");
    pub const SPLIT_RIGHT: Tr = Tr("terminal-split-right");
    pub const SPLIT_DOWN: Tr = Tr("terminal-split-down");
    pub const CLOSE_PANE: Tr = Tr("terminal-close-pane");
    pub const SEARCH: Tr = Tr("terminal-search");
    pub const SEARCH_FIELD: Tr = Tr("terminal-search-field");
    pub const NO_MATCH: Tr = Tr("terminal-no-match");
    pub const PREVIOUS: Tr = Tr("terminal-previous");
    pub const NEXT: Tr = Tr("terminal-next");
    pub const CLEAR: Tr = Tr("terminal-clear");
    pub const EXPLAIN: Tr = Tr("terminal-explain");
    pub const EXPLAIN_NOTHING: Tr = Tr("terminal-explain-nothing");
    pub const EXPLAIN_REQUEST: Tr = Tr("terminal-explain-request");
    pub const EXPLAIN_COMMAND: Tr = Tr("terminal-explain-command");
    pub const EXPLAIN_OUTPUT: Tr = Tr("terminal-explain-output");
    pub const EXPLAIN_NOTE: Tr = Tr("terminal-explain-note");
    pub const PANEL_TITLE: Tr = Tr("terminal-panel-title");
    pub const PANEL_CLOSE: Tr = Tr("terminal-panel-close");
    pub const PANEL_LINE: Tr = Tr("terminal-panel-line");
    pub const PANEL_OPEN: Tr = Tr("terminal-panel-open");
    pub const NO_SHELL: Tr = Tr("terminal-no-shell");
}

/// The shortcuts shown in the right-click menu.
pub mod keys {
    use super::Tr;

    pub const COPY: Tr = Tr("terminal-key-copy");
    pub const PASTE: Tr = Tr("terminal-key-paste");
    pub const SELECT_ALL: Tr = Tr("terminal-key-select-all");
    pub const SPLIT_RIGHT: Tr = Tr("terminal-key-split-right");
    pub const SPLIT_DOWN: Tr = Tr("terminal-key-split-down");
    pub const SEARCH: Tr = Tr("terminal-key-search");
    pub const EXPLAIN: Tr = Tr("terminal-key-explain");
    pub const CLOSE_PANE: Tr = Tr("terminal-key-close-pane");
}

#[cfg(feature = "iced")]
pub use styles::*;

#[cfg(feature = "iced")]
mod styles {
    use iced::widget::{button, container};
    use iced::{Background, Border, Theme, border};

    use crate::{color, metrics};

    /// The tab bar: the window's body, a line under it.
    pub fn tab_bar(_: &Theme) -> container::Style {
        let p = color::palette();
        container::Style {
            background: Some(Background::Color(p.window.into())),
            ..container::Style::default()
        }
    }

    /// A tab: the primary text when active, the secondary otherwise; the hover's veil.
    pub fn tab(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |_, status| {
            let p = color::palette();
            let veil = match status {
                button::Status::Hovered => Some(p.hover),
                button::Status::Pressed => Some(p.pressed),
                _ => None,
            };
            button::Style {
                background: veil.map(|v| Background::Color(v.into())),
                text_color: if active {
                    p.text_primary.into()
                } else {
                    p.text_secondary.into()
                },
                border: border::rounded(metrics::MENU_ITEM_RADIUS),
                ..button::Style::default()
            }
        }
    }

    /// The green line under the active tab, and its dot.
    pub fn tab_line(_: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(color::palette().accent.into())),
            border: border::rounded(super::TAB_LINE / 2.0),
            ..container::Style::default()
        }
    }

    /// The terminal's background, around the cells.
    pub fn screen(_: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(super::colors().background.into())),
            ..container::Style::default()
        }
    }

    /// The pane that has the keyboard, among several: a ring of the accent.
    pub fn pane(focused: bool) -> impl Fn(&Theme) -> container::Style {
        move |_| {
            let p = color::palette();
            container::Style {
                background: Some(Background::Color(super::colors().background.into())),
                border: Border {
                    color: if focused { p.accent_border } else { p.divider }.into(),
                    width: metrics::BORDER_WIDTH,
                    radius: 0.0.into(),
                },
                ..container::Style::default()
            }
        }
    }

    /// Sherlock's panel: the side panel's color, a line on its left.
    pub fn panel(_: &Theme) -> container::Style {
        let p = color::palette();
        container::Style {
            background: Some(Background::Color(p.sidebar.into())),
            border: Border {
                color: p.divider.into(),
                width: metrics::BORDER_WIDTH,
                radius: 0.0.into(),
            },
            ..container::Style::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_color_of_text_reads_on_its_background() {
        for colors in [&DARK, &LIGHT] {
            let bg = colors.background;
            assert!(colors.foreground.contrast(bg) >= 7.0);
            // Red to cyan, normal and bright, and the bright white: the texts of the programs.
            for index in (1..=6).chain(9..=15) {
                let contrast = colors.ansi[index].contrast(bg);
                assert!(contrast >= 4.5, "color {index}: {contrast}");
            }
            // The bright black of the comments and suggestions stays readable.
            assert!(colors.ansi[8].contrast(bg) >= 4.5);
            assert!(colors.cursor.contrast(bg) >= 3.0);
            assert!(colors.cursor_text.contrast(colors.cursor) >= 4.5);
            assert!(colors.search_current_text.contrast(colors.search_current) >= 4.5);
        }
    }

    #[test]
    fn the_256_colors_are_xterm_s() {
        assert_eq!(indexed(&DARK, 1), DARK.ansi[1]);
        assert_eq!(indexed(&DARK, 16), Color::rgb(0, 0, 0));
        assert_eq!(indexed(&DARK, 196), Color::rgb(255, 0, 0));
        assert_eq!(indexed(&DARK, 231), Color::rgb(255, 255, 255));
        assert_eq!(indexed(&DARK, 232), Color::rgb(8, 8, 8));
        assert_eq!(indexed(&DARK, 255), Color::rgb(238, 238, 238));
    }

    #[test]
    fn cells_are_whole_pixels() {
        assert_eq!(cell_height(FONT_SIZE), 18.0);
        assert_eq!(cell_height(10.0), 14.0);
    }
}
