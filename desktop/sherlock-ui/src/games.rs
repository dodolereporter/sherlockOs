//! The Games interface of the game mode (ADR 0062, lot J-24): its sizes, colors, styles and
//! texts, after the « Mode jeu » board (`docs/design/planches/Jeu.dc.html`). A full-screen
//! window driven by a controller: every focusable part has a ring of the accent when focused.

use crate::color::Color;
use crate::i18n::Tr;

/// The board's screen, whose sizes are scaled to the real one.
pub const REFERENCE: (f32, f32) = (1440.0, 900.0);
/// The veil of the board's chips and of the texts over a game's picture.
pub const VEIL: Color = Color::rgba(8, 15, 28, 0.55);
/// The margin around everything, the header's height, the gap between the parts.
pub const MARGIN: f32 = 48.0;
pub const HEADER_HEIGHT: f32 = 48.0;
pub const GAP: f32 = 24.0;
/// The header's buttons: height, padding, radius.
pub const TAB_HEIGHT: f32 = 44.0;
pub const TAB_PADDING: f32 = 16.0;
pub const TAB_RADIUS: f32 = 12.0;
/// The « Mode jeu actif » pill.
pub const PILL_HEIGHT: f32 = 32.0;
pub const PILL_RADIUS: f32 = 16.0;
pub const DOT: f32 = 8.0;
/// The « Reprendre » panel and the side panel: height, radius, padding.
pub const HERO_HEIGHT: f32 = 388.0;
pub const SIDE_WIDTH: f32 = 440.0;
pub const PANEL_RADIUS: f32 = 24.0;
pub const PANEL_PADDING: f32 = 20.0;
pub const HERO_PADDING: f32 = 40.0;
/// The panel's title, the hero's.
pub const HERO_TITLE_SIZE: f32 = 40.0;
pub const SECTION_TITLE_SIZE: f32 = 20.0;
/// The hero's big buttons.
pub const PLAY_HEIGHT: f32 = 52.0;
pub const PLAY_RADIUS: f32 = 14.0;
pub const PLAY_SIZE: f32 = 17.0;
/// A chip of the hero (Proton, the card, the controller).
pub const CHIP_PADDING: [f32; 2] = [4.0, 10.0];
pub const CHIP_RADIUS: f32 = 8.0;
pub const CHIP_SIZE: f32 = 12.5;
/// A line of the side panel.
pub const ROW_HEIGHT: f32 = 48.0;
/// The library's grid: columns, the cover's height and radius, the gap.
pub const COLUMNS: usize = 6;
pub const COVER_HEIGHT: f32 = 190.0;
pub const COVER_RADIUS: f32 = 16.0;
pub const GRID_GAP: f32 = 16.0;
/// The ring of the focused part.
pub const RING: f32 = 3.0;
/// The covers decoded at this height at most: enough for a 4K screen's grid.
pub const COVER_PIXELS: u32 = 450;
pub const HERO_PIXELS: u32 = 900;
/// A game's page and the sheets over it.
pub const PAGE_WIDTH: f32 = 880.0;
pub const SHEET_WIDTH: f32 = 620.0;
pub const SHEET_RADIUS: f32 = 24.0;
pub const SHEET_PADDING: f32 = 28.0;
pub const PROGRESS_HEIGHT: f32 = 8.0;
/// The hints of the controller's buttons at the bottom.
pub const HINT_SIZE: f32 = 13.0;
pub const BUTTON_GLYPH: f32 = 24.0;
/// The letters of the controller's buttons, as printed on them (not translated).
pub const BUTTON_A: &str = "A";
pub const BUTTON_B: &str = "B";
pub const BUTTON_X: &str = "X";
/// Sherlock's words at the bottom of the side panel.
pub const SHERLOCK_SIZE: f32 = 13.0;

/// The styles, for the programs that draw with iced.
#[cfg(feature = "iced")]
mod style {
    use iced::widget::{button, container};
    use iced::{Background, Border, Shadow, Theme, Vector, border};

    use super::*;
    use crate::color;
    use crate::theme::palette;

    /// The page's background.
    pub fn screen(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.game.into())),
            text_color: Some(p.text_primary.into()),
            ..container::Style::default()
        }
    }

    fn ring(focused: bool, radius: f32) -> Border {
        if focused {
            border::width(RING)
                .color(color::palette().accent)
                .rounded(radius)
        } else {
            border::rounded(radius)
        }
    }

    /// A tab of the header, chosen (cream, as the board) or not; ringed when focused.
    pub fn tab(chosen: bool, focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, status| {
            let p = palette(theme);
            let fill = if chosen {
                Some(p.cream)
            } else {
                match status {
                    button::Status::Hovered | button::Status::Pressed => Some(p.hover),
                    _ if focused => Some(p.hover),
                    _ => None,
                }
            };
            button::Style {
                background: fill.map(|c| Background::Color(c.into())),
                text_color: if chosen {
                    p.text_on_cream
                } else {
                    p.text_secondary
                }
                .into(),
                border: ring(focused, TAB_RADIUS),
                ..button::Style::default()
            }
        }
    }

    /// The header's way back to the desktop.
    pub fn back(focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, _| button::Style {
            background: Some(Background::Color(palette(theme).neutral_soft.into())),
            text_color: palette(theme).text_primary.into(),
            border: ring(focused, TAB_RADIUS),
            ..button::Style::default()
        }
    }

    /// The « Mode jeu actif » pill.
    pub fn pill(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.accent_soft.into())),
            text_color: Some(p.accent_text.into()),
            border: border::rounded(PILL_RADIUS),
            ..container::Style::default()
        }
    }

    /// Its dot.
    pub fn dot(theme: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(palette(theme).accent.into())),
            border: border::rounded(DOT / 2.0),
            ..container::Style::default()
        }
    }

    /// The « Reprendre » panel, under its picture.
    pub fn hero(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.desktop_discs[1].into())),
            border: border::rounded(PANEL_RADIUS),
            ..container::Style::default()
        }
    }

    /// The veil over a game's picture, under the texts.
    pub fn veil(_theme: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(VEIL.into())),
            border: border::rounded(PANEL_RADIUS),
            ..container::Style::default()
        }
    }

    /// The side panel and the sheets.
    pub fn panel(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.terminal_block.into())),
            text_color: Some(p.text_primary.into()),
            border: border::width(1.0)
                .color(p.card_border)
                .rounded(PANEL_RADIUS),
            ..container::Style::default()
        }
    }

    /// A sheet over the page: the panel with a shadow.
    pub fn sheet(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            shadow: Shadow {
                color: p.shadow_base.into(),
                offset: Vector::new(0.0, 28.0),
                blur_radius: 70.0,
            },
            border: border::width(1.0)
                .color(p.card_border)
                .rounded(SHEET_RADIUS),
            ..panel(theme)
        }
    }

    /// The scrim behind a sheet.
    pub fn scrim(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.scrim.into())),
            ..container::Style::default()
        }
    }

    /// A chip on a picture.
    pub fn chip(_theme: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(VEIL.into())),
            border: border::rounded(CHIP_RADIUS),
            ..container::Style::default()
        }
    }

    /// The big green « Jouer »; ringed in cream when focused, the green being taken.
    pub fn play(focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, status| {
            let p = palette(theme);
            let fill = match status {
                button::Status::Hovered => p.accent_hover,
                button::Status::Pressed => p.accent_pressed,
                button::Status::Disabled => p.disabled,
                button::Status::Active => p.accent,
            };
            button::Style {
                background: Some(Background::Color(fill.into())),
                text_color: p.text_on_accent.into(),
                border: if focused {
                    border::width(RING).color(p.cream).rounded(PLAY_RADIUS)
                } else {
                    border::rounded(PLAY_RADIUS)
                },
                ..button::Style::default()
            }
        }
    }

    /// A dark button on a picture or a panel (« Options », the actions of a page).
    pub fn action(focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, status| {
            let p = palette(theme);
            let fill = match status {
                button::Status::Hovered | button::Status::Pressed => p.chip_hover,
                _ => p.neutral_soft,
            };
            button::Style {
                background: Some(Background::Color(fill.into())),
                text_color: if status == button::Status::Disabled {
                    p.text_tertiary
                } else {
                    p.text_primary
                }
                .into(),
                border: ring(focused, PLAY_RADIUS),
                ..button::Style::default()
            }
        }
    }

    /// A destructive action (« Désinstaller »), salmon.
    pub fn danger(focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, status| {
            let base = action(focused)(theme, status);
            button::Style {
                text_color: palette(theme).salmon_text.into(),
                ..base
            }
        }
    }

    /// A cover of the grid, ringed when focused.
    pub fn cover(focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, _status| button::Style {
            background: Some(Background::Color(palette(theme).desktop_discs[2].into())),
            border: ring(focused, COVER_RADIUS),
            ..button::Style::default()
        }
    }

    /// A choice of a list in a sheet (a library, a Proton version).
    pub fn choice(chosen: bool, focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, status| {
            let p = palette(theme);
            let fill = if chosen {
                Some(p.selected_row)
            } else if matches!(status, button::Status::Hovered) || focused {
                Some(p.hover)
            } else {
                None
            };
            button::Style {
                background: fill.map(|c| Background::Color(c.into())),
                text_color: p.text_primary.into(),
                border: ring(focused, 12.0),
                ..button::Style::default()
            }
        }
    }

    /// Sherlock's bubble, cream as everything that comes from him.
    pub fn sherlock(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.cream.into())),
            text_color: Some(p.text_on_cream.into()),
            border: border::rounded(14.0),
            ..container::Style::default()
        }
    }

    /// A controller button's letter in the hints.
    pub fn glyph(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.neutral_soft.into())),
            text_color: Some(p.text_primary.into()),
            border: border::rounded(BUTTON_GLYPH / 2.0),
            ..container::Style::default()
        }
    }
}

#[cfg(feature = "iced")]
pub use style::*;

pub mod text {
    use super::Tr;

    pub const TITLE: Tr = Tr("games-title");
    pub const DESKTOP: Tr = Tr("games-desktop");
    pub const LIBRARY: Tr = Tr("games-library");
    pub const RECENT: Tr = Tr("games-recent");
    pub const DOWNLOADS: Tr = Tr("games-downloads");
    pub const ACTIVE: Tr = Tr("games-active");
    pub const RESUME: Tr = Tr("games-resume");
    pub const START: Tr = Tr("games-start");
    pub const PLAY: Tr = Tr("games-play");
    pub const OPTIONS: Tr = Tr("games-options");
    pub const PROTON: Tr = Tr("games-proton");
    pub const NATIVE: Tr = Tr("games-native");
    pub const DEDICATED: Tr = Tr("games-dedicated");
    pub const CONTROLLER_READY: Tr = Tr("games-controller-ready");
    pub const WHILE_PLAYING: Tr = Tr("games-while-playing");
    pub const NOTIFICATIONS: Tr = Tr("games-notifications");
    pub const MUTED: Tr = Tr("games-muted");
    pub const CONTAINERS: Tr = Tr("games-containers");
    pub const PAUSED_DURING: Tr = Tr("games-paused-during");
    pub const GRAPHICS: Tr = Tr("games-graphics");
    pub const INTEGRATED_ONLY: Tr = Tr("games-integrated-only");
    pub const SHERLOCK_HINT: Tr = Tr("games-sherlock-hint");
    pub const LIBRARY_LINE: Tr = Tr("games-library-line");
    pub const EMPTY: Tr = Tr("games-empty");
    pub const NO_DOWNLOAD: Tr = Tr("games-no-download");
    pub const NOT_INSTALLED: Tr = Tr("games-not-installed");
    pub const INSTALLED: Tr = Tr("games-installed");
    pub const QUEUED: Tr = Tr("games-queued");
    pub const PAUSED: Tr = Tr("games-paused");
    pub const VALIDATING: Tr = Tr("games-validating");
    pub const UNINSTALLING: Tr = Tr("games-uninstalling");
    pub const DAMAGED: Tr = Tr("games-damaged");
    pub const INSTALL: Tr = Tr("games-install");
    pub const INSTALL_WHERE: Tr = Tr("games-install-where");
    pub const INSTALL_HERE: Tr = Tr("games-install-here");
    pub const NOT_ENOUGH: Tr = Tr("games-not-enough");
    pub const SIZE_UNKNOWN: Tr = Tr("games-size-unknown");
    pub const PAUSE: Tr = Tr("games-pause");
    pub const PAUSE_ALL: Tr = Tr("games-pause-all");
    pub const CONTINUE: Tr = Tr("games-continue");
    pub const CANCEL: Tr = Tr("games-cancel");
    pub const BACK: Tr = Tr("games-back");
    pub const VERIFY: Tr = Tr("games-verify");
    pub const MOVE: Tr = Tr("games-move");
    pub const MOVE_WHERE: Tr = Tr("games-move-where");
    pub const REPAIR: Tr = Tr("games-repair");
    pub const REPAIR_LINE: Tr = Tr("games-repair-line");
    pub const REPAIR_CONFIRM: Tr = Tr("games-repair-confirm");
    pub const UNINSTALL: Tr = Tr("games-uninstall");
    pub const UNINSTALL_LINE: Tr = Tr("games-uninstall-line");
    pub const UNINSTALL_CONFIRM: Tr = Tr("games-uninstall-confirm");
    pub const PROTON_CHOICE: Tr = Tr("games-proton-choice");
    pub const PROTON_DEFAULT: Tr = Tr("games-proton-default");
    pub const PROTON_LINE: Tr = Tr("games-proton-line");
    pub const STARTING: Tr = Tr("games-starting");
    pub const PLAYING: Tr = Tr("games-playing");
    pub const STEAM_RESTART: Tr = Tr("games-steam-restart");
    pub const WORKING: Tr = Tr("games-working");
    pub const DONE: Tr = Tr("games-done");
    pub const FAILED: Tr = Tr("games-failed");
    pub const NO_STEAM: Tr = Tr("games-no-steam");
    pub const NO_STEAM_LINE: Tr = Tr("games-no-steam-line");
    pub const SIGN_IN: Tr = Tr("games-sign-in");
    pub const SIGN_IN_LINE: Tr = Tr("games-sign-in-line");
    pub const SIGN_IN_BUTTON: Tr = Tr("games-sign-in-button");
    pub const HINT_SELECT: Tr = Tr("games-hint-select");
    pub const HINT_BACK: Tr = Tr("games-hint-back");
    pub const HINT_OPTIONS: Tr = Tr("games-hint-options");
    pub const DOCUMENTS_LINKED: Tr = Tr("games-documents-linked");
}

/// « 12,4 Go » (French), « 12.4 GB » (English).
pub fn bytes(value: u64) -> String {
    let gb = value as f64 / 1e9;
    if gb >= 1.0 {
        crate::t!(
            "games-gigabytes",
            value = format!("{gb:.1}").replace('.', decimal())
        )
    } else {
        let mb = (value as f64 / 1e6).max(0.1);
        crate::t!("games-megabytes", value = format!("{mb:.0}"))
    }
}

fn decimal() -> &'static str {
    match crate::i18n::language() {
        crate::i18n::Language::French => ",",
        crate::i18n::Language::English => ".",
    }
}

/// « 2 h 05 », « 12 min », « 40 s »: the time left of a download.
pub fn duration(seconds: u64) -> String {
    match seconds {
        0..60 => crate::t!("games-seconds", value = seconds),
        60..3600 => crate::t!("games-minutes", value = seconds / 60),
        _ => crate::t!(
            "games-hours",
            hours = seconds / 3600,
            minutes = format!("{:02}", (seconds % 3600) / 60)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_sizes_and_times() {
        crate::i18n::set_thread_language(Some(crate::i18n::Language::French));
        assert_eq!(bytes(12_400_000_000), "12,4 Go");
        assert_eq!(bytes(350_000_000), "350 Mo");
        assert_eq!(duration(40), "40 s");
        assert_eq!(duration(720), "12 min");
        assert_eq!(duration(7500), "2 h 05");
        crate::i18n::set_thread_language(Some(crate::i18n::Language::English));
        assert_eq!(bytes(12_400_000_000), "12.4 GB");
        crate::i18n::set_thread_language(None);
    }
}
