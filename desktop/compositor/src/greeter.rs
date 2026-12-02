//! The compositor of the login screen (`--greeter`, lot D-24, ADR 0026). greetd starts
//! `compositor --greeter -- sherlockos-greeter` as its `greeter` user; the compositor shows that
//! one program and nothing of the desktop:
//!
//! - its windows cover their whole screen (fullscreen), and its anchored surfaces show as
//!   usual;
//! - no shortcut of the desktop: neither Mission Control, the launcher, the applications view,
//!   the workspaces, the snapping keys, the screenshots, nor the touchpad gestures. Every key
//!   goes to the greeter, except the console switch, Ctrl + Alt + Backspace and the volume and
//!   brightness keys;
//! - no shell socket (there is no bar nor dock), and nothing locks: no lock program, no lock on
//!   inactivity, on logind's demand nor on the lid;
//! - the screens still go off after the inactivity, after the veil (lot D-38), and the input
//!   still has its watchdog;
//! - the compositor stops with the greeter (`Options::stops_with_command`): greetd starts the
//!   chosen session once its greeter has left, and starts the greeter again if it failed;
//! - the background is the curtain, the picture of the lock, from the first frame; once the
//!   greeter has left, the picture stays, then the compositor stops without clearing the screens
//!   nor restoring the console (`handoff`, lot D-54): the session's compositor starts from that
//!   same picture, with the same mode (`curtain.rs`, lot D-24e).

use std::time::Duration;

use smithay::{
    desktop::Window,
    reexports::calloop::timer::{TimeoutAction, Timer},
};

use crate::State;

/// How long the picture stays alone, without the card, before the compositor stops: a few
/// frames, so that the last one on the screen is the picture.
const HANDOFF_HOLD: Duration = Duration::from_millis(120);

impl State {
    /// Makes this compositor the login screen's. Call it before `listen`, so that the shell
    /// socket is never opened.
    pub fn enter_greeter_mode(&mut self) {
        self.greeter = true;
        self.stop_shell_socket();
        // The greeter is the one client, trusted: it may anchor surfaces (lot D-46).
        self.share_layer_shell();
        // Nothing to lock: the inactivity only turns the screens off, and its veil comes before
        // that alone.
        self.set_idle_lock(None);
        // Its first seconds go to the journal (lot D-24i).
        self.trace = Some(crate::trace::Trace::default());
        tracing::info!("login screen: one program, fullscreen, no shortcut of the desktop");
    }

    /// Makes this compositor the install key's (`--kiosk`, ADR 0055): its installer shown as the
    /// login screen is, alone and fullscreen, the picture of the lock behind; the compositor
    /// stops with it, and the key's unit starts it again if it failed. Call it before `listen`.
    pub fn enter_kiosk_mode(&mut self) {
        self.enter_greeter_mode();
        tracing::info!("install key: its installer alone, as the login screen");
    }

    /// The greeter has left: the picture stays alone for a moment, then the compositor stops and
    /// leaves the screens lit for the session that follows.
    pub fn greeter_left(&mut self) {
        tracing::info!("the greeter has left: keeping the picture, then stopping");
        self.handoff = true;
        self.close_curtain();
        let stop = self.loop_signal.clone();
        let timer = Timer::from_duration(HANDOFF_HOLD);
        let inserted = self.loop_handle.insert_source(timer, move |_, _, _| {
            stop.stop();
            TimeoutAction::Drop
        });
        if inserted.is_err() {
            self.loop_signal.stop();
        }
    }

    /// A session follows this compositor (the greeter has left): its screens stay lit on exit.
    pub fn is_handing_off(&self) -> bool {
        self.handoff
    }

    /// This compositor shows the login screen.
    pub fn is_greeter(&self) -> bool {
        self.greeter
    }

    /// A new window of the login screen covers its screen from its first configure on: called
    /// before that configure.
    pub(crate) fn greeter_window(&mut self, window: &Window) {
        if self.greeter {
            self.rearrange(window, |arrangement, _| arrangement.fullscreen = true);
        }
    }
}
