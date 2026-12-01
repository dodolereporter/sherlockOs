//! Where Sherlock shows itself, `<config dir>/sherlock.conf` (lot A-24): its three presences,
//! each on or off. The launcher reads it for the mascot of its panel, the bar for the head, the
//! companion for itself; Control Room's Sherlock page writes it.
//!
//! ```text
//! # The mascot in Sherlock's panel.
//! panel = on
//! # The companion on the screen, which can be moved and hidden: off until it has been tried
//! # on real machines, shown from Control Room's Sherlock page.
//! companion = off
//! # The head in the bar.
//! bar = on
//! # His outfit by the date: the seasons and the feasts of the year (lot M-02).
//! seasons = on
//! ```

use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

/// Name of the settings file, in the desktop's configuration folder.
pub const FILE: &str = "sherlock.conf";

/// What can go wrong when reading the settings.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("line {line}: {reason}")]
    Line { line: usize, reason: String },
}

/// Sherlock's presences, each on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub panel: bool,
    pub companion: bool,
    pub bar: bool,
    /// The mascot dressed for the season or the feast of the day (lot M-02).
    pub seasons: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            panel: true,
            // Off by default until the companion has been tried on real machines (lot A-25).
            companion: false,
            bar: true,
            seasons: true,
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

fn word(on: bool) -> String {
    String::from(if on { "on" } else { "off" })
}

impl Config {
    /// Reads what can be read: each line that cannot is left at its default and listed.
    pub fn parse_lenient(text: &str) -> (Self, Vec<Error>) {
        let mut config = Self::default();
        let mut problems = Vec::new();
        for (line, pair) in crate::conf::pairs(text) {
            let taken = pair.and_then(|(key, value)| match key {
                "panel" => switch(value).map(|on| config.panel = on),
                "companion" => switch(value).map(|on| config.companion = on),
                "bar" => switch(value).map(|on| config.bar = on),
                "seasons" => switch(value).map(|on| config.seasons = on),
                key => Err(format!("unknown key {key:?}")),
            });
            if let Err(reason) = taken {
                problems.push(Error::Line { line, reason });
            }
        }
        (config, problems)
    }

    /// Reads the settings file: the defaults without one, a wrong line at its default.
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
                ("panel", word(c.panel)),
                ("companion", word(c.companion)),
                ("bar", word(c.bar)),
                ("seasons", word(c.seasons)),
            ]
        };
        crate::conf::update(text, &values(self), &values(&read))
    }
}

/// Whether the mascot dresses for the date (`seasons`), by the settings file at `path`: yes
/// without one, or when it cannot be read.
pub fn seasons(path: Option<&Path>) -> bool {
    path.is_none_or(|path| Config::read(path).map_or(true, |c| c.seasons))
}

/// `<config dir>/sherlock.conf`.
pub fn config_file(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    crate::config_dir(var).map(|dir| dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_presence_shows_by_default_and_each_turns_off() {
        assert_eq!(Config::parse_lenient("# nothing\n").0, Config::default());
        let (config, problems) = Config::parse_lenient("companion = off\nbar = maybe\n");
        assert!(config.panel && !config.companion && config.bar);
        assert_eq!(problems.len(), 1);
        let off = Config {
            bar: false,
            ..Config::default()
        };
        let written = off.write_into("# mine\n");
        assert_eq!(written, "# mine\nbar = off\n");
        assert_eq!(Config::parse_lenient(&written).0, off);
        let missing = std::env::temp_dir().join("desktop-config-no-sherlock.conf");
        assert_eq!(Config::read(&missing).unwrap(), Config::default());
        assert!(seasons(Some(&missing)) && seasons(None));
        let plain = Config::parse_lenient("seasons = off\n").0;
        assert!(!plain.seasons && plain.panel);
        let written = Config::default().write_into("seasons = off\n");
        assert_eq!(written, "seasons = on\n");
    }
}
