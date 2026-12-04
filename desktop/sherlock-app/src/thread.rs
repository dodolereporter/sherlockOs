//! A conversation as the window shows it, made from its events (`docs/sherlock-conversations.md`):
//! the requests, Sherlock's texts, the steps of his work as one stream of short lines per
//! request (`sherlock_ui::sherlock::steps`, lot A-31), the answer or why there is none. The
//! words streamed (`delta`) show while a text is written, and give way to the text once it
//! ends. What comes live comes in: each part keeps the time it came.

use std::collections::HashMap;
use std::time::Duration;

use iced::widget::markdown;
use serde_json::Value;
use sherlock_ui::sherlock::steps::{self, Steps};

/// Why a request has no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Offline,
    NotInstalled,
    NotLoggedIn,
    NoSherlockd,
    Other,
    /// The user pressed « Arrêter ».
    Stopped,
    /// The service lost it (a restart of the session) before its end.
    Interrupted,
}

/// A part of the conversation, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Request(String),
    /// A text of Sherlock's, or his final answer.
    Said(String),
    /// The steps of the request: its plan and its calls, as they go.
    Steps(Steps),
    Failed(Failure),
}

/// The conversation open in the window.
#[derive(Debug, Default)]
pub struct Thread {
    pub parts: Vec<Part>,
    /// Sherlock's texts parsed as Markdown once, by their place in `parts` (lot A-28d2): the
    /// view never parses.
    pub rendered: HashMap<usize, markdown::Content>,
    /// The words of the text being written, and the same parsed as they come.
    pub writing: String,
    pub writing_rendered: markdown::Content,
    /// A request runs: « Arrêter » shows, the field waits.
    pub running: bool,
    /// The stored events are read: what comes now is live.
    pub live: bool,
    /// The files attached to the last request (lot A-28f): they stay with the conversation.
    pub attached: Vec<String>,
    /// When each part came live, by its place in `parts`, and the words being written.
    pub born: HashMap<usize, Duration>,
    pub writing_born: Option<Duration>,
}

impl Thread {
    /// Takes one event of the conversation, `now` when it comes live.
    pub fn apply(&mut self, event: &Value, now: Option<Duration>) {
        let field = |name: &str| event[name].as_str().unwrap_or_default().to_owned();
        let parts = self.parts.len();
        // The words already shown as written do not come in again.
        let written = match event["event"].as_str() {
            Some("text" | "answer") => self.writing_born,
            _ => None,
        };
        self.apply_part(event, now, &field);
        if let Some(now) = now {
            for place in parts..self.parts.len() {
                self.born.insert(place, written.unwrap_or(now));
            }
        }
    }

    fn apply_part(&mut self, event: &Value, now: Option<Duration>, field: &dyn Fn(&str) -> String) {
        match event["event"].as_str().unwrap_or_default() {
            "request" => {
                self.attached = event["attachments"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                self.parts.push(Part::Request(field("text")));
                self.writing.clear();
                self.running = true;
            }
            "delta" => {
                let words = field("text");
                self.writing_rendered.push_str(&words);
                self.writing.push_str(&words);
                if self.writing_born.is_none() {
                    self.writing_born = now;
                }
            }
            "text" => {
                self.clear_writing();
                self.said(field("text"));
            }
            // The steps of the request: made at its first plan or call.
            "plan" | "step" | "state" => {
                if self.current_steps().is_none() && event["event"] != "state" {
                    self.parts.push(Part::Steps(Steps::default()));
                }
                if let Some(steps) = self.current_steps() {
                    steps.apply(event, now);
                }
            }
            "answer" => {
                self.end();
                let answer = field("text");
                self.drop_repeated(&answer);
                self.said(answer);
            }
            "failed" => {
                self.end();
                let failure = match event["reason"].as_str() {
                    Some("offline") => Failure::Offline,
                    Some("not-installed") => Failure::NotInstalled,
                    Some("not-logged-in") => Failure::NotLoggedIn,
                    Some("no-sherlockd") => Failure::NoSherlockd,
                    _ => Failure::Other,
                };
                self.parts.push(Part::Failed(failure));
            }
            "stopped" => {
                self.end();
                self.parts.push(Part::Failed(Failure::Stopped));
            }
            "live" => {
                self.live = true;
                // Stored as running, but the service runs nothing there: lost on the way.
                if self.running && event["running"] != true {
                    self.end();
                    self.parts.push(Part::Failed(Failure::Interrupted));
                }
            }
            _ => {}
        }
    }

    fn end(&mut self) {
        self.running = false;
        self.clear_writing();
        if let Some(steps) = self.current_steps() {
            steps.end();
        }
    }

    fn clear_writing(&mut self) {
        self.writing.clear();
        self.writing_rendered = markdown::Content::default();
        self.writing_born = None;
    }

    /// The steps of the request running, if it has some.
    fn current_steps(&mut self) -> Option<&mut Steps> {
        for part in self.parts.iter_mut().rev() {
            match part {
                Part::Steps(steps) => return Some(steps),
                Part::Request(_) => return None,
                _ => {}
            }
        }
        None
    }

    /// A part still coming in at `now`, or a step about to change: the window asks for frames.
    pub fn moving(&self, now: Duration) -> bool {
        let coming = |born: &Duration| now < *born + steps::APPEAR;
        self.born.values().any(coming)
            || self.writing_born.as_ref().is_some_and(coming)
            || self
                .parts
                .iter()
                .any(|p| matches!(p, Part::Steps(s) if s.moving(now)))
    }

    /// A text of Sherlock's, parsed once.
    fn said(&mut self, text: String) {
        self.rendered
            .insert(self.parts.len(), markdown::Content::parse(&text));
        self.parts.push(Part::Said(text));
    }

    /// Claude Code gives the last texts of a request, then the same words as its answer (lot
    /// Q-112): the texts it repeats go, the answer stays.
    fn drop_repeated(&mut self, answer: &str) {
        let answer: String = answer.split_whitespace().collect();
        let mut joined = String::new();
        let mut from = self.parts.len();
        for (index, part) in self.parts.iter().enumerate().rev() {
            let Part::Said(said) = part else { break };
            joined = said.split_whitespace().collect::<String>() + &joined;
            if !answer.ends_with(&joined) {
                break;
            }
            if joined == answer {
                from = index;
                break;
            }
        }
        self.parts.truncate(from);
        self.rendered.retain(|place, _| *place < from);
        self.born.retain(|place, _| *place < from);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn thread(events: &[Value]) -> Thread {
        let mut thread = Thread::default();
        for event in events {
            thread.apply(event, None);
        }
        thread
    }

    #[test]
    fn the_words_show_while_written_then_the_text_takes_their_place() {
        let mut t = thread(&[
            json!({"event": "live", "running": false}),
            json!({"event": "request", "text": "La capitale ?"}),
            json!({"event": "delta", "text": "Paris, "}),
            json!({"event": "delta", "text": "bien"}),
        ]);
        assert!(t.running && t.live);
        assert_eq!(t.writing, "Paris, bien");
        t.apply(&json!({"event": "text", "text": "Paris, bien sûr."}), None);
        assert!(t.writing.is_empty());
        t.apply(
            &json!({"event": "answer", "text": "Paris, bien sûr."}),
            None,
        );
        assert!(!t.running);
        assert_eq!(t.rendered.len(), 1, "each text parsed once");
        assert!(t.rendered.contains_key(&1));
        assert_eq!(
            t.parts,
            [
                Part::Request("La capitale ?".into()),
                Part::Said("Paris, bien sûr.".into())
            ],
            "the text the answer repeats goes"
        );
    }

    #[test]
    fn the_steps_follow_the_broker_and_a_lost_request_is_said() {
        let t = thread(&[
            json!({"event": "request", "text": "Relance front-next"}),
            json!({"event": "plan", "steps": [{"title": "Relancer", "description": "front-next", "tool": "restart"}]}),
            json!({"event": "step", "id": "a", "tool": "restart", "summary": "{}", "state": "waiting"}),
            json!({"event": "state", "id": "z", "state": "done"}),
            json!({"event": "state", "id": "a", "state": "granted", "level": "action"}),
            json!({"event": "state", "id": "a", "state": "done"}),
            json!({"event": "live", "running": false}),
        ]);
        let Part::Steps(steps) = &t.parts[1] else {
            panic!("{:?}", t.parts)
        };
        assert_eq!(t.parts.len(), 3, "one block of steps for the request");
        assert_eq!(
            steps.lines.len(),
            2,
            "the plan's step, and the call outside it"
        );
        assert_eq!(steps.lines[0].text, "Relancer");
        assert_eq!(steps.lines[1].state, steps::State::Done);
        assert_eq!(t.parts.last(), Some(&Part::Failed(Failure::Interrupted)));
        assert!(!t.running);
        let t = thread(&[
            json!({"event": "request", "text": "x"}),
            json!({"event": "stopped"}),
            json!({"event": "request", "text": "y"}),
            json!({"event": "failed", "reason": "offline"}),
        ]);
        assert_eq!(t.parts[1], Part::Failed(Failure::Stopped));
        assert_eq!(t.parts[3], Part::Failed(Failure::Offline));
    }

    #[test]
    fn what_comes_live_comes_in_once() {
        let at = |ms| Some(Duration::from_millis(ms));
        let mut t = Thread::default();
        t.apply(&json!({"event": "request", "text": "q"}), None);
        t.apply(&json!({"event": "delta", "text": "Je "}), at(10));
        t.apply(&json!({"event": "answer", "text": "Je regarde."}), at(500));
        assert_eq!(t.born.get(&1), Some(&Duration::from_millis(10)));
        assert!(t.moving(Duration::from_millis(100)));
        assert!(!t.moving(Duration::from_secs(2)));
        assert!(!t.born.contains_key(&0), "a stored part shows at once");
    }

    #[test]
    fn only_the_texts_the_answer_repeats_go() {
        let t = thread(&[
            json!({"event": "request", "text": "q"}),
            json!({"event": "text", "text": "Je regarde."}),
            json!({"event": "text", "text": "C'est"}),
            json!({"event": "text", "text": "fait."}),
            json!({"event": "answer", "text": "C'est fait."}),
        ]);
        assert_eq!(
            t.parts[1..],
            [
                Part::Said("Je regarde.".into()),
                Part::Said("C'est fait.".into())
            ]
        );
    }
}
