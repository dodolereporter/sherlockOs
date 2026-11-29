//! The date and the time, drawn by the compositor where the lock program and the login screen
//! draw them, until their first image (lot I-05c). Their first image takes from 1.8 to 5.3 s on
//! the laptop (Vulkan, the model of Sherlock); meanwhile the screen showed the picture of the
//! lock alone, then everything appeared at once. Now the time is there from the first frame,
//! at the same place and size, and the program's own image takes over.

use std::time::{SystemTime, UNIX_EPOCH};

use sherlock_ui::lock::screen as ui;
use sherlock_ui::{color, strings};
use tiny_skia::Pixmap;

use crate::damage::{Key, Part};
use crate::output::View;
use crate::render::Item;

/// The local date and time now, `(weekday, day, month, hour, minute)`, Monday being 1.
pub fn now() -> Option<(u8, u8, u8, u8, u8)> {
    let epoch = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let tm = appearance_config::local(i64::try_from(epoch).ok()?).ok()?;
    let field = |v: i32| u8::try_from(v).ok();
    Some((
        field(if tm.tm_wday == 0 { 7 } else { tm.tm_wday })?,
        field(tm.tm_mday)?,
        field(tm.tm_mon + 1)?,
        field(tm.tm_hour)?,
        field(tm.tm_min)?,
    ))
}

/// The two lines, the date then the time, as the lock program writes them.
pub fn lines((weekday, day, month, hour, minute): (u8, u8, u8, u8, u8)) -> (String, String) {
    (
        ui::date(weekday, day, month).unwrap_or_default(),
        strings::clock(hour, minute),
    )
}

/// The date and the time on `view`, in front of the picture of the lock.
pub fn push(items: &mut Vec<Item>, view: &View) {
    let Some(time) = now() else {
        return;
    };
    let (date, clock) = lines(time);
    let height = view.area.size.h as f32;
    let width = view.area.size.w as f32;
    let scale = view.scale as f32;
    let (date_size, clock_size) = (ui::DATE_SIZE, ui::clock_size(height));
    let top = ui::top(height);
    let lines_height = (date_size + clock_size) * ui::LINE_HEIGHT;
    let text = ui::Colors::of(color::palette()).text;
    let id = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::hash::DefaultHasher::new();
        (
            &date,
            &clock,
            width.to_bits(),
            height.to_bits(),
            scale.to_bits(),
        )
            .hash(&mut hasher);
        format!("{text:?}").hash(&mut hasher);
        hasher.finish()
    };
    let Some(picture) = draw(
        (width, lines_height, scale),
        (&date, &clock),
        (date_size, clock_size),
        text,
    ) else {
        return;
    };
    let picture = crate::picture::Picture::of(picture, id);
    let area = smithay::utils::Rectangle::new(
        (
            f64::from(view.area.loc.x),
            f64::from(view.area.loc.y) + f64::from(top),
        )
            .into(),
        (f64::from(width), f64::from(lines_height)).into(),
    );
    items.push(Item::Picture {
        key: Key::of(None, Part::WaitingClock),
        rect: view.rect(area),
        picture,
        alpha: 1.0,
    });
}

/// The picture of the two lines, `width` × `height` points at `scale`.
fn draw(
    (width, height, scale): (f32, f32, f32),
    (date, clock): (&str, &str),
    (date_size, clock_size): (f32, f32),
    text: color::Color,
) -> Option<Pixmap> {
    let fonts = crate::projection_draw::fonts()?;
    let mut pixmap = Pixmap::new(
        (width * scale).ceil() as u32,
        (height * scale).ceil() as u32,
    )?;
    let center = width * scale / 2.0;
    let date_middle = date_size * ui::LINE_HEIGHT / 2.0 * scale;
    let clock_middle = (date_size * ui::LINE_HEIGHT + clock_size * ui::LINE_HEIGHT / 2.0) * scale;
    crate::projection_draw::centered(
        &mut pixmap,
        &fonts.regular,
        date_size * scale,
        (center, date_middle),
        date,
        text,
    );
    crate::projection_draw::centered(
        &mut pixmap,
        &fonts.regular,
        clock_size * scale,
        (center, clock_middle),
        clock,
        text,
    );
    Some(pixmap)
}
