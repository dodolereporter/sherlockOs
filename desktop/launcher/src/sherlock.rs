//! The panel « Demande à Sherlock » (lot A-19), in the launcher: Tab hands the query over to
//! Sherlock, or « Demander à Sherlock » is chosen. Each request runs `sherlockd --ask`, without a
//! shell; the request and the conversation so far go on its standard input, never in its
//! arguments. Its events (`docs/sherlockd.md`, « The shell's conversation ») come back as JSON
//! lines, read on a thread of their own, bounded, and the panel shows them as they come:
//! Sherlock's texts, the plan of the request (each step, and its state as the consent broker
//! decides it), the answer, or why there is none. The consent window stays the compositor's:
//! the panel only shows.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use iced::futures::channel::mpsc;
use serde_json::{Value, json};
use sherlock_ui::launcher::sherlock::{self as tokens, text};

/// Longest line read from sherlockd; a longer one ends the reading.
const MAX_LINE: u64 = 256 * 1024;
/// Events read for one request, at most.
const MAX_EVENTS: usize = 10_000;
/// Steps of a plan taken, at most, as sherlockd bounds them.
const MAX_PLAN: usize = 12;
/// Exchanges kept, and handed to sherlockd for its recap.
pub const MAX_EXCHANGES: usize = 20;

/// A step of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub id: String,
    pub tool: String,
    pub summary: String,
    pub state: String,
    /// Run at the read level, with no consent asked.
    pub read: bool,
    /// The step of the plan it takes (lot A-19e).
    pub plan: Option<usize>,
}

/// A step of the plan Sherlock announced before acting (lot A-19e).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub title: String,
    pub description: String,
    pub tool: String,
}

/// A request and what came back for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exchange {
    pub request: String,
    pub texts: Vec<String>,
    pub steps: Vec<Step>,
    pub answer: Option<String>,
    /// No answer: what to say.
    pub failure: Option<String>,
    /// When it ended, on the clock of the panel: Sherlock's mood follows it, and the answer
    /// fades in from then.
    pub ended: Option<Duration>,
    /// When the request, each text and each step came: each fades in and rises (lot A-19c).
    pub born: Duration,
    pub texts_at: Vec<Duration>,
    pub steps_at: Vec<Duration>,
    /// The plan announced, and when.
    pub plan: Vec<Planned>,
    pub plan_at: Option<Duration>,
    /// The words of the text being written (`delta` events, lot P-03), and when the first one
    /// came: they show at once, and give way to the text once it ends.
    pub writing: String,
    pub writing_at: Option<Duration>,
    /// When the first event of sherlockd, then Sherlock's first words, came: logged with the
    /// end of the request, to tell where its time went (lot P-03).
    pub first_event: Option<Duration>,
    pub first_words: Option<Duration>,
    /// Events read for it.
    pub events: usize,
    /// When the answer shows: when the texts it repeats came, so that the same words never
    /// fade in twice; its end otherwise.
    pub answer_at: Option<Duration>,
}

impl Exchange {
    pub fn running(&self) -> bool {
        self.ended.is_none()
    }

    /// Every moment a part of it came.
    fn moments(&self) -> impl Iterator<Item = Duration> + '_ {
        std::iter::once(self.born)
            .chain(self.texts_at.iter().copied())
            .chain(self.steps_at.iter().copied())
            .chain(self.plan_at)
            .chain(self.writing_at)
            .chain(self.ended)
    }
}

/// Logs where the time of an ended request went (lot P-03): until sherlockd's first event (its
/// start and Claude Code's), until Sherlock's first words, until the end.
fn timed(exchange: &Exchange) {
    let after = |at: Option<Duration>| {
        at.map(|at| crate::startup::millis(at.saturating_sub(exchange.born)))
    };
    tracing::info!(
        first_event_ms = after(exchange.first_event),
        first_words_ms = after(exchange.first_words),
        ended_ms = after(exchange.ended),
        events = exchange.events,
        answered = exchange.answer.is_some(),
        "sherlock request"
    );
}

/// How far a part that came at `born` has appeared at `now`, from 0 to 1.
pub fn shown(born: Duration, now: Duration) -> f32 {
    let t = now.saturating_sub(born).as_secs_f32() / tokens::APPEAR.as_secs_f32();
    sherlock_ui::motion::Ease::OutCubic.apply(t.clamp(0.0, 1.0))
}

/// A session of its own for a conversation: the launcher's pid, then when it started, in
/// hexadecimal, as `sherlockd` names its own.
fn new_session() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!(
        "{:x}-{:x}-{:x}",
        std::process::id(),
        now.as_secs(),
        now.subsec_nanos()
    )
}

/// The conversation: the exchanges, the last one running or not.
#[derive(Debug, Default)]
pub struct Conversation {
    pub exchanges: Vec<Exchange>,
    /// When its first request was asked, in seconds since 1970.
    pub started: Option<i64>,
    /// Its session in the consent journal (A-20e), given to sherlockd with each request: the
    /// journal's filter « Cette conversation ».
    pub session: Option<String>,
    child: Option<Child>,
}

impl Conversation {
    pub fn running(&self) -> bool {
        self.exchanges.last().is_some_and(Exchange::running)
    }

    /// A part still appearing at `now`: the panel asks for frames.
    pub fn appearing(&self, now: Duration) -> bool {
        self.exchanges
            .iter()
            .flat_map(Exchange::moments)
            .any(|born| now < born + tokens::APPEAR)
    }

    /// What sherlockd is handed for `request`: it, and the exchanges answered so far.
    pub fn input(&self, request: &str) -> String {
        let history: Vec<Value> = self
            .exchanges
            .iter()
            .filter_map(|e| Some(json!([e.request, e.answer.as_ref()?])))
            .collect();
        let mut input = json!({ "request": request, "history": history });
        if let Some(session) = &self.session {
            input["session"] = json!(session);
        }
        input.to_string()
    }

    /// Whether `entry` of the journal belongs to this conversation: its session, or for a line
    /// without one (written before A-20e), its time.
    pub fn owns(&self, entry: &crate::journal::Entry) -> bool {
        match (&entry.session, &self.session) {
            (Some(theirs), Some(ours)) => theirs == ours,
            (None, _) => self.started.is_some_and(|since| entry.time >= since),
            (Some(_), None) => false,
        }
    }

    /// Starts `request` with `program --ask`: the events come on the returned receiver. A
    /// program that does not start ends the exchange at once, with why.
    pub fn ask(
        &mut self,
        program: &PathBuf,
        request: &str,
        now: Duration,
    ) -> Option<mpsc::UnboundedReceiver<Value>> {
        self.started
            .get_or_insert_with(appearance_config::epoch_now);
        self.session.get_or_insert_with(new_session);
        let input = self.input(request);
        self.exchanges.push(Exchange {
            request: request.to_owned(),
            born: now,
            ..Exchange::default()
        });
        let skip = self.exchanges.len().saturating_sub(MAX_EXCHANGES);
        self.exchanges.drain(..skip);
        self.stop();
        match spawn(program, input) {
            Ok((child, events)) => {
                self.child = Some(child);
                Some(events)
            }
            Err(error) => {
                tracing::warn!(%error, "sherlockd does not start");
                self.end(text::NO_SHERLOCKD.get().to_owned(), now);
                None
            }
        }
    }

    /// An event of the request running.
    pub fn apply(&mut self, event: &Value, now: Duration) {
        let Some(exchange) = self.exchanges.last_mut().filter(|e| e.running()) else {
            return;
        };
        let field = |name: &str| event.get(name).and_then(Value::as_str).unwrap_or_default();
        exchange.events += 1;
        exchange.first_event.get_or_insert(now);
        if matches!(field("event"), "delta" | "text" | "answer") {
            exchange.first_words.get_or_insert(now);
        }
        match field("event") {
            "delta" => {
                exchange.writing.push_str(field("text"));
                exchange.writing_at.get_or_insert(now);
            }
            "text" => {
                exchange.texts.push(field("text").to_owned());
                // The words already shown do not fade in again.
                exchange
                    .texts_at
                    .push(exchange.writing_at.take().unwrap_or(now));
                exchange.writing.clear();
            }
            "step" => exchange.steps_at.push(now),
            _ => {}
        }
        match field("event") {
            "step" => exchange.steps.push(Step {
                id: field("id").to_owned(),
                tool: field("tool").to_owned(),
                summary: field("summary").to_owned(),
                state: field("state").to_owned(),
                read: false,
                plan: event
                    .get("plan")
                    .and_then(Value::as_u64)
                    .and_then(|i| usize::try_from(i).ok()),
            }),
            "plan" if exchange.plan.is_empty() => {
                let steps = event.get("steps").and_then(Value::as_array);
                exchange.plan = steps
                    .into_iter()
                    .flatten()
                    .take(MAX_PLAN)
                    .map(|step| {
                        let field =
                            |name: &str| step.get(name).and_then(Value::as_str).unwrap_or_default();
                        Planned {
                            title: field("title").to_owned(),
                            description: field("description").to_owned(),
                            tool: field("tool").to_owned(),
                        }
                    })
                    .collect();
                exchange.plan_at = Some(now);
            }
            "state" => {
                if let Some(step) = exchange.steps.iter_mut().find(|s| s.id == field("id")) {
                    step.state = field("state").to_owned();
                    if let Some(level) = event.get("level").and_then(Value::as_str) {
                        step.read = level == "lecture";
                    }
                }
            }
            "answer" => {
                let answer = field("text").to_owned();
                // Claude Code says its last message as it comes, then again as the result: the
                // texts the answer repeats are not shown twice (lot Q-112).
                let repeated = repeated_texts(&exchange.texts, &answer);
                exchange.texts.truncate(exchange.texts.len() - repeated);
                let kept = exchange.texts.len();
                exchange.answer_at = Some(exchange.texts_at.get(kept).copied().unwrap_or(now));
                exchange.texts_at.truncate(kept);
                exchange.answer = Some(answer);
                exchange.ended = Some(now);
                exchange.writing.clear();
                timed(exchange);
            }
            "failed" => {
                let said = match field("reason") {
                    "offline" => text::OFFLINE.get().to_owned(),
                    // What to install, or how to log in, in the session's language (I-09).
                    "not-installed" => text::NOT_INSTALLED.get().to_owned(),
                    "not-logged-in" => text::NOT_LOGGED_IN.get().to_owned(),
                    _ => text::FAILED_ANSWER.get().to_owned(),
                };
                self.end(said, now);
            }
            _ => {}
        }
    }

    /// sherlockd stopped writing: an exchange still running ends without an answer.
    pub fn closed(&mut self, now: Duration) {
        if self.running() {
            self.end(text::FAILED_ANSWER.get().to_owned(), now);
        }
        self.stop();
    }

    fn end(&mut self, failure: String, now: Duration) {
        if let Some(exchange) = self.exchanges.last_mut().filter(|e| e.running()) {
            exchange.failure = Some(failure);
            exchange.ended = Some(now);
            exchange.writing.clear();
            timed(exchange);
        }
    }

    /// Stops the request running, if any: its process goes.
    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = std::thread::Builder::new()
                .name("sherlockd-reap".into())
                .spawn(move || child.wait());
        }
    }

    /// Sherlock's mood at `now`: thinking while a request runs, happy or sorry for a while
    /// after it ended, else at rest.
    pub fn mood(&self, now: Duration) -> sherlock_3d::Mood {
        use sherlock_3d::Mood;
        let Some(last) = self.exchanges.last() else {
            return Mood::Idle;
        };
        match last.ended {
            None => Mood::Think,
            Some(at) if now < at + tokens::MOOD_HOLD => {
                if last.failure.is_some() {
                    Mood::Sorry
                } else {
                    Mood::Success
                }
            }
            Some(_) => Mood::Idle,
        }
    }
}

/// What the panel's mascot shows (lot A-24e): Sherlock's single state, published by sherlockd,
/// the launcher and the watchers, when it says more than rest or listening (thinking, waiting
/// for a consent, an alert, done, failed); else the conversation's own mood, which also holds
/// when the state cannot be read (the tests, a session without `XDG_RUNTIME_DIR`).
pub fn panel_mood(
    published: sherlock_state::State,
    conversation: sherlock_3d::Mood,
) -> sherlock_3d::Mood {
    match published {
        sherlock_state::State::Rest | sherlock_state::State::Listening => conversation,
        state => sherlock_3d::Mood::from(state),
    }
}

/// Time between two frames of Sherlock in his bubble (lot P-03): at rest, `IDLE_PACE`.
pub fn pace(mood: sherlock_3d::Mood) -> Duration {
    match mood {
        sherlock_3d::Mood::Idle => tokens::IDLE_PACE,
        _ => sherlock_3d::widget::FRAME,
    }
}

/// Sherlock's state at `path`, at once and at each change, from a thread of its own, for as
/// long as the panel follows it (lot A-24e): the thread ends once the subscription is gone.
pub fn follow_state(
    path: &std::path::Path,
) -> impl iced::futures::Stream<Item = sherlock_state::State> + use<> {
    let (sender, receiver) = mpsc::unbounded();
    let path = path.to_path_buf();
    let spawned = std::thread::Builder::new()
        .name("panel-state".into())
        .spawn(move || {
            let mut last = None;
            while !sender.is_closed() {
                let now = sherlock_state::read(&path);
                if last != Some(now) {
                    if sender.unbounded_send(now).is_err() {
                        return;
                    }
                    last = Some(now);
                }
                std::thread::sleep(sherlock_state::PACE);
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "the panel does not follow Sherlock's state");
    }
    receiver
}

impl Drop for Conversation {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The panel, `width` wide: Sherlock in his bubble (his mood from `published`, lot A-24e) and
/// the title, the conversation (scrolled to its end), the field of the next request. `field`
/// names the field, for the focus. `mascot` is `None` when Sherlock does not show in his panel
/// (`panel = off`, lot A-24c): the title alone then.
pub fn view<'a, M: Clone + 'a>(
    conversation: &'a Conversation,
    mascot: Option<Option<std::sync::Arc<sherlock_3d::Model>>>,
    published: sherlock_state::State,
    now: Duration,
    field: Field<'a, M>,
    journal: Journal<'a, M>,
) -> iced::Element<'a, M> {
    use iced::widget::{Space, column, container, row, text, text_input};
    use iced::{Alignment, Length};
    use sherlock_ui::component as ui;
    use sherlock_ui::launcher as look;
    use sherlock_ui::{color, typography};
    let p = color::palette();
    let bubble = mascot.map(|model| {
        container(
            sherlock_3d::Sherlock3d::new(model)
                .mood(panel_mood(published, conversation.mood(now)))
                // He follows the pointer over the panel's surface (lot M-01).
                .follow_pointer(true)
                .head_follows(!sherlock_ui::motion::reduced())
                // « Réduire les animations »: he holds still, as the companion does.
                .paused(sherlock_ui::motion::reduced())
                // Each of his frames draws the whole panel: fewer while nothing happens.
                .pace(pace(panel_mood(published, conversation.mood(now))))
                .width(tokens::BUBBLE)
                .height(tokens::BUBBLE),
        )
        .width(tokens::BUBBLE)
        .height(tokens::BUBBLE)
        .clip(true)
    });
    let title = column![
        text(tokens::text::TITLE.get())
            .size(look::QUERY_SIZE)
            .font(typography::UI_SEMIBOLD),
        ui::ellipsis(tokens::text::SUBTITLE.get())
            .size(tokens::SMALL_SIZE)
            .color(p.text_secondary)
            .width(Length::Fill),
    ]
    .spacing(2);
    let switch = match journal.entries {
        Some(_) => tokens::text::CONVERSATION.get(),
        None => tokens::text::JOURNAL.get(),
    };
    let header = row![]
        .push(bubble)
        .push(title)
        .push(ui::secondary_button(switch, Some(journal.toggle)))
        .spacing(look::GAP)
        .align_y(Alignment::Center)
        .padding([0.0, look::SEARCH_PADDING])
        .height(tokens::HEADER_HEIGHT);
    let words = |said: &'a str, tint: color::Color| {
        text(said)
            .size(tokens::TEXT_SIZE)
            .color(tint)
            .wrapping(text::Wrapping::WordOrGlyph)
    };
    // Each part fades in and rises as it comes (lot A-19c).
    let appear = |element: iced::Element<'a, M>, born: Duration| -> iced::Element<'a, M> {
        let t = shown(born, now);
        sherlock_ui::animated::reveal(element)
            .opacity(t)
            .offset(0.0, tokens::APPEAR_OFFSET * (1.0 - t))
            .into()
    };
    let mut body = column![].spacing(tokens::GAP).padding(tokens::PADDING);
    if conversation.exchanges.is_empty() {
        body = body.push(words(tokens::text::EMPTY.get(), p.text_secondary));
    }
    for exchange in &conversation.exchanges {
        let asked = container(words(&exchange.request, p.text_primary))
            .padding(tokens::STEP_PADDING)
            .style(look::request);
        let asked = container(asked).align_right(Length::Fill);
        body = body.push(appear(asked.into(), exchange.born));
        for (said, born) in exchange.texts.iter().zip(&exchange.texts_at) {
            body = body.push(appear(words(said, p.text_primary).into(), *born));
        }
        if !exchange.steps.is_empty() || !exchange.plan.is_empty() {
            body = body.push(ui::section_label(tokens::text::PLAN.get()));
        }
        // A card of the plan: its number, two lines, its state.
        let card = |number: usize, first: String, second: String, state: String, waiting: bool| {
            let number = container(text(number.to_string()).size(tokens::SMALL_SIZE))
                .center(tokens::STEP_NUMBER)
                .style(look::key(false));
            let lines = column![
                ui::ellipsis(first).font(typography::UI_SEMIBOLD),
                ui::ellipsis(second)
                    .size(tokens::SMALL_SIZE)
                    .color(p.text_secondary),
            ]
            .width(Length::Fill);
            let state = text(state).size(tokens::SMALL_SIZE).color(p.text_secondary);
            let row = row![number, lines, state]
                .spacing(look::GAP)
                .align_y(Alignment::Center);
            container(row)
                .padding(tokens::STEP_PADDING)
                .width(Length::Fill)
                .style(look::step(waiting))
        };
        // The plan announced, each step with the state of the call that took it (A-19e).
        for (place, planned) in exchange.plan.iter().enumerate() {
            let taken = exchange.steps.iter().find(|s| s.plan == Some(place));
            let state = taken.map_or_else(
                || tokens::text::PLANNED.get().to_owned(),
                |s| tokens::state_line(&s.state, s.read),
            );
            let waiting = taken.is_some_and(|s| s.state == "waiting");
            let second = format!("{} · {}", planned.description, planned.tool);
            let shown = card(place + 1, planned.title.clone(), second, state, waiting);
            body = body.push(appear(shown.into(), exchange.plan_at.unwrap_or(now)));
        }
        // The calls outside the plan, after it.
        let unplanned = exchange
            .steps
            .iter()
            .zip(&exchange.steps_at)
            .filter(|(step, _)| step.plan.is_none_or(|i| i >= exchange.plan.len()));
        for (place, (step, born)) in unplanned.enumerate() {
            let state = tokens::state_line(&step.state, step.read);
            let waiting = step.state == "waiting";
            let number = exchange.plan.len() + place + 1;
            let shown = card(
                number,
                step.tool.clone(),
                step.summary.clone(),
                state,
                waiting,
            );
            body = body.push(appear(shown.into(), *born));
        }
        let ended = exchange.ended.unwrap_or(now);
        if let Some(answer) = &exchange.answer {
            let at = exchange.answer_at.unwrap_or(ended);
            body = body.push(appear(words(answer, p.text_primary).into(), at));
        }
        if let Some(failure) = &exchange.failure {
            body = body.push(appear(words(failure, p.text_secondary).into(), ended));
        }
        // The words as they are written (lot P-03), else that he thinks.
        if exchange.running() && !exchange.writing.is_empty() {
            let at = exchange.writing_at.unwrap_or(now);
            body = body.push(appear(words(&exchange.writing, p.text_primary).into(), at));
        } else if exchange.running() {
            body = body.push(words(tokens::text::THINKING.get(), p.text_tertiary));
        }
    }
    if let Some(entries) = journal.entries {
        let all = journal.all;
        let filters = row![
            ui::chip(
                tokens::text::THIS_CONVERSATION.get(),
                !all,
                Some((journal.filter)(false))
            ),
            ui::chip(
                tokens::text::EVERYTHING.get(),
                all,
                Some((journal.filter)(true))
            ),
        ]
        .spacing(tokens::STEP_GAP);

        let mut list = column![
            ui::section_label(tokens::text::JOURNAL_SUBTITLE.get()),
            filters
        ]
        .spacing(tokens::GAP)
        .padding(tokens::PADDING);
        let shown: Vec<_> = entries
            .iter()
            .filter(|e| all || conversation.owns(e))
            .collect();
        if shown.is_empty() {
            list = list.push(words(tokens::text::JOURNAL_EMPTY.get(), p.text_secondary));
        }
        for entry in shown {
            let line = row![
                text(crate::journal::time(entry))
                    .size(tokens::SMALL_SIZE)
                    .color(p.text_tertiary)
                    .width(tokens::JOURNAL_TIME),
                ui::ellipsis(crate::journal::line(entry))
                    .size(tokens::TEXT_SIZE)
                    .width(Length::Fill),
            ]
            .spacing(look::GAP)
            .align_y(Alignment::Center);
            list = list.push(line);
        }
        let notes = sherlock_ui::scroll::scroll(list)
            .height(Length::Fill)
            .width(Length::Fill);
        return column![header, notes].height(Length::Fill).into();
    }
    let talk = sherlock_ui::scroll::scroll(body)
        .anchor_bottom()
        .height(Length::Fill)
        .width(Length::Fill);
    let mut input = text_input(tokens::text::FIELD.get(), field.text)
        .id(field.id)
        .size(look::QUERY_SIZE)
        .padding(0)
        .style(look::query);
    if !conversation.running() {
        input = input.on_input(field.on_input).on_submit(field.on_submit);
    }
    let ask = row![
        ui::icon(
            sherlock_ui::icon::Icon::Search,
            look::SEARCH_ICON,
            p.accent_text
        ),
        input,
        Space::new().width(0),
    ]
    .spacing(look::GAP)
    .align_y(Alignment::Center)
    .padding([0.0, look::SEARCH_PADDING])
    .height(look::SEARCH_HEIGHT);
    column![header, talk, ask].height(Length::Fill).into()
}

/// The field of the next request: its text, its messages, its id for the focus.
pub struct Field<'a, M> {
    pub text: &'a str,
    pub on_input: Box<dyn Fn(String) -> M + 'a>,
    pub on_submit: M,
    pub id: iced::widget::Id,
}

/// The journal in the panel (lot A-19d): its entries when it shows, newest first, whether all
/// of them show or those of the conversation, and the messages of its buttons.
pub struct Journal<'a, M> {
    pub entries: Option<&'a [crate::journal::Entry]>,
    pub all: bool,
    pub toggle: M,
    pub filter: Box<dyn Fn(bool) -> M + 'a>,
}

/// The program of Sherlock's service: beside the session's programs, or in the `PATH`.
pub fn program() -> PathBuf {
    std::env::var_os("SHERLOCKOS_BIN")
        .map(|dir| PathBuf::from(dir).join("sherlockd"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("sherlockd"))
}

/// Starts `program --ask`, writes `input` on its standard input and closes it, and reads its
/// events on a thread of its own.
fn spawn(
    program: &PathBuf,
    input: String,
) -> std::io::Result<(Child, mpsc::UnboundedReceiver<Value>)> {
    let mut child = Command::new(program)
        .arg("--ask")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let missing = || std::io::Error::other("no pipe");
    let mut stdin = child.stdin.take().ok_or_else(missing)?;
    let stdout = child.stdout.take().ok_or_else(missing)?;
    let (sender, receiver) = mpsc::unbounded();
    std::thread::Builder::new()
        .name("sherlockd-ask".into())
        .spawn(move || {
            // Written here: a long request never waits on the interface thread.
            if let Err(error) = stdin.write_all(input.as_bytes()) {
                tracing::warn!(%error, "request not written");
            }
            drop(stdin);
            let mut reader = BufReader::new(stdout);
            for _ in 0..MAX_EVENTS {
                let mut line = Vec::new();
                match (&mut reader).take(MAX_LINE).read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) if !line.ends_with(b"\n") => break,
                    Ok(_) => {}
                }
                let Ok(event) = serde_json::from_slice::<Value>(&line) else {
                    continue;
                };
                if sender.unbounded_send(event).is_err() {
                    break;
                }
            }
        })?;
    Ok((child, receiver))
}

/// How many of the last `texts` the final `answer` says again: the last one, or the last few
/// together (one message of several blocks), whitespace aside. 0 when it says something else.
fn repeated_texts(texts: &[String], answer: &str) -> usize {
    let answer = answer.trim();
    if answer.is_empty() {
        return 0;
    }
    for count in 1..=texts.len() {
        let tail = &texts[texts.len() - count..];
        let joined: Vec<&str> = tail.iter().map(|t| t.trim()).collect();
        if ["", "\n", "\n\n"]
            .iter()
            .any(|sep| joined.join(sep).trim() == answer)
        {
            return count;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use sherlock_3d::Mood;

    fn running(request: &str) -> Conversation {
        let mut conversation = Conversation::default();
        conversation.exchanges.push(Exchange {
            request: request.into(),
            ..Exchange::default()
        });
        conversation
    }

    /// Lot A-24e: the panel's mascot shows Sherlock's single state, the consent asked included,
    /// and the conversation's own mood when the state says only rest or listening.
    #[test]
    fn the_panel_shows_sherlock_s_state_then_its_conversation() {
        use sherlock_state::State;
        assert_eq!(panel_mood(State::WaitingConsent, Mood::Think), Mood::Peek);
        assert_eq!(panel_mood(State::Alert, Mood::Idle), Mood::Peek);
        assert_eq!(panel_mood(State::Thinking, Mood::Idle), Mood::Think);
        assert_eq!(panel_mood(State::Success, Mood::Idle), Mood::Success);
        assert_eq!(panel_mood(State::Failure, Mood::Idle), Mood::Sorry);
        assert_eq!(panel_mood(State::Listening, Mood::Sorry), Mood::Sorry);
        assert_eq!(panel_mood(State::Rest, Mood::Think), Mood::Think);
    }

    #[test]
    fn the_panel_follows_the_state_file_at_once_and_at_each_change() {
        use iced::futures::StreamExt as _;
        use sherlock_state::State;
        let dir = std::env::temp_dir().join(format!("launcher-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("sherlock/state");
        sherlock_state::publish(&path, State::Thinking).unwrap();
        let mut states = Box::pin(follow_state(&path));
        let first = iced::futures::executor::block_on(states.next());
        assert_eq!(first, Some(State::Thinking));
        sherlock_state::publish(&path, State::WaitingConsent).unwrap();
        let then = iced::futures::executor::block_on(states.next());
        assert_eq!(then, Some(State::WaitingConsent));
        drop(states);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_journal_of_this_conversation_is_that_of_its_session() {
        let mut c = Conversation::default();
        assert!(!c.input("x").contains("session"));
        c.session = Some(String::from("c0ffee-1"));
        c.started = Some(100);
        let input: Value = serde_json::from_str(&c.input("x")).unwrap();
        assert_eq!(input["session"], "c0ffee-1");
        let entry = |time, session: Option<&str>| {
            let line = json!({ "time": time, "id": 1, "tool": "t", "decision": "granted",
                               "session": session });
            let dir = std::env::temp_dir().join(format!("launcher-owns-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("j"), format!("{line}\n")).unwrap();
            let entry = crate::journal::read(&dir.join("j")).remove(0);
            std::fs::remove_dir_all(&dir).unwrap();
            entry
        };
        assert!(
            c.owns(&entry(50, Some("c0ffee-1"))),
            "its session, whatever the time"
        );
        assert!(
            !c.owns(&entry(200, Some("another"))),
            "another conversation at the same time"
        );
        assert!(
            c.owns(&entry(200, None)) && !c.owns(&entry(50, None)),
            "older lines by time"
        );
    }

    /// The author saw each answer twice (lot Q-112): Claude Code streams its last message, then
    /// gives it again as the result.
    #[test]
    fn an_answer_that_repeats_the_last_text_is_shown_once() {
        let mut c = running("Quelle heure est-il ?");
        let at = Duration::from_secs;
        c.apply(
            &json!({"event": "text", "text": "Je regarde l'horloge."}),
            at(1),
        );
        c.apply(&json!({"event": "text", "text": "Il est 22 h 10."}), at(2));
        c.apply(
            &json!({"event": "answer", "text": "Il est 22 h 10.\n"}),
            at(3),
        );
        let e = &c.exchanges[0];
        assert_eq!(e.texts, ["Je regarde l'horloge."]);
        assert_eq!(e.texts_at, [at(1)]);
        assert_eq!(e.answer.as_deref(), Some("Il est 22 h 10.\n"));
    }

    #[test]
    fn an_answer_made_of_the_last_texts_together_is_shown_once() {
        let texts = ["Avant.", "Première partie.", "Seconde partie."].map(String::from);
        assert_eq!(
            repeated_texts(&texts, "Première partie.\n\nSeconde partie."),
            2
        );
        assert_eq!(repeated_texts(&texts, "Autre chose."), 0);
        assert_eq!(repeated_texts(&texts, "  "), 0);
        assert_eq!(repeated_texts(&[], "Fait."), 0);
    }

    #[test]
    fn the_events_fill_the_exchange_and_the_mood_follows() {
        let mut c = running("Relance front-next");
        let at = Duration::from_secs;
        assert_eq!(c.mood(at(1)), Mood::Think);
        c.apply(&json!({"event": "text", "text": "Je regarde."}), at(1));
        c.apply(
            &json!({"event": "step", "id": "a", "tool": "restart", "summary": "{}", "state": "waiting"}),
            at(1),
        );
        c.apply(
            &json!({"event": "state", "id": "a", "state": "granted", "level": "action"}),
            at(2),
        );
        c.apply(
            &json!({"event": "state", "id": "a", "state": "done"}),
            at(3),
        );
        c.apply(&json!({"event": "answer", "text": "C'est fait."}), at(4));
        let e = &c.exchanges[0];
        assert_eq!(e.texts, ["Je regarde."]);
        // Each part came at its moment, and fades in from then.
        assert_eq!(
            (e.texts_at.clone(), e.steps_at.clone()),
            (vec![at(1)], vec![at(1)])
        );
        assert!(c.appearing(at(4)) && !c.appearing(at(5)));
        assert_eq!(shown(at(1), at(1)), 0.0);
        assert_eq!(shown(at(1), at(2)), 1.0);
        assert_eq!(
            (e.steps[0].state.as_str(), e.steps[0].read),
            ("done", false)
        );
        assert_eq!(e.answer.as_deref(), Some("C'est fait."));
        assert_eq!(c.mood(at(5)), Mood::Success);
        assert_eq!(c.mood(at(10)), Mood::Idle);
        // An event after the end changes nothing.
        c.apply(&json!({"event": "text", "text": "late"}), at(11));
        assert_eq!(c.exchanges[0].texts.len(), 1);
        // The next request carries the answered one.
        let input: Value = serde_json::from_str(&c.input("Et ensuite ?")).unwrap();
        assert_eq!(input["history"][0][1], "C'est fait.");
    }

    /// Lot P-03: the words show as they are written; the text that ends them, then the answer
    /// that repeats it, keep the moment the first word came: nothing fades in twice.
    #[test]
    fn the_words_show_as_written_and_never_fade_in_twice() {
        let mut c = running("La capitale ?");
        let at = Duration::from_secs;
        c.apply(&json!({"event": "started"}), at(1));
        c.apply(&json!({"event": "delta", "text": "Paris, "}), at(3));
        c.apply(&json!({"event": "delta", "text": "bien sûr."}), at(4));
        let e = &c.exchanges[0];
        assert_eq!(
            (e.writing.as_str(), e.writing_at),
            ("Paris, bien sûr.", Some(at(3)))
        );
        assert_eq!((e.first_event, e.first_words), (Some(at(1)), Some(at(3))));
        c.apply(&json!({"event": "text", "text": "Paris, bien sûr."}), at(5));
        let e = &c.exchanges[0];
        assert!(e.writing.is_empty());
        assert_eq!(e.texts_at, [at(3)]);
        c.apply(
            &json!({"event": "answer", "text": "Paris, bien sûr."}),
            at(6),
        );
        let e = &c.exchanges[0];
        assert!(e.texts.is_empty(), "the text the answer repeats goes");
        assert_eq!(
            (e.answer_at, e.ended, e.events),
            (Some(at(3)), Some(at(6)), 5)
        );
        // An answer that repeats nothing comes at its end.
        let mut c = running("x");
        c.apply(&json!({"event": "text", "text": "Je regarde."}), at(1));
        c.apply(&json!({"event": "answer", "text": "Fini."}), at(2));
        assert_eq!(c.exchanges[0].answer_at, Some(at(2)));
    }

    /// Lot P-03: at rest, Sherlock asks for fewer frames of the panel.
    #[test]
    fn at_rest_sherlock_asks_for_fewer_frames() {
        assert_eq!(pace(Mood::Idle), tokens::IDLE_PACE);
        assert_eq!(pace(Mood::Think), sherlock_3d::widget::FRAME);
        assert!(tokens::IDLE_PACE >= sherlock_3d::widget::FRAME * 3);
    }

    #[test]
    fn the_plan_announced_first_is_kept_and_the_steps_take_it() {
        let mut c = running("Installe Steam");
        let at = Duration::from_secs;
        let plan = json!({"event": "plan", "steps": [
            {"title": "Vérifier", "description": "Les paquets.", "tool": "list"},
            {"title": "Installer", "description": "steam", "tool": "install"},
        ]});
        c.apply(&plan, at(1));
        let step = json!({"event": "step", "id": "a", "tool": "install", "summary": "{}", "state": "waiting", "plan": 1});
        c.apply(&step, at(2));
        let e = &c.exchanges[0];
        assert_eq!(e.plan.len(), 2);
        assert_eq!(e.plan[1].title, "Installer");
        assert_eq!(e.plan_at, Some(at(1)));
        assert_eq!(e.steps[0].plan, Some(1));
        // A second plan in the same request is ignored.
        c.apply(&json!({"event": "plan", "steps": []}), at(3));
        assert_eq!(c.exchanges[0].plan.len(), 2);
    }

    #[test]
    fn without_an_answer_the_reason_is_said() {
        // Starts a missing sherlockd: until its `exec` fails, the child holds a copy of the lock
        // of `instance`'s tests (`crate::PROCESSES`).
        let _processes = crate::processes();
        let mut c = running("Bonjour");
        c.apply(
            &json!({"event": "failed", "reason": "offline", "message": "x"}),
            Duration::ZERO,
        );
        assert_eq!(c.exchanges[0].failure.as_deref(), Some(text::OFFLINE.get()));
        assert_eq!(c.mood(Duration::from_secs(1)), Mood::Sorry);
        // Claude Code missing, in the session's language, whatever sherlockd wrote (I-09).
        sherlock_ui::i18n::set_thread_language(Some(sherlock_ui::i18n::Language::English));
        let mut c = running("Hello");
        c.apply(
            &json!({"event": "failed", "reason": "not-installed", "message": "pas installé"}),
            Duration::ZERO,
        );
        let said = c.exchanges[0].failure.clone().unwrap_or_default();
        assert!(said.starts_with("Claude Code isn't installed."), "{said}");
        sherlock_ui::i18n::set_thread_language(None);
        let mut c = running("Bonjour");
        c.closed(Duration::ZERO);
        assert_eq!(
            c.exchanges[0].failure.as_deref(),
            Some(text::FAILED_ANSWER.get())
        );
        // sherlockd missing: said at once.
        let mut c = Conversation::default();
        let events = c.ask(
            &PathBuf::from("/nonexistent/sherlockd"),
            "Bonjour",
            Duration::ZERO,
        );
        assert!(events.is_none());
        assert_eq!(
            c.exchanges[0].failure.as_deref(),
            Some(text::NO_SHERLOCKD.get())
        );
    }

    #[test]
    fn a_fake_sherlockd_is_read_line_by_line_and_never_gets_the_request_in_argv() {
        // Its children would hold a copy of the lock of `instance`'s tests (`crate::PROCESSES`).
        let _processes = crate::processes();
        let dir = std::env::temp_dir().join(format!("launcher-ask-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("sherlockd");
        let seen = dir.join("seen");
        // Writes its arguments and its input, then two events.
        let script = format!(
            "#!/bin/sh\necho \"$@\" > '{s}.args'\ncat > '{s}.input'\n\
             echo '{{\"event\":\"text\",\"text\":\"Bonjour\"}}'\n\
             echo '{{\"event\":\"answer\",\"text\":\"Fini\"}}'\n",
            s = seen.display()
        );
        std::fs::write(&fake, script).unwrap();
        let status = Command::new("chmod").arg("+x").arg(&fake).status().unwrap();
        assert!(status.success());
        let mut c = Conversation::default();
        let mut events = c.ask(&fake, "secret", Duration::ZERO).unwrap();
        let mut next =
            || iced::futures::executor::block_on(iced::futures::StreamExt::next(&mut events));
        let first = next().unwrap();
        c.apply(&first, Duration::ZERO);
        let second = next().unwrap();
        c.apply(&second, Duration::ZERO);
        assert_eq!(c.exchanges[0].answer.as_deref(), Some("Fini"));
        assert!(next().is_none(), "the end of the output ends the stream");
        let args = std::fs::read_to_string(dir.join("seen.args")).unwrap();
        assert_eq!(args.trim(), "--ask");
        let input = std::fs::read_to_string(dir.join("seen.input")).unwrap();
        assert!(input.contains("secret"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
