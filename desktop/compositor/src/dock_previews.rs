//! The previews of an application's windows above its dock icon (lot D-50), as the taskbar of
//! Windows shows them. The dock asks for them (`show_previews`, version 9 of
//! `sherlock_shell_v1`) with the ids of the windows and the rectangle of the icon; the compositor
//! draws the strip in front of everything, a card per window with its title and its live
//! miniature: the client's own surface, scaled by the renderer, as Mission Control does. No
//! image goes to the dock.
//!
//! - The card under the pointer puts its window forward (`peek`), the others behind a dim,
//!   without activating it; a click activates it (back from minimized, its workspace shown at
//!   once); its « × » asks it to close.
//! - The strip closes once the pointer has been off the icon and the strip for
//!   `ui::LEAVE_DELAY`, on Escape, on a click elsewhere, when a window is chosen.
//! - Opened from the keyboard, it takes the arrows, Enter, Space and Escape.
//!
//! See "Window previews" in `docs/compositor.md`.

use std::time::Duration;

use sherlock_ui::{
    color::{self, Color},
    decorations as ui_decorations,
    motion::{self, Fade},
    window_previews::{self as ui, Colors},
};
use smithay::{
    desktop::Window,
    input::keyboard::Keysym,
    output::Output,
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::Resource as _,
    },
    utils::{Logical, Point, Rectangle},
    wayland::seat::WaylandFocus as _,
};

use crate::{
    State,
    damage::{Key, Part},
    is_override_redirect,
    mission_control::{Label, RectF},
    output::View,
    render::{Item, Shadow},
};

/// What the pointer can be on in the strip: a card, or its « × », by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Card(usize),
    Close(usize),
}

impl Spot {
    fn index(self) -> usize {
        match self {
            Self::Card(i) | Self::Close(i) => i,
        }
    }
}

/// A card of the strip, in the space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Card {
    pub rect: RectF,
    pub title: RectF,
    pub close: RectF,
    /// The window's picture, its proportions kept, centered in its room.
    pub miniature: RectF,
}

/// Where the strip and its cards are, in the space.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub panel: RectF,
    pub cards: Vec<Card>,
}

/// The edge of the screen the icon is nearest: the strip opens away from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Bottom,
    Left,
    Right,
    Top,
}

fn edge(icon: RectF, screen: RectF) -> Edge {
    let distances = [
        (
            screen.loc.y + screen.size.h - (icon.loc.y + icon.size.h),
            Edge::Bottom,
        ),
        (icon.loc.x - screen.loc.x, Edge::Left),
        (
            screen.loc.x + screen.size.w - (icon.loc.x + icon.size.w),
            Edge::Right,
        ),
        (icon.loc.y - screen.loc.y, Edge::Top),
    ];
    let nearest = distances.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
    nearest.map_or(Edge::Bottom, |(_, edge)| edge)
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> RectF {
    Rectangle::new((x, y).into(), (w, h).into())
}

/// The strip for windows of `sizes` (their frames, any unit) over `icon` on `screen`: a row of
/// cards, as many as fit, away from the screen edge the icon is on, centered on it and kept on
/// the screen.
pub fn layout(icon: RectF, screen: RectF, sizes: &[(f64, f64)]) -> Layout {
    let f = f64::from;
    let (margin, padding, gap) = (f(ui::SCREEN_MARGIN), f(ui::PADDING), f(ui::CARD_GAP));
    let room = screen.size.w - 2.0 * (margin + padding);
    let fit = ((room + gap) / (f(ui::CARD_MIN_WIDTH) + gap))
        .floor()
        .max(1.0) as usize;
    let n = sizes.len().min(fit);
    let count = n.max(1) as f64;
    let width =
        ((room - (count - 1.0) * gap) / count).clamp(f(ui::CARD_MIN_WIDTH), f(ui::CARD_WIDTH));
    let pad = f(ui::CARD_PADDING);
    let height = 2.0 * pad + f(ui::TITLE_HEIGHT) + f(ui::MINIATURE_HEIGHT);
    let (pw, ph) = (
        2.0 * padding + count * width + (count - 1.0) * gap,
        2.0 * padding + height,
    );
    let center = (
        icon.loc.x + icon.size.w / 2.0,
        icon.loc.y + icon.size.h / 2.0,
    );
    let away = f(ui::GAP);
    let (x, y) = match edge(icon, screen) {
        Edge::Bottom => (center.0 - pw / 2.0, icon.loc.y - away - ph),
        Edge::Top => (center.0 - pw / 2.0, icon.loc.y + icon.size.h + away),
        Edge::Left => (icon.loc.x + icon.size.w + away, center.1 - ph / 2.0),
        Edge::Right => (icon.loc.x - away - pw, center.1 - ph / 2.0),
    };
    let clamp = |v: f64, start: f64, span: f64, size: f64| {
        v.min(start + span - margin - size).max(start + margin)
    };
    let x = clamp(x, screen.loc.x, screen.size.w, pw);
    let y = clamp(y, screen.loc.y, screen.size.h, ph);
    let close = f(ui::CLOSE_SIZE);
    let cards = sizes
        .iter()
        .take(n)
        .enumerate()
        .map(|(i, (w, h))| {
            let cx = x + padding + i as f64 * (width + gap);
            let cy = y + padding;
            let inner = width - 2.0 * pad;
            let row = cy + pad + (f(ui::TITLE_HEIGHT) - close) / 2.0;
            let room = rect(
                cx + pad,
                cy + pad + f(ui::TITLE_HEIGHT),
                inner,
                f(ui::MINIATURE_HEIGHT),
            );
            let k = (room.size.w / w.max(1.0))
                .min(room.size.h / h.max(1.0))
                .min(1.0);
            let (mw, mh) = (w * k, h * k);
            Card {
                rect: rect(cx, cy, width, height),
                title: rect(
                    cx + pad,
                    cy + pad,
                    inner - close - pad / 2.0,
                    f(ui::TITLE_HEIGHT),
                ),
                close: rect(cx + width - pad - close, row, close, close),
                miniature: rect(
                    room.loc.x + (room.size.w - mw) / 2.0,
                    room.loc.y + (room.size.h - mh) / 2.0,
                    mw,
                    mh,
                ),
            }
        })
        .collect();
    Layout {
        panel: rect(x, y, pw, ph),
        cards,
    }
}

/// The strip asked for by the dock.
#[derive(Debug)]
struct Strip {
    ids: Vec<u32>,
    output: Output,
    /// The icon, in the space.
    icon: RectF,
    keyboard: bool,
    hovered: Option<Spot>,
    /// The card chosen with the arrows.
    selected: Option<usize>,
    presence: Fade,
    closing: bool,
    /// The pointer left the icon and the strip: the timer of this number closes it.
    away: Option<u64>,
}

/// The previews of the session: the strip, and the window put forward.
#[derive(Debug, Default)]
pub struct Previews {
    strip: Option<Strip>,
    /// The window put forward and how much: kept while it fades back.
    peek: Option<(Window, Fade)>,
    serial: u64,
}

fn fade(from: f32, to: f32, now: Duration, duration: Duration) -> Fade {
    Fade::new(from, to, now, motion::unless_reduced(duration))
}

impl State {
    /// The id the shell protocol gives `window`.
    pub fn window_id(window: &Window) -> u32 {
        crate::shell::window_id(window)
    }

    /// The strip is shown and takes the pointer and the keys.
    pub fn previews_shown(&self) -> bool {
        self.previews
            .strip
            .as_ref()
            .is_some_and(|s| !s.closing && !self.preview_windows(s).is_empty())
    }

    /// The windows of the strip still there, in its order.
    fn preview_windows(&self, strip: &Strip) -> Vec<Window> {
        let windows = strip.ids.iter().filter_map(|id| self.window_by_id(*id));
        windows.filter(|w| !is_override_redirect(w)).collect()
    }

    /// The strip and its cards, while it is shown or fading.
    pub fn previews_layout(&self) -> Option<Layout> {
        let strip = self.previews.strip.as_ref()?;
        let screen = self.space.output_geometry(&strip.output)?.to_f64();
        let sizes: Vec<(f64, f64)> = (self.preview_windows(strip).iter())
            .map(|w| {
                let size = w.geometry().size;
                (f64::from(size.w), f64::from(size.h))
            })
            .collect();
        (!sizes.is_empty()).then(|| layout(strip.icon, screen, &sizes))
    }

    /// The dock asks for the previews of `ids` over its icon at `icon` on the screen `output`.
    pub fn show_previews(
        &mut self,
        ids: Vec<u32>,
        output: &str,
        icon: Rectangle<i32, Logical>,
        keyboard: bool,
    ) {
        let screen = self.space.outputs().find(|o| o.name() == output).cloned();
        let geometry = screen.as_ref().and_then(|o| self.space.output_geometry(o));
        let (Some(screen), Some(geometry)) = (screen, geometry) else {
            self.hide_previews();
            return;
        };
        if self.overview_open() || self.is_locked() {
            return;
        }
        let now = self.now();
        let icon = Rectangle::new(icon.loc + geometry.loc, icon.size).to_f64();
        // Replacing a strip shown: no new fade.
        let presence = match &self.previews.strip {
            Some(s) if !s.closing => s.presence,
            _ => fade(0.0, 1.0, now, ui::APPEAR),
        };
        self.previews.strip = Some(Strip {
            ids,
            output: screen,
            icon,
            keyboard,
            hovered: None,
            selected: keyboard.then_some(0),
            presence,
            closing: false,
            away: None,
        });
        if !self.previews_shown() {
            tracing::debug!("previews: no window to show");
            self.hide_previews();
            return;
        }
        tracing::debug!(keyboard, "previews shown");
        self.update_peek();
        self.queue_redraw();
    }

    /// Closes the strip, which fades out; the window put forward goes back.
    pub fn hide_previews(&mut self) {
        let now = self.now();
        if let Some(strip) = self.previews.strip.as_mut().filter(|s| !s.closing) {
            strip.closing = true;
            strip.presence = fade(strip.presence.value(now), 0.0, now, ui::APPEAR);
            strip.hovered = None;
            strip.selected = None;
            tracing::debug!("previews closed");
        }
        self.update_peek();
        self.queue_redraw();
    }

    /// The window of the card under the pointer, or else of the selected one.
    fn previews_focus(&self) -> Option<Window> {
        let strip = self.previews.strip.as_ref().filter(|s| !s.closing)?;
        let index = strip.hovered.map(Spot::index).or(strip.selected)?;
        self.preview_windows(strip).into_iter().nth(index)
    }

    /// The window put forward follows the card under the pointer.
    fn update_peek(&mut self) {
        let now = self.now();
        let wanted = self.previews_focus();
        let current = self
            .previews
            .peek
            .as_ref()
            .map(|(w, f)| (w.clone(), f.value(now)));
        self.previews.peek = match (wanted, current) {
            // From one card to the next: the dim stays.
            (Some(window), Some((_, value))) => {
                Some((window, fade(value, 1.0, now, ui::PEEK_FADE)))
            }
            (Some(window), None) => Some((window, fade(0.0, 1.0, now, ui::PEEK_FADE))),
            (None, Some((window, value))) if value > 0.0 => {
                Some((window, fade(value, 0.0, now, ui::PEEK_FADE)))
            }
            (None, _) => None,
        };
    }

    /// The window put forward at `now`, and how much.
    pub fn peek(&self, now: Duration) -> Option<(&Window, f32)> {
        let (window, fade) = self.previews.peek.as_ref()?;
        let value = fade.value(now).clamp(0.0, 1.0);
        (value > 0.0 && self.space.elements().any(|w| w == window)).then_some((window, value))
    }

    /// What is under `at` in the strip.
    fn previews_spot(&self, at: Point<f64, Logical>) -> Option<Spot> {
        let layout = self.previews_layout()?;
        let strip = self.previews.strip.as_ref()?;
        let shown = strip.hovered.map(Spot::index);
        layout.cards.iter().enumerate().find_map(|(i, card)| {
            if shown == Some(i) && card.close.contains(at) {
                return Some(Spot::Close(i));
            }
            card.rect.contains(at).then_some(Spot::Card(i))
        })
    }

    /// The pointer moved to `at`: `true` when it is over the strip, which then takes it. Off
    /// the icon, the strip and the way between them, the strip closes after `LEAVE_DELAY`.
    pub(crate) fn previews_motion(&mut self, at: Point<f64, Logical>) -> bool {
        if !self.previews_shown() {
            return false;
        }
        let Some(layout) = self.previews_layout() else {
            return false;
        };
        let spot = self.previews_spot(at);
        let Some(strip) = self.previews.strip.as_mut() else {
            return false;
        };
        let over = layout.panel.contains(at);
        // The way from the icon to the strip, across the gap between them.
        let mut slab = layout.panel;
        match edge(
            strip.icon,
            self.space
                .output_geometry(&strip.output)
                .map_or(slab, |g| g.to_f64()),
        ) {
            Edge::Bottom | Edge::Top => {
                slab.loc.x = strip.icon.loc.x;
                slab.size.w = strip.icon.size.w;
            }
            Edge::Left | Edge::Right => {
                slab.loc.y = strip.icon.loc.y;
                slab.size.h = strip.icon.size.h;
            }
        }
        let near = over || strip.icon.contains(at) || strip.icon.merge(slab).contains(at);
        if spot != strip.hovered {
            strip.hovered = spot;
            self.queue_redraw();
        }
        let Some(strip) = self.previews.strip.as_mut() else {
            return over;
        };
        match (near, strip.away) {
            (true, _) => strip.away = None,
            (false, Some(_)) => {}
            (false, None) => {
                self.previews.serial += 1;
                let serial = self.previews.serial;
                strip.away = Some(serial);
                let timer = Timer::from_duration(ui::LEAVE_DELAY);
                let inserted = self.loop_handle.insert_source(timer, move |_, _, state| {
                    let strip = state.previews.strip.as_ref();
                    if strip.is_some_and(|s| s.away == Some(serial)) {
                        state.hide_previews();
                    }
                    TimeoutAction::Drop
                });
                if let Err(err) = inserted {
                    tracing::warn!("previews timer: {err}");
                }
            }
        }
        self.update_peek();
        over
    }

    /// A press or release of the left button at `at` while the strip is shown: `true` when the
    /// strip takes it. A press elsewhere closes the strip and goes through.
    pub(crate) fn previews_button(
        &mut self,
        left: bool,
        pressed: bool,
        at: Point<f64, Logical>,
    ) -> bool {
        let over = self.previews_layout().is_some_and(|l| l.panel.contains(at));
        if !over {
            if pressed {
                self.hide_previews();
            }
            return false;
        }
        if left && !pressed {
            match self.previews_spot(at) {
                Some(Spot::Card(index)) => self.choose_preview(index),
                Some(Spot::Close(index)) => self.close_preview(index),
                None => {}
            }
        }
        true
    }

    /// The window of the card `index` comes forward with the keyboard, its workspace shown at
    /// once, back from its icon if minimized; the strip closes.
    fn choose_preview(&mut self, index: usize) {
        let strip = self.previews.strip.as_ref();
        let window = strip.and_then(|s| self.preview_windows(s).into_iter().nth(index));
        // The window goes back first, so that nothing flies away from where it was put forward.
        self.previews.peek = None;
        self.hide_previews();
        if let Some(window) = window {
            self.activate(&window);
            self.stop_workspace_slide();
        }
    }

    /// The window of the card `index` is asked to close; the strip stays.
    fn close_preview(&mut self, index: usize) {
        let strip = self.previews.strip.as_ref();
        if let Some(window) = strip.and_then(|s| self.preview_windows(s).into_iter().nth(index)) {
            State::close(&window);
        }
    }

    /// `sym` goes to the strip: Escape while it is shown, and the arrows, Enter and Space when
    /// it was opened from the keyboard.
    pub(crate) fn previews_take_key(&self, sym: Keysym) -> bool {
        let keyboard = self.previews.strip.as_ref().is_some_and(|s| s.keyboard);
        self.previews_shown()
            && (sym == Keysym::Escape
                || keyboard
                    && matches!(
                        sym,
                        Keysym::Left
                            | Keysym::Right
                            | Keysym::Up
                            | Keysym::Down
                            | Keysym::Return
                            | Keysym::KP_Enter
                            | Keysym::space
                    ))
    }

    /// A key the strip took: the arrows move the selection, round the cards; Enter and Space
    /// choose it; Escape closes the strip.
    pub(crate) fn previews_key(&mut self, sym: Keysym) {
        let count = self.previews_layout().map_or(0, |l| l.cards.len());
        let Some(strip) = self.previews.strip.as_mut().filter(|_| count > 0) else {
            return;
        };
        let current = strip.selected.unwrap_or(0);
        match sym {
            Keysym::Left | Keysym::Up => strip.selected = Some((current + count - 1) % count),
            Keysym::Right | Keysym::Down => strip.selected = Some((current + 1) % count),
            Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                return self.choose_preview(current);
            }
            _ => return self.hide_previews(),
        }
        strip.hovered = None;
        self.update_peek();
        self.queue_redraw();
    }
}

/// The window put forward and the dim behind it, in front of the other windows, and whether it
/// fades. Drawn at its own place, even minimized or on another workspace.
pub(crate) fn push_peek(
    items: &mut Vec<Item>,
    state: &State,
    (output, view): (&Output, &View),
    now: Duration,
) -> bool {
    let Some((window, value)) = state.peek(now) else {
        return false;
    };
    let fading = state
        .previews
        .peek
        .as_ref()
        .is_some_and(|(_, f)| !f.is_done(now));
    if state.window_output(window).as_ref() == Some(output)
        && let Some(geometry) = state.space.element_geometry(window)
    {
        let shown = state.is_visible(window);
        let visual = state.window_visual(window, now).filter(|_| shown);
        let visual = visual.unwrap_or(crate::anim::Visual {
            rect: geometry.to_f64(),
            opacity: value,
            moving: false,
            decoration: 1.0,
            scale: 1.0,
            shadow: 1.0,
        });
        let bar = state.decoration_bar_at(window, now);
        crate::render::push_window(items, (window, bar), visual, view, true);
    }
    if let Some(screen) = state.space.output_geometry(output) {
        let dim = Colors::of(color::palette()).dim.premultiplied();
        items.push(Item::Shape {
            key: Key::of(None, Part::PreviewsDim),
            rect: view.rect(screen.to_f64()),
            fill: dim,
            border: dim,
            border_width: 0.0,
            radius: 0.0,
            alpha: value,
        });
    }
    fading
}

/// The strip on `output`, in front of everything but the consent window, and whether it moves.
pub(crate) fn push_items(
    items: &mut Vec<Item>,
    state: &State,
    (output, view): (&Output, &View),
    now: Duration,
) -> bool {
    let Some(strip) = state
        .previews
        .strip
        .as_ref()
        .filter(|s| &s.output == output)
    else {
        return false;
    };
    let alpha = strip.presence.value(now).clamp(0.0, 1.0);
    let moving = !strip.presence.is_done(now);
    let Some(layout) = state.previews_layout().filter(|_| alpha > 0.0) else {
        return moving;
    };
    let colors = Colors::of(color::palette());
    let scale = view.scale as f32;
    // It grows from the side of its icon as it appears, as the dock menu does.
    let k = ui::APPEAR_SCALE + (1.0 - ui::APPEAR_SCALE) * f64::from(alpha);
    let icon = strip.icon;
    let origin: Point<f64, Logical> = (
        icon.loc.x + icon.size.w / 2.0,
        icon.loc.y + icon.size.h / 2.0,
    )
        .into();
    let grow = |r: RectF| Rectangle::new(origin + (r.loc - origin).upscale(k), r.size.upscale(k));
    let windows = state.preview_windows(strip);
    let pixels = |r: Rectangle<i32, smithay::utils::Physical>| {
        (r.size.w.max(1) as u32, r.size.h.max(1) as u32)
    };
    for (i, (card, window)) in layout.cards.iter().zip(&windows).enumerate() {
        let owner = window.wl_surface().map(|s| s.id());
        let hovered = strip.hovered.map(Spot::index) == Some(i);
        if hovered {
            let at = view.rect(grow(card.close));
            let background = match strip.hovered == Some(Spot::Close(i)) {
                true => colors.close_hover,
                false => colors.close,
            };
            items.push(Item::Label {
                key: Key::of(owner.clone(), Part::PreviewsClose),
                rect: at,
                label: Label {
                    text: String::new(),
                    size: pixels(at),
                    scale,
                    background,
                    color: colors.close_icon,
                    icon: Some(ui_decorations::Button::Close.icon(false)),
                },
                alpha,
            });
        }
        let title = State::title(window)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| crate::shell::app_id(window));
        let at = view.rect(grow(card.title));
        items.push(Item::Label {
            key: Key::of(owner.clone(), Part::PreviewsTitle),
            rect: at,
            label: Label {
                text: title,
                size: pixels(at),
                scale,
                background: Color {
                    a: 0.0,
                    ..colors.panel
                },
                color: colors.title,
                icon: None,
            },
            alpha,
        });
        if let (Some(surface), geometry) = (window.wl_surface(), window.geometry())
            && !geometry.size.is_empty()
        {
            let at = view.rect(grow(card.miniature));
            // A thin border, so that a window of the panel's color still reads.
            items.push(Item::Shape {
                key: Key::of(owner.clone(), Part::PreviewsFrame),
                rect: at,
                fill: [0.0; 4],
                border: colors.border.premultiplied(),
                border_width: scale,
                radius: ui::MINIATURE_RADIUS * scale,
                alpha,
            });
            items.push(Item::Window {
                surface: surface.into_owned(),
                rect: at,
                clip: at,
                geometry,
                alpha,
                radius: ui::MINIATURE_RADIUS * scale,
            });
        }
        let selected = strip.selected == Some(i);
        if hovered || selected {
            let (fill, border, width) = match selected {
                true => (colors.hover, colors.selected, ui::SELECTED_BORDER * scale),
                false => (colors.hover, colors.hover, 0.0),
            };
            items.push(Item::Shape {
                key: Key::of(owner, Part::PreviewsCard),
                rect: view.rect(grow(card.rect)),
                fill: fill.premultiplied(),
                border: border.premultiplied(),
                border_width: width,
                radius: ui::CARD_RADIUS * scale,
                alpha,
            });
        }
    }
    let frame = view.rect(grow(layout.panel));
    let radius = ui::RADIUS * scale;
    items.push(Item::Shape {
        key: Key::of(None, Part::PreviewsPanel),
        rect: frame,
        fill: colors.panel.premultiplied(),
        border: colors.border.premultiplied(),
        border_width: scale,
        radius,
        alpha,
    });
    items.push(Item::Blur {
        key: Key::of(None, Part::PreviewsBlur),
        rects: crate::render::rounded_rects(frame, radius),
        alpha,
    });
    items.push(Item::Shadow {
        key: Key::of(None, Part::PreviewsShadow),
        shadow: Shadow::of(frame, view.scale),
        color: color::palette().shadow.premultiplied(),
        radius,
        alpha,
    });
    moving
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (f64, f64) = (1440.0, 900.0);

    fn screen() -> RectF {
        rect(0.0, 0.0, SCREEN.0, SCREEN.1)
    }

    #[test]
    fn the_strip_stands_above_its_icon_with_a_card_per_window() {
        let icon = rect(700.0, 816.0, 52.0, 52.0);
        let layout = layout(
            icon,
            screen(),
            &[(800.0, 600.0), (400.0, 300.0), (300.0, 600.0)],
        );
        assert_eq!(layout.cards.len(), 3);
        let panel = layout.panel;
        assert_eq!(panel.loc.y + panel.size.h, icon.loc.y - f64::from(ui::GAP));
        let middle = panel.loc.x + panel.size.w / 2.0;
        assert!((middle - (icon.loc.x + 26.0)).abs() < 1e-6);
        for card in &layout.cards {
            for inner in [card.title, card.close, card.miniature] {
                assert!(card.rect.contains_rect(inner), "{inner:?} in {card:?}");
            }
            assert!(card.title.loc.x + card.title.size.w <= card.close.loc.x);
            assert!(panel.contains_rect(card.rect));
        }
        // Proportions kept: the tall window is narrower than its room.
        let tall = layout.cards[2].miniature;
        assert!((tall.size.w / tall.size.h - 0.5).abs() < 1e-6);
        assert!(tall.size.h <= f64::from(ui::MINIATURE_HEIGHT));
    }

    #[test]
    fn the_strip_stays_on_the_screen_and_shrinks_its_cards() {
        // An icon at the left end of the dock: the strip does not leave the screen.
        let layout_left = layout(rect(4.0, 816.0, 52.0, 52.0), screen(), &[(800.0, 600.0); 4]);
        assert!(layout_left.panel.loc.x >= f64::from(ui::SCREEN_MARGIN));
        // Many windows on a small screen: narrower cards, as many as fit.
        let small = rect(0.0, 0.0, 800.0, 600.0);
        let many = layout(rect(374.0, 520.0, 52.0, 52.0), small, &[(800.0, 600.0); 20]);
        assert!(many.cards.len() < 20 && !many.cards.is_empty());
        assert!(small.contains_rect(many.panel));
        let width = many.cards[0].rect.size.w;
        assert!(width >= f64::from(ui::CARD_MIN_WIDTH) && width < f64::from(ui::CARD_WIDTH));
    }

    #[test]
    fn a_dock_on_the_left_opens_the_strip_on_its_right() {
        let icon = rect(8.0, 400.0, 52.0, 52.0);
        let layout = layout(icon, screen(), &[(800.0, 600.0); 2]);
        assert_eq!(
            layout.panel.loc.x,
            icon.loc.x + icon.size.w + f64::from(ui::GAP)
        );
    }
}
