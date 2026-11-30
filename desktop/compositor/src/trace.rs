//! The first seconds of the login screen, in the journal (lot D-24i). On the reference laptop
//! the login screen showed for an instant, then nothing until the mouse moved; QEMU does not
//! show it. To read it from the machine, the compositor of the login screen says, for its first
//! `TRACE_FOR`, every `TRACE_EVERY`: each screen's frames (queued, shown at their vertical
//! blank, without damage, failed), the commits of its clients, those applied only once their
//! GPU work was done (explicit synchronization), the frame callbacks sent, and the input; and
//! the first key, the first movement of the pointer and the first click. Never which key.
//!
//! See "Login screen" in `docs/compositor.md`.

use std::time::Duration;

use smithay::{
    desktop::layer_map_for_output,
    output::Output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::{
        compositor::{SurfaceAttributes, TraversalAction, with_surface_tree_downward},
        seat::WaylandFocus,
    },
};

use crate::State;

/// How long the first seconds of the login screen are followed.
pub const TRACE_FOR: Duration = Duration::from_secs(20);
/// How often they are summed up.
pub const TRACE_EVERY: Duration = Duration::from_secs(1);

/// What happened since the last summary.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Commits of the clients' surfaces, applied.
    pub commits: u32,
    /// Commits applied once the GPU had drawn their buffer (`linux-drm-syncobj-v1`), after the
    /// request was read.
    pub deferred: u32,
    /// Frame callbacks sent.
    pub callbacks: u32,
    pub keys: u32,
    pub motions: u32,
    pub buttons: u32,
}

/// An input event, for the trace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Key,
    Motion,
    Button,
}

impl Input {
    fn first(self) -> &'static str {
        match self {
            Input::Key => "first key",
            Input::Motion => "first movement of the pointer",
            Input::Button => "first click",
        }
    }
}

/// The trace of the first seconds.
#[derive(Debug, Default)]
pub struct Trace {
    counts: Counts,
    seen: [bool; 3],
}

impl Trace {
    pub fn commit(&mut self) {
        self.counts.commits += 1;
    }

    pub fn deferred(&mut self) {
        self.counts.deferred += 1;
    }

    pub fn callbacks(&mut self, sent: u32) {
        self.counts.callbacks += sent;
    }

    /// Counts `input`; the first of its kind is to be said, by what this returns.
    pub fn input(&mut self, input: Input) -> Option<&'static str> {
        let (count, seen) = match input {
            Input::Key => (&mut self.counts.keys, &mut self.seen[0]),
            Input::Motion => (&mut self.counts.motions, &mut self.seen[1]),
            Input::Button => (&mut self.counts.buttons, &mut self.seen[2]),
        };
        *count += 1;
        (!std::mem::replace(seen, true)).then(|| input.first())
    }

    /// What happened since the last call.
    pub fn take(&mut self) -> Counts {
        std::mem::take(&mut self.counts)
    }
}

impl State {
    /// The trace of the first seconds of the login screen, while it runs.
    pub(crate) fn trace_mut(&mut self) -> Option<&mut Trace> {
        self.trace.as_mut()
    }

    /// Counts `input`, and says the first of its kind, `at` from the start.
    pub(crate) fn trace_input(&mut self, input: Input) {
        let at = self.now();
        if let Some(first) = self.trace.as_mut().and_then(|t| t.input(input)) {
            tracing::info!(at_ms = at.as_millis() as u64, "{first}");
        }
    }

    /// Counts the frame callbacks about to be sent to what `output` shows (`send_frames`):
    /// its windows and anchored surfaces.
    pub(crate) fn trace_frames(&mut self, output: &Output) {
        if self.trace.is_none() {
            return;
        }
        let mut due = 0;
        for window in self.space.elements() {
            if self.window_output(window).as_ref() == Some(output)
                && let Some(surface) = window.wl_surface()
            {
                due += pending_callbacks(&surface);
            }
        }
        for layer in layer_map_for_output(output).layers() {
            due += pending_callbacks(layer.wl_surface());
        }
        if let Some(trace) = self.trace.as_mut() {
            trace.callbacks(due);
        }
    }

    /// What happened since the last summary, while the trace runs; it ends after `TRACE_FOR`.
    pub(crate) fn take_trace(&mut self) -> Option<Counts> {
        let counts = self.trace.as_mut()?.take();
        if self.now() >= TRACE_FOR {
            self.trace = None;
        }
        Some(counts)
    }
}

/// The frame callbacks `surface` and its subsurfaces wait for.
fn pending_callbacks(surface: &WlSurface) -> u32 {
    let mut count = 0;
    with_surface_tree_downward(
        surface,
        (),
        |_, _, _| TraversalAction::DoChildren(()),
        |_, states, _| {
            let callbacks = states
                .cached_state
                .get::<SurfaceAttributes>()
                .current()
                .frame_callbacks
                .len();
            count += u32::try_from(callbacks).unwrap_or(u32::MAX);
        },
        |_, _, _| true,
    );
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_of_each_input_is_said_once_and_all_are_counted() {
        let mut trace = Trace::default();
        assert_eq!(
            trace.input(Input::Motion),
            Some("first movement of the pointer")
        );
        assert_eq!(trace.input(Input::Motion), None);
        assert_eq!(trace.input(Input::Key), Some("first key"));
        assert_eq!(trace.input(Input::Button), Some("first click"));
        assert_eq!(trace.input(Input::Key), None);
        trace.commit();
        trace.deferred();
        trace.callbacks(3);
        let counts = trace.take();
        assert_eq!(
            counts,
            Counts {
                commits: 1,
                deferred: 1,
                callbacks: 3,
                keys: 2,
                motions: 2,
                buttons: 1,
            }
        );
        // Taken: the next summary starts from zero, the first ones stay said.
        assert_eq!(trace.take(), Counts::default());
        assert_eq!(trace.input(Input::Key), None);
    }
}
