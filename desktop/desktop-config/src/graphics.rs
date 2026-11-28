//! The graphics setting, `<config dir>/graphics.conf` (lot D-40, ADR 0038): which card renders
//! the session on a laptop with an integrated chip and an NVIDIA card. The compositor reads it
//! once, when the session opens: a change counts from the next session. Control Room writes it,
//! on its « Écrans » page.
//!
//! ```text
//! # auto (by default), integrated or nvidia.
//! main-card = auto
//! ```
//!
//! `auto` renders on the NVIDIA card only when the session opens with the laptop's screen out
//! of use (its lid closed, or switched off) and a screen plugged into the NVIDIA card; on the
//! integrated chip otherwise. `nvidia` always renders on it, when its own driver is there.

use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

/// Name of the settings file, in the desktop's configuration folder.
pub const FILE: &str = "graphics.conf";

/// What can go wrong when reading the settings.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("line {line}: {reason}")]
    Line { line: usize, reason: String },
}

/// The card that renders the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MainCard {
    /// The NVIDIA card when the laptop's screen is out of use and a screen is plugged into it,
    /// the integrated chip otherwise.
    #[default]
    Auto,
    /// Always the integrated chip: the NVIDIA card is opened only for its screens (ADR 0037).
    Integrated,
    /// The NVIDIA card whenever its own driver is there.
    Nvidia,
}

impl MainCard {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Integrated, Self::Nvidia];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Integrated => "integrated",
            Self::Nvidia => "nvidia",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.as_str() == text)
    }
}

/// The graphics setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Config {
    pub main_card: MainCard,
}

impl Config {
    /// Reads `key = value` lines; `#` starts a comment line. What is not understood is left
    /// aside and given back; the rest counts.
    pub fn parse_lenient(text: &str) -> (Self, Vec<Error>) {
        let mut config = Self::default();
        let mut problems = Vec::new();
        for (line, pair) in crate::conf::pairs(text) {
            let taken = pair.and_then(|(key, value)| match key {
                "main-card" => MainCard::parse(value)
                    .map(|m| config.main_card = m)
                    .ok_or_else(|| format!("expected auto, integrated or nvidia, not {value:?}")),
                key => Err(format!("unknown key {key:?}")),
            });
            if let Err(reason) = taken {
                problems.push(Error::Line { line, reason });
            }
        }
        (config, problems)
    }

    /// Reads the settings file. A missing file is the default setting.
    pub fn read(path: &Path) -> Result<(Self, Vec<Error>), Error> {
        match mime_apps::read_bounded(path, mime_apps::MAX_SETTINGS_SIZE) {
            Ok(text) => Ok(Self::parse_lenient(&text)),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok((Self::default(), Vec::new())),
            Err(source) => Err(Error::Read {
                path: path.into(),
                source,
            }),
        }
    }

    /// `text`, the file as it is, with what changed set again; everything else stays.
    pub fn write_into(&self, text: &str) -> String {
        let (read, _) = Self::parse_lenient(text);
        let values = |c: &Self| [("main-card", c.main_card.as_str().to_owned())];
        crate::conf::update(text, &values(self), &values(&read))
    }
}

/// `<config dir>/graphics.conf`.
pub fn config_file(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    crate::config_dir(var).map(|dir| dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_card_is_chosen_by_itself_unless_set() {
        assert_eq!(Config::default().main_card, MainCard::Auto);
        let missing = std::env::temp_dir().join("desktop-config-no-graphics.conf");
        assert_eq!(Config::read(&missing).unwrap().0, Config::default());
        for main in MainCard::ALL {
            let text = format!("main-card = {}\n", main.as_str());
            let (config, problems) = Config::parse_lenient(&text);
            assert_eq!((config.main_card, problems.len()), (main, 0));
        }
        let (config, problems) = Config::parse_lenient("main-card = NVIDIA\nfuture = 1\n");
        assert_eq!(config.main_card, MainCard::Auto);
        assert_eq!(problems.len(), 2, "a value in capitals and a key unknown");
        let written = Config {
            main_card: MainCard::Nvidia,
        }
        .write_into("# mine\nmain-card = auto\n");
        assert_eq!(written, "# mine\nmain-card = nvidia\n");
        let var = |key: &str| (key == "XDG_CONFIG_HOME").then(|| "/cfg".into());
        assert_eq!(
            config_file(var),
            Some(PathBuf::from("/cfg/sherlockos/graphics.conf"))
        );
    }
}
