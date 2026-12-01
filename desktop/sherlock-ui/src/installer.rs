//! The installer, `sherlockos-installer` (lot S-21), laid out as the first start of Windows 11
//! (its OOBE), in the identity of SherlockOS: one large card of glass over the blurred
//! wallpaper; on its left a stage where Sherlock, animated as on the lock screen, reacts to each
//! step; on its right a question as a title, its large choices, and the buttons at the bottom
//! right. No board draws it. Sizes in logical pixels; the card follows the screen between its
//! margins and its largest size. See `docs/installer.md`.

use crate::motion::{self, Spring};

/// The card: as large as the screen allows within `CARD_MARGIN`, up to these sizes.
pub const CARD_MAX_WIDTH: f32 = 1280.0;
pub const CARD_MAX_HEIGHT: f32 = 800.0;
pub const CARD_MARGIN: f32 = 40.0;
pub const CARD_RADIUS: f32 = 28.0;

/// The stage on the left takes this share of the card; Sherlock stands in it, whole, his
/// sentence under him.
pub const STAGE_PORTION: u16 = 5;
pub const QUESTION_PORTION: u16 = 6;
pub const SHERLOCK_WIDTH: f32 = 380.0;
pub const SHERLOCK_HEIGHT: f32 = 480.0;
pub const STAGE_PADDING: f32 = 32.0;
pub const SAYING_SIZE: f32 = 15.0;
pub const SAYING_PADDING: [f32; 2] = [12.0, 18.0];
pub const SAYING_RADIUS: f32 = 18.0;
pub const SAYING_MAX_WIDTH: f32 = 380.0;

/// The question: its padding, title, text and the gaps between them.
pub const QUESTION_PADDING: [f32; 2] = [56.0, 56.0];
pub const TITLE_SIZE: f32 = 34.0;
pub const INTRO_SIZE: f32 = 15.0;
pub const TEXT_GAP: f32 = 10.0;
pub const CONTENT_GAP: f32 = 28.0;
pub const ROW_GAP: f32 = 10.0;

/// A large choice: a squircle card with its check once chosen.
pub const CHOICE_HEIGHT: f32 = 60.0;
pub const CHOICE_RADIUS: f32 = 16.0;
pub const CHOICE_PADDING: [f32; 2] = [10.0, 18.0];
pub const CHOICE_ICON: f32 = 22.0;
pub const CHOICE_TITLE_SIZE: f32 = 15.0;
/// An option under a choice (WPS Office under Office, lot S-30d): set in from the cards' edge.
pub const OPTION_PADDING: [f32; 2] = [0.0, 18.0];
/// The list of the keyboards scrolls past this height.
pub const LIST_MAX_HEIGHT: f32 = 330.0;

/// The disk before and after: its bars, their legend.
pub const DISK_BAR_HEIGHT: f32 = 22.0;
pub const DISK_BAR_RADIUS: f32 = 7.0;
pub const DISK_BAR_GAP: f32 = 2.0;
pub const LEGEND_DOT: f32 = 9.0;
pub const LEGEND_GAP: f32 = 14.0;
pub const LEGEND_SIZE: f32 = 12.0;

/// The recovery key of an encrypted disk, on the last page.
pub const RECOVERY_KEY_SIZE: f32 = 20.0;

/// The labels of the summary's lines.
pub const SUMMARY_LABEL_WIDTH: f32 = 150.0;

/// The buttons at the bottom right.
pub const BUTTON_WIDTH: f32 = 132.0;
pub const BUTTON_GAP: f32 = 12.0;

/// A field of the account page.
pub const FIELD_WIDTH: f32 = 400.0;

/// A question that arrives slides in by this much, on this spring.
pub const PAGE_SLIDE: f32 = 40.0;
pub const PAGE_SPRING: Spring = motion::OPEN_SPRING;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_fits_small_screens() {
        for (width, height) in [(1366.0_f32, 768.0_f32), (1280.0, 720.0)] {
            let card_height = CARD_MAX_HEIGHT.min(height - 2.0 * CARD_MARGIN);
            let used = 2.0 * QUESTION_PADDING[0]
                + TITLE_SIZE * 1.3
                + TEXT_GAP
                + INTRO_SIZE * 1.4
                + CONTENT_GAP
                + 4.0 * (CHOICE_HEIGHT + ROW_GAP)
                + CONTENT_GAP
                + 36.0;
            assert!(
                used <= card_height,
                "{width}x{height}: {used} > {card_height}"
            );
        }
    }
}
