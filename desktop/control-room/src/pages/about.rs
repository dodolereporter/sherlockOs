//! The « À propos » page (lot D-26e): the system's version, the name of its major and its
//! build, a link to the release notes, and the machine: its model, processor, memory, graphics
//! cards, system disk and kernel (`about.rs`). Nothing to change: what cannot be read is left
//! out.

use iced::Element;
use iced::widget::Column;
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};
use sherlock_ui::metrics;

use crate::app::{App, Message};
use crate::search::Setting;

impl App {
    pub(crate) fn about_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let Some(about) = &self.about else {
            let loading = ui::description(t::ABOUT_LOADING);
            return vec![self.card(None, vec![loading.into()])];
        };
        let value = |text: &str| -> Element<'_, Message> { ui::body(text.to_owned()).into() };
        let mut system = Vec::new();
        if let Some(version) = &about.version {
            let help = match &about.codename {
                Some(name) => t::codename(name),
                None => t::VERSION_HELP.get().to_owned(),
            };
            system.push(self.row(Setting::Version, width, help, value(version), false));
        }
        if let Some(build) = &about.build {
            let help = t::BUILD_HELP.get();
            system.push(self.row(Setting::Build, width, help, value(build), false));
        }
        if let Some(kernel) = &about.kernel {
            let help = t::KERNEL_HELP.get();
            system.push(self.row(Setting::Kernel, width, help, value(kernel), false));
        }
        let notes = ui::secondary_button(
            t::OPEN.get(),
            self.browser_for(about.home.as_deref())
                .map(|_| Message::OpenReleaseNotes),
        );
        system.push(self.row(
            Setting::ReleaseNotes,
            width,
            t::RELEASE_NOTES_HELP.get(),
            notes.into(),
            false,
        ));

        // Long names go under their label in a narrow page.
        let long = width < cr::STACK_WIDTH;
        let mut machine = Vec::new();
        if let Some(model) = &about.machine {
            let help = t::MACHINE_HELP.get();
            machine.push(self.row(Setting::Machine, width, help, value(model), long));
        }
        if let Some((name, cores)) = &about.processor {
            let help = t::cores(*cores);
            machine.push(self.row(Setting::Processor, width, help, value(name), long));
        }
        if let Some(gib) = about.memory_gib {
            let help = t::MEMORY_SIZE_HELP.get();
            let size = value(&t::gigabytes(gib));
            machine.push(self.row(Setting::Memory, width, help, size, false));
        }
        if !about.graphics.is_empty() {
            let cards = about
                .graphics
                .iter()
                .map(|card| ui::body(card.as_str()).into());
            let cards = Column::with_children(cards)
                .spacing(metrics::GAP_TIGHT)
                .align_x(match long {
                    true => iced::Alignment::Start,
                    false => iced::Alignment::End,
                });
            let help = t::GRAPHICS_HELP.get();
            machine.push(self.row(Setting::Graphics, width, help, cards.into(), long));
        }
        if let Some((total, free)) = about.disk {
            let help = t::free_room(&sherlock_ui::texts::size(free));
            let size = value(&sherlock_ui::texts::size(total));
            machine.push(self.row(Setting::Disk, width, help, size, false));
        }
        let mut cards = vec![self.card(Some(about.name.as_str()), system)];
        if !machine.is_empty() {
            cards.push(self.card(Some(t::THIS_COMPUTER.get()), machine));
        }
        cards
    }
}
