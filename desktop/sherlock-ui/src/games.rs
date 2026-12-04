//! The Games interface of the game mode (ADR 0062, lot J-24): its sizes, colors, styles and
//! texts, after the « Mode jeu » board (`docs/design/planches/Jeu.dc.html`). A full-screen
//! window driven by a controller: every focusable part has a ring of the accent when focused.

use std::time::Duration;

use crate::color::Color;
use crate::i18n::Tr;

/// The board's screen: the interface's sizes grow from it with the screen, up to `MAX_SCALE`
/// (a television at 1080p and two metres reads them as the board at 50 cm).
pub const REFERENCE: (f32, f32) = (1440.0, 900.0);
pub const MAX_SCALE: f32 = 2.0;
/// The veil of the board's chips and of the texts over a game's picture.
pub const VEIL: Color = Color::rgba(8, 15, 28, 0.55);
/// The chips and the secondary buttons on a picture, in the light board.
pub const CHIP_LIGHT: Color = Color::rgba(255, 255, 255, 0.72);
/// The chips on a picture in the dark theme: a light glass, so that they never float.
pub const CHIP_DARK: Color = Color::rgba(255, 255, 255, 0.10);
/// The margin around everything, the header's height, the gap between the parts.
pub const MARGIN: f32 = 48.0;
pub const TOP: f32 = 24.0;
pub const HEADER_HEIGHT: f32 = 48.0;
pub const GAP: f32 = 24.0;
/// Between a title and what it titles, between two words of a line.
pub const TIGHT: f32 = 8.0;
pub const SMALL_GAP: f32 = 14.0;
/// The header's buttons: height, padding, radius; the tabs' group around them.
pub const TAB_HEIGHT: f32 = 44.0;
pub const TAB_PADDING: f32 = 16.0;
pub const TAB_RADIUS: f32 = 12.0;
pub const TABS_PADDING: f32 = 4.0;
pub const TABS_RADIUS: f32 = 16.0;
/// Narrower than this, the header leaves the « Mode jeu actif » pill out.
pub const HEADER_NARROW: f32 = 1400.0;
/// The « Mode jeu actif » pill.
pub const PILL_HEIGHT: f32 = 32.0;
pub const PILL_RADIUS: f32 = 16.0;
pub const DOT: f32 = 8.0;
/// A count beside a tab (the downloads).
pub const BADGE: f32 = 22.0;
/// The « Reprendre » panel and the side panel: height, radius, padding.
pub const HERO_HEIGHT: f32 = 388.0;
pub const SIDE_WIDTH: f32 = 440.0;
pub const PANEL_RADIUS: f32 = 24.0;
pub const PANEL_PADDING: f32 = 20.0;
pub const HERO_PADDING: f32 = 40.0;
/// The words of the hero sit on the left of its picture.
pub const HERO_WORDS: f32 = 420.0;
/// A game's logo on its picture, at most.
pub const LOGO_SIZE: (f32, f32) = (420.0, 120.0);
/// The panel's title, the hero's.
pub const HERO_TITLE_SIZE: f32 = 44.0;
pub const SECTION_TITLE_SIZE: f32 = 20.0;
/// The texts, larger than the desktop's: the game mode is read from the sofa too.
pub const BODY_SIZE: f32 = 16.0;
pub const META_SIZE: f32 = 14.0;
pub const OVERLINE_SIZE: f32 = 12.5;
pub const NAME_SIZE: f32 = 15.0;
pub const BADGE_SIZE: f32 = 13.0;
/// The hero's big buttons.
pub const PLAY_HEIGHT: f32 = 52.0;
pub const PLAY_RADIUS: f32 = 14.0;
pub const PLAY_SIZE: f32 = 17.0;
pub const PLAY_PADDING: [f32; 2] = [14.0, 30.0];
pub const ACTION_PADDING: [f32; 2] = [15.0, 22.0];
/// A chip of the hero (Proton, the card, the controller).
pub const CHIP_PADDING: [f32; 2] = [5.0, 11.0];
pub const CHIP_RADIUS: f32 = 8.0;
pub const CHIP_SIZE: f32 = 13.0;
/// A line of the side panel.
pub const ROW_HEIGHT: f32 = 48.0;
/// The two cards' choice: its radius, each choice's.
pub const SEGMENTS_RADIUS: f32 = 11.0;
pub const SEGMENT_RADIUS: f32 = 8.0;
/// The library's grid: columns, the gap.
pub const COLUMNS: usize = 6;
pub const GRID_GAP: f32 = 16.0;
/// A grid's title and the gap under it.
pub const GRID_TITLE: f32 = 42.0;
/// A cover, tall as Steam's (600 by 900), on a shelf and in the grid.
pub const SHELF_COVER_WIDTH: f32 = 127.0;
pub const COVER_HEIGHT: f32 = 190.0;
pub const COVER_RADIUS: f32 = 16.0;
/// The words under a cover.
pub const UNDER_COVER: f32 = 34.0;
/// Covers of a shelf at most.
pub const SHELF_MAX: usize = 40;
/// The ring and the glow of the focused part, its growth.
pub const RING: f32 = 3.0;
pub const GLOW: f32 = 36.0;
pub const FOCUS_SCALE: f32 = 1.07;
/// The covers decoded at this height at most: enough for a 4K screen's grid.
pub const COVER_PIXELS: u32 = 450;
pub const HERO_PIXELS: u32 = 900;
pub const LOGO_PIXELS: u32 = 240;
/// Pictures cropped to their boxes kept at most, before they are made again.
pub const CROPS_KEPT: usize = 400;
/// « Prêt à jouer » warns below this much room on the game's disk.
pub const READY_SPACE: u64 = 2_000_000_000;
/// Sherlock's steps come one after the other, all shown after this.
pub const STEP_EVERY: Duration = Duration::from_millis(300);
pub const STEPS_SHOWN: Duration = Duration::from_millis(1500);
/// The background's picture: this wide, blurred by this much, shown this strongly.
pub const BACKDROP_PIXELS: u32 = 320;
pub const BACKDROP_BLUR: f32 = 9.0;
pub const BACKDROP_OPACITY: f32 = 0.6;
/// How far the background slides per column of the focus, up to that many columns.
pub const PARALLAX_STEP: f32 = 6.0;
pub const PARALLAX_COLUMNS: usize = 8;
/// A game's page and the sheets over it.
pub const PAGE_WIDTH: f32 = 880.0;
pub const PAGE_PICTURE: f32 = 0.62;
pub const SHEET_WIDTH: f32 = 620.0;
pub const SHERLOCK_SHEET_HEIGHT: f32 = 760.0;
pub const SHEET_RADIUS: f32 = 24.0;
pub const SHEET_PADDING: f32 = 28.0;
pub const CHOICE_PADDING: f32 = 14.0;
pub const PROGRESS_HEIGHT: f32 = 8.0;
/// A figure of a game's page (« 42 h », « 12,4 Go »).
pub const FIGURE_SIZE: f32 = 22.0;
pub const FIGURE_GAP: f32 = 36.0;
/// A row of the downloads: its height, its cover.
pub const DOWNLOAD_HEIGHT: f32 = 112.0;
pub const DOWNLOAD_COVER: (f32, f32) = (60.0, 90.0);
/// The hints of the controller's buttons at the bottom.
pub const HINT_SIZE: f32 = 14.0;
pub const BUTTON_GLYPH: f32 = 26.0;
pub const GLYPH_PADDING: f32 = 8.5;
/// A shape drawn in a button's mark.
pub const GLYPH_SHAPE: f32 = 15.0;
/// How long a destructive action is held, its frame's fill.
pub const HOLD: Duration = Duration::from_millis(1200);
/// The on-screen keyboard: its width, a key's height and radius, the field's height.
pub const KEYBOARD_WIDTH: f32 = 900.0;
pub const KEY_HEIGHT: f32 = 52.0;
pub const KEY_RADIUS: f32 = 10.0;
pub const KEY_SIZE: f32 = 18.0;
pub const FIELD_HEIGHT: f32 = 56.0;
/// The icon of an empty page, of a controller's card.
pub const EMPTY_ICON: f32 = 48.0;
pub const CONTROLLER_ICON: f32 = 32.0;
/// The Quick Access menu: its width, its margin, a part's padding, a tool's height, an icon.
pub const QUICK_WIDTH: f32 = 440.0;
pub const QUICK_MARGIN: f32 = 24.0;
pub const QUICK_CELL_PADDING: f32 = 14.0;
pub const QUICK_TOOL_HEIGHT: f32 = 92.0;
pub const QUICK_ICON: f32 = 20.0;
pub const FOOTER_HEIGHT: f32 = 32.0;
/// The onboarding of the game mode (lot J-34): its column, Sherlock's tile, a service's card,
/// a tile « Bientôt », the frame left for a service's own sign-in window, a button tried, the
/// steps' marks, and how long « Connecté » glows.
pub const ONBOARD_WIDTH: f32 = 920.0;
pub const SHERLOCK_TILE: f32 = 120.0;
pub const WELCOME_TITLE_SIZE: f32 = 40.0;
pub const SERVICE_HEIGHT: f32 = 96.0;
pub const SERVICE_ICON: f32 = 28.0;
pub const SERVICE_BADGE: f32 = 52.0;
pub const SOON_HEIGHT: f32 = 56.0;
pub const SOON_COLUMNS: usize = 3;
pub const CONNECT_SLOT: (f32, f32) = (820.0, 470.0);
pub const TRY_GLYPH: f32 = 58.0;
pub const STEP_MARK: f32 = 28.0;
pub const STEP_LINE: f32 = 36.0;
pub const CONNECTED_GLOW: Duration = Duration::from_millis(1600);
/// The discs behind the onboarding, as the desktop's: their size (a share of the screen's
/// height) and their center (shares of its width and height). Only the top and left edges cut
/// a disc: a part laid out past the right or the bottom one would be squeezed.
pub const DISCS: [(f32, f32, f32); 3] =
    [(0.95, 0.06, -0.12), (0.34, 0.86, 0.66), (0.16, 0.76, 0.17)];

/// The families of controllers whose buttons carry different marks (lot J-28).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Family {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
}

/// A button by its place, as the Linux gamepad specification names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    South,
    East,
    West,
    North,
    Shoulders,
    Start,
}

/// What a button carries: letters, as printed on it (not translated), or a shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Letters(&'static str),
    Cross,
    Circle,
    Square,
    Triangle,
}

/// The mark of `button` on a controller of `family`. Nintendo's letters are swapped with
/// Xbox's: its bottom button is B, its right one A.
pub fn face(family: Family, button: Button) -> Face {
    use Button::*;
    match (family, button) {
        (Family::PlayStation, South) => Face::Cross,
        (Family::PlayStation, East) => Face::Circle,
        (Family::PlayStation, West) => Face::Square,
        (Family::PlayStation, North) => Face::Triangle,
        (Family::PlayStation, Shoulders) => Face::Letters("L1 R1"),
        (Family::PlayStation, Start) => Face::Letters("Options"),
        (Family::Nintendo, South) => Face::Letters("B"),
        (Family::Nintendo, East) => Face::Letters("A"),
        (Family::Nintendo, West) => Face::Letters("Y"),
        (Family::Nintendo, North) => Face::Letters("X"),
        (Family::Nintendo, Shoulders) => Face::Letters("L R"),
        (Family::Nintendo, Start) => Face::Letters("+"),
        (Family::Xbox, South) => Face::Letters("A"),
        (Family::Xbox, East) => Face::Letters("B"),
        (Family::Xbox, West) => Face::Letters("X"),
        (Family::Xbox, North) => Face::Letters("Y"),
        (Family::Xbox, Shoulders) => Face::Letters("LB RB"),
        (Family::Xbox, Start) => Face::Letters("Menu"),
    }
}

/// The drawing of a shape, on a grid of 24 with rounded ends, tinted by the one who draws it.
pub fn shape_svg(face: Face) -> Option<&'static str> {
    Some(match face {
        Face::Cross => {
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.2" stroke-linecap="round"><path d="M7 7l10 10M17 7L7 17"/></svg>"#
        }
        Face::Circle => {
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.2"><circle cx="12" cy="12" r="6.5"/></svg>"#
        }
        Face::Square => {
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.2" stroke-linejoin="round"><rect x="6.5" y="6.5" width="11" height="11" rx="1"/></svg>"#
        }
        Face::Triangle => {
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.2" stroke-linejoin="round"><path d="M12 6l6.5 11h-13z"/></svg>"#
        }
        Face::Letters(_) => return None,
    })
}
/// Sherlock's words at the bottom of the side panel.
pub const SHERLOCK_SIZE: f32 = 14.0;
/// Below this much free space, the « Prêt à jouer » panel does not show it as fine.
pub const LOW_SPACE: u64 = 20_000_000_000;
/// The movements: the focused cover growing, a screen coming in (and from how far below), the
/// background crossing to another game, the parallax, a shelf sliding, the placeholders'
/// breath and their opacity's bounds.
pub const FOCUS_GROW: Duration = Duration::from_millis(150);
pub const SCREEN_ENTER: Duration = Duration::from_millis(260);
pub const SCREEN_RISE: f32 = 18.0;
pub const BACKDROP_FADE: Duration = Duration::from_millis(420);
pub const PARALLAX_MOVE: Duration = Duration::from_millis(500);
pub const SHELF_SLIDE: Duration = Duration::from_millis(220);
pub const SKELETON_PERIOD: Duration = Duration::from_millis(1400);
pub const SKELETON_ALPHA: (f32, f32) = (0.05, 0.12);

/// The styles, for the programs that draw with iced.
#[cfg(feature = "iced")]
mod style {
    use iced::gradient::Linear;
    use iced::widget::{button, container, float};
    use iced::{Background, Border, Gradient, Radians, Shadow, Theme, Vector, border};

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

    /// `color` at the opacity `a`.
    fn faded(color: Color, a: f32) -> Color {
        Color { a, ..color }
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

    /// The group of the tabs, a soft glass.
    pub fn tabs(theme: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(palette(theme).neutral_soft.into())),
            border: border::rounded(TABS_RADIUS),
            ..container::Style::default()
        }
    }

    /// A count beside a tab.
    pub fn badge(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.accent.into())),
            text_color: Some(p.text_on_accent.into()),
            border: border::rounded(BADGE / 2.0),
            ..container::Style::default()
        }
    }

    /// Over the blurred picture behind everything: light at the top, the page's own color
    /// lower down, where the texts are.
    pub fn backdrop_scrim(theme: &Theme) -> container::Style {
        let base = palette(theme).game;
        let gradient = Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, faded(base, 0.35).into())
            .add_stop(0.45, faded(base, 0.78).into())
            .add_stop(1.0, faded(base, 0.97).into());
        container::Style {
            background: Some(Background::Gradient(Gradient::Linear(gradient))),
            ..container::Style::default()
        }
    }

    /// Over a game's sharp picture, on the side of its words: they stay readable whatever the
    /// picture.
    pub fn words_scrim(theme: &Theme) -> container::Style {
        let base = palette(theme).game;
        let gradient = Linear::new(Radians(std::f32::consts::FRAC_PI_2))
            .add_stop(0.0, faded(base, 0.94).into())
            .add_stop(0.4, faded(base, 0.72).into())
            .add_stop(0.85, faded(base, 0.0).into());
        container::Style {
            background: Some(Background::Gradient(Gradient::Linear(gradient))),
            border: border::rounded(PANEL_RADIUS),
            ..container::Style::default()
        }
    }

    /// Under a game page's picture: it melts into the page.
    pub fn page_scrim(theme: &Theme) -> container::Style {
        let base = palette(theme).game;
        let gradient = Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, faded(base, 0.15).into())
            .add_stop(0.55, faded(base, 0.55).into())
            .add_stop(1.0, base.into());
        container::Style {
            background: Some(Background::Gradient(Gradient::Linear(gradient))),
            ..container::Style::default()
        }
    }

    /// The veil a new screen comes in under, `alpha` its opacity.
    pub fn veil(opacity: f32) -> impl Fn(&Theme) -> container::Style {
        move |theme| container::Style {
            background: Some(Background::Color(
                faded(palette(theme).game, opacity).into(),
            )),
            ..container::Style::default()
        }
    }

    /// The glow under the focused cover.
    pub fn glow(theme: &Theme) -> float::Style {
        float::Style {
            shadow: Shadow {
                color: faded(palette(theme).accent, 0.55).into(),
                offset: Vector::new(0.0, 8.0),
                blur_radius: GLOW,
            },
            shadow_border_radius: border::radius(COVER_RADIUS),
        }
    }

    /// A line between two rows of a panel.
    pub fn divider(theme: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(palette(theme).divider.into())),
            ..container::Style::default()
        }
    }

    /// The two cards' choice of the side panel, as the board draws it.
    pub fn segments(theme: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(palette(theme).neutral_soft.into())),
            border: border::rounded(SEGMENTS_RADIUS),
            ..container::Style::default()
        }
    }

    /// One of them, cream when it is the one the games run on.
    pub fn segment(chosen: bool) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = palette(theme);
            container::Style {
                background: chosen.then(|| Background::Color(p.cream.into())),
                text_color: Some(
                    if chosen {
                        p.text_on_cream
                    } else {
                        p.text_secondary
                    }
                    .into(),
                ),
                border: border::rounded(SEGMENT_RADIUS),
                ..container::Style::default()
            }
        }
    }

    /// Over the game while the Quick Access menu is open: dimmed a little.
    pub fn quick_scrim(theme: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(faded(palette(theme).game, 0.45).into())),
            ..container::Style::default()
        }
    }

    /// A key of the on-screen keyboard.
    pub fn key(focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, status| {
            let p = palette(theme);
            let fill = match status {
                button::Status::Hovered | button::Status::Pressed => p.chip_hover,
                _ if focused => p.chip_hover,
                _ => p.neutral_soft,
            };
            button::Style {
                background: Some(Background::Color(fill.into())),
                text_color: p.text_primary.into(),
                border: ring(focused, KEY_RADIUS),
                ..button::Style::default()
            }
        }
    }

    /// The field of the on-screen keyboard.
    pub fn field(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.field.into())),
            text_color: Some(p.text_primary.into()),
            border: border::width(1.0).color(p.card_border).rounded(KEY_RADIUS),
            ..container::Style::default()
        }
    }

    /// Its caret.
    pub fn caret(theme: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(palette(theme).accent.into())),
            ..container::Style::default()
        }
    }

    /// A confirmation held: a salmon frame, ringed when focused.
    pub fn held(focused: bool) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = palette(theme);
            container::Style {
                background: Some(Background::Color(p.neutral_soft.into())),
                text_color: Some(p.salmon_text.into()),
                border: if focused {
                    border::width(RING).color(p.accent).rounded(PLAY_RADIUS)
                } else {
                    border::rounded(PLAY_RADIUS)
                },
                ..container::Style::default()
            }
        }
    }

    /// What fills it as it is held.
    pub fn hold_fill(theme: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(faded(palette(theme).salmon, 0.35).into())),
            border: border::rounded(PLAY_RADIUS - RING),
            ..container::Style::default()
        }
    }

    /// The ring of the focused cover, drawn over its picture.
    pub fn cover_ring(theme: &Theme) -> container::Style {
        container::Style {
            border: border::width(RING)
                .color(palette(theme).accent)
                .rounded(COVER_RADIUS),
            ..container::Style::default()
        }
    }

    /// A placeholder while the library loads, `alpha` the breath's opacity.
    pub fn skeleton(opacity: f32, radius: f32) -> impl Fn(&Theme) -> container::Style {
        move |theme| container::Style {
            background: Some(Background::Color(
                faded(palette(theme).text_primary, opacity).into(),
            )),
            border: border::rounded(radius),
            ..container::Style::default()
        }
    }

    /// A row of the downloads, ringed when focused.
    pub fn row(focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, status| {
            let p = palette(theme);
            let fill = match status {
                button::Status::Hovered | button::Status::Pressed => p.chip_hover,
                _ => p.neutral_soft,
            };
            button::Style {
                background: Some(Background::Color(fill.into())),
                text_color: p.text_primary.into(),
                border: ring(focused, PANEL_RADIUS),
                ..button::Style::default()
            }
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
    pub fn chip(theme: &Theme) -> container::Style {
        let p = palette(theme);
        let light = p.game.luminance() > 0.5;
        container::Style {
            background: Some(Background::Color(
                if light { CHIP_LIGHT } else { CHIP_DARK }.into(),
            )),
            border: border::width(1.0).color(p.card_border).rounded(CHIP_RADIUS),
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
                // On a light page the cream would not show: the text's color rings it there.
                border: if focused {
                    let ring = if p.game.luminance() > 0.5 {
                        p.text_primary
                    } else {
                        p.cream
                    };
                    border::width(RING).color(ring).rounded(PLAY_RADIUS)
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

    /// A cover, ringed when focused; its color shows until its picture is decoded.
    pub fn cover(focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, _status| button::Style {
            background: Some(Background::Color(palette(theme).desktop_discs[1].into())),
            text_color: palette(theme).text_primary.into(),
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

    /// A step of the onboarding in its line: done (the accent), the current one (cream, as a
    /// chosen tab), or to come.
    pub fn step_mark(done: bool, current: bool) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = palette(theme);
            let (fill, words) = if current {
                (p.cream, p.text_on_cream)
            } else if done {
                (p.accent, p.text_on_accent)
            } else {
                (p.neutral_soft, p.text_secondary)
            };
            container::Style {
                background: Some(Background::Color(fill.into())),
                text_color: Some(words.into()),
                border: if current {
                    border::width(2.0).color(p.accent).rounded(STEP_MARK / 2.0)
                } else {
                    border::rounded(STEP_MARK / 2.0)
                },
                ..container::Style::default()
            }
        }
    }

    /// The line between two steps, the accent once passed.
    pub fn step_line(done: bool) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = palette(theme);
            container::Style {
                background: Some(Background::Color(
                    if done { p.accent } else { p.divider }.into(),
                )),
                ..container::Style::default()
            }
        }
    }

    /// A service's card: the panel, its border the accent while « Connecté » glows (`glow`
    /// from 1 down to 0).
    pub fn service(glow: f32) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = palette(theme);
            let base = panel(theme);
            if glow <= 0.0 {
                return base;
            }
            container::Style {
                border: border::width(1.0 + RING * glow)
                    .color(faded(p.accent, glow.max(0.35)))
                    .rounded(PANEL_RADIUS),
                shadow: Shadow {
                    color: faded(p.accent, 0.45 * glow).into(),
                    offset: Vector::new(0.0, 6.0),
                    blur_radius: GLOW * glow,
                },
                ..base
            }
        }
    }

    /// A service's icon, on a soft square.
    pub fn service_badge(theme: &Theme) -> container::Style {
        container::Style {
            background: Some(Background::Color(palette(theme).neutral_soft.into())),
            border: border::rounded(14.0),
            ..container::Style::default()
        }
    }

    /// A service of « Bientôt »: a quiet tile, no action.
    pub fn soon(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.terminal_block.into())),
            text_color: Some(p.text_secondary.into()),
            border: border::width(1.0).color(p.divider).rounded(16.0),
            ..container::Style::default()
        }
    }

    /// The dot of a service's state: `fine` the accent, the amber otherwise.
    pub fn presence(fine: bool) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = palette(theme);
            container::Style {
                background: Some(Background::Color(
                    if fine { p.accent } else { p.amber }.into(),
                )),
                border: border::rounded(DOT / 2.0),
                ..container::Style::default()
            }
        }
    }

    /// The place left for a service's own sign-in window, which the compositor centers over it.
    pub fn slot(theme: &Theme) -> container::Style {
        let p = palette(theme);
        container::Style {
            background: Some(Background::Color(p.terminal_block.into())),
            text_color: Some(p.text_secondary.into()),
            border: border::width(1.5)
                .color(p.card_border)
                .rounded(SHEET_RADIUS),
            shadow: Shadow {
                color: faded(p.shadow_base, 0.5 * p.shadow_base.a).into(),
                offset: Vector::new(0.0, 16.0),
                blur_radius: 48.0,
            },
            ..container::Style::default()
        }
    }

    /// A button of « Ta manette »: lit in the accent once tried.
    pub fn tried(lit: bool) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = palette(theme);
            container::Style {
                background: Some(Background::Color(
                    if lit { p.accent } else { p.neutral_soft }.into(),
                )),
                text_color: Some(
                    if lit {
                        p.text_on_accent
                    } else {
                        p.text_primary
                    }
                    .into(),
                ),
                border: border::rounded(TRY_GLYPH / 2.0),
                ..container::Style::default()
            }
        }
    }

    /// A disc behind the onboarding, of the desktop's colors.
    pub fn disc(which: usize, size: f32) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = palette(theme);
            let color = p.desktop_discs[which % p.desktop_discs.len()];
            container::Style {
                background: Some(Background::Color(faded(color, 0.45).into())),
                border: border::rounded(size / 2.0),
                ..container::Style::default()
            }
        }
    }

    /// A place to install games: the panel's color, the selection's when chosen, ringed when
    /// focused.
    pub fn place(chosen: bool, focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, _status| {
            let p = palette(theme);
            let base = panel(theme);
            button::Style {
                background: Some(Background::Color(
                    if chosen {
                        p.selected_row
                    } else {
                        p.terminal_block
                    }
                    .into(),
                )),
                text_color: p.text_primary.into(),
                border: if focused {
                    ring(true, PANEL_RADIUS)
                } else {
                    base.border
                },
                ..button::Style::default()
            }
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
    pub const HOME: Tr = Tr("games-home");
    pub const INSTALLED_SHELF: Tr = Tr("games-installed-shelf");
    pub const OWNED_SHELF: Tr = Tr("games-owned-shelf");
    pub const DETAILS: Tr = Tr("games-details");
    pub const HINT_TABS: Tr = Tr("games-hint-tabs");
    pub const PLAYTIME: Tr = Tr("games-playtime");
    pub const LAST_SESSION: Tr = Tr("games-last-session");
    pub const SIZE: Tr = Tr("games-size");
    pub const COMPAT: Tr = Tr("games-compat");
    pub const NEVER: Tr = Tr("games-never");
    pub const TODAY: Tr = Tr("games-today");
    pub const YESTERDAY: Tr = Tr("games-yesterday");
    pub const DOCUMENTS_CHIP: Tr = Tr("games-documents-chip");
    pub const FAVORITES: Tr = Tr("games-favorites");
    pub const FAVORITE_ADD: Tr = Tr("games-favorite-add");
    pub const FAVORITE_REMOVE: Tr = Tr("games-favorite-remove");
    pub const NO_FAVORITES: Tr = Tr("games-no-favorites");
    pub const NO_RECENT: Tr = Tr("games-no-recent");
    pub const HINT_LAUNCH: Tr = Tr("games-hint-launch");
    pub const CONTROLLERS: Tr = Tr("games-controllers");
    pub const NO_CONTROLLER: Tr = Tr("games-no-controller");
    pub const RUMBLE_TEST: Tr = Tr("games-rumble-test");
    pub const KIND_XBOX: Tr = Tr("games-kind-xbox");
    pub const KIND_PLAYSTATION: Tr = Tr("games-kind-playstation");
    pub const KIND_NINTENDO: Tr = Tr("games-kind-nintendo");
    pub const SEARCH: Tr = Tr("games-search");
    pub const SEARCH_EMPTY: Tr = Tr("games-search-empty");
    pub const KEY_SPACE: Tr = Tr("games-key-space");
    pub const KEY_DONE: Tr = Tr("games-key-done");
    pub const HINT_ERASE: Tr = Tr("games-hint-erase");
    pub const HINT_DONE: Tr = Tr("games-hint-done");
    pub const HINT_CLOSE: Tr = Tr("games-hint-close");
    pub const HINT_HOLD: Tr = Tr("games-hint-hold");
    pub const HOLD_UNINSTALL: Tr = Tr("games-hold-uninstall");
    pub const HOLD_REPAIR: Tr = Tr("games-hold-repair");
    pub const HOLD_PREFIX: Tr = Tr("games-hold-prefix");
    pub const QUICK_TITLE: Tr = Tr("games-quick-title");
    pub const VOLUME: Tr = Tr("games-volume");
    pub const MUTED_SOUND: Tr = Tr("games-muted-sound");
    pub const BRIGHTNESS: Tr = Tr("games-brightness");
    pub const WIFI: Tr = Tr("games-wifi");
    pub const WIFI_OFF: Tr = Tr("games-wifi-off");
    pub const BLUETOOTH: Tr = Tr("games-bluetooth");
    pub const ON: Tr = Tr("games-on");
    pub const OFF: Tr = Tr("games-off");
    pub const FPS_LIMIT: Tr = Tr("games-fps-limit");
    pub const FPS_NONE: Tr = Tr("games-fps-none");
    pub const FPS_MISSING: Tr = Tr("games-fps-missing");
    pub const POWER: Tr = Tr("games-power");
    pub const POWER_SAVER: Tr = Tr("games-power-saver");
    pub const POWER_BALANCED: Tr = Tr("games-power-balanced");
    pub const POWER_PERFORMANCE: Tr = Tr("games-power-performance");
    pub const SCREENSHOT: Tr = Tr("games-screenshot");
    pub const DISCORD: Tr = Tr("games-discord");
    pub const DISCORD_INSTALL: Tr = Tr("games-discord-install");
    pub const DISCORD_INSTALLING: Tr = Tr("games-discord-installing");
    pub const TERMINAL: Tr = Tr("games-terminal");
    pub const BACK_TO_DESKTOP: Tr = Tr("games-back-to-desktop");
    pub const QUIT_GAME: Tr = Tr("games-quit-game");
    pub const HOLD_QUIT: Tr = Tr("games-hold-quit");
    pub const QUITTING: Tr = Tr("games-quitting");
    pub const JOINING: Tr = Tr("games-joining");
    pub const WRONG_PASSWORD: Tr = Tr("games-wrong-password");
    pub const NOT_JOINED: Tr = Tr("games-not-joined");
    pub const NO_FLATPAK: Tr = Tr("games-no-flatpak");
    pub const NO_TERMINAL: Tr = Tr("games-no-terminal");
    pub const PASSWORD_FOR: Tr = Tr("games-password-for");
    pub const NOTIFICATIONS_MUTED: Tr = Tr("games-notifications-muted");
    pub const QUICK_SHERLOCK: Tr = Tr("games-quick-sherlock");
    pub const ASK_SHERLOCK: Tr = Tr("games-ask-sherlock");
    pub const HINT_SHERLOCK: Tr = Tr("games-hint-sherlock");
    pub const STEP_LOG: Tr = Tr("games-step-log");
    pub const STEP_TOOL: Tr = Tr("games-step-tool");
    pub const STEP_ANTICHEAT: Tr = Tr("games-step-anticheat");
    pub const STEP_PREFIX: Tr = Tr("games-step-prefix");
    pub const FIXED: Tr = Tr("games-fixed");
    pub const READY_DRIVER: Tr = Tr("games-ready-driver");
    pub const READY_DAMAGED: Tr = Tr("games-ready-damaged");
    pub const PLAY_ANYWAY: Tr = Tr("games-play-anyway");
    pub const READY_TITLE: Tr = Tr("games-ready-title");
    pub const LAUNCHERS: Tr = Tr("games-launchers");
    pub const OPEN_LAUNCHER: Tr = Tr("games-open-launcher");
    pub const READY: Tr = Tr("games-ready");
    pub const CONTROLLER: Tr = Tr("games-controller");
    pub const CONTROLLER_SEEN: Tr = Tr("games-controller-seen");
    pub const CONTROLLER_NONE: Tr = Tr("games-controller-none");
    pub const FREE_SPACE: Tr = Tr("games-free-space");
    pub const NONE: Tr = Tr("games-none");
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
    // The onboarding (lot J-34).
    pub const WELCOME_TITLE: Tr = Tr("games-welcome-title");
    pub const WELCOME_LINE: Tr = Tr("games-welcome-line");
    pub const WELCOME_START: Tr = Tr("games-welcome-start");
    pub const LATER: Tr = Tr("games-later");
    pub const NEXT: Tr = Tr("games-next");
    pub const TO_LIBRARY: Tr = Tr("games-to-library");
    pub const STEP_ACCOUNTS: Tr = Tr("games-onboarding-accounts-step");
    pub const STEP_CONTROLLER: Tr = Tr("games-onboarding-controller-step");
    pub const STEP_LIBRARY: Tr = Tr("games-onboarding-library-step");
    pub const STEP_READY: Tr = Tr("games-onboarding-ready-step");
    pub const ACCOUNTS: Tr = Tr("games-accounts");
    pub const ACCOUNTS_AGAIN: Tr = Tr("games-accounts-again");
    pub const ACCOUNTS_LINE: Tr = Tr("games-accounts-line");
    pub const SOON: Tr = Tr("games-soon");
    pub const SOON_LINE: Tr = Tr("games-soon-line");
    pub const SIGNED_IN: Tr = Tr("games-presence-signed-in");
    pub const SIGNED_OUT: Tr = Tr("games-presence-signed-out");
    pub const ABSENT: Tr = Tr("games-presence-absent");
    pub const INSTALLED_APP: Tr = Tr("games-presence-installed");
    pub const OPEN: Tr = Tr("games-presence-open");
    pub const INSTALLING: Tr = Tr("games-presence-installing");
    pub const SHOW: Tr = Tr("games-show");
    pub const CONNECT_STEAM_LINE: Tr = Tr("games-connect-steam-line");
    pub const CONNECT_DISCORD_LINE: Tr = Tr("games-connect-discord-line");
    pub const CONNECT_DONE: Tr = Tr("games-connect-done");
    pub const CONTROLLER_TITLE: Tr = Tr("games-onboarding-controller");
    pub const CONTROLLER_LINE: Tr = Tr("games-onboarding-controller-line");
    pub const CONTROLLER_MISSING: Tr = Tr("games-onboarding-controller-missing");
    pub const LIBRARY_TITLE: Tr = Tr("games-onboarding-library");
    pub const LIBRARY_LINE_ONBOARD: Tr = Tr("games-onboarding-library-line");
    pub const LIBRARY_NONE: Tr = Tr("games-onboarding-library-none");
    pub const DEFAULT: Tr = Tr("games-onboarding-default");
    pub const READY_LINE: Tr = Tr("games-onboarding-ready-line");
    pub const CHECK_STEAM: Tr = Tr("games-check-steam");
    pub const CHECK_NO_STEAM: Tr = Tr("games-check-no-steam");
    pub const CHECK_CONTROLLER: Tr = Tr("games-check-controller");
    pub const CHECK_NO_CONTROLLER: Tr = Tr("games-check-no-controller");
    pub const CHECK_DRIVER: Tr = Tr("games-check-driver");
    pub const CHECK_INTEGRATED: Tr = Tr("games-check-integrated");
    pub const CHECK_NO_LIBRARY: Tr = Tr("games-check-no-library");
    pub const HINT_LATER: Tr = Tr("games-hint-later");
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
    fn every_family_marks_its_buttons() {
        assert_eq!(face(Family::Xbox, Button::South), Face::Letters("A"));
        assert_eq!(face(Family::PlayStation, Button::South), Face::Cross);
        assert_eq!(face(Family::PlayStation, Button::East), Face::Circle);
        assert_eq!(face(Family::Nintendo, Button::South), Face::Letters("B"));
        assert_eq!(face(Family::Nintendo, Button::East), Face::Letters("A"));
        for shape in [Face::Cross, Face::Circle, Face::Square, Face::Triangle] {
            assert!(shape_svg(shape).is_some_and(|s| s.starts_with("<svg")));
        }
        assert!(shape_svg(Face::Letters("A")).is_none());
    }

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
