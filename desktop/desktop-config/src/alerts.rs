//! The settings of Sherlock's alerts, `<config dir>/alerts.conf` (lot A-22): which watchers of
//! `sherlockd --watch` alert, and from which thresholds. sherlockd reads it at each round;
//! Control Room's Sherlock page writes it.
//!
//! ```text
//! # A disk almost full, under this share of free room (10 % by default).
//! disk = on
//! disk-percent = 10
//! # A systemd unit that failed.
//! units = on
//! # A battery worn under this share of its design capacity (70 % by default).
//! battery = on
//! battery-percent = 70
//! # Updates found by sherlockos-update, waiting for the user.
//! updates = on
//! ```

use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

/// Name of the settings file, in the desktop's configuration folder.
pub const FILE: &str = "alerts.conf";

/// The shares a threshold may take, in percent.
pub const DISK_PERCENTS: std::ops::RangeInclusive<u8> = 1..=50;
pub const BATTERY_PERCENTS: std::ops::RangeInclusive<u8> = 30..=95;

/// What can go wrong when reading the settings.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("line {line}: {reason}")]
    Line { line: usize, reason: String },
}

/// Which watchers alert, and their thresholds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub disk: bool,
    pub disk_percent: u8,
    pub units: bool,
    pub battery: bool,
    pub battery_percent: u8,
    pub updates: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            disk: true,
            disk_percent: 10,
            units: true,
            battery: true,
            battery_percent: 70,
            updates: true,
        }
    }
}

fn switch(value: &str) -> Result<bool, String> {
    match value {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(format!("expected on or off, not {value:?}")),
    }
}

fn percent(value: &str, range: std::ops::RangeInclusive<u8>) -> Result<u8, String> {
    value
        .parse()
        .ok()
        .filter(|p| range.contains(p))
        .ok_or_else(|| {
            format!(
                "expected {} to {}, not {value:?}",
                range.start(),
                range.end()
            )
        })
}

fn word(on: bool) -> String {
    String::from(if on { "on" } else { "off" })
}

impl Config {
    /// Reads `key = value` lines; `#` starts a comment line. Unknown keys and values are
    /// refused: the error of the first one is returned.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let (config, mut problems) = Self::parse_lenient(text);
        match problems.is_empty() {
            true => Ok(config),
            false => Err(problems.remove(0)),
        }
    }

    /// Reads what can be read: each line that cannot is left at its default and listed.
    pub fn parse_lenient(text: &str) -> (Self, Vec<Error>) {
        let mut config = Self::default();
        let mut problems = Vec::new();
        for (line, pair) in crate::conf::pairs(text) {
            let taken = pair.and_then(|(key, value)| match key {
                "disk" => switch(value).map(|on| config.disk = on),
                "disk-percent" => percent(value, DISK_PERCENTS).map(|p| config.disk_percent = p),
                "units" => switch(value).map(|on| config.units = on),
                "battery" => switch(value).map(|on| config.battery = on),
                "battery-percent" => {
                    percent(value, BATTERY_PERCENTS).map(|p| config.battery_percent = p)
                }
                "updates" => switch(value).map(|on| config.updates = on),
                key => Err(format!("unknown key {key:?}")),
            });
            if let Err(reason) = taken {
                problems.push(Error::Line { line, reason });
            }
        }
        (config, problems)
    }

    /// Reads the settings file. A missing file is the default setting; a wrong line keeps its
    /// default, the others count.
    pub fn read(path: &Path) -> Result<Self, Error> {
        match mime_apps::read_bounded(path, mime_apps::MAX_SETTINGS_SIZE) {
            Ok(text) => Ok(Self::parse_lenient(&text).0),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(Error::Read {
                path: path.into(),
                source,
            }),
        }
    }

    /// `text`, the file as it is, with what changed set again; everything else stays.
    pub fn write_into(&self, text: &str) -> String {
        let (read, _) = Self::parse_lenient(text);
        let values = |c: &Self| {
            [
                ("disk", word(c.disk)),
                ("disk-percent", c.disk_percent.to_string()),
                ("units", word(c.units)),
                ("battery", word(c.battery)),
                ("battery-percent", c.battery_percent.to_string()),
                ("updates", word(c.updates)),
            ]
        };
        crate::conf::update(text, &values(self), &values(&read))
    }
}

/// `<config dir>/alerts.conf`.
pub fn config_file(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    crate::config_dir(var).map(|dir| dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_watcher_alerts_by_default_and_the_thresholds_are_bounded() {
        assert_eq!(Config::parse("# nothing\n").unwrap(), Config::default());
        let config = Config::parse("disk = off\ndisk-percent = 5\nbattery-percent = 80\n").unwrap();
        assert!(!config.disk && config.units && config.updates);
        assert_eq!((config.disk_percent, config.battery_percent), (5, 80));
        assert!(Config::parse("disk-percent = 0\n").is_err());
        assert!(Config::parse("battery-percent = 99\n").is_err());
        assert!(Config::parse("memory = on\n").is_err());
        // A wrong line keeps its default, the others count.
        let (lenient, problems) = Config::parse_lenient("units = maybe\nupdates = off\n");
        assert!(lenient.units && !lenient.updates && problems.len() == 1);
    }

    #[test]
    fn what_control_room_writes_reads_back_and_keeps_the_rest() {
        let config = Config {
            updates: false,
            disk_percent: 15,
            ..Config::default()
        };
        let written = config.write_into("# mine\ndisk = on\n");
        assert!(written.starts_with("# mine\ndisk = on\n"), "{written}");
        assert_eq!(Config::parse(&written).unwrap(), config);
        let missing = std::env::temp_dir().join("desktop-config-no-alerts.conf");
        assert_eq!(Config::read(&missing).unwrap(), Config::default());
    }
}
