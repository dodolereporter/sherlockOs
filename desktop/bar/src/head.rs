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
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Head {
    pub state: State,
    pub since: Duration,
    pub shown: bool,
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
