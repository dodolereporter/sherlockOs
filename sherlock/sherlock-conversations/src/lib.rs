//! Sherlock's conversations (ADR 0058): what the application, the launcher and the service of
//! the session share. Lot A-28b lays the store, plain files of the user under
//! `$XDG_DATA_HOME/sherlock`: one file per conversation, one event per line, appended; an index
//! of the list, rebuilt from the files when it is lost. Lot A-28b2 adds the service of the
//! session that runs the requests and is the store's only writer, and its client.

pub mod client;
pub mod fingerprint;
mod fold;
pub mod journal;
pub mod projects;
pub mod service;
pub mod store;

pub use store::{Hit, Source, Store, StoreError, Summary};

use std::io::Read;
use std::path::PathBuf;

/// A conversation's id: 16 random bytes in lower-case hexadecimal. Also its session in the
/// consent journal (lot A-20e), whose sessions are 1 to 64 letters, digits or `-`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(String);

impl Id {
    /// A new id, from the kernel's random source.
    pub fn new() -> std::io::Result<Self> {
        let mut bytes = [0u8; 16];
        std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        Ok(Self(bytes.iter().map(|b| format!("{b:02x}")).collect()))
    }

    /// `text` as an id: exactly 32 lower-case hexadecimal digits, so that it can never name
    /// another file than its own.
    pub fn parse(text: &str) -> Option<Self> {
        let valid =
            text.len() == 32 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        valid.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Sherlock's data folder: `$XDG_DATA_HOME/sherlock`, or `~/.local/share/sherlock`.
pub fn default_root() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(data.join("sherlock"))
}

/// Seconds since 1970, now.
pub fn epoch_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_32_hexadecimal_digits_and_nothing_else() {
        let id = Id::new().unwrap();
        assert_eq!(Id::parse(id.as_str()), Some(id.clone()));
        assert_ne!(Id::new().unwrap(), id, "random");
        for wrong in [
            "",
            "../../etc/passwd",
            &"A".repeat(32),
            &"0".repeat(31),
            &"0".repeat(33),
        ] {
            assert_eq!(Id::parse(wrong), None, "{wrong}");
        }
    }
}
