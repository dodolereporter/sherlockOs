//! `sherlock_shell_v1`: the windows and the state of the screens, for the shell.

use shell_protocol::server::{
    sherlock_shell_manager_v1::{self, SherlockShellManagerV1},
    sherlock_shell_toplevel_v1::{self, SherlockShellToplevelV1},
};
use smithay::{
    reexports::wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
    },
    utils::{Logical, Rectangle},
};

pub(super) use sherlock_shell_manager_v1::OutputState;
pub(super) use sherlock_shell_toplevel_v1::State as ToplevelState;

use crate::State;

/// Version of the global. Version 2 adds the `snapped` state of a screen, version 3 the global
/// menu, version 4 `show_windows` for App Expose, version 5 the `attention` state of a window
/// (lot Q-52), version 6 `kill` (lot D-21i), version 7 the keyboard layouts (lot I-02d), version
/// 8 the menu bar of GTK applications (lot D-36e), version 9 the previews of the windows above a
/// dock icon (lot D-50), version 10 the `previews_shown` event (lot D-72).
const VERSION: u32 = 10;

/// First version with the `previews_shown` event.
const PREVIEWS_SINCE: u32 = 10;

/// First version with the menu bar of GTK applications.
const GTK_MENU_SINCE: u32 = 8;

/// First version with the keyboard layouts.
const KEYBOARD_SINCE: u32 = 7;

/// First version with the global menu.
const APP_MENU_SINCE: u32 = 3;

/// First version with the `attention` state of a window.
const ATTENTION_SINCE: u32 = 5;

pub(super) fn create_global(dh: &DisplayHandle) {
    dh.create_global::<State, SherlockShellManagerV1, ()>(VERSION, ());
}

/// What a client knows of a window.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Snapshot {
    pub title: String,
    pub app_id: String,
    /// Where its menu is exported, both empty without one.
    pub menu: super::appmenu::MenuAddress,
    /// Where its GTK menu bar is exported, all empty without one.
    pub gtk_menu: super::gtk_shell::GtkMenu,
    /// Values of `ToplevelState`.
    pub states: Vec<u32>,
    pub output: String,
    /// Id of its workspace.
    pub workspace: String,
    /// Relative to the screen `output`.
    pub geometry: Rectangle<i32, Logical>,
}

/// Every window, by id.
pub(super) type Windows = Vec<(u32, Snapshot)>;
/// Every screen by name, with the values of `OutputState`.
pub(super) type Outputs = Vec<(String, Vec<u32>)>;

/// A bound manager and what its client was told.
pub(super) struct Manager {
    resource: SherlockShellManagerV1,
    toplevels: Vec<Toplevel>,
    outputs: Outputs,
    /// The keyboard layouts it was told last.
    keyboard: Option<crate::keyboard::Layouts>,
    /// Whether it was told the previews are shown.
    previews: bool,
    /// The first `done` was sent.
    told: bool,
}

struct Toplevel {
    id: u32,
    resource: SherlockShellToplevelV1,
    sent: Snapshot,
}

impl Manager {
    pub(super) fn alive(&self) -> bool {
        self.resource.is_alive()
    }

    /// Its client shows the menu bars of GTK applications.
    pub(super) fn shows_gtk_menus(&self) -> bool {
        self.alive() && self.resource.version() >= GTK_MENU_SINCE
    }

    /// Sends what changed between what the client knows and `windows` and `outputs`, then
    /// `done` if anything did.
    pub(super) fn update(
        &mut self,
        dh: &DisplayHandle,
        windows: &[(u32, Snapshot)],
        outputs: &[(String, Vec<u32>)],
        keyboard: &crate::keyboard::Layouts,
        previews: bool,
    ) {
        // A manager bound at version 1 does not know the `snapped` state of a screen.
        let outputs: Outputs = match self.resource.version() {
            1 => outputs
                .iter()
                .map(|(name, state)| {
                    let state = state.iter().copied();
                    let known = state.filter(|s| *s != OutputState::Snapped as u32);
                    (name.clone(), known.collect())
                })
                .collect(),
            _ => outputs.to_vec(),
        };
        let mut changed = false;
        self.toplevels.retain(|t| {
            let open = windows.iter().any(|w| w.0 == t.id);
            if !open {
                t.resource.closed();
                changed = true;
            }
            open
        });
        for (id, snapshot) in windows {
            if let Some(known) = self.toplevels.iter_mut().find(|t| t.id == *id) {
                if known.sent != *snapshot {
                    send(&known.resource, Some(&known.sent), snapshot);
                    known.sent = snapshot.clone();
                    changed = true;
                }
                continue;
            }
            let Some(client) = self.resource.client() else {
                return;
            };
            let Ok(resource) = client.create_resource::<SherlockShellToplevelV1, u32, State>(
                dh,
                self.resource.version(),
                *id,
            ) else {
                return;
            };
            self.resource.toplevel(&resource);
            resource.id(*id);
            send(&resource, None, snapshot);
            self.toplevels.push(Toplevel {
                id: *id,
                resource,
                sent: snapshot.clone(),
            });
            changed = true;
        }
        for (name, _) in &self.outputs {
            if !outputs.iter().any(|o| &o.0 == name) {
                self.resource.output_removed(name.clone());
                changed = true;
            }
        }
        for output in &outputs {
            if !self.outputs.contains(output) {
                self.resource.output(output.0.clone(), bytes(&output.1));
                changed = true;
            }
        }
        self.outputs = outputs;
        if self.resource.version() >= KEYBOARD_SINCE && self.keyboard.as_ref() != Some(keyboard) {
            self.resource.keyboard_layouts(
                keyboard.layouts.clone(),
                keyboard.variants.clone(),
                keyboard.active,
            );
            self.keyboard = Some(keyboard.clone());
            changed = true;
        }
        if self.resource.version() >= PREVIEWS_SINCE && self.previews != previews {
            self.resource.previews_shown(u32::from(previews));
            self.previews = previews;
            changed = true;
        }
        // Always a first `done`, even with no window and no screen.
        if changed || !self.told {
            self.resource.done();
            self.told = true;
        }
    }
}

/// Sends the properties of `new` that differ from `old`, or all of them.
fn send(resource: &SherlockShellToplevelV1, old: Option<&Snapshot>, new: &Snapshot) {
    if old.is_none_or(|o| o.title != new.title) {
        resource.title(new.title.clone());
    }
    if old.is_none_or(|o| o.app_id != new.app_id) {
        resource.app_id(new.app_id.clone());
    }
    if resource.version() >= APP_MENU_SINCE && old.is_none_or(|o| o.menu != new.menu) {
        resource.app_menu(new.menu.service.clone(), new.menu.path.clone());
    }
    if resource.version() >= GTK_MENU_SINCE && old.is_none_or(|o| o.gtk_menu != new.gtk_menu) {
        let menu = new.gtk_menu.clone();
        resource.gtk_menu(menu.service, menu.menubar, menu.application, menu.window);
    }
    // A client of an older version never hears of a state it does not know.
    let known = |states: &[u32]| -> Vec<u32> {
        let attention = ToplevelState::Attention as u32;
        let all = resource.version() >= ATTENTION_SINCE;
        states
            .iter()
            .copied()
            .filter(|s| all || *s != attention)
            .collect()
    };
    if old.is_none_or(|o| known(&o.states) != known(&new.states)) {
        resource.state(bytes(&known(&new.states)));
    }
    if old.is_none_or(|o| o.output != new.output) {
        resource.output(new.output.clone());
    }
    if old.is_none_or(|o| o.workspace != new.workspace) {
        resource.workspace(new.workspace.clone());
    }
    if old.is_none_or(|o| o.geometry != new.geometry) {
        let g = new.geometry;
        resource.geometry(g.loc.x, g.loc.y, g.size.w, g.size.h);
    }
}

/// An array of 32-bit values, in the machine's byte order.
pub(super) fn bytes(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_ne_bytes()).collect()
}

impl GlobalDispatch<SherlockShellManagerV1, ()> for State {
    fn bind(
        state: &mut Self,
        dh: &DisplayHandle,
        _client: &Client,
        resource: New<SherlockShellManagerV1>,
        _: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let mut manager = Manager {
            resource: data_init.init(resource, ()),
            toplevels: Vec::new(),
            outputs: Vec::new(),
            keyboard: None,
            previews: false,
            told: false,
        };
        // Right away, so that a roundtrip after the bind brings the whole state.
        let (windows, outputs) = state.snapshot();
        let keyboard = state.keyboard_layouts();
        manager.update(dh, &windows, &outputs, &keyboard, state.previews_shown());
        state.shell.managers.push(manager);
    }

    fn can_view(client: Client, _: &()) -> bool {
        super::is_shell_client(&client)
    }
}

impl Dispatch<SherlockShellManagerV1, ()> for State {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &SherlockShellManagerV1,
        request: sherlock_shell_manager_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use sherlock_shell_manager_v1::Request;
        match request {
            Request::Destroy => state.shell.managers.retain(|m| &m.resource != resource),
            Request::RegisterAppMenu {
                window,
                pid,
                service,
                path,
            } => state.register_app_menu(super::appmenu::Registration {
                window,
                pid,
                address: super::appmenu::MenuAddress { service, path },
            }),
            Request::UnregisterAppMenu { service, path } => {
                state.unregister_app_menu(&service, &path);
            }
            Request::ShowWindows { windows } => {
                let (ids, _) = windows.as_chunks::<4>();
                let ids: Vec<u32> = ids.iter().map(|c| u32::from_ne_bytes(*c)).collect();
                tracing::debug!(?ids, "app expose asked by the shell");
                state.show_windows(ids);
            }
            Request::ShowPreviews {
                windows,
                output,
                x,
                y,
                width,
                height,
                keyboard,
            } => {
                let (ids, _) = windows.as_chunks::<4>();
                let ids: Vec<u32> = ids.iter().map(|c| u32::from_ne_bytes(*c)).collect();
                let icon = Rectangle::new((x, y).into(), (width.max(0), height.max(0)).into());
                tracing::debug!(?ids, output, ?icon, "previews asked by the shell");
                state.show_previews(ids, &output, icon, keyboard != 0);
            }
            Request::HidePreviews => state.hide_previews(),
            Request::SetKeyboardLayout { index } => {
                tracing::debug!(index, "keyboard layout asked by the shell");
                state.set_keyboard_layout(index);
            }
            _ => {}
        }
    }
}

impl Dispatch<SherlockShellToplevelV1, u32> for State {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &SherlockShellToplevelV1,
        request: sherlock_shell_toplevel_v1::Request,
        id: &u32,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use sherlock_shell_toplevel_v1::{Error, Request};
        if let Request::SetRectangle {
            output,
            x,
            y,
            width,
            height,
        } = request
        {
            if width < 0
                || height < 0
                || x.checked_add(width).is_none()
                || y.checked_add(height).is_none()
            {
                resource.post_error(
                    Error::InvalidRectangle,
                    "negative width or height, or a rectangle past the 32-bit range",
                );
                return;
            }
            state.shell.icons.retain(|i| i.0 != *id);
            if width > 0 && height > 0 && state.window_by_id(*id).is_some() {
                let rect = Rectangle::new((x, y).into(), (width, height).into());
                state.shell.icons.push((*id, output, rect));
            }
            return;
        }
        let Some(window) = state.window_by_id(*id) else {
            return;
        };
        match request {
            Request::Activate => state.activate(&window),
            Request::Minimize => state.minimize(&window),
            Request::Close => State::close(&window),
            Request::Kill => state.force_quit(&window),
            Request::MoveToWorkspace { workspace } => state.move_to_workspace(&window, &workspace),
            _ => {}
        }
        tracing::debug!(id, "window request from the shell");
    }
}
