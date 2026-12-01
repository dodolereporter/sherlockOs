//! The login screen, `sherlockos-greeter` (lot D-24, ADR 0026): the look of the lock screen
//! (`lock::screen`, whose sizes, colors and motions it takes), with the choice of the user and of
//! the session. macOS-like, as the author asked: no board draws it, the board of the login screen
//! inspires it. Every size is in logical pixels; those that follow the screen use
//! `lock::screen::fit`. See `docs/greeter.md`.

use std::time::Duration;

use crate::i18n::Tr;

use crate::motion::{self, Spring};

/// The choice of the user, under Sherlock's bubble, which is the only avatar (lot D-24d, as on
/// macOS): the name of the selected user, then, when there are several, a discreet row of small
/// pills, one per user and « Autre… » last. A single user: only the name.
pub const CHIP_HEIGHT: f32 = 24.0;
pub const CHIP_TEXT_SIZE: f32 = 12.0;
pub const CHIP_PADDING: f32 = 10.0;
/// A pill never grows wider than this: a longer name ends with « … ».
pub const CHIP_MAX_WIDTH: f32 = 120.0;
pub const CHIP_GAP: f32 = 6.0;
/// The gap between the name and the row of pills.
pub const CHIPS_GAP: f32 = 10.0;

/// Beside the name, while the password is typed and another user may be chosen (lot D-24h): a
/// discreet round button with `Icon::Back`, back to the choice of the user. No taller than the
/// line of the name, so that nothing moves when it shows; the same room is kept on the other
/// side, so that the name stays in the middle.
pub const BACK_BUTTON: f32 = 22.0;
pub const BACK_ICON: f32 = 14.0;
pub const BACK_GAP: f32 = 8.0;

/// The name of the user just chosen rises in on this spring; Sherlock looks at the pills for
/// `LOOK_AT_USER`, then back ahead.
pub const SWAP_SPRING: Spring = motion::OPEN_SPRING;
pub const LOOK_AT_USER: Duration = Duration::from_millis(1200);

/// The choice of the session under the pill: a segmented control of glass, discreet.
pub const SEGMENT_WIDTH: f32 = 96.0;
pub const SEGMENT_HEIGHT: f32 = 26.0;
pub const SEGMENT_TEXT_SIZE: f32 = 12.0;
pub const SEGMENT_PADDING: f32 = 2.0;
pub const SESSION_GAP: f32 = 12.0;
/// The thumb slides between the segments on this spring.
pub const SEGMENT_SPRING: Spring = motion::TOGGLE_SPRING;
/// A disabled segment is this opaque.
pub const DISABLED_OPACITY: f32 = 0.4;
/// The line of the other sessions under the control.
pub const OTHERS_TEXT_SIZE: f32 = 12.0;
pub const OTHERS_GAP: f32 = 6.0;
/// The gap between two sessions of that list.
pub const OTHERS_ROW_GAP: f32 = 20.0;

/// Once logged in, Sherlock is happy this long before the screen leaves. The background stays:
/// the compositor of the session starts from the same picture (lot D-24d).
pub const SUCCESS_HOLD: Duration = Duration::from_millis(700);

/// The arrival of the desktop once the session opens (the compositor, `arrival.rs`): the bar
/// slides down, the dock rises `ARRIVAL_STAGGER` later, on `ARRIVAL_SPRING`; only within
/// `ARRIVAL_WINDOW` after the compositor started.
pub const ARRIVAL_SPRING: Spring = motion::OPEN_SPRING;
pub const ARRIVAL_STAGGER: Duration = Duration::from_millis(60);
pub const ARRIVAL_WINDOW: Duration = Duration::from_secs(15);

/// The desktop revealed, at the opening of the session and at the unlock (lot D-24g): the
/// wallpaper comes from `ARRIVAL_ZOOM_FROM` back to its size over `ARRIVAL_ZOOM`, while the
/// blurred picture of the curtain leaves it; the windows reappear one after another, the front
/// one first, each fading in and growing as it opens, over `REAPPEAR`, `REAPPEAR_STAGGER`
/// apart, the last one starting `REAPPEAR_LAST` at the latest: all done within 800 ms.
pub const ARRIVAL_ZOOM_FROM: f64 = 1.05;
pub const ARRIVAL_ZOOM: Duration = Duration::from_millis(700);
pub const REAPPEAR: Duration = Duration::from_millis(250);
pub const REAPPEAR_STAGGER: Duration = Duration::from_millis(40);
pub const REAPPEAR_LAST: Duration = Duration::from_millis(500);

/// The texts of the screen.
pub const OTHER: Tr = Tr("greeter-other");
/// The label of the back button, for whoever cannot see its icon (its tooltip).
pub const BACK: Tr = Tr("greeter-back");
pub const USER_NAME: Tr = Tr("greeter-user-name");
pub const DESKTOP: Tr = Tr("greeter-desktop");
pub const GAME: Tr = Tr("greeter-game");
pub const GAME_SOON: Tr = Tr("greeter-game-soon");
pub const OTHER_SESSIONS: Tr = Tr("greeter-other-sessions");
pub const HIDE_SESSIONS: Tr = Tr("greeter-hide-sessions");
/// Shown when the session chosen is not ours: « Session : Plasma (Wayland) ».
pub fn session_line(name: &str) -> String {
    crate::t!("greeter-session", name = name)
}
pub const LOG_IN: Tr = Tr("greeter-log-in");
pub const FAILED: Tr = Tr("greeter-failed");
pub const UNSUPPORTED: Tr = Tr("greeter-unsupported");
pub const NO_SESSION: Tr = Tr("greeter-no-session");
pub const NO_USER: Tr = Tr("greeter-no-user");

/// The login screen of a second console (ADR 0056, lot D-24o): a user whose session is open is
/// marked by a dot in their pill, and the password pill becomes the way back to that session.
pub const OPEN_DOT: f32 = 6.0;
pub const OPEN_DOT_GAP: f32 = 6.0;
pub const RESUME: Tr = Tr("greeter-resume");
pub const RESUME_FAILED: Tr = Tr("greeter-resume-failed");
pub const SESSION_CLOSED: Tr = Tr("greeter-session-closed");

/// The choice of the language and the keyboard (lot I-05): its pill in the bottom left
/// corner, its menu, the languages each named in its own words, the layouts of
/// `control_room::KEYBOARD_LAYOUTS` named in the screen's language.
pub const REGION: Tr = Tr("greeter-region");
pub const REGION_LANGUAGE: Tr = Tr("greeter-region-language");
pub const REGION_KEYBOARD: Tr = Tr("greeter-region-keyboard");
pub const REGION_HINT: Tr = Tr("greeter-region-hint");

/// The name of `language`, in its own words.
pub fn language_name(language: crate::i18n::Language) -> &'static str {
    match language {
        crate::i18n::Language::French => Tr("greeter-language-fr"),
        crate::i18n::Language::English => Tr("greeter-language-en"),
    }
    .get()
}

/// The names of the layouts of `control_room::KEYBOARD_LAYOUTS`, in the same order, in the
/// screen's language.
pub const LAYOUT_NAMES: [Tr; 15] = [
    Tr("greeter-layout-fr"),
    Tr("greeter-layout-fr-afnor"),
    Tr("greeter-layout-fr-bepo"),
    Tr("greeter-layout-fr-mac"),
    Tr("greeter-layout-be"),
    Tr("greeter-layout-ch-fr"),
    Tr("greeter-layout-ca"),
    Tr("greeter-layout-us"),
    Tr("greeter-layout-us-intl"),
    Tr("greeter-layout-gb"),
    Tr("greeter-layout-de"),
    Tr("greeter-layout-es"),
    Tr("greeter-layout-it"),
    Tr("greeter-layout-pt"),
    Tr("greeter-layout-nl"),
];

/// The region's pill and menu: the pill's height, the menu's width, an entry's height, the
/// height of a section's title, the margin of the menu from the corner.
pub const REGION_HEIGHT: f32 = 30.0;
pub const REGION_MENU_WIDTH: f32 = 300.0;
pub const REGION_ENTRY: f32 = 28.0;
pub const REGION_TITLE: f32 = 26.0;
pub const REGION_MARGIN: f32 = 16.0;
/// Between the keyboard and the label, in the pill.
pub const REGION_GAP: f32 = 8.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lock::screen;

    #[test]
    fn the_screen_still_fits_with_the_users_and_the_sessions() {
        // The four reference screens, by their logical height.
        for height in [768.0, 1080.0, 1067.0, 2160.0] {
            let used = screen::top(height)
                + screen::DATE_SIZE
                + screen::clock_size(height)
                + screen::bubble(height)
                + screen::BUBBLE_GAP
                + screen::NAME_SIZE
                + CHIPS_GAP
                + CHIP_HEIGHT
                + screen::NAME_GAP
                + screen::FIELD_HEIGHT
                + screen::HINT_GAP
                + screen::HINT_SIZE
                + SESSION_GAP
                + SEGMENT_HEIGHT
                + screen::machine_gap(height)
                + screen::MACHINE_BUTTON
                + screen::bottom(height);
            assert!(used < height * 0.9, "{height}: {used}");
        }
    }

    #[test]
    fn the_back_button_is_no_taller_than_the_name() {
        const { assert!(BACK_BUTTON <= screen::NAME_SIZE * screen::LINE_HEIGHT) };
        const { assert!(BACK_ICON < BACK_BUTTON) };
    }

    #[test]
    fn each_layout_has_its_name_in_the_same_order() {
        for (name, (layout, variant, _)) in LAYOUT_NAMES
            .iter()
            .zip(crate::control_room::KEYBOARD_LAYOUTS)
        {
            let key = if variant.is_empty() {
                format!("greeter-layout-{layout}")
            } else {
                format!("greeter-layout-{layout}-{variant}")
            };
            assert_eq!(name.key(), key);
        }
    }
}
