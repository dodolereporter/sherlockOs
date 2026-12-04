//! Sherlock's head in the bar (lot A-24): its tile among the indicators, with a dot that says
//! what Sherlock does (`sherlock_ui::presence`), from its single state (`sherlock-state`).
//! Shown while `sherlock.conf` says `bar = on`; both files are followed on a thread of their
//! own.

use std::path::PathBuf;
use std::time::Duration;

use iced::futures::Stream;
use iced::futures::channel::mpsc;
use sherlock_state::State;
use sherlock_ui::presence::Dot;

/// What the head shows: the state, since when (the bar's clock), and whether it is shown.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Head {
    pub state: State,
    pub since: Duration,
    pub shown: bool,
    /// The launcher's service, which a click asks for Sherlock's panel (lot A-24c); the
    /// session's unless a test sets it.
    pub launcher: Option<PathBuf>,
}

/// The launcher's service of the session: `$XDG_RUNTIME_DIR/launcher.sock`.
pub fn launcher_socket() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    dir.is_absolute()
        .then(|| launcher::service::socket(&dir, launcher::service::LAUNCHER))
}

/// Asks the launcher's service at `socket` for Sherlock's panel, on a thread of its own: a
/// launcher that hangs never holds the bar (lot A-24c).
pub fn open_panel(socket: Option<PathBuf>) {
    let Some(socket) = socket.or_else(launcher_socket) else {
        tracing::warn!("no launcher to open Sherlock's panel");
        return;
    };
    let spawned = std::thread::Builder::new()
        .name(String::from("open-sherlock"))
        .spawn(move || {
            let asked = launcher::service::send(&socket, launcher::service::Request::Sherlock);
            if let Err(error) = asked {
                tracing::warn!(%error, "the launcher did not open Sherlock's panel");
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "cannot ask for Sherlock's panel");
    }
}

impl Head {
    /// A new state or setting at `now`.
    pub fn set(&mut self, state: State, shown: bool, now: Duration) {
        if state != self.state {
            self.since = now;
        }
        self.state = state;
        self.shown = shown;
    }

    /// The dot of the state.
    pub fn dot(&self) -> Dot {
        dot(self.state)
    }

    /// Frames are needed: shown, and breathing.
    pub fn running(&self) -> bool {
        self.shown && self.dot().moving(sherlock_ui::motion::reduced())
    }
}

/// The dot of `state`.
pub fn dot(state: State) -> Dot {
    match state {
        State::Rest => Dot::None,
        State::Listening => Dot::Listening,
        State::Thinking => Dot::Thinking,
        State::WaitingConsent | State::Alert => Dot::Attention,
        State::Success => Dot::Success,
        State::Failure => Dot::Failure,
    }
}

/// What the head says of `state`.
pub fn label(state: State) -> &'static str {
    use sherlock_ui::presence::text;
    let said = match state {
        State::Rest => text::REST,
        State::Listening => text::LISTENING,
        State::Thinking => text::THINKING,
        State::WaitingConsent | State::Alert => text::ATTENTION,
        State::Success => text::SUCCESS,
        State::Failure => text::FAILURE,
    };
    said.get()
}

/// The first entry of the Sherlock menu (lot A-32): « Demander à Sherlock » while he rests, what
/// he is doing otherwise.
pub fn menu_label(state: State) -> &'static str {
    use sherlock_ui::strings::top_bar;
    match state {
        State::Rest => top_bar::ASK_SHERLOCK.get(),
        State::Alert => top_bar::SHERLOCK_ALERT.get(),
        other => label(other),
    }
}

/// The state and whether the head is shown, at once and at each change of either.
pub fn watch() -> impl Stream<Item = (State, bool)> {
    let (sender, receiver) = mpsc::unbounded();
    let state = sherlock_state::session_path();
    let settings = desktop_config::sherlock::config_file(|key| std::env::var_os(key));
    let spawned = std::thread::Builder::new()
        .name(String::from("sherlock-head"))
        .spawn(move || follow(state, settings, &sender));
    if let Err(error) = spawned {
        tracing::warn!(%error, "Sherlock's head does not follow its state");
    }
    receiver
}

/// Looks at both files every `sherlock_state::PACE` until the receiver is gone.
fn follow(
    state: Option<PathBuf>,
    settings: Option<PathBuf>,
    sender: &mpsc::UnboundedSender<(State, bool)>,
) {
    let mut last = None;
    loop {
        let now_state = state.as_deref().map_or(State::Rest, sherlock_state::read);
        let shown = settings
            .as_deref()
            .and_then(|path| desktop_config::sherlock::Config::read(path).ok())
            .unwrap_or_default()
            .bar;
        let now = (now_state, shown);
        if last != Some(now) {
            if sender.unbounded_send(now).is_err() {
                return;
            }
            last = Some(now);
        }
        std::thread::sleep(sherlock_state::PACE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lot A-24c: a click on the head asks the launcher's service for Sherlock's panel, off
    /// the interface thread.
    #[test]
    fn a_click_asks_the_launcher_for_sherlock_s_panel() {
        use std::io::{BufRead as _, BufReader, Write as _};
        let dir = std::env::temp_dir().join(format!("bar-head-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let socket = dir.join("launcher.sock");
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        open_panel(Some(socket));
        let (stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        assert_eq!(line, "sherlock\n");
        (&stream).write_all(b"ok\n").unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_state_has_its_dot_and_its_words() {
        assert_eq!(dot(State::Rest), Dot::None);
        assert_eq!(dot(State::Alert), dot(State::WaitingConsent));
        for state in State::ALL {
            assert!(label(state).starts_with("Sherlock"));
        }
        let mut head = Head::default();
        head.set(State::Thinking, true, Duration::from_secs(3));
        head.set(State::Thinking, true, Duration::from_secs(5));
        assert_eq!(head.since, Duration::from_secs(3), "the same state goes on");
        head.set(State::Rest, false, Duration::from_secs(6));
        assert!(!head.running());
    }
}
