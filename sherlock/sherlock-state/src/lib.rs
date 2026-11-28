//! Sherlock's single state (lot A-24): what Sherlock is doing, published in one place, so that
//! its three presences (the mascot of the panel, the companion on the screen, the head in the
//! bar) show the same thing.
//!
//! The state is one word in `$XDG_RUNTIME_DIR/sherlock/state` (the folder 0700, the file 0600),
//! written whole (a new file renamed over the old one). sherlockd writes it as a request goes
//! (`sherlockd --ask`: thinking, waiting for an agreement, success, failure) and its watchers
//! when they alert; the launcher writes `listening` while its panel waits for a request. A
//! short state goes back to rest by itself: success and failure after `SHORT`, an alert after
//! `ALERT`, counted from the file's change, so that a presence started later sees the same.
//!
//! `follow` reads it on a thread of its own, at `PACE`, and sends each change: one `stat` each
//! time, the file read only when it changed.

use std::io::{Read as _, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

/// How long success and failure show before rest.
pub const SHORT: Duration = Duration::from_secs(4);
/// How long an alert shows before rest.
pub const ALERT: Duration = Duration::from_secs(60);
/// How often `follow` looks at the file.
pub const PACE: Duration = Duration::from_millis(250);
/// The longest file read: a word.
const MAX_BYTES: u64 = 32;

/// What Sherlock is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum State {
    #[default]
    Rest,
    /// Its panel is open, waiting for a request.
    Listening,
    Thinking,
    /// A step waits for the user's agreement.
    WaitingConsent,
    Success,
    Failure,
    /// A watcher alerted.
    Alert,
}

impl State {
    pub const ALL: [Self; 7] = [
        Self::Rest,
        Self::Listening,
        Self::Thinking,
        Self::WaitingConsent,
        Self::Success,
        Self::Failure,
        Self::Alert,
    ];

    /// Its word in the file.
    pub fn word(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Listening => "listening",
            Self::Thinking => "thinking",
            Self::WaitingConsent => "waiting-consent",
            Self::Success => "success",
            Self::Failure => "failure",
            Self::Alert => "alert",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.word() == word.trim())
    }

    /// How long it lasts by itself; `None`: until another one comes.
    pub fn lasts(self) -> Option<Duration> {
        match self {
            Self::Success | Self::Failure => Some(SHORT),
            Self::Alert => Some(ALERT),
            _ => None,
        }
    }
}

/// `<runtime dir>/sherlock/state`, the runtime folder from `XDG_RUNTIME_DIR`.
pub fn session_path() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    runtime
        .is_absolute()
        .then(|| runtime.join("sherlock").join("state"))
}

/// Writes `state` at `path`, whole: a reader never sees half a word.
pub fn publish(path: &Path, state: State) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
    }
    let new = path.with_extension("new");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&new)?;
    file.write_all(format!("{}\n", state.word()).as_bytes())?;
    std::fs::rename(&new, path)
}

/// `publish` at the session's path; a failure only goes to the caller's log.
pub fn publish_session(state: State) -> std::io::Result<()> {
    match session_path() {
        Some(path) => publish(&path, state),
        None => Err(std::io::Error::other("no XDG_RUNTIME_DIR")),
    }
}

/// The state at `path` at `now`: rest without a file, or once a short state has lasted.
pub fn read_at(path: &Path, now: SystemTime) -> State {
    let Ok(file) = std::fs::File::open(path) else {
        return State::Rest;
    };
    let changed = file.metadata().and_then(|m| m.modified()).ok();
    let mut word = String::new();
    if file.take(MAX_BYTES).read_to_string(&mut word).is_err() {
        return State::Rest;
    }
    let state = State::parse(&word).unwrap_or_default();
    let since = changed
        .and_then(|c| now.duration_since(c).ok())
        .unwrap_or_default();
    match state.lasts() {
        Some(lasts) if since >= lasts => State::Rest,
        _ => state,
    }
}

/// The state at `path` now.
pub fn read(path: &Path) -> State {
    read_at(path, SystemTime::now())
}

/// Sends the state at `path` at once, then each time it changes, on a thread of its own, until
/// the receiver is gone.
pub fn follow(path: PathBuf) -> std::io::Result<mpsc::Receiver<State>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name(String::from("sherlock-state"))
        .spawn(move || {
            let mut last: Option<(Option<SystemTime>, State)> = None;
            loop {
                let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                // Read again when the file changed, or while a short state may run out.
                let due = match last {
                    Some((when, state)) => when != changed || state.lasts().is_some(),
                    None => true,
                };
                if due {
                    let state = read(&path);
                    if last.map(|(_, s)| s) != Some(state) && sender.send(state).is_err() {
                        return;
                    }
                    last = Some((changed, state));
                }
                std::thread::sleep(PACE);
            }
        })?;
    Ok(receiver)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sherlock-state-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("sherlock").join("state")
    }

    #[test]
    fn a_state_is_published_whole_private_and_read_back() {
        let path = temp("publish");
        assert_eq!(read(&path), State::Rest, "nothing yet");
        for state in State::ALL {
            publish(&path, state).unwrap();
            assert_eq!(read(&path), state);
            assert_eq!(State::parse(state.word()), Some(state));
        }
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        std::fs::write(&path, "nonsense\n").unwrap();
        assert_eq!(read(&path), State::Rest);
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn a_short_state_goes_back_to_rest_by_itself() {
        let path = temp("short");
        publish(&path, State::Success).unwrap();
        let now = SystemTime::now();
        assert_eq!(read_at(&path, now), State::Success);
        assert_eq!(read_at(&path, now + SHORT), State::Rest);
        publish(&path, State::Alert).unwrap();
        assert_eq!(read_at(&path, now + SHORT), State::Alert);
        assert_eq!(read_at(&path, now + ALERT + PACE), State::Rest);
        publish(&path, State::Thinking).unwrap();
        assert_eq!(
            read_at(&path, now + ALERT * 10),
            State::Thinking,
            "until another comes"
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn each_change_is_followed_once() {
        let path = temp("follow");
        let states = follow(path.clone()).unwrap();
        let next = || states.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(next(), State::Rest);
        publish(&path, State::Thinking).unwrap();
        assert_eq!(next(), State::Thinking);
        publish(&path, State::WaitingConsent).unwrap();
        assert_eq!(next(), State::WaitingConsent);
        publish(&path, State::WaitingConsent).unwrap();
        publish(&path, State::Thinking).unwrap();
        assert_eq!(next(), State::Thinking, "the same state twice is sent once");
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }
}
