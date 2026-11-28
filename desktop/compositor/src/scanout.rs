//! Direct scan-out of a fullscreen window (lot D-15): when a window covers its screen alone,
//! its buffer goes to the screen's primary plane as is, without being drawn into a frame of
//! the compositor. Fewer copies, less latency, a GPU that rests during a game or a video.
//!
//! The compositor only offers it (`FrameFlags::ALLOW_PRIMARY_PLANE_SCANOUT_ANY`); Smithay then
//! takes the buffer only if the card can show it as is (format, modifier, size, a dmabuf of
//! the card that renders, an atomic test that passes), and composes the frame otherwise. It is
//! never offered:
//!
//! - without a fullscreen window on that screen, or while Mission Control is open;
//! - under the veil before the inactivity, or while the screens go off (lot D-38);
//! - locked, or while the curtain moves (lot D-24e);
//! - while a capture is in progress (lot D-28): it reads the frames the compositor draws;
//! - with anything in front of the window: a menu, a notification, the on-screen display, the
//!   projection chooser… (`front_covers`), the cursor aside, which has its own plane;
//! - on the screen of another card (lot D-16): its frames are imported, never a client's buffer;
//! - with `SHERLOCKOS_DIRECT_SCANOUT=0`, the way back.

use std::time::Duration;

use smithay::{
    backend::renderer::element::Element,
    output::Output,
    utils::{Physical, Rectangle, Scale},
};

use crate::{State, render::SceneElement};

/// Why a frame is composed rather than offered for direct scan-out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    NoFullscreen,
    Veil,
    Locked,
    Capture,
    InFront,
    OtherCard,
    /// `SHERLOCKOS_DIRECT_SCANOUT=0`.
    TurnedOff,
}

impl Why {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoFullscreen => "no fullscreen window",
            Self::Veil => "the veil or the screens going off",
            Self::Locked => "locked",
            Self::Capture => "a capture in progress",
            Self::InFront => "something in front of the window",
            Self::OtherCard => "a screen of another card",
            Self::TurnedOff => "turned off (SHERLOCKOS_DIRECT_SCANOUT=0)",
        }
    }
}

/// What a screen's frames are, for the log: composed, offered and composed anyway (the buffer
/// could not be shown as is), or the window's buffer on the primary plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scanout {
    Composed(Why),
    Refused,
    Direct,
}

impl State {
    /// Why the fullscreen window of `output` may not go straight to its screen at `now`, from
    /// the state of the desktop; `None` when it may.
    pub fn scanout_blocked(&self, output: &Output, now: Duration) -> Option<Why> {
        if self.fullscreen_on(output).is_none() {
            return Some(Why::NoFullscreen);
        }
        if self.dim().0 > 0.0 || self.screen_off_progress(now).is_some() {
            return Some(Why::Veil);
        }
        if self.is_locked() || self.curtain_lowering(now).is_some() {
            return Some(Why::Locked);
        }
        if self.capture_sessions() > 0 {
            return Some(Why::Capture);
        }
        None
    }
}

/// Whether the front element of a screen's scene (`scene`, from front to back, the cursor
/// aside) is a window covering the whole `frame`, with nothing in front of it.
pub fn front_covers(scene: &[&SceneElement], frame: Rectangle<i32, Physical>) -> bool {
    match scene.first() {
        Some(SceneElement::Window(window)) => {
            let geometry = window.geometry(Scale::from(1.0));
            geometry.contains_rect(frame) && window.alpha() >= 1.0
        }
        _ => false,
    }
}
