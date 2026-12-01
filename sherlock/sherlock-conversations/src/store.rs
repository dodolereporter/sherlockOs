//! The store of the conversations (ADR 0058, section 2), under Sherlock's data folder:
//!
//! - `conversations/<id>.jsonl`: a first line `{"v": 1, "id", "created", "source",
//!   "project"}`, then one event per line, each with its time (`at`), appended whole: the
//!   request, Sherlock's texts, his plan, the steps and their states, the answer or why there is
//!   none; a rename or a move to a project is an event too, so that the list can be rebuilt;
//! - `conversations/index.json`: the list (title, dates, project, source), written whole and
//!   atomically, rebuilt from the files when it is missing or unreadable.
//!
//! Folders 0700, files 0600, never opened through a link, every read bounded. Plain files of the
//! user, not encrypted by Sherlock: the encryption of the disk covers them (ADR 0050). One
//! writer at a time: the service of the session.

use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Id;
use crate::fold::fold;

/// The version of the files written; a newer one is read but never written to.
pub const VERSION: u64 = 1;
/// Bytes of a conversation's file at most: beyond, it takes no more requests.
pub const MAX_CONVERSATION: u64 = 8 * 1024 * 1024;
/// Conversations at most.
pub const MAX_CONVERSATIONS: usize = 2_000;
/// Bytes of a title at most.
pub const MAX_TITLE: usize = 120;
/// Bytes of one event's line at most.
pub const MAX_EVENT: usize = 256 * 1024;
/// Bytes of the recap's exchanges at most, as sherlockd bounds its history.
pub const MAX_RECAP: usize = 64 * 1024;
/// Results of a search at most.
pub const MAX_HITS: usize = 50;
/// Bytes of the index read at most.
const MAX_INDEX: u64 = 4 * 1024 * 1024;
/// Bytes of a search result's excerpt at most.
const EXCERPT: usize = 160;
/// The events whose text a search looks into.
const SAID: [&str; 3] = ["request", "text", "answer"];

/// Where a conversation was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    App,
    Launcher,
}

/// A conversation in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub id: String,
    /// Empty until its first request, which names it until the user renames it.
    pub title: String,
    pub created: i64,
    /// Its last request or end, in seconds since 1970.
    pub updated: i64,
    #[serde(default)]
    pub project: Option<String>,
    pub source: Source,
}

/// A conversation a search found, and the line where it found the first word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub summary: Summary,
    pub excerpt: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("no such conversation")]
    Unknown,
    #[error("the conversation is full")]
    Full,
    #[error("written by a newer version ({0})")]
    Newer(u64),
    #[error("not an event that can be stored")]
    Invalid,
    #[error("too many conversations")]
    TooMany,
}

#[derive(Serialize, Deserialize)]
struct Index {
    v: u64,
    conversations: Vec<Summary>,
}

/// The conversations under a data folder.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
    /// Held while the index is read, changed and written again: the service's clients and its
    /// requests' readers write it from several threads, and none may lose another's change
    /// (a rename during a request's end).
    index_lock: std::sync::Arc<std::sync::Mutex<()>>,
}

impl Store {
    /// The store under `root` (Sherlock's data folder), its folders created 0700. A folder
    /// replaced by a link is refused.
    pub fn open(root: &Path) -> Result<Self, StoreError> {
        let dir = root.join("conversations");
        DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
        for folder in [root, dir.as_path()] {
            if !std::fs::symlink_metadata(folder)?.is_dir() {
                return Err(io::Error::other("not a folder").into());
            }
        }
        Ok(Self {
            dir,
            index_lock: std::sync::Arc::default(),
        })
    }

    /// Reads the index, changes it with `change` and writes it again, under the index's lock.
    fn indexed(&self, change: impl FnOnce(&mut Vec<Summary>)) -> Result<(), StoreError> {
        let _held = self
            .index_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut index = self.index()?;
        change(&mut index);
        self.write_index(&index)
    }

    fn file(&self, id: &Id) -> PathBuf {
        self.dir.join(format!("{id}.jsonl"))
    }

    /// A new conversation, without a title until its first request.
    pub fn create(
        &self,
        source: Source,
        project: Option<&str>,
        now: i64,
    ) -> Result<Summary, StoreError> {
        let index = self.index()?;
        if index.len() >= MAX_CONVERSATIONS {
            return Err(StoreError::TooMany);
        }
        let id = Id::new()?;
        let header = json!({ "v": VERSION, "id": id.as_str(), "created": now,
                             "source": source, "project": project });
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(self.file(&id))?;
        file.write_all(format!("{header}\n").as_bytes())?;
        let summary = Summary {
            id: id.to_string(),
            title: String::new(),
            created: now,
            updated: now,
            project: project.map(str::to_owned),
            source,
        };
        let made = summary.clone();
        self.indexed(move |index| index.push(made))?;
        Ok(summary)
    }

    /// Appends `event` (an object with its `event` name) to conversation `id`, with its time.
    pub fn append(&self, id: &Id, mut event: Value, now: i64) -> Result<(), StoreError> {
        let name = event
            .get("event")
            .and_then(Value::as_str)
            .ok_or(StoreError::Invalid)?
            .to_owned();
        event
            .as_object_mut()
            .ok_or(StoreError::Invalid)?
            .insert("at".into(), json!(now));
        let line = format!("{event}\n");
        if line.len() > MAX_EVENT {
            return Err(StoreError::Invalid);
        }
        let file = open_existing(&self.file(id), true)?;
        let version = header(&file)?.get("v").and_then(Value::as_u64).unwrap_or(0);
        if version != VERSION {
            return Err(StoreError::Newer(version));
        }
        if file.metadata()?.len() + line.len() as u64 > MAX_CONVERSATION {
            return Err(StoreError::Full);
        }
        (&file).write_all(line.as_bytes())?;
        if !matches!(
            name.as_str(),
            "request" | "answer" | "failed" | "stopped" | "title" | "project"
        ) {
            return Ok(());
        }
        self.indexed(|index| {
            // Not there: written meanwhile without the index, the next reading rebuilds it.
            if let Some(summary) = index.iter_mut().find(|s| s.id == id.as_str()) {
                apply(summary, &event);
            }
        })
    }

    /// The events of conversation `id`, its first line left out, in order.
    pub fn events(&self, id: &Id) -> Result<Vec<Value>, StoreError> {
        let file = open_existing(&self.file(id), false)?;
        let mut lines = BufReader::new(file.take(MAX_CONVERSATION + MAX_EVENT as u64)).lines();
        let first = lines.next().ok_or(StoreError::Unknown)??;
        let version = serde_json::from_str::<Value>(&first)
            .ok()
            .and_then(|h| h.get("v").and_then(Value::as_u64))
            .ok_or(StoreError::Invalid)?;
        if version > VERSION {
            return Err(StoreError::Newer(version));
        }
        Ok(lines
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str::<Value>(&line).ok())
            .filter(|event| event.get("event").and_then(Value::as_str).is_some())
            .collect())
    }

    /// The conversations, the most recent first.
    pub fn list(&self) -> Result<Vec<Summary>, StoreError> {
        let mut list = self.index()?;
        list.sort_by(|a, b| b.updated.cmp(&a.updated).then(b.created.cmp(&a.created)));
        Ok(list)
    }

    /// Renames conversation `id`: one line, cut to `MAX_TITLE`.
    pub fn rename(&self, id: &Id, title: &str, now: i64) -> Result<(), StoreError> {
        let title = title_of(title);
        if title.is_empty() {
            return Err(StoreError::Invalid);
        }
        self.append(id, json!({ "event": "title", "title": title }), now)
    }

    /// Deletes conversation `id` for good.
    pub fn delete(&self, id: &Id) -> Result<(), StoreError> {
        match std::fs::remove_file(self.file(id)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(StoreError::Unknown);
            }
            other => other?,
        }
        self.indexed(|index| index.retain(|s| s.id != id.as_str()))
    }

    /// Deletes every conversation.
    pub fn delete_all(&self) -> Result<(), StoreError> {
        for id in self.ids()? {
            std::fs::remove_file(self.file(&id))?;
        }
        self.indexed(Vec::clear)
    }

    /// Deletes the conversations untouched for `age` seconds at `now`; how many went.
    pub fn purge(&self, age: i64, now: i64) -> Result<usize, StoreError> {
        let old: Vec<Id> = self
            .index()?
            .iter()
            .filter(|s| s.updated < now.saturating_sub(age))
            .filter_map(|s| Id::parse(&s.id))
            .collect();
        for id in &old {
            self.delete(id)?;
        }
        Ok(old.len())
    }

    /// The conversations holding every word of `query`, without case nor accents, in their
    /// title, their requests or Sherlock's words; the most recent first, `MAX_HITS` at most.
    pub fn search(&self, query: &str) -> Result<Vec<Hit>, StoreError> {
        let terms: Vec<String> = fold(query).split_whitespace().map(str::to_owned).collect();
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let mut hits = Vec::new();
        for summary in self.list()? {
            let Some(id) = Id::parse(&summary.id) else {
                continue;
            };
            let said: Vec<String> = self
                .events(&id)
                .unwrap_or_default()
                .iter()
                .filter(|e| SAID.contains(&e["event"].as_str().unwrap_or_default()))
                .filter_map(|e| e["text"].as_str().map(str::to_owned))
                .collect();
            let all = fold(&format!("{}\n{}", summary.title, said.join("\n")));
            if !terms.iter().all(|t| all.contains(t.as_str())) {
                continue;
            }
            let excerpt = said
                .iter()
                .flat_map(|text| text.lines())
                .find(|line| fold(line).contains(terms[0].as_str()))
                .map(|line| cut(line.trim(), EXCERPT));
            hits.push(Hit { summary, excerpt });
            if hits.len() == MAX_HITS {
                break;
            }
        }
        Ok(hits)
    }

    /// The exchanges of conversation `id` that sherlockd's recap takes: each request and its
    /// final answer, the most recent that fit in `MAX_RECAP` bytes, oldest first.
    pub fn recap(&self, id: &Id) -> Result<Vec<(String, String)>, StoreError> {
        let mut pairs = Vec::new();
        let mut asked: Option<String> = None;
        for event in self.events(id)? {
            let text = event["text"].as_str().unwrap_or_default().to_owned();
            match event["event"].as_str() {
                Some("request") => asked = Some(text),
                Some("answer") => pairs.extend(asked.take().map(|q| (q, text))),
                _ => {}
            }
        }
        let mut kept = Vec::new();
        let mut size = 0;
        for (request, answer) in pairs.into_iter().rev() {
            size += request.len() + answer.len();
            if size > MAX_RECAP {
                break;
            }
            kept.push((request, answer));
        }
        kept.reverse();
        Ok(kept)
    }

    /// The list as the index has it; rebuilt from the files when it is missing, unreadable or
    /// of another version.
    fn index(&self) -> Result<Vec<Summary>, StoreError> {
        let path = self.dir.join("index.json");
        let read = open_existing(&path, false).ok().and_then(|file| {
            let mut bytes = Vec::new();
            file.take(MAX_INDEX).read_to_end(&mut bytes).ok()?;
            serde_json::from_slice::<Index>(&bytes).ok()
        });
        match read {
            Some(index) if index.v == VERSION => Ok(index.conversations),
            _ => self.rebuild(),
        }
    }

    /// The ids of the conversations' files.
    fn ids(&self) -> Result<Vec<Id>, StoreError> {
        let mut ids = Vec::new();
        for entry in std::fs::read_dir(&self.dir)? {
            let name = entry?.file_name();
            let name = name.to_string_lossy();
            ids.extend(name.strip_suffix(".jsonl").and_then(Id::parse));
        }
        Ok(ids)
    }

    /// The list made again from the files, and written.
    fn rebuild(&self) -> Result<Vec<Summary>, StoreError> {
        let mut list = Vec::new();
        for id in self.ids()? {
            let Ok(file) = open_existing(&self.file(&id), false) else {
                continue;
            };
            let Ok(head) = header(&file) else {
                continue;
            };
            let created = head["created"].as_i64().unwrap_or_default();
            let mut summary = Summary {
                id: id.to_string(),
                title: String::new(),
                created,
                updated: created,
                project: head["project"].as_str().map(str::to_owned),
                source: serde_json::from_value(head["source"].clone()).unwrap_or(Source::App),
            };
            for event in self.events(&id).unwrap_or_default() {
                apply(&mut summary, &event);
            }
            list.push(summary);
        }
        self.write_index(&list)?;
        Ok(list)
    }

    /// Writes the index whole: a new file, then renamed over the old one.
    fn write_index(&self, list: &[Summary]) -> Result<(), StoreError> {
        let index = Index {
            v: VERSION,
            conversations: list.to_vec(),
        };
        let bytes = serde_json::to_vec(&index).map_err(io::Error::other)?;
        let temporary = self.dir.join("index.json.new");
        // Left by a write that did not end: the folder is the user's alone.
        let _ = std::fs::remove_file(&temporary);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        std::fs::rename(&temporary, self.dir.join("index.json"))?;
        Ok(())
    }
}

/// What `event` changes in the list: a request names a conversation without a title, a
/// rename names it, a move sets its project, a request or an end moves it up.
fn apply(summary: &mut Summary, event: &Value) {
    let at = event["at"].as_i64().unwrap_or(summary.updated);
    match event["event"].as_str() {
        Some("request") => {
            if summary.title.is_empty() {
                summary.title = title_of(event["text"].as_str().unwrap_or_default());
            }
            summary.updated = at;
        }
        Some("answer" | "failed" | "stopped") => summary.updated = at,
        Some("title") => summary.title = title_of(event["title"].as_str().unwrap_or_default()),
        Some("project") => summary.project = event["project"].as_str().map(str::to_owned),
        _ => {}
    }
}

/// `text` as a title: one line, its blanks and hidden characters turned into spaces, cut.
fn title_of(text: &str) -> String {
    let line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    cut(&line, MAX_TITLE)
}

/// `text` cut to `max` bytes on a character boundary, « … » after.
fn cut(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max - '…'.len_utf8();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// Opens an existing file of the store, never through a link, never a pipe.
fn open_existing(path: &Path, append: bool) -> Result<File, StoreError> {
    let file = OpenOptions::new()
        .read(true)
        .append(append)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => StoreError::Unknown,
            _ => StoreError::Io(error),
        })?;
    if !file.metadata()?.is_file() {
        return Err(StoreError::Unknown);
    }
    Ok(file)
}

/// The first line of a conversation's file.
fn header(file: &File) -> Result<Value, StoreError> {
    let mut line = String::new();
    BufReader::new(file.take(MAX_EVENT as u64)).read_line(&mut line)?;
    serde_json::from_str(&line).map_err(|_| StoreError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn store(name: &str) -> (Store, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("conversations-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        (Store::open(&root.join("sherlock")).unwrap(), root)
    }

    fn id(summary: &Summary) -> Id {
        Id::parse(&summary.id).unwrap()
    }

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn a_conversation_keeps_its_events_and_its_first_request_names_it() {
        let (store, root) = store("events");
        let made = store.create(Source::Launcher, None, 100).unwrap();
        let c = id(&made);
        store
            .append(
                &c,
                json!({"event": "request", "text": "Relance\nfront-next"}),
                101,
            )
            .unwrap();
        store
            .append(&c, json!({"event": "text", "text": "Je regarde."}), 102)
            .unwrap();
        store
            .append(&c, json!({"event": "answer", "text": "C'est fait."}), 103)
            .unwrap();
        let events = store.events(&c).unwrap();
        assert_eq!(events.len(), 3);
        assert_eq!(
            (events[2]["text"].as_str(), events[2]["at"].as_i64()),
            (Some("C'est fait."), Some(103))
        );
        let list = store.list().unwrap();
        assert_eq!(list[0].title, "Relance front-next");
        assert_eq!((list[0].updated, list[0].source), (103, Source::Launcher));
        assert_eq!(mode(&root.join("sherlock/conversations")), 0o700);
        assert_eq!(mode(&store.file(&c)), 0o600);
        assert_eq!(mode(&root.join("sherlock/conversations/index.json")), 0o600);
        // Not an event, or too long: refused.
        assert!(matches!(
            store.append(&c, json!(["x"]), 104),
            Err(StoreError::Invalid)
        ));
        let long = json!({"event": "text", "text": "x".repeat(MAX_EVENT)});
        assert!(matches!(
            store.append(&c, long, 104),
            Err(StoreError::Invalid)
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_list_is_rebuilt_from_the_files_rename_and_project_included() {
        let (store, root) = store("rebuild");
        let a = store.create(Source::App, None, 10).unwrap();
        let b = store.create(Source::App, None, 20).unwrap();
        store
            .append(
                &id(&a),
                json!({"event": "request", "text": "Mon disque"}),
                30,
            )
            .unwrap();
        store.rename(&id(&a), "  Disque\tplein  ", 31).unwrap();
        store
            .append(&id(&b), json!({"event": "project", "project": "site"}), 32)
            .unwrap();
        let before = store.list().unwrap();
        assert_eq!(before[0].title, "Disque plein", "the most recent first");
        for broken in [&b"not json"[..], br#"{"v": 2, "conversations": []}"#] {
            std::fs::write(store.dir.join("index.json"), broken).unwrap();
            assert_eq!(store.list().unwrap(), before);
        }
        std::fs::remove_file(store.dir.join("index.json")).unwrap();
        // A file whose name is no id is left aside.
        std::fs::write(store.dir.join("../escape.jsonl"), "{}").unwrap();
        std::fs::write(store.dir.join("notanid.jsonl"), "{\"v\":1}\n").unwrap();
        assert_eq!(store.list().unwrap(), before);
        assert_eq!(before[1].project.as_deref(), Some("site"));
        assert!(matches!(
            store.rename(&id(&a), " \n ", 40),
            Err(StoreError::Invalid)
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_full_or_newer_conversation_takes_nothing_more_and_links_are_never_followed() {
        let (store, root) = store("bounds");
        let c = id(&store.create(Source::App, None, 1).unwrap());
        let chunk = "x".repeat(MAX_EVENT - 100);
        let mut written = 0;
        let full = loop {
            match store.append(&c, json!({"event": "text", "text": chunk}), 2) {
                Ok(()) => written += 1,
                Err(error) => break error,
            }
        };
        assert!(matches!(full, StoreError::Full), "{full}");
        assert!(
            written > 30 && std::fs::metadata(store.file(&c)).unwrap().len() <= MAX_CONVERSATION
        );
        let newer = id(&store.create(Source::App, None, 1).unwrap());
        std::fs::write(
            store.file(&newer),
            "{\"v\":2}\n{\"event\":\"text\",\"text\":\"a\"}\n",
        )
        .unwrap();
        assert!(matches!(store.events(&newer), Err(StoreError::Newer(2))));
        let later = json!({"event": "text", "text": "b"});
        assert!(matches!(
            store.append(&newer, later, 3),
            Err(StoreError::Newer(2))
        ));
        // A link planted at a conversation's place, or the index's.
        let elsewhere = root.join("elsewhere.jsonl");
        std::fs::write(&elsewhere, "{\"v\":1}\n").unwrap();
        std::fs::remove_file(store.file(&newer)).unwrap();
        std::os::unix::fs::symlink(&elsewhere, store.file(&newer)).unwrap();
        assert!(store.events(&newer).is_err());
        let event = json!({"event": "text", "text": "c"});
        assert!(store.append(&newer, event, 3).is_err());
        assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), "{\"v\":1}\n");
        std::fs::remove_file(store.dir.join("index.json")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, store.dir.join("index.json")).unwrap();
        assert_eq!(store.list().unwrap().len(), 1, "rebuilt, the link replaced");
        assert!(
            !std::fs::symlink_metadata(store.dir.join("index.json"))
                .unwrap()
                .is_symlink()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_search_finds_every_word_without_case_nor_accents() {
        let (store, root) = store("search");
        let a = id(&store.create(Source::App, None, 1).unwrap());
        store
            .append(&a, json!({"event": "request", "text": "Installe Steam"}), 2)
            .unwrap();
        let answer = "Voilà.\nLe paquet steam est installé, lance-le depuis le Dock.";
        store
            .append(&a, json!({"event": "answer", "text": answer}), 3)
            .unwrap();
        let b = id(&store.create(Source::App, None, 4).unwrap());
        store
            .append(
                &b,
                json!({"event": "request", "text": "Le réseau est lent"}),
                5,
            )
            .unwrap();
        let hits = store.search("INSTALLE dock").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].summary.id, a.as_str());
        assert_eq!(hits[0].excerpt.as_deref(), Some("Installe Steam"));
        let hits = store.search("reseau").unwrap();
        assert_eq!(
            (hits.len(), hits[0].excerpt.as_deref()),
            (1, Some("Le réseau est lent"))
        );
        assert!(store.search("  ").unwrap().is_empty());
        assert!(store.search("steam réseau").unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_recap_takes_the_newest_exchanges_that_fit() {
        let (store, root) = store("recap");
        let c = id(&store.create(Source::App, None, 1).unwrap());
        let long = "y".repeat(MAX_RECAP / 3);
        for n in 0..5 {
            store
                .append(&c, json!({"event": "request", "text": format!("q{n}")}), 2)
                .unwrap();
            store
                .append(&c, json!({"event": "text", "text": "en route"}), 2)
                .unwrap();
            if n != 3 {
                store
                    .append(&c, json!({"event": "answer", "text": long}), 2)
                    .unwrap();
            }
        }
        let recap = store.recap(&c).unwrap();
        let asked: Vec<&str> = recap.iter().map(|(q, _)| q.as_str()).collect();
        assert_eq!(
            asked,
            ["q2", "q4"],
            "the newest that fit; a request without an answer left out"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn deleted_purged_or_all_erased_conversations_are_gone() {
        let (store, root) = store("delete");
        let old = id(&store.create(Source::App, None, 100).unwrap());
        let kept = id(&store.create(Source::App, None, 100).unwrap());
        store
            .append(&kept, json!({"event": "request", "text": "encore là"}), 900)
            .unwrap();
        let third = id(&store.create(Source::App, None, 950).unwrap());
        assert_eq!(store.purge(500, 1000).unwrap(), 1);
        assert!(matches!(store.events(&old), Err(StoreError::Unknown)));
        store.delete(&third).unwrap();
        assert!(matches!(store.delete(&third), Err(StoreError::Unknown)));
        let left: Vec<String> = store.list().unwrap().into_iter().map(|s| s.id).collect();
        assert_eq!(left, [kept.to_string()]);
        store.delete_all().unwrap();
        assert!(store.list().unwrap().is_empty());
        assert!(!store.file(&kept).exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
