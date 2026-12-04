//! The « Énergie » page (lot D-32): the battery and its health, the brightness and when the
//! screens go off (`power.conf`), the energy profile of power-profiles-daemon. A machine without
//! a battery or a backlight shows neither.

use iced::Element;
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};
use system_services::battery::State;
use system_services::power::Profile;

use crate::app::{App, Change, Delay, Message, delays};
use crate::energy::{CHARGE_LIMITS, Msg};
use crate::search::Setting;
use crate::settings::File;

impl App {
    pub(crate) fn energy_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let read = self.energy.read.as_ref();
        let mut cards = Vec::new();
        if let Some(battery) = read.and_then(|r| r.battery.as_ref()) {
            let state = match battery.state {
                State::Charging => t::BATTERY_CHARGING,
                State::Discharging => t::BATTERY_DISCHARGING,
                State::Full => t::BATTERY_FULL,
                State::Idle => t::BATTERY_IDLE,
            };
            let level = ui::body(t::threshold(battery.percent));
            let mut rows = vec![self.row(
                Setting::BatteryLevel,
                width,
                state.get(),
                level.into(),
                false,
            )];
            if let Some(health) = battery.health {
                let help = match battery.cycles {
                    Some(cycles) => t::battery_cycles(cycles),
                    None => t::BATTERY_HEALTH_HELP.get().to_owned(),
                };
                let value = ui::body(t::threshold(health));
                rows.push(self.row(Setting::BatteryHealth, width, help, value.into(), false));
            }
            if let Some(limit) = read.and_then(|r| r.charge_limit) {
                let labels = [t::CHARGE_LIMIT_60, t::CHARGE_LIMIT_80, t::CHARGE_LIMIT_100];
                let choices: Vec<_> = CHARGE_LIMITS
                    .into_iter()
                    .zip(labels)
                    .map(|(value, label)| {
                        let pick = Message::Energy(Msg::ChargeLimit(value));
                        (label, limit == value, Some(pick))
                    })
                    .collect();
                let help = match self.energy.charge_limit_refused {
                    true => t::CHARGE_LIMIT_REFUSED.get().to_owned(),
                    false if CHARGE_LIMITS.contains(&limit) => {
                        t::CHARGE_LIMIT_HELP.get().to_owned()
                    }
                    false => t::charge_limit_other(limit),
                };
                let control = ui::segmented(choices);
                rows.push(self.row(Setting::ChargeLimit, width, help, control, true));
            }
            cards.push(self.card(Some(t::BATTERY_CARD.get()), rows));
        }

        let mut screen = Vec::new();
        if read.is_some_and(|r| r.backlight.is_some()) {
            let slider = ui::slider(
                self.energy.brightness,
                Some(|v| Message::Energy(Msg::Brightness(v))),
            );
            let help = match self.energy.brightness_refused {
                true => t::BRIGHTNESS_REFUSED.get(),
                false => t::BRIGHTNESS_HELP.get(),
            };
            screen.push(self.row(Setting::Brightness, width, help, slider, true));
        }
        let minutes = self.settings.power.screen_off_minutes;
        let menu = match self.can_change(File::Power) {
            true => self.dropdown(
                delays(minutes),
                Some(Delay(minutes)),
                |delay| Message::Set(Change::ScreenOff(delay)),
                cr::DELAY_WIDTH,
            ),
            false => ui::description(Delay(minutes).to_string()).into(),
        };
        screen.push(self.row(
            Setting::ScreenOff,
            width,
            t::SCREEN_OFF_HELP.get(),
            menu,
            false,
        ));
        cards.push(self.card(Some(t::SCREEN_CARD.get()), screen));

        let profiles = read.map(|r| &r.profiles);
        let (control, help): (Element<'_, Message>, &str) = match profiles {
            Some(Ok(power)) => {
                let choices = [
                    (t::PROFILE_SAVER, Profile::Saver),
                    (t::PROFILE_BALANCED, Profile::Balanced),
                    (t::PROFILE_PERFORMANCE, Profile::Performance),
                ]
                .map(|(label, profile)| {
                    let offered = power.available.contains(&profile);
                    let pick = offered.then_some(Message::Energy(Msg::Profile(profile)));
                    (label, power.active == Some(profile), pick)
                });
                let help = match self.energy.profile_refused {
                    true => t::PROFILE_REFUSED.get(),
                    false => t::POWER_PROFILE_HELP.get(),
                };
                (ui::segmented(choices.to_vec()), help)
            }
            Some(Err(_)) => (
                ui::description(t::PROFILE_ABSENT).into(),
                t::POWER_PROFILE_HELP.get(),
            ),
            None => (
                ui::description(t::ENERGY_LOADING).into(),
                t::POWER_PROFILE_HELP.get(),
            ),
        };
        let wide = matches!(profiles, Some(Ok(_)));
        let row = self.row(Setting::PowerProfile, width, help, control, wide);
        cards.push(self.card(Some(t::PROFILE_CARD.get()), vec![row]));
        cards
    }
}
