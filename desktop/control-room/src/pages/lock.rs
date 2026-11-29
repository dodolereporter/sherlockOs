//! The Lock page: after how long without input the session locks (`lock.conf`).

use iced::Element;
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};

use crate::app::{App, Change, Delay, Message, Warning, delays, warnings};
use crate::search::Setting;
use crate::settings::File;

impl App {
    pub(crate) fn lock(&self, width: f32) -> Vec<Element<'_, Message>> {
        let minutes = self.settings.lock.idle_minutes;
        let menu = match self.can_change(File::Lock) {
            true => self.dropdown(
                delays(minutes),
                Some(Delay(minutes)),
                |delay| Message::Set(Change::LockAfter(delay)),
                cr::DELAY_WIDTH,
            ),
            false => ui::description(Delay(minutes).to_string()).into(),
        };
        let row = self.row(
            Setting::LockAfter,
            width,
            t::LOCK_AFTER_HELP.get(),
            menu,
            false,
        );
        // « Prévenir avant de verrouiller » (lot D-25o): the screens darken first, with a
        // countdown; it means nothing when the session never locks.
        let seconds = self.settings.lock.warn_seconds;
        let warning = match self.can_change(File::Lock) && minutes > 0 {
            true => self.dropdown(
                warnings(seconds),
                Some(Warning(seconds)),
                |warning| Message::Set(Change::LockWarning(warning)),
                cr::DELAY_WIDTH,
            ),
            false => ui::description(Warning(seconds).to_string()).into(),
        };
        let warn = self.row(
            Setting::LockWarning,
            width,
            t::LOCK_WARNING_HELP.get(),
            warning,
            false,
        );
        vec![self.card(Some(t::AUTO_LOCK.get()), vec![row, warn])]
    }
}
