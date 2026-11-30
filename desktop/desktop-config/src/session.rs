//! The applications of the last session, reopened at the next login (lot D-49), as macOS's
//! « Rouvrir les fenêtres lors de la prochaine connexion ».
//!
//! The dock writes the list (`<state dir>/last-session`) while the session runs: the desktop ids
//! of the applications that have a window, once that list has not changed for
//! `SAVE_DELAY`. At the end of a session every program is stopped at once, the dock with the
//! applications, so the windows that close then are never written: the list is the one of the
//! session at rest. `sherlockos-autostart` takes it at the next login (`take_apps`: read, then
//! renamed to `last-session.read`) and starts each application still installed. The dock of
//! the new session writes nothing while the last session's list is still there, unread
//! (`CONSUME_WAIT` at most): its first lists, empty or partial while the applications start
//! again, never replace it. The setting, `<config dir>/session.conf`, turns it off; no page
//! of Control Room shows it yet.
//!
//! ```text
//! # Reopen the applications of the last session at login (true by default).
//! reopen-apps = true
//! ```

use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    time::Duration,
};

/// Name of the settings file, in the desktop's configuration folder.
pub const FILE: &str = "session.conf";

/// Name of the list of the last session's applications, in the desktop's state folder.
pub const LAST_SESSION: &str = "last-session";

/// How long the list of open applications stays the same before it is written: longer than
/// the end of a session, when every program stops within a second.
pub const SAVE_DELAY: Duration = Duration::from_secs(5);

/// The list once `sherlockos-autostart` has read it, beside it.
pub const CONSUMED: &str = "last-session.read";

/// How long the dock waits for the last session's list to be read before it writes its own
/// anyway: autostart left out of the session (`SHERLOCKOS_AUTOSTART=0`) never reads it.
pub const CONSUME_WAIT: Duration = Duration::from_secs(120);

/// The most applications reopened: past it, the list is cut, the first ones kept.
pub const MAX_APPS: usize = 24;

/// The longest desktop id kept, in bytes.
const MAX_ID: usize = 255;

/// The session setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionConfig {
    /// The applications of the last session start again at login.
    pub reopen_apps: bool,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self { reopen_apps: true }
    }
}

impl SessionConfig {
    /// Reads `text`. An unknown key or a wrong value is ignored: the default stays.
    pub fn parse(text: &str) -> Self {
        let mut config = Self::default();
        for (_, pair) in crate::conf::pairs(text) {
            if let Ok(("reopen-apps", value)) = pair {
                match value {
                    "true" => config.reopen_apps = true,
                    "false" => config.reopen_apps = false,
                    _ => {}
                }
            }
        }
        config
    }

    /// The setting at `path`; the default when the file is absent or unreadable.
    pub fn read(path: &Path) -> Self {
        mime_apps::read_bounded(path, mime_apps::MAX_SETTINGS_SIZE)
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    /// `<config dir>/session.conf`. `var` reads the environment.
    pub fn path(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
        crate::config_dir(var).map(|dir| dir.join(FILE))
    }
}

/// `$XDG_STATE_HOME/<DIR>`, or `~/.local/state/<DIR>`: what the desktop keeps from one session
/// to the next, which is not a setting.
pub fn state_dir(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |value: Option<OsString>| value.map(PathBuf::from).filter(|p| p.is_absolute());
    let home = absolute(var("XDG_STATE_HOME"))
        .or_else(|| absolute(var("HOME")).map(|home| home.join(".local/state")))?;
    Some(home.join(crate::DIR))
}

/// `<state dir>/last-session`.
pub fn last_session_path(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    state_dir(var).map(|dir| dir.join(LAST_SESSION))
}

/// A desktop id as the list keeps it: the file name without `.desktop`, no folder, no line
/// break, no control character.
fn valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID
        && !id.starts_with('.')
        && !id.contains('/')
        && !id.chars().any(char::is_control)
}

/// The ids of `text`, one per line, in their order: the invalid ones and the repeated ones left
/// out, `MAX_APPS` at most.
pub fn parse_apps(text: &str) -> Vec<String> {
    let mut apps: Vec<String> = Vec::new();
    for id in text.lines().map(str::trim).filter(|id| valid(id)) {
        if apps.len() < MAX_APPS && !apps.iter().any(|known| known == id) {
            apps.push(id.to_owned());
        }
    }
    apps
}

/// The text of the list of `apps`, kept as `parse_apps` reads it back.
pub fn format_apps(apps: &[String]) -> String {
    let apps: Vec<&str> = apps
        .iter()
        .map(String::as_str)
        .filter(|id| valid(id))
        .collect();
    parse_apps(&apps.join("\n"))
        .iter()
        .map(|id| format!("{id}\n"))
        .collect()
}

/// The last session's applications at `path`; none when the file is absent or unreadable.
pub fn read_apps(path: &Path) -> Vec<String> {
    mime_apps::read_bounded(path, mime_apps::MAX_SETTINGS_SIZE)
        .map(|text| parse_apps(&text))
        .unwrap_or_default()
}

/// Takes the last session's applications at `path` for the login: reads them, then renames the
/// file to `CONSUMED`, which lets the dock of this session write its own list. None when the
/// file is absent. An error only when the file is there and cannot be renamed.
pub fn take_apps(path: &Path) -> io::Result<Vec<String>> {
    let apps = read_apps(path);
    match std::fs::rename(path, path.with_file_name(CONSUMED)) {
        Ok(()) => Ok(apps),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Writes `apps` to `path`, atomically, its folder made first.
pub fn write_apps(path: &Path, apps: &[String]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    mime_apps::write_atomically(path, &format_apps(apps))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |key| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| v.into())
    }

    #[test]
    fn the_setting_is_on_unless_the_file_says_false() {
        assert!(SessionConfig::parse("").reopen_apps);
        assert!(!SessionConfig::parse("reopen-apps = false\n").reopen_apps);
        assert!(SessionConfig::parse("reopen-apps = maybe\nother = 1\n").reopen_apps);
        // The last line counts.
        let text = "reopen-apps = false\nreopen-apps = true\n";
        assert!(SessionConfig::parse(text).reopen_apps);
        let missing = std::env::temp_dir().join("desktop-config-session-none.conf");
        assert_eq!(SessionConfig::read(&missing), SessionConfig::default());
    }

    #[test]
    fn the_list_lives_in_the_state_folder() {
        let home = [("HOME", "/home/u")];
        assert_eq!(
            last_session_path(env(&home)),
            Some("/home/u/.local/state/sherlockos/last-session".into())
        );
        let set = [("HOME", "/home/u"), ("XDG_STATE_HOME", "/state")];
        assert_eq!(
            last_session_path(env(&set)),
            Some("/state/sherlockos/last-session".into())
        );
        let relative = [("XDG_STATE_HOME", "state")];
        assert_eq!(last_session_path(env(&relative)), None);
        assert_eq!(
            SessionConfig::path(env(&home)),
            Some("/home/u/.config/sherlockos/session.conf".into())
        );
    }

    #[test]
    fn the_list_keeps_valid_ids_once_and_in_order() {
        let text = "org.kde.konsole\n\nfirefox\n../x\na/b\norg.kde.konsole\n .hidden\nfiles\n";
        assert_eq!(parse_apps(text), ["org.kde.konsole", "firefox", "files"]);
        let many: Vec<String> = (0..40).map(|i| format!("app{i}")).collect();
        let kept = parse_apps(&format_apps(&many));
        assert_eq!(kept.len(), MAX_APPS);
        assert_eq!(kept[0], "app0");
        let bad = [String::from("ok"), String::from("two\nlines")];
        assert_eq!(format_apps(&bad), "ok\n");
    }

    #[test]
    fn the_list_is_written_and_read_back() {
        let dir =
            std::env::temp_dir().join(format!("desktop-config-session-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("sherlockos").join(LAST_SESSION);
        assert!(read_apps(&path).is_empty(), "absent: nothing");
        let apps = [String::from("firefox"), String::from("org.kde.konsole")];
        write_apps(&path, &apps).unwrap();
        assert_eq!(read_apps(&path), apps);
        // Taken at login: read once, then out of the way.
        assert_eq!(take_apps(&path).unwrap(), apps);
        assert!(!path.exists() && path.with_file_name(CONSUMED).exists());
        assert!(take_apps(&path).unwrap().is_empty());
        write_apps(&path, &[]).unwrap();
        assert!(read_apps(&path).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
