//! What the consent window draws inside its glass (lot A-21b): Sherlock's head, the title and
//! the summary, the steps with their icon, their sentence and its values in pills, their level,
//! their « Détails » in the code font, the buttons of the destructive steps with their ring, the
//! hint and the two buttons. Drawn on the processor into one picture, again only when what it
//! shows changes (`consent.rs` keeps the last one).
//!
//! The text is laid out here too (`Fonts::measure`), so that the layout of `consent.rs` and the
//! picture agree to the pixel.

use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, VariableFont, point};
use sherlock_ui::color::Color;
use sherlock_ui::consent::{self as ui, Colors};
use sherlock_ui::consent_steps::Segment;
use sherlock_ui::typography;
use tiny_skia::{LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use crate::consent::{ConsentLayout, Line, Piece, RowLayout};
use crate::decorations::raster;

/// The fonts of the window: the interface's at three weights, the titles', the code's.
pub struct Fonts {
    pub regular: FontRef<'static>,
    pub medium: FontRef<'static>,
    pub semibold: FontRef<'static>,
    pub title: FontRef<'static>,
    pub mono: FontRef<'static>,
}

impl Fonts {
    /// Read once; `None` if a font cannot be read (the window then shows no text, and the
    /// compositor says so in the log).
    pub fn get() -> Option<&'static Self> {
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
                let fonts = Fonts {
                    regular: weight(400.0)?,
                    medium: weight(500.0)?,
                    semibold: weight(600.0)?,
                    title,
                    mono: FontRef::try_from_slice(typography::FONTS[2]).ok()?,
                };
                Some(fonts)
            })
            .as_ref()
    }

    /// The width of `text` in `font` at `size` logical pixels.
    pub fn measure(font: &FontRef<'_>, size: f32, text: &str) -> f32 {
        let Some(units) = font.units_per_em() else {
            return 0.0;
        };
        let scaled = font.as_scaled(PxScale::from(size * font.height_unscaled() / units));
        let (mut x, mut previous) = (0.0, None);
        for c in text.chars().filter(|c| !c.is_control()) {
            let id = scaled.glyph_id(c);
            x += previous.map_or(0.0, |p| scaled.kern(p, id));
            x += scaled.h_advance(id);
            previous = Some(id);
        }
        x
    }

    /// `text` cut with « … » to fit in `room` logical pixels.
    pub fn fit(font: &FontRef<'_>, size: f32, text: &str, room: f32) -> String {
        if Self::measure(font, size, text) <= room {
            return text.to_owned();
        }
        let mut kept: Vec<char> = text.chars().collect();
        while !kept.is_empty() {
            kept.pop();
            let cut: String = kept.iter().collect::<String>() + "…";
            if Self::measure(font, size, &cut) <= room {
                return cut;
            }
        }
        String::from("…")
    }
}

/// Writes `text` with its left at `x` and its baseline at `baseline`, in pixels, at `size`
/// pixels. Returns its width.
fn write(
    pixmap: &mut Pixmap,
    font: &FontRef<'_>,
    size: f32,
    (x, baseline): (f32, f32),
    text: &str,
    color: Color,
) -> f32 {
    let Some(units) = font.units_per_em() else {
        return 0.0;
    };
    let scale = PxScale::from(size * font.height_unscaled() / units);
    let scaled = font.as_scaled(scale);
    let rgba = color.premultiplied();
    let (mut pen, mut previous) = (x, None);
    for c in text.chars().filter(|c| !c.is_control()) {
        let id = scaled.glyph_id(c);
        pen += previous.map_or(0.0, |p| scaled.kern(p, id));
        let glyph = id.with_scale_and_position(scale, point(pen, baseline));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                let at = (
                    bounds.min.x as i32 + gx as i32,
                    bounds.min.y as i32 + gy as i32,
                );
                raster::blend(pixmap, at, rgba, coverage);
            });
        }
        pen += scaled.h_advance(id);
        previous = Some(id);
    }
    pen - x
}

/// The baseline of a line of `height` starting at `top`, for text of `size`.
fn baseline(font: &FontRef<'_>, size: f32, top: f32, height: f32) -> f32 {
    let Some(units) = font.units_per_em() else {
        return top + height;
    };
    let scaled = font.as_scaled(PxScale::from(size * font.height_unscaled() / units));
    top + height / 2.0 + (scaled.ascent() + scaled.descent()) / 2.0
}

fn rect(pixmap: &mut Pixmap, (x, y, w, h): (f32, f32, f32, f32), radius: f32, color: Color) {
    raster::fill(pixmap, raster::rounded((x, y, w, h), radius, radius), color);
}

/// A stroke icon of the 24 grid (`sherlock_ui::icon`), `side` pixels, centered on `center`.
fn icon(pixmap: &mut Pixmap, path: &str, center: (f32, f32), side: f32, color: Color) {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path d=\"{path}\" \
         fill=\"none\" stroke=\"#{:02x}{:02x}{:02x}\" stroke-width=\"{}\" \
         stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>",
        color.r,
        color.g,
        color.b,
        sherlock_ui::metrics::ICON_STROKE
    );
    svg_at(
        pixmap,
        &svg,
        (center.0 - side / 2.0, center.1 - side / 2.0),
        side,
    );
}

/// An SVG document drawn into a square of `side` pixels from `at`.
fn svg_at(pixmap: &mut Pixmap, svg: &str, at: (f32, f32), side: f32) {
    use resvg::usvg;
    let Ok(tree) = usvg::Tree::from_str(svg, &usvg::Options::default()) else {
        return;
    };
    let size = tree.size();
    let k = side / size.width().max(size.height());
    let transform = Transform::from_row(k, 0.0, 0.0, k, at.0, at.1);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
}

/// Sherlock's head: the tile of his application icon.
const HEAD: &str = include_str!("../../../assets/icons/source/sherlock.svg");

/// A ring of `radius` around `center`: its track, and its arc filled to `ratio`.
fn ring(
    pixmap: &mut Pixmap,
    center: (f32, f32),
    radius: f32,
    width: f32,
    ratio: f32,
    color: Color,
) {
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    let paint = |c: Color| {
        let mut paint = Paint::default();
        paint.set_color_rgba8(c.r, c.g, c.b, (c.a * 255.0).round() as u8);
        paint.anti_alias = true;
        paint
    };
    let arc = |to: f32| {
        let mut path = PathBuilder::new();
        let steps = 48;
        for i in 0..=steps {
            let angle =
                -std::f32::consts::FRAC_PI_2 + to * std::f32::consts::TAU * i as f32 / steps as f32;
            let p = (
                center.0 + radius * angle.cos(),
                center.1 + radius * angle.sin(),
            );
            if i == 0 {
                path.move_to(p.0, p.1);
            } else {
                path.line_to(p.0, p.1);
            }
        }
        path.finish()
    };
    let track = Color {
        a: ui::RING_TRACK,
        ..color
    };
    if let Some(path) = arc(1.0) {
        pixmap.stroke_path(&path, &paint(track), &stroke, Transform::identity(), None);
    }
    if ratio > 0.0
        && let Some(path) = arc(ratio.min(1.0))
    {
        pixmap.stroke_path(&path, &paint(color), &stroke, Transform::identity(), None);
    }
}

/// What changes the picture besides the layout: the button under the pointer, the one held
/// and how far, at the screen's scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub scale: f32,
    pub hovered: Option<crate::consent::Choice>,
    pub held: Option<(crate::consent::Choice, f32)>,
}

/// The inside of the glass of `layout`, the panel's size at `look.scale`.
pub fn draw(layout: &ConsentLayout, colors: &Colors, look: Look) -> Option<Pixmap> {
    use crate::consent::Choice;
    let fonts = Fonts::get()?;
    let s = look.scale;
    let (w, h) = (layout.panel.size.w as f32, layout.panel.size.h as f32);
    let mut pixmap = Pixmap::new((w * s).ceil() as u32, (h * s).ceil() as u32)?;
    let origin = (layout.panel.loc.x as f32, layout.panel.loc.y as f32);
    let local = |x: f64, y: f64| ((x as f32 - origin.0) * s, (y as f32 - origin.1) * s);

    // Sherlock's head and the title block.
    let pad = ui::PADDING * s;
    svg_at(&mut pixmap, HEAD, (pad, pad), ui::HEAD * s);
    let text_x = pad + (ui::HEAD + ui::HEAD_GAP) * s;
    let title_line = ui::HEAD * s / 2.0;
    let y = baseline(&fonts.title, ui::TITLE_SIZE * s, pad, title_line);
    write(
        &mut pixmap,
        &fonts.title,
        ui::TITLE_SIZE * s,
        (text_x, y),
        &layout.title,
        colors.text,
    );
    let y = baseline(
        &fonts.regular,
        ui::SUMMARY_SIZE * s,
        pad + title_line,
        title_line,
    );
    let summary = (&layout.summary, colors.secondary);
    write(
        &mut pixmap,
        &fonts.regular,
        ui::SUMMARY_SIZE * s,
        (text_x, y),
        summary.0,
        summary.1,
    );

    // The steps, in their viewport, scrolled.
    let (vx, vy) = local(layout.viewport.loc.x, layout.viewport.loc.y);
    let (vw, vh) = (
        layout.viewport.size.w as f32 * s,
        layout.viewport.size.h as f32 * s,
    );
    if let Some(mut steps) = Pixmap::new(vw.ceil().max(1.0) as u32, vh.ceil().max(1.0) as u32) {
        let offset = layout.scroll as f32 * s;
        for row in &layout.rows {
            let held = look
                .held
                .and_then(|(c, r)| (c == Choice::Step(row.index)).then_some(r));
            let hovered = look.hovered == Some(Choice::Step(row.index));
            let details_hovered = look.hovered == Some(Choice::Details(row.index));
            draw_row(
                &mut steps,
                fonts,
                colors,
                row,
                (s, offset),
                (held, hovered, details_hovered),
            );
        }
        // A thin bar says that the steps scroll, and where.
        if layout.max_scroll > 0.0 {
            let content = vh + layout.max_scroll as f32 * s;
            let bar = (vh * vh / content).max(ui::SCROLLBAR_MIN * s);
            let top = (vh - bar) * (layout.scroll / layout.max_scroll) as f32;
            let bar_rect = (
                vw - (ui::SCROLLBAR_INSET + ui::SCROLLBAR_WIDTH) * s,
                top,
                ui::SCROLLBAR_WIDTH * s,
                bar,
            );
            rect(
                &mut steps,
                bar_rect,
                ui::SCROLLBAR_WIDTH / 2.0 * s,
                Color {
                    a: ui::SCROLLBAR_OPACITY,
                    ..colors.tertiary
                },
            );
        }
        pixmap.draw_pixmap(
            vx.round() as i32,
            vy.round() as i32,
            steps.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }

    // The hint, then the buttons.
    for (i, line) in layout.hint.iter().enumerate() {
        let (x, y) = local(layout.hint_at.x, layout.hint_at.y);
        let top = y + i as f32 * ui::META_LINE * s;
        let y = baseline(&fonts.regular, ui::META_SIZE * s, top, ui::META_LINE * s);
        write(
            &mut pixmap,
            &fonts.regular,
            ui::META_SIZE * s,
            (x, y),
            line,
            colors.secondary,
        );
    }
    let held_allow = look
        .held
        .and_then(|(c, r)| (c == Choice::Allow).then_some(r));
    for (choice, rect_f, label, bg, fg) in [
        (
            Choice::Deny,
            layout.deny,
            &layout.deny_label,
            colors.deny,
            colors.deny_text,
        ),
        (
            Choice::Allow,
            layout.allow,
            &layout.allow_label,
            if layout.destructive {
                colors.danger
            } else {
                colors.allow
            },
            colors.on_button,
        ),
    ] {
        let (x, y) = local(rect_f.loc.x, rect_f.loc.y);
        let (bw, bh) = (rect_f.size.w as f32 * s, rect_f.size.h as f32 * s);
        let bg = if look.hovered == Some(choice) {
            bg.mix(Color::rgb(255, 255, 255), ui::HOVER_LIGHT)
        } else {
            bg
        };
        rect(&mut pixmap, (x, y, bw, bh), ui::BUTTON_RADIUS * s, bg);
        let font = &fonts.semibold;
        let size = ui::BUTTON_SIZE * s;
        let ring_room = if choice == Choice::Allow && layout.destructive {
            (ui::RING + ui::RING_GAP) * s
        } else {
            0.0
        };
        let width = Fonts::measure(font, size, label) + ring_room;
        let left = x + (bw - width) / 2.0;
        if ring_room > 0.0 {
            let center = (left + ui::RING * s / 2.0, y + bh / 2.0);
            let ratio = held_allow.unwrap_or(0.0);
            ring(
                &mut pixmap,
                center,
                ui::RING * s / 2.0,
                ui::RING_WIDTH * s,
                ratio,
                fg,
            );
        }
        let y = baseline(font, size, y, bh);
        write(&mut pixmap, font, size, (left + ring_room, y), label, fg);
    }
    Some(pixmap)
}

/// One step, in the viewport's pixmap, `offset` pixels scrolled.
fn draw_row(
    pixmap: &mut Pixmap,
    fonts: &Fonts,
    colors: &Colors,
    row: &RowLayout,
    (s, offset): (f32, f32),
    (held, hovered, details_hovered): (Option<f32>, bool, bool),
) {
    let (x, y) = (row.at.0 as f32 * s, row.at.1 as f32 * s - offset);
    let (w, h) = (row.size.0 as f32 * s, row.size.1 as f32 * s);
    if y + h < 0.0 || y > pixmap.height() as f32 {
        return;
    }
    let destructive = row.destructive;
    rect(
        pixmap,
        (x, y, w, h),
        ui::ROW_RADIUS * s,
        if destructive {
            colors.danger_row
        } else {
            colors.row
        },
    );
    let pad = ui::ROW_PADDING * s;
    let disc = ui::ICON_DISC * s;
    let center = (x + pad + disc / 2.0, y + pad + disc / 2.0);
    rect(
        pixmap,
        (x + pad, y + pad, disc, disc),
        disc / 2.0,
        colors.disc,
    );
    let tint = if destructive {
        colors.danger_text
    } else {
        colors.icon
    };
    icon(pixmap, row.icon, center, disc * ui::ICON_SHARE, tint);
    // The sentence, its values in pills.
    let left = x + pad + disc + ui::ICON_GAP * s;
    let size = ui::TEXT_SIZE * s;
    for (i, line) in row.lines.iter().enumerate() {
        let top = y + pad + i as f32 * ui::TEXT_LINE * s;
        draw_line(pixmap, fonts, colors, line, (left, top), s, size);
    }
    // The level, and « Détails ».
    let top = y + pad + row.lines.len() as f32 * ui::TEXT_LINE * s;
    let meta = ui::META_SIZE * s;
    let base = baseline(&fonts.medium, meta, top, ui::META_LINE * s);
    let mut pen = left;
    if let Some((label, danger)) = &row.level {
        let color = if *danger {
            colors.danger_text
        } else {
            colors.tertiary
        };
        pen += write(pixmap, &fonts.medium, meta, (pen, base), label, color) + ui::META_GAP * s;
    }
    let details = if details_hovered {
        colors.text
    } else {
        colors.secondary
    };
    write(
        pixmap,
        &fonts.medium,
        meta,
        (pen, base),
        &row.details_label,
        details,
    );
    if let Some(lines) = &row.details {
        let box_top = top + ui::META_LINE * s + ui::DETAILS_GAP * s;
        let box_h = lines.len() as f32 * ui::DETAILS_LINE * s + 2.0 * ui::DETAILS_GAP * s;
        let box_w = x + w - pad - left;
        rect(
            pixmap,
            (left, box_top, box_w, box_h),
            ui::DETAILS_RADIUS * s,
            colors.disc,
        );
        for (i, line) in lines.iter().enumerate() {
            let line_top = box_top + ui::DETAILS_GAP * s + i as f32 * ui::DETAILS_LINE * s;
            let size = ui::DETAILS_SIZE * s;
            let base = baseline(&fonts.mono, size, line_top, ui::DETAILS_LINE * s);
            write(
                pixmap,
                &fonts.mono,
                size,
                (left + ui::DETAILS_INSET * s, base),
                line,
                colors.details,
            );
        }
    }
    // The button of a destructive step, with its ring.
    if let Some(button) = &row.hold {
        let (bx, by) = (button.0 as f32 * s, button.1 as f32 * s - offset);
        let (bw, bh) = (ui::HOLD_WIDTH * s, ui::HOLD_HEIGHT * s);
        let bg = if row.confirmed {
            colors.allow
        } else {
            colors.danger
        };
        let bg = if hovered {
            bg.mix(Color::rgb(255, 255, 255), ui::HOVER_LIGHT)
        } else {
            bg
        };
        rect(pixmap, (bx, by, bw, bh), bh / 2.0, bg);
        let center = (bx + (ui::RING_INSET + ui::RING / 2.0) * s, by + bh / 2.0);
        if row.confirmed {
            // Held long enough: a check where the ring was.
            let check = sherlock_ui::icon::Icon::Check.path();
            icon(pixmap, check, center, ui::RING * s * 1.2, colors.on_button);
        } else {
            let (radius, width) = (ui::RING * s / 2.0, ui::RING_WIDTH * s);
            ring(
                pixmap,
                center,
                radius,
                width,
                held.unwrap_or(0.0),
                colors.on_button,
            );
        }
        let size = ui::HOLD_TEXT_SIZE * s;
        let base = baseline(&fonts.semibold, size, by, bh);
        let text_x = center.0 + (ui::RING / 2.0 + ui::RING_GAP) * s;
        write(
            pixmap,
            &fonts.semibold,
            size,
            (text_x, base),
            &row.hold_label,
            colors.on_button,
        );
    }
}

/// A line of a sentence: words, and values in their pills.
fn draw_line(
    pixmap: &mut Pixmap,
    fonts: &Fonts,
    colors: &Colors,
    line: &Line,
    (left, top): (f32, f32),
    s: f32,
    size: f32,
) {
    let height = ui::TEXT_LINE * s;
    for piece in line {
        let x = left + piece.x as f32 * s;
        match &piece.segment {
            Segment::Words(words) => {
                let base = baseline(&fonts.regular, size, top, height);
                write(pixmap, &fonts.regular, size, (x, base), words, colors.text);
            }
            Segment::Value(value) => {
                let chip_h = ui::CHIP_HEIGHT * s;
                let chip_top = top + (height - chip_h) / 2.0;
                let width = piece.width as f32 * s;
                rect(
                    pixmap,
                    (x, chip_top, width, chip_h),
                    ui::CHIP_RADIUS * s,
                    colors.chip,
                );
                let base = baseline(&fonts.medium, size * ui::CHIP_TEXT, chip_top, chip_h);
                let text_x = x + ui::CHIP_PADDING * s;
                write(
                    pixmap,
                    &fonts.medium,
                    size * ui::CHIP_TEXT,
                    (text_x, base),
                    value,
                    colors.chip_text,
                );
            }
        }
    }
}

/// Lays out `segments` on lines of `room` logical pixels, `ui::TEXT_LINES` at most: words wrap
/// between spaces, a value stays whole in its pill (cut with « … » when wider than a line).
pub fn wrap(segments: &[Segment], room: f64) -> Vec<Line> {
    let Some(fonts) = Fonts::get() else {
        return Vec::new();
    };
    let size = ui::TEXT_SIZE;
    let chip_size = size * ui::CHIP_TEXT;
    // The tokens: each word with its space, each value whole.
    let mut tokens: Vec<(Segment, f64)> = Vec::new();
    for segment in segments {
        match segment {
            Segment::Words(words) => {
                for word in words.split_inclusive(' ') {
                    let width = f64::from(Fonts::measure(&fonts.regular, size, word));
                    tokens.push((Segment::Words(word.to_owned()), width));
                }
            }
            Segment::Value(value) => {
                let inner = room as f32 - 2.0 * ui::CHIP_PADDING;
                let shown = Fonts::fit(&fonts.medium, chip_size, value, inner);
                let width = Fonts::measure(&fonts.medium, chip_size, &shown);
                let width = f64::from(width + 2.0 * ui::CHIP_PADDING);
                tokens.push((Segment::Value(shown), width + f64::from(ui::CHIP_GAP)));
            }
        }
    }
    let mut lines: Vec<Line> = vec![Vec::new()];
    let mut x = 0.0;
    for (segment, width) in tokens {
        let blank = matches!(&segment, Segment::Words(w) if w.trim().is_empty());
        if x > 0.0 && x + width > room && !blank {
            if lines.len() == ui::TEXT_LINES {
                // No room left: the last line ends with « … ».
                if let Some(last) = lines.last_mut() {
                    last.push(Piece {
                        segment: Segment::Words(String::from("…")),
                        x,
                        width: 0.0,
                    });
                }
                return lines;
            }
            lines.push(Vec::new());
            x = 0.0;
        }
        let chip_width = match &segment {
            Segment::Value(_) => width - f64::from(ui::CHIP_GAP),
            Segment::Words(_) => width,
        };
        if let Some(line) = lines.last_mut() {
            line.push(Piece {
                segment,
                x,
                width: chip_width,
            });
        }
        x += width;
    }
    lines
}

/// `text` on lines of `room` logical pixels at `size`, broken between words.
pub fn wrap_words(text: &str, size: f32, room: f64) -> Vec<String> {
    let Some(fonts) = Fonts::get() else {
        return vec![text.to_owned()];
    };
    let mut lines = vec![String::new()];
    for word in text.split_inclusive(' ') {
        let current = lines.last().cloned().unwrap_or_default();
        let wider = f64::from(Fonts::measure(
            &fonts.regular,
            size,
            &(current.clone() + word),
        ));
        if !current.is_empty() && wider > room {
            lines.push(word.to_owned());
        } else if let Some(last) = lines.last_mut() {
            last.push_str(word);
        }
    }
    lines.iter().map(|l| l.trim_end().to_owned()).collect()
}
