//! GTK's `gtk_shell1` (lot D-36e): how a GTK 3 or 4 application says where it exports the menu
//! bar of a window, with `org.gtk.Menus` and `org.gtk.Actions` on the session bus. The
//! compositor keeps those addresses with the surface and gives them to the bar in the
//! `gtk_menu` event of `sherlock_shell_v1`; the bar reads the menus itself.
//!
//! Version 1 only: the later versions add requests (`titlebar_gesture` for a double click on a
//! header bar, `request_focus`) that GTK would use instead of doing the work itself, and that
//! the compositor does not carry out. `set_modal`, `unset_modal` and `present` do nothing.
//!
//! The `global_menu_bar` capability, which makes GTK hide the menu bar of its windows, is only
//! announced while a bar that shows GTK menus is bound (`sherlock_shell_manager_v1` version
//! 8): without one, the application keeps its menu bar in its windows.

use std::sync::Mutex;

use shell_protocol::gtk_shell::server::{
    gtk_shell1::{self, GtkShell1},
    gtk_surface1::{self, GtkSurface1},
};
use smithay::{
    desktop::Window,
    reexports::wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
        protocol::wl_surface::WlSurface,
    },
    wayland::{compositor::with_states, seat::WaylandFocus},
};

use crate::State;

/// Version of `gtk_shell1` offered.
const VERSION: u32 = 1;

/// The `global_menu_bar` capability, as GTK tests it: a mask of its value.
const GLOBAL_MENU_BAR: u32 = gtk_shell1::Capability::GlobalMenuBar as u32;

/// Longest bus name or object path kept: D-Bus allows 255 for a name, paths have no bound.
const MAX_ADDRESS: usize = 255;

pub(super) fn create_global(dh: &DisplayHandle) {
    dh.create_global::<State, GtkShell1, ()>(VERSION, ());
}

/// Where a GTK application exports the menu bar of a window. All empty for none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct GtkMenu {
    /// Unique bus name of the application.
    pub service: String,
    /// Object path of the menu bar (`org.gtk.Menus`).
    pub menubar: String,
    /// Object paths of the actions (`org.gtk.Actions`), prefixes `app.` and `win.`.
    pub application: String,
    pub window: String,
}

/// The address set on a surface with `set_dbus_properties`.
#[derive(Default)]
struct SurfaceMenu(Mutex<GtkMenu>);

fn set_menu(surface: &WlSurface, menu: GtkMenu) {
    with_states(surface, |states| {
        let data = states
            .data_map
            .get_or_insert_threadsafe(SurfaceMenu::default);
        *data
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = menu;
    });
}

/// An address as the client gave it: empty when absent or too long to be one.
fn address(value: Option<String>) -> String {
    value.filter(|v| v.len() <= MAX_ADDRESS).unwrap_or_default()
}

impl State {
    /// The GTK menu bar of `window`, empty without one.
    pub(super) fn gtk_menu(window: &Window) -> GtkMenu {
        if window.x11_surface().is_some() {
            return GtkMenu::default();
        }
        let Some(surface) = window.wl_surface() else {
            return GtkMenu::default();
        };
        with_states(&surface, |states| {
            let data = states.data_map.get::<SurfaceMenu>();
            let menu = data.map(|d| d.0.lock().map(|m| m.clone()));
            menu.and_then(Result::ok).unwrap_or_default()
        })
    }
}

impl GlobalDispatch<GtkShell1, ()> for State {
    fn bind(
        state: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<GtkShell1>,
        _: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let shell = data_init.init(resource, ());
        let shown = state.shell.shows_gtk_menus();
        tracing::debug!(shown, "gtk_shell1 bound");
        shell.capabilities(if shown { GLOBAL_MENU_BAR } else { 0 });
    }
}

impl Dispatch<GtkShell1, ()> for State {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &GtkShell1,
        request: gtk_shell1::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let gtk_shell1::Request::GetGtkSurface {
            gtk_surface,
            surface,
        } = request
        {
            data_init.init(gtk_surface, surface);
        }
    }
}

impl Dispatch<GtkSurface1, WlSurface> for State {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &GtkSurface1,
        request: gtk_surface1::Request,
        surface: &WlSurface,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if !surface.is_alive() {
            return;
        }
        if let gtk_surface1::Request::SetDbusProperties {
            menubar_path,
            window_object_path,
            application_object_path,
            unique_bus_name,
            ..
        } = request
        {
            let mut menu = GtkMenu {
                service: address(unique_bus_name),
                menubar: address(menubar_path),
                application: address(application_object_path),
                window: address(window_object_path),
            };
            if menu.service.is_empty() || menu.menubar.is_empty() {
                menu = GtkMenu::default();
            }
            tracing::debug!(?menu, "GTK menu bar of a surface");
            set_menu(surface, menu);
        }
    }
}
