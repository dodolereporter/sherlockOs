//! The projection chooser (lot D-39, redesigned in D-39c): Super + P, a panel of glass in the
//! middle of the main screen with four large cards, as on macOS and Windows; and the bubble that
//! says a screen was plugged in. Drawn by the compositor. No board draws them: the measures are
//! choices of the lot.

use std::time::Duration;

use crate::color::{Color, Palette};

/// A card: its size, the gap between two, its radius; the pictogram in it and the label under.
pub const CARD_WIDTH: f32 = 156.0;
pub const CARD_HEIGHT: f32 = 148.0;
pub const CARD_GAP: f32 = 12.0;
pub const CARD_RADIUS: f32 = 14.0;
pub const PICTOGRAM_WIDTH: f32 = 104.0;
pub const PICTOGRAM_HEIGHT: f32 = 64.0;
/// From the top of the card to the top of the pictogram, and from it to the label.
pub const PICTOGRAM_TOP: f32 = 22.0;
pub const LABEL_TOP: f32 = 98.0;
pub const LABEL_SIZE: f32 = 13.0;
pub const LABEL_LINE: f32 = 17.0;
/// The mark of the current projection, top right of its card: a disc and its check.
pub const CURRENT: f32 = 18.0;
pub const CURRENT_INSET: f32 = 10.0;
/// The panel: its padding, radius, title, and the line of Do not disturb under the cards.
pub const PADDING: f32 = 22.0;
pub const RADIUS: f32 = crate::metrics::PANEL_RADIUS;
pub const TITLE_SIZE: f32 = 17.0;
pub const TITLE_HEIGHT: f32 = 26.0;
pub const OPTION_SIZE: f32 = 12.0;
pub const OPTION_HEIGHT: f32 = 22.0;
pub const GAP: f32 = 16.0;
/// A card under the pointer, the selected one: how much they are lit.
pub const HOVER_LIGHT: f32 = 0.06;

/// The panel comes in and goes on this spring, from a little smaller and transparent; the
/// highlight slides from card to card this long. Nothing moves with reduced motion.
pub const SPRING: crate::motion::Spring = crate::motion::OPEN_SPRING;
pub const APPEAR_SCALE: f32 = 0.94;
pub const CLOSE: Duration = Duration::from_millis(160);
pub const SLIDE: Duration = Duration::from_millis(160);
/// Without a change of the choice for this long, the panel closes without applying it.
pub const IDLE_CLOSE: Duration = Duration::from_secs(3);
/// When the screens change, they show black and come back from it this long; a screen plugged
/// in comes from black this long.
pub const TRANSITION: Duration = Duration::from_millis(320);
pub const ARRIVAL: Duration = Duration::from_millis(450);

/// The bubble of a screen plugged in, at the top of the main screen: its size, its margin, its
/// radius, its text, its button « Changer », how long it stays.
pub const BUBBLE_WIDTH: f32 = 420.0;
pub const BUBBLE_HEIGHT: f32 = 56.0;
pub const BUBBLE_TOP: f32 = 24.0;
pub const BUBBLE_RADIUS: f32 = 16.0;
pub const BUBBLE_ICON: f32 = 28.0;
pub const BUBBLE_TEXT_SIZE: f32 = 13.0;
pub const BUBBLE_BUTTON_WIDTH: f32 = 92.0;
pub const BUBBLE_BUTTON_HEIGHT: f32 = 30.0;
pub const BUBBLE_STAYS: Duration = Duration::from_secs(6);
/// Characters of the screen's name at most, in the bubble.
pub const BUBBLE_NAME: usize = 32;

pub mod text {
    use crate::i18n::Tr;

    pub const TITLE: Tr = Tr("compositor-projection-title");
    pub const LAPTOP: Tr = Tr("compositor-projection-laptop");
    pub const DUPLICATE: Tr = Tr("compositor-projection-duplicate");
    pub const EXTEND: Tr = Tr("compositor-projection-extend");
    pub const SECOND: Tr = Tr("compositor-projection-second");
    pub const DO_NOT_DISTURB_ON: Tr = Tr("compositor-projection-dnd-on");
    pub const DO_NOT_DISTURB_OFF: Tr = Tr("compositor-projection-dnd-off");
    pub const CHANGE: Tr = Tr("compositor-plugged-change");

    /// « Écran Acer HA240Y branché — Étendre ».
    pub fn plugged(name: &str, choice: &str) -> String {
        crate::t!("compositor-plugged", name = name, choice = choice)
    }
}

pub use crate::pictograms::{Picture, pictogram};

/// The colors of the panel and of the bubble in a palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    /// The glass, nearly opaque, over the blur of what is behind.
    pub panel: Color,
    pub border: Color,
    pub text: Color,
    pub secondary: Color,
    pub card: Color,
    pub hover: Color,
    /// The selected card: its ring and its glow.
    pub selected: Color,
    pub selected_glow: Color,
    /// The mark of the current projection.
    pub current: Color,
    pub on_current: Color,
    /// A screen lit in a pictogram, its glow, and one off.
    pub lit: Color,
    pub glow: Color,
    pub off: Color,
    pub button: Color,
    pub on_button: Color,
}

impl Colors {
    pub const fn of(palette: &Palette) -> Self {
        Self {
            panel: Color {
                a: 0.96,
                ..palette.menu_glass
            },
            border: palette.menu_border,
            text: palette.text_primary,
            secondary: palette.text_secondary,
            // A little lighter than the glass in the dark theme, darker in the light one.
            card: Color {
                a: 1.0,
                ..palette.menu_glass.mix(palette.text_primary, 0.07)
            },
            hover: palette.hover,
            selected: palette.accent,
            selected_glow: palette.accent_soft,
            current: palette.accent,
            on_current: palette.text_on_accent,
            lit: palette.blue_light,
            glow: Color {
                a: 0.22,
                ..palette.blue
            },
            off: palette.text_tertiary,
            button: palette.chip,
            on_button: palette.text_primary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_reads_in_both_themes() {
        for p in [&Palette::DARK, &Palette::LIGHT] {
            let c = Colors::of(p);
            assert!(c.text.contrast(c.panel) >= 4.5, "{p:?}");
            assert!(c.text.contrast(c.card) >= 4.5, "{p:?}");
            assert!(c.on_current.contrast(c.current) >= 4.5, "{p:?}");
            assert!(c.secondary.contrast(c.panel) >= 4.5, "{p:?}");
            assert!(c.panel.a >= 0.95, "nothing behind reads through");
        }
    }
}
