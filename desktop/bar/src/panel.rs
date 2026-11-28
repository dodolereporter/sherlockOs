//! The panels of the bar, each an `xdg_popup` of the bar surface placed under its right end:
//! the control centre (the quick settings, opened by the indicators) and the calendar with the
//! notification centre under it (opened by the clock), as on a Mac. Their size, their place,
//! and their views.

use iced::widget::{Column, column, container, mouse_area, opaque, row, space, text};
use iced::{Alignment, Element, Length, Padding};
use sherlock_ui::component::{self as ui};
use sherlock_ui::icon::Icon;
use sherlock_ui::panels::{self, text as words};
use sherlock_ui::scroll::scroll;
use sherlock_ui::surface::{self, Elevation};
use sherlock_ui::{metrics, strings, typography};

use crate::app::Message;
use crate::calendar::{Date, Month};
use crate::history::{Entry, Group};

/// Which panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// Opened by the indicators: the quick settings.
    Control,
    /// Opened by the date and time: the calendar, and the notification centre under it.
    Calendar,
}

thread_local! {
    /// Whether the control centre opened with room for the keyboard backlight's slider. On the
    /// interface thread, where the bar sets it when it opens the panel.
    static KEYBOARD_ROOM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Gives the control centre the row of the keyboard backlight, or takes it away: on a machine
/// without one, the panel is shorter instead of keeping an empty row (UI-04).
pub fn reserve_keyboard(room: bool) {
    KEYBOARD_ROOM.with(|cell| cell.set(room));
}

/// Whether the control centre has the row of the keyboard backlight.
pub fn keyboard_room() -> bool {
    KEYBOARD_ROOM.with(std::cell::Cell::get)
}

thread_local! {
    /// The logical height of the bar's screen, when the compositor gave it: a panel never goes
    /// past its bottom (UI-08). On the interface thread, set when a panel opens.
    static SCREEN_HEIGHT: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
}

/// Room kept free under a panel, above the bottom of the screen (where the dock may be).
pub const SCREEN_ROOM: f32 = 24.0;
/// The notification centre is never shorter than this under the calendar: below, both scroll
/// together in the panel.
pub const CENTER_MIN: f32 = 120.0;

/// Tells the panels the logical height of the screen (`None`: unknown, the board's sizes).
pub fn reserve_screen(height: Option<f32>) {
    SCREEN_HEIGHT.with(|cell| cell.set(height));
}

/// The height a panel may take under the bar, down to `SCREEN_ROOM` above the bottom of the
/// screen; unbounded when the screen is unknown.
pub fn available() -> f32 {
    let top = metrics::TOP_BAR_MARGIN_TOP + metrics::TOP_BAR_HEIGHT + panels::BELOW_BAR;
    SCREEN_HEIGHT
        .with(std::cell::Cell::get)
        .map_or(f32::INFINITY, |screen| {
            // A screen too small for anything still gets a panel it can scroll.
            (screen - top - SCREEN_ROOM).max(CENTER_MIN)
        })
}

/// The height of the notification centre under the calendar: the board's, else what the
/// screen leaves, `CENTER_MIN` at least.
pub fn center_height() -> f32 {
    let left = available() - panels::CALENDAR_HEIGHT - panels::PANEL_GAP;
    left.clamp(CENTER_MIN, panels::CENTER_HEIGHT)
}

impl Panel {
    /// Size of the panel itself, without the room for its shadow: its content's, within the
    /// height the screen leaves it (`available`). What does not fit scrolls.
    pub fn size(self) -> (f32, f32) {
        let (width, height) = self.content_size();
        (width, height.min(available()))
    }

    /// Size of the panel's content, as the board lays it out, the notification centre at
    /// `center_height`.
    pub fn content_size(self) -> (f32, f32) {
        match self {
            Self::Control if keyboard_room() => (panels::QUICK_WIDTH, panels::CONTROL_HEIGHT),
            Self::Control => (
                panels::QUICK_WIDTH,
                panels::CONTROL_HEIGHT - panels::KEYBOARD_ROW,
            ),
            Self::Calendar => (
                panels::CENTER_WIDTH,
                panels::CALENDAR_HEIGHT + panels::PANEL_GAP + center_height(),
            ),
        }
    }
}

/// The room a panel takes in its surface. `shared`: on the GPU, where the room around the
/// panels is transparent, both panels share one surface the size of both, so that one turns
/// into the other without a popup closing and another opening (UI-01). In software the room
/// around a panel is black: each has a surface of its own size.
pub fn room(panel: Panel, shared: bool) -> (f32, f32) {
    if !shared {
        return panel.size();
    }
    let (control, calendar) = (Panel::Control.size(), Panel::Calendar.size());
    (control.0.max(calendar.0), control.1.max(calendar.1))
}

/// Room around the panel in its surface. In software, only the gap below the bar: the surface
/// is opaque and holds no shadow (ADR 0018). On the GPU, the panel shadow of the board, cut on
/// the right where the screen ends.
pub fn margins(gpu: bool) -> Padding {
    if !gpu {
        return Padding {
            top: panels::BELOW_BAR,
            ..Padding::ZERO
        };
    }
    let shadow = Elevation::Panel.margins();
    Padding {
        right: shadow.right.min(metrics::TOP_BAR_MARGIN_SIDE),
        ..shadow
    }
}

/// Size of the panel surface, `margins` included.
pub fn surface_size(panel: Panel, margins: Padding, shared: bool) -> (u32, u32) {
    let (width, height) = room(panel, shared);
    (
        (width + margins.left + margins.right).ceil() as u32,
        (height + margins.top + margins.bottom).ceil() as u32,
    )
}

/// Anchor rectangle of the panel surface in the bar surface (x, y, width, height), for a bar
/// `bar_width` wide whose side margins are `margin_side`. The panel ends where the floating bar
/// ends, 12 from the right edge of the screen, and starts `BELOW_BAR` under it. As for the
/// menu, the shadow starts above the bar surface, where xdg_positioner forbids an anchor
/// rectangle: the rectangle ends at the centre of the top edge of the surface, which grows
/// down from there, centred (anchor and gravity `Bottom`).
pub fn anchor_rect(
    panel: Panel,
    margins: Padding,
    bar_width: f32,
    margin_side: f32,
    shared: bool,
) -> (i32, i32, u32, u32) {
    let (width, _) = surface_size(panel, margins, shared);
    let (panel_width, _) = room(panel, shared);
    let right = bar_width - (metrics::TOP_BAR_MARGIN_SIDE - margin_side).max(0.0);
    let left = right - panel_width - margins.left;
    let top = metrics::TOP_BAR_HEIGHT + panels::BELOW_BAR - margins.top;
    let centre = left.round() as i32 + (width / 2) as i32;
    (centre - 1, 0, 2, top.max(1.0) as u32)
}

/// The panel itself in its surface (x, y, width, height): the input region of the popup. The
/// panel sits at the top right of its room.
pub fn input_rect(panel: Panel, margins: Padding, shared: bool) -> (i32, i32, i32, i32) {
    let (width, height) = panel.size();
    let (room_width, _) = room(panel, shared);
    (
        (margins.left + room_width - width) as i32,
        margins.top as i32,
        width.ceil() as i32,
        height.ceil() as i32,
    )
}

/// One panel: `content` on the glass, `width` by `height`, over its shadow (on the GPU).
pub fn glass<'a>(
    content: impl Into<Element<'a, Message>>,
    width: f32,
    height: f32,
) -> Element<'a, Message> {
    let glass = container(content)
        .width(width)
        .height(height)
        .padding(panels::PADDING + metrics::BORDER_WIDTH)
        .style(panels::panel);
    opaque(surface::shadowed(glass, panels::RADIUS, Elevation::Panel))
}

/// A panel at the top right of its room `(width, height)`.
pub fn place<'a>(panel: Element<'a, Message>, (width, height): (f32, f32)) -> Element<'a, Message> {
    container(panel).align_right(width).height(height).into()
}

/// The panel in its surface, and a click on the room around it closing it, for a compositor
/// that would ignore the input region.
pub fn frame<'a>(panel: Element<'a, Message>, margins: Padding) -> Element<'a, Message> {
    let room = container(panel).padding(margins);
    mouse_area(room).on_press(Message::ClosePanel).into()
}

/// What the notification centre shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum History {
    /// Not read yet.
    #[default]
    Loading,
    Ready(Vec<Group>),
    /// The daemon does not answer.
    Unavailable,
}

/// The notification centre of the Panels board: its title and « Tout effacer », then a card per
/// application, newest first.
pub fn center<'a>(
    history: &'a History,
    options: Option<u32>,
    expanded: &std::collections::HashSet<String>,
) -> Element<'a, Message> {
    let empty = !matches!(history, History::Ready(groups) if !groups.is_empty());
    let title = text(words::NOTIFICATIONS.get())
        .font(typography::TITLE)
        .size(panels::TITLE_SIZE);
    let clear = panels::clear_button(
        words::CLEAR_ALL.get(),
        (!empty).then_some(Message::ClearHistory),
    );
    let header = row![title, space::horizontal(), clear]
        .align_y(Alignment::Center)
        .padding(Padding {
            left: 2.0,
            right: 2.0,
            bottom: 2.0,
            top: 0.0,
        });
    let body: Element<'_, Message> = match history {
        History::Ready(groups) if !groups.is_empty() => {
            let cards = groups
                .iter()
                .map(|group| card(group, options, expanded.contains(&group.app)));
            scroll(Column::with_children(cards).spacing(panels::CENTER_GAP))
                .height(Length::Fill)
                .into()
        }
        History::Unavailable => notice(words::CENTER_UNAVAILABLE.get()),
        History::Loading => space().height(Length::Fill).into(),
        History::Ready(_) => notice(words::NO_NOTIFICATION.get()),
    };
    column![header, body]
        .spacing(panels::CENTER_GAP)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// A short line in the middle of an empty panel.
fn notice(line: &str) -> Element<'_, Message> {
    let line = ui::body(line)
        .style(panels::secondary_text)
        .align_x(Alignment::Center);
    container(line).center(Length::Fill).into()
}

/// The card of an application: its tile and name and « × » that clears them all, then its newest
/// notifications, all of them once `open` (« N autres notifications », D-23d).
fn card(group: &Group, options: Option<u32>, open: bool) -> Element<'_, Message> {
    let initial: String = group
        .app
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    let tile = container(
        text(initial)
            .font(typography::UI_SEMIBOLD)
            .size(panels::TILE_LETTER_SIZE),
    )
    .center(panels::TILE)
    .style(panels::tile);
    let small = |s: &str| -> Element<'_, Message> {
        text(s.to_owned())
            .font(typography::UI)
            .size(typography::SMALL_SIZE)
            .style(panels::secondary_text)
            .into()
    };
    let single = group.entries.len() == 1;
    let app = ui::ellipsis(group.app.as_str())
        .size(typography::SMALL_SIZE)
        .style(panels::secondary_text)
        .width(Length::Fill);
    let mut header = row![tile, app]
        .spacing(panels::HEADER_GAP)
        .align_y(Alignment::Center);
    if let (true, Some(first)) = (single, group.entries.first()) {
        header = header.push(small(&first.when));
    }
    let ids: Vec<u32> = group.entries.iter().map(|e| e.id).collect();
    header = header.push(sherlock_ui::notifications::close_button(
        Message::RemoveNotifications(ids),
    ));
    let mut rows = vec![header.into()];
    let shown = if open {
        group.entries.len()
    } else {
        panels::GROUP_MAX
    };
    for entry in group.entries.iter().take(shown) {
        rows.push(notification(entry, !single, options == Some(entry.id)));
    }
    let hidden = group.entries.len().saturating_sub(panels::GROUP_MAX);
    if hidden > 0 {
        let label = if open {
            sherlock_ui::notifications::text::SHOW_LESS.to_owned()
        } else {
            words::more(hidden)
        };
        rows.push(link(label, Message::ExpandGroup(group.app.clone(), !open)));
    }
    container(Column::with_children(rows).spacing(panels::CARD_GAP))
        .width(Length::Fill)
        .padding(panels::CARD_PADDING)
        .style(panels::card)
        .into()
}

/// A line of small secondary text that does something when clicked.
fn link<'a>(label: String, message: Message) -> Element<'a, Message> {
    let label = text(label)
        .font(typography::UI)
        .size(typography::SMALL_SIZE)
        .style(panels::secondary_text);
    iced::widget::button(label)
        .padding(0)
        .style(|_, _| iced::widget::button::Style::default())
        .on_press(message)
        .into()
}

/// One notification of a card: title, body, and its buttons while it is open. `timed`: its
/// time on the right of its title, when the card holds several.
fn notification(entry: &Entry, timed: bool, options: bool) -> Element<'_, Message> {
    // A long title ends with « … »; the body below wraps.
    let title = ui::ellipsis(entry.summary.as_str())
        .font(typography::UI_SEMIBOLD)
        .width(Length::Fill);
    let mut head = row![title.width(Length::Fill)]
        .spacing(panels::HEADER_GAP)
        .align_y(Alignment::Center);
    if timed {
        let when = text(entry.when.as_str())
            .font(typography::UI)
            .size(typography::SMALL_SIZE)
            .style(panels::secondary_text);
        head = head
            .push(when)
            .push(sherlock_ui::notifications::close_button(
                Message::RemoveNotifications(vec![entry.id]),
            ));
    }
    let mut lines: Vec<Element<'_, Message>> = vec![head.into()];
    if !entry.body.is_empty() {
        lines.push(
            ui::body(entry.body.as_str())
                .wrapping(text::Wrapping::WordOrGlyph)
                .style(panels::secondary_text)
                .into(),
        );
    }
    // Their row shares the width, « Options » beyond three, as in a bubble (D-23c).
    let actions: Vec<(&str, Message)> = entry
        .actions
        .iter()
        .filter(|(key, _)| entry.open && key != "default")
        .map(|(key, label)| (label.as_str(), Message::InvokeAction(entry.id, key.clone())))
        .collect();
    if !actions.is_empty() {
        let toggle = Message::NotificationOptions(entry.id);
        let actions = sherlock_ui::notifications::action_row(actions, options, toggle);
        lines.push(
            container(actions)
                .padding(Padding {
                    top: 2.0,
                    ..Padding::ZERO
                })
                .into(),
        );
    }
    // A click on it runs its default action, as on a bubble, and clears it (D-23d); « × » on
    // the right of its title clears it alone.
    let body = Column::with_children(lines).spacing(panels::CARD_GAP);
    mouse_area(body)
        .on_press(Message::OpenNotification(entry.id))
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}

/// The calendar: the month shown and its arrows, the weekday heads, six weeks with today
/// marked, then the slot of the future agenda.
pub fn calendar(month: Month, today: Option<Date>) -> Element<'static, Message> {
    let title = text(words::month_title(month.month, month.year))
        .font(typography::TITLE)
        .size(panels::TITLE_SIZE);
    let previous = ui::icon_button(
        Icon::Back,
        words::PREVIOUS_MONTH.get(),
        Some(Message::ShowMonth(month.previous())),
    );
    let next = ui::icon_button(
        Icon::Chevron,
        words::NEXT_MONTH.get(),
        Some(Message::ShowMonth(month.next())),
    );
    let head = row![title, space::horizontal(), previous, next]
        .spacing(metrics::GAP_TIGHT)
        .align_y(Alignment::Center)
        .height(panels::MONTH_ROW);
    let weekdays = row(words::WEEKDAYS.iter().map(|day| {
        let day = text(*day)
            .font(typography::UI_MEDIUM)
            .size(typography::SMALL_SIZE)
            .style(panels::weekday_text);
        container(day)
            .center_x(panels::DAY_CELL)
            .center_y(panels::WEEKDAY_ROW)
            .into()
    }));
    let cells = month.grid(panels::WEEKS);
    let weeks = cells.chunks(7).map(|week| {
        row(week.iter().map(|cell| {
            let label = text(cell.date.day.to_string())
                .font(typography::UI)
                .size(typography::UI_SIZE);
            let day: Element<'static, Message> = if Some(cell.date) == today {
                container(label.font(typography::UI_SEMIBOLD))
                    .center(panels::DAY_MARK)
                    .style(panels::today)
                    .into()
            } else {
                label.style(panels::day_text(cell.in_month)).into()
            };
            container(day).center(panels::DAY_CELL).into()
        }))
        .into()
    });
    let agenda = column![
        ui::section_label(words::AGENDA.get()),
        ui::description(words::AGENDA_SOON.get()),
    ]
    .spacing(metrics::GAP_TIGHT * 2.0)
    .padding(Padding {
        top: metrics::GAP_INLINE,
        ..Padding::ZERO
    })
    .width(Length::Fill)
    .height(panels::AGENDA_HEIGHT);
    column![
        head,
        space().height(panels::CALENDAR_GAP),
        weekdays,
        Column::with_children(weeks),
        space().height(metrics::GAP_SECTION),
        ui::divider(),
        agenda,
    ]
    .width(Length::Fill)
    .align_x(Alignment::Center)
    .into()
}

/// The date of today from the bar's clock, for the calendar.
pub fn today(clock: Option<&crate::source::clock::LocalTime>) -> Option<Date> {
    clock.map(|c| Date {
        year: c.year,
        month: c.month,
        day: c.day,
    })
}

/// When a notification came, as the centre shows it: its time on the day of `today`, its
/// short date before.
pub fn when(received: i64, today: Option<Date>) -> String {
    let Ok(tm) = appearance_config::local(received) else {
        return String::new();
    };
    let field = |v: i32| u8::try_from(v).unwrap_or_default();
    let date = Date {
        year: tm.tm_year + 1900,
        month: field(tm.tm_mon + 1),
        day: field(tm.tm_mday),
    };
    if Some(date) == today {
        strings::clock(field(tm.tm_hour), field(tm.tm_min))
    } else {
        let weekday = if tm.tm_wday == 0 {
            7
        } else {
            field(tm.tm_wday)
        };
        strings::short_date(weekday, date.day, date.month).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the panel lands on the screen, from its surface and its margins, under a bar
    /// floating on the reference screen.
    fn on_screen(panel: Panel, margins: Padding, shared: bool) -> (f32, f32) {
        let side = metrics::TOP_BAR_MARGIN_SIDE;
        let bar_width = metrics::REFERENCE_SCREEN.0 - 2.0 * side;
        let (width, _) = surface_size(panel, margins, shared);
        let (x, _, w, top) = anchor_rect(panel, margins, bar_width, side, shared);
        assert_eq!(w, 2);
        assert_eq!(width % 2, 0, "an odd width cannot be centred exactly");
        let surface_left = side + (x + 1) as f32 - (width / 2) as f32;
        let surface_top = metrics::TOP_BAR_MARGIN_TOP + top as f32;
        let (ix, iy, _, _) = input_rect(panel, margins, shared);
        (surface_left + ix as f32, surface_top + iy as f32)
    }

    /// Every screen of the brief, as logical heights: 1280 × 720, 1366 × 768 at 1.25,
    /// 1920 × 1080 at 1.5, 1280 × 800 at 1.5, 4K at 2 and at 1.
    const SCREENS: [f32; 6] = [720.0, 614.4, 720.0, 533.3, 1080.0, 2160.0];

    #[test]
    fn the_panels_fit_in_every_screen_and_scroll_what_does_not() {
        let top = metrics::TOP_BAR_MARGIN_TOP + metrics::TOP_BAR_HEIGHT + panels::BELOW_BAR;
        for keyboard in [false, true] {
            reserve_keyboard(keyboard);
            // Unknown screen: the board's sizes.
            reserve_screen(None);
            for panel in [Panel::Control, Panel::Calendar] {
                assert_eq!(panel.size(), panel.content_size());
            }
            assert_eq!(center_height(), panels::CENTER_HEIGHT);
            for screen in SCREENS {
                reserve_screen(Some(screen));
                for panel in [Panel::Control, Panel::Calendar] {
                    let (_, height) = panel.size();
                    assert!(
                        top + height + SCREEN_ROOM <= screen + 0.01,
                        "{panel:?} on {screen}: {height}"
                    );
                    // What is cut scrolls; nothing is cut on a screen tall enough.
                    let (_, full) = panel.content_size();
                    if screen >= 1080.0 {
                        assert_eq!(height, full, "{panel:?} on {screen}");
                    }
                }
                let center = center_height();
                assert!((CENTER_MIN..=panels::CENTER_HEIGHT).contains(&center));
            }
        }
        // On 1366 × 768 at 1.25, the centre gives up some height but the calendar stays whole
        // above it, without scrolling.
        reserve_screen(Some(614.4));
        let (_, height) = Panel::Calendar.size();
        assert_eq!(height, Panel::Calendar.content_size().1);
        assert!(center_height() < panels::CENTER_HEIGHT);
        reserve_screen(None);
        reserve_keyboard(false);
    }

    #[test]
    fn the_panels_land_where_the_board_puts_them_with_or_without_their_shadow() {
        let right = metrics::REFERENCE_SCREEN.0 - metrics::TOP_BAR_MARGIN_SIDE;
        for gpu in [false, true] {
            let margins = margins(gpu);
            for panel in [Panel::Control, Panel::Calendar] {
                let (left, top) = on_screen(panel, margins, gpu);
                assert_eq!(left + panel.size().0, right, "{panel:?}, gpu: {gpu}");
                assert_eq!(top, 54.0, "{panel:?}, gpu: {gpu}");
                let (x, y, _, height) = anchor_rect(panel, margins, right - 12.0, 12.0, gpu);
                assert!(x >= 0 && y >= 0 && height >= 1);
                assert!(height as f32 <= metrics::TOP_BAR_HEIGHT);
                // The input region is the panel alone.
                let (_, iy, iw, ih) = input_rect(panel, margins, gpu);
                assert_eq!(iy, margins.top as i32);
                assert_eq!(
                    (iw, ih),
                    (panel.size().0 as i32, panel.size().1.ceil() as i32)
                );
            }
            // On the GPU both panels share a surface: the same size, the same place.
            if gpu {
                let control = surface_size(Panel::Control, margins, true);
                assert_eq!(control, surface_size(Panel::Calendar, margins, true));
                let rect = |p| anchor_rect(p, margins, right - 12.0, 12.0, true);
                assert_eq!(rect(Panel::Control), rect(Panel::Calendar));
            }
        }
        // The board's quick settings at 1092.
        assert_eq!(on_screen(Panel::Control, margins(false), false).0, 1092.0);
    }

    #[test]
    fn under_an_attached_bar_the_panel_keeps_its_distance_to_the_edge() {
        let screen = metrics::REFERENCE_SCREEN.0;
        let margins = margins(false);
        let (x, _, _, _) = anchor_rect(Panel::Calendar, margins, screen, 0.0, false);
        let (width, _) = surface_size(Panel::Calendar, margins, false);
        let left = (x + 1) as f32 - (width / 2) as f32;
        assert_eq!(left + Panel::Calendar.size().0, screen - 12.0);
    }

    #[test]
    fn the_time_of_a_notification_of_today_and_of_another_day() {
        // 2026-11-24 20:44 UTC: the local date is read from the clock of the machine.
        let received = 1_795_553_040;
        let Ok(tm) = appearance_config::local(received) else {
            panic!("local time");
        };
        let today = Date {
            year: tm.tm_year + 1900,
            month: (tm.tm_mon + 1) as u8,
            day: tm.tm_mday as u8,
        };
        assert_eq!(
            when(received, Some(today)),
            strings::clock(tm.tm_hour as u8, tm.tm_min as u8)
        );
        let other = Date { day: 1, ..today };
        assert!(when(received, Some(other)).contains("nov."));
    }
}
