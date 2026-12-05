//! The keyboard shortcut of the launcher (lot C-01): Super + Space, or Alt + Space in nested
//! mode, starts `launcher` with the compositor's Wayland socket (and its X11 display). The
//! launcher is started on demand: started again while open, it closes the open one, so the
//! same shortcut opens and closes it (`docs/launcher.md`). The program is
//! `$SHERLOCKOS_BIN/launcher` when that file exists, `launcher` in the session's `PATH`
//! otherwise. F4 starts the applications view, `sherlockos-apps`, the same way (lot D-41); the
//! four finger pinch starts it with `--show` or `--hide` (lot D-41c). Super + V starts the
//! clipboard history panel, `sherlockos-clipboard` (lot D-42). Super + comma (Alt + comma
//! nested) starts Control Room, as « Réglages » in the Sherlock menu of the bar does (lot Q-31).

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

use crate::State;

/// Name of the program.
pub const PROGRAM: &str = "launcher";

/// The applications view (lot D-41), found the same way, started by F4.
pub const APPLICATIONS: &str = "sherlockos-apps";

/// Control Room, found the same way, started by Super + comma. The bar's Sherlock menu starts
/// the same program for « Réglages ».
pub const SETTINGS: &str = "control-room";

/// The options of `APPLICATIONS` that only show, or only hide, the view (lot D-41c).
pub const SHOW: &str = "--show";
pub const HIDE: &str = "--hide";

/// The clipboard history panel (lot D-42), found the same way, started by Super + V.
pub const CLIPBOARD: &str = "sherlockos-clipboard";

/// The script that changes the mode of the session (ADR 0062), started by Super + G.
pub const MODE_PROGRAM: &str = "sherlockos-mode";

/// The Games interface, which Super + G asks for its Quick Access menu in the game mode.
pub const GAMES_PROGRAM: &str = "sherlockos-games";

/// The folder of the session's programs, as `sherlockos-session` exports it.
pub const BIN_VAR: &str = "SHERLOCKOS_BIN";

/// The launcher to start: `PROGRAM` in the folder `var` gives for `BIN_VAR` if it is there,
/// else `PROGRAM` alone, looked for in the `PATH`.
pub fn program(var: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    program_named(PROGRAM, var)
}

/// `name` in the folder `var` gives for `BIN_VAR` if it is there, else `name` in the `PATH`.
pub fn program_named(name: &str, var: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    var(BIN_VAR)
        .map(|dir| Path::new(&dir).join(name))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| name.into())
}

impl State {
    /// Replaces the program the shortcut starts (the tests, or another launcher).
    pub fn set_launcher_program(&mut self, program: PathBuf) {
        self.launcher_program = Some(program);
    }

    /// Replaces the program Super + comma starts (the tests).
    pub fn set_settings_program(&mut self, program: PathBuf) {
        self.settings_program = Some(program);
    }

    /// Starts the launcher, or closes it if it is open: a second launcher closes the first.
    pub(crate) fn start_launcher(&mut self) {
        let program = self
            .launcher_program
            .clone()
            .unwrap_or_else(|| program(|key| std::env::var_os(key)));
        self.start_shell_program(program, &[], None);
    }

    /// Opens the applications view, or closes it if it is open, the same way (lot D-41).
    pub(crate) fn start_applications(&mut self) {
        self.start_applications_with(None);
    }

    /// Super + G: asks the session for the game mode, from the desktop (ADR 0062). In the game
    /// mode, it opens the Games interface's Quick Access menu, or closes it (lot J-29).
    pub(crate) fn start_game_mode(&mut self) {
        if self.is_locked() {
            return;
        }
        if crate::mode_switch::in_game_mode() {
            let program = program_named(GAMES_PROGRAM, |key| std::env::var_os(key));
            self.start_shell_program(program, &["--quick-access"], None);
            return;
        }
        let program = program_named(MODE_PROGRAM, |key| std::env::var_os(key));
        self.start_shell_program(program, &["game"], None);
    }

    /// Starts Control Room (lot Q-31).
    pub(crate) fn start_settings(&mut self) {
        let program = self
            .settings_program
            .clone()
            .unwrap_or_else(|| program_named(SETTINGS, |key| std::env::var_os(key)));
        self.start_shell_program(program, &[], Some(SETTINGS));
    }

    /// Opens Control Room on its page `page` (`accessibility`…).
    pub(crate) fn start_settings_page(&mut self, page: &str) {
        let program = self
            .settings_program
            .clone()
            .unwrap_or_else(|| program_named(SETTINGS, |key| std::env::var_os(key)));
        self.start_shell_program(program, &["--page", page], Some(SETTINGS));
    }

    /// Shows the applications view, left as it is when it is open: fingers pinching in.
    pub(crate) fn show_applications(&mut self) {
        self.start_applications_with(Some(SHOW));
    }

    /// Hides the applications view if it is open: fingers spreading out.
    pub(crate) fn hide_applications(&mut self) {
        self.start_applications_with(Some(HIDE));
    }

    fn start_applications_with(&mut self, option: Option<&str>) {
        let program = self
            .applications_program
            .clone()
            .unwrap_or_else(|| program_named(APPLICATIONS, |key| std::env::var_os(key)));
        self.start_shell_program(program, option.as_slice(), None);
    }

    /// Replaces the program of the applications view (the tests).
    pub fn set_applications_program(&mut self, program: PathBuf) {
        self.applications_program = Some(program);
    }

    /// Opens the clipboard history panel, or closes it if it is open, the same way (lot D-42).
    pub(crate) fn start_clipboard_panel(&mut self) {
        let program = program_named(CLIPBOARD, |key| std::env::var_os(key));
        self.start_shell_program(program, &[], None);
    }

    /// Starts `program`, with `option` if any, with the compositor's Wayland socket and X11
    /// display. An application (`app`, Control Room) runs in a systemd scope of its own, its
    /// output in the user's journal (`mime_apps::launch`, lot D-53); the shell's own programs
    /// write to the session's log, as the compositor does.
    fn start_shell_program(&mut self, program: PathBuf, args: &[&str], app: Option<&str>) {
        let mut command = match app {
            Some(id) => mime_apps::launch::command(id, &program),
            None => Command::new(&program),
        };
        command.args(args);
        if let Some(socket) = &self.socket_name {
            command.env("WAYLAND_DISPLAY", socket);
        }
        match self.x_display {
            Some(n) => command.env("DISPLAY", format!(":{n}")),
            None => command.env_remove("DISPLAY"),
        };
        match command.spawn() {
            Ok(mut child) => {
                tracing::info!(program = %program.display(), "started");
                // A thread waits for it, so that it does not stay a zombie.
                let spawned = std::thread::Builder::new()
                    .name("shell-program".into())
                    .spawn(move || {
                        if let Err(err) = child.wait() {
                            tracing::warn!("waiting for a shell program: {err}");
                        }
                    });
                if let Err(err) = spawned {
                    tracing::warn!("no thread to wait for a shell program: {err}");
                }
            }
            Err(err) => tracing::warn!(program = %program.display(), "cannot start: {err}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_launcher_is_found_beside_the_programs_then_in_the_path() {
        let dir = std::env::temp_dir().join(format!("launcher-bin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let var = |dir: &Path| {
            let dir = dir.as_os_str().to_owned();
            move |key: &str| (key == BIN_VAR).then(|| dir.clone())
        };
        // Not there: the PATH.
        assert_eq!(program(var(&dir)), PathBuf::from(PROGRAM));
        assert_eq!(program(|_| None), PathBuf::from(PROGRAM));
        std::fs::write(dir.join(PROGRAM), b"").unwrap();
        assert_eq!(program(var(&dir)), dir.join(PROGRAM));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
