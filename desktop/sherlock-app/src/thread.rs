//! A conversation as the window shows it, made from its events (`docs/sherlock-conversations.md`):
//! the requests, Sherlock's texts, his plan and its steps with the state the consent broker gave
//! each, the answer or why there is none. The words streamed (`delta`) show while a text is
//! written, and give way to the text once it ends.

use std::collections::HashMap;

use iced::widget::markdown;
use serde_json::Value;

/// A step of the plan, as a call of a tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub id: String,
    pub tool: String,
    pub summary: String,
    /// `waiting`, `granted`, `refused`, `done`, `failed`.
    pub state: String,
    /// Run at the read level, with no consent asked.
    pub read: bool,
    /// The step of the plan it takes (lot A-28e), as sherlockd says it.
    pub plan: Option<usize>,
}

/// A step Sherlock announced before acting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub title: String,
    pub description: String,
    pub tool: String,
}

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
    Plan(Vec<Planned>),
    Step(Step),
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
}

impl Thread {
    /// Takes one event of the conversation.
    pub fn apply(&mut self, event: &Value) {
        let field = |name: &str| event[name].as_str().unwrap_or_default().to_owned();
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
            }
            "text" => {
                self.clear_writing();
                self.said(field("text"));
            }
            "plan" => {
                let steps = event["steps"].as_array().cloned().unwrap_or_default();
                let planned = steps
                    .iter()
                    .map(|s| Planned {
                        title: s["title"].as_str().unwrap_or_default().to_owned(),
                        description: s["description"].as_str().unwrap_or_default().to_owned(),
                        tool: s["tool"].as_str().unwrap_or_default().to_owned(),
                    })
                    .collect();
                self.parts.push(Part::Plan(planned));
            }
            "step" => self.parts.push(Part::Step(Step {
                id: field("id"),
                tool: field("tool"),
                summary: field("summary"),
                state: field("state"),
                read: false,
                plan: event["plan"].as_u64().and_then(|i| usize::try_from(i).ok()),
            })),
            "state" => {
                let id = field("id");
                let level = event["level"].as_str();
                for part in self.parts.iter_mut().rev() {
                    if let Part::Step(step) = part
                        && step.id == id
                    {
                        step.state = field("state");
                        if let Some(level) = level {
                            step.read = level == "lecture";
                        }
                        break;
                    }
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
    }

    fn clear_writing(&mut self) {
        self.writing.clear();
        self.writing_rendered = markdown::Content::default();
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn thread(events: &[Value]) -> Thread {
        let mut thread = Thread::default();
        for event in events {
            thread.apply(event);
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
        t.apply(&json!({"event": "text", "text": "Paris, bien sûr."}));
        assert!(t.writing.is_empty());
        t.apply(&json!({"event": "answer", "text": "Paris, bien sûr."}));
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
            json!({"event": "state", "id": "a", "state": "granted", "level": "action"}),
            json!({"event": "state", "id": "a", "state": "done"}),
            json!({"event": "live", "running": false}),
        ]);
        let Part::Step(step) = &t.parts[2] else {
            panic!("{:?}", t.parts)
        };
        assert_eq!((step.state.as_str(), step.read), ("done", false));
        assert!(matches!(&t.parts[1], Part::Plan(p) if p[0].tool == "restart"));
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
