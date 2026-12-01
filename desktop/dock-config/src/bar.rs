//! The bar's own settings (lot D-26s), in the group `[Bar]` of the bar's settings file,
//! `$XDG_CONFIG_HOME/bar/bar.conf`, beside the icons kept in it (`[Tray]`, lot D-45a):
//!
//! ```text
//! [Bar]
//! ShowDate=true
//! ShowSeconds=false
//! BatteryPercent=true
//! ```
//!
//! Every key is optional; a value other than `true` or `false` gives the default and a
//! `Problem`. The bar follows the file live; Control Room writes it on its « Barre » page.
//! Here, with the dock's, because both programs and Control Room already read key files with
//! this crate.

use std::path::PathBuf;

use crate::{KeyFile, Problem};

/// The group of these settings.
pub const GROUP: &str = "Bar";
const SHOW_DATE: &str = "ShowDate";
const SHOW_SECONDS: &str = "ShowSeconds";
const BATTERY_PERCENT: &str = "BatteryPercent";

/// What the bar shows beside its icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarConfig {
    /// The short date before the time: « mar. 24 nov. ».
    pub show_date: bool,
    /// The time to the second, ticking.
    pub show_seconds: bool,
    /// The battery's charge in figures beside its gauge.
    pub battery_percent: bool,
}

impl Default for BarConfig {
    /// What the bar always showed before: the date, the minutes, the percentage.
    fn default() -> Self {
        Self {
            show_date: true,
            show_seconds: false,
            battery_percent: true,
        }
    }
}

impl BarConfig {
    /// Reads `text`, the content of the whole file. Values that cannot be taken are listed.
    pub fn parse(text: &str) -> (Self, Vec<Problem>) {
        let file = KeyFile::parse(text);
        let defaults = Self::default();
        let mut problems = Vec::new();
        let mut flag = |key: &'static str, default: bool| match file.get(GROUP, key) {
            None => default,
            Some(raw) => match raw.trim().to_ascii_lowercase().as_str() {
                "true" => true,
                "false" => false,
                _ => {
                    problems.push(Problem {
                        key,
                        value: raw,
                        expected: String::from("true or false"),
                    });
                    default
                }
            },
        };
        let config = Self {
            show_date: flag(SHOW_DATE, defaults.show_date),
            show_seconds: flag(SHOW_SECONDS, defaults.show_seconds),
            battery_percent: flag(BATTERY_PERCENT, defaults.battery_percent),
        };
        (config, problems)
    }

    /// `text` with the keys whose value differs from what `text` says set again; every other
    /// line, the icons kept in the bar among them, stays as it is.
    pub fn write_into(&self, text: &str) -> String {
        let (read, _) = Self::parse(text);
        let mut file = KeyFile::parse(text);
        let mut changed = false;
        for (key, now, before) in [
            (SHOW_DATE, self.show_date, read.show_date),
            (SHOW_SECONDS, self.show_seconds, read.show_seconds),
            (BATTERY_PERCENT, self.battery_percent, read.battery_percent),
        ] {
            if now != before {
                file.set(GROUP, key, if now { "true" } else { "false" });
                changed = true;
            }
        }
        match changed {
            true => file.to_text(),
            false => text.to_owned(),
        }
    }
}

/// Path of the file: `$XDG_CONFIG_HOME/bar/bar.conf`.
pub fn path() -> Option<PathBuf> {
    Some(crate::config_home()?.join("bar/bar.conf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_settings_are_read_and_only_a_change_is_written() {
        let (config, problems) = BarConfig::parse("");
        assert_eq!(config, BarConfig::default());
        assert!(problems.is_empty());
        let text =
            "# mine\n[Tray]\nPinned=discord;steam\n\n[Bar]\nShowDate=false\nShowSeconds=maybe\n";
        let (config, problems) = BarConfig::parse(text);
        assert!(!config.show_date && !config.show_seconds && config.battery_percent);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].key, SHOW_SECONDS);
        // Nothing changed: the text stays as it is, its wrong line too.
        assert_eq!(config.write_into(text), text);
        let changed = BarConfig {
            battery_percent: false,
            ..config
        };
        let written = changed.write_into(text);
        assert!(
            written.starts_with("# mine\n[Tray]\nPinned=discord;steam\n"),
            "{written}"
        );
        assert!(written.contains("ShowDate=false\nShowSeconds=maybe\nBatteryPercent=false\n"));
        assert_eq!(BarConfig::parse(&written).0, changed);
        // Without a group, it is added at the end.
        let fresh = BarConfig {
            show_seconds: true,
            ..BarConfig::default()
        };
        assert_eq!(
            fresh.write_into("[Tray]\nPinned=vpn\n"),
            "[Tray]\nPinned=vpn\n[Bar]\nShowSeconds=true\n"
        );
    }
}
