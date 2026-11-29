//! The consent window of Sherlock (lot A-11b, ADR 0031; redesigned in lot A-21b): drawn by the
//! compositor itself, above every surface, when Sherlock asks to run a tool that is not a read.
//! No board draws it: it follows the macOS permission dialogs, on the glass of the floating
//! panels. What it says of each step is in `consent_steps`.

use std::time::Duration;

use crate::color::{Color, Palette};

/// The panel, centered on each screen: its width, padding and radius (a floating panel's).
pub const WIDTH: f32 = 560.0;
pub const PADDING: f32 = 24.0;
pub const RADIUS: f32 = crate::metrics::PANEL_RADIUS;
/// The panel's height at most, as a share of the screen's: past it, its steps scroll.
pub const MAX_HEIGHT: f32 = 0.82;

/// Sherlock's head, top left, and the title beside it.
pub const HEAD: f32 = 40.0;
pub const HEAD_GAP: f32 = 14.0;
pub const TITLE_SIZE: f32 = 17.0;
pub const SUMMARY_SIZE: f32 = 13.0;
/// Between the title block and the steps, and between the steps and the buttons.
pub const SECTION_GAP: f32 = 18.0;

/// A step: its padding, the gap between two, its radius, the disc of its icon, the size of
/// its sentence and of the line under it, the height of a line of each.
pub const ROW_PADDING: f32 = 10.0;
pub const ROW_GAP: f32 = 6.0;
pub const ROW_RADIUS: f32 = 12.0;
pub const ICON_DISC: f32 = 32.0;
pub const ICON_GAP: f32 = 12.0;
pub const TEXT_SIZE: f32 = 13.5;
pub const TEXT_LINE: f32 = 22.0;
pub const META_SIZE: f32 = 11.5;
pub const META_LINE: f32 = 18.0;
/// Lines of a step's sentence at most: the rest ends with « … ».
pub const TEXT_LINES: usize = 3;
/// A value's pill: its padding on each side, its height, its radius.
pub const CHIP_PADDING: f32 = 6.0;
pub const CHIP_HEIGHT: f32 = 20.0;
pub const CHIP_RADIUS: f32 = 6.0;
/// A value's text, as a share of the sentence's size, and the room after its pill.
pub const CHIP_TEXT: f32 = 0.94;
pub const CHIP_GAP: f32 = 4.0;
/// Between the level of a step and its « Détails ».
pub const META_GAP: f32 = 12.0;
/// The icon in its disc, as a share of the disc.
pub const ICON_SHARE: f32 = 0.6;

/// The « Détails » of a step: its arguments as they came, in the code font.
pub const DETAILS_SIZE: f32 = 12.0;
pub const DETAILS_LINE: f32 = 18.0;
pub const DETAILS_COLUMNS: usize = 58;
pub const DETAILS_LINES: usize = 8;
/// The box of the details: its gap under the line above, its inner margin, its radius.
pub const DETAILS_GAP: f32 = 4.0;
pub const DETAILS_INSET: f32 = 8.0;
pub const DETAILS_RADIUS: f32 = 8.0;

/// The button of a destructive step, at its right, with its ring that fills while held.
pub const HOLD_WIDTH: f32 = 140.0;
pub const HOLD_HEIGHT: f32 = 30.0;
pub const HOLD_TEXT_SIZE: f32 = 12.5;
/// The ring: its side, its stroke, its margin in the button, the gap before the text, and the
/// opacity of its track.
pub const RING: f32 = 14.0;
pub const RING_WIDTH: f32 = 2.0;
pub const RING_INSET: f32 = 10.0;
pub const RING_GAP: f32 = 8.0;
pub const RING_TRACK: f32 = 0.35;

/// The two buttons, bottom right: their size, the gap between them, their radius.
pub const BUTTON_WIDTH: f32 = 124.0;
pub const BUTTON_HEIGHT: f32 = 34.0;
pub const BUTTON_GAP: f32 = 10.0;
pub const BUTTON_RADIUS: f32 = 10.0;
pub const BUTTON_SIZE: f32 = 13.5;

/// Pixels a notch of the wheel scrolls the steps; the bar that says they scroll: its width,
/// its margin, its shortest length, its opacity.
pub const SCROLL_STEP: f32 = 48.0;
pub const SCROLLBAR_WIDTH: f32 = 3.0;
pub const SCROLLBAR_INSET: f32 = 4.0;
pub const SCROLLBAR_MIN: f32 = 24.0;
pub const SCROLLBAR_OPACITY: f32 = 0.5;
/// The steps' viewport is never shorter than this.
pub const MIN_VIEWPORT: f32 = 80.0;
/// A button under the pointer is lit by this much white.
pub const HOVER_LIGHT: f32 = 0.1;

/// A plan (lot A-21): its steps at most.
pub const MAX_PLAN_STEPS: usize = 12;

/// The buttons do nothing this long after the window appears: a click or a key already on its
/// way grants nothing and refuses nothing.
pub const ARMING: Duration = Duration::from_millis(600);
/// How long « Autoriser » is held for a destructive tool (the reinforced consent), and the
/// button of a destructive step.
pub const HOLD: Duration = Duration::from_millis(1500);

/// The window comes in on this spring, from a little smaller and transparent; at once with
/// reduced motion.
pub const ENTRY_SPRING: crate::motion::Spring = crate::motion::OPEN_SPRING;
pub const ENTRY_SCALE: f32 = 0.96;

/// The colors of the window in a palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub scrim: Color,
    /// The glass of the panel, over the blur of what is behind: nearly opaque, so that nothing
    /// behind it reads through.
    pub panel: Color,
    pub border: Color,
    pub text: Color,
    pub secondary: Color,
    pub tertiary: Color,
    /// A step, the disc of its icon, a value's pill and its text.
    pub row: Color,
    pub disc: Color,
    pub icon: Color,
    pub chip: Color,
    pub chip_text: Color,
    /// A destructive step: its soft red, its word « Irréversible ».
    pub danger_row: Color,
    pub danger_text: Color,
    pub details: Color,
    pub deny: Color,
    pub deny_text: Color,
    pub allow: Color,
    /// « Autoriser » of a destructive tool, the button of a destructive step, and their ring.
    pub danger: Color,
    pub on_button: Color,
}

impl Colors {
    pub const fn of(palette: &Palette) -> Self {
        let glass = palette.menu_glass;
        Self {
            scrim: palette.scrim,
            panel: Color { a: 0.97, ..glass },
            border: palette.menu_border,
            text: palette.text_primary,
            secondary: palette.text_secondary,
            tertiary: palette.text_tertiary,
            row: palette.hover,
            disc: palette.card,
            icon: palette.blue_light,
            chip: palette.chip,
            chip_text: palette.text_primary,
            danger_row: Color {
                a: 0.14,
                ..palette.salmon
            },
            danger_text: palette.salmon_text,
            details: palette.text_code,
            deny: palette.chip,
            deny_text: palette.text_primary,
            allow: palette.accent,
            danger: palette.salmon,
            on_button: palette.text_on_accent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_reads_in_both_themes() {
        for p in [&Palette::DARK, &Palette::LIGHT] {
            let c = Colors::of(p);
            assert!(c.text.contrast(c.panel) >= 4.5, "{p:?}");
            assert!(c.secondary.contrast(c.panel) >= 4.5, "{p:?}");
            assert!(c.on_button.contrast(c.allow) >= 4.5, "{p:?}");
            assert!(c.on_button.contrast(c.danger) >= 4.5, "danger {p:?}");
            // « Refuser » and a value's pill are translucent, over the glass.
            let over = |fill: Color| c.panel.mix(fill, fill.a);
            assert!(c.deny_text.contrast(over(c.deny)) >= 4.5, "{p:?}");
            assert!(c.chip_text.contrast(over(c.chip)) >= 4.5, "{p:?}");
            assert!(c.danger_text.contrast(c.panel) >= 4.5, "{p:?}");
            assert!(
                c.panel.a >= 0.95,
                "nearly opaque glass: nothing behind it reads through"
            );
        }
    }
}
