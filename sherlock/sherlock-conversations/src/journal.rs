//! The consent journal as Sherlock's application and the launcher show it (lots A-19d and
//! A-28e): « Tout ce que Sherlock fait est noté ». The consent broker of sherlockd writes each
//! decision and each outcome to `$XDG_STATE_HOME/sherlock/journal.jsonl` (`docs/sherlockd.md`);
//! they read its end, bounded, off their interface thread, newest first, all of it or a
//! conversation's (its session). Nothing here writes it: a conversation deleted leaves it.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Bytes read from the end of the journal, at most.
pub const MAX_READ: u64 = 256 * 1024;
/// Entries kept, the newest.
pub const MAX_ENTRIES: usize = 60;

/// A call, as the journal tells it: when it was decided, the tool, its level, the decision,
/// and its outcome once written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub time: i64,
    id: u64,
    /// The broker's session (A-20e): the conversation of the panel it belongs to. Older lines
    /// have none.
    pub session: Option<String>,
    pub tool: String,
    pub level: String,
    pub decision: String,
    pub outcome: Option<String>,
}

/// The journal of the user: `$XDG_STATE_HOME/sherlock/journal.jsonl`, or under `~/.local/state`.
pub fn path() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?;
    Some(state.join("sherlock/journal.jsonl"))
}

/// The newest entries of the journal at `path`, newest first: its last `MAX_READ` bytes, the
/// line cut by the start of the reading left out. Blocking: off the interface thread.
pub fn read(path: &Path) -> Vec<Entry> {
    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let length = file.metadata().map_or(0, |m| m.len());
    let start = length.saturating_sub(MAX_READ);
    if file.seek(SeekFrom::Start(start)).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if file.take(MAX_READ).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines = text.lines();
    if start > 0 {
        lines.next();
    }
    let mut entries: Vec<Entry> = Vec::new();
    for line in lines {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let field = |name: &str| value.get(name).and_then(Value::as_str).map(str::to_owned);
        let (Some(id), Some(tool)) = (value.get("id").and_then(Value::as_u64), field("tool"))
        else {
            continue;
        };
        if let Some(decision) = field("decision") {
            entries.push(Entry {
                time: value.get("time").and_then(Value::as_i64).unwrap_or(0),
                id,
                session: field("session"),
                tool,
                level: field("level").unwrap_or_default(),
                decision,
                outcome: None,
            });
        } else if let Some(outcome) = field("outcome") {
            // The last decision of that call, in its session: the numbers start again with each.
            let session = field("session");
            if let Some(entry) = entries.iter_mut().rev().find(|e| {
                e.id == id && e.tool == tool && e.outcome.is_none() && e.session == session
            }) {
                entry.outcome = Some(outcome);
            }
        }
    }
    entries.reverse();
    entries.truncate(MAX_ENTRIES);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_of_the_journal_is_read_newest_first_each_outcome_to_its_session() {
        let dir =
            std::env::temp_dir().join(format!("conversations-journal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.jsonl");
        let lines = [
            r#"{"time":10,"id":1,"tool":"list","level":"lecture","decision":"granted"}"#,
            r#"{"time":11,"id":1,"tool":"list","outcome":"ok"}"#,
            "not json",
            r#"{"time":40,"id":1,"tool":"restart","level":"action","decision":"granted","session":"a"}"#,
            r#"{"time":41,"id":1,"tool":"restart","level":"action","decision":"granted","session":"b"}"#,
            r#"{"time":42,"id":1,"tool":"restart","outcome":"error","session":"a"}"#,
        ];
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        let entries = read(&path);
        let found: Vec<(Option<&str>, Option<&str>)> = entries
            .iter()
            .map(|e| (e.session.as_deref(), e.outcome.as_deref()))
            .collect();
        assert_eq!(
            found,
            [
                (Some("b"), None),
                (Some("a"), Some("error")),
                (None, Some("ok"))
            ]
        );
        let big = format!("{}\n{}\n", "x".repeat(MAX_READ as usize), lines[0]);
        std::fs::write(&path, big).unwrap();
        assert_eq!(read(&path).len(), 1);
        assert!(read(&dir.join("missing")).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
