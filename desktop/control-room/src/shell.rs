//! Control Room on Wayland (lot CR-01, ADR 0029 as Evidence in E-02a): an `xdg_toplevel` window
//! made by `iced_exwlshell`, the runtime that gives its lists real `xdg_popup`s and its glass the
//! blur behind it. Under X11, or on a compositor too old, `main` keeps iced's own runtime on
//! winit.
//!
//! One Wayland connection for the program: Control Room opens it and gives it to the runtime;
//! the text clipboard is served on it (`clipboard`), not by smithay-clipboard, which would read
//! the same socket with a second state of the protocol (lot Q-63).

use iced::{Settings, Task};
use iced_exwlshell::actions::IcedXdgWindowSettings;
use iced_exwlshell::reexport::PixelSize;
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use sherlock_ui::control_room as cr;
use sherlock_ui::{theme, typography};

use crate::app::{App, Config};

/// Desktop identifier of the application, as in `control-room.desktop`.
pub const APP_ID: &str = "control-room";

/// Oldest `xdg_wm_base` that `iced_exwlshell` binds: below, it cannot start.
const XDG_WM_BASE: u32 = 2;

/// Whether Control Room can run on `iced_exwlshell` here: a Wayland compositor answers, with
/// an `xdg_wm_base` recent enough. Otherwise iced's own runtime on winit runs it.
pub fn on_wayland() -> bool {
    if std::env::var_os("WAYLAND_DISPLAY").is_none_or(|d| d.is_empty()) {
        return false;
    }
    let Ok(connection) = wayland_client::Connection::connect_to_env() else {
        return false;
    };
    let Ok((globals, _queue)) =
        wayland_client::globals::registry_queue_init::<Globals>(&connection)
    else {
        return false;
    };
    let recent = globals.contents().with_list(|list| {
        list.iter()
            .any(|g| g.interface == "xdg_wm_base" && g.version >= XDG_WM_BASE)
    });
    if !recent {
        tracing::info!("xdg_wm_base too old for iced_exwlshell: Control Room runs on winit");
    }
    recent
}

/// The state of the probe's queue: it only reads the list of globals.
struct Globals;

impl
    wayland_client::Dispatch<
        wayland_client::protocol::wl_registry::WlRegistry,
        wayland_client::globals::GlobalListContents,
    > for Globals
{
    fn event(
        _: &mut Self,
        _: &wayland_client::protocol::wl_registry::WlRegistry,
        _: wayland_client::protocol::wl_registry::Event,
        _: &wayland_client::globals::GlobalListContents,
        _: &wayland_client::Connection,
        _: &wayland_client::QueueHandle<Self>,
    ) {
    }
}

/// The window: its first size and its app id. It draws its own title bar. (The runtime offers
/// no smallest size: the pages already fold their columns, lot D-26.)
fn window() -> IcedXdgWindowSettings {
    let (width, height) = cr::WINDOW;
    IcedXdgWindowSettings {
        // Surface-local (logical) pixels: the runtime scales them to the output.
        size: PixelSize::try_px(width as u32, height as u32),
        client_side_decorations: true,
        app_id: Some(APP_ID.to_owned()),
        ..IcedXdgWindowSettings::default()
    }
}

/// Runs Control Room on Wayland until its window closes.
pub fn run(config: Config) -> Result<(), iced_exwlshell::Error> {
    let connection = wayland_client::Connection::connect_to_env().ok();
    if let Some(connection) = &connection {
        crate::clipboard::share(connection.clone());
        iced_exwlshell::set_text_clipboard(crate::clipboard::session);
    }
    let boot = move || {
        let (mut app, task) = App::new(config.clone());
        let open = app.open_window(window());
        (app, Task::batch([open, task]))
    };
    iced_exwlshell::daemon(boot, namespace, App::update, App::view_window)
        .title(|app: &App, _| Some(app.title()))
        .theme(|_: &App, _| Some(theme::window_theme()))
        // Every surface starts transparent (as Evidence's, lot Q-57): the window paints its
        // body, a list's popup keeps the room of its shadow clear.
        .style(|_: &App, _| iced::theme::Style {
            background_color: sherlock_ui::color::TRANSPARENT.into(),
            text_color: sherlock_ui::color::palette().text_primary.into(),
        })
        .subscription(App::subscription)
        .settings(Settings {
            fonts: typography::FONTS.map(std::borrow::Cow::Borrowed).to_vec(),
            default_font: typography::UI,
            ..Settings::default()
        })
        .wl_settings(ExWlSettings {
            // No layer surface: the window is the program's only surface.
            layer_settings: LayerShellSettings {
                start_mode: StartMode::Background,
                ..LayerShellSettings::default()
            },
            with_connection: connection.map(Into::into),
            // The touchpad's lift and hold, for the scroll areas (lot Q-84).
            gestures: true,
            ..ExWlSettings::default()
        })
        .run()
}

fn namespace() -> String {
    APP_ID.to_owned()
}
