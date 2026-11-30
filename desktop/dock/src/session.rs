//! The applications of the session, kept for the next login (lot D-49): the desktop ids of the
//! applications that have a window, written once they have not changed for
//! `desktop_config::session::SAVE_DELAY`. At the end of a session every program stops at once,
//! the dock with the applications: the windows that close then are never written, the list
//! stays the one of the session at rest. `sherlockos-autostart` reopens them (see
//! `docs/autostart.md`).
//!
//! At login the dock starts with no window, at the same time as `sherlockos-autostart`: nothing
//! is written while the last session's list is still there, until autostart has taken it (the
//! file is gone) or `CONSUME_WAIT` has passed. A dock started again during the session, which
//! finds its own list there, waits the same way.

use std::{
    path::PathBuf,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};

/// Keeps the list of the session's applications: each new list goes to a thread that writes it
/// once it has stayed the same for its delay.
#[derive(Debug, Clone)]
pub struct Recorder {
    sender: Sender<Vec<String>>,
}

impl Recorder {
    /// Writes to `path`, `delay` after the last change, once the list of the last session at
    /// `path` has been taken, or `wait` after the start.
    pub fn start(path: PathBuf, delay: Duration, wait: Duration) -> Self {
        let (sender, receiver) = mpsc::channel::<Vec<String>>();
        let spawned = std::thread::Builder::new()
            .name("session-apps".into())
            .spawn(move || {
                let start = Instant::now();
                let mut free = false;
                let mut written: Option<Vec<String>> = None;
                let mut pending: Option<Vec<String>> = None;
                loop {
                    // Newer lists replace the pending one until one stays for the whole delay.
                    let next = match pending {
                        Some(_) => receiver.recv_timeout(delay),
                        None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    };
                    match next {
                        Ok(newer) => {
                            pending = Some(newer);
                            continue;
                        }
                        // The dock stops: what has not stayed is not written.
                        Err(RecvTimeoutError::Disconnected) => return,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    // The last session's list, unread: kept, the pending one waits.
                    free = free || !path.exists() || start.elapsed() >= wait;
                    if !free {
                        continue;
                    }
                    let Some(apps) = pending.take() else {
                        continue;
                    };
                    if written.as_ref() == Some(&apps) {
                        continue;
                    }
                    match desktop_config::session::write_apps(&path, &apps) {
                        Ok(()) => {
                            tracing::debug!(?apps, "applications of the session kept");
                            written = Some(apps);
                        }
                        Err(error) => {
                            tracing::warn!(%error, ?path, "applications of the session not kept");
                        }
                    }
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "applications of the session not followed");
        }
        Self { sender }
    }

    /// The applications with a window now.
    pub fn record(&self, apps: Vec<String>) {
        // The thread is gone only if it could not start: logged then.
        let _ = self.sender.send(apps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| (*s).to_owned()).collect()
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dock-session-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_list_is_written_once_it_stays_and_a_short_lived_one_never() {
        let dir = folder("stays");
        let path = dir.join("last-session");
        let delay = Duration::from_millis(100);
        let recorder = Recorder::start(path.clone(), delay, Duration::from_secs(60));
        recorder.record(apps(&["firefox", "org.kde.konsole"]));
        std::thread::sleep(delay * 4);
        let read = desktop_config::session::read_apps(&path);
        assert_eq!(read, ["firefox", "org.kde.konsole"]);
        // The end of a session: the windows close one by one, then the dock stops before the
        // delay. Nothing of it is written.
        recorder.record(apps(&["firefox"]));
        recorder.record(apps(&[]));
        drop(recorder);
        std::thread::sleep(delay * 4);
        let read = desktop_config::session::read_apps(&path);
        assert_eq!(read, ["firefox", "org.kde.konsole"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The next login: the dock starts without a window while the last session's list waits
    /// for autostart. It is never replaced before autostart has taken it.
    #[test]
    fn the_last_session_s_list_is_kept_until_autostart_takes_it() {
        let dir = folder("login");
        let path = dir.join("last-session");
        desktop_config::session::write_apps(&path, &apps(&["firefox", "files"])).unwrap();
        let delay = Duration::from_millis(50);
        let recorder = Recorder::start(path.clone(), delay, Duration::from_secs(60));
        recorder.record(apps(&[]));
        std::thread::sleep(delay * 6);
        recorder.record(apps(&["firefox"]));
        std::thread::sleep(delay * 6);
        let read = desktop_config::session::read_apps(&path);
        assert_eq!(read, ["firefox", "files"], "replaced before it was read");
        // Autostart takes it: the dock's list follows.
        let taken = desktop_config::session::take_apps(&path).unwrap();
        assert_eq!(taken, ["firefox", "files"]);
        std::thread::sleep(delay * 6);
        assert_eq!(desktop_config::session::read_apps(&path), ["firefox"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Without autostart to take it, the dock writes after its wait.
    #[test]
    fn an_unread_list_is_replaced_after_the_wait() {
        let dir = folder("wait");
        let path = dir.join("last-session");
        desktop_config::session::write_apps(&path, &apps(&["firefox"])).unwrap();
        let delay = Duration::from_millis(50);
        let recorder = Recorder::start(path.clone(), delay, delay * 4);
        recorder.record(apps(&["files"]));
        std::thread::sleep(delay * 12);
        assert_eq!(desktop_config::session::read_apps(&path), ["files"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
