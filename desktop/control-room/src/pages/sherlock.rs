//! The Sherlock page (lot A-22): which of Sherlock's watchers alert, and from which
//! thresholds (`alerts.conf`, read by `sherlockd --watch` at each round).

use iced::Element;
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};

use crate::app::{Alert, App, Change, Message, Percent, percents};
use crate::search::Setting;
use crate::settings::File;

impl App {
    pub(crate) fn sherlock(&self, width: f32) -> Vec<Element<'_, Message>> {
        let config = self.settings.alerts;
        let switch = |on: bool, change: fn(bool) -> Message| -> Element<'_, Message> {
            ui::toggle(on, self.enabled(File::Alerts, change)).into()
        };
        let menu = |offered: &[u8], current: u8, on: bool, change: fn(Percent) -> Alert| match self
            .can_change(File::Alerts)
            && on
        {
            true => ui::dropdown(
                percents(offered, current),
                Some(Percent(current)),
                move |p| Message::Set(Change::Alert(change(p))),
                cr::DELAY_WIDTH,
            ),
            false => ui::description(Percent(current).to_string()).into(),
        };
        let rows = vec![
            self.row(
                Setting::AlertDisk,
                width,
                t::ALERT_DISK_HELP.get(),
                switch(config.disk, |on| {
                    Message::Set(Change::Alert(Alert::Disk(on)))
                }),
                false,
            ),
            self.row(
                Setting::AlertDiskPercent,
                width,
                t::ALERT_DISK_PERCENT_HELP.get(),
                menu(
                    &cr::ALERT_DISK_PERCENTS,
                    config.disk_percent,
                    config.disk,
                    Alert::DiskPercent,
                ),
                false,
            ),
            self.row(
                Setting::AlertUnits,
                width,
                t::ALERT_UNITS_HELP.get(),
                switch(config.units, |on| {
                    Message::Set(Change::Alert(Alert::Units(on)))
                }),
                false,
            ),
            self.row(
                Setting::AlertBattery,
                width,
                t::ALERT_BATTERY_HELP.get(),
                switch(config.battery, |on| {
                    Message::Set(Change::Alert(Alert::Battery(on)))
                }),
                false,
            ),
            self.row(
                Setting::AlertBatteryPercent,
                width,
                t::ALERT_BATTERY_PERCENT_HELP.get(),
                menu(
                    &cr::ALERT_BATTERY_PERCENTS,
                    config.battery_percent,
                    config.battery,
                    Alert::BatteryPercent,
                ),
                false,
            ),
            self.row(
                Setting::AlertUpdates,
                width,
                t::ALERT_UPDATES_HELP.get(),
                switch(config.updates, |on| {
                    Message::Set(Change::Alert(Alert::Updates(on)))
                }),
                false,
            ),
        ];
        vec![self.card(Some(t::ALERTS.get()), rows)]
    }
}
