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
use sherlock_ui::consent::{self as ui, Colors};
use sherlock_ui::consent_steps::{self as steps, Described, describe, visible};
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
    mission_control::RectF,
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
    /// The « Détails » of a step, from 0: its arguments shown or hidden (lot A-21b).
    Details(usize),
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
    /// The steps whose « Détails » are open, and how far the steps are scrolled (lot A-21b).
    open: Vec<usize>,
    scroll: f64,
    /// The last picture drawn, and what it was drawn from.
    drawn: std::cell::RefCell<Option<(u64, crate::picture::Picture)>>,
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

/// `text` cut to `max` characters, « … » at the end when cut.
fn cut(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

/// The arguments as they came, made visible, on lines of `DETAILS_COLUMNS` characters,
/// `DETAILS_LINES` at most: the rest ends with « … ». What « Détails » shows.
fn argument_lines(arguments: &str) -> Vec<String> {
    let chars: Vec<char> = visible(arguments).chars().collect();
    let mut lines: Vec<String> = chars
        .chunks(ui::DETAILS_COLUMNS)
        .map(|c| c.iter().collect())
        .collect();
    if lines.len() > ui::DETAILS_LINES {
        lines.truncate(ui::DETAILS_LINES);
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
        self.consent.open.clear();
        self.consent.scroll = 0.0;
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
                (Some(Choice::Details(index)), _) => {
                    let open = &mut self.consent.open;
                    match open.iter().position(|i| *i == index) {
                        Some(at) => {
                            open.remove(at);
                        }
                        None => open.push(index),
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

    /// The button under `at`, on whichever screen: a step's button or « Détails » only where
    /// the steps show, not scrolled out of the viewport.
    pub fn consent_target(&self, at: Point<f64, Logical>) -> Option<Choice> {
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        outputs.iter().find_map(|output| {
            let layout = self.consent_layout(output)?;
            let inside = |rect: &RectF| layout.viewport.contains(at) && rect.contains(at);
            let steps = layout
                .steps
                .iter()
                .filter(|(_, rect, _)| inside(rect))
                .map(|(i, rect, _)| (Choice::Step(*i), *rect));
            let details = layout
                .details_toggles
                .iter()
                .filter(|(_, rect)| inside(rect))
                .map(|(i, rect)| (Choice::Details(*i), *rect));
            [(Choice::Allow, layout.allow), (Choice::Deny, layout.deny)]
                .into_iter()
                .chain(steps)
                .chain(details)
                .find(|(_, rect)| rect.contains(at))
                .map(|(choice, _)| choice)
        })
    }

    /// The wheel over the window: its steps scroll, within their bounds.
    pub fn consent_scroll(&mut self, amount: f64) {
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        let max = outputs
            .iter()
            .filter_map(|o| self.consent_layout(o))
            .map(|l| l.max_scroll)
            .fold(0.0, f64::max);
        let scroll = (self.consent.scroll + amount).clamp(0.0, max);
        if scroll != self.consent.scroll {
            self.consent.scroll = scroll;
            self.queue_redraw();
        }
    }

    /// Where the window and its parts are on `output`, in the space.
    pub fn consent_layout(&self, output: &Output) -> Option<ConsentLayout> {
        let pending = self
            .consent
            .queue
            .front()
            .filter(|_| self.consent_shown())?;
        let screen = self.space.output_geometry(output)?.to_f64();
        let single = pending.plan.is_empty();
        // The steps: one for a single call.
        let asked: Vec<(&str, Level, &str, bool)> = if single {
            vec![(&pending.tool, pending.level, &pending.arguments, false)]
        } else {
            pending
                .plan
                .iter()
                .map(|s| (s.tool.as_str(), s.level, s.arguments.as_str(), s.confirmed))
                .collect()
        };
        let (pad, width) = (f64::from(ui::PADDING), f64::from(ui::WIDTH));
        let x = screen.loc.x + (screen.size.w - width) / 2.0;
        let inner = width - 2.0 * pad;
        // Each step, laid out from the top of the content.
        let row_pad = f64::from(ui::ROW_PADDING);
        let text_left = row_pad + f64::from(ui::ICON_DISC + ui::ICON_GAP);
        let mut rows = Vec::new();
        let mut top = 0.0;
        for (index, (tool, level, arguments, confirmed)) in asked.iter().enumerate() {
            let said: Described = describe(tool, arguments);
            let hold = !single && *level == Level::Destructive;
            let hold_room = if hold {
                f64::from(ui::HOLD_WIDTH) + row_pad
            } else {
                0.0
            };
            let room = inner - text_left - row_pad - hold_room;
            let lines = crate::consent_draw::wrap(&said.segments, room);
            let open = self.consent.open.contains(&index);
            let details = open.then(|| argument_lines(arguments));
            let text_h = lines.len().max(1) as f64 * f64::from(ui::TEXT_LINE);
            let mut height = text_h + f64::from(ui::META_LINE);
            if let Some(lines) = &details {
                height += lines.len() as f64 * f64::from(ui::DETAILS_LINE)
                    + f64::from(3.0 * ui::DETAILS_GAP);
            }
            let height = height.max(f64::from(ui::ICON_DISC)) + 2.0 * row_pad;
            let level_label = match level {
                Level::Read => Some((steps::text::READ_ONLY.get().to_owned(), false)),
                Level::Destructive => Some((steps::text::IRREVERSIBLE.get().to_owned(), true)),
                Level::Action => None,
            };
            let details_label = format!(
                "{} {}",
                steps::text::DETAILS.get(),
                if open { "⌄" } else { "›" }
            );
            rows.push(RowLayout {
                index,
                at: (0.0, top),
                size: (inner, height),
                icon: said.family.icon().path(),
                lines,
                level: level_label,
                details_label,
                details,
                destructive: *level == Level::Destructive,
                hold: None,
                hold_label: if *confirmed {
                    steps::text::APPROVED.get().to_owned()
                } else {
                    steps::text::HOLD.get().to_owned()
                },
                confirmed: *confirmed,
            });
            top += height + f64::from(ui::ROW_GAP);
        }
        let content = (top - f64::from(ui::ROW_GAP)).max(0.0);
        // The title block, the hint and the buttons around the steps.
        let header = f64::from(ui::HEAD) + f64::from(ui::SECTION_GAP);
        let irreversible = asked.iter().filter(|a| a.1 == Level::Destructive).count();
        let hint_text = match (single, pending.level, irreversible) {
            (true, Level::Destructive, _) => steps::text::HINT_DESTRUCTIVE.get(),
            (true, ..) => steps::text::HINT_ACTION.get(),
            (false, _, 0) => steps::text::HINT_PLAN.get(),
            (false, ..) => steps::text::HINT_PLAN_HOLD.get(),
        };
        let hint = crate::consent_draw::wrap_words(hint_text, ui::META_SIZE, inner);
        let buttons = f64::from(ui::BUTTON_HEIGHT);
        let footer = f64::from(ui::SECTION_GAP)
            + hint.len() as f64 * f64::from(ui::META_LINE)
            + f64::from(ui::ROW_GAP) * 2.0
            + buttons;
        let most = (screen.size.h * f64::from(ui::MAX_HEIGHT))
            .max(header + footer + f64::from(ui::MIN_VIEWPORT));
        let viewport_h = content.min(most - 2.0 * pad - header - footer).max(0.0);
        let height = 2.0 * pad + header + viewport_h + footer;
        let y = screen.loc.y + ((screen.size.h - height) / 2.0).max(0.0);
        let panel = Rectangle::new((x, y).into(), (width, height).into());
        let viewport = Rectangle::new(
            (x + pad, y + pad + header).into(),
            (inner, viewport_h).into(),
        );
        let max_scroll = (content - viewport_h).max(0.0);
        let scroll = self.consent.scroll.min(max_scroll);
        // Rows in the space, and the rectangles one clicks.
        let mut steps = Vec::new();
        let mut details_toggles = Vec::new();
        let meta_font = crate::consent_draw::Fonts::get();
        for row in &mut rows {
            let row_top = viewport.loc.y + row.at.1 - scroll;
            if row.destructive && !single {
                let bx = row.size.0 - row_pad - f64::from(ui::HOLD_WIDTH);
                row.hold = Some((bx, row.at.1 + row_pad));
                let loc = (viewport.loc.x + bx, row_top + row_pad);
                let size = (f64::from(ui::HOLD_WIDTH), f64::from(ui::HOLD_HEIGHT));
                steps.push((
                    row.index,
                    Rectangle::new(loc.into(), size.into()),
                    row.confirmed,
                ));
            }
            let meta_top =
                row_top + row_pad + row.lines.len().max(1) as f64 * f64::from(ui::TEXT_LINE);
            let level_w = match (&row.level, meta_font) {
                (Some((label, _)), Some(f)) => {
                    f64::from(crate::consent_draw::Fonts::measure(
                        &f.medium,
                        ui::META_SIZE,
                        label,
                    )) + f64::from(ui::META_GAP)
                }
                _ => 0.0,
            };
            let details_w = meta_font.map_or(f64::from(ui::HOLD_WIDTH), |f| {
                f64::from(crate::consent_draw::Fonts::measure(
                    &f.medium,
                    ui::META_SIZE,
                    &row.details_label,
                ))
            });
            let loc = (viewport.loc.x + text_left + level_w, meta_top);
            let size = (details_w, f64::from(ui::META_LINE));
            details_toggles.push((row.index, Rectangle::new(loc.into(), size.into())));
        }
        let (bw, gap) = (f64::from(ui::BUTTON_WIDTH), f64::from(ui::BUTTON_GAP));
        let by = y + height - pad - buttons;
        let allow = Rectangle::new((x + width - pad - bw, by).into(), (bw, buttons).into());
        let deny = Rectangle::new((allow.loc.x - gap - bw, by).into(), (bw, buttons).into());
        let hint_y =
            by - f64::from(ui::ROW_GAP) * 2.0 - hint.len() as f64 * f64::from(ui::META_LINE);
        Some(ConsentLayout {
            screen,
            panel,
            viewport,
            scroll,
            max_scroll,
            title: steps::text::TITLE.get().to_owned(),
            summary: steps::summary(asked.len(), irreversible),
            rows,
            hint,
            hint_at: Point::from((x + pad, hint_y)),
            allow,
            deny,
            allow_label: steps::text::ALLOW.get().to_owned(),
            deny_label: steps::text::DENY.get().to_owned(),
            destructive: single && pending.level == Level::Destructive,
            steps,
            details_toggles,
        })
    }
}

/// A piece of a line of a step's sentence: our words or a value, from `x` of the line, `width`
/// wide (a value's pill).
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub segment: steps::Segment,
    pub x: f64,
    pub width: f64,
}

pub type Line = Vec<Piece>;

/// A step as laid out, in the content of the steps (before they scroll).
#[derive(Debug, Clone)]
pub struct RowLayout {
    pub index: usize,
    pub at: (f64, f64),
    pub size: (f64, f64),
    pub icon: &'static str,
    pub lines: Vec<Line>,
    /// « Lecture seule » or « Irréversible » (the latter in red), none for an action.
    pub level: Option<(String, bool)>,
    pub details_label: String,
    /// The arguments as they came, when « Détails » is open.
    pub details: Option<Vec<String>>,
    pub destructive: bool,
    /// Where the button of a destructive step of a plan is, in the content.
    pub hold: Option<(f64, f64)>,
    pub hold_label: String,
    pub confirmed: bool,
}

impl RowLayout {
    /// The sentence as plain text, values in quotes: for the tests.
    pub fn sentence(&self) -> String {
        self.lines
            .iter()
            .flatten()
            .map(|p| match &p.segment {
                steps::Segment::Words(w) => w.clone(),
                steps::Segment::Value(v) => format!("« {v} »"),
            })
            .collect()
    }
}

/// The window on one screen.
#[derive(Debug, Clone)]
pub struct ConsentLayout {
    pub screen: RectF,
    pub panel: RectF,
    /// Where the steps show, and how far they are scrolled in it, at most.
    pub viewport: RectF,
    pub scroll: f64,
    pub max_scroll: f64,
    pub title: String,
    pub summary: String,
    pub rows: Vec<RowLayout>,
    pub hint: Vec<String>,
    pub hint_at: Point<f64, Logical>,
    pub allow: RectF,
    pub deny: RectF,
    pub allow_label: String,
    pub deny_label: String,
    /// A single destructive call: « Autoriser » is held.
    pub destructive: bool,
    /// The button of each destructive step of a plan: its step, where, whether confirmed.
    pub steps: Vec<(usize, RectF, bool)>,
    /// The « Détails » of each step: its step, where.
    pub details_toggles: Vec<(usize, RectF)>,
}

/// The window on `output`, in front of everything, and whether it moves (its entry, or a hold
/// under way).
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
    let now = state.now();
    let held = state.consent.held.map(|since| {
        let ratio = now.saturating_sub(since).as_secs_f64() / ui::HOLD.as_secs_f64();
        ratio.min(1.0) as f32
    });
    let holding = match state.consent.pressed {
        Some(Choice::Step(index)) => Some(Choice::Step(index)),
        _ => Some(Choice::Allow),
    };
    let look = crate::consent_draw::Look {
        scale,
        hovered: state.consent.hovered,
        held: held.zip(holding).map(|(r, c)| (c, r)),
    };
    // The entry: from a little smaller and transparent, on a spring; at once with reduced motion.
    let since = now.saturating_sub(state.consent.shown_at.unwrap_or(now));
    let (progress, entering) = if sherlock_ui::motion::reduced() {
        (1.0, false)
    } else {
        let (offset, speed) = ui::ENTRY_SPRING.solve(1.0, 0.0, since.as_secs_f64());
        (1.0 - offset, offset.abs() > 0.001 || speed.abs() > 0.01)
    };
    let alpha = progress.clamp(0.0, 1.0) as f32;
    let grow = f64::from(ui::ENTRY_SCALE) + (1.0 - f64::from(ui::ENTRY_SCALE)) * progress;
    let mut panel = layout.panel;
    let center = panel.loc + panel.size.downscale(2.0).to_point();
    panel.size = panel.size.upscale(grow);
    panel.loc = center - panel.size.downscale(2.0).to_point();
    let frame = view.rect(panel);
    // The picture of what is inside the glass, drawn again only when it changes.
    let id = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::hash::DefaultHasher::new();
        format!("{layout:?}{look:?}{colors:?}").hash(&mut hasher);
        hasher.finish()
    };
    let picture = {
        let mut drawn = state.consent.drawn.borrow_mut();
        match drawn.as_ref() {
            Some((kept, picture)) if *kept == id => Some(picture.clone()),
            _ => {
                let made = crate::consent_draw::draw(&layout, &colors, look)
                    .map(|pixmap| crate::picture::Picture::of(pixmap, id));
                if let Some(picture) = &made {
                    *drawn = Some((id, picture.clone()));
                }
                made
            }
        }
    };
    // Front to back: the picture, the glass and its border, the blur behind it, its shadow,
    // the scrim over the whole screen.
    if let Some(picture) = picture {
        items.push(Item::Picture {
            key: Key::of(None, Part::ConsentPicture),
            rect: frame,
            picture,
            alpha,
        });
    }
    let radius = ui::RADIUS * scale;
    items.push(Item::Shape {
        key: Key::of(None, Part::Consent(0)),
        rect: frame,
        fill: colors.panel.premultiplied(),
        border: colors.border.premultiplied(),
        border_width: scale,
        radius,
        alpha,
    });
    items.push(Item::Blur {
        key: Key::of(None, Part::Consent(1)),
        rects: crate::render::rounded_rects(frame, radius),
        alpha,
    });
    items.push(Item::Shadow {
        key: Key::of(None, Part::Consent(2)),
        shadow: crate::render::Shadow::of(frame, view.scale),
        color: color::palette().shadow.premultiplied(),
        radius,
        alpha,
    });
    items.push(Item::Shape {
        key: Key::of(None, Part::Consent(3)),
        rect: view.rect(layout.screen),
        fill: colors.scrim.premultiplied(),
        border: colors.scrim.premultiplied(),
        border_width: 0.0,
        radius: 0.0,
        alpha: alpha.max(0.01),
    });
    held.is_some() || entering
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_character_is_shown_never_applied() {
        let lines = argument_lines("{\"chemin\":\"facture\u{202e}txt.exe\u{200b}\u{2066}\"}");
        assert_eq!(lines, ["{\"chemin\":\"facture?txt.exe??\"}"]);
        assert_eq!(visible("vider\u{061c}\ncorbeille"), "vider?↵corbeille");
    }

    #[test]
    fn the_arguments_are_cut_and_never_break_a_line() {
        let lines = argument_lines(&format!("{{\"a\":\"x\ny\"}}{}", "z".repeat(500)));
        assert_eq!(lines.len(), ui::DETAILS_LINES);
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
