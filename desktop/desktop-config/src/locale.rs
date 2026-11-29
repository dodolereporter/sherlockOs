//! The session's language and regional formats (ADR 0047, lot I-07): `$XDG_CONFIG_HOME/locale.conf`,
//! as Arch Linux's `/etc/profile.d/locale.sh` reads it before `/etc/locale.conf`. A shell
//! sources it: lines `NAME=value`, without spaces.
//!
//! ```text
//! LANG=en_US.UTF-8
//! LANGUAGE=en
//! LC_TIME=fr_FR.UTF-8
//! LC_NUMERIC=fr_FR.UTF-8
//! ```
//!
//! `LANG` and `LANGUAGE` give the language; the `LC_…` variables of `REGION_VARIABLES` the
//! regional formats, apart from it. Any other line is kept as it is.

/// Name of the file, in `$XDG_CONFIG_HOME` (not in the desktop's own folder).
pub const FILE: &str = "locale.conf";

/// The variables the region sets: dates and hours, numbers, money, measures, paper.
pub const REGION_VARIABLES: [&str; 5] = [
    "LC_TIME",
    "LC_NUMERIC",
    "LC_MONETARY",
    "LC_MEASUREMENT",
    "LC_PAPER",
];

/// Longest value taken: a locale is a few characters.
const VALUE_MAX: usize = 64;

/// The language and the region of the session; `None` leaves them to the system.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// The locale of the language, such as `en_US.UTF-8` (`LANG`).
    pub language: Option<String>,
    /// The locale of the regional formats, such as `fr_FR.UTF-8` (`LC_TIME` and the others).
    pub region: Option<String>,
}

/// A locale name: letters, digits, `_`, `.`, `-` and `@`. Nothing a shell would read as
/// anything else than a word.
pub fn valid(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= VALUE_MAX
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '@'))
}

/// The lines `NAME=value` of `text`, with their index.
fn assignments(text: &str) -> impl Iterator<Item = (usize, &str, &str)> {
    text.lines().enumerate().filter_map(|(i, line)| {
        let line = line.trim();
        if line.starts_with('#') {
            return None;
        }
        let (name, value) = line.split_once('=')?;
        Some((i, name.trim(), value.trim().trim_matches('"')))
    })
}

impl Config {
    /// What `text` says; a value that is not a locale is left aside and listed.
    pub fn parse_lenient(text: &str) -> (Self, Vec<String>) {
        let mut config = Self::default();
        let mut problems = Vec::new();
        for (i, name, value) in assignments(text) {
            let known = name == "LANG" || name == "LC_TIME";
            if !known {
                continue;
            }
            if !valid(value) {
                problems.push(format!("line {}: not a locale: {value:?}", i + 1));
                continue;
            }
            match name {
                "LANG" => config.language = Some(value.to_owned()),
                _ => config.region = Some(value.to_owned()),
            }
        }
        (config, problems)
    }

    /// The lines these settings write: `LANG` and `LANGUAGE`, then the region's variables.
    fn lines(&self) -> Vec<(&'static str, Option<String>)> {
        let language = self.language.clone();
        let code = language
            .as_deref()
            .and_then(|l| l.split(['_', '.', '@']).next())
            .map(str::to_owned);
        let mut lines = vec![("LANG", language), ("LANGUAGE", code)];
        for name in REGION_VARIABLES {
            lines.push((name, self.region.clone()));
        }
        lines
    }

    /// `text` with these settings' lines set: each variable's last line replaced, or added at
    /// the end; a variable set to `None` removed. Every other line stays.
    pub fn write_into(&self, text: &str) -> String {
        let mut lines: Vec<Option<String>> = text.lines().map(|l| Some(l.to_owned())).collect();
        for (name, value) in self.lines() {
            let found: Vec<usize> = assignments(text)
                .filter(|(_, n, _)| *n == name)
                .map(|(i, _, _)| i)
                .collect();
            let line = value.filter(|v| valid(v)).map(|v| format!("{name}={v}"));
            match (found.last(), line) {
                (Some(&last), line) => {
                    for &i in &found {
                        lines[i] = None;
                    }
                    lines[last] = line;
                }
                (None, Some(line)) => lines.push(Some(line)),
                (None, None) => {}
            }
        }
        let mut out: String = lines.into_iter().flatten().collect::<Vec<_>>().join("\n");
        if !out.is_empty() {
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_and_the_region_are_written_apart() {
        let config = Config {
            language: Some("en_US.UTF-8".into()),
            region: Some("fr_FR.UTF-8".into()),
        };
        let text = config.write_into("# mine\nLC_COLLATE=C\n");
        assert_eq!(
            text,
            "# mine\nLC_COLLATE=C\nLANG=en_US.UTF-8\nLANGUAGE=en\nLC_TIME=fr_FR.UTF-8\n\
             LC_NUMERIC=fr_FR.UTF-8\nLC_MONETARY=fr_FR.UTF-8\nLC_MEASUREMENT=fr_FR.UTF-8\n\
             LC_PAPER=fr_FR.UTF-8\n"
        );
        let (read, problems) = Config::parse_lenient(&text);
        assert_eq!((read, problems.len()), (config, 0));
        // Back to the system's region: its lines go, the language stays.
        let system = Config {
            region: None,
            ..Config::parse_lenient(&text).0
        };
        let again = system.write_into(&text);
        assert!(!again.contains("LC_TIME") && again.contains("LANG=en_US.UTF-8"));
        assert!(again.contains("LC_COLLATE=C"));
    }

    #[test]
    fn what_a_shell_would_read_otherwise_is_refused() {
        let (config, problems) = Config::parse_lenient("LANG=fr_FR.UTF-8; rm -rf ~\n");
        assert_eq!((config.language, problems.len()), (None, 1));
        assert!(!valid("fr FR") && !valid("$(x)") && valid("de_CH.UTF-8@euro"));
    }
}
