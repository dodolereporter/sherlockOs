//! Shared interface texts, in French and using « tu ». A program writes no interface text
//! itself: it takes it from here.

/// Short date of the top bar, such as « mar. 24 nov. », or « Tue 24 Nov » in English.
/// `weekday` goes from 1 (Monday) to 7, `month` from 1 to 12. Returns `None` outside these
/// bounds.
pub fn short_date(weekday: u8, day: u8, month: u8) -> Option<String> {
    if !(1..=7).contains(&weekday) || !(1..=12).contains(&month) {
        return None;
    }
    let weekday = crate::t!("bar-weekday-short", weekday = weekday);
    let month = crate::t!("common-month-short", month = month);
    Some(crate::t!(
        "bar-date",
        weekday = weekday,
        day = day,
        month = month
    ))
}

/// A time of day in the session's regional format: « 09:05 », or « 9:05 AM ».
pub fn clock(hour: u8, minute: u8) -> String {
    crate::i18n::Region::current().clock(hour, minute)
}

/// A time of day to the second in the session's regional format: « 09:05:07 », or
/// « 9:05:07 AM » (the bar's clock with its seconds, lot D-26s).
pub fn clock_seconds(hour: u8, minute: u8, second: u8) -> String {
    crate::i18n::Region::current().clock_seconds(hour, minute, second)
}

/// Percentage, with the French narrow no-break space: « 55 % », « 55% » in English.
pub fn percent(value: u8) -> String {
    crate::t!("common-percent", value = value)
}

/// Top bar texts.
pub mod top_bar {
    use crate::i18n::Tr;

    /// Workspace label: its number, then its name if it has one (« 1 · Code »).
    pub fn workspace(number: usize, name: Option<&str>) -> String {
        match name {
            Some(name) if !name.is_empty() => format!("{number} · {name}"),
            _ => number.to_string(),
        }
    }

    /// Below the user name, at the top of the Sherlock menu.
    pub const SESSION_OPEN: Tr = Tr("bar-session-open");
    /// First entry of the Sherlock menu (lot A-32): his panel, and what he is doing when he is
    /// not at rest (`bar-sherlock-alert` is his words for an alert; the others are `presence`).
    pub const ASK_SHERLOCK: Tr = Tr("bar-ask-sherlock");
    pub const SHERLOCK_ALERT: Tr = Tr("bar-sherlock-alert");
    pub const ABOUT: Tr = Tr("bar-about");
    pub const SETTINGS: Tr = Tr("bar-settings");
    /// « Mises à jour »: opens Control Room's updates page, with a badge when some wait.
    pub const UPDATES: Tr = Tr("bar-updates");
    pub const LOCK: Tr = Tr("bar-lock");
    /// « Mode jeu » (ADR 0062), the question asked while windows are open, and its two buttons.
    pub const GAME_MODE: Tr = Tr("bar-game-mode");
    pub const GAME_MODE_ASK: Tr = Tr("bar-game-mode-ask");
    pub const GAME_MODE_GO: Tr = Tr("bar-game-mode-go");
    pub const GAME_MODE_CANCEL: Tr = Tr("bar-game-mode-cancel");
    /// « Changer d'utilisateur » (ADR 0056, lot D-24p).
    pub const SWITCH_USER: Tr = Tr("bar-switch-user");
    pub const LOG_OUT: Tr = Tr("bar-log-out");
    pub const REBOOT: Tr = Tr("bar-reboot");
    pub const POWER_OFF: Tr = Tr("bar-power-off");
    /// The shortcuts the compositor binds, shown beside their entry (lot Q-31).
    pub const SETTINGS_KEYS: &str = "Super+,";
    pub const LOCK_KEYS: &str = "Super+L";

    /// The button that holds the menus of the application that do not fit in the bar (lot
    /// D-36).
    pub const MORE_MENUS: &str = "»";

    /// A keyboard shortcut of an application's menu, from its key combinations as D-Bus
    /// menus name them (`[["Control", "Shift", "S"]]`): « Ctrl+Maj+S », the names of the
    /// keyboard in the interface's language (« Ctrl+Shift+S » in English). Combinations pressed in turn are separated by a comma: « Ctrl+T, O ».
    pub fn shortcut(combinations: &[Vec<String>]) -> String {
        let combinations = combinations.iter().map(|keys| combination(keys));
        combinations.collect::<Vec<_>>().join(", ")
    }

    /// The name of a keyboard layout in the bar's keyboard menu (lot I-02e): « Français »,
    /// « Anglais (États-Unis) », its xkb variant after it; a layout without a name here keeps
    /// its xkb name.
    pub fn keyboard_layout(layout: &str, variant: &str) -> String {
        let name = crate::t!("bar-layout", layout = layout);
        if variant.is_empty() {
            return name;
        }
        crate::t!("bar-layout-variant", name = name, variant = variant)
    }

    /// The layout in use, in the bar: its xkb name in capitals, « FR », « US ».
    pub fn keyboard_code(layout: &str) -> String {
        layout.to_uppercase()
    }

    /// The names of the keys that change with the language.
    const SHIFT: Tr = Tr("bar-key-shift");
    const RETURN: Tr = Tr("bar-key-return");
    const DELETE: Tr = Tr("bar-key-delete");
    const BACKSPACE: Tr = Tr("bar-key-backspace");
    const ESCAPE: Tr = Tr("bar-key-escape");
    const SPACE: Tr = Tr("bar-key-space");

    fn combination(keys: &[String]) -> String {
        let name = |key: &str| match key {
            "Control" => String::from("Ctrl"),
            "Shift" => SHIFT.get().to_owned(),
            "Alt" => String::from("Alt"),
            "Super" => String::from("Super"),
            "Return" => RETURN.get().to_owned(),
            "Delete" => DELETE.get().to_owned(),
            "BackSpace" => BACKSPACE.get().to_owned(),
            "Escape" => ESCAPE.get().to_owned(),
            "space" => SPACE.get().to_owned(),
            "Tab" => String::from("Tab"),
            "Left" => String::from("←"),
            "Right" => String::from("→"),
            "Up" => String::from("↑"),
            "Down" => String::from("↓"),
            "plus" => String::from("+"),
            "minus" => String::from("-"),
            other if other.chars().count() == 1 => other.to_uppercase(),
            other => other.to_owned(),
        };
        keys.iter().map(|k| name(k)).collect::<Vec<_>>().join("+")
    }
}

/// Names of the color themes given to GTK, Qt and KDE applications, as their theme pickers
/// show them.
pub mod toolkit_theme {
    /// The dark variant.
    pub const DARK: &str = "SherlockOS sombre";
    /// The light variant.
    pub const LIGHT: &str = "SherlockOS clair";
    /// The description of the GTK theme.
    pub const COMMENT: &str = "Couleurs du bureau SherlockOS";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_short_date_follows_the_design_board() {
        assert_eq!(short_date(2, 24, 11).as_deref(), Some("mar. 24 nov."));
        assert_eq!(short_date(7, 1, 8).as_deref(), Some("dim. 1 août"));
        assert_eq!(short_date(0, 1, 1), None);
        assert_eq!(short_date(1, 1, 13), None);
    }

    #[test]
    fn the_time_keeps_two_digits() {
        assert_eq!(clock(9, 5), "09:05");
        assert_eq!(clock(21, 46), "21:46");
    }

    #[test]
    fn a_workspace_without_name_keeps_its_number() {
        assert_eq!(top_bar::workspace(1, Some("Code")), "1 · Code");
        assert_eq!(top_bar::workspace(2, None), "2");
        assert_eq!(top_bar::workspace(3, Some("")), "3");
        assert_eq!(percent(55), "55\u{202F}%");
    }

    #[test]
    fn a_shortcut_takes_the_names_of_a_french_keyboard() {
        let keys = |combinations: &[&[&str]]| {
            let owned: Vec<Vec<String>> = combinations
                .iter()
                .map(|keys| keys.iter().map(|k| (*k).to_owned()).collect())
                .collect();
            top_bar::shortcut(&owned)
        };
        assert_eq!(keys(&[&["Control", "Shift", "s"]]), "Ctrl+Maj+S");
        assert_eq!(keys(&[&["Control", "T"], &["O"]]), "Ctrl+T, O");
        assert_eq!(keys(&[&["Alt", "Return"]]), "Alt+Entrée");
        assert_eq!(keys(&[&["F11"]]), "F11");
        assert_eq!(keys(&[]), "");
    }
}

/// Texts of Mission Control (lot D-33).
pub mod mission_control {
    /// Under the thumbnail of a workspace: « Bureau 2 ».
    pub fn workspace(number: usize) -> String {
        format!("Bureau {number}")
    }
}
