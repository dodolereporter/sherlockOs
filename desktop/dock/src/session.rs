//! The applications of the session, kept for the next login (lot D-49): the desktop ids of the
//! applications that have a window, written once they have not changed for
//! `desktop_config::session::SAVE_DELAY`. At the end of a session every program stops at once,
//! the dock with the applications: the windows that close then are never written, the list
//! stays the one of the session at rest. `sherlockos-autostart` reopens them (see
//! `docs/autostart.md`).

use std::{
    path::PathBuf,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    time::Duration,
};

/// Keeps the list of the session's applications: each new list goes to a thread that writes it
/// once it has stayed the same for its delay.
#[derive(Debug, Clone)]
pub struct Recorder {
    sender: Sender<Vec<String>>,
}

impl Recorder {
    /// Writes to `path`, `delay` after the last change.
    pub fn start(path: PathBuf, delay: Duration) -> Self {
        let (sender, receiver) = mpsc::channel::<Vec<String>>();
        let spawned = std::thread::Builder::new()
            .name("session-apps".into())
            .spawn(move || {
                let mut written: Option<Vec<String>> = None;
                while let Ok(mut pending) = receiver.recv() {
                    // Newer lists replace it until one stays for the whole delay.
                    loop {
                        match receiver.recv_timeout(delay) {
                            Ok(newer) => pending = newer,
                            Err(RecvTimeoutError::Timeout) => break,
                            // The dock stops: what has not stayed is not written.
                            Err(RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    if written.as_ref() == Some(&pending) {
                        continue;
                    }
                    match desktop_config::session::write_apps(&path, &pending) {
                        Ok(()) => {
                            tracing::debug!(apps = ?pending, "applications of the session kept");
                            written = Some(pending);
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

    #[test]
    fn a_list_is_written_once_it_stays_and_a_short_lived_one_never() {
        let dir = std::env::temp_dir().join(format!("dock-session-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("last-session");
        let delay = Duration::from_millis(100);
        let recorder = Recorder::start(path.clone(), delay);
        let apps = |ids: &[&str]| ids.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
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
}
