//! The time zone setting, `<config dir>/time.conf` (lot I-07): whether the time zone follows
//! the computer's location. The zone itself is the system's (`timedated`): Control Room sets
//! it there when it is chosen by hand.
//!
//! ```text
//! # Follow the location for the time zone (off by default: chosen by hand).
//! automatic-time-zone = off
//! ```

/// Name of the settings file, in the desktop's configuration folder.
pub const FILE: &str = "time.conf";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Config {
    pub automatic_time_zone: bool,
}

impl Config {
    /// Reads what can be read: each line that cannot is left at its default and listed.
    pub fn parse_lenient(text: &str) -> (Self, Vec<String>) {
        let mut config = Self::default();
        let mut problems = Vec::new();
        for (line, pair) in crate::conf::pairs(text) {
            let taken = pair.and_then(|(key, value)| match (key, value) {
                ("automatic-time-zone", "on") => {
                    config.automatic_time_zone = true;
                    Ok(())
                }
                ("automatic-time-zone", "off") => {
                    config.automatic_time_zone = false;
                    Ok(())
                }
                ("automatic-time-zone", value) => Err(format!("expected on or off, not {value:?}")),
                (key, _) => Err(format!("unknown key {key:?}")),
            });
            if let Err(reason) = taken {
                problems.push(format!("line {line}: {reason}"));
            }
        }
        (config, problems)
    }

    fn values(&self) -> [(&'static str, String); 1] {
        let word = if self.automatic_time_zone {
            "on"
        } else {
            "off"
        };
        [("automatic-time-zone", word.to_owned())]
    }

    /// `text` with the keys whose value differs set to this setting's.
    pub fn write_into(&self, text: &str) -> String {
        let (read, _) = Self::parse_lenient(text);
        crate::conf::update(text, &self.values(), &read.values())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_read_and_written_back() {
        assert_eq!(Config::parse_lenient("").0, Config::default());
        let on = Config {
            automatic_time_zone: true,
        };
        let text = on.write_into("# mine\n");
        assert_eq!(Config::parse_lenient(&text), (on, Vec::new()));
        assert_eq!(
            Config::parse_lenient("automatic-time-zone = maybe\n")
                .1
                .len(),
            1
        );
    }
}
