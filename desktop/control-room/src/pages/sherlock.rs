//! The Sherlock page (lot A-22): where Sherlock shows itself (`sherlock.conf`, lot A-24c: its
//! panel, its companion, its head in the bar, each on or off), which of its watchers alert,
//! and from which thresholds (`alerts.conf`, read by `sherlockd --watch` at each round).

use iced::Element;
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};

use crate::app::{Alert, App, Change as SettingChange, Message, Percent, Presence, percents};
use crate::memory::Change;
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
                move |p| Message::Set(SettingChange::Alert(change(p))),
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
                    Message::Set(SettingChange::Alert(Alert::Disk(on)))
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
                    Message::Set(SettingChange::Alert(Alert::Units(on)))
                }),
                false,
            ),
            self.row(
                Setting::AlertBattery,
                width,
                t::ALERT_BATTERY_HELP.get(),
                switch(config.battery, |on| {
                    Message::Set(SettingChange::Alert(Alert::Battery(on)))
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
                    Message::Set(SettingChange::Alert(Alert::Updates(on)))
                }),
                false,
            ),
        ];
        vec![
            self.presences_card(width),
            self.card(Some(t::ALERTS.get()), rows),
            self.memory_card(),
        ]
    }

    /// « Présences » (lot A-24c): Sherlock in its panel, the companion, the head in the bar; and
    /// his outfit by the date (lot M-02).
    fn presences_card(&self, width: f32) -> Element<'_, Message> {
        let config = self.settings.sherlock;
        let switch = |on: bool, change: fn(bool) -> Message| -> Element<'_, Message> {
            ui::toggle(on, self.enabled(File::Sherlock, change)).into()
        };
        let rows = vec![
            self.row(
                Setting::PresencePanel,
                width,
                t::PRESENCE_PANEL_HELP.get(),
                switch(config.panel, |on| {
                    Message::Set(SettingChange::Presence(Presence::Panel(on)))
                }),
                false,
            ),
            self.row(
                Setting::PresenceCompanion,
                width,
                t::PRESENCE_COMPANION_HELP.get(),
                switch(config.companion, |on| {
                    Message::Set(SettingChange::Presence(Presence::Companion(on)))
                }),
                false,
            ),
            self.row(
                Setting::PresenceBar,
                width,
                t::PRESENCE_BAR_HELP.get(),
                switch(config.bar, |on| {
                    Message::Set(SettingChange::Presence(Presence::Bar(on)))
                }),
                false,
            ),
            self.row(
                Setting::PresenceSeasons,
                width,
                t::PRESENCE_SEASONS_HELP.get(),
                switch(config.seasons, |on| {
                    Message::Set(SettingChange::Presence(Presence::Seasons(on)))
                }),
                false,
            ),
        ];
        self.card(Some(t::PRESENCES.get()), rows)
    }

    /// « Mémoire » (lot A-23b): each fact, changed in place or forgotten, then « Tout oublier »,
    /// pressed twice.
    fn memory_card(&self) -> Element<'_, Message> {
        use iced::widget::{row, space, text};
        use iced::{Alignment, Length};
        use sherlock_ui::metrics;
        let memory = &self.memory;
        let mut rows: Vec<Element<'_, Message>> = vec![ui::description(t::MEMORY_ABOUT).into()];
        match &memory.facts {
            None => rows.push(ui::description(t::MEMORY_LOADING).into()),
            Some(facts) if facts.is_empty() => {
                rows.push(ui::body(t::MEMORY_EMPTY).into());
            }
            Some(facts) => {
                for (index, fact) in facts.iter().enumerate() {
                    rows.push(ui::divider());
                    let line: Element<'_, Message> = match &memory.editing {
                        Some((editing, value)) if *editing == index => {
                            let field = ui::text_field(
                                t::MEMORY.get(),
                                value,
                                Some(|s| memory_change(Change::Text(s))),
                            )
                            .on_submit(memory_change(Change::Save))
                            .width(Length::Fill);
                            row![
                                field,
                                ui::secondary_button(
                                    t::CANCEL.get(),
                                    Some(memory_change(Change::Cancel))
                                ),
                                ui::primary_button(
                                    t::MEMORY_SAVE.get(),
                                    Some(memory_change(Change::Save))
                                ),
                            ]
                            .spacing(metrics::GAP_ICON)
                            .align_y(Alignment::Center)
                            .into()
                        }
                        _ => row![
                            ui::body(fact.as_str()).width(Length::Fill),
                            ui::secondary_button(
                                t::MEMORY_EDIT.get(),
                                Some(memory_change(Change::Edit(index)))
                            ),
                            ui::secondary_button(
                                t::MEMORY_FORGET.get(),
                                Some(memory_change(Change::Forget(index)))
                            ),
                        ]
                        .spacing(metrics::GAP_ICON)
                        .align_y(Alignment::Center)
                        .into(),
                    };
                    rows.push(line);
                }
                rows.push(ui::divider());
                let label = if memory.confirm {
                    t::MEMORY_FORGET_ALL_SURE
                } else {
                    t::MEMORY_FORGET_ALL
                };
                let forget_all =
                    ui::danger_button(label.get(), Some(memory_change(Change::ForgetAll)));
                rows.push(row![space::horizontal(), forget_all].into());
            }
        }
        if let Some(problem) = memory.problem {
            rows.push(
                text(problem)
                    .size(sherlock_ui::typography::SMALL_SIZE)
                    .style(sherlock_ui::panels::error_text)
                    .into(),
            );
        }
        self.card(Some(t::MEMORY.get()), rows)
    }
}

fn memory_change(change: Change) -> Message {
    Message::Memory(change)
}
