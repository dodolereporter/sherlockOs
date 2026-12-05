//! The window on Wayland: an `xdg_toplevel` made by `iced_exwlshell`, as Sherlock's
//! application's; it draws its own title bar. And the streams the window listens to: the panes'
//! notes, the theme of the appearance file.

use std::path::{Path, PathBuf};

use iced::futures::channel::mpsc::{self, UnboundedReceiver};
use iced::futures::{SinkExt, Stream, StreamExt};
use iced_exwlshell::actions::IcedXdgWindowSettings;
use iced_exwlshell::reexport::PixelSize;
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use sherlock_ui::color::Theme;
use sherlock_ui::terminal as look;
use sherlock_ui::theme;

use crate::app::{App, Message};
use crate::pane::Launch;

/// Desktop identifier of the application, as in `inquiry.desktop`.
pub const APP_ID: &str = "inquiry";

fn window() -> IcedXdgWindowSettings {
    let (width, height) = look::WINDOW;
    IcedXdgWindowSettings {
        // Surface-local (logical) pixels: the runtime scales them to the output.
        size: PixelSize::try_px(width as u32, height as u32),
        client_side_decorations: true,
        app_id: Some(APP_ID.to_owned()),
        ..IcedXdgWindowSettings::default()
    }
}

/// Runs the window until its last tab closes.
pub fn run(launch: Launch) -> Result<(), iced_exwlshell::Error> {
    let boot = move || {
        let client = sherlock_app::conversations::client();
        let mut app = App::new(launch.clone(), client);
        app.load_history();
        let open = app.open_window(window());
        (app, open)
    };
    iced_exwlshell::daemon(boot, namespace, App::update, App::view_window)
        .title(|app: &App, _| Some(app.title()))
        .theme(|_: &App, _| Some(theme::window_theme()))
        .style(|_: &App, _| iced::theme::Style {
            background_color: sherlock_ui::color::TRANSPARENT.into(),
            text_color: sherlock_ui::color::palette().text_primary.into(),
        })
        .subscription(App::subscription)
        .settings(crate::settings())
        .wl_settings(ExWlSettings {
            // No layer surface: the window is the program's only surface.
            layer_settings: LayerShellSettings {
                start_mode: StartMode::Background,
                ..LayerShellSettings::default()
            },
            gestures: true,
            ..ExWlSettings::default()
        })
        .run()
}

fn namespace() -> String {
    APP_ID.to_owned()
}

/// The panes' notes: the channel is handed to the window first (`Message::Ready`), then what
/// comes through it.
pub fn notes() -> impl Stream<Item = Message> {
    iced::stream::channel(64, async |mut output| {
        let (sender, mut receiver) = mpsc::unbounded();
        if output.send(Message::Ready(sender)).await.is_err() {
            return;
        }
        while let Some((id, note)) = receiver.next().await {
            if output.send(Message::Note(id, note)).await.is_err() {
                break;
            }
        }
    })
}

/// The themes of the appearance file at `path`, live (`appearance_config::follow_themes`).
pub fn appearance(path: &Path) -> UnboundedReceiver<Theme> {
    let (sender, receiver) = mpsc::unbounded();
    let follow = appearance_config::follow_themes(PathBuf::from(path), move |theme| {
        sender.unbounded_send(theme).is_ok()
    });
    if let Err(error) = follow {
        tracing::warn!(%error, "the terminal will not follow the appearance file");
    }
    receiver
}
