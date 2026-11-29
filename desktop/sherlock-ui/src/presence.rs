//! Sherlock's presences (lot A-24): what each shows of its single state. No board draws them:
//! the measures below are choices of the lot.
//!
//! The head in the bar is Sherlock's tile at the size of the status icons, with a dot at its
//! lower right corner saying what it does: none at rest, blue while it listens, green while it
//! thinks (breathing, still under « Réduire les animations »), amber while a step waits for the
//! agreement or a watcher alerts, green for a success, salmon for a failure.

use std::time::Duration;

use crate::color::{Color, Palette};

/// Side of the head in the bar.
pub const HEAD: f32 = 18.0;
/// Diameter of its dot, and the ring of the bar's glass around it.
pub const DOT: f32 = 7.0;
pub const DOT_RING: f32 = 1.5;
/// One breath of the dot while Sherlock thinks: its opacity goes down to `BREATH_LOW` and back.
pub const BREATH: Duration = Duration::from_millis(1400);
pub const BREATH_LOW: f32 = 0.35;

/// What the dot says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dot {
    #[default]
    None,
    Listening,
    Thinking,
    /// A step waits for the agreement, or a watcher alerted.
    Attention,
    Success,
    Failure,
}

impl Dot {
    /// Its color, `None` without a dot.
    pub fn color(self, palette: &Palette) -> Option<Color> {
        match self {
            Self::None => None,
            Self::Listening => Some(palette.blue_bright),
            Self::Thinking | Self::Success => Some(palette.accent),
            Self::Attention => Some(palette.amber),
            Self::Failure => Some(palette.salmon),
        }
    }

    /// Its opacity `elapsed` into the state: it breathes while Sherlock thinks, unless
    /// `reduced`.
    pub fn opacity(self, elapsed: Duration, reduced: bool) -> f32 {
        if self != Self::Thinking || reduced {
            return 1.0;
        }
        let phase = elapsed.as_secs_f32() / BREATH.as_secs_f32() * std::f32::consts::TAU;
        let wave = 0.5 + 0.5 * phase.cos();
        BREATH_LOW + (1.0 - BREATH_LOW) * wave
    }

    /// Whether it moves: frames are needed.
    pub fn moving(self, reduced: bool) -> bool {
        self == Self::Thinking && !reduced
    }
}

/// Sherlock's companion on the screen (lot A-24d): the side of his bubble, its room for the
/// shadow and the hide button, and how far from the screen's corner it first stands.
pub const COMPANION: f32 = 112.0;
pub const COMPANION_ROOM: f32 = 12.0;
pub const COMPANION_MARGIN: i32 = 32;

/// What the head says, for the screen readers and the tooltip (`locales/<lang>/presence.ftl`).
pub mod text {
    use crate::i18n::Tr;

    pub const REST: Tr = Tr("presence-rest");
    pub const LISTENING: Tr = Tr("presence-listening");
    pub const THINKING: Tr = Tr("presence-thinking");
    pub const ATTENTION: Tr = Tr("presence-attention");
    pub const SUCCESS: Tr = Tr("presence-success");
    pub const FAILURE: Tr = Tr("presence-failure");
    /// The button of the companion that hides it (lot A-24d): Control Room shows it again.
    pub const HIDE_COMPANION: Tr = Tr("presence-hide-companion");
}

/// The companion's bubble (lot A-24d): round, the glass of the panels, their border.
#[cfg(feature = "iced")]
pub fn companion_bubble(theme: &iced::Theme) -> iced::widget::container::Style {
    let p = crate::theme::palette(theme);
    iced::widget::container::Style {
        background: Some(iced::Background::Color(p.glass.into())),
        border: iced::border::width(crate::metrics::BORDER_WIDTH)
            .color(p.border)
            .rounded(COMPANION / 2.0),
        ..iced::widget::container::Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_breathes_only_while_thinking_and_never_when_motion_is_reduced() {
        let palette = crate::color::palette();
        assert_eq!(Dot::None.color(palette), None);
        assert_eq!(Dot::Attention.color(palette), Some(palette.amber));
        assert_eq!(Dot::Thinking.opacity(Duration::ZERO, false), 1.0);
        let half = Dot::Thinking.opacity(BREATH / 2, false);
        assert!((half - BREATH_LOW).abs() < 0.01, "{half}");
        assert_eq!(Dot::Thinking.opacity(BREATH / 2, true), 1.0);
        assert_eq!(Dot::Success.opacity(BREATH / 2, false), 1.0);
        assert!(Dot::Thinking.moving(false) && !Dot::Thinking.moving(true));
    }
}
