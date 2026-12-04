//! The « Recommandations » page (lot D-60): the checks of `recommendations.rs`, a row each with
//! its status, one sentence and the button of what to do; a spinner while a check is read, a
//! button to read them all again, and one calm sentence when every one is green.

use iced::widget::{container, row, space};
use iced::{Alignment, Element};
use sherlock_ui::component as ui;
use sherlock_ui::control_room::texts as t;
use sherlock_ui::{color, metrics, typography};

use crate::app::{App, Message};
use crate::recommendations::{Action, Found, Level, MOST_NAMES, Msg, Run, Slot};

/// The column of the status words, and the cell of the button beside it, right aligned: the
/// same on every row.
const STATUS_WIDTH: f32 = 70.0;
const ACTION_WIDTH: f32 = 180.0;

fn reco(message: Msg) -> Message {
    Message::Recommendations(message)
}

/// `names` as a sentence lists them: the first few, then « … ».
fn listed(names: impl Iterator<Item = String>) -> String {
    let all: Vec<String> = names.collect();
    let mut shown = all
        .iter()
        .take(MOST_NAMES)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if all.len() > MOST_NAMES {
        shown.push_str(", …");
    }
    shown
}

/// A size as the sentences say it, in whole gigabytes.
fn size(bytes: u64) -> String {
    match bytes >> 30 {
        0 => t::RECO_LESS_THAN_GB.get().to_owned(),
        gigabytes => t::gigabytes(gigabytes),
    }
}

/// The sentence of a finding.
pub(crate) fn sentence(found: &Found) -> String {
    match found {
        Found::UpdatesNever => t::RECO_UPDATES_NEVER.get().to_owned(),
        Found::UpdatesFailed => t::RECO_UPDATES_FAILED.get().to_owned(),
        Found::Updates {
            available,
            firmware,
            restart,
        } => {
            let mut parts = Vec::new();
            if *available > 0 {
                parts.push(t::reco_updates_available(*available));
            }
            if *firmware > 0 {
                parts.push(t::reco_updates_firmware(*firmware));
            }
            if *restart {
                parts.push(t::RECO_UPDATES_RESTART.get().to_owned());
            }
            match parts.is_empty() {
                true => t::RECO_UPDATES_OK.get().to_owned(),
                false => parts.join(" "),
            }
        }
        Found::SecureBootOff => t::RECO_BOOT_OFF.get().to_owned(),
        Found::TpmNotSealed => t::RECO_BOOT_TPM.get().to_owned(),
        Found::BootOk => t::RECO_BOOT_OK.get().to_owned(),
        Found::SnapshotNone => t::RECO_SNAPSHOT_NONE.get().to_owned(),
        Found::Snapshot { days } => t::reco_snapshot_days(*days),
        Found::Disk { free, total } => {
            let percent = free.saturating_mul(100) / (*total).max(1);
            let tone = match found.level() {
                Level::Ok => 0,
                Level::Todo => 1,
                Level::Attention => 2,
            };
            t::reco_disk(tone, &size(*free), percent)
        }
        Found::Battery { health, limit } => {
            let mut text = match health {
                None => t::RECO_BATTERY_GOOD.get().to_owned(),
                Some(health) => {
                    let tone = match found.level() {
                        Level::Ok => 0,
                        Level::Todo => 1,
                        Level::Attention => 2,
                    };
                    t::reco_battery(tone, *health)
                }
            };
            if let Some(limit) = limit {
                text.push(' ');
                text.push_str(&t::reco_battery_limit(*limit));
            }
            text
        }
        Found::Drivers(names) => t::reco_drivers(names.len(), &listed(names.iter().cloned())),
        Found::NoDrivers => t::RECO_DRIVERS_OK.get().to_owned(),
        Found::Services(units) => {
            t::reco_services(units.len(), &listed(units.iter().map(|u| u.name.clone())))
        }
        Found::NoServices => t::RECO_SERVICES_OK.get().to_owned(),
        Found::FlathubMissing => t::RECO_FLATHUB_MISSING.get().to_owned(),
        Found::FlathubOk => t::RECO_FLATHUB_OK.get().to_owned(),
    }
}

/// What the button of a finding says.
pub(crate) fn button(found: &Found) -> Option<&'static str> {
    found.action().map(|action| match (action, found) {
        (Action::Run(Run::Snapshot), _) => t::RECO_SNAPSHOT_NOW.get(),
        (Action::Run(Run::Services), _) => t::RECO_RESTART_SERVICES.get(),
        (Action::Run(Run::Flathub), _) => t::RECO_ADD_FLATHUB.get(),
        (Action::Open(_), Found::SecureBootOff | Found::TpmNotSealed) => {
            t::RECO_OPEN_SECURITY.get()
        }
        (Action::Open(_), Found::Disk { .. }) => t::RECO_OPEN_DISK.get(),
        (Action::Open(_), Found::Battery { .. }) => t::RECO_OPEN_ENERGY.get(),
        (Action::Open(_), Found::Drivers(_)) => t::RECO_OPEN_DRIVERS.get(),
        (Action::Open(_), _) => t::RECO_OPEN_UPDATES.get(),
    })
}

impl App {
    pub(crate) fn recommendations_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let view = &self.recommendations;
        let p = color::palette();
        let refresh = ui::secondary_button(
            t::RECO_REFRESH.get(),
            (!view.checking()).then_some(reco(Msg::Refresh)),
        );
        // The head: how things stand, and the button that reads them again.
        let summary: Element<'_, Message> = match () {
            () if view.checking() => row![
                ui::spinner(metrics::SPINNER),
                ui::body(t::RECO_CHECKING.get())
            ]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center)
            .into(),
            () if view.all_good() => ui::body(t::RECO_ALL_GOOD.get())
                .font(typography::UI_MEDIUM)
                .into(),
            () if view.found().next().is_none() => ui::body(t::RECO_NOTHING.get()).into(),
            () => ui::body(t::reco_pending(view.pending()))
                .font(typography::UI_MEDIUM)
                .into(),
        };
        let head = row![summary, space::horizontal(), refresh]
            .spacing(metrics::GAP_ROW)
            .align_y(Alignment::Center);
        let mut cards = vec![self.card(None, vec![head.into()])];

        // Every green: the sentence says it, the list would only repeat it.
        if view.all_good() {
            return cards;
        }
        let mut rows = Vec::new();
        for (check, slot) in &view.slots {
            let setting = check.setting();
            match slot {
                Slot::Checking => {
                    let spinner = ui::spinner(metrics::SPINNER);
                    rows.push(self.row(setting, width, t::RECO_CHECKING.get(), spinner, false));
                }
                Slot::Done(None) => {}
                Slot::Done(Some(found)) => {
                    let mut help = sentence(found);
                    if view.failed == Some(*check) {
                        help.push(' ');
                        help.push_str(t::RECO_FAILED.get());
                    }
                    let (label, tint) = match found.level() {
                        Level::Ok => (t::RECO_OK, p.accent_text),
                        Level::Todo => (t::RECO_TODO, p.amber_text),
                        Level::Attention => (t::RECO_ATTENTION, p.salmon_text),
                    };
                    // A column of one width, so that the words line up whatever the button
                    // beside them says.
                    let status = container(
                        ui::body(label.get())
                            .font(typography::UI_MEDIUM)
                            .color(tint),
                    )
                    .width(STATUS_WIDTH);
                    let mut line = row![status]
                        .spacing(metrics::GAP_ROW)
                        .align_y(Alignment::Center);
                    if view.acting == Some(*check) {
                        line = line.push(
                            row![
                                ui::spinner(metrics::SPINNER),
                                ui::body(t::RECO_WORKING.get())
                            ]
                            .spacing(metrics::GAP_ICON)
                            .align_y(Alignment::Center),
                        );
                    } else if let (Some(action), Some(label)) = (found.action(), button(found)) {
                        let press = match action {
                            Action::Open(page) => Some(Message::Go(page)),
                            Action::Run(_) => {
                                view.acting.is_none().then_some(reco(Msg::Act(*check)))
                            }
                        };
                        line = line.push(
                            container(ui::secondary_button(label, press))
                                .width(ACTION_WIDTH)
                                .align_right(ACTION_WIDTH),
                        );
                    } else {
                        // Nothing to do: the room of the button stays, as the right edge.
                        line = line.push(space().width(ACTION_WIDTH));
                    }
                    rows.push(self.row(setting, width, help, line.into(), false));
                }
            }
        }
        cards.push(self.card(None, rows));
        cards
    }
}
