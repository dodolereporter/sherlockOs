//! A client of the conversations' service, for the application, the launcher and the tests:
//! blocking, so each caller runs it off its interface thread.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use crate::Id;
use crate::projects::{Fields, Project};
use crate::store::{MAX_EVENT, Source, Summary};

/// How long an answer may take.
const TIMEOUT: Duration = Duration::from_secs(10);
/// Bytes of an answer at most: a list of 2,000 conversations fits.
const MAX_ANSWER: u64 = 8 * 1024 * 1024;
/// When nobody answers, how many times a client tries again once it started the service, and
/// how long it waits between two tries.
const TRIES: u32 = 10;
const RETRY: Duration = Duration::from_millis(300);

/// Why the service did not do it.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("the service cannot be reached: {0}")]
    Io(#[from] io::Error),
    /// The service's word: `busy`, `full`, `unknown`…
    #[error("the service refused: {0}")]
    Refused(String),
}

/// The service at a socket.
#[derive(Debug, Clone)]
pub struct Client {
    path: PathBuf,
}

impl Client {
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
        }
    }

    /// The service of the session: its socket in the session's runtime folder.
    pub fn of_session() -> Option<Self> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())?;
        Some(Self::new(&crate::service::socket(&runtime)))
    }

    /// Runs `call`; when nobody listens, starts the service (the session should have, ADR
    /// 0058) and tries again a few times. Blocking: off any interface thread.
    pub fn with_service<T>(
        &self,
        call: impl Fn(&Self) -> Result<T, ClientError>,
    ) -> Result<T, ClientError> {
        let mut tries = 0;
        loop {
            match call(self) {
                Err(ClientError::Io(error)) if tries < TRIES => {
                    if tries == 0 {
                        tracing::info!(%error, "the conversations' service does not answer: started");
                        start_service();
                    }
                    tries += 1;
                    std::thread::sleep(RETRY);
                }
                other => return other,
            }
        }
    }

    fn connect(&self) -> io::Result<UnixStream> {
        let stream = UnixStream::connect(&self.path)?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        Ok(stream)
    }

    /// Sends `request`, returns the answer once it says `ok`.
    pub fn call(&self, request: &Value) -> Result<Value, ClientError> {
        let mut stream = self.connect()?;
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.write_all(format!("{request}\n").as_bytes())?;
        let mut line = String::new();
        BufReader::new(stream.take(MAX_ANSWER)).read_line(&mut line)?;
        let answer: Value = serde_json::from_str(&line).map_err(io::Error::other)?;
        if answer["ok"] == true {
            Ok(answer)
        } else {
            let word = answer["error"].as_str().unwrap_or("unknown");
            Err(ClientError::Refused(word.to_owned()))
        }
    }

    pub fn create(&self, source: Source, project: Option<&str>) -> Result<Summary, ClientError> {
        let answer = self.call(&json!({ "op": "create", "source": source, "project": project }))?;
        serde_json::from_value(answer["conversation"].clone())
            .map_err(|e| ClientError::Io(io::Error::other(e)))
    }

    pub fn ask(&self, id: &Id, text: &str) -> Result<(), ClientError> {
        self.ask_with(id, text, &[])
    }

    /// The same, with the files the user attached (lot A-28f): absolute paths.
    pub fn ask_with(&self, id: &Id, text: &str, attached: &[String]) -> Result<(), ClientError> {
        let request = json!({ "op": "ask", "id": id.as_str(), "text": text,
                              "attachments": attached });
        self.call(&request).map(drop)
    }

    pub fn stop(&self, id: &Id) -> Result<(), ClientError> {
        self.call(&json!({ "op": "stop", "id": id.as_str() }))
            .map(drop)
    }

    pub fn list(&self) -> Result<Vec<Summary>, ClientError> {
        let answer = self.call(&json!({ "op": "list" }))?;
        serde_json::from_value(answer["conversations"].clone())
            .map_err(|e| ClientError::Io(io::Error::other(e)))
    }

    /// The conversations found, each with its excerpt.
    pub fn search(&self, query: &str) -> Result<Vec<(Summary, Option<String>)>, ClientError> {
        let answer = self.call(&json!({ "op": "search", "query": query }))?;
        let hits = answer["hits"].as_array().cloned().unwrap_or_default();
        Ok(hits
            .into_iter()
            .filter_map(|hit| {
                let summary = serde_json::from_value(hit["conversation"].clone()).ok()?;
                Some((summary, hit["excerpt"].as_str().map(str::to_owned)))
            })
            .collect())
    }

    pub fn rename(&self, id: &Id, title: &str) -> Result<(), ClientError> {
        self.call(&json!({ "op": "rename", "id": id.as_str(), "title": title }))
            .map(drop)
    }

    pub fn delete(&self, id: &Id) -> Result<(), ClientError> {
        self.call(&json!({ "op": "delete", "id": id.as_str() }))
            .map(drop)
    }

    pub fn delete_all(&self) -> Result<(), ClientError> {
        self.call(&json!({ "op": "delete-all" })).map(drop)
    }

    /// The projects, by name (lot A-28g).
    pub fn projects(&self) -> Result<Vec<Project>, ClientError> {
        let answer = self.call(&json!({ "op": "project-list" }))?;
        serde_json::from_value(answer["projects"].clone())
            .map_err(|e| ClientError::Io(io::Error::other(e)))
    }

    /// Makes project `fields`, or changes project `id` to them.
    pub fn save_project(&self, id: Option<&Id>, fields: &Fields) -> Result<Project, ClientError> {
        let mut request = json!({ "op": "project-create", "name": fields.name,
                                  "folder": fields.folder, "instructions": fields.instructions });
        if let Some(id) = id {
            request["op"] = json!("project-update");
            request["id"] = json!(id.as_str());
        }
        let answer = self.call(&request)?;
        serde_json::from_value(answer["project"].clone())
            .map_err(|e| ClientError::Io(io::Error::other(e)))
    }

    /// Removes project `id`, its conversations with it when `conversations`, else they leave it.
    pub fn delete_project(&self, id: &Id, conversations: bool) -> Result<(), ClientError> {
        let request = json!({ "op": "project-delete", "id": id.as_str(),
                              "conversations": conversations });
        self.call(&request).map(drop)
    }

    /// Moves conversation `id` into `project`, or out of any.
    pub fn move_to(&self, id: &Id, project: Option<&Id>) -> Result<(), ClientError> {
        let project = project.map(Id::as_str);
        self.call(&json!({ "op": "move", "id": id.as_str(), "project": project }))
            .map(drop)
    }

    /// The events of conversation `id`: the stored ones, `{"event": "live"}`, then the live
    /// ones as they come, until the caller drops the iterator or the service goes.
    pub fn follow(&self, id: &Id) -> Result<impl Iterator<Item = Value> + use<>, ClientError> {
        self.follow_with(id).map(|(_, events)| events)
    }

    /// The same, and a handle that ends the following from another thread: an interface
    /// that leaves a conversation does not wait for its next event.
    pub fn follow_with(
        &self,
        id: &Id,
    ) -> Result<(Following, impl Iterator<Item = Value> + use<>), ClientError> {
        let mut stream = self.connect()?;
        stream
            .write_all(format!("{}\n", json!({ "op": "follow", "id": id.as_str() })).as_bytes())?;
        let stopped = Arc::new(AtomicBool::new(false));
        let handle = Following(stream.try_clone()?, Arc::clone(&stopped));
        let mut reader = BufReader::new(stream);
        let events = std::iter::from_fn(move || {
            // Stopped: no next event, even one the socket or the buffer still holds.
            if stopped.load(Ordering::Acquire) {
                return None;
            }
            let mut line = Vec::new();
            match (&mut reader)
                .take(MAX_EVENT as u64)
                .read_until(b'\n', &mut line)
            {
                Ok(0) | Err(_) => None,
                Ok(_) if !line.ends_with(b"\n") => None,
                Ok(_) => serde_json::from_slice::<Value>(&line).ok(),
            }
        })
        .take_while(|event| event["ok"] != false);
        Ok((handle, events))
    }
}

/// Starts `sherlock-conversations --serve`, beside the session's programs or in the `PATH`;
/// reaped on a thread of its own: it runs for the whole session.
fn start_service() {
    let program = std::env::var_os("SHERLOCKOS_BIN")
        .map(|dir| PathBuf::from(dir).join("sherlock-conversations"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("sherlock-conversations"));
    let spawned = std::process::Command::new(program)
        .arg("--serve")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    match spawned {
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(error) => tracing::warn!(%error, "the service cannot start"),
    }
}

/// Ends a following: its iterator ends at once. The socket's shutdown wakes a read that waits,
/// and the flag keeps the events already received from coming after it (they are still in the
/// socket after a shutdown, and were given at times in tests).
#[derive(Debug)]
pub struct Following(UnixStream, Arc<AtomicBool>);

impl Following {
    pub fn stop(&self) {
        self.1.store(true, Ordering::Release);
        let _ = self.0.shutdown(std::net::Shutdown::Both);
    }
}
