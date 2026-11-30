//! The installer of SherlockOS (lot S-21, ADR 0048): a window that walks through the language,
//! the keyboard, the network, the disk and the account, shows what will be erased, then starts
//! the engine (`install-engine`) as root and follows it to the restart.
//!
//! - `model`: the pages and the choices, and the plan they make, without the toolkit;
//! - `network`: the network page, the Wi-Fi joined through NetworkManager;
//! - `system`: what the window asks the machine (disks, network, the engine through `pkexec`);
//! - `keys`: the window at the keyboard (Tab, Enter, Escape);
//! - `app`: the window.

pub mod app;
pub mod keys;
pub mod model;
pub mod network;
pub mod system;

use sherlock_ui::{color, theme, typography};

/// Desktop identifier of the window.
pub const APP_ID: &str = "sherlockos-installer";

/// Shows the installer, full screen, until the restart.
pub fn run() -> iced::Result {
    color::set_active(color::Theme::Dark);
    let app = iced::application(
        app::Installer::boot,
        app::Installer::update,
        app::Installer::view,
    )
    .title(|_: &app::Installer| String::from("SherlockOS"))
    .theme(|_: &app::Installer| theme::theme())
    .subscription(app::Installer::subscription)
    .default_font(typography::UI)
    .window(iced::window::Settings {
        decorations: false,
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: String::from(APP_ID),
            ..Default::default()
        },
        ..Default::default()
    });
    typography::FONTS
        .into_iter()
        .fold(app, |app, font| app.font(font))
        .run()
}
