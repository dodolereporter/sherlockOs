//! Do not disturb in the control centre (D-23e), as the Focus tile of macOS: a click switches it
//! on until switched off, or off; its chevron opens the durations: one hour, until this
//! evening, until tomorrow morning. The notifications file is read and written on a thread of
//! its own (`blocking`), never on the interface's: a slow home folder leaves the panel alive.

use iced::widget::{Column, column, row, space, text};
use iced::{Alignment, Element, Length, Task};
use notifications_config::{NotificationsConfig, epoch_now};
use sherlock_ui::component::{self as ui, Trailing};
use sherlock_ui::icon::Icon;
use sherlock_ui::panels::{self, text as words};
use sherlock_ui::{metrics, strings, typography};

use super::{Message, Page, Quick, Service, blocking};
use crate::system::Problem;

/// How long Do not disturb is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    Off,
    /// Until switched off.
    On,
    Hour,
    /// Until `EVENING` today.
    Evening,
    /// Until `MORNING` tomorrow.
    Tomorrow,
}

/// The writes of Do not disturb (Q-83). Each click is a write, numbered; the file is written on
/// threads of their own, which may finish in any order. A result, or a read, that a newer click
/// overtook is left aside: the tile and its switch never go back to an older state and come
/// again, and their animations never replay. A write older than the last one written leaves
/// the file alone: the last click wins there too.
#[derive(Debug, Default)]
pub struct Writes {
    /// The number of the last write asked.
    pub asked: u64,
    /// The number of the last write whose result came back.
    pub done: u64,
    /// The number of the last write that reached the file, shared with the writing threads.
    written: std::sync::Arc<std::sync::Mutex<u64>>,
}

impl Writes {
    /// A write is on its way: what the file says may already be old.
    pub fn pending(&self) -> bool {
        self.done < self.asked
    }
}

/// The evening that « Jusqu'à ce soir » reaches, and the morning of « Jusqu'à demain matin »,
/// in hours of the local day.
pub const EVENING: u64 = 19;
pub const MORNING: u64 = 8;

/// The end of `span` asked at `now` (seconds since 1970), the local time being `hour:minute`:
/// `None` for no end. `Evening` past the evening has no end to give.
pub fn end(span: Span, now: u64, hour: u8, minute: u8) -> Option<u64> {
    let midnight = now.saturating_sub(u64::from(hour) * 3600 + u64::from(minute) * 60);
    match span {
        Span::Off | Span::On => None,
        Span::Hour => Some(now + 3600),
        Span::Evening => (u64::from(hour) < EVENING).then_some(midnight + EVENING * 3600),
        Span::Tomorrow => Some(midnight + 86_400 + MORNING * 3600),
    }
}

/// The local hour and minute at `epoch`, if the clock can say.
fn local(epoch: u64) -> Option<(u8, u8)> {
    let time = crate::source::clock::local(i64::try_from(epoch).ok()?).ok()?;
    Some((time.hour, time.minute))
}

impl Quick {
    /// Reads the notifications file, off the interface thread: when the panel opens, and once
    /// a minute for the bar's moon (set from Control Room, or its end reached). Not while a
    /// write is on its way: its own result says what holds.
    pub(crate) fn read_do_not_disturb(&self) -> Task<Message> {
        let Some(path) = self.settings.clone() else {
            return Task::none();
        };
        if self.dnd_writes.pending() {
            return Task::none();
        }
        let asked = self.dnd_writes.asked;
        blocking(
            move || {
                NotificationsConfig::load(&path)
                    .map(|(config, _)| config)
                    .map_err(|e| Problem::Failed(e.to_string()))
            },
            move |read| Message::DoNotDisturbRead(read, false, asked),
        )
    }

    /// Writes `span` into the notifications file, off the interface thread.
    pub(super) fn set_do_not_disturb(&mut self, span: Span) -> Task<Message> {
        let Some(path) = self.settings.clone() else {
            return Task::none();
        };
        let now = epoch_now();
        let (hour, minute) = local(now).unwrap_or((12, 0));
        let wanted = NotificationsConfig {
            do_not_disturb: span != Span::Off,
            until: end(span, now, hour, minute),
        };
        // Shown at once; a failure to write brings the file's state back.
        self.do_not_disturb = Some(span != Span::Off);
        self.dnd_until = wanted.until;
        self.dnd_writes.asked += 1;
        let asked = self.dnd_writes.asked;
        let written = std::sync::Arc::clone(&self.dnd_writes.written);
        blocking(
            move || write(&path, &wanted, asked, &written),
            move |saved| Message::DoNotDisturbRead(saved, true, asked),
        )
    }

    /// The file read, or written (`written`), when the write `asked` was the last one asked:
    /// what holds now, or the failure under the tile. Overtaken by a newer click, it is left
    /// aside (Q-83).
    pub(super) fn do_not_disturb_read(
        &mut self,
        read: Result<NotificationsConfig, Problem>,
        written: bool,
        asked: u64,
    ) -> Task<Message> {
        if written {
            self.dnd_writes.done = self.dnd_writes.done.max(asked);
        }
        if asked != self.dnd_writes.asked || self.dnd_writes.pending() {
            return Task::none();
        }
        match read {
            Ok(config) => {
                self.do_not_disturb = Some(config.active_now());
                self.dnd_until = config.until.filter(|_| config.active_now());
                if self
                    .failure
                    .as_ref()
                    .is_some_and(|(s, _)| *s == Service::DoNotDisturb)
                {
                    self.failure = None;
                }
                Task::none()
            }
            Err(problem) => {
                tracing::warn!(%problem, "Do not disturb");
                if written {
                    self.failure = Some((Service::DoNotDisturb, problem));
                    return self.read_do_not_disturb();
                }
                self.do_not_disturb = Some(false);
                Task::none()
            }
        }
    }

    /// The durations page, or back to the main page.
    pub(super) fn show_focus(&mut self, show: bool) {
        let page = if show { Page::Focus } else { Page::Main };
        self.turn_page(page, show);
    }

    /// The line of the tile: « Activé », « Jusqu'à 19:00 », « Désactivé ».
    pub(super) fn do_not_disturb_line(&self) -> String {
        match (self.do_not_disturb, self.dnd_until.and_then(local)) {
            (Some(true), Some((hour, minute))) => words::until(&strings::clock(hour, minute)),
            (Some(true), None) => words::ON.get().to_owned(),
            _ => words::OFF.get().to_owned(),
        }
    }

    pub(super) fn view_focus(&self) -> Element<'_, Message> {
        let on = self.do_not_disturb == Some(true);
        let back = ui::icon_button(
            Icon::Back,
            words::BACK.get(),
            Some(Message::ShowFocus(false)),
        );
        let title = text(words::DO_NOT_DISTURB.get())
            .font(typography::TITLE)
            .size(panels::TITLE_SIZE);
        let switch: Option<fn(bool) -> Message> =
            self.settings.as_ref().map(|_| switch as fn(bool) -> _);
        let head = row![back, title, space::horizontal(), ui::toggle(on, switch)]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center);
        let now = epoch_now();
        let (hour, minute) = local(now).unwrap_or((12, 0));
        // The duration whose end is the closest to the one asked, within the hour: checked.
        let closest = self.dnd_until.and_then(|until| {
            [Span::Hour, Span::Evening, Span::Tomorrow]
                .into_iter()
                .filter_map(|span| Some((span, end(span, now, hour, minute)?.abs_diff(until))))
                .filter(|(_, gap)| *gap < 3600)
                .min_by_key(|(_, gap)| *gap)
                .map(|(span, _)| span)
        });
        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        for (span, label) in [
            (Span::Hour, words::FOR_AN_HOUR.get()),
            (Span::Evening, words::UNTIL_EVENING.get()),
            (Span::Tomorrow, words::UNTIL_TOMORROW.get()),
        ] {
            // Past the evening, « Jusqu'à ce soir » has no evening left.
            if end(span, now, hour, minute).is_none() {
                continue;
            }
            let chosen = on && Some(span) == closest;
            let trailing = if chosen {
                Trailing::Checked
            } else {
                Trailing::None
            };
            let pick = Some(Message::DoNotDisturb(span));
            rows.push(ui::menu_item_with(None, label, trailing, pick).into());
        }
        let list = Column::with_children(rows).spacing(metrics::GAP_TIGHT);
        let mut page = column![head, list]
            .spacing(metrics::GAP_INLINE)
            .height(Length::Fill);
        if let Some(failed) = self.failed(Service::DoNotDisturb) {
            page = page.push(
                text(failed)
                    .font(typography::UI)
                    .size(typography::SMALL_SIZE)
                    .style(panels::error_text),
            );
        }
        page.into()
    }
}

/// Writes `wanted` into the file at `path`, as the write `asked`: one write at a time, and never
/// one older than the last written (`written`), so that quick clicks leave the file as the last
/// one asked. What the file holds after.
fn write(
    path: &std::path::Path,
    wanted: &NotificationsConfig,
    asked: u64,
    written: &std::sync::Mutex<u64>,
) -> Result<NotificationsConfig, Problem> {
    let mut last = written
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut config, _) = NotificationsConfig::load(path).unwrap_or_default();
    if asked < *last {
        return Ok(config);
    }
    config.do_not_disturb = wanted.do_not_disturb;
    config.until = wanted.until;
    config
        .save(path)
        .map_err(|e| Problem::Failed(e.to_string()))?;
    *last = asked;
    Ok(config)
}

fn switch(on: bool) -> Message {
    Message::DoNotDisturb(if on { Span::On } else { Span::Off })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_duration_ends_at_its_time() {
        // 1 000 000 s after 1970 at 10:30 local time: midnight 37 800 s before.
        let now = 1_000_000;
        let midnight = now - 37_800;
        assert_eq!(end(Span::Hour, now, 10, 30), Some(now + 3600));
        assert_eq!(end(Span::Evening, now, 10, 30), Some(midnight + 19 * 3600));
        assert_eq!(end(Span::Tomorrow, now, 10, 30), Some(midnight + 32 * 3600));
        assert_eq!(end(Span::On, now, 10, 30), None);
        // Past the evening, there is no evening to reach.
        assert_eq!(end(Span::Evening, now, 20, 0), None);
    }

    #[test]
    fn the_file_is_written_off_the_interface_and_read_back() {
        let dir = std::env::temp_dir().join(format!("bar-focus-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("notifications").join("notifications.conf");
        let mut quick = Quick {
            settings: Some(file.clone()),
            ..Quick::default()
        };
        // Shown at once, written by the task (not run here).
        let _ = quick.update(Message::DoNotDisturb(Span::Hour));
        assert_eq!(quick.do_not_disturb, Some(true));
        assert!(quick.dnd_until.is_some());
        assert!(!file.exists(), "nothing written on the interface thread");
        // What the task reports.
        let saved = NotificationsConfig {
            do_not_disturb: true,
            until: Some(epoch_now() + 3600),
        };
        let _ = quick.update(Message::DoNotDisturbRead(Ok(saved), true, 1));
        assert_eq!(quick.do_not_disturb, Some(true));
        let past = NotificationsConfig {
            do_not_disturb: true,
            until: Some(1),
        };
        let _ = quick.update(Message::DoNotDisturbRead(Ok(past), false, 1));
        assert_eq!(quick.do_not_disturb, Some(false), "its end passed");
        let refused = Err(Problem::Failed(String::from("read-only")));
        let _ = quick.update(Message::DoNotDisturb(Span::Off));
        let _ = quick.update(Message::DoNotDisturbRead(refused, true, 2));
        assert!(matches!(quick.failure, Some((Service::DoNotDisturb, _))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn config(on: bool) -> NotificationsConfig {
        NotificationsConfig {
            do_not_disturb: on,
            until: None,
        }
    }

    /// Q-83: quick clicks, each written on a thread of its own. The writes come back out of
    /// order, and a read started before them comes back last: the tile, the moon's state and
    /// the tile's colors never go back to an older state, so nothing flickers nor replays.
    #[test]
    fn quick_clicks_never_bring_an_older_state_back() {
        let mut quick = Quick {
            settings: Some(std::env::temp_dir().join("bar-focus-never-written.conf")),
            ..Quick::default()
        };
        // The panel opens: a read (number 0) goes; then three clicks before anything is back.
        let _ = quick.update(Message::DoNotDisturbRead(Ok(config(false)), false, 0));
        assert_eq!(quick.do_not_disturb, Some(false));
        let late_read = Message::DoNotDisturbRead(Ok(config(false)), false, 0);
        let _ = quick.update(Message::ToggleDoNotDisturb);
        let _ = quick.update(Message::ToggleDoNotDisturb);
        let _ = quick.update(Message::ToggleDoNotDisturb);
        assert_eq!(
            quick.do_not_disturb,
            Some(true),
            "one click, one switch: three, on"
        );
        assert_eq!(quick.dnd_writes.asked, 3);
        let far = quick.now + std::time::Duration::from_secs(5);
        let lit = |quick: &Quick| quick.lit[2].value(far);
        assert_eq!(lit(&quick), 1.0);
        // The second write back first, then the first, then the late read: all overtaken.
        for message in [
            Message::DoNotDisturbRead(Ok(config(false)), true, 2),
            Message::DoNotDisturbRead(Ok(config(true)), true, 1),
            late_read,
        ] {
            let _ = quick.update(message);
            assert_eq!(quick.do_not_disturb, Some(true));
            assert_eq!(lit(&quick), 1.0, "the tile's colors stay where they go");
        }
        // No read while a write is on its way: its own result says what holds.
        assert!(quick.dnd_writes.pending());
        assert!(quick.read_do_not_disturb().units() == 0);
        // The last one back: it holds.
        let _ = quick.update(Message::DoNotDisturbRead(Ok(config(true)), true, 3));
        assert_eq!(quick.do_not_disturb, Some(true));
        assert!(!quick.dnd_writes.pending());
        // Set elsewhere (Control Room), read once a minute: followed.
        let _ = quick.update(Message::DoNotDisturbRead(Ok(config(false)), false, 3));
        assert_eq!(quick.do_not_disturb, Some(false));
    }

    /// Q-83: the threads may take their turns in any order; an older write than the last
    /// written leaves the file alone.
    #[test]
    fn the_file_keeps_the_last_click() {
        let dir = std::env::temp_dir().join(format!("bar-focus-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("notifications.conf");
        let written = std::sync::Mutex::new(0);
        let off = write(&file, &config(false), 2, &written).unwrap();
        assert!(!off.do_not_disturb);
        let late = write(&file, &config(true), 1, &written).unwrap();
        assert!(!late.do_not_disturb, "the older click writes nothing");
        let (read, _) = NotificationsConfig::load(&file).unwrap();
        assert!(!read.do_not_disturb);
        let on = write(&file, &config(true), 3, &written).unwrap();
        assert!(on.do_not_disturb);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
