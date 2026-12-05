//! The « Éclairage du clavier » page (lot H-10): the colour of the light, then for each lit
//! device its effect and its strength. Shown in the sidebar only when `keylight::detect` found a
//! device (`App::pages`); the colour applies to every device, as the effect's colour.

use iced::widget::{Row, column};
use iced::{Alignment, Element};
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, KEYLIGHT_SWATCHES, texts as t};

use crate::app::{App, Message};
use crate::keylight::{Msg, Strength};
use crate::search::Setting;

/// An effect in a dropdown: its name, equal to another by its place.
#[derive(Debug, Clone)]
struct Choice {
    index: usize,
    label: String,
}

impl PartialEq for Choice {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// The four strengths, as a percentage for a device that takes one.
const PERCENTS: [u8; 4] = [0, 33, 66, 100];

impl App {
    pub(crate) fn keylight_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let light = &self.keylight;
        if light.devices.is_empty() {
            return vec![self.card(None, vec![ui::description(t::KEYLIGHT_NONE).into()])];
        }
        let dots = KEYLIGHT_SWATCHES.iter().fold(
            Row::new()
                .spacing(cr::SWATCH_GAP)
                .align_y(Alignment::Center),
            |row, colour| {
                let pick = Message::KeyLight(Msg::Colour(*colour));
                row.push(ui::colour_swatch(
                    *colour,
                    *colour == light.colour,
                    Some(pick),
                ))
            },
        );
        let hue = ui::slider(light.hue, Some(|v| Message::KeyLight(Msg::Hue(v))));
        let picker = column![dots, ui::description(t::KEYLIGHT_HUE), hue].spacing(cr::SWATCH_GAP);
        let help = match light.refused {
            true => t::KEYLIGHT_REFUSED.get(),
            false => t::KEYLIGHT_COLOUR_HELP.get(),
        };
        let colour = self.row(Setting::KeyLightColour, width, help, picker.into(), true);
        let mut cards = vec![self.card(Some(t::KEYLIGHT_COLOUR_CARD.get()), vec![colour])];

        for (at, device) in light.devices.iter().enumerate() {
            let choices: Vec<Choice> = device
                .effects
                .iter()
                .enumerate()
                .map(|(index, effect)| Choice {
                    index,
                    label: effect.label.clone(),
                })
                .collect();
            let chosen = device.effect.and_then(|i| choices.get(i).cloned());
            let effect = self.dropdown(
                choices,
                chosen,
                move |choice| Message::KeyLight(Msg::Effect(at, choice.index)),
                cr::CONTROL_WIDTH,
            );
            let effect = self.row(
                Setting::KeyLightEffect,
                width,
                t::KEYLIGHT_EFFECT_HELP.get(),
                effect,
                false,
            );
            // Four steps for a keyboard of asusctl, the nearest of four percentages for the
            // others.
            let step = match device.strength {
                Strength::Steps(step) => usize::from(step),
                Strength::Percent(percent) => PERCENTS
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, p)| p.abs_diff(percent))
                    .map_or(3, |(i, _)| i),
            };
            let labels = [
                t::KEYLIGHT_OFF,
                t::KEYLIGHT_LOW,
                t::KEYLIGHT_MEDIUM,
                t::KEYLIGHT_HIGH,
            ];
            let choices: Vec<_> = labels
                .iter()
                .enumerate()
                .map(|(i, label)| {
                    let value = match device.strength {
                        Strength::Steps(_) => i as u8,
                        Strength::Percent(_) => PERCENTS[i],
                    };
                    let pick = Message::KeyLight(Msg::Strength(at, value));
                    (label.get(), i == step, Some(pick))
                })
                .collect();
            let strength = self.row(
                Setting::KeyLightBrightness,
                width,
                t::KEYLIGHT_BRIGHTNESS_HELP.get(),
                ui::segmented(choices),
                true,
            );
            cards.push(self.card(Some(device.name.as_str()), vec![effect, strength]));
        }
        cards
    }
}
