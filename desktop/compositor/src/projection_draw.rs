//! What the projection chooser and the bubble of a screen plugged in draw inside their glass
//! (lot D-39c): the cards with their vector pictograms, the highlight that slides, the mark of
//! the current projection, the labels; the bubble's icon, sentence and button. Drawn on the
//! processor into one picture each, again only when it changes.

use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, VariableFont, point};
use sherlock_ui::color::Color;
use sherlock_ui::projection::{self as ui, Colors, Picture};
use sherlock_ui::typography;
use tiny_skia::{Pixmap, Transform};

use crate::decorations::raster;
use crate::mission_control::RectF;

/// The interface's font at two weights, and the titles'.
pub(crate) struct Fonts {
    pub(crate) regular: FontRef<'static>,
    semibold: FontRef<'static>,
    title: FontRef<'static>,
}

pub(crate) fn fonts() -> Option<&'static Fonts> {
    static FONTS: OnceLock<Option<Fonts>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let weight = |w: f32| {
                let mut font = FontRef::try_from_slice(typography::FONTS[0]).ok()?;
                font.set_variation(b"wght", w);
                Some(font)
            };
            let mut title = FontRef::try_from_slice(typography::FONTS[1]).ok()?;
            title.set_variation(b"wght", 600.0);
            Some(Fonts {
                regular: weight(400.0)?,
                semibold: weight(600.0)?,
                title,
            })
        })
        .as_ref()
}

fn scaled<'a>(font: &'a FontRef<'a>, size: f32) -> Option<ab_glyph::PxScaleFont<&'a FontRef<'a>>> {
    let units = font.units_per_em()?;
    Some(font.as_scaled(PxScale::from(size * font.height_unscaled() / units)))
}

/// The width of `text` at `size` pixels.
fn measure(font: &FontRef<'_>, size: f32, text: &str) -> f32 {
    let Some(scaled) = scaled(font, size) else {
        return 0.0;
    };
    let (mut x, mut previous) = (0.0, None);
    for c in text.chars().filter(|c| !c.is_control()) {
        let id = scaled.glyph_id(c);
        x += previous.map_or(0.0, |p| scaled.kern(p, id)) + scaled.h_advance(id);
        previous = Some(id);
    }
    x
}

/// Writes `text` centred on `center_x`, its line centred on `middle`.
pub(crate) fn centered(
    pixmap: &mut Pixmap,
    font: &FontRef<'_>,
    size: f32,
    (center_x, middle): (f32, f32),
    text: &str,
    color: Color,
) {
    let width = measure(font, size, text);
    write(
        pixmap,
        font,
        size,
        (center_x - width / 2.0, middle),
        text,
        color,
    );
}

/// Writes `text` from `x`, its line centred on `middle`. Returns its width.
fn write(
    pixmap: &mut Pixmap,
    font: &FontRef<'_>,
    size: f32,
    (x, middle): (f32, f32),
    text: &str,
    color: Color,
) -> f32 {
    let Some(units) = font.units_per_em() else {
        return 0.0;
    };
    let scale = PxScale::from(size * font.height_unscaled() / units);
    let sf = font.as_scaled(scale);
    let baseline = middle + (sf.ascent() + sf.descent()) / 2.0;
    let rgba = color.premultiplied();
    let (mut pen, mut previous) = (x, None);
    for c in text.chars().filter(|c| !c.is_control()) {
        let id = sf.glyph_id(c);
        pen += previous.map_or(0.0, |p| sf.kern(p, id));
        if let Some(outline) =
            font.outline_glyph(id.with_scale_and_position(scale, point(pen, baseline)))
        {
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                let at = (
                    bounds.min.x as i32 + gx as i32,
                    bounds.min.y as i32 + gy as i32,
                );
                raster::blend(pixmap, at, rgba, coverage);
            });
        }
        pen += sf.h_advance(id);
        previous = Some(id);
    }
    pen - x
}

/// `text` on two lines at most, broken between words, to fit in `room` pixels.
fn two_lines(font: &FontRef<'_>, size: f32, text: &str, room: f32) -> Vec<String> {
    if measure(font, size, text) <= room {
        return vec![text.to_owned()];
    }
    let words: Vec<&str> = text.split(' ').collect();
    for cut in (1..words.len()).rev() {
        let (first, second) = (words[..cut].join(" "), words[cut..].join(" "));
        if measure(font, size, &first) <= room {
            return vec![first, second];
        }
    }
    vec![text.to_owned()]
}

fn rect(pixmap: &mut Pixmap, (x, y, w, h): (f32, f32, f32, f32), radius: f32, color: Color) {
    raster::fill(pixmap, raster::rounded((x, y, w, h), radius, radius), color);
}

/// An SVG document drawn into `(x, y, w, h)` pixels, its proportions kept, centred.
fn svg_in(pixmap: &mut Pixmap, svg: &str, (x, y, w, h): (f32, f32, f32, f32)) {
    use resvg::usvg;
    let Ok(tree) = usvg::Tree::from_str(svg, &usvg::Options::default()) else {
        return;
    };
    let size = tree.size();
    let k = (w / size.width()).min(h / size.height());
    let (dx, dy) = (
        x + (w - size.width() * k) / 2.0,
        y + (h - size.height() * k) / 2.0,
    );
    resvg::render(
        &tree,
        Transform::from_row(k, 0.0, 0.0, k, dx, dy),
        &mut pixmap.as_mut(),
    );
}

/// The pictogram of `picture` into `(x, y, w, h)`: for the cards, and the test of its centre.
pub fn pictogram(
    pixmap: &mut Pixmap,
    picture: Picture,
    colors: &Colors,
    area: (f32, f32, f32, f32),
) {
    let svg = ui::pictogram(picture, colors.lit, colors.glow, colors.off);
    svg_in(pixmap, &svg, area);
}

/// What the chooser shows, besides the layout: the selected card and the one under the
/// pointer, where the highlight is between the card it left and the selected one, the current
/// projection, Do not disturb, at the screen's scale.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub scale: f32,
    pub selected: usize,
    pub previous: usize,
    pub slide: f32,
    pub hovered: Option<usize>,
    pub current: Option<usize>,
    pub do_not_disturb: bool,
    pub labels: [String; 4],
    pub title: String,
    pub option: String,
}

/// The inside of the chooser's glass: `panel`, its cards at `cards`, in the space.
pub fn panel(panel: RectF, cards: &[RectF; 4], colors: &Colors, look: &Look) -> Option<Pixmap> {
    let fonts = fonts()?;
    let s = look.scale;
    let mut pixmap = Pixmap::new(
        (panel.size.w as f32 * s).ceil() as u32,
        (panel.size.h as f32 * s).ceil() as u32,
    )?;
    let local = |r: RectF| {
        (
            (r.loc.x - panel.loc.x) as f32 * s,
            (r.loc.y - panel.loc.y) as f32 * s,
            r.size.w as f32 * s,
            r.size.h as f32 * s,
        )
    };
    let width = panel.size.w as f32 * s;
    let pad = ui::PADDING * s;
    centered(
        &mut pixmap,
        &fonts.title,
        ui::TITLE_SIZE * s,
        (width / 2.0, pad + ui::TITLE_HEIGHT * s / 2.0),
        &look.title,
        colors.text,
    );
    // The cards, then the highlight sliding from the card it left to the selected one.
    for (i, card) in cards.iter().enumerate() {
        let area = local(*card);
        let bg = match look.hovered == Some(i) {
            true => colors.card.mix(Color::rgb(255, 255, 255), ui::HOVER_LIGHT),
            false => colors.card,
        };
        rect(&mut pixmap, area, ui::CARD_RADIUS * s, bg);
    }
    let (from, to) = (local(cards[look.previous]), local(cards[look.selected]));
    let x = from.0 + (to.0 - from.0) * look.slide;
    let ring = 2.0 * s;
    let (hx, hy, hw, hh) = (x - ring, to.1 - ring, to.2 + 2.0 * ring, to.3 + 2.0 * ring);
    rect(
        &mut pixmap,
        (hx, hy, hw, hh),
        (ui::CARD_RADIUS + 2.0) * s,
        colors.selected,
    );
    rect(
        &mut pixmap,
        (x, to.1, to.2, to.3),
        ui::CARD_RADIUS * s,
        colors.card.mix(colors.selected, 0.14),
    );
    let pictures = [
        Picture::Laptop,
        Picture::Duplicate,
        Picture::Extend,
        Picture::Second,
    ];
    for (i, (card, picture)) in cards.iter().zip(pictures).enumerate() {
        let (cx, cy, cw, _) = local(*card);
        let pw = ui::PICTOGRAM_WIDTH * s;
        let ph = ui::PICTOGRAM_HEIGHT * s;
        pictogram(
            &mut pixmap,
            picture,
            colors,
            (cx + (cw - pw) / 2.0, cy + ui::PICTOGRAM_TOP * s, pw, ph),
        );
        let size = ui::LABEL_SIZE * s;
        let font = if i == look.selected {
            &fonts.semibold
        } else {
            &fonts.regular
        };
        let lines = two_lines(font, size, &look.labels[i], cw - 16.0 * s);
        for (n, line) in lines.iter().enumerate() {
            let middle = cy + (ui::LABEL_TOP + ui::LABEL_LINE * (n as f32 + 0.5)) * s;
            centered(
                &mut pixmap,
                font,
                size,
                (cx + cw / 2.0, middle),
                line,
                colors.text,
            );
        }
        // The projection in use: a check in a disc, top right.
        if look.current == Some(i) {
            let d = ui::CURRENT * s;
            let (mx, my) = (
                cx + cw - ui::CURRENT_INSET * s - d,
                cy + ui::CURRENT_INSET * s,
            );
            rect(&mut pixmap, (mx, my, d, d), d / 2.0, colors.current);
            let check = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path d=\"{}\" \
                 fill=\"none\" stroke=\"#{:02x}{:02x}{:02x}\" stroke-width=\"2.6\" \
                 stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>",
                sherlock_ui::icon::Icon::Check.path(),
                colors.on_current.r,
                colors.on_current.g,
                colors.on_current.b
            );
            svg_in(
                &mut pixmap,
                &check,
                (mx + d * 0.15, my + d * 0.15, d * 0.7, d * 0.7),
            );
        }
    }
    let option_middle = panel.size.h as f32 * s - pad - ui::OPTION_HEIGHT * s / 2.0;
    centered(
        &mut pixmap,
        &fonts.regular,
        ui::OPTION_SIZE * s,
        (width / 2.0, option_middle),
        &look.option,
        colors.secondary,
    );
    Some(pixmap)
}

/// The inside of the bubble of a screen plugged in: `bubble` and its `button`, in the space.
pub fn bubble(
    bubble: RectF,
    button: RectF,
    colors: &Colors,
    (scale, sentence, change, hovered): (f32, &str, &str, bool),
) -> Option<Pixmap> {
    let fonts = fonts()?;
    let s = scale;
    let (w, h) = (bubble.size.w as f32 * s, bubble.size.h as f32 * s);
    let mut pixmap = Pixmap::new(w.ceil() as u32, h.ceil() as u32)?;
    let icon = ui::BUBBLE_ICON * s;
    let pad = (h - icon) / 2.0;
    let picture = ui::pictogram(Picture::Extend, colors.lit, colors.glow, colors.off);
    svg_in(&mut pixmap, &picture, (pad, pad, icon * 1.6, icon));
    let text_x = pad + icon * 1.6 + 10.0 * s;
    let bx = (button.loc.x - bubble.loc.x) as f32 * s;
    let room = bx - text_x - 8.0 * s;
    let size = ui::BUBBLE_TEXT_SIZE * s;
    let lines = two_lines(&fonts.regular, size, sentence, room);
    let line = size * 1.3;
    let top = h / 2.0 - line * lines.len() as f32 / 2.0;
    for (n, l) in lines.iter().enumerate() {
        write(
            &mut pixmap,
            &fonts.regular,
            size,
            (text_x, top + line * (n as f32 + 0.5)),
            l,
            colors.text,
        );
    }
    let by = (button.loc.y - bubble.loc.y) as f32 * s;
    let (bw, bh) = (button.size.w as f32 * s, button.size.h as f32 * s);
    let bg = match hovered {
        true => colors
            .button
            .mix(Color::rgb(255, 255, 255), ui::HOVER_LIGHT),
        false => colors.button,
    };
    rect(&mut pixmap, (bx, by, bw, bh), bh / 2.0, bg);
    centered(
        &mut pixmap,
        &fonts.semibold,
        size,
        (bx + bw / 2.0, by + bh / 2.0),
        change,
        colors.on_button,
    );
    Some(pixmap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sherlock_ui::color::Palette;

    /// The columns and rows where a picture of `pixmap` is drawn: its first and last of each.
    fn bounds(pixmap: &Pixmap) -> ((u32, u32), (u32, u32)) {
        let (w, h) = (pixmap.width(), pixmap.height());
        let drawn = |x: u32, y: u32| pixmap.pixel(x, y).is_some_and(|p| p.alpha() > 24);
        let columns: Vec<u32> = (0..w).filter(|x| (0..h).any(|y| drawn(*x, y))).collect();
        let rows: Vec<u32> = (0..h).filter(|y| (0..w).any(|x| drawn(x, *y))).collect();
        (
            (columns[0], *columns.last().unwrap()),
            (rows[0], *rows.last().unwrap()),
        )
    }

    /// Each pictogram is centred in its card, measured on its pixels, at scales 1 and 2.
    #[test]
    fn each_pictogram_is_centred_in_its_card() {
        let colors = Colors::of(&Palette::DARK);
        for s in [1.0f32, 2.0] {
            let (cw, pw, ph) = (
                ui::CARD_WIDTH * s,
                ui::PICTOGRAM_WIDTH * s,
                ui::PICTOGRAM_HEIGHT * s,
            );
            for picture in [
                Picture::Laptop,
                Picture::Duplicate,
                Picture::Extend,
                Picture::Second,
            ] {
                let mut card = Pixmap::new(cw as u32, (ui::CARD_HEIGHT * s) as u32).unwrap();
                let top = ui::PICTOGRAM_TOP * s;
                pictogram(&mut card, picture, &colors, ((cw - pw) / 2.0, top, pw, ph));
                let ((left, right), (high, low)) = bounds(&card);
                let middle = (left + right + 1) as f32 / 2.0;
                assert!(
                    (middle - cw / 2.0).abs() <= 1.0,
                    "{picture:?} at {s}: {middle} in {cw}"
                );
                let centre = (high + low + 1) as f32 / 2.0;
                assert!(
                    (centre - (top + ph / 2.0)).abs() <= 1.0,
                    "{picture:?} at {s}: {centre}"
                );
            }
        }
    }
}
