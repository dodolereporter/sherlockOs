//! The « Mises à jour » page (lot D-26k): what `sherlockos-update` found or did and when it last
//! checked, with « Rechercher des mises à jour », « Installer maintenant » and « Redémarrer »; its
//! mode, its time and the least battery it installs on, and when it never installs; the
//! snapshot to go back to (`updates.rs`).

use iced::widget::{Row, column, container, row, space};
use iced::{Alignment, Element, Length, Padding};
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};
use sherlock_ui::icon::Icon;
use sherlock_ui::theme::Tone;
use sherlock_ui::{color, metrics, typography};

use crate::app::{App, Hour, Message, Percent, percents};
use crate::search::Setting;
use crate::updates::{
    Action, Install, Mode, Msg, Outcome, Pair, Planned, Refusal, Settings, Severity, Status, Step,
    Transaction, Wait, same_kind,
};

/// The hours the menu offers: every half hour, and `current` if it falls between two.
fn hours(current: u32) -> Vec<Hour> {
    let mut hours: Vec<Hour> = (0..24 * 60)
        .step_by(cr::HOUR_STEP as usize)
        .map(Hour)
        .collect();
    if !hours.contains(&Hour(current)) {
        hours.push(Hour(current));
        hours.sort();
    }
    hours
}

/// What the head of the page says, and the buttons it offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Head {
    pub title: String,
    pub help: String,
    pub check: bool,
    pub install: bool,
    pub restart: bool,
    /// The share of the run done, while one runs.
    pub progress: Option<u8>,
}

/// What a step of a run is called.
fn step_name(step: Step) -> &'static str {
    match step {
        Step::Check => t::STEP_CHECK.get(),
        Step::Download => t::STEP_DOWNLOAD.get(),
        Step::Snapshot => t::STEP_SNAPSHOT.get(),
        Step::Install => t::STEP_INSTALL.get(),
        Step::Migrations => t::STEP_MIGRATIONS.get(),
        Step::Checks => t::STEP_CHECKS.get(),
        Step::Applications => t::STEP_APPLICATIONS.get(),
    }
}

/// The head for the state read, the settings, and the action under way.
pub(crate) fn head(
    settings: &Settings,
    status: Option<&Status>,
    under_way: Option<Action>,
) -> Head {
    let new = |title: String, help: &str| Head {
        title,
        help: help.to_owned(),
        check: true,
        install: false,
        restart: false,
        progress: None,
    };
    // A run under way, asked here or by the timer: its step, how far it is.
    if let Some(step) = status.and_then(|s| s.step) {
        let title = match step {
            Step::Check => t::UPDATE_CHECKING,
            _ => t::UPDATE_INSTALLING,
        };
        let (number, total) = (step.number(), Step::ALL.len());
        let help = t::update_step(number, total, step_name(step));
        let share = u8::try_from(number * 100 / (total + 1)).unwrap_or(100);
        return Head {
            check: false,
            progress: Some(share),
            ..new(title.get().to_owned(), &help)
        };
    }
    match under_way {
        Some(Action::Check) => {
            let head = new(t::UPDATE_CHECKING.get().to_owned(), "");
            return Head {
                check: false,
                ..head
            };
        }
        Some(Action::Install) => {
            let head = new(
                t::UPDATE_INSTALLING.get().to_owned(),
                t::UPDATE_INSTALLING_HELP.get(),
            );
            return Head {
                check: false,
                ..head
            };
        }
        None => {}
    }
    let Some(status) = status else {
        return new(
            t::UPDATE_NEVER_CHECKED.get().to_owned(),
            t::UPDATE_NEVER_CHECKED_HELP.get(),
        );
    };
    if status.restart {
        let (title, help) = match status.outcome {
            Some(Outcome::RolledBack) => (t::UPDATE_ROLLED_BACK, t::UPDATE_ROLLED_BACK_HELP),
            _ => (t::UPDATE_RESTART, t::UPDATE_RESTART_HELP),
        };
        let head = new(title.get().to_owned(), help.get());
        return Head {
            restart: true,
            ..head
        };
    }
    let available = t::updates_available(status.available);
    let waiting = match settings.mode {
        Mode::Auto => t::update_auto_help(settings.time),
        Mode::Notify | Mode::Never => t::UPDATE_MANUAL_HELP.get().to_owned(),
    };
    let to_install = |help: String| Head {
        install: true,
        help,
        ..new(available.clone(), "")
    };
    match status.outcome {
        None | Some(Outcome::NoRelease) => new(
            t::UPDATE_NO_RELEASE.get().to_owned(),
            t::UPDATE_NO_RELEASE_HELP.get(),
        ),
        Some(Outcome::UpToDate | Outcome::Installed | Outcome::RolledBack) => new(
            t::UPDATE_UP_TO_DATE.get().to_owned(),
            t::UPDATE_UP_TO_DATE_HELP.get(),
        ),
        Some(Outcome::Available) => to_install(waiting),
        Some(Outcome::Ready) => to_install(t::UPDATE_READY_HELP.get().to_owned()),
        Some(Outcome::Waiting) => to_install(match status.waits_for() {
            Some(Wait::Battery) => t::UPDATE_WAITING_BATTERY.get().to_owned(),
            Some(Wait::Game) => t::UPDATE_WAITING_GAME.get().to_owned(),
            Some(Wait::Screen) => t::UPDATE_WAITING_SCREEN.get().to_owned(),
            None => waiting,
        }),
        Some(Outcome::Held) => new(t::UPDATE_HELD.get().to_owned(), t::UPDATE_HELD_HELP.get()),
        Some(Outcome::Problems) => new(
            t::UPDATE_PROBLEMS.get().to_owned(),
            t::UPDATE_PROBLEMS_HELP.get(),
        ),
        Some(Outcome::Error) => Head {
            install: true,
            ..new(t::UPDATE_ERROR.get().to_owned(), t::UPDATE_ERROR_HELP.get())
        },
    }
}

/// `summary`, then the first `cr::COMING_LINES` of `lines`, one per line, and how many more.
pub(super) fn listed(summary: String, lines: impl ExactSizeIterator<Item = String>) -> String {
    let more = lines.len().saturating_sub(cr::COMING_LINES);
    let mut text: Vec<String> = vec![summary];
    text.extend(lines.take(cr::COMING_LINES));
    if more > 0 {
        text.push(t::more(more));
    }
    text.join("\n")
}

fn severity(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical => t::SEVERITY_CRITICAL.get(),
        Severity::High => t::SEVERITY_HIGH.get(),
        Severity::Medium => t::SEVERITY_MEDIUM.get(),
        Severity::Low => t::SEVERITY_LOW.get(),
        Severity::Unknown => t::SEVERITY_UNKNOWN.get(),
    }
}

/// What a transaction changed: its counts, then its first packages.
fn changed(t: &Transaction) -> String {
    let mut counts = Vec::new();
    if !t.upgraded.is_empty() {
        counts.push(t::history_upgraded(t.upgraded.len()));
    }
    if !t.installed.is_empty() {
        counts.push(t::history_installed(t.installed.len()));
    }
    if !t.removed.is_empty() {
        counts.push(t::history_removed(t.removed.len()));
    }
    let upgraded = t
        .upgraded
        .iter()
        .map(|(n, old, new)| t::package_line(n, old, new));
    let others = t.installed.iter().chain(&t.removed).cloned();
    let lines: Vec<String> = upgraded.chain(others).collect();
    listed(counts.join(", "), lines.into_iter())
}

/// Now, on the local clock.
fn now() -> Option<sherlock_ui::texts::LocalTime> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    crate::updates::local(now)
}

/// When the state was last written, as a listing says it.
fn checked(status: Option<&Status>) -> Option<String> {
    let when = crate::updates::local(status?.checked?)?;
    Some(sherlock_ui::texts::short_date(when, now().unwrap_or(when)))
}

impl App {
    pub(crate) fn updates_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let view = &self.updates;
        let Some((settings, status)) = &view.read else {
            let loading = ui::description(t::UPDATES_LOADING);
            return vec![self.card(None, vec![loading.into()])];
        };
        let status = status.as_ref();
        let under_way = view.started.map(|s| s.action);
        let mut cards = vec![self.updates_head(width, head(settings, status, under_way))];
        if let Some(coming) = self.coming(width, status.cloned().unwrap_or_default()) {
            cards.push(coming);
        }
        cards.push(self.update_settings(width, settings));
        if let Some(number) = status.and_then(|s| s.snapshot) {
            let value = ui::body(t::snapshot_number(number));
            let help = t::SNAPSHOT_HELP.get();
            let row = self.row(Setting::Snapshot, width, help, value.into(), false);
            cards.push(self.card(Some(t::BACK_CARD.get()), vec![row]));
        }
        cards.push(self.history(status.map_or(&[][..], |s| &s.history)));
        cards
    }

    /// What the update brings, by kind: the security fixes first, then our packages, Arch's,
    /// and the firmware fwupd offers. None when there is nothing.
    fn coming(&self, width: f32, status: Status) -> Option<Element<'_, Message>> {
        let view = &self.updates;
        let pending = matches!(
            status.outcome,
            Some(Outcome::Available | Outcome::Ready | Outcome::Waiting | Outcome::Held)
        );
        let mut rows = Vec::new();
        if pending && !status.advisories.is_empty() {
            let lines = status
                .advisories
                .iter()
                .map(|a| t::advisory_line(&a.package, severity(a.severity), &a.id));
            let help = listed(t::coming_security_help(status.advisories.len()), lines);
            let badge = ui::badge(t::SECURITY_BADGE.get(), Tone::Warning, false);
            rows.push(self.row(Setting::SecurityFixes, width, help, badge, false));
        }
        for (ours, setting) in [(true, Setting::OurPackages), (false, Setting::ArchPackages)] {
            let packages: Vec<&Planned> = status.plan.iter().filter(|p| p.ours == ours).collect();
            if !pending || packages.is_empty() {
                continue;
            }
            let lines = packages
                .iter()
                .map(|p| t::package_line(&p.name, &p.old, &p.new));
            let summary = match ours {
                true => t::coming_ours_help(packages.len()),
                false => t::coming_arch_help(packages.len()),
            };
            let count = ui::body(packages.len().to_string());
            rows.push(self.row(setting, width, listed(summary, lines), count.into(), false));
        }
        let extras = view.extras.clone().unwrap_or_default();
        // An installation under way: a turning arc and « Installation… » instead of the button.
        let installing = || -> Element<'_, Message> {
            row![
                ui::spinner(metrics::SPINNER),
                ui::body(t::UPDATE_INSTALLING.get())
            ]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center)
            .into()
        };
        // The drivers this machine lacks: installed only when asked, with the password.
        if !extras.drivers.is_empty() || view.drivers != Install::Idle {
            let summary = match view.drivers {
                Install::Done => t::DRIVERS_DONE.get(),
                Install::Refused => t::INSTALL_REFUSED.get(),
                Install::UpdateFirst => t::DRIVERS_UPDATE_FIRST.get(),
                Install::Failed => t::INSTALL_FAILED.get(),
                Install::Running => t::UPDATE_INSTALLING.get(),
                Install::Idle => t::DRIVERS_HELP.get(),
            };
            let help = listed(summary.to_owned(), extras.drivers.iter().cloned());
            let ask = (view.drivers != Install::Running && !extras.drivers.is_empty())
                .then_some(Message::Updates(Msg::InstallDrivers));
            let button = match view.drivers {
                Install::Running => installing(),
                _ => ui::primary_button(t::INSTALL.get(), ask).into(),
            };
            rows.push(self.row(Setting::Drivers, width, help, button, false));
        }
        // The firmware: never by itself, two presses, what happens next said before.
        if !status.firmware.is_empty() || view.firmware != Install::Idle {
            let summary = match (view.firmware, view.firmware_armed) {
                (_, true) => t::FIRMWARE_CONFIRM_HELP.get(),
                (Install::Running, _) => t::UPDATE_INSTALLING.get(),
                (Install::Done, _) => t::FIRMWARE_DONE.get(),
                (Install::Failed | Install::Refused, _) => t::INSTALL_FAILED.get(),
                _ => t::COMING_FIRMWARE_HELP.get(),
            };
            let help = listed(summary.to_owned(), status.firmware.iter().cloned());
            let label = match view.firmware_armed {
                true => t::CONFIRM_INSTALL.get(),
                false => t::INSTALL_ELLIPSIS.get(),
            };
            let ask = (view.firmware != Install::Running && !status.firmware.is_empty())
                .then_some(Message::Updates(Msg::InstallFirmware));
            let button: Element<'_, Message> = match (view.firmware, view.firmware_armed) {
                (Install::Running, _) => installing(),
                (_, true) => ui::primary_button(label, ask).into(),
                (_, false) => ui::secondary_button(label, ask).into(),
            };
            rows.push(self.row(Setting::Firmware, width, help, button, false));
        }
        // Flatpak's applications: updated with the system by the service.
        if !extras.applications.is_empty() {
            let summary = t::apps_help(extras.applications.len());
            let help = listed(summary, extras.applications.iter().cloned());
            let count = ui::body(extras.applications.len().to_string());
            rows.push(self.row(Setting::FlatpakApps, width, help, count.into(), false));
        }
        // Their lists make tall rows: a little air above and below each.
        let rows = rows
            .into_iter()
            .map(|row| container(row).padding([cr::LIST_ROW_PADDING, 0.0]).into())
            .collect::<Vec<_>>();
        (!rows.is_empty()).then(|| self.card(Some(t::COMING_CARD.get()), rows))
    }

    /// The last transactions of pacman, the latest first: when, and what they changed.
    fn history(&self, transactions: &[Transaction]) -> Element<'_, Message> {
        let mut rows: Vec<Element<'_, Message>> = transactions
            .iter()
            .map(|transaction| {
                let when = sherlock_ui::texts::full_date(transaction.when);
                let entry = column![
                    ui::body(when).font(typography::UI_MEDIUM),
                    ui::body(changed(transaction))
                        .size(typography::SMALL_SIZE)
                        .color(color::palette().text_secondary),
                ]
                .width(Length::Fill);
                container(entry).padding([cr::LIST_ROW_PADDING, 0.0]).into()
            })
            .collect();
        if rows.is_empty() {
            rows.push(ui::description(t::HISTORY_EMPTY).into());
        }
        let card = self.card_with_icon(Icon::History, t::HISTORY.get(), rows);
        container(card)
            .id(crate::scroll::row(Setting::History))
            .into()
    }

    /// The state in a sentence, when it was checked, and what can be done.
    fn updates_head(&self, width: f32, head: Head) -> Element<'_, Message> {
        let view = &self.updates;
        let status = view.read.as_ref().and_then(|(_, s)| s.as_ref());
        let mut lines = vec![head.help];
        if view.start_refused {
            lines = vec![t::UPDATE_START_REFUSED.get().to_owned()];
        }
        if let Some(when) = checked(status) {
            lines.push(t::last_check(&when));
        }
        let lines: Vec<String> = lines.into_iter().filter(|l| !l.is_empty()).collect();
        let mut text = column![
            ui::body(head.title)
                .size(typography::CARD_TITLE_SIZE)
                .font(typography::UI_SEMIBOLD),
            ui::body(lines.join("\n"))
                .size(typography::SMALL_SIZE)
                .color(color::palette().text_secondary),
        ]
        .spacing(metrics::GAP_TIGHT)
        .width(Length::Fill);
        if let Some(share) = head.progress {
            let bar = ui::progress_bar(f32::from(share) / 100.0);
            text = text.push(container(bar).padding(Padding {
                top: metrics::GAP_ICON,
                ..Padding::ZERO
            }));
        }
        let idle = view.started.is_none();
        let mut buttons: Row<'_, Message> = Row::new().spacing(metrics::GAP_INLINE);
        if head.check {
            let check = Message::Updates(Msg::Start(Action::Check));
            let button = match head.install || head.restart {
                true => ui::secondary_button(t::CHECK_NOW.get(), idle.then_some(check)),
                false => ui::primary_button(t::CHECK_NOW.get(), idle.then_some(check)),
            };
            buttons = buttons.push(button);
        }
        if head.install {
            let install = Message::Updates(Msg::Start(Action::Install));
            buttons = buttons.push(ui::primary_button(
                t::INSTALL_NOW.get(),
                idle.then_some(install),
            ));
        }
        if head.restart {
            let restart = Message::Updates(Msg::Restart);
            buttons = buttons.push(ui::primary_button(t::RESTART_NOW.get(), Some(restart)));
        }
        // A run under way offers nothing: its bar goes the whole width.
        let line: Element<'_, Message> = match width < cr::STACK_WIDTH {
            _ if head.progress.is_some() => text.into(),
            true => column![text, buttons].spacing(metrics::GAP_ICON).into(),
            false => row![text, buttons]
                .spacing(metrics::GAP_ROW)
                .align_y(Alignment::Center)
                .into(),
        };
        // The author's circular arrow, as in the sidebar (lot E-20d).
        let icon = crate::view::leading_icon(Icon::Update);
        let line = row![icon, line]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center);
        let line =
            row![space().height(metrics::SETTING_ROW_HEIGHT), line].align_y(Alignment::Center);
        let head = container(line)
            .id(crate::scroll::row(Setting::UpdateStatus))
            .width(Length::Fill);
        self.card(None, vec![head.into()])
    }

    /// The mode, the time, the battery, and what never waits for them.
    fn update_settings(&self, width: f32, settings: &Settings) -> Element<'_, Message> {
        let view = &self.updates;
        let set = |pair: Pair| {
            view.writing
                .is_none()
                .then_some(Message::Updates(Msg::Set(pair)))
        };
        // A refusal is said under the row of its change, until the next one.
        let help = |pair: Pair, usual: String| match view.refused {
            Some((refused, Refusal::Refused)) if same_kind(refused, pair) => {
                t::UPDATE_REFUSED.get().to_owned()
            }
            Some((refused, Refusal::Failed)) if same_kind(refused, pair) => {
                t::UPDATE_FAILED.get().to_owned()
            }
            _ => usual,
        };
        let modes = [
            (t::UPDATE_MODE_AUTO, Mode::Auto),
            (t::UPDATE_MODE_NOTIFY, Mode::Notify),
            (t::UPDATE_MODE_NEVER, Mode::Never),
        ]
        .map(|(label, mode)| (label, settings.mode == mode, set(Pair::Mode(mode))));
        let mode_help = match settings.mode {
            Mode::Auto => t::UPDATE_MODE_AUTO_HELP,
            Mode::Notify => t::UPDATE_MODE_NOTIFY_HELP,
            Mode::Never => t::UPDATE_MODE_NEVER_HELP,
        };
        let mode_help = help(Pair::Mode(settings.mode), mode_help.get().to_owned());
        let menus = view.writing.is_none() && settings.mode != Mode::Never;
        let time: Element<'_, Message> = match menus {
            true => self.dropdown(
                hours(settings.time),
                Some(Hour(settings.time)),
                |hour| Message::Updates(Msg::Set(Pair::Time(hour.0))),
                cr::UPDATE_MENU_WIDTH,
            ),
            false => ui::description(Hour(settings.time).to_string()).into(),
        };
        let battery: Element<'_, Message> = match menus {
            true => self.dropdown(
                percents(&cr::UPDATE_BATTERY_PERCENTS, settings.min_battery),
                Some(Percent(settings.min_battery)),
                |p| Message::Updates(Msg::Set(Pair::MinBattery(p.0))),
                cr::UPDATE_MENU_WIDTH,
            ),
            false => ui::description(Percent(settings.min_battery).to_string()).into(),
        };
        let mode = ui::segmented(modes.to_vec());
        let rows = vec![
            self.row(Setting::UpdateMode, width, mode_help, mode, true),
            self.row(
                Setting::UpdateTime,
                width,
                help(Pair::Time(0), t::UPDATE_TIME_HELP.get().to_owned()),
                time,
                false,
            ),
            self.row(
                Setting::UpdateBattery,
                width,
                help(Pair::MinBattery(0), t::UPDATE_BATTERY_HELP.get().to_owned()),
                battery,
                false,
            ),
            self.row(
                Setting::UpdateQuiet,
                width,
                t::update_quiet_help(settings.min_battery),
                space().into(),
                false,
            ),
        ];
        self.card(Some(t::UPDATE_SETTINGS_CARD.get()), rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updates::parse_state;

    #[test]
    fn the_head_says_the_state_and_offers_what_can_be_done() {
        let settings = Settings::default();
        let head_of = |state: &str| head(&settings, Some(&parse_state(state)), None);
        let up = head_of("result=up-to-date\navailable=0\n");
        assert_eq!(up.title, t::UPDATE_UP_TO_DATE.get());
        assert!(up.check && !up.install && !up.restart);
        let available = head_of("result=available\navailable=3\n");
        assert_eq!(available.title, t::updates_available(3));
        assert!(available.install);
        assert_eq!(available.help, t::update_auto_help(3 * 60));
        let waiting = head_of("result=waiting\navailable=2\nreason=on battery at 12 %\n");
        assert_eq!(waiting.help, t::UPDATE_WAITING_BATTERY.get());
        let game = head_of("result=waiting\navailable=2\nreason=gamescope is running\n");
        assert_eq!(game.help, t::UPDATE_WAITING_GAME.get());
        let restart = head_of("result=installed\nrestart=yes\n");
        assert_eq!(restart.title, t::UPDATE_RESTART.get());
        assert!(restart.restart && !restart.install);
        let held = head_of("result=held\navailable=4\n");
        assert!(!held.install, "installing would be held again");
        let mut running = parse_state("result=available\navailable=3\n");
        running.step = Some(Step::Snapshot);
        let snapshot = head(&settings, Some(&running), None);
        assert_eq!(snapshot.title, t::UPDATE_INSTALLING.get());
        assert_eq!(snapshot.help, t::update_step(3, 7, t::STEP_SNAPSHOT.get()));
        assert!(!snapshot.check && !snapshot.install && snapshot.progress == Some(37));
        let checking = head(&settings, None, Some(Action::Check));
        assert_eq!(checking.title, t::UPDATE_CHECKING.get());
        assert!(!checking.check);
        let never = head(&settings, None, None);
        assert_eq!(never.title, t::UPDATE_NEVER_CHECKED.get());
    }
}
