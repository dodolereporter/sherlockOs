//! The « Sécurité » page (ADR 0059): Secure Boot's state and « Activer », the firmware's
//! settings to reach Setup Mode or to turn it on; the disk unlocked by the TPM2, sealed with its
//! password or taken off; a reminder of the recovery key (`security.rs`).

use iced::Element;
use iced::widget::{column, row};
use sherlock_ui::component as ui;
use sherlock_ui::control_room::texts as t;
use sherlock_ui::{color, metrics, typography};

use crate::app::{App, Message};
use crate::search::Setting;
use crate::security::{Action, Msg, Outcome, SecureBoot, Status};
use crate::view::{busy_line, error_line};

/// What the Secure Boot row says and offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Boot {
    /// On with this machine's keys: nothing to do.
    Ours,
    /// On with other keys (the maker's): Setup Mode first, from the firmware.
    Others,
    /// Off, the firmware in Setup Mode: « Activer ».
    Ready,
    /// Off, the firmware with keys: Setup Mode first, from the firmware.
    Locked,
    /// Our keys enrolled, Secure Boot still off: turned on in the firmware.
    TurnOn,
    Unsupported,
}

pub(crate) fn boot(status: &Status) -> Boot {
    match (status.secure_boot, status.chain && status.keys_enrolled) {
        (SecureBoot::Unsupported, _) => Boot::Unsupported,
        (SecureBoot::On, true) => Boot::Ours,
        (SecureBoot::On, false) => Boot::Others,
        (SecureBoot::Off, true) => Boot::TurnOn,
        (SecureBoot::Off, false) if status.setup_mode => Boot::Ready,
        (SecureBoot::Off, false) => Boot::Locked,
    }
}

/// What the TPM row says and offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tpm {
    /// The disk opens with the TPM: « Retirer ».
    Sealed,
    /// The password and « Déverrouiller ».
    Ready,
    /// Secure Boot with this machine's keys first.
    NeedsSecureBoot,
    NoChip,
}

pub(crate) fn tpm(status: &Status) -> Tpm {
    match () {
        () if status.token => Tpm::Sealed,
        () if !status.tpm2 => Tpm::NoChip,
        () if !status.ours() => Tpm::NeedsSecureBoot,
        () => Tpm::Ready,
    }
}

fn security(message: Msg) -> Message {
    Message::Security(message)
}

impl App {
    pub(crate) fn security_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let view = &self.security;
        let Some(status) = &view.status else {
            let loading = ui::description(t::SECURITY_LOADING);
            return vec![self.card(None, vec![loading.into()])];
        };
        let idle = view.running.is_none();
        let ask = |action| idle.then_some(security(Msg::Ask(action)));

        let (value, help, control): (&str, String, Option<Element<'_, Message>>) =
            match boot(status) {
                Boot::Ours => (
                    t::SECURE_BOOT_OURS.get(),
                    t::SECURE_BOOT_OURS_HELP.get().into(),
                    None,
                ),
                Boot::Others => (
                    t::SECURE_BOOT_OTHERS.get(),
                    t::SECURE_BOOT_SETUP_MODE_HELP.get().into(),
                    Some(
                        ui::secondary_button(t::OPEN_FIRMWARE.get(), ask(Action::Firmware)).into(),
                    ),
                ),
                Boot::Ready => {
                    let (label, help) = match view.armed {
                        true => (t::CONFIRM_SECURE_BOOT, t::SECURE_BOOT_CONFIRM_HELP),
                        false => (t::TURN_ON, t::SECURE_BOOT_READY_HELP),
                    };
                    let button = ui::primary_button(label.get(), ask(Action::SetUp));
                    (
                        t::SECURE_BOOT_OFF.get(),
                        help.get().into(),
                        Some(button.into()),
                    )
                }
                Boot::Locked => (
                    t::SECURE_BOOT_OFF.get(),
                    t::SECURE_BOOT_SETUP_MODE_HELP.get().into(),
                    Some(
                        ui::secondary_button(t::OPEN_FIRMWARE.get(), ask(Action::Firmware)).into(),
                    ),
                ),
                Boot::TurnOn => (
                    t::SECURE_BOOT_OFF.get(),
                    t::SECURE_BOOT_TURN_ON_HELP.get().into(),
                    Some(
                        ui::secondary_button(t::OPEN_FIRMWARE.get(), ask(Action::Firmware)).into(),
                    ),
                ),
                Boot::Unsupported => (
                    t::SECURE_BOOT_UNSUPPORTED.get(),
                    t::SECURE_BOOT_UNSUPPORTED_HELP.get().into(),
                    None,
                ),
            };
        let state = ui::body(value).font(typography::UI_MEDIUM);
        let control: Element<'_, Message> = match control {
            Some(button) => row![state, button]
                .spacing(metrics::GAP_ROW)
                .align_y(iced::Alignment::Center)
                .into(),
            None => state.into(),
        };
        let mut boot_rows = vec![self.row(Setting::SecureBoot, width, help, control, false)];
        if let Some(line) = self.security_outcome(&[Action::SetUp, Action::Firmware]) {
            boot_rows.push(line);
        }
        let mut cards = vec![self.card(Some(t::SECURE_BOOT_CARD.get()), boot_rows)];

        // The TPM matters to an encrypted disk only.
        if status.encrypted {
            let mut rows = Vec::new();
            let (value, help) = match tpm(status) {
                Tpm::Sealed => (t::TPM_SEALED, t::TPM_SEALED_HELP),
                Tpm::Ready => (t::TPM_PASSWORD_ASKED, t::TPM_READY_HELP),
                Tpm::NeedsSecureBoot => (t::TPM_PASSWORD_ASKED, t::TPM_NEEDS_SECURE_BOOT_HELP),
                Tpm::NoChip => (t::TPM_PASSWORD_ASKED, t::TPM_NO_CHIP_HELP),
            };
            let state = ui::body(value.get()).font(typography::UI_MEDIUM);
            let control: Element<'_, Message> = match tpm(status) {
                Tpm::Sealed => row![
                    state,
                    ui::danger_button(t::REMOVE.get(), ask(Action::Unseal))
                ]
                .spacing(metrics::GAP_ROW)
                .align_y(iced::Alignment::Center)
                .into(),
                _ => state.into(),
            };
            rows.push(self.row(Setting::TpmUnlock, width, help.get(), control, false));
            if tpm(status) == Tpm::Ready {
                let field = ui::text_field(
                    t::DISK_PASSWORD.get(),
                    &self.security.password,
                    idle.then_some(|s| security(Msg::Password(s))),
                )
                .secure(true)
                .on_submit(security(Msg::Ask(Action::Seal)));
                let can = idle && !self.security.password.is_empty();
                let seal = ui::primary_button(
                    t::UNLOCK_WITH_TPM.get(),
                    can.then_some(security(Msg::Ask(Action::Seal))),
                );
                rows.push(
                    row![field, seal]
                        .spacing(metrics::GAP_ROW)
                        .align_y(iced::Alignment::Center)
                        .into(),
                );
            }
            if let Some(line) = self.security_outcome(&[Action::Seal, Action::Unseal]) {
                rows.push(line);
            }
            let reminder = ui::body(t::RECOVERY_KEY_HELP.get())
                .size(typography::SMALL_SIZE)
                .color(color::palette().text_secondary);
            rows.push(column![reminder].into());
            cards.push(self.card(Some(t::TPM_CARD.get()), rows));
        }
        cards
    }

    /// What the last of these actions gave, or that it runs.
    fn security_outcome(&self, actions: &[Action]) -> Option<Element<'_, Message>> {
        let view = &self.security;
        let last_failed = matches!(view.last, Some((_, Outcome::Refused | Outcome::Failed)));
        let text = match (view.running, view.last) {
            (Some(action), _) if actions.contains(&action) => {
                return Some(busy_line(t::SECURITY_RUNNING.get()));
            }
            (None, Some((action, outcome))) if actions.contains(&action) => match outcome {
                Outcome::Done => match action {
                    Action::SetUp => t::SECURE_BOOT_DONE.get(),
                    Action::Seal => t::TPM_DONE.get(),
                    Action::Unseal => t::TPM_REMOVED.get(),
                    Action::Firmware => return None,
                },
                Outcome::Refused => t::SECURITY_REFUSED.get(),
                Outcome::Failed => match action {
                    Action::Seal => t::TPM_FAILED.get(),
                    _ => t::SECURITY_FAILED.get(),
                },
            },
            _ => return None,
        };
        Some(match last_failed {
            true => error_line(text),
            false => ui::description(text).into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(text: &str) -> Status {
        crate::security::parse(text)
    }

    #[test]
    fn the_secure_boot_row_follows_the_firmware_and_the_keys() {
        assert_eq!(
            boot(&status("secure_boot=on\nchain=yes\nkeys_enrolled=yes")),
            Boot::Ours
        );
        assert_eq!(boot(&status("secure_boot=on\nchain=no")), Boot::Others);
        assert_eq!(
            boot(&status("secure_boot=off\nsetup_mode=yes")),
            Boot::Ready
        );
        assert_eq!(
            boot(&status("secure_boot=off\nsetup_mode=no")),
            Boot::Locked
        );
        assert_eq!(
            boot(&status("secure_boot=off\nchain=yes\nkeys_enrolled=yes")),
            Boot::TurnOn
        );
        assert_eq!(boot(&status("secure_boot=unsupported")), Boot::Unsupported);
    }

    #[test]
    fn the_tpm_is_offered_once_secure_boot_is_ours() {
        let ours = "secure_boot=on\nchain=yes\nkeys_enrolled=yes\nencrypted=yes\n";
        assert_eq!(tpm(&status(&format!("{ours}tpm2=yes"))), Tpm::Ready);
        assert_eq!(tpm(&status(&format!("{ours}tpm2=no"))), Tpm::NoChip);
        assert_eq!(
            tpm(&status(&format!("{ours}tpm2=yes\ntpm2_token=yes"))),
            Tpm::Sealed
        );
        assert_eq!(
            tpm(&status("secure_boot=off\ntpm2=yes\nencrypted=yes")),
            Tpm::NeedsSecureBoot
        );
    }
}
