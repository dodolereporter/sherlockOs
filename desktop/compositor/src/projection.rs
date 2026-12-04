//! The projection chooser (lot D-39): Super + P opens a small panel in the middle of each
//! screen, with four choices: the laptop's screen alone, both showing the same, the second to
//! the right, the second alone. Super + P again, or the arrows, move the choice; Enter or a click
//! applies it, Escape or a click outside closes. Space switches Do not disturb for the time of
//! the projection.
//!
//! A choice is a whole configuration of the screens (ADR 0025, `displays.rs`): checked, then
//! applied, then saved with the screens; the second screen keeps how it was projected on
//! (`projection` in `displays.conf`), taken again when it is plugged in. Duplicating screens of
//! different sizes scales the second so that it shows the whole of the laptop's screen, centred.
//! When the last screen lit is unplugged, the laptop's screen comes back (`relight`).

use std::path::PathBuf;
use std::time::Duration;

use desktop_config::displays::Projection;
use sherlock_ui::{
    color,
    projection::{self as ui, Colors, text},
};
use smithay::{
    input::keyboard::Keysym,
    output::{Mode, Output},
    reexports::calloop::RegistrationToken,
    utils::{Logical, Point, Rectangle, Size},
};

use crate::{
    State,
    damage::{Key, Part},
    displays::{Setting, Wanted},
    mission_control::RectF,
    output::View,
    render::Item,
};

/// The panel while it is open.
#[derive(Debug, Clone, Copy)]
struct Open {
    /// The choice under the highlight, and the one before it, for the slide.
    selected: usize,
    previous: usize,
    /// When it opened, and when the highlight last moved.
    opened_at: Duration,
    moved_at: Duration,
    do_not_disturb: bool,
    /// The card under the pointer.
    hovered: Option<usize>,
}

/// A screen plugged in, said by a bubble (lot D-39c): when, its name, how it is projected on.
#[derive(Debug, Clone)]
struct Plugged {
    at: Duration,
    name: String,
    choice: Projection,
    hovered: bool,
}

/// The chooser, and Do not disturb as it was before a projection switched it on.
#[derive(Debug, Default)]
pub struct Chooser {
    open: Option<Open>,
    /// The panel going away: since when, and as it was (lot D-39c).
    closing: Option<(Duration, Open)>,
    /// `notifications.conf`, in the real session; none in the tests that do not give one.
    notifications: Option<PathBuf>,
    /// Do not disturb was switched on by a projection: switched off again when it ends.
    switched_on: bool,
    /// The screens the open panel was drawn on, for the log (lot Q-67).
    drawn: std::cell::RefCell<Vec<String>>,
    /// A presentation runs, « Dupliquer » or « Étendre » chosen with Super + P: notifications
    /// show on the laptop's screen only (lot D-39b).
    presenting: bool,
    /// The screens changed: they come back from black since then (lot D-39c).
    transition: Option<Duration>,
    /// Screens plugged in, coming from black since then.
    arrivals: Vec<(Output, Duration)>,
    plugged: Option<Plugged>,
    /// The timer that closes the panel after `IDLE_CLOSE` without a change of the choice.
    timer: Option<RegistrationToken>,
    /// The last pictures drawn, and what they were drawn from.
    pictures: std::cell::RefCell<Vec<(u64, crate::picture::Picture)>>,
}

/// The anchored surfaces that show on the laptop's screen only during a presentation: the
/// notifications' bubbles (lot D-39b).
const MAIN_SCREEN_ONLY: [&str; 1] = ["notifications"];

/// What the panel is on the main screen: its rectangle, the cards, the line of Do not disturb.
#[derive(Debug, Clone)]
pub struct Layout {
    pub panel: RectF,
    pub title: RectF,
    pub tiles: [RectF; 4],
    pub option: RectF,
}

/// The bubble of a screen plugged in, and its button « Changer ».
#[derive(Debug, Clone)]
pub struct Bubble {
    pub rect: RectF,
    pub button: RectF,
}

/// The internal screen: its connector is `eDP`, `LVDS` or `DSI`.
pub(crate) fn internal(output: &Output) -> bool {
    let name = output.name();
    ["eDP", "LVDS", "DSI"].iter().any(|p| name.starts_with(p))
}

/// The label of a choice.
fn label(choice: Projection) -> &'static str {
    match choice {
        Projection::Laptop => text::LAPTOP.get(),
        Projection::Duplicate => text::DUPLICATE.get(),
        Projection::Extend => text::EXTEND.get(),
        Projection::Second => text::SECOND.get(),
    }
}

/// The size in points of a screen at `mode` and `scale`.
fn logical(mode: Mode, scale: f64) -> Size<f64, Logical> {
    (
        f64::from(mode.size.w) / scale,
        f64::from(mode.size.h) / scale,
    )
        .into()
}

impl State {
    /// Where Do not disturb is switched for a projection (`notifications.conf`).
    pub fn set_projection_notifications(&mut self, path: Option<PathBuf>) {
        self.projection.notifications = path;
    }

    pub fn projection_open(&self) -> bool {
        self.projection.open.is_some()
    }

    /// The choice under the highlight, while the panel is open.
    pub fn projection_selected(&self) -> Option<Projection> {
        self.projection.open.map(|o| Projection::ALL[o.selected])
    }

    /// The laptop's screen and the second one, lit or not: the internal screen, or else the
    /// first; the first other one. `None` with a single screen.
    pub fn projection_screens(&self) -> Option<(Output, Output)> {
        let outputs: Vec<Output> = self
            .heads()
            .into_iter()
            .map(|(screen, _)| screen.output.clone())
            .collect();
        let laptop = outputs
            .iter()
            .find(|o| internal(o))
            .or(outputs.first())?
            .clone();
        let second = outputs.iter().find(|o| **o != laptop)?.clone();
        Some((laptop, second))
    }

    /// How the screens are projected now, as far as one of the four says it.
    pub fn projection_now(&self) -> Option<Projection> {
        let (laptop, second) = self.projection_screens()?;
        let heads = self.heads();
        let lit = |o: &Output| heads.iter().find(|(s, _)| s.output == *o).and_then(|h| h.1);
        Some(match (lit(&laptop), lit(&second)) {
            (Some(_), None) => Projection::Laptop,
            (None, Some(_)) => Projection::Second,
            (Some(a), Some(b)) => {
                let (a, b) = (
                    Rectangle::new(a.position.to_f64(), logical(a.mode, a.scale)),
                    Rectangle::new(b.position.to_f64(), logical(b.mode, b.scale)),
                );
                if a.overlaps(b) {
                    Projection::Duplicate
                } else {
                    Projection::Extend
                }
            }
            (None, None) => return None,
        })
    }

    /// Super + P: opens the panel on the current projection, or moves to the next choice
    /// when it is open. Nothing with a single screen.
    pub fn toggle_projection(&mut self) {
        let now = self.now();
        self.queue_redraw();
        if self.projection.open.is_some() {
            self.move_projection(1);
            if let Some(open) = self.projection.open {
                let selected = Projection::ALL[open.selected].as_str();
                tracing::info!(selected, "Super + P again: the next choice");
            }
            return;
        }
        let Some((laptop, second)) = self.projection_screens() else {
            tracing::info!("Super + P: a single screen, nothing to project on");
            return;
        };
        let current = self.projection_now().unwrap_or(Projection::Laptop);
        let selected = Projection::ALL
            .iter()
            .position(|p| *p == current)
            .unwrap_or(0);
        self.projection.open = Some(Open {
            selected,
            previous: selected,
            opened_at: now,
            moved_at: now,
            do_not_disturb: true,
            hovered: None,
        });
        self.projection.closing = None;
        self.projection.plugged = None;
        self.projection.drawn.borrow_mut().clear();
        self.arm_projection_timer();
        tracing::info!(
            laptop = laptop.name(),
            second = second.name(),
            now = current.as_str(),
            selected = Projection::ALL[selected].as_str(),
            "Super + P: the projection chooser opens"
        );
    }

    /// The highlight moves `step` cards on, round.
    fn move_projection(&mut self, step: usize) {
        let now = self.now();
        let Some(open) = self.projection.open.as_mut() else {
            return;
        };
        let count = Projection::ALL.len();
        open.previous = open.selected;
        open.selected = (open.selected + step) % count;
        open.moved_at = now;
        self.arm_projection_timer();
        self.queue_redraw();
    }

    /// The panel closes, without applying anything, `IDLE_CLOSE` after the choice last moved.
    fn arm_projection_timer(&mut self) {
        use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
        if let Some(token) = self.projection.timer.take() {
            self.loop_handle.remove(token);
        }
        let timer = Timer::from_duration(ui::IDLE_CLOSE);
        let armed = self.loop_handle.insert_source(timer, |_, _, state| {
            state.projection.timer = None;
            let idle = state
                .projection
                .open
                .is_some_and(|o| state.now().saturating_sub(o.moved_at) >= ui::IDLE_CLOSE);
            if idle {
                tracing::info!("projection chooser: closed after a while without a change");
                state.close_projection();
            }
            TimeoutAction::Drop
        });
        match armed {
            Ok(token) => self.projection.timer = Some(token),
            Err(err) => tracing::warn!("projection chooser timer: {}", err.error),
        }
    }

    /// The panel goes, on its spring, without applying anything.
    fn close_projection(&mut self) {
        if let Some(open) = self.projection.open.take() {
            self.projection.closing = Some((self.now(), open));
        }
        if let Some(token) = self.projection.timer.take() {
            self.loop_handle.remove(token);
        }
        self.queue_redraw();
    }

    /// Applies the choice of the panel, which closes; the screens come back from black when
    /// the choice changes them (lot D-39c).
    fn apply_projection(&mut self, choice: Projection, quiet: bool) {
        let changes = self.projection_now() != Some(choice);
        self.close_projection();
        if changes && !sherlock_ui::motion::reduced() {
            self.projection.transition = Some(self.now());
        }
        self.project(choice, quiet);
    }

    /// The pointer over the panel: the card under it is lit.
    pub(crate) fn projection_motion(&mut self, at: Point<f64, Logical>) {
        let hovered = self
            .projection_main()
            .and_then(|o| self.projection_layout(&o))
            .and_then(|l| l.tiles.iter().position(|t| t.contains(at)));
        if let Some(open) = self.projection.open.as_mut()
            && open.hovered != hovered
        {
            open.hovered = hovered;
            self.queue_redraw();
        }
        let over = self
            .projection_main()
            .and_then(|o| self.plugged_layout(&o))
            .is_some_and(|b| b.button.contains(at));
        if let Some(plugged) = self.projection.plugged.as_mut()
            && plugged.hovered != over
        {
            plugged.hovered = over;
            self.queue_redraw();
        }
    }

    /// A key while the panel is open.
    pub fn projection_key(&mut self, sym: Keysym) {
        self.queue_redraw();
        let Some(open) = self.projection.open else {
            return;
        };
        let count = Projection::ALL.len();
        match sym {
            Keysym::Right | Keysym::Down | Keysym::p | Keysym::P => self.move_projection(1),
            Keysym::Left | Keysym::Up => self.move_projection(count - 1),
            Keysym::space => {
                if let Some(open) = self.projection.open.as_mut() {
                    open.do_not_disturb = !open.do_not_disturb;
                }
            }
            Keysym::Return | Keysym::KP_Enter => {
                let choice = Projection::ALL[open.selected];
                tracing::info!(choice = choice.as_str(), "projection chooser: Enter");
                self.apply_projection(choice, open.do_not_disturb);
            }
            Keysym::Escape => {
                tracing::info!("projection chooser: closed by Escape");
                self.close_projection();
            }
            _ => {}
        }
    }

    /// A click while the panel is open: on a card, its choice is applied; outside, the panel
    /// closes without a change.
    pub fn projection_click(&mut self, at: Point<f64, Logical>) {
        let Some(open) = self.projection.open else {
            return;
        };
        self.queue_redraw();
        let layout = self
            .projection_main()
            .and_then(|o| self.projection_layout(&o));
        if let Some(layout) = layout {
            if let Some(i) = layout.tiles.iter().position(|t| t.contains(at)) {
                let choice = Projection::ALL[i];
                tracing::info!(
                    choice = choice.as_str(),
                    "projection chooser: a click on a choice"
                );
                self.apply_projection(choice, open.do_not_disturb);
                return;
            }
            if layout.option.contains(at) {
                if let Some(open) = self.projection.open.as_mut() {
                    open.do_not_disturb = !open.do_not_disturb;
                }
                return;
            }
            if layout.panel.contains(at) {
                return;
            }
        }
        tracing::info!("projection chooser: closed by a click outside");
        self.close_projection();
    }

    /// A press on the bubble of a screen plugged in: « Changer » opens the chooser. Whether it
    /// took the press.
    pub(crate) fn plugged_click(&mut self, at: Point<f64, Logical>) -> bool {
        let Some(bubble) = self.projection_main().and_then(|o| self.plugged_layout(&o)) else {
            return false;
        };
        if bubble.button.contains(at) {
            self.projection.plugged = None;
            self.toggle_projection();
            return true;
        }
        bubble.rect.contains(at)
    }

    /// Applies `choice`, and Do not disturb for the time of the projection when `quiet`.
    pub fn project(&mut self, choice: Projection, quiet: bool) {
        let Some(wanted) = self.projection_wanted(choice) else {
            return;
        };
        match self.apply_screens(&wanted) {
            Ok(()) => {
                tracing::info!(choice = choice.as_str(), "projection");
                // Where each screen shows, for the log (lot Q-68).
                for (output, view) in self.views() {
                    tracing::info!(
                        screen = output.name(),
                        area = ?view.area,
                        scale = view.scale,
                        "projection: the screen shows"
                    );
                }
                self.projection.presenting =
                    matches!(choice, Projection::Duplicate | Projection::Extend);
                if let Some((_, second)) = self.projection_screens() {
                    self.remember_projection(&second, choice);
                }
                self.projection_quiet(choice != Projection::Laptop && quiet);
            }
            Err(err) => tracing::warn!(choice = choice.as_str(), "projection refused: {err}"),
        }
    }

    /// The configuration of `choice`: each screen at its current mode (its preferred one when
    /// it is off) and scale, the laptop's at the origin.
    pub fn projection_wanted(&self, choice: Projection) -> Option<Vec<Wanted>> {
        let (laptop, second) = self.projection_screens()?;
        let heads = self.heads();
        let mode_of = |o: &Output| {
            let (screen, lit) = heads.iter().find(|(s, _)| s.output == *o)?;
            lit.map(|l| l.mode)
                .or_else(|| screen.details.modes.first().copied())
                .or_else(|| o.current_mode())
        };
        let scale_of = |o: &Output| o.current_scale().fractional_scale();
        let (laptop_mode, second_mode) = (mode_of(&laptop)?, mode_of(&second)?);
        let at = |output: &Output, mode: Mode, x: i32, y: i32, scale: f64| Wanted {
            output: output.clone(),
            on: Some(Setting {
                mode: Some(mode),
                position: Some((x, y).into()),
                transform: None,
                scale: Some(scale),
            }),
        };
        let off = |output: &Output| Wanted {
            output: output.clone(),
            on: None,
        };
        let laptop_scale = scale_of(&laptop);
        let laptop_size = logical(laptop_mode, laptop_scale);
        let mut wanted = match choice {
            Projection::Laptop => vec![at(&laptop, laptop_mode, 0, 0, laptop_scale), off(&second)],
            Projection::Second => vec![
                off(&laptop),
                at(&second, second_mode, 0, 0, scale_of(&second)),
            ],
            Projection::Extend => vec![
                at(&laptop, laptop_mode, 0, 0, laptop_scale),
                at(
                    &second,
                    second_mode,
                    laptop_size.w.round() as i32,
                    0,
                    scale_of(&second),
                ),
            ],
            Projection::Duplicate => {
                // The second shows the whole of the laptop's screen: its size in points covers
                // it, centred on it.
                let (w, h) = (f64::from(second_mode.size.w), f64::from(second_mode.size.h));
                let fit = (w / laptop_size.w).min(h / laptop_size.h);
                let scale = (fit * 4.0).floor().max(2.0) / 4.0;
                let scale = scale.clamp(0.5, 4.0);
                let size = logical(second_mode, scale);
                let x = ((laptop_size.w - size.w) / 2.0).round() as i32;
                let y = ((laptop_size.h - size.h) / 2.0).round() as i32;
                vec![
                    at(&laptop, laptop_mode, 0, 0, laptop_scale),
                    at(&second, second_mode, x, y, scale),
                ]
            }
        };
        // Any other screen stays as it is.
        wanted.retain(|w| w.output == laptop || w.output == second);
        Some(wanted)
    }

    /// Switches Do not disturb on for a projection, or back off once it ends if a projection
    /// switched it on. Through `notifications.conf`, which the notifications daemon follows.
    fn projection_quiet(&mut self, on: bool) {
        let Some(path) = self.projection.notifications.clone() else {
            return;
        };
        let (mut config, _) =
            notifications_config::NotificationsConfig::load(&path).unwrap_or_default();
        let change = match (on, config.do_not_disturb, self.projection.switched_on) {
            (true, false, _) => Some(true),
            (false, true, true) => Some(false),
            _ => None,
        };
        let Some(value) = change else {
            if !on {
                self.projection.switched_on = false;
            }
            return;
        };
        config.do_not_disturb = value;
        match config.save(&path) {
            Ok(()) => self.projection.switched_on = value,
            Err(err) => tracing::warn!("Do not disturb for the projection: {err}"),
        }
    }

    /// The second screen `output` was plugged in: projected on as it was last time, if it was;
    /// it comes from black, and a bubble says how it is projected on, with « Changer » (lot
    /// D-39c).
    pub(crate) fn projection_plugged(&mut self, output: &Output) {
        let second = self
            .projection_screens()
            .is_some_and(|(_, second)| second == *output);
        if second && !sherlock_ui::motion::reduced() {
            let now = self.now();
            self.projection.arrivals.retain(|(o, _)| o != output);
            self.projection.arrivals.push((output.clone(), now));
        }
        let saved = self.saved_projection(output);
        let output = output.clone();
        // Not while the screen is being added: the hardware is busy with it.
        self.loop_handle.insert_idle(move |state| {
            if !state
                .projection_screens()
                .is_some_and(|(_, second)| second == output)
            {
                return;
            }
            if let Some(choice) = saved {
                tracing::info!(
                    screen = output.name(),
                    choice = choice.as_str(),
                    "a screen plugged in: projected on as last time"
                );
                state.project(choice, false);
            }
            let Some(choice) = state.projection_now() else {
                return;
            };
            let properties = output.physical_properties();
            let name = format!("{} {}", properties.make, properties.model);
            let name = name.trim();
            let name = if name.is_empty() || properties.make == "compositor" {
                output.name()
            } else {
                name.to_owned()
            };
            // The names come from the screen's EDID, which the screen writes: printable
            // characters only, and short.
            let name: String = name
                .chars()
                .filter(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{206f}'))
                .take(ui::BUBBLE_NAME)
                .collect();
            state.projection.plugged = Some(Plugged {
                at: state.now(),
                name,
                choice,
                hovered: false,
            });
            state.queue_redraw();
        });
    }

    /// The last screen lit was unplugged while the laptop's was off: it comes back, rather
    /// than leave the machine black.
    pub(crate) fn relight(&mut self) {
        if !self.screens.is_empty() || self.displays.off.is_empty() {
            return;
        }
        self.loop_handle.insert_idle(|state| {
            if !state.screens.is_empty() {
                return;
            }
            let Some(screen) = state.displays.off.first() else {
                return;
            };
            let wanted = Wanted {
                output: screen.output.clone(),
                on: Some(Setting {
                    mode: screen.details.modes.first().copied(),
                    position: Some((0, 0).into()),
                    ..Setting::default()
                }),
            };
            match state.apply_screens(&[wanted]) {
                Ok(()) => tracing::info!("the last screen lit is gone: the laptop's is lit again"),
                Err(err) => tracing::warn!("lighting a screen again: {err}"),
            }
            state.projection_quiet(false);
        });
    }

    /// The laptop's screen while a presentation runs (« Dupliquer » or « Étendre » chosen with
    /// Super + P, both screens still there): where notifications go (lot D-39b).
    pub fn presentation_screen(&self) -> Option<Output> {
        if !self.projection.presenting {
            return None;
        }
        let (laptop, _) = self.projection_screens()?;
        self.space.outputs().any(|o| *o == laptop).then_some(laptop)
    }

    /// The screen of a new anchored surface that names none: the one under the pointer, but
    /// the laptop's for the notifications during a presentation (lot D-39b).
    pub fn screen_for_layer(&self, namespace: &str) -> Option<Output> {
        MAIN_SCREEN_ONLY
            .contains(&namespace)
            .then(|| self.presentation_screen())
            .flatten()
            .or_else(|| self.pointer_output())
    }

    /// The screen the panel and the bubble show on: the laptop's when lit, else the other.
    pub fn projection_main(&self) -> Option<Output> {
        let (laptop, second) = self.projection_screens()?;
        let lit = |o: &Output| self.space.outputs().any(|x| x == o);
        if lit(&laptop) {
            Some(laptop)
        } else {
            lit(&second).then_some(second)
        }
    }

    /// The bubble of the screen just plugged in, on `output`, while it shows.
    pub fn plugged_layout(&self, output: &Output) -> Option<Bubble> {
        let plugged = self.projection.plugged.as_ref()?;
        if self.now().saturating_sub(plugged.at) >= ui::BUBBLE_STAYS
            || self.projection_main().as_ref() != Some(output)
        {
            return None;
        }
        let screen = self.space.output_geometry(output)?.to_f64();
        let (w, h) = (f64::from(ui::BUBBLE_WIDTH), f64::from(ui::BUBBLE_HEIGHT));
        let x = screen.loc.x + (screen.size.w - w) / 2.0;
        let y = screen.loc.y + f64::from(ui::BUBBLE_TOP);
        let rect = Rectangle::new((x, y).into(), (w, h).into());
        let (bw, bh) = (
            f64::from(ui::BUBBLE_BUTTON_WIDTH),
            f64::from(ui::BUBBLE_BUTTON_HEIGHT),
        );
        let inset = (h - bh) / 2.0;
        let button = Rectangle::new((x + w - inset - bw, y + inset).into(), (bw, bh).into());
        Some(Bubble { rect, button })
    }

    /// The panel on `output`, while it is open or closing: on the main screen only.
    pub fn projection_layout(&self, output: &Output) -> Option<Layout> {
        if self.projection.open.is_none() && self.projection.closing.is_none() {
            return None;
        }
        if self.projection_main().as_ref() != Some(output) {
            return None;
        }
        let screen = self.space.output_geometry(output)?.to_f64();
        let (tw, th, gap) = (
            f64::from(ui::CARD_WIDTH),
            f64::from(ui::CARD_HEIGHT),
            f64::from(ui::CARD_GAP),
        );
        let padding = f64::from(ui::PADDING);
        let inner = 4.0 * tw + 3.0 * gap;
        let width = inner + 2.0 * padding;
        let (title, option, between) = (
            f64::from(ui::TITLE_HEIGHT),
            f64::from(ui::OPTION_HEIGHT),
            f64::from(ui::GAP),
        );
        let height = 2.0 * padding + title + between + th + between + option;
        let x = screen.loc.x + (screen.size.w - width) / 2.0;
        let y = screen.loc.y + (screen.size.h - height) / 2.0;
        let panel = Rectangle::new((x, y).into(), (width, height).into());
        let title_rect = Rectangle::new((x + padding, y + padding).into(), (inner, title).into());
        let ty = y + padding + title + between;
        let tiles = std::array::from_fn(|i| {
            let tx = x + padding + i as f64 * (tw + gap);
            Rectangle::new((tx, ty).into(), (tw, th).into())
        });
        let option_rect = Rectangle::new(
            (x + padding, ty + th + between).into(),
            (inner, option).into(),
        );
        Some(Layout {
            panel,
            title: title_rect,
            tiles,
            option: option_rect,
        })
    }
}

/// How far the panel has appeared (or still shows while it closes) at `now`, and where the
/// highlight is between two cards. At once with reduced motion.
fn motion(open: &Open, closing: Option<Duration>, now: Duration) -> (f64, f64) {
    if sherlock_ui::motion::reduced() {
        return (if closing.is_some() { 0.0 } else { 1.0 }, 1.0);
    }
    let since = |at: Duration| now.saturating_sub(at).as_secs_f64();
    let appear = match closing {
        Some(at) => 1.0 - (since(at) / ui::CLOSE.as_secs_f64()).clamp(0.0, 1.0),
        None => 1.0 - ui::SPRING.solve(1.0, 0.0, since(open.opened_at)).0,
    };
    let t = (since(open.moved_at) / ui::SLIDE.as_secs_f64()).clamp(0.0, 1.0);
    let slide = 1.0 - (1.0 - t).powi(3);
    (appear.clamp(0.0, 1.2), slide)
}

/// A picture drawn again only when what it shows changes; `id` tells.
fn picture(
    state: &State,
    id: u64,
    draw: impl FnOnce() -> Option<tiny_skia::Pixmap>,
) -> Option<crate::picture::Picture> {
    let mut kept = state.projection.pictures.borrow_mut();
    if let Some((_, picture)) = kept.iter().find(|(k, _)| *k == id) {
        return Some(picture.clone());
    }
    let picture = crate::picture::Picture::of(draw()?, id);
    kept.push((id, picture.clone()));
    // The panel and the bubble, a few looks of each.
    if kept.len() > 8 {
        kept.remove(0);
    }
    Some(picture)
}

fn hash(what: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut hasher = std::hash::DefaultHasher::new();
    what.hash(&mut hasher);
    hasher.finish()
}

/// A glass on `output`: its picture, the glass and its border, the blur behind, its shadow.
fn glass(
    items: &mut Vec<Item>,
    view: &View,
    (rect, radius, alpha): (RectF, f32, f32),
    (parts, picture): ([Part; 4], Option<crate::picture::Picture>),
    colors: &Colors,
) {
    let frame = view.rect(rect);
    let scale = view.scale as f32;
    let radius = radius * scale;
    if let Some(picture) = picture {
        items.push(Item::Picture {
            key: Key::of(None, parts[0]),
            rect: frame,
            picture,
            alpha,
        });
    }
    items.push(Item::Shape {
        key: Key::of(None, parts[1]),
        rect: frame,
        fill: colors.panel.premultiplied(),
        border: colors.border.premultiplied(),
        border_width: scale,
        radius,
        alpha,
    });
    items.push(Item::Blur {
        key: Key::of(None, parts[2]),
        rects: crate::render::rounded_rects(frame, radius),
        alpha,
    });
    items.push(Item::Shadow {
        key: Key::of(None, parts[3]),
        shadow: crate::render::Shadow::of(frame, view.scale),
        color: color::palette().shadow.premultiplied(),
        radius,
        alpha,
    });
}

/// The chooser, the bubble of a screen plugged in, and the black a change of the screens comes
/// back from, on `output`, in front of the desktop; whether something moves.
pub(crate) fn push_items(
    items: &mut Vec<Item>,
    state: &State,
    (output, view): (&Output, &View),
    now: Duration,
) -> bool {
    let colors = Colors::of(color::palette());
    let mut moving = false;
    // The screens changed, or this one was just plugged in: back from black.
    let black = |since: Duration, span: Duration| {
        let t = now.saturating_sub(since).as_secs_f64() / span.as_secs_f64();
        (t < 1.0).then_some((1.0 - t * t) as f32)
    };
    let fade = state
        .projection
        .transition
        .and_then(|at| black(at, ui::TRANSITION))
        .into_iter()
        .chain(
            state
                .projection
                .arrivals
                .iter()
                .filter(|(o, _)| o == output)
                .filter_map(|(_, at)| black(*at, ui::ARRIVAL)),
        )
        .fold(0.0f32, f32::max);
    if fade > 0.0 {
        moving = true;
        let dark = sherlock_ui::screen_off::BLACK.premultiplied();
        items.push(Item::Shape {
            key: Key::of(None, Part::Projection(9)),
            rect: view.frame,
            fill: dark,
            border: dark,
            border_width: 0.0,
            radius: 0.0,
            alpha: fade,
        });
    }
    // The panel, open or closing.
    let open = state
        .projection
        .open
        .map(|o| (o, None))
        .or(state.projection.closing.map(|(at, o)| (o, Some(at))));
    if let (Some((open, closing)), Some(layout)) = (open, state.projection_layout(output)) {
        // Once per screen and opening, in the log: where the panel shows, and how (lot Q-67).
        {
            let mut drawn = state.projection.drawn.borrow_mut();
            if !drawn.contains(&output.name()) {
                drawn.push(output.name());
                tracing::info!(
                    screen = output.name(),
                    scale = view.scale,
                    panel = ?view.rect(layout.panel),
                    frame = ?view.frame,
                    "projection chooser drawn"
                );
            }
        }
        let (appear, slide) = motion(&open, closing, now);
        let current = state
            .projection_now()
            .and_then(|p| Projection::ALL.iter().position(|q| *q == p));
        let look = crate::projection_draw::Look {
            scale: view.scale as f32,
            selected: open.selected,
            previous: open.previous,
            slide: slide as f32,
            hovered: open.hovered,
            current,
            do_not_disturb: open.do_not_disturb,
            labels: Projection::ALL.map(|p| label(p).to_owned()),
            title: text::TITLE.get().to_owned(),
            option: match open.do_not_disturb {
                true => text::DO_NOT_DISTURB_ON.get().to_owned(),
                false => text::DO_NOT_DISTURB_OFF.get().to_owned(),
            },
        };
        let id = hash(format!("{look:?}{colors:?}{:?}", layout.panel.size));
        let picture = picture(state, id, || {
            crate::projection_draw::panel(layout.panel, &layout.tiles, &colors, &look)
        });
        // It grows from its centre as it appears.
        let grow =
            f64::from(ui::APPEAR_SCALE) + (1.0 - f64::from(ui::APPEAR_SCALE)) * appear.min(1.0);
        let center = layout.panel.loc + layout.panel.size.downscale(2.0).to_point();
        let size = layout.panel.size.upscale(grow);
        let rect = Rectangle::new(center - size.downscale(2.0).to_point(), size);
        let alpha = appear.clamp(0.0, 1.0) as f32;
        let parts = [
            Part::Projection(0),
            Part::Projection(1),
            Part::Projection(2),
            Part::Projection(3),
        ];
        glass(
            items,
            view,
            (rect, ui::RADIUS, alpha),
            (parts, picture),
            &colors,
        );
        moving |= alpha < 1.0
            || slide < 1.0
            || closing.is_some_and(|at| now.saturating_sub(at) < ui::CLOSE);
    }
    // The bubble of a screen plugged in.
    if let (Some(plugged), Some(bubble)) = (&state.projection.plugged, state.plugged_layout(output))
    {
        let since = now.saturating_sub(plugged.at);
        let edge = |t: Duration| (t.as_secs_f64() / ui::CLOSE.as_secs_f64()).clamp(0.0, 1.0);
        let alpha = edge(since).min(edge(ui::BUBBLE_STAYS.saturating_sub(since))) as f32;
        let sentence = text::plugged(&plugged.name, label(plugged.choice));
        let change = text::CHANGE.get();
        let scale = view.scale as f32;
        let id = hash(format!(
            "{sentence}{change}{scale}{}{colors:?}",
            plugged.hovered
        ));
        let picture = picture(state, id, || {
            crate::projection_draw::bubble(
                bubble.rect,
                bubble.button,
                &colors,
                (scale, &sentence, change, plugged.hovered),
            )
        });
        let parts = [
            Part::Projection(4),
            Part::Projection(5),
            Part::Projection(6),
            Part::Projection(7),
        ];
        glass(
            items,
            view,
            (bubble.rect, ui::BUBBLE_RADIUS, alpha),
            (parts, picture),
            &colors,
        );
        moving = true;
    }
    moving
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_appears_and_the_highlight_slides() {
        let open = Open {
            selected: 1,
            previous: 0,
            opened_at: Duration::ZERO,
            moved_at: Duration::from_millis(100),
            do_not_disturb: true,
            hovered: None,
        };
        assert_eq!(motion(&open, None, Duration::ZERO).0, 0.0);
        assert!((motion(&open, None, Duration::from_secs(2)).0 - 1.0).abs() < 0.01);
        let (_, half) = motion(&open, None, Duration::from_millis(100) + ui::SLIDE / 2);
        assert!(half > 0.5 && half < 1.0, "{half}");
        let closing = Duration::from_secs(3);
        assert_eq!(motion(&open, Some(closing), closing + ui::CLOSE).0, 0.0);
        assert_eq!(label(Projection::Extend), text::EXTEND.get());
    }
}
