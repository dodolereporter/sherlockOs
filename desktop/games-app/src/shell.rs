//! The interface on Wayland: one `xdg_toplevel` window made by `iced_exwlshell`, maximized. In
//! the game mode's session nothing else is on the screen, so it covers it; the compositor shows
//! it full screen there (lot J-23).

use iced::Task;
use iced_exwlshell::actions::IcedXdgWindowSettings;
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use sherlock_ui::theme;

use crate::app::App;

/// The window's app id, which the compositor knows the Games interface by.
pub const APP_ID: &str = "sherlockos-games";

fn window() -> IcedXdgWindowSettings {
    IcedXdgWindowSettings {
        client_side_decorations: true,
        app_id: Some(APP_ID.to_owned()),
        ..IcedXdgWindowSettings::default()
    }
}

/// Runs the interface until its window closes.
pub fn run(session: bool) -> Result<(), iced_exwlshell::Error> {
    let boot = move || {
        let (mut app, task) = App::new(session);
        let open = app.open_window(window());
        (app, Task::batch([open, task]))
    };
    iced_exwlshell::daemon(boot, namespace, App::update, App::view_window)
        .title(|_: &App, _| Some(sherlock_ui::games::text::TITLE.get().to_owned()))
        .theme(|_: &App, _| Some(theme::window_theme()))
        // Transparent: the Quick Access menu's surface lets the game show through; the main
        // window draws its own background.
        .style(|_: &App, _| iced::theme::Style {
            background_color: sherlock_ui::color::TRANSPARENT.into(),
            text_color: sherlock_ui::color::palette().text_primary.into(),
        })
        .subscription(App::subscription)
        .scale_factor(|app: &App, _| app.scale_factor())
        .settings(settings())
        .wl_settings(ExWlSettings {
            layer_settings: LayerShellSettings {
                start_mode: StartMode::Background,
                ..LayerShellSettings::default()
            },
            ..ExWlSettings::default()
        })
        .run()
}

fn namespace() -> String {
    APP_ID.to_owned()
}

fn settings() -> iced::Settings {
    use sherlock_ui::typography;
    iced::Settings {
        fonts: typography::FONTS.map(std::borrow::Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: typography::UI_SIZE.into(),
        ..iced::Settings::default()
    }
}
