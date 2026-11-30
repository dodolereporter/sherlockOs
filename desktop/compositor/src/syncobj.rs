//! Explicit synchronization, `linux-drm-syncobj-v1` (lot D-15): a client says, with each
//! buffer, the point of a DRM timeline its GPU signals once the buffer is drawn (acquire), and
//! the point the compositor signals once it no longer reads it (release). NVIDIA's driver and
//! Vulkan clients draw without implicit fences: without it, a frame could be shown half drawn.
//!
//! - Offered only by the real session, on the card that renders, when its driver can wait on a
//!   timeline with an eventfd (`supports_syncobj_eventfd`, as Mutter checks).
//! - A commit with an acquire point waits for it (a blocker of Smithay): the surface keeps its
//!   last state until the GPU is done, and the loop is never stalled.
//! - The release point is signalled by Smithay when the last reference to the buffer goes (the
//!   renderer's texture, or the screen's plane in direct scan-out).
//!
//! A client is a stranger: each point waited on holds an eventfd in the compositor. At most
//! `MAX_WAITING` per client, beyond which it is disconnected; those of a client gone are
//! removed at the next wait of anyone.

use std::{cell::Cell, collections::HashMap, rc::Rc};

use smithay::{
    backend::{drm::DrmDeviceFd, renderer::sync::Fence as _},
    delegate_drm_syncobj,
    reexports::{
        calloop::RegistrationToken,
        wayland_server::{
            Resource as _,
            backend::{ClientId, protocol::ProtocolError},
            protocol::wl_surface::WlSurface,
        },
    },
    wayland::{
        compositor::{self, CompositorHandler as _},
        drm_syncobj::{DrmSyncobjCachedState, DrmSyncobjHandler, DrmSyncobjState},
    },
};

use crate::State;

/// Acquire points a client may have waiting at once, all its surfaces together. A client
/// keeps two or three frames in flight per surface.
pub const MAX_WAITING: usize = 64;

/// The protocol's global, when offered, and the points waited on, by client.
#[derive(Default)]
pub(crate) struct Syncobj {
    state: Option<DrmSyncobjState>,
    waiting: HashMap<ClientId, Vec<RegistrationToken>>,
}

/// What to do with a client's new acquire point, with `waiting` already waited on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admit {
    Wait,
    /// Too many: the client is disconnected.
    Refuse,
}

pub fn admit(waiting: usize) -> Admit {
    match waiting < MAX_WAITING {
        true => Admit::Wait,
        false => Admit::Refuse,
    }
}

impl State {
    /// Offers `linux-drm-syncobj-v1`, its timelines imported into `device`, the card that
    /// renders. The caller checks `supports_syncobj_eventfd` first.
    pub fn enable_syncobj(&mut self, device: DrmDeviceFd) {
        self.syncobj.state = Some(DrmSyncobjState::new::<Self>(&self.display_handle, device));
        tracing::info!("explicit synchronization offered (linux-drm-syncobj-v1)");
    }

    /// Whether `linux-drm-syncobj-v1` is offered.
    pub fn syncobj_offered(&self) -> bool {
        self.syncobj.state.is_some()
    }

    /// The acquire points waited on now, all clients together.
    pub fn syncobj_waiting(&self) -> usize {
        self.syncobj.waiting.values().map(Vec::len).sum()
    }

    /// Makes each commit of `surface` that carries an acquire point wait for it.
    pub(crate) fn wait_for_acquire(&mut self, surface: &WlSurface) {
        compositor::add_pre_commit_hook::<Self, _>(surface, |state, _, surface| {
            if state.syncobj.state.is_none() {
                return;
            }
            let point = compositor::with_states(surface, |states| {
                let mut cached = states.cached_state.get::<DrmSyncobjCachedState>();
                cached.pending().acquire_point.clone()
            });
            if let Some(point) = point {
                state.block_until(surface, &point);
            }
        });
    }

    fn block_until(
        &mut self,
        surface: &WlSurface,
        point: &smithay::wayland::drm_syncobj::DrmSyncPoint,
    ) {
        // Already drawn: nothing to wait for.
        if point.is_signaled() {
            return;
        }
        let Some(client) = surface.client() else {
            return;
        };
        // The points of clients gone, which may never be signalled.
        let dh = self.display_handle.clone();
        let gone: Vec<ClientId> = self
            .syncobj
            .waiting
            .keys()
            .filter(|id| dh.backend_handle().get_client_data((*id).clone()).is_err())
            .cloned()
            .collect();
        for id in gone {
            for token in self.syncobj.waiting.remove(&id).unwrap_or_default() {
                self.loop_handle.remove(token);
            }
        }
        let id = client.id();
        let waiting = self.syncobj.waiting.get(&id).map_or(0, Vec::len);
        if admit(waiting) == Admit::Refuse {
            tracing::warn!(
                waiting,
                "a client waits on too many acquire points: disconnected"
            );
            client.kill(
                &dh,
                ProtocolError {
                    code: 0,
                    object_id: surface.id().protocol_id(),
                    object_interface: "wl_surface".into(),
                    message: format!("more than {MAX_WAITING} acquire points waited on"),
                },
            );
            return;
        }
        let (blocker, source) = match point.generate_blocker() {
            Ok(pair) => pair,
            Err(err) => {
                tracing::debug!("acquire point not waited on: {err}");
                return;
            }
        };
        let mine: Rc<Cell<Option<RegistrationToken>>> = Rc::default();
        let me = mine.clone();
        let waited = id.clone();
        let owner = client.clone();
        let inserted = self.loop_handle.insert_source(source, move |_, _, state| {
            if let (Some(token), Some(tokens)) = (me.get(), state.syncobj.waiting.get_mut(&waited))
            {
                tokens.retain(|t| *t != token);
                if tokens.is_empty() {
                    state.syncobj.waiting.remove(&waited);
                }
            }
            let dh = state.display_handle.clone();
            if dh.backend_handle().get_client_data(waited.clone()).is_ok() {
                if let Some(trace) = state.trace_mut() {
                    trace.deferred();
                }
                state
                    .client_compositor_state(&owner)
                    .blocker_cleared(state, &dh);
            }
            Ok(())
        });
        match inserted {
            Ok(token) => {
                mine.set(Some(token));
                self.syncobj.waiting.entry(id).or_default().push(token);
                compositor::add_blocker(surface, blocker);
            }
            Err(err) => tracing::warn!("acquire point not waited on: {}", err.error),
        }
    }
}

impl DrmSyncobjHandler for State {
    fn drm_syncobj_state(&mut self) -> Option<&mut DrmSyncobjState> {
        self.syncobj.state.as_mut()
    }
}

delegate_drm_syncobj!(State);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_waits_on_a_bounded_number_of_points() {
        assert_eq!(admit(0), Admit::Wait);
        assert_eq!(admit(MAX_WAITING - 1), Admit::Wait);
        assert_eq!(admit(MAX_WAITING), Admit::Refuse);
    }
}
