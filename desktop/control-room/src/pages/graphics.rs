//! The « Jeu et carte graphique » page (lot D-26s): the graphics cards of the machine, each
//! with its driver, its screens and whether it sleeps; the card that draws the desktop on a
//! laptop with an NVIDIA card (`graphics.conf`, lot D-40, from « Écrans »); NVIDIA's driver,
//! its version, or its installation when the machine lacks it. Nothing of Steam yet (J7).

use iced::widget::{column, container};
use iced::{Element, Length};
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};
use sherlock_ui::{color, ellipsis::ellipsis, metrics, typography};

use crate::app::{App, Change, MainCardChoice, Message};
use crate::graphics::{Gpu, Msg, Nvidia};
use crate::search::Setting;
use crate::settings::File;
use crate::updates::Install;
use crate::view::{busy_line, error_line};

impl App {
    pub(crate) fn graphics_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let graphics = &self.graphics;
        let Some(gpus) = &graphics.cards else {
            let note =
                container(ui::description(t::ABOUT_LOADING)).padding([metrics::GAP_ICON, 0.0]);
            return vec![self.card(None, vec![note.into()])];
        };
        let count = ui::body(gpus.len().to_string());
        let mut lines = vec![self.row(
            Setting::Gpus,
            width,
            t::GPUS_HELP.get(),
            count.into(),
            false,
        )];
        lines.extend(gpus.iter().map(gpu_line));
        let mut cards = vec![self.card(None, lines)];

        // The card that draws the desktop: only with an NVIDIA card beside another chip.
        if self.displays.nvidia {
            let main = MainCardChoice(self.settings.graphics.main_card);
            let menu = match self.can_change(File::Graphics) {
                true => ui::dropdown(
                    desktop_config::graphics::MainCard::ALL
                        .map(MainCardChoice)
                        .to_vec(),
                    Some(main),
                    |main| Message::Set(Change::MainCard(main)),
                    cr::DISPLAY_MENU_WIDTH,
                ),
                false => ui::description(main.to_string()).into(),
            };
            let row = self.row(
                Setting::MainCard,
                width,
                t::MAIN_CARD_HELP.get(),
                menu,
                false,
            );
            cards.push(self.card(None, vec![row]));
        }

        if let Some(row) = self.nvidia_row(width) {
            cards.push(self.card(None, vec![row]));
        }
        cards
    }

    /// NVIDIA's driver: its version, or « Installer » with what it would bring; nouveau for an
    /// older card. None without an NVIDIA card.
    fn nvidia_row(&self, width: f32) -> Option<Element<'_, Message>> {
        let graphics = &self.graphics;
        let nvidia = graphics.nvidia.as_ref()?;
        let outcome = match graphics.install {
            Install::Done => Some(t::DRIVERS_DONE),
            Install::Refused => Some(t::INSTALL_REFUSED),
            Install::UpdateFirst => Some(t::DRIVERS_UPDATE_FIRST),
            Install::Failed => Some(t::INSTALL_FAILED),
            Install::Idle | Install::Running => None,
        };
        let install = |offered: bool| -> Element<'_, Message> {
            if graphics.install == Install::Running {
                return busy_line(t::UPDATE_INSTALLING);
            }
            let press = (offered && graphics.install != Install::Running)
                .then_some(Message::Graphics(Msg::Install));
            ui::primary_button(t::INSTALL.get(), press).into()
        };
        let (help, control): (String, Element<'_, Message>) = match nvidia {
            Nvidia::NoCard => return None,
            Nvidia::Installed(version) => (
                t::NVIDIA_INSTALLED_HELP.get().to_owned(),
                ui::body(version.clone()).into(),
            ),
            Nvidia::Offered(packages) => (
                format!("{}\n{}", t::NVIDIA_OFFERED_HELP.get(), packages.join(", ")),
                install(true),
            ),
            Nvidia::Nouveau { firmware: true } => (
                t::NVIDIA_OLD_HELP.get().to_owned(),
                ui::body(t::gpu_driver(crate::graphics::NOUVEAU)).into(),
            ),
            Nvidia::Nouveau { firmware: false } => {
                (t::NVIDIA_FIRMWARE_HELP.get().to_owned(), install(true))
            }
            Nvidia::Unknown => (
                t::NVIDIA_UNKNOWN_HELP.get().to_owned(),
                ui::description(t::NVIDIA_NOT_INSTALLED).into(),
            ),
        };
        let failed = matches!(graphics.install, Install::Refused | Install::Failed);
        let help = match outcome {
            Some(said) if failed => {
                let row = self.row(Setting::NvidiaDriver, width, help, control, false);
                return Some(column![row, error_line(said.get())].into());
            }
            Some(said) => said.get().to_owned(),
            None => help,
        };
        Some(self.row(Setting::NvidiaDriver, width, help, control, false))
    }
}

/// A card: its name, then its driver, whether it sleeps and its screens.
fn gpu_line(gpu: &Gpu) -> Element<'_, Message> {
    let p = color::palette();
    let mut parts = vec![match &gpu.driver {
        Some(driver) => t::gpu_driver(driver),
        None => t::GPU_NO_DRIVER.get().to_owned(),
    }];
    // Only a dedicated card goes to sleep: the integrated one draws the screen.
    if !gpu.boot_vga {
        match gpu.asleep {
            Some(true) => parts.push(t::GPU_ASLEEP.get().to_owned()),
            Some(false) => parts.push(t::GPU_AWAKE.get().to_owned()),
            None => {}
        }
    }
    let screens: Vec<String> = gpu
        .screens
        .iter()
        .map(|s| match Gpu::builtin(s) {
            true => t::GPU_BUILTIN_SCREEN.get().to_owned(),
            false => s.clone(),
        })
        .collect();
    parts.push(match screens.is_empty() {
        true => t::GPU_NO_SCREEN.get().to_owned(),
        false => screens.join(", "),
    });
    let line = ellipsis(parts.join(" · "))
        .size(typography::SMALL_SIZE)
        .color(p.text_secondary);
    container(column![
        ellipsis(gpu.name.as_str()).font(typography::UI_MEDIUM),
        line
    ])
    .width(Length::Fill)
    .padding([metrics::GAP_ICON, 0.0])
    .into()
}
