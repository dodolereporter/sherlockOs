//! Writing the pinned list off the interface thread: reading the file again, writing it and
//! flushing it to the disk take as long as the disk wants (a busy btrfs, a network home), and
//! the dock must keep drawing meanwhile. One thread of its own writes the changes in their
//! order; when several are waiting, only the last one is written.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

use crate::pins;

/// A change to write: the file, the pinned list and whether Sherlock is shown.
type Change = (PathBuf, Vec<String>, bool, dock_config::stack::Stack);

/// The writer of the pinned list into `dock.conf`.
#[derive(Debug, Default)]
pub struct Saver {
    sender: Option<mpsc::Sender<Change>>,
    /// Changes handed to the thread so far.
    sent: u64,
    /// What the thread did with them: the tests wait on it rather than on the file (lot Q-60).
    done: Arc<Done>,
}

/// The changes the thread is done with, and the error of the last write, if it failed;
/// signalled after each write.
#[derive(Debug, Default)]
struct Done {
    state: Mutex<(u64, Option<String>)>,
    signal: Condvar,
}

impl Done {
    fn record(&self, count: u64, outcome: Result<(), String>) {
        if let Ok(mut state) = self.state.lock() {
            *state = (state.0 + count, outcome.err());
        }
        self.signal.notify_all();
    }
}

impl Saver {
    /// Writes `pinned` and whether Sherlock is shown into the file at `path`, later and on the
    /// writer's thread, started at the first change. The file is read again first and only
    /// these change (`pins::write`): a file that cannot be read is never written over.
    pub fn save(
        &mut self,
        path: PathBuf,
        pinned: Vec<String>,
        sherlock: bool,
        stack: dock_config::stack::Stack,
    ) {
        let mut change = (path, pinned, sherlock, stack);
        self.sent += 1;
        if let Some(sender) = &self.sender {
            match sender.send(change) {
                Ok(()) => return,
                // The thread is gone: a new one takes the change.
                Err(mpsc::SendError(back)) => change = back,
            }
        }
        let (sender, receiver) = mpsc::channel();
        let done = Arc::clone(&self.done);
        let spawned = std::thread::Builder::new()
            .name(String::from("dock-save"))
            .spawn(move || write_all(&receiver, &done));
        match spawned {
            Ok(_) => {
                // The thread just started holds the receiver: this cannot fail.
                let _ = sender.send(change);
                self.sender = Some(sender);
            }
            Err(error) => {
                tracing::warn!(%error, "cannot start the thread that saves the dock");
                self.done.record(1, Err(error.to_string()));
            }
        }
    }

    /// Waits until every change handed so far is written, `patience` at most: the outcome of
    /// the last write, or an error when it is still not done. For the tests, which wait on the
    /// writer's signal rather than read the file over and over (lot Q-60).
    pub fn wait(&self, patience: Duration) -> Result<(), String> {
        let deadline = Instant::now() + patience;
        let mut state = self.done.state.lock().map_err(|e| e.to_string())?;
        while state.0 < self.sent {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("{} of {} changes written", state.0, self.sent));
            }
            state = self
                .done
                .signal
                .wait_timeout(state, left)
                .map_err(|e| e.to_string())?
                .0;
        }
        state.1.clone().map_or(Ok(()), Err)
    }
}

/// Writes each change until the dock is gone; of several waiting, the last.
fn write_all(receiver: &mpsc::Receiver<Change>, done: &Done) {
    while let Ok(mut change) = receiver.recv() {
        let mut count = 1;
        while let Ok(newer) = receiver.try_recv() {
            change = newer;
            count += 1;
        }
        let (path, pinned, sherlock, stack) = change;
        let outcome = pins::write(&path, &pinned, sherlock, stack);
        if let Err(error) = &outcome {
            tracing::warn!(%error, path = %path.display(), "cannot save the pinned applications");
        }
        done.record(count, outcome.map_err(|e| e.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dock_config::DockConfig;

    /// Longest wait for a write: the disk of a loaded machine may take seconds to flush.
    const PATIENCE: Duration = Duration::from_secs(60);

    #[test]
    fn changes_are_written_in_their_order() {
        let dir = std::env::temp_dir().join(format!("dock-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("dock.conf");
        let mut saver = Saver::default();
        for last in ["a", "b", "c"] {
            saver.save(
                path.clone(),
                vec![String::from(last)],
                true,
                Default::default(),
            );
        }
        // The writer says when it is done (lot Q-60): no fixed delay, and a failed write says
        // why instead of « never written ».
        assert_eq!(saver.wait(PATIENCE), Ok(()));
        let read = DockConfig::load(&path).ok().and_then(|(c, _)| c.pinned);
        assert_eq!(read, Some(vec![String::from("c")]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_handed_is_nothing_to_wait_for_and_a_failed_write_says_why() {
        let mut saver = Saver::default();
        assert_eq!(saver.wait(Duration::ZERO), Ok(()));
        // A folder where the file should be: it cannot be written.
        let dir = std::env::temp_dir().join(format!("dock-save-fail-{}", std::process::id()));
        let path = dir.join("dock.conf");
        let _ = std::fs::create_dir_all(path.join("in-the-way"));
        saver.save(path, Vec::new(), true, Default::default());
        assert!(saver.wait(PATIENCE).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
