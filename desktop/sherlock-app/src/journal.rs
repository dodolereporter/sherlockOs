//! The journal in Sherlock's application (ADR 0058, section 9, lot A-28e): « Tout ce que
//! Sherlock fait est noté », the conversation's (its session in the journal) or all of it, as
//! the launcher's panel shows it. The reading is `sherlock_conversations::journal`, off the
//! interface thread; here, its lines and times in the interface's language.

pub use sherlock_conversations::journal::{Entry, path, read};

/// The line of an entry, as the board writes them: the launcher's words.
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
