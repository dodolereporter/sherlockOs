//! The form going from one screen to another (lot Q-62), on the lock and the login screen: the
//! pointer reaches another screen, the form fades out where it was and fades in, rising, where
//! the pointer is. What is typed stays: it is the screen's, not a surface's. A new move during
//! one starts from where the form is on each screen. With « Réduire les animations », the form
//! jumps.

use std::time::Duration;

use iced::window;
use sherlock_ui::lock::screen::FORM_MOVE;
use sherlock_ui::motion::Ease;

/// A move of the form, from the screen `from` to `to`, started at `at`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    from: window::Id,
    to: window::Id,
    at: Duration,
    /// How present the form was on each screen when the move started.
    from_start: f32,
    to_start: f32,
}

impl Move {
    /// The form leaves `from` for `to` at `now`, `before` being the move under way, if any.
    /// `None` when the animations are reduced: the form then simply shows on `to`.
    pub fn begin(
        before: Option<Self>,
        from: window::Id,
        to: window::Id,
        now: Duration,
        reduced: bool,
    ) -> Option<Self> {
        if reduced {
            return None;
        }
        let present = |id| before.and_then(|b| b.presence(id, now));
        Some(Self {
            from,
            to,
            at: now,
            from_start: present(from).unwrap_or(1.0),
            to_start: present(to).unwrap_or(0.0),
        })
    }

    /// How present the form is on the screen `id` at `now`, from 0 to 1, while the move runs:
    /// `None` for another screen, or once it is over.
    pub fn presence(&self, id: window::Id, now: Duration) -> Option<f32> {
        if !self.running(now) {
            return None;
        }
        let t = now.saturating_sub(self.at).as_secs_f32() / FORM_MOVE.as_secs_f32();
        let eased = Ease::OutCubic.apply(t.clamp(0.0, 1.0));
        if id == self.to {
            Some(self.to_start + (1.0 - self.to_start) * eased)
        } else if id == self.from {
            Some(self.from_start * (1.0 - eased))
        } else {
            None
        }
    }

    pub fn running(&self, now: Duration) -> bool {
        now < self.at + FORM_MOVE
    }

    /// The screen the form leaves.
    pub fn from(&self) -> window::Id {
        self.from
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_fades_out_then_in_and_a_new_move_starts_where_it_is() {
        let (a, b) = (window::Id::unique(), window::Id::unique());
        let start = Duration::from_secs(1);
        let m = Move::begin(None, a, b, start, false).unwrap();
        assert_eq!(m.presence(a, start), Some(1.0));
        assert_eq!(m.presence(b, start), Some(0.0));
        let half = start + FORM_MOVE / 2;
        let (left, came) = (m.presence(a, half).unwrap(), m.presence(b, half).unwrap());
        assert!(left < 0.5 && came > 0.5, "{left} {came}");
        assert_eq!(
            m.presence(b, start + FORM_MOVE),
            None,
            "over: the form is simply there"
        );
        // Back to `a` halfway: it starts from where it was on each screen.
        let back = Move::begin(Some(m), b, a, half, false).unwrap();
        assert_eq!(back.presence(b, half), Some(came));
        assert_eq!(back.presence(a, half), Some(left));
        // Reduced: no move.
        assert_eq!(Move::begin(None, a, b, start, true), None);
    }
}
