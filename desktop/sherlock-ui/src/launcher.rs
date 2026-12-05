//! Launcher (batches D-22a and D-22b): the tokens, styles and texts of the application
//! launcher. Values from the launcher of the Panels design board,
//! `docs/design/planches/Panneaux.dc.html`, and of its light version.

use crate::color::{self, Color, Palette};

// Geometry, in logical pixels.

/// Width of the panel, and its distance from the top of the screen.
pub const WIDTH: f32 = 600.0;
pub const TOP: f32 = 150.0;
/// Inner padding and radius of the panel.
pub const PADDING: f32 = 8.0;
pub const RADIUS: f32 = crate::metrics::PANEL_RADIUS;
/// Search row: height, side padding, gap between its parts, magnifier side, query text size.
pub const SEARCH_HEIGHT: f32 = 52.0;
pub const SEARCH_PADDING: f32 = 10.0;
pub const GAP: f32 = 12.0;
pub const SEARCH_ICON: f32 = 20.0;
pub const QUERY_SIZE: f32 = 18.0;
/// Key cap (« Échap », « Entrée »): vertical and side padding, radius, text size.
pub const KEY_PADDING: (f32, f32) = (3.0, 8.0);
pub const KEY_PADDING_ROW: (f32, f32) = (2.0, 7.0);
pub const KEY_RADIUS: f32 = 6.0;
pub const KEY_SIZE: f32 = 11.5;
/// Section label above the results: top, sides, bottom padding.
pub const SECTION_PADDING: (f32, f32, f32) = (10.0, 10.0, 4.0);
/// Result row: height, side padding, radius; its tile, the tile radius, the initial in it.
pub const ROW_HEIGHT: f32 = 46.0;
pub const ROW_PADDING: f32 = 10.0;
pub const ROW_RADIUS: f32 = 10.0;
pub const TILE: f32 = 30.0;
pub const TILE_RADIUS: f32 = 8.0;
pub const TILE_LETTER_SIZE: f32 = 14.0;
/// Side of an application icon drawn on a tile, and the glyph drawn on a colored tile.
pub const APP_ICON: f32 = TILE;
pub const TILE_GLYPH: f32 = 16.0;
/// Scale application icons are looked up for: sharp on a scale 2 screen, scaled down on the
/// others.
pub const ICON_SCALE: u32 = 2;
/// Results shown at most, all sections together: with the five sections, the panel stays
/// clear of the dock on the 900 high reference screen.
pub const MAX_RESULTS: usize = 9;
/// Results of one section at most.
pub const SECTION_RESULTS: usize = 5;
/// Sections at most: calculator, applications, system, files, Sherlock.
pub const MAX_SECTIONS: usize = 5;
/// Least time between arming a session command (« Se déconnecter », « Redémarrer »,
/// « Éteindre ») and confirming it: longer than a double click and than a key bounce.
pub const CONFIRM_DELAY: std::time::Duration = std::time::Duration::from_millis(400);
/// Width of the menu of an application (« Garder dans le Dock »), drawn inside its row.
pub const MENU_WIDTH: f32 = 200.0;
/// Scale the panel opens from and closes to, around the middle of its top edge, as Spotlight.
pub const OPEN_SCALE: f32 = 0.96;
/// Spring of the opening and the closing: the panel's opacity and scale (lot P-02).
pub const OPEN_SPRING: crate::motion::Spring = crate::motion::OPEN_SPRING;
/// How close to its end the opening or the closing counts as done.
pub const OPEN_PRECISION: f64 = 0.01;
/// The results moving to their new place, the panel's height following them, the selection
/// sliding (lot P-02d).
pub const LIST_SPRING: crate::motion::Spring = crate::motion::LIST_SPRING;
/// How close to their place, in pixels, the moving rows and the panel's edge count as there.
pub const LIST_PRECISION: f64 = 0.5;
/// A new result fades in over this time, coming down this far to its place.
pub const APPEAR: std::time::Duration = crate::motion::LIST_APPEAR;
pub const APPEAR_OFFSET: f32 = 8.0;
/// Height of a section label, its padding included.
pub fn label_height() -> f32 {
    let (top, _, bottom) = SECTION_PADDING;
    top + crate::typography::SECTION_LABEL_SIZE * crate::typography::LINE_HEIGHT + bottom
}

/// Height of the panel holding `sections` section labels and `rows` result rows: its border
/// and padding, the search row and the line under it, the labels, the rows.
pub fn panel_height(sections: usize, rows: usize) -> f32 {
    let border = crate::metrics::BORDER_WIDTH;
    2.0 * (border + PADDING)
        + SEARCH_HEIGHT
        + border
        + sections as f32 * label_height()
        + rows as f32 * ROW_HEIGHT
}

/// The least room between the panel and the edges of the screen, at its sides and above the
/// dock.
pub const SCREEN_GUTTER: f32 = 16.0;
/// Distance from the top at most, as a share of the screen's height: the board's 150 on the
/// 900 high reference screen, less on a small one (L-1).
pub const TOP_SHARE: f32 = TOP / crate::metrics::REFERENCE_SCREEN.1;

/// Height kept free for a dock whose icons are `icon` wide at rest: its bar and its margin.
pub fn dock_room(icon: f32) -> f32 {
    crate::metrics::DOCK_HEIGHT
        + (icon - crate::metrics::DOCK_ICON).max(0.0)
        + crate::dock::MARGIN_BOTTOM
}

/// Where the panel goes on a screen, and how many results it shows there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// Width of the panel.
    pub width: f32,
    /// Distance from the top of the screen.
    pub top: f32,
    /// Results shown at most, all sections together.
    pub results: usize,
}

impl Default for Fit {
    /// The board's panel, for a screen not known yet.
    fn default() -> Self {
        Self {
            width: WIDTH,
            top: TOP,
            results: MAX_RESULTS,
        }
    }
}

/// The panel on a screen `size` logical pixels wide and high, above a dock whose icons are
/// `dock_icon` wide (L-1): `WIDTH` wide at most, with `SCREEN_GUTTER` on each side; `TOP` from
/// the top at most, `TOP_SHARE` of the height on a small screen; as many results as fit above
/// the dock and its gutter, every section shown, at least one. On a screen too small even for
/// that, the panel climbs, never above the gutter.
pub fn fit(size: (f32, f32), dock_icon: f32) -> Fit {
    let (width, height) = size;
    let bottom = dock_room(dock_icon) + SCREEN_GUTTER;
    let width = WIDTH.min(width - 2.0 * SCREEN_GUTTER).max(1.0);
    let top = TOP.min(height * TOP_SHARE).max(SCREEN_GUTTER);
    let room = |top: f32| height - top - bottom;
    let tallest = |results: usize| panel_height(results.min(MAX_SECTIONS), results);
    let results = (1..=MAX_RESULTS)
        .rev()
        .find(|n| tallest(*n) <= room(top))
        .unwrap_or(1);
    let top = if tallest(results) <= room(top) {
        top
    } else {
        (height - bottom - tallest(results)).max(SCREEN_GUTTER)
    };
    Fit {
        width,
        top,
        results,
    }
}

// Colors.

/// The launcher's own colors, for one theme; the rest comes from the palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    /// Glass of the panel (`0.96`: nearly opaque until the compositor blurs what is behind,
    /// lot D-37, so that a busy wallpaper never makes the results hard to read; UI-03) and
    /// its border.
    pub panel: Color,
    pub border: Color,
    /// Line under the search row.
    pub divider: Color,
    /// Key cap of the search row, then of the selected row.
    pub key: Color,
    pub key_row: Color,
    /// Tile of an application, and its initial (the « Conteneurs » tile of the board).
    pub tile: Color,
    pub tile_letter: Color,
    /// Tile of a system command (the « Réglages » tile of the board) and of a file (the
    /// board's « Fichiers » tiles); their glyph is cream.
    pub system_tile: Color,
    pub file_tile: Color,
    pub tile_glyph: Color,
}

impl Colors {
    pub const DARK: Self = Self {
        panel: Color::rgba(16, 26, 44, 0.96),
        border: Color::rgba(255, 255, 255, 0.12),
        divider: Color::rgba(255, 255, 255, 0.08),
        key: Color::rgba(255, 255, 255, 0.10),
        key_row: Color::rgba(255, 255, 255, 0.12),
        tile: color::BLUE_BRIGHT,
        tile_letter: color::DEEPEST,
        system_tile: color::TILE_SETTINGS,
        file_tile: color::TILE_FILES,
        tile_glyph: color::CREAM,
    };

    /// The light board: white glass, night blue veils at the same opacity.
    pub const LIGHT: Self = Self {
        panel: Color::rgba(255, 255, 255, 0.96),
        border: Color::rgba(20, 35, 59, 0.12),
        divider: Color::rgba(20, 35, 59, 0.08),
        key: Color::rgba(20, 35, 59, 0.10),
        key_row: Color::rgba(20, 35, 59, 0.12),
        tile: color::BLUE_BRIGHT,
        tile_letter: color::DEEPEST,
        system_tile: color::TILE_SETTINGS,
        file_tile: color::TILE_FILES,
        tile_glyph: color::CREAM,
    };

    /// The colors that go with `palette`: the light ones under dark text, so that the light
    /// theme's opaque glass (a renderer without alpha) or its increased contrast stay light.
    pub fn of(palette: &Palette) -> &'static Self {
        if palette.text_primary.luminance() < 0.5 {
            &Self::LIGHT
        } else {
            &Self::DARK
        }
    }
}

/// Launcher texts (`locales/<lang>/launcher.ftl`, ADR 0047).
pub mod text {
    use crate::i18n::Tr;

    /// Placeholder of the search field (the board's hidden label).
    pub const PLACEHOLDER: Tr = Tr("launcher-placeholder");
    pub const ESCAPE: Tr = Tr("launcher-key-escape");
    pub const ENTER: Tr = Tr("launcher-key-enter");
    /// Section of the installed applications.
    pub const APPLICATIONS: Tr = Tr("launcher-applications");
    /// Shown when nothing matches. The board has no such state.
    pub const NOTHING: Tr = Tr("launcher-nothing");

    /// Sections, in the order of the panel. The board has neither the calculator nor the
    /// system commands.
    pub const CALCULATOR: Tr = Tr("launcher-calculator");
    pub const SYSTEM: Tr = Tr("launcher-system");
    pub const FILES: Tr = Tr("launcher-files");
    pub const SHERLOCK: Tr = Tr("launcher-sherlock");

    /// The calculator's line, then the line once the result is copied.
    pub const COPY: Tr = Tr("launcher-copy");
    pub const COPIED: Tr = Tr("launcher-copied");

    /// System commands: title, line, and the words that find them (folded, without accents,
    /// separated by spaces: each language lists its own, and may keep the English ones).
    pub const LOCK: Tr = Tr("launcher-lock");
    pub const LOCK_LINE: Tr = Tr("launcher-lock-line");
    pub const LOCK_WORDS: Tr = Tr("launcher-lock-words");
    pub const LOG_OUT: Tr = Tr("launcher-log-out");
    pub const LOG_OUT_LINE: Tr = Tr("launcher-log-out-line");
    pub const LOG_OUT_WORDS: Tr = Tr("launcher-log-out-words");
    pub const REBOOT: Tr = Tr("launcher-reboot");
    pub const REBOOT_LINE: Tr = Tr("launcher-reboot-line");
    pub const REBOOT_WORDS: Tr = Tr("launcher-reboot-words");
    pub const POWER_OFF: Tr = Tr("launcher-power-off");
    pub const POWER_OFF_LINE: Tr = Tr("launcher-power-off-line");
    pub const POWER_OFF_WORDS: Tr = Tr("launcher-power-off-words");
    /// « Mode jeu » (ADR 0062): title, line (what happens to the open windows) and words.
    pub const GAME_MODE: Tr = Tr("launcher-game-mode");
    pub const GAME_MODE_LINE: Tr = Tr("launcher-game-mode-line");
    pub const GAME_MODE_WORDS: Tr = Tr("launcher-game-mode-words");
    /// The line of « Se déconnecter », « Redémarrer » and « Éteindre » after a first Enter.
    pub const CONFIRM: Tr = Tr("launcher-confirm");

    /// A file right in the personal folder: the line under its name.
    pub const HOME: Tr = Tr("launcher-home");

    /// The last entry, its line from the board, and its line while sherlockd cannot take a
    /// request from the shell.
    pub const ASK: Tr = Tr("launcher-ask");
    pub const ASK_LINE: Tr = Tr("launcher-ask-line");
    pub const SOON: Tr = Tr("launcher-soon");
}

/// Line glyphs of the result tiles, on the grid and stroke of `crate::icon`. The board draws
/// the file one; the others follow its stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Calculator,
    Lock,
    LogOut,
    Reboot,
    PowerOff,
    /// « Mode jeu » (ADR 0062).
    Gamepad,
    File,
    Folder,
}

impl Glyph {
    pub const ALL: [Self; 8] = [
        Self::Calculator,
        Self::Lock,
        Self::LogOut,
        Self::Reboot,
        Self::PowerOff,
        Self::Gamepad,
        Self::File,
        Self::Folder,
    ];

    /// Path on the 24 grid.
    pub const fn path(self) -> &'static str {
        match self {
            Self::Calculator => {
                "M6 3h12v18H6zM9 7h6M9 12h.01M12 12h.01M15 12h.01M9 16h.01M12 16h.01M15 16h.01"
            }
            Self::Lock => crate::icon::Icon::Lock.path(),
            Self::LogOut => "M10 4H5v16h5M14 8l4 4-4 4M18 12H9",
            Self::Reboot => "M19 12a7 7 0 1 1-2.05-4.95M19 4v4h-4",
            // The « Éteindre » button of the board's quick settings.
            Self::PowerOff => "M12 4v8M7.5 7a7 7 0 1 0 9 0",
            Self::Gamepad => crate::icon::Icon::Gamepad.path(),
            Self::File => crate::icon::Icon::Document.path(),
            Self::Folder => crate::icon::Icon::Folder.path(),
        }
    }

    /// Whether it sits on the system tile (else on the file tile, or the application tile for
    /// the calculator).
    pub const fn is_system(self) -> bool {
        matches!(
            self,
            Self::Lock | Self::LogOut | Self::Reboot | Self::PowerOff | Self::Gamepad
        )
    }

    /// Full SVG document, stroked in black: the display recolors it.
    pub fn svg(self) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {grid} {grid}\" fill=\"none\" \
             stroke=\"#000\" stroke-width=\"{stroke}\" stroke-linecap=\"round\" \
             stroke-linejoin=\"round\"><path d=\"{path}\"/></svg>",
            grid = crate::metrics::ICON_GRID,
            stroke = crate::metrics::ICON_STROKE,
            path = self.path(),
        )
    }
}

impl Colors {
    /// Tile behind a glyph, and the glyph's color.
    pub fn glyph_tile(&self, glyph: Glyph) -> (Color, Color) {
        match glyph {
            Glyph::Calculator => (self.tile, self.tile_letter),
            g if g.is_system() => (self.system_tile, self.tile_glyph),
            _ => (self.file_tile, self.tile_glyph),
        }
    }
}

#[cfg(feature = "iced")]
pub use styles::*;

#[cfg(feature = "iced")]
mod styles {
    use iced::widget::{button, container};
    use iced::{Background, Border, Theme, border};

    use super::*;
    use crate::{metrics, theme};

    fn fill(c: Color, edge: Border) -> container::Style {
        container::Style {
            background: Some(Background::Color(c.into())),
            border: edge,
            ..container::Style::default()
        }
    }

    fn colors(theme: &Theme) -> &'static Colors {
        Colors::of(theme::palette(theme))
    }

    /// A request of the user in the panel « Demande à Sherlock » (lot A-19): the soft accent.
    pub fn request(theme: &Theme) -> container::Style {
        let p = theme::palette(theme);
        let edge = border::width(metrics::BORDER_WIDTH)
            .color(p.accent_border)
            .rounded(sherlock::STEP_RADIUS);
        container::Style {
            text_color: Some(p.text_primary.into()),
            ..fill(p.accent_soft, edge)
        }
    }

    /// A step of Sherlock's plan: a card, its border amber while it waits for the consent.
    pub fn step(waiting: bool) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = theme::palette(theme);
            let tint = if waiting { p.amber_soft } else { p.card };
            let edge = border::width(metrics::BORDER_WIDTH)
                .color(p.card_border)
                .rounded(sherlock::STEP_RADIUS);
            fill(tint, edge)
        }
    }

    /// The panel: dense glass, light border, radius 20. Blur and shadow are the compositor's
    /// job, as for the dock.
    pub fn panel(theme: &Theme) -> container::Style {
        let c = colors(theme);
        let edge = border::width(metrics::BORDER_WIDTH)
            .color(c.border)
            .rounded(RADIUS);
        container::Style {
            text_color: Some(theme::palette(theme).text_primary.into()),
            ..fill(c.panel, edge)
        }
    }

    /// The line under the search row.
    pub fn divider(theme: &Theme) -> container::Style {
        fill(colors(theme).divider, Border::default())
    }

    /// Key cap: on the search row, or on the selected result (`in_row`).
    pub fn key(in_row: bool) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let c = colors(theme);
            let tint = if in_row { c.key_row } else { c.key };
            container::Style {
                text_color: Some(theme::palette(theme).text_secondary.into()),
                ..fill(tint, border::rounded(KEY_RADIUS))
            }
        }
    }

    /// Tile of an application, with its initial.
    pub fn tile(theme: &Theme) -> container::Style {
        let c = colors(theme);
        container::Style {
            text_color: Some(c.tile_letter.into()),
            ..fill(c.tile, border::rounded(TILE_RADIUS))
        }
    }

    /// A result row: the selection blue when it is selected, a veil under the pointer.
    /// The selection, a veil that slides under the rows (lot P-02d).
    pub fn selection(theme: &Theme) -> container::Style {
        let p = theme::palette(theme);
        container::Style {
            background: Some(Background::Color(p.selected_row.into())),
            border: border::rounded(ROW_RADIUS),
            ..container::Style::default()
        }
    }

    pub fn row(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, status| {
            let p = theme::palette(theme);
            let tint = match status {
                _ if selected => Some(p.selected_row),
                button::Status::Hovered => Some(p.hover),
                button::Status::Pressed => Some(p.pressed),
                _ => None,
            };
            button::Style {
                background: tint.map(|c| Background::Color(c.into())),
                text_color: p.text_primary.into(),
                border: border::rounded(ROW_RADIUS),
                ..button::Style::default()
            }
        }
    }

    /// Tile of a glyph: its color by kind.
    pub fn glyph_tile(glyph: Glyph) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            fill(
                colors(theme).glyph_tile(glyph).0,
                border::rounded(TILE_RADIUS),
            )
        }
    }

    /// The search field itself: no box of its own, the panel is its frame.
    pub fn query(
        theme: &Theme,
        _: iced::widget::text_input::Status,
    ) -> iced::widget::text_input::Style {
        let p = theme::palette(theme);
        iced::widget::text_input::Style {
            background: Background::Color(iced::Color::TRANSPARENT),
            border: Border::default(),
            icon: p.text_tertiary.into(),
            placeholder: p.text_secondary.into(),
            value: p.text_primary.into(),
            selection: p.selected_row.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_read_on_the_launcher_in_both_themes() {
        for (palette, colors) in [
            (&Palette::DARK, &Colors::DARK),
            (&Palette::LIGHT, &Colors::LIGHT),
        ] {
            // The glass laid over the lightest desktop disc, the worst background.
            let below = palette.desktop_discs[2];
            let panel = colors.panel.over(below);
            let selected = palette.selected_row.over(panel);
            for text in [palette.text_primary, palette.text_secondary] {
                assert!(text.contrast(panel) >= 4.5, "{text:?} on {panel:?}");
                assert!(text.contrast(selected) >= 4.5, "{text:?} on {selected:?}");
            }
            let key = colors.key_row.over(selected);
            assert!(palette.text_secondary.contrast(key) >= 4.5);
            assert!(colors.tile_letter.contrast(colors.tile) >= 4.5);
            // The glyphs are not text: 3 to 1 is enough for them.
            for glyph in Glyph::ALL {
                let (tile, stroke) = colors.glyph_tile(glyph);
                assert!(stroke.contrast(tile) >= 3.0, "{glyph:?}");
            }
            assert_eq!(Colors::of(palette), colors);
        }
    }

    #[test]
    fn the_panel_grows_with_its_rows() {
        assert_eq!(panel_height(0, 0), 71.0);
        let one = panel_height(1, 1);
        assert!((one - (71.0 + 14.0 + 11.0 * 1.4 + 46.0)).abs() < 1e-3);
        assert!(panel_height(MAX_SECTIONS, MAX_RESULTS) < metrics_room());
        const { assert!(SECTION_RESULTS < MAX_RESULTS) };
    }

    #[test]
    fn the_glyphs_stay_in_the_grid() {
        for glyph in Glyph::ALL {
            let numbers = glyph
                .path()
                .split(|c: char| c.is_ascii_alphabetic() || c == ' ' || c == ',')
                .flat_map(|chunk| chunk.split_inclusive('-'))
                .filter_map(|n| n.trim_end_matches('-').parse::<f32>().ok());
            for n in numbers {
                assert!(n.abs() <= crate::metrics::ICON_GRID, "{glyph:?}: {n}");
            }
            assert!(glyph.svg().contains("stroke-linecap=\"round\""));
        }
    }

    /// Screens of every size the panel must fit, in logical pixels: small laptops, 1920 by 1080
    /// at scales 1, 1.25, 1.5 and 2, 4K at 1.5 and 2, a 1280 by 800 laptop at 1.5, a
    /// projector at 1024 by 768.
    const SCREENS: [(f32, f32); 10] = [
        (1366.0, 768.0),
        (1280.0, 720.0),
        (1920.0, 1080.0),
        (1536.0, 864.0),
        (1280.0, 720.0),
        (960.0, 540.0),
        (2560.0, 1440.0),
        (1920.0, 1080.0),
        (853.0, 533.0),
        (1024.0, 768.0),
    ];

    #[test]
    fn the_panel_fits_every_screen_above_the_dock() {
        let icons = [
            crate::metrics::DOCK_ICON,
            crate::dock::ICON_SIZE_MIN,
            crate::dock::ICON_SIZE_MAX,
        ];
        for (width, height) in SCREENS {
            for icon in icons {
                let fit = fit((width, height), icon);
                let tallest = panel_height(fit.results.min(MAX_SECTIONS), fit.results);
                assert!(fit.width <= width - 2.0 * SCREEN_GUTTER, "{width}");
                assert!(fit.top >= SCREEN_GUTTER, "{height}");
                assert!(
                    fit.top + tallest <= height - dock_room(icon) - SCREEN_GUTTER + 0.01,
                    "{width}x{height}, dock {icon}: {fit:?}"
                );
                assert!(fit.results >= 1);
            }
        }
        let dock = crate::metrics::DOCK_ICON;
        // The reference screen and 1920 by 1080: the board's panel, every result.
        assert_eq!(fit(crate::metrics::REFERENCE_SCREEN, dock), Fit::default());
        assert_eq!(fit((1920.0, 1080.0), dock), Fit::default());
        // 1366 by 768: lower and fewer results, as wide.
        let laptop = fit((1366.0, 768.0), dock);
        assert_eq!(laptop.width, WIDTH);
        assert!(
            laptop.top < TOP && laptop.results < MAX_RESULTS,
            "{laptop:?}"
        );
        // A larger dock leaves fewer results.
        let large = fit((1366.0, 768.0), crate::dock::ICON_SIZE_MAX);
        assert!(large.results < laptop.results, "{large:?}");
        // Narrow screens: narrower than the board, the gutter kept.
        assert_eq!(fit((853.0, 533.0), dock).width, WIDTH);
        assert_eq!(fit((560.0, 533.0), dock).width, 560.0 - 2.0 * SCREEN_GUTTER);
    }

    /// Room between the launcher's top and the dock on the reference screen.
    fn metrics_room() -> f32 {
        crate::metrics::REFERENCE_SCREEN.1 - TOP - crate::metrics::DOCK_HEIGHT
    }
}

/// The panel « Demande à Sherlock » (lot A-19), in the launcher, after the Sherlock board
/// (`docs/design/planches/Sherlock.dc.html`): Sherlock in his bubble, the conversation, the plan
/// of each request and the state of its steps, the field of the next request.
pub mod sherlock {
    use std::time::Duration;

    /// Height of the panel, at most: less on a short screen (`fit`).
    pub const HEIGHT: f32 = 560.0;
    /// Sherlock's bubble in the header, and the header's height.
    pub const BUBBLE: f32 = 44.0;
    pub const HEADER_HEIGHT: f32 = 64.0;
    /// Padding of the conversation, gap between its parts, between the steps.
    pub const PADDING: f32 = 12.0;
    pub const GAP: f32 = 10.0;
    pub const STEP_GAP: f32 = 6.0;
    /// The column of the times in the journal (lot A-19d).
    pub const JOURNAL_TIME: f32 = 44.0;
    /// A step: its number's disc, the radius of its card, its padding.
    pub const STEP_NUMBER: f32 = 22.0;
    pub const STEP_RADIUS: f32 = 10.0;
    pub const STEP_PADDING: f32 = 10.0;
    /// Text sizes: Sherlock's texts and the request, the lines of a step.
    pub const TEXT_SIZE: f32 = 14.0;
    pub const SMALL_SIZE: f32 = 12.0;
    /// How long Sherlock is happy, or sorry, before he rests again.
    pub const MOOD_HOLD: Duration = Duration::from_millis(2500);
    /// A new part of the conversation fades in and rises by this much.
    pub const APPEAR: Duration = Duration::from_millis(220);
    pub const APPEAR_OFFSET: f32 = 8.0;
    /// Time between two frames of Sherlock in his bubble while nothing happens (lot P-03):
    /// each of his frames draws the whole panel again, 30 a second when he acts, 10 at rest.
    pub const IDLE_PACE: Duration = Duration::from_millis(100);

    /// The texts of the panel (`launcher.ftl`, `launcher-sherlock-…` keys).
    pub mod text {
        use crate::i18n::Tr;

        pub const TITLE: Tr = Tr("launcher-sherlock-title");
        pub const SUBTITLE: Tr = Tr("launcher-sherlock-subtitle");
        pub const FIELD: Tr = Tr("launcher-sherlock-field");
        pub const EMPTY: Tr = Tr("launcher-sherlock-empty");
        pub const THINKING: Tr = Tr("launcher-sherlock-thinking");
        pub const PLAN: Tr = Tr("launcher-sherlock-plan");
        /// A step of the plan no call has taken yet (lot A-19e).
        pub const PLANNED: Tr = Tr("launcher-sherlock-planned");
        /// The states of a step, as the board says them.
        pub const WAITING: Tr = Tr("launcher-sherlock-waiting");
        pub const FREE: Tr = Tr("launcher-sherlock-free");
        pub const CONSENTED: Tr = Tr("launcher-sherlock-consented");
        pub const REFUSED: Tr = Tr("launcher-sherlock-refused");
        pub const FAILED: Tr = Tr("launcher-sherlock-failed");
        /// No answer.
        pub const OFFLINE: Tr = Tr("launcher-sherlock-offline");
        pub const NO_SHERLOCKD: Tr = Tr("launcher-sherlock-no-sherlockd");
        pub const FAILED_ANSWER: Tr = Tr("launcher-sherlock-failed-answer");
        /// Claude Code, Sherlock's model, is missing or not logged in (lot I-09).
        pub const NOT_INSTALLED: Tr = Tr("launcher-sherlock-not-installed");
        pub const NOT_LOGGED_IN: Tr = Tr("launcher-sherlock-not-logged-in");
        /// The journal (lot A-19d), as on the board, and its filters. Its lines are messages
        /// with the tool's name: `journal_line`.
        pub const JOURNAL: Tr = Tr("launcher-sherlock-journal");
        pub const JOURNAL_SUBTITLE: Tr = Tr("launcher-sherlock-journal-subtitle");
        pub const CONVERSATION: Tr = Tr("launcher-sherlock-conversation");
        pub const THIS_CONVERSATION: Tr = Tr("launcher-sherlock-this-conversation");
        pub const EVERYTHING: Tr = Tr("launcher-sherlock-everything");
        pub const JOURNAL_EMPTY: Tr = Tr("launcher-sherlock-journal-empty");
        /// The conversation handed over to Sherlock's application (lot A-28h).
        pub const CONTINUE: Tr = Tr("launcher-sherlock-continue");
    }

    /// The line of a step's state: the level it ran at, and whether it is done.
    pub fn state_line(state: &str, read: bool) -> String {
        let level = if read { text::FREE } else { text::CONSENTED };
        match state {
            "waiting" => text::WAITING.into(),
            "granted" => level.into(),
            "refused" => text::REFUSED.into(),
            "done" => crate::t!("launcher-sherlock-done", level = level.get()),
            _ => text::FAILED.into(),
        }
    }

    /// A line of the journal: the tool's name in the sentence of its decision (« A lu : x »,
    /// « x, avec ton accord », « x : refusé »), and whether the call then failed.
    pub fn journal_line(decision: &str, read: bool, tool: &str, failed: bool) -> String {
        let line = match decision {
            "granted" if read => crate::t!("launcher-sherlock-journal-read", tool = tool),
            "granted" => crate::t!("launcher-sherlock-journal-consented", tool = tool),
            "timed-out" => crate::t!("launcher-sherlock-journal-timed-out", tool = tool),
            "unavailable" => crate::t!("launcher-sherlock-journal-nobody", tool = tool),
            _ => crate::t!("launcher-sherlock-journal-refused", tool = tool),
        };
        if failed {
            crate::t!("launcher-sherlock-journal-error", line = line)
        } else {
            line
        }
    }
}
