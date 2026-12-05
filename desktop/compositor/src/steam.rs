//! Steam's windows are never shown (ADR 0062, lot J-23): the Games interface is the only face
//! of Steam, which stays the engine behind it. A toplevel whose Wayland app id, or X11 class or
//! instance, is exactly `steam` or `steamwebhelper` (case does not matter) is not mapped and
//! takes no focus, in the desktop and in the game mode alike. The one exception is the sign-in:
//! while `$XDG_RUNTIME_DIR/sherlockos-steam-signin` exists when the window maps, it shows like
//! any other window, centered. The games Steam starts have their own class (`steam_app_<id>`,
//! or the game's own) and are never matched.

use std::path::PathBuf;

/// The file the Games interface creates while no account is signed in.
pub const SIGNIN_FILE: &str = "sherlockos-steam-signin";

/// Whether `name`, an app id, a class or an instance, is Steam's client or its web helper.
pub fn is_steam_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("steam") || name.eq_ignore_ascii_case("steamwebhelper")
}

/// Whether a window with these names is one of Steam's: any of them matches.
pub fn is_steam_window<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    names.into_iter().any(is_steam_name)
}

/// Where the sign-in file is, if the session has a runtime folder.
fn signin_file() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join(SIGNIN_FILE))
}

/// The file the Games interface creates while the user opens Steam's own interface (ADR 0062,
/// amended by lot J-32: windows are hidden only for a direct « Jouer »).
pub const SHOWN_FILE: &str = "sherlockos-steam-shown";

fn shown_file() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join(SHOWN_FILE))
}

/// Whether a window with these names stays unmapped now: Steam's own, outside the sign-in and
/// outside Steam opened by the user.
pub fn hides<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    is_steam_window(names) && !shows(signin_file(), shown_file())
}

/// Whether one of the files that let Steam show is there.
fn shows(signin: Option<PathBuf>, shown: Option<PathBuf>) -> bool {
    [signin, shown]
        .into_iter()
        .flatten()
        .any(|file| file.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_steam_and_its_web_helper_match() {
        assert!(is_steam_name("steam"));
        assert!(is_steam_name("Steam"));
        assert!(is_steam_name("STEAMWEBHELPER"));
        assert!(is_steam_name("steamwebhelper"));
        assert!(!is_steam_name("steam_app_1222670"));
        assert!(!is_steam_name("steam_proton"));
        assert!(!is_steam_name("steamos"));
        assert!(!is_steam_name("Les Sims 4"));
        assert!(!is_steam_name(""));
        assert!(!is_steam_name(" steam"));
    }

    #[test]
    fn steam_shows_while_signing_in_or_opened_by_the_user() {
        let dir = std::env::temp_dir().join(format!("steam-shown-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (signin, shown) = (dir.join(SIGNIN_FILE), dir.join(SHOWN_FILE));
        assert!(!shows(Some(signin.clone()), Some(shown.clone())));
        std::fs::write(&shown, b"").unwrap();
        assert!(shows(Some(signin.clone()), Some(shown.clone())));
        std::fs::remove_file(&shown).unwrap();
        std::fs::write(&signin, b"").unwrap();
        assert!(shows(Some(signin), None));
        assert!(!shows(None, None));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_class_or_the_instance_is_enough() {
        assert!(is_steam_window(["steamwebhelper", "steam"]));
        assert!(is_steam_window(["Other", "Steam"]));
        assert!(!is_steam_window(["steam_app_70", "steam_app_70"]));
        assert!(!is_steam_window([]));
    }
}
