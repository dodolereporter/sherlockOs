//! The « Mises à jour » page (lot D-26k): what `sherlockos-update` found or did and when it last
//! checked, with « Rechercher des mises à jour », « Installer maintenant » and « Redémarrer »; the
//! snapshot to go back to (`updates.rs`).

use iced::widget::{Row, column, container, row, space};
use iced::{Alignment, Element, Length};
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};
use sherlock_ui::{color, metrics, typography};

use crate::app::{App, Message};
use crate::search::Setting;
use crate::updates::{Action, Mode, Msg, Outcome, Settings, Status, Wait};

/// What the head of the page says, and the buttons it offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Head {
    pub title: String,
    pub help: String,
    pub check: bool,
    pub install: bool,
    pub restart: bool,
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
    };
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

/// When the state was last written, as a listing says it.
fn checked(status: Option<&Status>) -> Option<String> {
    let when = crate::updates::local(status?.checked?)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let now = crate::updates::local(now).unwrap_or(when);
    Some(sherlock_ui::texts::short_date(when, now))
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
        if let Some(number) = status.and_then(|s| s.snapshot) {
            let value = ui::body(t::snapshot_number(number));
            let help = t::SNAPSHOT_HELP.get();
            let row = self.row(Setting::Snapshot, width, help, value.into(), false);
            cards.push(self.card(Some(t::BACK_CARD.get()), vec![row]));
        }
        cards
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
        let text = column![
            ui::body(head.title)
                .size(typography::CARD_TITLE_SIZE)
                .font(typography::UI_SEMIBOLD),
            ui::body(lines.join("\n"))
                .size(typography::SMALL_SIZE)
                .color(color::palette().text_secondary),
        ]
        .spacing(metrics::GAP_TIGHT)
        .width(Length::Fill);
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
        let line: Element<'_, Message> = match width < cr::STACK_WIDTH {
            true => column![text, buttons].spacing(metrics::GAP_ICON).into(),
            false => row![text, buttons]
                .spacing(metrics::GAP_ROW)
                .align_y(Alignment::Center)
                .into(),
        };
        let line =
            row![space().height(metrics::SETTING_ROW_HEIGHT), line].align_y(Alignment::Center);
        let head = container(line)
            .id(crate::scroll::row(Setting::UpdateStatus))
            .width(Length::Fill);
        self.card(None, vec![head.into()])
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
        let checking = head(&settings, None, Some(Action::Check));
        assert_eq!(checking.title, t::UPDATE_CHECKING.get());
        assert!(!checking.check);
        let never = head(&settings, None, None);
        assert_eq!(never.title, t::UPDATE_NEVER_CHECKED.get());
    }
}
