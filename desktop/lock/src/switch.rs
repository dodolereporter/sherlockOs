//! « Changer d'utilisateur » on the lock screen (ADR 0056, lot D-24n): the button runs
//! `sherlockos-switch-user`, which shows a second login screen on a free console; the session
//! stays open and locked, and this screen asks its password when it comes back. The tests use a
//! fake switcher.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use system_services::seats::NO_ROOM;

/// How a switch ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switched {
    /// The login screen of another console shows.
    Done,
    /// A session is open on every console.
    NoRoom,
    /// logind, systemd or polkit refused, or the program is missing.
    Failed,
}

/// What switches the user.
pub trait Switcher: Send + Sync + 'static {
    /// Runs the switch and waits for it (on a thread of its own).
    fn switch(&self) -> Switched;
}

/// The program's name, beside the lock screen's own (`/usr/lib/sherlockos`).
pub const PROGRAM: &str = "sherlockos-switch-user";

/// `sherlockos-switch-user`, found beside this program, run without a shell.
#[derive(Debug, Clone, Default)]
pub struct Program {
    /// The program; `None`: beside this program's own.
    pub path: Option<PathBuf>,
}

impl Program {
    fn path(&self) -> Option<PathBuf> {
        if let Some(path) = &self.path {
            return Some(path.clone());
        }
        let own = std::env::current_exe().ok()?;
        Some(own.parent()?.join(PROGRAM))
    }
}

impl Switcher for Program {
    fn switch(&self) -> Switched {
        let Some(path) = self.path() else {
            tracing::warn!("switch user: no path for {PROGRAM}");
            return Switched::Failed;
        };
        let status = Command::new(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status();
        match status.map(|s| s.code()) {
            Ok(Some(0)) => Switched::Done,
            Ok(Some(code)) if code == i32::from(NO_ROOM) => Switched::NoRoom,
            Ok(code) => {
                tracing::warn!(?code, "switch user: {PROGRAM} failed");
                Switched::Failed
            }
            Err(err) => {
                tracing::warn!(path = %path.display(), "switch user: {err}");
                Switched::Failed
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(name: &str, code: i32) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("lock-switch-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(PROGRAM);
        std::fs::write(&path, format!("#!/bin/sh\nexit {code}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn the_exit_code_of_the_program_says_how_the_switch_ended() {
        let run = |name, code| {
            Program {
                path: Some(script(name, code)),
            }
            .switch()
        };
        assert_eq!(run("done", 0), Switched::Done);
        assert_eq!(run("full", i32::from(NO_ROOM)), Switched::NoRoom);
        assert_eq!(run("refused", 1), Switched::Failed);
        let missing = Program {
            path: Some(PathBuf::from("/nonexistent/sherlockos-switch-user")),
        };
        assert_eq!(missing.switch(), Switched::Failed);
    }
}
