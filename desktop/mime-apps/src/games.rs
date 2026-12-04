//! The launchers and the games, which the desktop does not show (ADR 0062): Steam, Heroic,
//! Lutris and every entry that is a game belong to the game mode. The Applications view, the
//! launcher's search and the dock all ask this one question.

use std::path::{Path, PathBuf};

/// Desktop file ids of the game launchers, without `.desktop`.
const LAUNCHERS: [&str; 6] = [
    "steam",
    "com.valvesoftware.Steam",
    "lutris",
    "net.lutris.Lutris",
    "heroic",
    "com.heroicgameslauncher.hgl",
];

/// The start of the URLs that start a game in a launcher.
const URLS: [&str; 3] = ["steam://rungameid/", "lutris:rungame/", "heroic://launch"];

/// Whether an entry with this desktop file `id`, `categories` and `exec` line is a game or a
/// game launcher: its categories hold `Game` or a `*Game` one (`ActionGame`, `BoardGame`…), its
/// id is a launcher's, or its command starts a launcher's URL.
pub fn is_game_related(id: &str, categories: &[String], exec: &str) -> bool {
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    categories.iter().any(|c| c.ends_with("Game"))
        || LAUNCHERS.iter().any(|l| l.eq_ignore_ascii_case(id))
        || exec
            .split_whitespace()
            .map(|word| word.trim_matches('"'))
            .any(|word| URLS.iter().any(|url| word.starts_with(url)))
}

/// Whether the windows with this `app_id` (Wayland) or class (X11) are a launcher's or a
/// game's, which no icon of the dock shows (ADR 0062): a launcher's id, `steamwebhelper`, or
/// `steam_app_<id>`, the class Proton gives a game.
pub fn is_game_window(app_id: &str) -> bool {
    let lower = app_id.to_ascii_lowercase();
    let id = lower.strip_suffix(".desktop").unwrap_or(&lower);
    LAUNCHERS.iter().any(|l| l.eq_ignore_ascii_case(id))
        || id == "steamwebhelper"
        || id.starts_with("steam_app_")
}

/// Program that starts another on the dedicated card (`desktop/gpu-run`).
pub const GPU_RUN: &str = "sherlockos-gpu-run";

/// `GPU_RUN`, found as the session finds its programs: in the folder `var` gives for
/// `SHERLOCKOS_BIN` when it is there, else in the `PATH`.
pub fn gpu_run_program(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    var("SHERLOCKOS_BIN")
        .map(|dir| Path::new(&dir).join(GPU_RUN))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| GPU_RUN.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn related(id: &str, categories: &[&str], exec: &str) -> bool {
        let categories: Vec<String> = categories.iter().map(|c| (*c).to_owned()).collect();
        is_game_related(id, &categories, exec)
    }

    #[test]
    fn the_windows_of_the_launchers_and_of_proton_games_are_recognised() {
        for id in [
            "steam",
            "Steam",
            "steamwebhelper",
            "steam_app_220",
            "lutris",
            "heroic",
        ] {
            assert!(is_game_window(id), "{id}");
        }
        for id in ["org.kde.konsole", "steamcmd", "firefox"] {
            assert!(!is_game_window(id), "{id}");
        }
    }

    #[test]
    fn the_gpu_runner_is_found_beside_the_session_programs() {
        let dir = std::env::temp_dir().join(format!("games-gpu-run-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let var = |_: &str| Some(dir.clone().into_os_string());
        assert_eq!(gpu_run_program(var), PathBuf::from(GPU_RUN));
        let file = dir.join(GPU_RUN);
        let _ = std::fs::write(&file, "");
        assert_eq!(gpu_run_program(var), file);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_game_categories_hide_an_entry() {
        assert!(related("a.desktop", &["Game"], "a"));
        assert!(related("a.desktop", &["Utility", "ActionGame"], "a"));
        assert!(related("a.desktop", &["BoardGame"], "a"));
        assert!(!related("a.desktop", &["Utility", "Network"], "a"));
        assert!(!related("a.desktop", &[], "a"));
    }

    #[test]
    fn the_launchers_are_hidden_by_id() {
        for id in [
            "steam",
            "steam.desktop",
            "com.valvesoftware.Steam.desktop",
            "lutris",
            "net.lutris.Lutris",
            "heroic",
            "com.heroicgameslauncher.hgl.desktop",
        ] {
            assert!(related(id, &["Network"], "launcher"), "{id}");
        }
        assert!(!related("steamcmd.desktop", &["Network"], "steamcmd"));
        assert!(!related("org.kde.konsole.desktop", &[], "konsole"));
    }

    #[test]
    fn the_entries_that_start_a_launcher_url_are_hidden() {
        assert!(related("a.desktop", &[], "steam steam://rungameid/220 %U"));
        assert!(related(
            "a.desktop",
            &[],
            "xdg-open \"lutris:rungame/my-game\""
        ));
        assert!(related(
            "a.desktop",
            &[],
            "heroic heroic://launch/legendary/abc"
        ));
        assert!(!related("a.desktop", &[], "steam://install/220"));
        assert!(!related(
            "a.desktop",
            &[],
            "firefox https://store.steampowered.com"
        ));
    }
}
