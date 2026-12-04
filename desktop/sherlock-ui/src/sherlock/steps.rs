//! The steps of a request as a stream (lot A-31): each step of the plan Sherlock announced and
//! each call of a tool is one short line, an icon and a sentence in the first person (« Je
//! relance front-next »), with its state: a spinner while it runs, a lock in amber while it
//! waits for the consent window, a check once done, a cross when it failed or was refused. The
//! lines come from the conversation's events (`plan`, `step`, `state`,
//! `docs/sherlock-conversations.md`) and stack as they come, each sliding and fading in. His
//! application and the launcher's panel show the same lines; see `docs/sherlock-app.md`.
//!
//! The model holds no time of its own: the program gives each event the time of its clock when
//! it comes live, and nothing for the stored events, which show at once.

use std::time::Duration;

use serde_json::Value;

use crate::consent_steps::{self, Segment};

/// How long a line takes to come in, and from how far below.
pub const APPEAR: Duration = Duration::from_millis(260);
pub const APPEAR_OFFSET: f32 = 6.0;
/// How long a call waits before its line says it waits for the consent: a call at the read
/// level is granted by then, so that its line never flashes amber.
pub const CONSENT_DELAY: Duration = Duration::from_millis(450);
/// Steps of a plan taken, at most, as sherlockd bounds them; lines kept, at most.
pub const MAX_PLAN: usize = 12;
pub const MAX_LINES: usize = 60;
/// A line: its height, its padding on the sides, the box of its icon and the icon, its text.
pub const LINE_HEIGHT: f32 = 28.0;
pub const LINE_PADDING: f32 = 8.0;
pub const MARK_BOX: f32 = 18.0;
pub const MARK: f32 = 14.0;
/// The ring of a planned step not started yet.
pub const RING: f32 = 9.0;
pub const TEXT_SIZE: f32 = 13.0;
pub const WORD_SIZE: f32 = 11.5;
/// A line that waits for the consent: the opacity of its amber background, as on the board.
pub const WAITING_TINT: f32 = 0.10;
/// The pill of a line that waits.
pub const PILL_RADIUS: f32 = 10.0;
/// The block of the lines: its padding, the gap between lines, its radius, a waiting line's.
pub const BLOCK_PADDING: f32 = 4.0;
pub const LINE_GAP: f32 = 1.0;
pub const BLOCK_RADIUS: f32 = 12.0;
pub const LINE_RADIUS: f32 = 8.0;

/// The texts of the lines (`sherlock-steps.ftl`).
pub mod text {
    use crate::i18n::Tr;

    pub const WAITING: Tr = Tr("sherlock-steps-waiting");
    pub const REFUSED: Tr = Tr("sherlock-steps-refused");
    pub const FAILED: Tr = Tr("sherlock-steps-failed");
    pub const STOPPED: Tr = Tr("sherlock-steps-stopped");
}

/// Where a step is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Announced in the plan, no call took it yet.
    Planned,
    Running,
    /// The broker asked the consent window.
    Waiting,
    Done,
    Failed,
    Refused,
    /// The request ended before it did.
    Stopped,
}

impl State {
    /// The state a `step` or `state` event gives.
    pub fn from_key(key: &str) -> Self {
        match key {
            "waiting" => Self::Waiting,
            "granted" => Self::Running,
            "done" => Self::Done,
            "refused" => Self::Refused,
            _ => Self::Failed,
        }
    }

    /// The word said beside the line, when the icon is not enough.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Self::Waiting => Some(text::WAITING.get()),
            Self::Refused => Some(text::REFUSED.get()),
            Self::Failed => Some(text::FAILED.get()),
            Self::Stopped => Some(text::STOPPED.get()),
            Self::Planned | Self::Running | Self::Done => None,
        }
    }
}

/// A line of the stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The call that took it; `None` for a planned step no call took yet.
    pub id: Option<String>,
    pub text: String,
    pub state: State,
    /// Run at the read level, with no consent asked.
    pub read: bool,
    /// When it came, live; `None` when it was stored.
    pub born: Option<Duration>,
    /// When its call started waiting, live.
    pub since: Option<Duration>,
}

impl Line {
    /// Its state as shown at `now`: a call waits `CONSENT_DELAY` as running first.
    pub fn shown(&self, now: Duration) -> State {
        match (self.state, self.since) {
            (State::Waiting, Some(since)) if now < since + CONSENT_DELAY => State::Running,
            (state, _) => state,
        }
    }
}

/// The lines of a request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Steps {
    pub lines: Vec<Line>,
    /// Lines of the plan, at the start of `lines`.
    planned: usize,
}

/// What Sherlock says he does when he calls `tool` with `arguments` (the JSON summary of the
/// `step` event): our sentence, the values of the call set in it, cut as in the consent window.
pub fn narrate(tool: &str, arguments: &str) -> String {
    consent_steps::narrate_in(crate::i18n::language(), tool, arguments)
        .segments
        .into_iter()
        .map(|segment| match segment {
            Segment::Words(words) | Segment::Value(words) => words,
        })
        .collect()
}

/// How far a part that came at `born` has come in at `now`, from 0 to 1, eased; at once when it
/// was stored or the motion is reduced.
pub fn arrived(born: Option<Duration>, now: Duration) -> f32 {
    let Some(born) = born.filter(|_| !crate::motion::reduced()) else {
        return 1.0;
    };
    let t = now.saturating_sub(born).as_secs_f32() / APPEAR.as_secs_f32();
    crate::motion::Ease::OutCubic.apply(t.clamp(0.0, 1.0))
}

/// Characters an answer types in a second, as it comes in a block (lot A-31).
pub const TYPE_RATE: f32 = 360.0;

/// The start of `text` typed in from `at` to `now`; all of it when the motion is reduced.
pub fn typed(text: &str, at: Duration, now: Duration) -> &str {
    if crate::motion::reduced() {
        return text;
    }
    let count = (now.saturating_sub(at).as_secs_f32() * TYPE_RATE) as usize;
    match text.char_indices().nth(count) {
        Some((end, _)) => &text[..end],
        None => text,
    }
}

impl Steps {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Takes an event of the request, `now` when it comes live: the plan, a call, a decision of
    /// the broker or the call's end. Returns whether it was one of those.
    pub fn apply(&mut self, event: &Value, now: Option<Duration>) -> bool {
        let field = |name: &str| event.get(name).and_then(Value::as_str).unwrap_or_default();
        match field("event") {
            // The first plan of the request only, as sherlockd sends one.
            "plan" if self.planned == 0 => {
                let planned = event.get("steps").and_then(Value::as_array);
                let lines: Vec<Line> = planned
                    .into_iter()
                    .flatten()
                    .take(MAX_PLAN)
                    .filter_map(|step| step.get("title").and_then(Value::as_str))
                    .map(|title| Line {
                        id: None,
                        text: title.trim().to_owned(),
                        state: State::Planned,
                        read: false,
                        born: now,
                        since: None,
                    })
                    .collect();
                self.planned = lines.len();
                self.lines.splice(0..0, lines);
            }
            "plan" => {}
            "step" => {
                let state = State::from_key(field("state"));
                let id = Some(field("id").to_owned());
                // The step of the plan it takes, if that step is still free.
                let place = event
                    .get("plan")
                    .and_then(Value::as_u64)
                    .and_then(|i| usize::try_from(i).ok())
                    .filter(|i| *i < self.planned && self.lines[*i].id.is_none());
                match place {
                    Some(place) => {
                        let line = &mut self.lines[place];
                        line.id = id;
                        line.state = state;
                        line.since = now;
                    }
                    None if self.lines.len() < MAX_LINES => self.lines.push(Line {
                        id,
                        text: narrate(field("tool"), field("summary")),
                        state,
                        read: false,
                        born: now,
                        since: now,
                    }),
                    None => {}
                }
            }
            "state" => {
                let id = field("id");
                if let Some(line) = self
                    .lines
                    .iter_mut()
                    .rev()
                    .find(|l| l.id.as_deref() == Some(id))
                {
                    line.state = State::from_key(field("state"));
                    if let Some(level) = event.get("level").and_then(Value::as_str) {
                        line.read = level == "lecture";
                    }
                }
            }
            _ => return false,
        }
        true
    }

    /// The request ended: what still ran stops there; a planned step no call took stays
    /// planned.
    pub fn end(&mut self) {
        for line in &mut self.lines {
            if matches!(line.state, State::Running | State::Waiting) {
                line.state = State::Stopped;
            }
        }
    }

    /// A line still coming in, or a call about to say it waits, at `now`: the program asks
    /// for frames.
    pub fn moving(&self, now: Duration) -> bool {
        self.lines.iter().any(|line| {
            line.born.is_some_and(|born| now < born + APPEAR)
                || (line.state == State::Waiting
                    && line.since.is_some_and(|since| now < since + CONSENT_DELAY))
        })
    }

    /// Whether a line runs or waits for the consent window at `now`: it says Sherlock works.
    pub fn busy(&self, now: Duration) -> bool {
        self.lines
            .iter()
            .any(|l| matches!(l.shown(now), State::Running | State::Waiting))
    }
}

#[cfg(feature = "iced")]
pub use view::view;

#[cfg(feature = "iced")]
mod view {
    use std::time::Duration;

    use iced::widget::{Column, Space, container, row, text};
    use iced::{Alignment, Background, Element, Length, Theme, border};

    use super::{Line, State, Steps};
    use crate::component as ui;
    use crate::icon::Icon;
    use crate::{color, metrics, theme};

    /// The lines of `steps` at `now`, in their block; each comes in as it came.
    pub fn view<'a, M: 'a>(steps: &'a Steps, now: Duration) -> Element<'a, M> {
        let mut lines = Column::new().spacing(super::LINE_GAP).width(Length::Fill);
        for line in &steps.lines {
            let t = super::arrived(line.born, now);
            lines = lines.push(
                crate::animated::reveal(self::line(line, now))
                    .opacity(t)
                    .offset(0.0, super::APPEAR_OFFSET * (1.0 - t)),
            );
        }
        container(lines)
            .padding(super::BLOCK_PADDING)
            .width(Length::Fill)
            .style(block)
            .into()
    }

    /// A line: its state's icon, its sentence, and the word of its state when it has one.
    fn line<'a, M: 'a>(line: &'a Line, now: Duration) -> Element<'a, M> {
        let p = color::palette();
        let state = line.shown(now);
        let mark: Element<'a, M> = match state {
            State::Running => ui::spinner(super::MARK),
            State::Waiting => ui::icon(Icon::Lock, super::MARK, p.amber_text).into(),
            State::Done => ui::icon(Icon::Check, super::MARK, p.accent_text).into(),
            State::Failed | State::Refused => {
                ui::icon(Icon::Close, super::MARK, p.salmon_text).into()
            }
            State::Stopped => ui::icon(Icon::Close, super::MARK, p.text_tertiary).into(),
            State::Planned => container(Space::new())
                .width(super::RING)
                .height(super::RING)
                .style(ring)
                .into(),
        };
        let tint = match state {
            State::Planned | State::Stopped => p.text_tertiary,
            State::Done => p.text_secondary,
            _ => p.text_primary,
        };
        let mut shown = row![
            container(mark).center(super::MARK_BOX),
            crate::ellipsis::ellipsis(line.text.as_str())
                .size(super::TEXT_SIZE)
                .color(tint)
                .width(Length::Fill),
        ]
        .spacing(metrics::GAP_ICON)
        .align_y(Alignment::Center);
        if let Some(word) = state.word() {
            if state == State::Waiting {
                // The board's pill: filled amber, dark text.
                shown = shown.push(
                    container(
                        text(word)
                            .size(super::WORD_SIZE)
                            .color(p.text_on_accent)
                            .font(crate::typography::UI_SEMIBOLD),
                    )
                    .padding([2.0, 10.0])
                    .style(waiting_pill),
                );
            } else {
                let word_tint = match state {
                    State::Failed | State::Refused => p.salmon_text,
                    _ => p.text_tertiary,
                };
                shown = shown.push(text(word).size(super::WORD_SIZE).color(word_tint));
            }
        }
        container(shown)
            .height(super::LINE_HEIGHT)
            .padding([0.0, super::LINE_PADDING])
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .style(move |theme| waiting(theme, state == State::Waiting))
            .into()
    }

    /// The block: a quiet card under the lines.
    fn block(theme: &Theme) -> container::Style {
        let p = theme::palette(theme);
        container::Style {
            background: Some(Background::Color(p.neutral_soft.into())),
            border: border::width(metrics::BORDER_WIDTH)
                .color(p.card_border)
                .rounded(super::BLOCK_RADIUS),
            ..container::Style::default()
        }
    }

    /// A line that waits for the consent: amber, as on the Sherlock board.
    fn waiting(theme: &Theme, on: bool) -> container::Style {
        if !on {
            return container::Style::default();
        }
        let p = theme::palette(theme);
        container::Style {
            // Opaque, so that the block under the line does not grey it.
            background: Some(Background::Color(
                p.card.mix(p.amber, super::WAITING_TINT).into(),
            )),
            border: border::width(metrics::BORDER_WIDTH)
                .color(p.amber)
                .rounded(super::LINE_RADIUS),
            ..container::Style::default()
        }
    }

    /// The pill of a line that waits: filled amber, as on the board.
    fn waiting_pill(theme: &Theme) -> container::Style {
        let p = theme::palette(theme);
        container::Style {
            background: Some(Background::Color(p.amber.into())),
            border: border::rounded(super::PILL_RADIUS),
            ..container::Style::default()
        }
    }

    /// The ring of a planned step.
    fn ring(theme: &Theme) -> container::Style {
        let p = theme::palette(theme);
        container::Style {
            border: border::width(metrics::BORDER_WIDTH * 1.5)
                .color(p.text_tertiary)
                .rounded(super::RING / 2.0),
            ..container::Style::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ms(ms: u64) -> Option<Duration> {
        Some(Duration::from_millis(ms))
    }

    #[test]
    fn the_plan_then_its_calls_then_a_call_outside_it() {
        crate::i18n::set_thread_language(Some(crate::i18n::Language::French));
        let mut steps = Steps::default();
        let plan = json!({"event": "plan", "steps": [
            {"title": "Vérifier les conteneurs", "tool": "lister_conteneurs"},
            {"title": "Relancer front-next", "tool": "redemarrer_conteneur"}]});
        assert!(steps.apply(&plan, ms(0)));
        assert!(!steps.apply(&json!({"event": "text", "text": "x"}), ms(0)));
        let call = |id: &str, tool: &str, plan: Value, summary: &str| {
            json!({"event": "step", "id": id, "tool": tool, "summary": summary,
                   "state": "waiting", "plan": plan})
        };
        steps.apply(&call("a", "lister_conteneurs", json!(0), "{}"), ms(10));
        steps.apply(
            &json!({"event": "state", "id": "a", "state": "granted", "level": "lecture"}),
            ms(20),
        );
        steps.apply(
            &json!({"event": "state", "id": "a", "state": "done"}),
            ms(30),
        );
        let restart = r#"{"conteneur":"front-next"}"#;
        steps.apply(
            &call("b", "redemarrer_conteneur", json!(null), restart),
            ms(40),
        );
        let states: Vec<State> = steps.lines.iter().map(|l| l.state).collect();
        assert_eq!(states, [State::Done, State::Planned, State::Waiting]);
        assert!(steps.lines[0].read);
        assert_eq!(steps.lines[2].text, "Je relance front-next");
        // A call waits as running first, then says it waits for the consent.
        assert_eq!(
            steps.lines[2].shown(Duration::from_millis(100)),
            State::Running
        );
        assert_eq!(steps.lines[2].shown(Duration::from_secs(1)), State::Waiting);
        assert!(steps.moving(Duration::from_millis(100)));
        assert!(!steps.moving(Duration::from_secs(1)));
        assert!(steps.busy(Duration::from_secs(1)));
        steps.end();
        assert!(!steps.busy(Duration::from_secs(1)));
        let states: Vec<State> = steps.lines.iter().map(|l| l.state).collect();
        assert_eq!(states, [State::Done, State::Planned, State::Stopped]);
        crate::i18n::set_thread_language(None);
    }

    #[test]
    fn stored_lines_show_at_once_and_a_lost_call_waits_plainly() {
        let mut steps = Steps::default();
        let step = json!({"event": "step", "id": "a", "tool": "x", "state": "waiting"});
        steps.apply(&step, None);
        assert_eq!(steps.lines[0].shown(Duration::ZERO), State::Waiting);
        assert_eq!(arrived(steps.lines[0].born, Duration::ZERO), 1.0);
        assert!(!steps.moving(Duration::ZERO));
        assert!(arrived(ms(0), Duration::from_millis(130)) < 1.0);
        // A decision for a call nobody saw changes nothing.
        steps.apply(&json!({"event": "state", "id": "z", "state": "done"}), None);
        assert_eq!(steps.lines[0].state, State::Waiting);
    }

    #[test]
    fn an_answer_types_in() {
        let at = Duration::from_secs(1);
        assert_eq!(typed("Déjà là", at, at), "");
        assert_eq!(typed("Déjà là", at, at + Duration::from_millis(10)), "Déj");
        assert_eq!(typed("Déjà là", at, at + Duration::from_secs(1)), "Déjà là");
    }

    #[test]
    fn every_tool_is_narrated_in_both_languages() {
        for language in crate::i18n::Language::ALL {
            for template in consent_steps::TEMPLATES {
                let said = consent_steps::narrate_in(language, template.tool, "{}");
                let words: String = said
                    .segments
                    .iter()
                    .filter_map(|s| match s {
                        Segment::Words(w) => Some(w.as_str()),
                        Segment::Value(_) => None,
                    })
                    .collect();
                assert!(!words.contains("sherlock-step"), "{}", template.tool);
            }
        }
    }
}
