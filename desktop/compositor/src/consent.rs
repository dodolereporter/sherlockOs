//! The consent window of Sherlock (lot A-11b, ADR 0031): `sherlockd` asks, on a private socket
//! of the compositor's, whether a tool that is not a read may run; the compositor draws the
//! window itself and answers on that socket.
//!
//! - **Drawn by the compositor**, in front of everything, the overlay layer and the screenshot
//!   tool included: no client draws it, nothing draws above it. Its texts are ours; the tool's
//!   name and arguments are shown as text, cut, never as a client's surface.
//! - **Its input is reserved**: while it is shown, no client has the keyboard nor the pointer
//!   (as in Mission Control), popups are dismissed, and every key goes to it. A client cannot
//!   click it: Wayland has no request for that.
//! - **Refused by default**: Escape, « Refuser », the asking process gone (its socket closed)
//!   all refuse or withdraw. Its buttons do nothing for `consent::ARMING` after it appears.
//! - **The reinforced consent** of a destructive tool: « Autoriser » held for `consent::HOLD`;
//!   Enter does not grant it.
//!
//! - **A plan** (lot A-21): its steps one under the other, each with its tool, what it does and
//!   its arguments; « Autoriser » accepts the whole, and each destructive step is confirmed by
//!   its own button, held for `consent::HOLD`. A destructive step not confirmed is not covered:
//!   `sherlockd` asks it again when it comes.
//!
//! Protocol: one JSON object per line. Asked: `{"id": 7, "tool": "empty_trash", "level":
//! "destructive", "arguments": "{…}"}`, `level` being `action` or `destructive`, or a plan,
//! `{"id": 8, "plan": [{"tool", "level", "arguments"}]}`, `level` also `read`, 12 steps at most.
//! Answered: `{"id": 7, "decision": "granted"}` or `"denied"`, with `"held": [bool]` for a plan,
//! each destructive step confirmed. Anything else closes the connection.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use sherlock_ui::color;
use sherlock_ui::consent::{self as ui, Colors, text};
use smithay::{
    input::keyboard::Keysym,
    output::Output,
    reexports::{
        calloop::{EventLoop, Interest, Mode, PostAction, RegistrationToken, generic::Generic},
        rustix,
        wayland_server::ListeningSocket,
    },
    utils::{Logical, Point, Rectangle},
};

use crate::{
    State,
    damage::{Key, Part},
    mission_control::{Label, RectF},
    output::View,
    render::Item,
};

/// Bytes of one request at most, a line: more closes the connection.
const MAX_LINE: usize = 8 * 1024;
/// Requests waiting, for one connection and in all: more are refused at once.
const MAX_PENDING: usize = 4;
const MAX_QUEUE: usize = 16;
/// Characters of a tool name shown.
const MAX_TOOL: usize = 128;

/// Who may ask, here and on the windows socket (lot A-12): `sherlockd` of this user (the
/// session), or any process of this user (tests).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Peers {
    #[default]
    Sherlockd,
    SameUser,
}

/// What a request asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Read,
    Action,
    Destructive,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    id: u64,
    tool: String,
    level: Level,
    arguments: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AskedStep {
    tool: String,
    level: Level,
    arguments: String,
}

/// A plan asked at once (lot A-21).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AskedPlan {
    id: u64,
    plan: Vec<AskedStep>,
}

/// A step of a plan, as shown, and whether its own button was held (a destructive step).
#[derive(Debug)]
struct Step {
    tool: String,
    level: Level,
    arguments: String,
    confirmed: bool,
}

/// A request waiting for the user, and the connection to answer on.
#[derive(Debug)]
struct Pending {
    conn: u64,
    id: u64,
    tool: String,
    level: Level,
    arguments: String,
    /// The steps of a plan; empty for one call.
    plan: Vec<Step>,
}

/// A button of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Allow,
    Deny,
    /// The button of a destructive step of a plan, from 0.
    Step(usize),
}

/// The consent socket, its connections and the requests waiting, the first one shown.
#[derive(Default)]
pub(crate) struct Consents {
    peers: Peers,
    listener: Option<RegistrationToken>,
    conns: Vec<(u64, UnixStream, RegistrationToken)>,
    queue: VecDeque<Pending>,
    next_conn: u64,
    /// When the first request was shown, for `ARMING`.
    shown_at: Option<Duration>,
    /// The button pressed held down since: « Autoriser » of a destructive call, or a
    /// destructive step of a plan.
    held: Option<Duration>,
    /// The button a press began on, once armed: a release grants or refuses only there.
    pressed: Option<Choice>,
    hovered: Option<Choice>,
}

/// The socket next to the Wayland socket at `socket`: `<name>-consent`.
pub fn socket_path(socket: &Path) -> PathBuf {
    let mut name = socket.file_name().unwrap_or_default().to_owned();
    name.push("-consent");
    socket.with_file_name(name)
}

/// Whether the process at the other end of `stream` may ask.
pub(crate) fn allowed(stream: &UnixStream, peers: Peers) -> bool {
    let Ok(peer) = rustix::net::sockopt::socket_peercred(stream) else {
        return false;
    };
    if peer.uid != rustix::process::getuid() {
        return false;
    }
    match peers {
        Peers::SameUser => true,
        Peers::Sherlockd => {
            let exe = format!("/proc/{}/exe", peer.pid.as_raw_nonzero());
            let program = std::fs::read_link(exe).ok();
            let name = program
                .as_deref()
                .and_then(Path::file_name)
                .and_then(|n| n.to_str());
            name.is_some_and(|n| n.strip_suffix(" (deleted)").unwrap_or(n) == "sherlockd")
        }
    }
}

/// Whether `c` would show a text other than the one used: the control characters, the line
/// and paragraph separators, the zero-width and bidirectional marks. `sherlockd` escapes them
/// (`\u202e`); one that still comes is shown as « ? », never dropped nor applied.
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{2028}' | '\u{2029}' | '\u{200b}'..='\u{200f}' | '\u{feff}' | '\u{061c}'
        )
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `text` with every hidden character shown as « ? ».
fn visible(text: &str) -> String {
    text.chars()
        .map(|c| if hidden(c) { '?' } else { c })
        .collect()
}

/// `text` cut to `max` characters, « … » at the end when cut.
fn cut(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

/// The arguments on lines of `ARGUMENT_COLUMNS` characters, `ARGUMENT_LINES` at most.
fn argument_lines(arguments: &str) -> Vec<String> {
    let chars: Vec<char> = visible(arguments).chars().collect();
    let mut lines: Vec<String> = chars
        .chunks(ui::ARGUMENT_COLUMNS)
        .map(|c| c.iter().collect())
        .collect();
    if lines.len() > ui::ARGUMENT_LINES {
        lines.truncate(ui::ARGUMENT_LINES);
        if let Some(last) = lines.last_mut() {
            last.pop();
            last.push('…');
        }
    }
    lines
}

impl State {
    /// Opens the consent socket next to the Wayland socket at `socket`, for `peers`.
    pub fn listen_consent_next_to(
        &mut self,
        socket: &Path,
        peers: Peers,
        event_loop: &EventLoop<'static, State>,
    ) -> Result<(), crate::Error> {
        let path = socket_path(socket);
        let listening = ListeningSocket::bind_absolute(path.clone())?;
        let source = Generic::new(listening, Interest::READ, Mode::Level);
        let token = event_loop
            .handle()
            .insert_source(source, |_, socket, state| {
                while let Some(stream) = socket.accept()? {
                    state.accept_consent(stream);
                }
                Ok(PostAction::Continue)
            })
            .map_err(|err| err.error)?;
        self.consent.peers = peers;
        self.consent.listener = Some(token);
        tracing::info!(?path, "consent socket open");
        Ok(())
    }

    /// Removes the consent socket and closes its connections: what waits is refused.
    pub(crate) fn stop_consent_socket(&mut self) {
        if let Some(token) = self.consent.listener.take() {
            self.loop_handle.remove(token);
        }
        for (_, _, token) in std::mem::take(&mut self.consent.conns) {
            self.loop_handle.remove(token);
        }
        self.consent.queue.clear();
    }

    fn accept_consent(&mut self, stream: UnixStream) {
        if !allowed(&stream, self.consent.peers) {
            tracing::warn!("consent socket: a process that is not sherlockd refused");
            return;
        }
        let (Ok(reader), Ok(())) = (stream.try_clone(), stream.set_nonblocking(true)) else {
            return;
        };
        let conn = self.consent.next_conn;
        self.consent.next_conn += 1;
        let mut buffer = Vec::new();
        let source = Generic::new(reader, Interest::READ, Mode::Level);
        let inserted = self
            .loop_handle
            .insert_source(source, move |_, reader, state| {
                let mut chunk = [0u8; 4096];
                // SAFETY: the stream is only read, never closed, while the source holds it.
                let reader = unsafe { reader.get_mut() };
                loop {
                    match reader.read(&mut chunk) {
                        Ok(0) => {
                            state.consent_gone(conn);
                            return Ok(PostAction::Remove);
                        }
                        Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                        Err(_) => {
                            state.consent_gone(conn);
                            return Ok(PostAction::Remove);
                        }
                    }
                }
                while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = buffer.drain(..=end).collect();
                    if !state.consent_asked(conn, &line) {
                        state.consent_gone(conn);
                        return Ok(PostAction::Remove);
                    }
                }
                if buffer.len() > MAX_LINE {
                    state.consent_gone(conn);
                    return Ok(PostAction::Remove);
                }
                Ok(PostAction::Continue)
            });
        match inserted {
            Ok(token) => self.consent.conns.push((conn, stream, token)),
            Err(err) => tracing::warn!("consent connection: {}", err.error),
        }
    }

    /// A line from connection `conn`: a request, queued. `false` for anything malformed.
    fn consent_asked(&mut self, conn: u64, line: &[u8]) -> bool {
        if line.len() > MAX_LINE {
            return false;
        }
        let asked = match serde_json::from_slice::<Asked>(line) {
            Ok(asked) if asked.level != Level::Read => asked,
            Ok(_) => return false,
            Err(_) => match serde_json::from_slice::<AskedPlan>(line) {
                Ok(plan) => return self.plan_asked(conn, plan),
                Err(_) => return false,
            },
        };
        let of_conn = self.consent.queue.iter().filter(|p| p.conn == conn).count();
        if of_conn >= MAX_PENDING || self.consent.queue.len() >= MAX_QUEUE {
            self.consent_reply(conn, asked.id, false, None);
            return true;
        }
        let was_shown = self.consent_shown();
        self.consent.queue.push_back(Pending {
            conn,
            id: asked.id,
            // Shown as text, on one line: no control character from the asker.
            tool: cut(&visible(&asked.tool), MAX_TOOL),
            level: asked.level,
            arguments: asked.arguments,
            plan: Vec::new(),
        });
        if !was_shown {
            self.consent_appears();
        }
        true
    }

    /// A plan from connection `conn` (lot A-21), queued like one request: 1 to
    /// `MAX_PLAN_STEPS` steps, or the connection closes.
    fn plan_asked(&mut self, conn: u64, plan: AskedPlan) -> bool {
        if !(1..=ui::MAX_PLAN_STEPS).contains(&plan.plan.len()) {
            return false;
        }
        let of_conn = self.consent.queue.iter().filter(|p| p.conn == conn).count();
        if of_conn >= MAX_PENDING || self.consent.queue.len() >= MAX_QUEUE {
            self.consent_reply(conn, plan.id, false, None);
            return true;
        }
        let was_shown = self.consent_shown();
        let level = plan
            .plan
            .iter()
            .map(|s| s.level)
            .max()
            .unwrap_or(Level::Action);
        let steps = plan
            .plan
            .into_iter()
            .map(|s| Step {
                tool: cut(&visible(&s.tool), MAX_TOOL),
                level: s.level,
                arguments: s.arguments,
                confirmed: false,
            })
            .collect();
        self.consent.queue.push_back(Pending {
            conn,
            id: plan.id,
            tool: String::new(),
            level,
            arguments: String::new(),
            plan: steps,
        });
        if !was_shown {
            self.consent_appears();
        }
        true
    }

    /// The asking process is gone: its requests are withdrawn, unanswered.
    fn consent_gone(&mut self, conn: u64) {
        let front = self.consent.queue.front().map(|p| p.conn);
        self.consent.queue.retain(|p| p.conn != conn);
        if let Some(at) = self.consent.conns.iter().position(|c| c.0 == conn) {
            self.consent.conns.remove(at);
        }
        if front == Some(conn) {
            self.consent_next();
        }
    }

    /// Answers request `id` on `conn`; `held`: a plan's destructive steps confirmed.
    fn consent_reply(&mut self, conn: u64, id: u64, granted: bool, held: Option<Vec<bool>>) {
        let decision = if granted { "granted" } else { "denied" };
        let mut answer = serde_json::json!({ "id": id, "decision": decision });
        if let Some(held) = held {
            answer["held"] = serde_json::json!(held);
        }
        let line = format!("{answer}\n");
        let written = self.consent.conns.iter_mut().find(|c| c.0 == conn);
        if let Some((_, stream, _)) = written
            && let Err(error) = stream.write_all(line.as_bytes())
        {
            tracing::warn!(%error, "consent answer not sent");
        }
    }

    /// The first request is answered: `granted` or not.
    fn consent_answer(&mut self, granted: bool) {
        let Some(pending) = self.consent.queue.pop_front() else {
            return;
        };
        tracing::info!(
            tool = pending.tool,
            granted,
            steps = pending.plan.len(),
            "consent answered"
        );
        let held = (!pending.plan.is_empty()).then(|| {
            pending
                .plan
                .iter()
                .map(|s| granted && s.level == Level::Destructive && s.confirmed)
                .collect()
        });
        self.consent_reply(pending.conn, pending.id, granted, held);
        self.consent_next();
    }

    /// The next request comes, or the window goes and the keyboard goes back.
    fn consent_next(&mut self) {
        self.consent.held = None;
        self.consent.hovered = None;
        self.consent.pressed = None;
        if self.consent.queue.is_empty() {
            self.consent.shown_at = None;
            self.queue_redraw();
            self.focus(self.top_window());
            self.refresh_pointer_focus();
        } else {
            self.consent_appears();
        }
    }

    /// The window appears, or shows again once the session is unlocked: popups dismissed, the
    /// keyboard and the pointer taken from clients, the buttons armed again only after
    /// `ARMING` (a key or a click meant for the lock screen grants nothing).
    pub(crate) fn consent_appears(&mut self) {
        self.consent.shown_at = Some(self.now());
        self.consent.held = None;
        self.consent.pressed = None;
        self.queue_redraw();
        self.dismiss_popups();
        self.set_keyboard_focus(None);
        if let Some(pointer) = self.seat.get_pointer() {
            let time = self.now().as_millis() as u32;
            self.pointer_motion(pointer.current_location(), time);
        }
    }

    /// The consent window is shown: a request waits, and the session is not locked.
    pub fn consent_shown(&self) -> bool {
        !self.consent.queue.is_empty() && !self.is_locked()
    }

    /// The buttons act: past `ARMING` since the window appeared.
    fn consent_armed(&self) -> bool {
        let shown = self.consent.shown_at.unwrap_or_default();
        self.now().saturating_sub(shown) >= ui::ARMING
    }

    /// A key while the window is shown: Escape refuses, Enter grants an action-level request,
    /// or a plan (its destructive steps covered only when their own button was held).
    pub(crate) fn consent_key(&mut self, sym: Keysym) {
        let front = self.consent.queue.front();
        let enter = front.is_some_and(|p| p.level == Level::Action || !p.plan.is_empty());
        match sym {
            Keysym::Escape if self.consent_armed() => self.consent_answer(false),
            Keysym::Return | Keysym::KP_Enter if self.consent_armed() && enter => {
                self.consent_answer(true);
            }
            _ => {}
        }
    }

    /// The pointer moved to `at`: which button it is over.
    pub(crate) fn consent_motion(&mut self, at: Point<f64, Logical>) {
        let hovered = self.consent_target(at);
        if hovered != self.consent.hovered {
            self.consent.hovered = hovered;
            // A hold counts only while the pointer stays on the button pressed.
            if hovered != self.consent.pressed {
                self.consent.held = None;
            }
            self.queue_redraw();
        }
    }

    /// A button of the mouse at `at`. A press counts once the window is armed; its release
    /// acts only on the button it began on: a press already under way when the window appeared
    /// (a drag), released over « Autoriser », grants nothing.
    pub(crate) fn consent_button(&mut self, pressed: bool, at: Point<f64, Logical>) {
        let target = self.consent_target(at);
        let front = self.consent.queue.front();
        let level = front.map(|p| p.level);
        let plan = front.is_some_and(|p| !p.plan.is_empty());
        let now = self.now();
        if pressed {
            self.consent.pressed = target.filter(|_| self.consent_armed());
            self.consent.held = match self.consent.pressed {
                Some(Choice::Allow) => (!plan && level == Some(Level::Destructive)).then_some(now),
                Some(Choice::Step(_)) => Some(now),
                _ => None,
            };
        } else {
            let began = self.consent.pressed.take();
            let held = self.consent.held.take();
            let long_enough = held.is_some_and(|since| now.saturating_sub(since) >= ui::HOLD);
            match (target.filter(|t| began == Some(*t)), level) {
                (Some(Choice::Step(index)), _) => {
                    if long_enough
                        && let Some(step) = self
                            .consent
                            .queue
                            .front_mut()
                            .and_then(|p| p.plan.get_mut(index))
                    {
                        step.confirmed = true;
                    }
                }
                (Some(Choice::Allow), _) if plan => self.consent_answer(true),
                (Some(Choice::Allow), Some(Level::Destructive)) => {
                    if long_enough {
                        self.consent_answer(true);
                    }
                }
                (Some(Choice::Allow), Some(Level::Action)) => self.consent_answer(true),
                (Some(Choice::Deny), _) => self.consent_answer(false),
                _ => {}
            }
        }
        self.queue_redraw();
    }

    /// The button under `at`, on whichever screen.
    pub fn consent_target(&self, at: Point<f64, Logical>) -> Option<Choice> {
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        outputs.iter().find_map(|output| {
            let layout = self.consent_layout(output)?;
            let steps = layout
                .steps
                .iter()
                .map(|(i, rect, _)| (Choice::Step(*i), *rect));
            [(Choice::Allow, layout.allow), (Choice::Deny, layout.deny)]
                .into_iter()
                .chain(steps)
                .find(|(_, rect)| rect.contains(at))
                .map(|(choice, _)| choice)
        })
    }

    /// Where the window and its parts are on `output`, in the space.
    pub fn consent_layout(&self, output: &Output) -> Option<ConsentLayout> {
        let pending = self
            .consent
            .queue
            .front()
            .filter(|_| self.consent_shown())?;
        let screen = self.space.output_geometry(output)?.to_f64();
        // The lines; for a plan, the line of each destructive step, which has its button.
        let mut lines;
        let mut step_lines = Vec::new();
        if pending.plan.is_empty() {
            lines = vec![text::TITLE.get().to_owned(), text::tool(&pending.tool)];
            lines.extend(argument_lines(&pending.arguments));
            lines.push(match pending.level {
                Level::Read | Level::Action => text::ACTION.get().to_owned(),
                Level::Destructive => format!("{} {}", text::DESTRUCTIVE, text::HOLD),
            });
        } else {
            lines = vec![text::PLAN_TITLE.get().to_owned()];
            for (i, step) in pending.plan.iter().enumerate() {
                let level = match step.level {
                    Level::Read => text::READ.get(),
                    Level::Action => text::CHANGES.get(),
                    Level::Destructive => text::ERASES.get(),
                };
                if step.level == Level::Destructive {
                    step_lines.push((i, lines.len(), step.confirmed));
                }
                // The step's line leaves room for its button; its arguments on two lines at
                // most (`sherlockd` already cut each long value in its middle).
                lines.push(cut(&text::step(i + 1, &step.tool, level), 44));
                let arguments = argument_lines(&step.arguments);
                let kept = arguments.len().min(2);
                for (n, part) in arguments.iter().take(kept).enumerate() {
                    let more = n + 1 == kept && arguments.len() > kept;
                    let part = if more {
                        format!(
                            "{}…",
                            part.chars()
                                .take(ui::ARGUMENT_COLUMNS - 1)
                                .collect::<String>()
                        )
                    } else {
                        part.clone()
                    };
                    lines.push(format!("  {part}"));
                }
            }
            lines.push(text::PLAN_HINT.get().to_owned());
            if !step_lines.is_empty() {
                lines.push(text::PLAN_HOLD.get().to_owned());
            }
        }
        let line = f64::from(ui::LINE_HEIGHT + ui::LINE_GAP);
        let (padding, width) = (f64::from(ui::PADDING), f64::from(ui::WIDTH));
        let buttons = f64::from(ui::BUTTON_HEIGHT);
        let height = 2.0 * padding + lines.len() as f64 * line + padding + buttons;
        let x = screen.loc.x + (screen.size.w - width) / 2.0;
        // A long plan on a small screen starts at its top rather than above it.
        let y = screen.loc.y + ((screen.size.h - height) / 2.0).max(0.0);
        let panel = Rectangle::new((x, y).into(), (width, height).into());
        let step_width = f64::from(ui::STEP_BUTTON_WIDTH);
        let steps = step_lines
            .into_iter()
            .map(|(index, at, confirmed)| {
                let top = y + padding + at as f64 * line;
                let loc = (x + width - padding - step_width, top);
                let rect =
                    Rectangle::new(loc.into(), (step_width, f64::from(ui::LINE_HEIGHT)).into());
                (index, rect, confirmed)
            })
            .collect();
        let (bw, gap) = (f64::from(ui::BUTTON_WIDTH), f64::from(ui::BUTTON_GAP));
        let by = y + height - padding - buttons;
        let allow = Rectangle::new((x + width - padding - bw, by).into(), (bw, buttons).into());
        let deny = Rectangle::new((allow.loc.x - gap - bw, by).into(), (bw, buttons).into());
        Some(ConsentLayout {
            screen,
            panel,
            lines,
            allow,
            deny,
            destructive: pending.plan.is_empty() && pending.level == Level::Destructive,
            steps,
        })
    }
}

/// The window on one screen.
#[derive(Debug, Clone)]
pub struct ConsentLayout {
    pub screen: RectF,
    pub panel: RectF,
    pub lines: Vec<String>,
    pub allow: RectF,
    pub deny: RectF,
    pub destructive: bool,
    /// The button of each destructive step of a plan: its step, where, whether confirmed.
    pub steps: Vec<(usize, RectF, bool)>,
}

/// The window on `output`, in front of everything, and whether it moves (a hold under way).
pub(crate) fn push_items(
    items: &mut Vec<Item>,
    state: &State,
    (output, view): (&Output, &View),
) -> bool {
    let Some(layout) = state.consent_layout(output) else {
        return false;
    };
    let colors = Colors::of(color::palette());
    let scale = view.scale as f32;
    let mut part = 0;
    let mut shape = |items: &mut Vec<Item>, rect: RectF, fill: color::Color, radius: f32| {
        items.push(Item::Shape {
            key: Key::of(None, Part::Consent(part)),
            rect: view.rect(rect),
            fill: fill.premultiplied(),
            border: fill.premultiplied(),
            border_width: 0.0,
            radius: radius * scale,
            alpha: 1.0,
        });
        part += 1;
    };
    let mut labels = 0;
    let mut label = |items: &mut Vec<Item>, rect: RectF, text: &str, bg, fg| {
        let at = view.rect(rect);
        items.push(Item::Label {
            key: Key::of(None, Part::ConsentLabel(labels)),
            rect: at,
            label: Label {
                text: text.to_owned(),
                size: (at.size.w.max(1) as u32, at.size.h.max(1) as u32),
                scale,
                background: bg,
                color: fg,
                icon: None,
            },
            alpha: 1.0,
        });
        labels += 1;
    };
    let held = state.consent.held.map(|since| {
        let ratio = state.now().saturating_sub(since).as_secs_f64() / ui::HOLD.as_secs_f64();
        ratio.min(1.0)
    });
    // Front to back: the buttons' texts, the hold's fill, the buttons, the lines, the panel,
    // the scrim over the whole screen.
    let allow_color = if layout.destructive {
        colors.danger
    } else {
        colors.allow
    };
    label(
        items,
        layout.allow,
        text::ALLOW.get(),
        allow_color,
        colors.on_button,
    );
    label(
        items,
        layout.deny,
        text::DENY.get(),
        colors.deny,
        colors.text,
    );
    for (_, rect, confirmed) in &layout.steps {
        let (name, bg) = if *confirmed {
            (text::CONFIRMED.get(), colors.allow)
        } else {
            (text::HOLD_STEP.get(), colors.danger)
        };
        label(items, *rect, name, bg, colors.on_button);
    }
    // The hold's fill, under the button being held.
    let holding = match state.consent.pressed {
        Some(Choice::Step(index)) => layout.steps.iter().find(|s| s.0 == index).map(|s| s.1),
        _ => Some(layout.allow),
    };
    if let (Some(ratio), Some(button)) = (held, holding) {
        let mut fill = button;
        fill.size.h = 4.0;
        fill.loc.y += button.size.h - 4.0;
        fill.size.w *= ratio;
        shape(items, fill, colors.on_button, 2.0);
    }
    let (padding, line) = (
        f64::from(ui::PADDING),
        f64::from(ui::LINE_HEIGHT + ui::LINE_GAP),
    );
    for (i, text) in layout.lines.iter().enumerate() {
        let y = layout.panel.loc.y + padding + i as f64 * line;
        let rect = Rectangle::new(
            (layout.panel.loc.x + padding, y).into(),
            (
                layout.panel.size.w - 2.0 * padding,
                f64::from(ui::LINE_HEIGHT),
            )
                .into(),
        );
        let fg = if i == 0 {
            colors.text
        } else {
            colors.secondary
        };
        label(items, rect, text, colors.panel, fg);
    }
    shape(items, layout.panel, colors.panel, ui::RADIUS);
    shape(items, layout.screen, colors.scrim, 0.0);
    held.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_character_is_shown_never_applied() {
        let lines = argument_lines("{\"chemin\":\"facture\u{202e}txt.exe\u{200b}\u{2066}\"}");
        assert_eq!(lines, ["{\"chemin\":\"facture?txt.exe??\"}"]);
        assert_eq!(visible("vider\u{061c}\ncorbeille"), "vider??corbeille");
    }

    #[test]
    fn the_arguments_are_cut_and_never_break_a_line() {
        let lines = argument_lines(&format!("{{\"a\":\"x\ny\"}}{}", "z".repeat(500)));
        assert_eq!(lines.len(), ui::ARGUMENT_LINES);
        assert!(lines.iter().all(|l| !l.contains('\n')));
        assert!(lines.last().unwrap().ends_with('…'));
        assert_eq!(
            cut("é".repeat(300).as_str(), MAX_TOOL).chars().count(),
            MAX_TOOL + 1
        );
        assert_eq!(
            socket_path(Path::new("/run/user/1000/wayland-1")),
            Path::new("/run/user/1000/wayland-1-consent")
        );
    }
}
