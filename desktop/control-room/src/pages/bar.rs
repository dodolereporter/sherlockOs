//! The « Barre » page (lot D-26s): what the top bar shows beside its icons, the date, the
//! seconds and the battery's percentage, in `[Bar]` of `bar.conf`, which the bar follows live.
//! Its other settings live where they belong: Sherlock's head on « Sherlock », the icons kept
//! from the notification area dragged in the bar itself (said in a note).

use iced::Element;
use iced::widget::container;
use sherlock_ui::component as ui;
use sherlock_ui::control_room::texts as t;
use sherlock_ui::metrics;

use crate::app::{App, Change, Message};
use crate::search::Setting;
use crate::settings::File;

impl App {
    pub(crate) fn bar_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let bar = self.settings.bar;
        let switch = |on: bool, change: fn(bool) -> Message| -> Element<'_, Message> {
            ui::toggle(on, self.enabled(File::Bar, change)).into()
        };
        let clock = vec![
            self.row(
                Setting::BarDate,
                width,
                t::BAR_DATE_HELP.get(),
                switch(bar.show_date, |on| Message::Set(Change::BarDate(on))),
                false,
            ),
            self.row(
                Setting::BarSeconds,
                width,
                t::BAR_SECONDS_HELP.get(),
                switch(bar.show_seconds, |on| Message::Set(Change::BarSeconds(on))),
                false,
            ),
        ];
        let battery = vec![self.row(
            Setting::BarPercent,
            width,
            t::BAR_PERCENT_HELP.get(),
            switch(bar.battery_percent, |on| {
                Message::Set(Change::BarPercent(on))
            }),
            false,
        )];
        let note = container(ui::description(t::BAR_NOTE)).padding([metrics::GAP_ICON, 0.0]);
        vec![
            self.card(Some(t::CLOCK_CARD.get()), clock),
            self.card(Some(t::BATTERY_CARD.get()), battery),
            self.card(None, vec![note.into()]),
        ]
    }
}
