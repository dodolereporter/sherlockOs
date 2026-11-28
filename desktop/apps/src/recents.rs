//! The applications started lately (lot UI-15), for the « Récentes » row of the view: their
//! desktop ids, the most recent first, one per line in
//! `$XDG_STATE_HOME/sherlockos/recent-applications` (or under `~/.local/state`). Neither the
//! launcher nor the dock kept such a list: the view writes it at each start it makes.

use std::ffi::OsString;
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// Applications kept in the file: more than a row shows on any screen.
pub const KEPT: usize = 16;
/// The file is read up to this size: a longer one is not ours.
const MAX_BYTES: u64 = 16 * 1024;
/// The longest desktop id taken from the file.
const MAX_ID: usize = 255;
/// Its name, in the desktop's state folder.
const FILE: &str = "recent-applications";

/// Where the list is, from the environment `var`: `None` without an absolute state or home
/// folder.
pub fn file(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |v: Option<OsString>| v.map(PathBuf::from).filter(|p| p.is_absolute());
    let state = absolute(var("XDG_STATE_HOME"))
        .or_else(|| absolute(var("HOME")).map(|home| home.join(".local/state")))?;
    Some(state.join(desktop_config::DIR).join(FILE))
}

/// Whether `id` reads as a desktop id without `.desktop`: no path, no control character.
fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID
        && !id.contains('/')
        && !id.starts_with('.')
        && !id.chars().any(char::is_control)
}

/// The list in `path`, the most recent first: what is not an id, the repeats and what passes
/// `KEPT` are left out; a missing, unreadable or oversized file is an empty list.
pub fn read(path: &Path) -> Vec<String> {
    let mut text = String::new();
    let read = std::fs::File::open(path).and_then(|file| {
        if file.metadata()?.len() > MAX_BYTES {
            return Err(std::io::Error::other("too large"));
        }
        file.take(MAX_BYTES).read_to_string(&mut text)
    });
    if let Err(error) = read {
        if error.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(%error, path = %path.display(), "cannot read the recent applications");
        }
        return Vec::new();
    }
    let mut ids: Vec<String> = Vec::new();
    for id in text.lines().map(str::trim).filter(|id| is_id(id)) {
        if ids.len() < KEPT && !ids.iter().any(|known| known == id) {
            ids.push(id.to_owned());
        }
    }
    ids
}

/// `ids` with `id` first, once, `KEPT` at most.
pub fn pushed(ids: &[String], id: &str) -> Vec<String> {
    std::iter::once(id.to_owned())
        .chain(ids.iter().filter(|known| *known != id).cloned())
        .take(KEPT)
        .collect()
}

/// Puts `id` first in the list in `path`: written to a file beside it, then renamed over it, so
/// that a reader never finds half a list.
pub fn record(path: &Path, id: &str) -> std::io::Result<()> {
    if !is_id(id) {
        return Ok(());
    }
    let ids = pushed(&read(path), id);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = ids.join("\n");
    text.push('\n');
    let fresh = path.with_extension("new");
    std::fs::write(&fresh, text)?;
    std::fs::rename(&fresh, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("apps-recents-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_file_is_in_the_state_folder() {
        let env = |pairs: &'static [(&str, &str)]| {
            move |key: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| OsString::from(v))
            }
        };
        let state = env(&[("XDG_STATE_HOME", "/s"), ("HOME", "/h")]);
        let home = env(&[("XDG_STATE_HOME", "relative"), ("HOME", "/h")]);
        assert_eq!(
            file(state),
            Some(PathBuf::from("/s/sherlockos/recent-applications"))
        );
        assert_eq!(
            file(home),
            Some(PathBuf::from(
                "/h/.local/state/sherlockos/recent-applications"
            ))
        );
        assert_eq!(file(env(&[])), None);
    }

    #[test]
    fn a_start_puts_the_application_first_once() {
        let path = folder("record").join("state/recent-applications");
        assert!(read(&path).is_empty(), "no file yet");
        for id in ["kitty", "firefox", "kitty", "evidence"] {
            record(&path, id).unwrap();
        }
        assert_eq!(read(&path), ["evidence", "kitty", "firefox"]);
        // Never more than `KEPT`.
        for i in 0..40 {
            record(&path, &format!("app{i}")).unwrap();
        }
        let ids = read(&path);
        assert_eq!(ids.len(), KEPT);
        assert_eq!(ids[0], "app39");
        // What is not an id is not written.
        record(&path, "../escape").unwrap();
        assert_eq!(read(&path)[0], "app39");
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn a_foreign_file_is_read_with_bounds() {
        let dir = folder("bounds");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("recent-applications");
        std::fs::write(&path, "kitty\n\n/etc/passwd\n.hidden\nkitty\n  firefox  \n").unwrap();
        assert_eq!(read(&path), ["kitty", "firefox"]);
        std::fs::write(&path, "x".repeat(MAX_BYTES as usize + 1)).unwrap();
        assert!(read(&path).is_empty(), "too large");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
