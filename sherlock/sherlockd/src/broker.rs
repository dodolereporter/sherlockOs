//! The consent broker (lot A-11, ADR 0011 and ADR 0031): before a tool that is not a read runs,
//! the user is asked, in a window drawn by the compositor; the answer and the call are written
//! to an append-only journal.
//!
//! - **Read** runs freely, and is journaled.
//! - **Action** waits for the user's consent; **destructive** for a reinforced one, which the
//!   window asks for (ADR 0031). A read that reaches outside the machine is an action (rule S2,
//!   `Level::from_annotations`).
//! - **Refused by default**: anything but a consent refuses the call. The user says no, the
//!   window is closed, nobody answers within `CONSENT_TIMEOUT`, the compositor is unreachable or
//!   goes away mid-request, the journal cannot be written: refused.
//! - A consent is for one call: the tool and the exact arguments the user saw. It is a
//!   [`Permit`], which only this module makes and which [`crate::mcp::McpServers`] checks before
//!   anything reaches a server.

use std::fs::{File, OpenOptions};
use std::future::Future;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::mcp::Level;
use crate::own_server::json_line;

/// How long the user has to answer. Past it, the call is refused.
pub const CONSENT_TIMEOUT: Duration = Duration::from_secs(60);
/// Bytes of the arguments written to the journal.
pub const MAX_SUMMARY: usize = 2048;
/// Bytes of the arguments sent to the window: no more than its 4 lines of 56 characters
/// (`sherlock_ui::consent::ARGUMENT_LINES` and `ARGUMENT_COLUMNS`) can show.
pub const MAX_SHOWN: usize = 4 * 56;
/// Characters kept of a value cut in its middle, at least: its start and its end.
const MIN_VALUE: usize = 16;

/// What the user is asked about: one call.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// Unique within the session: the answer and the journal lines name it.
    pub id: u64,
    pub tool: String,
    pub level: Level,
    /// The arguments as JSON, cut to `MAX_SUMMARY`, for the journal.
    pub summary: String,
    /// The arguments as the window shows them, cut to `MAX_SHOWN` bytes: every argument
    /// named, a long value cut in its middle (`summary`).
    pub shown: String,
}

impl Request {
    /// The destructive level asks for a reinforced consent (ADR 0031).
    pub fn reinforced(&self) -> bool {
        self.level == Level::Destructive
    }
}

/// The user's answer, or why there is none. Only `Granted` lets the call run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Granted,
    /// The user refused, or closed the window.
    Denied,
    /// No answer within `CONSENT_TIMEOUT`.
    TimedOut,
    /// No compositor to ask, or it went away during the request.
    Unavailable,
    /// Not asked: the user already refused `MAX_REFUSALS` times in this session.
    Stopped,
}

impl Decision {
    fn key(self) -> &'static str {
        match self {
            Self::Granted => "granted",
            Self::Denied => "denied",
            Self::TimedOut => "timed-out",
            Self::Unavailable => "unavailable",
            Self::Stopped => "stopped",
        }
    }
}

/// Who asks the user: the compositor's consent window (A-11b), fakes in the tests.
pub trait Consent: Send {
    /// Asks the user about `request`. Anything but `Granted` refuses the call.
    fn ask<'a>(
        &'a mut self,
        request: &'a Request,
    ) -> Pin<Box<dyn Future<Output = Decision> + Send + 'a>>;

    /// Asks the user about a whole plan at once (lot A-21). Without a way to show it, nobody
    /// is asked: each call of the plan will be asked on its own.
    fn ask_plan<'a>(
        &'a mut self,
        plan: &'a PlanRequest,
    ) -> Pin<Box<dyn Future<Output = PlanDecision> + Send + 'a>> {
        Box::pin(async move { PlanDecision::refused(Decision::Unavailable, plan.steps.len()) })
    }
}

/// The steps of a plan at most.
pub const MAX_PLAN_STEPS: usize = 12;
/// How long the user has to answer a plan: longer than a call, each destructive step is held.
pub const PLAN_TIMEOUT: Duration = Duration::from_secs(120);

/// One exact call of a plan: its tool, its level, its arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedCall {
    pub tool: String,
    pub level: Level,
    pub arguments: Value,
}

/// What the user is asked about a plan (lot A-21): every step, as the window shows it, under
/// the plan's id.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanRequest {
    pub id: u64,
    pub steps: Vec<Request>,
}

/// The user's answer to a plan: the whole, then each step. A destructive step is covered only
/// when its own button was held (`held`); a read needs nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanDecision {
    pub decision: Decision,
    pub held: Vec<bool>,
}

impl PlanDecision {
    /// Nothing granted, for `steps` steps.
    pub fn refused(decision: Decision, steps: usize) -> Self {
        Self {
            decision,
            held: vec![false; steps],
        }
    }
}

/// A step of a plan the user accepted, waiting for the call it covers.
#[derive(Debug)]
struct Planned {
    plan: u64,
    /// From 1, as the window numbers them.
    step: usize,
    call: PlannedCall,
}

/// No one to ask: every call beyond read is refused. The broker of a session without the
/// compositor's consent window.
#[derive(Debug, Default)]
pub struct Nobody;

impl Consent for Nobody {
    fn ask<'a>(
        &'a mut self,
        _: &'a Request,
    ) -> Pin<Box<dyn Future<Output = Decision> + Send + 'a>> {
        Box::pin(async { Decision::Unavailable })
    }
}

/// The right to run one call: read, or consented. Made only here; neither `Clone` nor
/// constructible elsewhere, and consumed by the call it allows.
#[derive(Debug)]
pub struct Permit {
    id: u64,
    tool: String,
    arguments: Value,
    level: Level,
}

impl Permit {
    /// Whether it allows `tool`, of `level`, with exactly `arguments`.
    pub fn allows(&self, tool: &str, level: Level, arguments: &Value) -> bool {
        self.tool == tool && self.level == level && &self.arguments == arguments
    }

    /// The request it answers, for the journal line of the outcome.
    pub fn id(&self) -> u64 {
        self.id
    }
}

/// Why a call is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub level: Level,
    pub decision: Decision,
}

/// Refusals of the user (or requests left unanswered) in one session, after which nothing more
/// is asked: the calls beyond read are refused at once (`Decision::Stopped`). A model obeying a
/// hidden instruction may ask again and again until a tired user grants (consent fatigue);
/// each session is one request of Claude Code's (one proxy) or one agent.
pub const MAX_REFUSALS: usize = 3;

/// The broker of a session: who to ask, the journal, the number of the next request.
pub struct Broker {
    consent: Box<dyn Consent>,
    journal: Journal,
    timeout: Duration,
    next: u64,
    /// Requests refused or left unanswered so far.
    refusals: usize,
    /// The steps of the plans accepted, not called yet: each covers one exact call (A-21).
    planned: Vec<Planned>,
}

impl Broker {
    /// A broker that asks `consent` and writes to `journal`.
    pub fn new(consent: Box<dyn Consent>, journal: Journal) -> Self {
        Self {
            consent,
            journal,
            timeout: CONSENT_TIMEOUT,
            next: 1,
            refusals: 0,
            planned: Vec::new(),
        }
    }

    /// Nobody to ask, no journal: read only. The default of a tool host.
    pub fn closed() -> Self {
        Self::new(Box::new(Nobody), Journal::none())
    }

    /// Another answer delay, for the tests.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Decides whether `tool` of `level` may run with `arguments`: at once for a read, after
    /// the user's consent otherwise. Every decision is journaled; an action whose decision
    /// cannot be journaled is refused.
    pub async fn authorize(
        &mut self,
        tool: &str,
        level: Level,
        arguments: &Value,
    ) -> Result<Permit, Refusal> {
        let request = Request {
            id: self.next,
            tool: tool.to_owned(),
            level,
            summary: summary(arguments, MAX_SUMMARY),
            shown: summary(arguments, MAX_SHOWN),
        };
        self.next += 1;
        // A call of a plan the user accepted: exactly that tool, level and arguments, once.
        let planned = (level != Level::Read)
            .then(|| {
                self.planned.iter().position(|p| {
                    p.call.tool == tool && p.call.level == level && p.call.arguments == *arguments
                })
            })
            .flatten()
            .map(|index| self.planned.remove(index));
        let decision = if level == Level::Read || planned.is_some() {
            Decision::Granted
        } else {
            self.ask(&request).await
        };
        let step = planned.as_ref().map(|p| (p.plan, p.step));
        let written = self.journal.decision(&request, decision, step);
        if let Err(error) = &written {
            tracing::error!(%error, tool, "consent journal not written");
        }
        let decision = match (decision, written) {
            // A read stays free when the journal fails; an action does not run unrecorded.
            (Decision::Granted, Err(_)) if level != Level::Read => Decision::Unavailable,
            (decision, _) => decision,
        };
        if decision != Decision::Granted {
            tracing::warn!(tool, %level, decision = decision.key(), "call refused");
            return Err(Refusal { level, decision });
        }
        Ok(Permit {
            id: request.id,
            tool: tool.to_owned(),
            arguments: arguments.clone(),
            level,
        })
    }

    /// Asks the user about a whole plan at once (lot A-21, decision 1 of J4): one consent
    /// covers exactly these calls, each destructive step only when its own button was held.
    /// Returns, for each step, whether it is covered: such a call then runs without asking
    /// again, once; any other call asks. The plan and the answer are journaled; a plan that
    /// cannot be journaled covers nothing.
    pub async fn propose(&mut self, calls: &[PlannedCall]) -> Result<Vec<bool>, Refusal> {
        let id = self.next;
        self.next += 1;
        let steps: Vec<Request> = calls
            .iter()
            .map(|call| Request {
                id,
                tool: call.tool.clone(),
                level: call.level,
                summary: summary(&call.arguments, MAX_SUMMARY / 4),
                shown: summary(&call.arguments, MAX_SHOWN),
            })
            .collect();
        let level = calls.iter().map(|c| c.level).max().unwrap_or(Level::Read);
        let plan = PlanRequest { id, steps };
        let answer = if self.refusals >= MAX_REFUSALS {
            PlanDecision::refused(Decision::Stopped, calls.len())
        } else {
            let asked = self.consent.ask_plan(&plan);
            match tokio::time::timeout(self.timeout.max(PLAN_TIMEOUT), asked).await {
                Ok(answer) => answer,
                Err(_) => PlanDecision::refused(Decision::TimedOut, calls.len()),
            }
        };
        if matches!(answer.decision, Decision::Denied | Decision::TimedOut) {
            self.refusals += 1;
        }
        let granted = answer.decision == Decision::Granted;
        let covered: Vec<bool> = calls
            .iter()
            .enumerate()
            .map(|(i, call)| match call.level {
                Level::Read => true,
                Level::Action => granted,
                Level::Destructive => granted && answer.held.get(i) == Some(&true),
            })
            .collect();
        let written = self.journal.plan(&plan, answer.decision, &covered);
        if let Err(error) = &written {
            tracing::error!(%error, "consent journal not written: plan refused");
        }
        let decision = match (answer.decision, written) {
            (Decision::Granted, Err(_)) => Decision::Unavailable,
            (decision, _) => decision,
        };
        if decision != Decision::Granted {
            tracing::warn!(
                steps = calls.len(),
                decision = decision.key(),
                "plan refused"
            );
            return Err(Refusal { level, decision });
        }
        for (index, call) in calls.iter().enumerate() {
            if covered[index] && call.level != Level::Read {
                self.planned.push(Planned {
                    plan: id,
                    step: index + 1,
                    call: call.clone(),
                });
            }
        }
        Ok(covered)
    }

    /// Asks the user, within the answer delay; past `MAX_REFUSALS` refusals, asks no more.
    async fn ask(&mut self, request: &Request) -> Decision {
        if self.refusals >= MAX_REFUSALS {
            return Decision::Stopped;
        }
        let decision = match tokio::time::timeout(self.timeout, self.consent.ask(request)).await {
            Ok(decision) => decision,
            Err(_) => Decision::TimedOut,
        };
        if matches!(decision, Decision::Denied | Decision::TimedOut) {
            self.refusals += 1;
        }
        decision
    }

    /// Writes the outcome of the call of request `id`, with the tool's error when it failed
    /// (a refused path, A-13), cut to 512 characters.
    pub fn outcome(&mut self, id: u64, tool: &str, outcome: &str, error: Option<&str>) {
        let error = error.map(|e| crate::own_server::cut(e, 512));
        if let Err(error) = self.journal.outcome(id, tool, outcome, error.as_deref()) {
            tracing::error!(%error, tool, "consent journal not written");
        }
    }
}

/// The arguments as one line of JSON, at most `max` bytes, every hidden character escaped
/// (`own_server::json_line`): a right-to-left override or a zero-width space cannot make the
/// window show another path than the one used.
///
/// The consent covers the whole arguments (`Permit::allows`), so what is cut must not hide one:
/// when they do not fit, every argument of an object stays named, and each long value is cut in
/// its middle, its start and end kept (`~/Documents/a…/rapport.txt`). Only when the names alone
/// do not fit is the line cut at its end, with « … ».
fn summary(arguments: &Value, max: usize) -> String {
    let whole = json_line(arguments);
    if whole.len() <= max {
        return whole;
    }
    if let Value::Object(map) = arguments {
        // Room left for the values, once the names, quotes, colons and commas are counted.
        let names: usize = map.keys().map(|k| json_line(&json!(k)).len() + 4).sum();
        let room = max.saturating_sub(names + 2) / map.len().max(1);
        // Each value as text, then quoted again: its own escapes count.
        let budget = room.saturating_sub(4).max(MIN_VALUE);
        let cut: serde_json::Map<String, Value> = map
            .iter()
            .map(|(name, value)| {
                let text = match value {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                let kept = if json_line(&json!(text)).len() <= budget + 2 {
                    value.clone()
                } else {
                    Value::String(middle(&text, budget))
                };
                (name.clone(), kept)
            })
            .collect();
        let line = json_line(&Value::Object(cut));
        if line.len() <= max {
            return line;
        }
        return end_cut(&line, max);
    }
    end_cut(&whole, max)
}

/// `text` cut in its middle to `max` bytes at most once quoted and escaped: its start, « … »,
/// its end.
fn middle(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    // An escaped character takes up to 6 (`\u202e`): shrink until it fits.
    let mut keep = max.saturating_sub(1).min(chars.len().saturating_sub(1));
    loop {
        let head = keep.div_ceil(2);
        let tail = keep / 2;
        let cut: String = chars[..head]
            .iter()
            .chain(std::iter::once(&'…'))
            .chain(&chars[chars.len() - tail..])
            .collect();
        if keep == 0 || json_line(&json!(cut)).len() <= max + 2 {
            return cut;
        }
        keep -= 1;
    }
}

/// `text` cut to `max` bytes at most, on a character boundary, « … » at the end.
fn end_cut(text: &str, max: usize) -> String {
    let mut end = max.saturating_sub('…'.len_utf8()).min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// The journal of consents and calls: one JSON object per line, only ever appended to, readable
/// by the user (`$XDG_STATE_HOME/sherlock/journal.jsonl`, 0600).
pub struct Journal {
    file: Option<File>,
    /// The session written on each line (A-20e): the ids start again at 1 with each broker.
    session: String,
}

/// Whether `id` may name a session: 1 to 64 ASCII letters, digits or `-`.
pub fn valid_session(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// A session of its own for this process: its pid and when it started, in hexadecimal, then
/// the nanoseconds, so that two processes of the same second differ.
pub fn new_session() -> String {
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

/// The name a file attached by the user takes in the journal (lot A-28f).
pub const ATTACHED_TOOL: &str = "fichier_joint";

impl Journal {
    /// No journal: a read still runs; an action is refused (nothing to record it in).
    pub fn none() -> Self {
        Self {
            file: None,
            session: new_session(),
        }
    }

    /// The same journal, its lines written for `session` (one conversation of the shell's
    /// panel, A-20e); a name that is not [`valid_session`] keeps the process's own.
    pub fn for_session(mut self, session: &str) -> Self {
        if valid_session(session) {
            self.session = session.to_owned();
        }
        self
    }

    /// The session written on each line.
    pub fn session(&self) -> &str {
        &self.session
    }

    /// Opens `path` to append to it: created 0600, never truncated, never through a symbolic
    /// link (a link planted there could make it write elsewhere).
    pub fn open(path: &Path) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(path)?;
        Ok(Self {
            file: Some(file),
            session: new_session(),
        })
    }

    /// Where the session's journal is: `$XDG_STATE_HOME/sherlock/journal.jsonl`, or under
    /// `~/.local/state`.
    pub fn default_path() -> Option<PathBuf> {
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                let home = std::env::var_os("HOME").map(PathBuf::from)?;
                Some(home.join(".local/state"))
            })?;
        Some(state.join("sherlock/journal.jsonl"))
    }

    /// The decision of a call; `step`: the plan and the step that covered it (A-21).
    fn decision(
        &mut self,
        request: &Request,
        decision: Decision,
        step: Option<(u64, usize)>,
    ) -> io::Result<()> {
        let mut line = json!({
            "time": seconds(),
            "id": request.id,
            "tool": request.tool,
            "level": request.level.to_string(),
            "arguments": request.summary,
            "decision": decision.key(),
        });
        if let Some((plan, step)) = step {
            line["plan"] = json!(plan);
            line["step"] = json!(step);
        }
        self.write(line)
    }

    /// A file the user attached to a request, read by sherlockd itself before it (lot A-28f,
    /// ADR 0058): no consent asked, the user's gesture is the consent, but it is noted as a
    /// read of the user's, so that « Tout ce que Sherlock fait est noté » stays true.
    pub fn attached(&mut self, shown: &str, size: u64, read: bool) -> io::Result<()> {
        self.write(json!({
            "time": seconds(),
            "id": 0,
            "tool": ATTACHED_TOOL,
            "level": "lecture",
            "arguments": json!({ "chemin": shown, "octets": size }).to_string(),
            "decision": if read { "granted" } else { "denied" },
            "origin": "user",
        }))
    }

    /// A plan, the user's answer, and which steps it covers (A-21).
    fn plan(&mut self, plan: &PlanRequest, decision: Decision, covered: &[bool]) -> io::Result<()> {
        let steps: Vec<Value> = plan
            .steps
            .iter()
            .map(
                |s| json!({ "tool": s.tool, "level": s.level.to_string(), "arguments": s.summary }),
            )
            .collect();
        self.write(json!({
            "time": seconds(),
            "id": plan.id,
            "kind": "plan",
            "steps": steps,
            "decision": decision.key(),
            "covered": covered,
        }))
    }

    fn outcome(
        &mut self,
        id: u64,
        tool: &str,
        outcome: &str,
        error: Option<&str>,
    ) -> io::Result<()> {
        let mut line = json!({ "time": seconds(), "id": id, "tool": tool, "outcome": outcome });
        if let Some(error) = error {
            line["error"] = Value::String(error.to_owned());
        }
        self.write(line)
    }

    /// One line, written at once: `serde_json` escapes every line break of the values, so
    /// that what a tool or the model writes cannot forge a line.
    fn write(&mut self, line: Value) -> io::Result<()> {
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| io::Error::other("no journal"))?;
        let mut line = line;
        line["session"] = Value::String(self.session.clone());
        let mut bytes = line.to_string().into_bytes();
        bytes.push(b'\n');
        file.write_all(&bytes)?;
        file.flush()
    }
}

fn seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers each request with the next decision; records what it was asked.
    struct Fake(Vec<Decision>, Vec<Request>);

    impl Consent for Fake {
        fn ask<'a>(
            &'a mut self,
            request: &'a Request,
        ) -> Pin<Box<dyn Future<Output = Decision> + Send + 'a>> {
            self.1.push(request.clone());
            let decision = if self.0.is_empty() {
                Decision::Denied
            } else {
                self.0.remove(0)
            };
            Box::pin(async move { decision })
        }
    }

    /// Never answers.
    struct Silent;

    impl Consent for Silent {
        fn ask<'a>(
            &'a mut self,
            _: &'a Request,
        ) -> Pin<Box<dyn Future<Output = Decision> + Send + 'a>> {
            Box::pin(std::future::pending())
        }
    }

    fn journal(name: &str) -> (PathBuf, Journal) {
        let dir =
            std::env::temp_dir().join(format!("sherlockd-broker-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("journal.jsonl");
        let journal = Journal::open(&path).unwrap();
        (path, journal)
    }

    #[tokio::test]
    async fn only_a_consent_lets_an_action_run_and_every_decision_is_journaled() {
        let (path, journal) = journal("decisions");
        let decisions = vec![Decision::Granted, Decision::Denied, Decision::Unavailable];
        let mut broker = Broker::new(Box::new(Fake(decisions, Vec::new())), journal);
        let args = json!({ "path": "/home/x/a\nforged" });
        // Read: free, nobody asked.
        let read = broker.authorize("lire", Level::Read, &args).await.unwrap();
        assert!(read.allows("lire", Level::Read, &args));
        // Action granted: for exactly that call.
        let permit = broker
            .authorize("ranger", Level::Action, &args)
            .await
            .unwrap();
        assert!(permit.allows("ranger", Level::Action, &args));
        assert!(!permit.allows("ranger", Level::Action, &json!({ "path": "/" })));
        assert!(!permit.allows("vider", Level::Action, &args));
        broker.outcome(permit.id(), "ranger", "ok", None);
        // Refused, or nobody to ask: no permit.
        for decision in [Decision::Denied, Decision::Unavailable] {
            let refused = broker.authorize("vider", Level::Destructive, &args).await;
            assert_eq!(
                refused.unwrap_err(),
                Refusal {
                    level: Level::Destructive,
                    decision
                }
            );
        }
        // Four decisions and one outcome, one line each: the argument's line break escaped.
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[1]["decision"], "granted");
        assert_eq!(lines[2]["outcome"], "ok");
        assert_eq!(lines[3]["decision"], "denied");
        assert_eq!(lines[4]["decision"], "unavailable");
        // Each line names its session (A-20e): the ids start again with each broker.
        let session = lines[0]["session"].as_str().unwrap();
        assert!(valid_session(session));
        assert!(lines.iter().all(|l| l["session"] == session));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_session_is_a_plain_name_and_each_process_has_its_own() {
        let (path, journal) = journal("sessions");
        assert_eq!(journal.for_session("c0ffee-1").session(), "c0ffee-1");
        for trapped in ["", "a b", "a\nb", "\"}", &"x".repeat(65)] {
            assert!(!valid_session(trapped), "{trapped:?}");
            assert_ne!(Journal::none().for_session(trapped).session(), trapped);
        }
        assert!(valid_session(&new_session()));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[tokio::test]
    async fn no_answer_in_time_is_a_refusal_and_the_destructive_level_asks_more() {
        let mut broker =
            Broker::new(Box::new(Silent), Journal::none()).with_timeout(Duration::from_millis(20));
        let refused = broker
            .authorize("vider", Level::Destructive, &json!({}))
            .await;
        // The journal cannot be written either: refused all the same.
        assert!(refused.is_err());
        let request = Request {
            id: 1,
            tool: "vider".into(),
            level: Level::Destructive,
            summary: String::new(),
            shown: String::new(),
        };
        assert!(request.reinforced());
        assert!(
            !Request {
                level: Level::Action,
                ..request
            }
            .reinforced()
        );
    }

    #[tokio::test]
    async fn an_action_that_cannot_be_journaled_does_not_run() {
        let consent = Box::new(Fake(vec![Decision::Granted], Vec::new()));
        let mut broker = Broker::new(consent, Journal::none());
        let refused = broker.authorize("ranger", Level::Action, &json!({})).await;
        assert_eq!(refused.unwrap_err().decision, Decision::Unavailable);
        // A read still runs without a journal.
        assert!(
            broker
                .authorize("lire", Level::Read, &json!({}))
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn after_three_refusals_nothing_more_is_asked() {
        let (path, journal) = journal("refusals");
        let decisions = vec![Decision::Denied, Decision::Granted, Decision::Denied];
        let mut broker = Broker::new(Box::new(Fake(decisions, Vec::new())), journal)
            .with_timeout(Duration::from_secs(5));
        let args = json!({});
        let mut got = Vec::new();
        for _ in 0..6 {
            let decision = match broker.authorize("vider", Level::Destructive, &args).await {
                Ok(_) => Decision::Granted,
                Err(refusal) => refusal.decision,
            };
            got.push(decision);
        }
        // The fake refuses what it has no answer for: the fourth request is its third refusal.
        use Decision::{Denied, Granted, Stopped};
        assert_eq!(got, [Denied, Granted, Denied, Denied, Stopped, Stopped]);
        // A read still runs, unasked.
        assert!(broker.authorize("lire", Level::Read, &args).await.is_ok());
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("\"stopped\"").count(), 2, "{text}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn the_journal_never_follows_a_planted_link() {
        let dir = std::env::temp_dir().join(format!("sherlockd-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("elsewhere");
        let link = dir.join("journal.jsonl");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(Journal::open(&link).is_err());
        assert!(!target.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_summary_is_bounded() {
        let long = json!({ "text": "é".repeat(MAX_SUMMARY) });
        let cut = summary(&long, MAX_SUMMARY);
        assert!(cut.len() <= MAX_SUMMARY && cut.contains('…'));
        let short = json!({ "chemin": "~/Documents/a.txt" });
        assert_eq!(summary(&short, MAX_SHOWN), short.to_string());
    }

    #[test]
    fn what_is_shown_names_every_argument_and_hides_no_character() {
        // A long first value no longer pushes the next arguments out of the window.
        let padded = json!({
            "a_note": "x".repeat(3000),
            "chemin": format!("~/Documents/{}/rapport.txt", "y".repeat(400)),
            "z_cible": "~/.bashrc",
        });
        for max in [MAX_SHOWN, MAX_SUMMARY] {
            let shown = summary(&padded, max);
            assert!(shown.len() <= max, "{shown}");
            let back: Value = serde_json::from_str(&shown).unwrap();
            assert_eq!(back["z_cible"], "~/.bashrc", "{shown}");
            let path = back["chemin"].as_str().unwrap();
            assert!(path.starts_with("~/Documents/") && path.ends_with("/rapport.txt"));
            assert_eq!(path.contains('…'), max == MAX_SHOWN, "{path}");
        }
        // Hidden characters escaped, never shown as they are.
        let trapped = json!({ "chemin": "facture\u{202e}txt.exe\u{200b}" });
        let shown = summary(&trapped, MAX_SHOWN);
        assert!(
            shown.contains("\\u202e") && shown.contains("\\u200b"),
            "{shown}"
        );
        assert!(!shown.chars().any(crate::own_server::hidden));
        // Too many names for the room: cut at the end, and said so.
        let many: serde_json::Map<String, Value> = (0..100)
            .map(|i| (format!("argument_{i}"), json!(i)))
            .collect();
        let shown = summary(&Value::Object(many), MAX_SHOWN);
        assert!(shown.len() <= MAX_SHOWN && shown.ends_with('…'));
        // Not an object: cut at the end.
        let list = json!(["z".repeat(500)]);
        assert!(summary(&list, MAX_SHOWN).ends_with('…'));
    }
}
