//! The previews of an application's windows above its dock icon (lot D-50), as the taskbar of
//! Windows shows them: the compositor draws a strip of glass over the icon, one card per window
//! with its title and a live miniature. No board draws it: the measures are choices of the lot,
//! taken from the dock menu and Mission Control, to review with the design. See "Window
//! previews" in `docs/compositor.md` and `docs/dock.md`.

use std::time::Duration;

use crate::{
    color::{Color, Palette},
    dock, metrics, mission_control as mc, motion,
};

/// How long the pointer rests on an icon with several windows before the strip opens.
pub const OPEN_DELAY: Duration = Duration::from_millis(400);
/// How long the pointer may be off both the icon and the strip, on its way from one to the
/// other, before the strip closes.
pub const LEAVE_DELAY: Duration = dock::HIDE_DELAY;
/// Gap between the icon and the strip: the one of the dock menu.
pub const GAP: f32 = dock::MENU_GAP;
/// Space kept between the strip and the edges of the screen.
pub const SCREEN_MARGIN: f32 = 8.0;
/// Padding of the strip around its cards, and gap between two cards.
pub const PADDING: f32 = 8.0;
pub const CARD_GAP: f32 = 4.0;
/// A card: its width (narrower, down to the minimum, when the cards do not fit the screen), its
/// padding, the row of its title above the miniature, its radius.
pub const CARD_WIDTH: f32 = 216.0;
pub const CARD_MIN_WIDTH: f32 = 96.0;
pub const CARD_PADDING: f32 = 8.0;
pub const TITLE_HEIGHT: f32 = 28.0;
pub const CARD_RADIUS: f32 = metrics::MENU_RADIUS;
/// The room of the miniature: its height, its width the card's; the window keeps its
/// proportions inside it, centered.
pub const MINIATURE_HEIGHT: f32 = 128.0;
pub const MINIATURE_RADIUS: f32 = 6.0;
/// Radius of the strip: a floating panel's.
pub const RADIUS: f32 = metrics::PANEL_RADIUS;
/// The « × » of the card under the pointer, at the right of its title, as on Windows.
pub const CLOSE_SIZE: f32 = 22.0;
/// Accent border of the card chosen with the keyboard.
pub const SELECTED_BORDER: f32 = mc::THUMBNAIL_ACTIVE_BORDER;
/// The strip fades in and out, growing from this scale towards its icon, as the dock menu.
pub const APPEAR: Duration = motion::FADE;
pub const APPEAR_SCALE: f64 = dock::MENU_SCALE as f64;
/// The window of the card under the pointer comes forward, the others behind a dim, in this
/// time.
pub const PEEK_FADE: Duration = motion::FADE;

/// The colors of the strip in a palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub panel: Color,
    pub border: Color,
    /// Behind the card under the pointer.
    pub hover: Color,
    pub selected: Color,
    pub title: Color,
    /// The « × », and the red it turns under the pointer.
    pub close: Color,
    pub close_hover: Color,
    pub close_icon: Color,
    /// Laid over the other windows while one is put forward.
    pub dim: Color,
}

impl Colors {
    pub const fn of(palette: &Palette) -> Self {
        Self {
            // The dock's glass, translucent over the blur behind it, not the menus' navy (lot
            // D-72).
            panel: palette.dock_glass,
            border: palette.dock_border,
            hover: palette.hover,
            selected: palette.accent,
            title: palette.text_primary,
            close: palette.chip,
            close_hover: palette.salmon,
            close_icon: palette.text_primary,
            dim: palette.scrim,
        }
    }
}

// A card holds its title and its « × », even at its narrowest.
const _: () = {
    assert!(CARD_MIN_WIDTH >= 2.0 * CARD_PADDING + 2.0 * CLOSE_SIZE);
    assert!(CLOSE_SIZE <= TITLE_HEIGHT);
    assert!(CARD_MIN_WIDTH <= CARD_WIDTH);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Theme;

    #[test]
    fn the_strip_has_the_glass_of_the_dock() {
        for theme in [Theme::Dark, Theme::Light] {
            let palette = theme.palette();
            let colors = Colors::of(palette);
            assert_eq!(colors.panel, palette.dock_glass, "{theme:?}");
            assert_eq!(colors.border, palette.dock_border, "{theme:?}");
        }
    }

    #[test]
    fn the_titles_read_on_the_strip_in_both_themes() {
        for theme in [Theme::Dark, Theme::Light] {
            let colors = Colors::of(theme.palette());
            // The glass over the desktop, as the dock's.
            let panel = colors.panel.over(theme.palette().desktop);
            assert!(colors.title.contrast(panel) >= 4.5, "{theme:?}");
        }
    }
}
