//! The conversations' service of the session (ADR 0058, section 1): the store's only writer. It
//! listens on `$XDG_RUNTIME_DIR/sherlock/conversations.sock`, one JSON object per line, and
//! runs each request as the launcher ran it: `sherlockd --ask`, without a shell, the request and
//! the recap on its standard input, in a process group of its own. Every client that follows a
//! conversation gets its stored events, then the live ones, the words streamed (`delta`)
//! included: the launcher can hand a running request over to the application.
//!
//! | Request | Answer |
//! | --- | --- |
//! | `{"op": "create", "source", "project"}` | `{"ok": true, "conversation": {...}}` |
//! | `{"op": "ask", "id", "text", "attachments"}` | `{"ok": true}`, or `busy` while one runs there or three run |
//! | `{"op": "follow", "id"}` | Its events, one per line, `{"event": "live", "running"}` between the stored and the live ones, until the client goes |
//! | `{"op": "stop", "id"}` | `{"ok": true}`: the request's group killed, `stopped` stored |
//! | `{"op": "list"}`, `{"op": "search", "query"}` | `conversations`, `hits` |
//! | `{"op": "rename", "id", "title"}`, `{"op": "delete", "id"}`, `{"op": "delete-all"}` | `{"ok": true}` |
//!
//! A failure is `{"ok": false, "error": "<word>"}`.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use crate::projects::{Fields, Projects};
use crate::store::{MAX_EVENT, Source, Store, StoreError};
use crate::{Id, epoch_now};

/// Bytes of a client's line at most.
pub const MAX_REQUEST: u64 = 64 * 1024;
/// Bytes of a request's text at most.
pub const MAX_TEXT: usize = 16 * 1024;
/// Bytes of what `sherlockd --ask` reads at most (its `MAX_INPUT_BYTES`).
const MAX_INPUT: usize = 64 * 1024;
/// Requests running at once at most.
pub const MAX_RUNNING: usize = 3;
/// Events read from one request at most, as the launcher bounded them.
const MAX_EVENTS: usize = 10_000;
/// How long a client may take to send its line.
const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// A request running: its process, and who follows its conversation.
struct Running {
    child: Child,
}

#[derive(Default)]
struct State {
    running: HashMap<Id, Running>,
    followers: HashMap<Id, Vec<Sender<String>>>,
}

/// The service: the store, the program that answers, what runs.
#[derive(Clone)]
pub struct Service {
    store: Store,
    /// The projects (lot A-28g), when the service keeps them.
    projects: Option<Projects>,
    sherlockd: PathBuf,
    state: Arc<Mutex<State>>,
}

impl Service {
    pub fn new(store: Store, sherlockd: PathBuf) -> Self {
        Self {
            store,
            projects: None,
            sherlockd,
            state: Arc::default(),
        }
    }

    /// The same, keeping `projects` (lot A-28g).
    pub fn with_projects(mut self, projects: Projects) -> Self {
        self.projects = Some(projects);
        self
    }

    /// The answer to a request about the projects (lot A-28g).
    fn project(&self, op: &str, request: &Value) -> Result<Value, &'static str> {
        let projects = self.projects.as_ref().ok_or("unknown")?;
        let id = request["id"].as_str().and_then(Id::parse);
        let fields = || {
            Fields {
                name: request["name"].as_str().unwrap_or_default().to_owned(),
                folder: request["folder"].as_str().map(str::to_owned),
                instructions: request["instructions"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            }
            .checked(home().as_deref())
            .map_err(|e| word(&e))
        };
        match (op, id) {
            ("project-list", _) => projects.list().map(|p| json!({ "projects": p })),
            ("project-create", _) => projects
                .create(&fields()?, epoch_now())
                .map(|p| json!({ "project": p })),
            ("project-update", Some(id)) => projects
                .update(&id, &fields()?)
                .map(|p| json!({ "project": p })),
            ("project-delete", Some(id)) => {
                // Its conversations go with it, or leave it, as the user chose.
                let together = request["conversations"] == true;
                for summary in self.store.list().map_err(|e| word(&e))? {
                    if summary.project.as_deref() != Some(id.as_str()) {
                        continue;
                    }
                    let Some(conversation) = Id::parse(&summary.id) else {
                        continue;
                    };
                    if together {
                        let _ = self.stop(&conversation);
                        self.store.delete(&conversation).map_err(|e| word(&e))?;
                    } else {
                        let out = json!({ "event": "project", "project": null });
                        self.store
                            .append(&conversation, out, epoch_now())
                            .map_err(|e| word(&e))?;
                    }
                }
                projects.delete(&id).map(|()| json!({}))
            }
            _ => return Err("unknown"),
        }
        .map_err(|e| word(&e))
    }

    /// Moves conversation `id` into `project`, or out of any.
    fn move_to(&self, id: &Id, project: Option<&str>) -> Result<Value, &'static str> {
        if let Some(project) = project {
            let projects = self.projects.as_ref().ok_or("unknown")?;
            let project = Id::parse(project).ok_or("unknown")?;
            projects.get(&project).map_err(|e| word(&e))?;
        }
        let event = json!({ "event": "project", "project": project });
        self.store
            .append(id, event, epoch_now())
            .map(|()| json!({}))
            .map_err(|e| word(&e))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Answers the clients of `listener`, each on a thread of its own, until it fails.
    pub fn serve(&self, listener: &UnixListener) {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            if !same_user(&stream) {
                tracing::warn!("a client of another user, refused");
                continue;
            }
            let service = self.clone();
            let spawned = std::thread::Builder::new()
                .name("client".into())
                .spawn(move || {
                    if let Err(error) = service.client(stream) {
                        tracing::debug!(%error, "client");
                    }
                });
            if let Err(error) = spawned {
                tracing::warn!(%error, "no thread for a client");
            }
        }
    }

    /// One client: one request, its answer; a `follow` keeps the connection.
    fn client(&self, stream: UnixStream) -> io::Result<()> {
        stream.set_read_timeout(Some(READ_TIMEOUT))?;
        // A client that stops reading cannot hold the service.
        stream.set_write_timeout(Some(READ_TIMEOUT))?;
        let mut line = String::new();
        BufReader::new((&stream).take(MAX_REQUEST)).read_line(&mut line)?;
        let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        if request["op"] == "follow" {
            return self.follow(&request, &stream);
        }
        let answer = self.answer(&request);
        (&stream).write_all(format!("{answer}\n").as_bytes())
    }

    /// The answer to every request but `follow`.
    pub fn answer(&self, request: &Value) -> Value {
        let id = request["id"].as_str().and_then(Id::parse);
        let result = match (request["op"].as_str().unwrap_or_default(), id) {
            ("create", _) => {
                let source =
                    serde_json::from_value(request["source"].clone()).unwrap_or(Source::App);
                let project = request["project"].as_str();
                self.store
                    .create(source, project, epoch_now())
                    .map(|c| json!({ "conversation": c }))
                    .map_err(|e| word(&e))
            }
            ("ask", Some(id)) => self.ask(
                &id,
                request["text"].as_str().unwrap_or_default(),
                &attachments(&request["attachments"]),
            ),
            ("stop", Some(id)) => self.stop(&id),
            ("list", _) => self
                .store
                .list()
                .map(|c| json!({ "conversations": c }))
                .map_err(|e| word(&e)),
            ("search", _) => {
                let query = request["query"].as_str().unwrap_or_default();
                self.store
                    .search(query)
                    .map(|hits| {
                        let hits: Vec<Value> = hits
                            .into_iter()
                            .map(|h| json!({ "conversation": h.summary, "excerpt": h.excerpt }))
                            .collect();
                        json!({ "hits": hits })
                    })
                    .map_err(|e| word(&e))
            }
            ("rename", Some(id)) => {
                let title = request["title"].as_str().unwrap_or_default();
                self.store
                    .rename(&id, title, epoch_now())
                    .map(|()| json!({}))
                    .map_err(|e| word(&e))
            }
            ("delete", Some(id)) => {
                let _ = self.stop(&id);
                self.store
                    .delete(&id)
                    .map(|()| json!({}))
                    .map_err(|e| word(&e))
            }
            (op, _) if op.starts_with("project-") => self.project(op, request),
            ("move", Some(id)) => self.move_to(&id, request["project"].as_str()),
            ("delete-all", _) => {
                let ids: Vec<Id> = self.state().running.keys().cloned().collect();
                for id in ids {
                    let _ = self.stop(&id);
                }
                self.store
                    .delete_all()
                    .map(|()| json!({}))
                    .map_err(|e| word(&e))
            }
            _ => Err("unknown"),
        };
        match result {
            Ok(mut fields) => {
                fields["ok"] = json!(true);
                fields
            }
            Err(error) => json!({ "ok": false, "error": error }),
        }
    }

    /// Stores `event` and hands it to the followers of `id`; a `delta` is only handed.
    fn publish(&self, state: &mut State, id: &Id, event: Value) {
        if event["event"] != "delta"
            && let Err(error) = self.store.append(id, event.clone(), epoch_now())
        {
            tracing::warn!(%error, "an event not stored");
        }
        if let Some(followers) = state.followers.get_mut(id) {
            let line = event.to_string();
            followers.retain(|f| f.send(line.clone()).is_ok());
        }
    }

    /// Starts the request `text` in conversation `id`, with the files the user attached
    /// (lot A-28f): their paths go to sherlockd, which reads them; the store keeps their
    /// paths, names, sizes and SHA-256 (`fingerprint`), never their content.
    fn ask(&self, id: &Id, text: &str, attached: &[String]) -> Result<Value, &'static str> {
        let text = text.trim();
        if text.is_empty() || text.len() > MAX_TEXT {
            return Err("invalid");
        }
        // Their fingerprints, before the lock: hashing a file never holds the other clients.
        let files: Vec<Value> = attached.iter().map(|p| crate::fingerprint::of(p)).collect();
        let mut state = self.state();
        if state.running.contains_key(id) || state.running.len() >= MAX_RUNNING {
            return Err("busy");
        }
        let input = self.input(id, text, attached).map_err(|e| word(&e))?;
        let mut request = json!({ "event": "request", "text": text });
        if !attached.is_empty() {
            request["attachments"] = json!(attached);
            request["files"] = json!(files);
        }
        // Stored first: a full or newer conversation takes no more requests.
        self.store
            .append(id, request.clone(), epoch_now())
            .map_err(|e| word(&e))?;
        if let Some(followers) = state.followers.get_mut(id) {
            followers.retain(|f| f.send(request.to_string()).is_ok());
        }
        match self.spawn(id, input) {
            Ok(child) => {
                state.running.insert(id.clone(), Running { child });
                Ok(json!({}))
            }
            Err(error) => {
                tracing::warn!(%error, "sherlockd does not start");
                let failed = json!({ "event": "failed", "reason": "no-sherlockd" });
                self.publish(&mut state, id, failed);
                Ok(json!({}))
            }
        }
    }

    /// What `sherlockd --ask` reads: the request, the recap that fits beside it, the session.
    fn input(&self, id: &Id, text: &str, attached: &[String]) -> Result<String, StoreError> {
        let mut history = self.store.recap(id)?;
        let project = self.project_of(id);
        loop {
            let input = json!({ "request": text, "history": history, "session": id.as_str(),
                                "attachments": attached, "project": project });
            let input = input.to_string();
            if input.len() <= MAX_INPUT || history.is_empty() {
                return Ok(input);
            }
            history.remove(0);
        }
    }

    /// What sherlockd is told of the project of conversation `id` (lot A-28g): its folder,
    /// its instructions and its memory's file; `null` outside a project.
    fn project_of(&self, id: &Id) -> Value {
        let projects = self.projects.as_ref();
        let summary = self
            .store
            .list()
            .ok()
            .and_then(|list| list.into_iter().find(|s| s.id == id.as_str()));
        let project = summary
            .and_then(|s| s.project)
            .and_then(|p| Id::parse(&p))
            .and_then(|p| Some((projects?.get(&p).ok()?, projects?.memory(&p))));
        match project {
            Some((project, memory)) => json!({
                "name": project.name,
                "folder": project.folder,
                "instructions": project.instructions,
                "memory": memory.display().to_string(),
            }),
            None => Value::Null,
        }
    }

    /// Starts `sherlockd --ask` for `id`, and reads its events on a thread of its own.
    fn spawn(&self, id: &Id, input: String) -> io::Result<Child> {
        let mut child = Command::new(&self.sherlockd)
            .arg("--ask")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            // Its own group: « Arrêter » kills it with Claude Code and the proxy.
            .process_group(0)
            .spawn()?;
        let missing = || io::Error::other("no pipe");
        let mut stdin = child.stdin.take().ok_or_else(missing)?;
        let stdout = child.stdout.take().ok_or_else(missing)?;
        let service = self.clone();
        let id = id.clone();
        std::thread::Builder::new()
            .name("request".into())
            .spawn(move || {
                if let Err(error) = stdin.write_all(input.as_bytes()) {
                    tracing::warn!(%error, "request not written");
                }
                drop(stdin);
                service.read(&id, stdout);
            })?;
        Ok(child)
    }

    /// The events of a request, until it ends; an end without an answer is a failure.
    fn read(&self, id: &Id, stdout: impl Read) {
        let mut reader = BufReader::new(stdout);
        let mut ended = false;
        for _ in 0..MAX_EVENTS {
            let mut line = Vec::new();
            match (&mut reader)
                .take(MAX_EVENT as u64)
                .read_until(b'\n', &mut line)
            {
                Ok(0) | Err(_) => break,
                Ok(_) if !line.ends_with(b"\n") => break,
                Ok(_) => {}
            }
            let Ok(event) = serde_json::from_slice::<Value>(&line) else {
                continue;
            };
            let mut state = self.state();
            if !state.running.contains_key(id) {
                // Stopped meanwhile: what comes after is not this conversation's any more.
                return;
            }
            ended |= matches!(event["event"].as_str(), Some("answer" | "failed"));
            self.publish(&mut state, id, event);
            if ended {
                break;
            }
        }
        let mut state = self.state();
        let Some(mut running) = state.running.remove(id) else {
            return;
        };
        if !ended {
            let failed = json!({ "event": "failed", "reason": "failed" });
            self.publish(&mut state, id, failed);
        }
        drop(state);
        // sherlockd ends by itself once it answered; reaped here.
        let _ = running.child.wait();
    }

    /// Stops the request running in `id`: its whole group is killed.
    fn stop(&self, id: &Id) -> Result<Value, &'static str> {
        let mut state = self.state();
        let Some(mut running) = state.running.remove(id) else {
            return Err("not-running");
        };
        if let Some(group) = i32::try_from(running.child.id())
            .ok()
            .and_then(rustix::process::Pid::from_raw)
            && let Err(error) =
                rustix::process::kill_process_group(group, rustix::process::Signal::KILL)
        {
            tracing::warn!(%error, "the request's group not killed");
        }
        self.publish(&mut state, id, json!({ "event": "stopped" }));
        drop(state);
        let _ = running.child.wait();
        Ok(json!({}))
    }

    /// Sends the events of `id` to the client: the stored ones, then the live ones.
    fn follow(&self, request: &Value, mut stream: &UnixStream) -> io::Result<()> {
        let Some(id) = request["id"].as_str().and_then(Id::parse) else {
            return stream.write_all(b"{\"ok\":false,\"error\":\"unknown\"}\n");
        };
        let (sender, receiver): (Sender<String>, Receiver<String>) = mpsc::channel();
        {
            // Under the lock: no event is lost nor sent twice between the two.
            let mut state = self.state();
            let stored = match self.store.events(&id) {
                Ok(stored) => stored,
                Err(error) => {
                    let answer = json!({ "ok": false, "error": word(&error) });
                    return stream.write_all(format!("{answer}\n").as_bytes());
                }
            };
            for event in stored {
                stream.write_all(format!("{event}\n").as_bytes())?;
            }
            let running = state.running.contains_key(&id);
            stream.write_all(
                format!("{}\n", json!({ "event": "live", "running": running })).as_bytes(),
            )?;
            state.followers.entry(id).or_default().push(sender);
        }
        for line in receiver {
            stream.write_all(format!("{line}\n").as_bytes())?;
        }
        Ok(())
    }
}

/// Files attached to one request at most, as sherlockd reads them.
pub const MAX_ATTACHMENTS: usize = 4;
/// Bytes of an attached file's path at most.
const MAX_PATH: usize = 4096;

/// The attached files of a request: absolute paths, plain, bounded; anything else is left out.
fn attachments(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|p| p.starts_with('/') && p.len() <= MAX_PATH && !p.chars().any(char::is_control))
        .take(MAX_ATTACHMENTS)
        .map(str::to_owned)
        .collect()
}

/// The user's home folder, which a project's folder may not be.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|h| h.is_absolute())
}

/// One word for a store's error, for the clients.
fn word(error: &StoreError) -> &'static str {
    match error {
        StoreError::Unknown => "unknown",
        StoreError::Full => "full",
        StoreError::Newer(_) => "newer",
        StoreError::Invalid => "invalid",
        StoreError::TooMany => "too-many",
        StoreError::Io(_) => "io",
    }
}

/// Whether the client runs as this user.
fn same_user(stream: &UnixStream) -> bool {
    rustix::net::sockopt::socket_peercred(stream)
        .is_ok_and(|peer| peer.uid == rustix::process::getuid())
}

/// The service's socket: `<runtime>/sherlock/conversations.sock`.
pub fn socket(runtime: &Path) -> PathBuf {
    runtime.join("sherlock/conversations.sock")
}

/// The service's socket, bound, and the lock that keeps it alone.
#[derive(Debug)]
pub struct Listening {
    pub listener: UnixListener,
    /// Held as long as the service: the kernel drops it with the process.
    _lock: std::fs::File,
}

/// Listens as the service in `runtime`; `None` when another service holds the lock. A socket
/// left by a service that died is replaced.
pub fn listen(runtime: &Path) -> io::Result<Option<Listening>> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let dir = runtime.join("sherlock");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    if !std::fs::symlink_metadata(&dir)?.is_dir() {
        return Err(io::Error::other("not a folder"));
    }
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(dir.join("conversations.lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
        Err(std::fs::TryLockError::Error(error)) => return Err(error),
    }
    let path = socket(runtime);
    match std::fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    Ok(Some(Listening {
        listener: UnixListener::bind(&path)?,
        _lock: lock,
    }))
}

/// The program that answers: beside the session's programs (`SHERLOCKOS_BIN`), or in the
/// `PATH`, as the launcher finds it.
pub fn sherlockd() -> PathBuf {
    std::env::var_os("SHERLOCKOS_BIN")
        .map(|dir| PathBuf::from(dir).join("sherlockd"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("sherlockd"))
}
