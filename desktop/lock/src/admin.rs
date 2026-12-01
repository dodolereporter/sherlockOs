//! An administrator's password before a power off or a restart while other people's sessions
//! are open (ADR 0056 amended, lot D-24r), on the lock screen and the login screen, which no
//! polkit agent can draw over. logind says it wants one (`CanPowerOff`: `challenge`); the form
//! warns that the other sessions will close without saving, and asks the password, which goes to
//! `system_services::admin`: polkit and PAM check it, never this code. The tests use a fake.

use iced::widget::{button, column, container, row, text, text_input};
use iced::{Alignment, Background, Border, Color as IcedColor, Element, Length, Padding};
use sherlock_ui::component;
use sherlock_ui::icon::Icon;
use sherlock_ui::lock::screen::{self as ui, Colors};
use sherlock_ui::typography;
use system_services::admin::{self, Helper, Leave};
use system_services::secret::Secret;

use crate::machine::Machine;
use crate::view::{color_of, fade};

/// Why the administrator's password did not power off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// polkit said no: a wrong password, or not an administrator's.
    Wrong,
    /// polkit, logind or the helper could not be reached.
    Unavailable,
}

/// logind and polkit: `Logind`, or a fake in the tests.
pub trait Admin: Send + Sync + 'static {
    /// logind wants an administrator's password to do `machine`: other sessions are open.
    fn needed(&self, machine: Machine) -> bool;
    /// Does `machine` with an administrator's `password`.
    fn leave(&self, machine: Machine, password: Secret) -> Result<(), Refused>;
}

/// The system bus. `preferred`: the screen's own user, asked first when an administrator.
#[derive(Debug, Clone, Copy, Default)]
pub struct Logind {
    pub preferred: Option<u32>,
}

fn leave(machine: Machine) -> Option<Leave> {
    match machine {
        Machine::PowerOff => Some(Leave::PowerOff),
        Machine::Reboot => Some(Leave::Reboot),
        Machine::Sleep => None,
    }
}

impl Admin for Logind {
    fn needed(&self, machine: Machine) -> bool {
        let Some(leave) = leave(machine) else {
            return false;
        };
        let answer = admin::system().and_then(|bus| admin::can(&bus, leave));
        match answer {
            Ok(answer) => answer == "challenge",
            Err(problem) => {
                tracing::warn!(%problem, "logind: can the machine stop?");
                false
            }
        }
    }

    fn leave(&self, machine: Machine, password: Secret) -> Result<(), Refused> {
        let leave = leave(machine).ok_or(Refused::Unavailable)?;
        let bus = admin::system().map_err(|_| Refused::Unavailable)?;
        match admin::leave_as_admin(&bus, leave, password, self.preferred, Helper::system()) {
            Ok(()) => Ok(()),
            Err(system_services::Problem::Refused(reason)) => {
                tracing::warn!(reason, "the administrator's password was refused");
                Err(Refused::Wrong)
            }
            Err(problem) => {
                tracing::warn!(%problem, "the machine could not stop");
                Err(Refused::Unavailable)
            }
        }
    }
}

/// What the form says to its screen.
#[derive(Debug, Clone)]
pub enum Message {
    Typed(Secret),
    Submit,
    Cancel,
    Done(Result<(), Refused>),
}

/// What the screen does next.
#[derive(Debug)]
pub enum Effect {
    None,
    /// Asks `Admin::leave` on a thread of its own, and hands back `Done`.
    Leave(Machine, Secret),
    /// The form goes; the screen's own field takes the keyboard.
    Close,
    /// The machine stops: the screen leaves as for any power off, without running it again.
    Departed(Machine),
}

/// Where the password stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Typing,
    Checking,
    Refused(Refused),
}

/// The id of its field.
pub fn field() -> iced::widget::Id {
    iced::widget::Id::new("admin-password")
}

/// The form, for `machine`.
#[derive(Debug)]
pub struct Form {
    machine: Machine,
    password: Secret,
    stage: Stage,
}

impl Form {
    pub fn new(machine: Machine) -> Self {
        Self {
            machine,
            password: Secret::default(),
            stage: Stage::Typing,
        }
    }

    pub fn machine(&self) -> Machine {
        self.machine
    }

    pub fn checking(&self) -> bool {
        self.stage == Stage::Checking
    }

    pub fn refused(&self) -> Option<Refused> {
        match self.stage {
            Stage::Refused(refused) => Some(refused),
            _ => None,
        }
    }

    pub fn update(&mut self, message: Message) -> Effect {
        match message {
            Message::Typed(typed) if !self.checking() => {
                // The field holds masks only while hidden (lot D-25m): the edit lands here.
                let shown = Secret::new(crate::app::masks(self.password.as_str().chars().count()));
                self.password = crate::app::edited(&self.password, &shown, typed.as_str());
                self.stage = Stage::Typing;
                Effect::None
            }
            Message::Submit if !self.checking() && !self.password.is_empty() => {
                self.stage = Stage::Checking;
                Effect::Leave(self.machine, std::mem::take(&mut self.password))
            }
            Message::Cancel if !self.checking() => Effect::Close,
            Message::Done(Ok(())) => Effect::Departed(self.machine),
            Message::Done(Err(refused)) => {
                self.stage = Stage::Refused(refused);
                Effect::None
            }
            _ => Effect::None,
        }
    }

    /// The warning, the pill with the field and the arrow (a spinner while polkit checks), why
    /// it was refused, and « Annuler »; `presence` opaque.
    pub fn view<'a, M: Clone + 'a>(
        &'a self,
        colors: &Colors,
        presence: f32,
        spinner: Element<'a, M>,
        map: fn(Message) -> M,
    ) -> Element<'a, M> {
        let warning = match self.machine {
            Machine::Reboot => ui::ADMIN_REBOOT.get(),
            _ => ui::ADMIN_POWER_OFF.get(),
        };
        let tint = fade(colors.text, presence);
        let content: Element<'a, M> = match self.stage {
            Stage::Checking => spinner,
            _ => {
                let placeholder = fade(colors.placeholder, presence);
                let masks = crate::app::masks(self.password.as_str().chars().count());
                let input = text_input(ui::ADMIN_PASSWORD.get(), &masks)
                    .id(field())
                    .secure(true)
                    .on_input(move |typed| map(Message::Typed(Secret::new(typed))))
                    .on_submit(map(Message::Submit))
                    .size(ui::FIELD_TEXT_SIZE)
                    .padding(Padding::default().left(ui::FIELD_RADIUS - 4.0))
                    .style(move |_, _| text_input::Style {
                        background: Background::Color(IcedColor::TRANSPARENT),
                        border: Border::default(),
                        icon: placeholder,
                        placeholder,
                        value: tint,
                        selection: placeholder,
                    });
                let arrow = button(
                    container(component::icon(
                        Icon::ArrowRight,
                        ui::FIELD_ICON,
                        color_of(tint),
                    ))
                    .center(ui::FIELD_BUTTON),
                )
                .on_press(map(Message::Submit))
                .padding(0)
                .style(|_, _| button::Style::default());
                row![input.width(Length::Fill), arrow]
                    .align_y(Alignment::Center)
                    .padding(Padding::default().right(4.0))
                    .into()
            }
        };
        let (fill, edge) = (
            fade(colors.field, presence),
            fade(colors.field_border, presence),
        );
        let pill = container(content)
            .width(ui::FIELD_WIDTH)
            .height(ui::FIELD_HEIGHT)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border::default()
                    .rounded(ui::FIELD_RADIUS)
                    .width(1.0)
                    .color(edge),
                ..container::Style::default()
            });
        let refusal = match self.stage {
            Stage::Refused(Refused::Wrong) => ui::ADMIN_WRONG.get(),
            Stage::Refused(Refused::Unavailable) => ui::ADMIN_FAILED.get(),
            _ => "",
        };
        let (rest, hover) = (
            fade(colors.secondary, presence),
            fade(colors.text, presence),
        );
        let cancel = button(text(ui::ADMIN_CANCEL.get()).size(ui::HINT_SIZE))
            .on_press(map(Message::Cancel))
            .padding(0)
            .style(move |_, status| button::Style {
                text_color: match status {
                    button::Status::Hovered | button::Status::Pressed => hover,
                    _ => rest,
                },
                ..button::Style::default()
            });
        column![
            text(warning)
                .size(ui::HINT_SIZE)
                .width(ui::ADMIN_WIDTH)
                .align_x(Alignment::Center)
                .color(fade(colors.warning, presence)),
            pill,
            text(refusal)
                .size(ui::HINT_SIZE)
                .height(ui::HINT_SIZE * typography::LINE_HEIGHT)
                .color(fade(colors.error, presence)),
            cancel,
        ]
        .spacing(ui::ADMIN_GAP)
        .align_x(Alignment::Center)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_goes_once_and_a_refusal_comes_back() {
        let mut form = Form::new(Machine::PowerOff);
        assert!(
            matches!(form.update(Message::Submit), Effect::None),
            "nothing typed"
        );
        let _ = form.update(Message::Typed(Secret::new("ad".into())));
        let masks = crate::app::masks(2);
        let _ = form.update(Message::Typed(Secret::new(format!("{masks}m"))));
        let Effect::Leave(machine, password) = form.update(Message::Submit) else {
            panic!("the password goes");
        };
        assert_eq!((machine, password.as_str()), (Machine::PowerOff, "adm"));
        assert!(form.checking());
        assert!(
            matches!(form.update(Message::Cancel), Effect::None),
            "not while checking"
        );
        let _ = form.update(Message::Done(Err(Refused::Wrong)));
        assert_eq!(form.refused(), Some(Refused::Wrong));
        assert!(matches!(form.update(Message::Cancel), Effect::Close));
        assert!(matches!(
            form.update(Message::Done(Ok(()))),
            Effect::Departed(Machine::PowerOff)
        ));
    }
}
