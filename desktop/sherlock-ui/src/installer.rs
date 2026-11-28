//! The installer, `sherlockos-installer` (lot S-21): a sheet of glass over the system screen's
//! background, as macOS's setup assistant, with Sherlock above it and a sentence of his for each
//! page. No board draws it: the identity's rules and the boards of the installer's disk and
//! installation steps inspire it. Sizes in logical pixels; those that follow the screen use
//! [`fit`]. See `docs/installer.md`.

use crate::motion::{self, Spring};

/// The sheet: as wide as this, at most `SHEET_SHARE` of the screen's width.
pub const SHEET_WIDTH: f32 = 720.0;
pub const SHEET_SHARE: f32 = 0.9;
/// Its height on the reference screen (1440 × 900), and the share of the screen's height it
/// never goes over.
pub const SHEET_HEIGHT: f32 = 600.0;
pub const SHEET_HEIGHT_SHARE: f32 = 0.78;
pub const SHEET_RADIUS: f32 = 26.0;
pub const SHEET_PADDING: f32 = 36.0;

/// Sherlock above the sheet, in his bubble, and his sentence beside him.
pub const MASCOT: f32 = 92.0;
pub const MASCOT_GAP: f32 = 16.0;
pub const SAYING_SIZE: f32 = 14.0;
pub const SAYING_PADDING: [f32; 2] = [10.0, 16.0];
pub const SAYING_RADIUS: f32 = 16.0;
pub const SAYING_MAX_WIDTH: f32 = 420.0;

/// The page's title and text.
pub const TITLE_SIZE: f32 = 30.0;
pub const TEXT_GAP: f32 = 8.0;
pub const CONTENT_GAP: f32 = 24.0;
pub const ROW_GAP: f32 = 10.0;

/// A choice of the pages (language, keyboard, disk): a card that turns green when chosen.
pub const CHOICE_HEIGHT: f32 = 52.0;
pub const CHOICE_RADIUS: f32 = 14.0;
pub const CHOICE_PADDING: [f32; 2] = [10.0, 16.0];
pub const CHOICE_ICON: f32 = 22.0;

/// The bar that shows a disk before and after, and its labels.
pub const DISK_BAR_HEIGHT: f32 = 26.0;
pub const DISK_BAR_RADIUS: f32 = 8.0;
pub const DISK_LABEL_SIZE: f32 = 11.5;
pub const DISK_LABEL_PADDING: f32 = 8.0;
pub const DISK_BAR_GAP: f32 = 2.0;

/// The labels of the summary's lines.
pub const SUMMARY_LABEL_WIDTH: f32 = 140.0;

/// The buttons at the bottom of the sheet, and the dots of the steps between them.
pub const BUTTON_WIDTH: f32 = 140.0;
pub const DOT: f32 = 7.0;
pub const DOT_GAP: f32 = 8.0;

/// A field of the account page.
pub const FIELD_WIDTH: f32 = 380.0;

/// A page that arrives slides in by this much, on this spring; the one that leaves fades.
pub const PAGE_SLIDE: f32 = 48.0;
pub const PAGE_SPRING: Spring = motion::OPEN_SPRING;

/// How much of the sizes a screen keeps: 1 on the reference screen and above, less on a small
/// laptop, never under 0.75.
pub fn fit(height: f32) -> f32 {
    (height / 900.0).clamp(0.75, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_fits_small_screens() {
        for (width, height) in [(1366.0_f32, 768.0_f32), (1280.0, 720.0), (1920.0, 1080.0)] {
            let sheet = (SHEET_HEIGHT * fit(height)).min(height * SHEET_HEIGHT_SHARE);
            let above = MASCOT * fit(height) + MASCOT_GAP;
            assert!(sheet + above < height * 0.95, "{width}x{height}");
            assert!(SHEET_WIDTH.min(width * SHEET_SHARE) <= width);
        }
    }
}
