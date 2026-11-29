//! The compositor's own logind inhibitor (lot D-47): while a fullscreen window plays a video or
//! a game, or while a presentation runs (« Dupliquer » or « Étendre » with Super + P), the
//! compositor holds an `idle` inhibitor of logind, as `systemd-inhibit --what=idle` would, and
//! gives it back when that ends. What reads logind then waits: the automatic updates
//! (`sherlockos-update`, lot S-19), logind's own idle action (suspend after inactivity), and the
//! compositor's inactivity (`inhibit.rs` reads `BlockInhibited`).
//!
//! **A video or a game** is a fullscreen window, the front one of its screen, whose surfaces
//! say so: an idle inhibitor (`zwp_idle_inhibit_manager_v1`: mpv, Firefox), or the content
//! type `video` or `game` (`wp_content_type_v1`: mpv, SDL, Proton). A fullscreen terminal or
//! document does not keep the machine awake.
//!
//! Only `idle`, never `sleep`: a suspend asked for (the lid, the menu) must still happen.
//!
//! logind is called on a thread of its own (`keep-awake`): the inhibitor is a file descriptor
//! that thread holds, closed to give it back. The state is looked at every `EVERY`.

use std::{os::fd::OwnedFd, sync::mpsc, time::Duration};

use smithay::{
    delegate_content_type,
    reexports::{
        calloop::{
            LoopHandle,
            timer::{TimeoutAction, Timer},
        },
        wayland_protocols::wp::content_type::v1::server::wp_content_type_v1::Type,
        wayland_server::{DisplayHandle, protocol::wl_surface::WlSurface},
    },
    utils::IsAlive,
    wayland::seat::WaylandFocus as _,
    wayland::{
        compositor::{self, TraversalAction},
        content_type::{ContentTypeState, ContentTypeSurfaceCachedState},
    },
};

use crate::State;

/// How often the reason is looked at.
pub const EVERY: Duration = Duration::from_secs(2);

/// Why the compositor keeps the session awake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// A fullscreen window plays a video or a game.
    Fullscreen,
    /// A presentation runs, with Super + P.
    Presentation,
}

impl Reason {
    /// What logind is told, as `systemd-inhibit --list` shows it.
    pub fn why(self) -> &'static str {
        use sherlock_ui::screen_off::{KEEP_AWAKE_FULLSCREEN, KEEP_AWAKE_PRESENTATION};
        match self {
            Self::Fullscreen => KEEP_AWAKE_FULLSCREEN.get(),
            Self::Presentation => KEEP_AWAKE_PRESENTATION.get(),
        }
    }
}

/// The content type global, the reason held now, and the thread that holds the inhibitor.
pub(crate) struct KeepAwake {
    _content_type: ContentTypeState,
    held: Option<Reason>,
    worker: Option<mpsc::Sender<Option<Reason>>>,
}

impl KeepAwake {
    /// Offers `wp_content_type_v1`, by which a client says it shows a video or a game.
    pub(crate) fn new(dh: &DisplayHandle) -> Self {
        Self {
            _content_type: ContentTypeState::new::<State>(dh),
            held: None,
            worker: None,
        }
    }
}

impl State {
    /// Why the session must stay awake now, from what the compositor shows: a presentation
    /// first, then a fullscreen video or game.
    pub fn keep_awake_reason(&self) -> Option<Reason> {
        if self.presentation_screen().is_some() {
            return Some(Reason::Presentation);
        }
        let playing = self.space.outputs().any(|output| {
            self.fullscreen_on(output)
                .and_then(|window| window.wl_surface().map(|s| s.into_owned()))
                .is_some_and(|surface| self.plays(&surface))
        });
        playing.then_some(Reason::Fullscreen)
    }

    /// Whether a surface of the tree of `root` holds an idle inhibitor or says it shows a video
    /// or a game.
    fn plays(&self, root: &WlSurface) -> bool {
        let inhibitors = self.idle_inhibitor_surfaces();
        let found = std::cell::Cell::new(false);
        compositor::with_surface_tree_downward(
            root,
            (),
            |_, _, _| TraversalAction::DoChildren(()),
            |surface, states, _| {
                let kind = *states
                    .cached_state
                    .get::<ContentTypeSurfaceCachedState>()
                    .current()
                    .content_type();
                let inhibits = inhibitors.iter().any(|s| s.alive() && s == surface);
                if inhibits || matches!(kind, Type::Video | Type::Game) {
                    found.set(true);
                }
            },
            |_, _, _| !found.get(),
        );
        found.get()
    }

    /// Holds logind's `idle` inhibitor whenever `keep_awake_reason` says so, on the system bus
    /// (`system`, or the machine's). The real session only, and the tests.
    pub fn keep_awake_through_logind(
        &mut self,
        handle: &LoopHandle<'static, State>,
        system: Option<String>,
    ) -> Result<(), crate::Error> {
        let (sender, receiver) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("keep-awake".into())
            .spawn(move || hold(system, &receiver));
        if let Err(err) = spawned {
            tracing::warn!("logind inhibitor: no thread: {err}");
            return Ok(());
        }
        self.keep_awake.worker = Some(sender);
        handle
            .insert_source(Timer::from_duration(EVERY), |_, _, state| {
                state.update_keep_awake();
                TimeoutAction::ToDuration(EVERY)
            })
            .map_err(|err| err.error)?;
        Ok(())
    }

    /// The reason held now, as the thread was last told.
    pub fn keep_awake_held(&self) -> Option<Reason> {
        self.keep_awake.held
    }

    /// Tells the thread when the reason changes.
    pub fn update_keep_awake(&mut self) {
        let reason = self.keep_awake_reason();
        if reason == self.keep_awake.held {
            return;
        }
        match reason {
            Some(reason) => tracing::info!(why = reason.why(), "the session is kept awake"),
            None => tracing::info!("the session is no longer kept awake"),
        }
        self.keep_awake.held = reason;
        if let Some(worker) = &self.keep_awake.worker
            && worker.send(reason).is_err()
        {
            self.keep_awake.worker = None;
        }
    }
}

/// The thread: takes logind's inhibitor when told a reason, closes it when told none. The
/// connection is made at the first reason, and again after a failure.
fn hold(address: Option<String>, receiver: &mpsc::Receiver<Option<Reason>>) {
    let mut connection: Option<zbus::blocking::Connection> = None;
    let mut held: Option<OwnedFd> = None;
    while let Ok(reason) = receiver.recv() {
        // The one held goes first: logind lists each inhibitor once.
        held = None;
        let Some(reason) = reason else {
            continue;
        };
        if connection.is_none() {
            connection = match &address {
                Some(address) => zbus::blocking::connection::Builder::address(address.as_str())
                    .and_then(|b| b.build()),
                None => zbus::blocking::Connection::system(),
            }
            .inspect_err(|err| tracing::warn!("logind inhibitor: the system bus: {err}"))
            .ok();
        }
        let Some(bus) = &connection else {
            continue;
        };
        match inhibit(bus, reason) {
            Ok(fd) => held = Some(fd),
            Err(err) => {
                tracing::warn!("logind inhibitor: {err}");
                connection = None;
            }
        }
    }
    drop(held);
}

/// logind's `Inhibit("idle", who, why, "block")`: the inhibitor, held as long as its descriptor.
fn inhibit(bus: &zbus::blocking::Connection, reason: Reason) -> zbus::Result<OwnedFd> {
    let reply = bus.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "Inhibit",
        &(
            "idle",
            sherlock_ui::screen_off::KEEP_AWAKE_WHO.get(),
            reason.why(),
            "block",
        ),
    )?;
    let fd: zbus::zvariant::OwnedFd = reply.body().deserialize()?;
    Ok(fd.into())
}

delegate_content_type!(State);
