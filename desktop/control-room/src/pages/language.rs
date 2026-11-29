//! The « Langue et région » page (lot I-07, ADR 0047): the language of the applications, the
//! region of the formats, the keyboard layouts in their order, and the time zone. The
//! language and the region go to `~/.config/locale.conf`, the layouts to `keyboard.conf`, the
//! zone to the system (`timedated`), shown by its city, country and offset. No keyboard
//! shortcut switches the layouts: the bar's menu does, with a click.

use iced::widget::{Column, row, space};
use iced::{Alignment, Element, Length};
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};
use sherlock_ui::i18n::Region;
use sherlock_ui::icon::Icon;
use sherlock_ui::{color, metrics};

use crate::app::{
    AddPick, App, Change, LanguagePick, Message, Pick, RegionPick, ZoneChoice, keyboards,
    known_layout,
};
use crate::search::Setting;
use crate::settings::File;

impl App {
    pub(crate) fn language(&self, width: f32) -> Vec<Element<'_, Message>> {
        let locale = &self.settings.locale;
        let pick = |table: &[(&str, sherlock_ui::i18n::Tr)], value: &Option<String>| match value {
            None => Pick::System,
            Some(v) => table
                .iter()
                .position(|(l, _)| l == v)
                .map_or(Pick::System, Pick::Known),
        };
        let language = pick(&cr::LANGUAGES, &locale.language);
        let region = pick(&cr::REGIONS, &locale.region);
        let picks = |n: usize| {
            std::iter::once(Pick::System)
                .chain((0..n).map(Pick::Known))
                .collect::<Vec<_>>()
        };
        let can_locale = self.can_change(File::Locale);
        let language_menu: Element<'_, Message> = if can_locale {
            self.dropdown(
                picks(cr::LANGUAGES.len())
                    .into_iter()
                    .map(LanguagePick)
                    .collect(),
                Some(LanguagePick(language)),
                |p| Message::Set(Change::InterfaceLanguage(p.0)),
                cr::CONTROL_WIDTH,
            )
        } else {
            ui::description(LanguagePick(language).to_string()).into()
        };
        let region_menu: Element<'_, Message> = if can_locale {
            self.dropdown(
                picks(cr::REGIONS.len())
                    .into_iter()
                    .map(RegionPick)
                    .collect(),
                Some(RegionPick(region)),
                |p| Message::Set(Change::Region(p.0)),
                cr::CONTROL_WIDTH,
            )
        } else {
            ui::description(RegionPick(region).to_string()).into()
        };
        let region_menu = Column::new()
            .push(region_menu)
            .push(ui::description(region_example(locale.region.as_deref())))
            .spacing(metrics::GAP_TIGHT)
            .into();
        vec![
            self.card(
                Some(t::LANGUAGE_CARD.get()),
                vec![self.row(
                    Setting::InterfaceLanguage,
                    width,
                    t::INTERFACE_LANGUAGE_HELP.get(),
                    language_menu,
                    true,
                )],
            ),
            self.card(
                Some(t::FORMATS_CARD.get()),
                vec![self.row(
                    Setting::Region,
                    width,
                    t::REGION_HELP.get(),
                    region_menu,
                    true,
                )],
            ),
            self.card(Some(t::KEYBOARDS_CARD.get()), self.keyboard_rows(width)),
            self.card(Some(t::TIME_ZONE_CARD.get()), self.zone_rows(width)),
        ]
    }

    /// The layouts in their order, each with its buttons, then the menu that adds one.
    fn keyboard_rows(&self, width: f32) -> Vec<Element<'_, Message>> {
        let list = keyboards(&self.settings.keyboard);
        let can = self.can_change(File::Keyboard);
        let mut rows = vec![self.row(
            Setting::Keyboards,
            width,
            t::KEYBOARDS_HELP.get(),
            space().into(),
            false,
        )];
        for (at, (layout, variant)) in list.iter().enumerate() {
            let name = known_layout(layout, variant).map_or_else(
                || t::OTHER_LAYOUT.get().to_owned(),
                |i| cr::KEYBOARD_LAYOUTS[i].2.get().to_owned(),
            );
            let button = |icon, label: sherlock_ui::i18n::Tr, change: Option<Change>| {
                ui::icon_button(icon, label.get(), change.filter(|_| can).map(Message::Set))
            };
            let up = (at > 0).then_some(Change::MoveKeyboard(at, true));
            let down = (at + 1 < list.len()).then_some(Change::MoveKeyboard(at, false));
            let line = row![
                ui::ellipsis(name)
                    .color(color::palette().text_primary)
                    .width(Length::Fill),
                button(Icon::SortUp, t::MOVE_UP, up),
                button(Icon::SortDown, t::MOVE_DOWN, down),
                button(Icon::Close, t::REMOVE, Some(Change::RemoveKeyboard(at))),
            ]
            .spacing(metrics::GAP_TIGHT)
            .align_y(Alignment::Center);
            rows.push(
                iced::widget::container(line)
                    .padding([metrics::GAP_TIGHT, 0.0])
                    .into(),
            );
        }
        let offered: Vec<AddPick> = (0..cr::KEYBOARD_LAYOUTS.len())
            .filter(|i| {
                let (l, v, _) = cr::KEYBOARD_LAYOUTS[*i];
                !list.iter().any(|(a, b)| a == l && b == v)
            })
            .map(|i| AddPick(Some(i)))
            .collect();
        if can && list.len() < cr::MAX_KEYBOARDS && !offered.is_empty() {
            let add = self.dropdown(
                offered,
                Some(AddPick(None)),
                |p| match p.0 {
                    Some(i) => Message::Set(Change::AddKeyboard(i)),
                    None => Message::Set(Change::RemoveKeyboard(usize::MAX)),
                },
                cr::CONTROL_WIDTH,
            );
            rows.push(row![space().width(Length::Fill), add].into());
        }
        rows
    }

    /// The menu of the zones, found by a city or a country typed above it (lot I-07). No
    /// switch for an automatic zone: no service follows the computer's location yet.
    fn zone_rows(&self, width: f32) -> Vec<Element<'_, Message>> {
        let current = self.zone.as_deref().map(|zone| {
            self.zones
                .iter()
                .find(|choice| choice.zone == zone)
                .cloned()
                .unwrap_or_else(|| ZoneChoice::new(zone, &[], None))
        });
        let zone: Element<'_, Message> = if self.zones.len() <= 1 {
            ui::description(current.map(|c| c.label).unwrap_or_default()).into()
        } else {
            let mut found: Vec<ZoneChoice> = self
                .zones
                .iter()
                .filter(|choice| choice.matches(&self.zone_filter))
                .cloned()
                .collect();
            if let Some(current) = &current
                && !found.contains(current)
            {
                found.insert(0, current.clone());
            }
            let menu = self.dropdown(
                found,
                current,
                |choice: ZoneChoice| Message::SetTimeZone(choice.zone),
                cr::CONTROL_WIDTH,
            );
            iced::widget::column![
                ui::search_field(
                    t::ZONE_SEARCH.get(),
                    &self.zone_filter,
                    Some(Message::ZoneFilter),
                    ZONE_SEARCH,
                    cr::CONTROL_WIDTH,
                ),
                menu,
            ]
            .spacing(metrics::GAP_TIGHT)
            .into()
        };
        let help = if self.zone_refused {
            t::TIME_ZONE_REFUSED.get()
        } else {
            t::TIME_ZONE_HELP.get()
        };
        vec![self.row(Setting::TimeZone, width, help, zone, false)]
    }
}

/// The field that finds a time zone.
const ZONE_SEARCH: &str = "zone-search";

/// What the formats of `locale` look like: an hour and a number written its way.
fn region_example(locale: Option<&str>) -> String {
    let region = locale.map_or_else(Region::current, Region::from_locale);
    t::region_example(&region.clock(18, 2), &region.number(1234.5, 1))
}
