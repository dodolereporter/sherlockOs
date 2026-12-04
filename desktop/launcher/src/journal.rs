//! The journal in the panel « Demande à Sherlock » (lot A-19d), as on the Sherlock board: the
//! reading is `sherlock_conversations::journal`, shared with Sherlock's application (lot
//! A-28e); here, its lines and times in the interface's language.

pub use sherlock_conversations::journal::{Entry, MAX_ENTRIES, MAX_READ, path, read};

/// The line of an entry, in the interface's language, as the board writes them.
pub fn line(entry: &Entry) -> String {
    sherlock_ui::launcher::sherlock::journal_line(
        &entry.decision,
        entry.level == "lecture",
        &entry.tool,
        matches!(entry.outcome.as_deref(), Some("error" | "failed")),
    )
}

/// The time of an entry, « 21:46 » or "9:46 PM" as the region writes it, in the local time
/// zone.
pub fn time(entry: &Entry) -> String {
    match appearance_config::local(entry.time) {
        Ok(tm) => sherlock_ui::i18n::Region::current().clock(
            u8::try_from(tm.tm_hour).unwrap_or_default(),
            u8::try_from(tm.tm_min).unwrap_or_default(),
        ),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_of_the_journal_is_read_newest_first_with_outcomes() {
        let dir = std::env::temp_dir().join(format!("launcher-journal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.jsonl");
        let lines = [
            r#"{"time":10,"id":1,"tool":"list","level":"lecture","arguments":"{}","decision":"granted"}"#,
            r#"{"time":11,"id":1,"tool":"list","outcome":"ok"}"#,
            "not json",
            r#"{"time":20,"id":2,"tool":"restart","level":"action","arguments":"{}","decision":"granted"}"#,
            r#"{"time":21,"id":2,"tool":"restart","outcome":"error","error":"x"}"#,
            r#"{"time":30,"id":1,"tool":"empty","level":"destructif","arguments":"{}","decision":"denied"}"#,
            // Two sessions at once, the same id and tool: each outcome to its own decision.
            r#"{"time":40,"id":1,"tool":"restart","level":"action","decision":"granted","session":"a"}"#,
            r#"{"time":41,"id":1,"tool":"restart","level":"action","decision":"granted","session":"b"}"#,
            r#"{"time":42,"id":1,"tool":"restart","outcome":"error","session":"a"}"#,
        ];
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        let entries = read(&path);
        let (b, a) = (&entries[0], &entries[1]);
        assert_eq!(
            (b.session.as_deref(), b.outcome.as_deref()),
            (Some("b"), None)
        );
        assert_eq!(
            (a.session.as_deref(), a.outcome.as_deref()),
            (Some("a"), Some("error"))
        );
        let entries = &entries[2..];
        let tools: Vec<&str> = entries.iter().map(|e| e.tool.as_str()).collect();
        assert_eq!(tools, ["empty", "restart", "list"]);
        assert_eq!(entries[1].outcome.as_deref(), Some("error"));
        assert_eq!(entries[2].outcome.as_deref(), Some("ok"));
        assert!(line(&entries[2]).starts_with("Lecture"));
        assert!(line(&entries[1]).contains("avec ton accord"));
        assert!(line(&entries[1]).contains("erreur"));
        assert!(line(&entries[0]).contains("refus"));
        // A journal larger than what is read: its end only, the cut line left out.
        let big = format!("{}\n{}\n", "x".repeat(MAX_READ as usize), lines[0]);
        std::fs::write(&path, big).unwrap();
        assert_eq!(read(&path).len(), 1);
        assert!(read(&dir.join("missing")).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
