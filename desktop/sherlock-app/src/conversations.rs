//! The window's way to the conversations' service (`docs/sherlock-conversations.md`): its
//! client, the service started when nobody answers, and a conversation followed on a thread of
//! its own as a stream of events, which ends as soon as the window leaves it.

use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use iced::futures::Stream;
use iced::futures::channel::mpsc;
use serde_json::Value;
use sherlock_conversations::Id;
use sherlock_conversations::client::{Client, ClientError};
use sherlock_ui::sherlock_app as look;

/// Where the service listens: in the session's runtime folder.
pub fn client() -> Option<Client> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())?;
    Some(Client::new(&sherlock_conversations::service::socket(
        &runtime,
    )))
}

/// The service's program: beside the session's programs, or in the `PATH`.
fn program() -> PathBuf {
    std::env::var_os("SHERLOCKOS_BIN")
        .map(|dir| PathBuf::from(dir).join("sherlock-conversations"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("sherlock-conversations"))
}

/// Runs `call` on the service; when nobody listens, starts the service (the session should
/// have, ADR 0058) and tries again a few times. Blocking: off the interface thread.
pub fn with_service<T>(
    client: &Client,
    call: impl Fn(&Client) -> Result<T, ClientError>,
) -> Result<T, ClientError> {
    let mut started = false;
    let mut tries = 0;
    loop {
        match call(client) {
            Err(ClientError::Io(error)) if tries < look::SERVICE_TRIES => {
                if !started {
                    tracing::info!(%error, "the conversations' service does not answer: started");
                    started = true;
                    let spawned = Command::new(program())
                        .arg("--serve")
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn();
                    match spawned {
                        // Reaped on a thread of its own: it runs for the whole session.
                        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
                        Err(error) => tracing::warn!(%error, "the service cannot start"),
                    }
                }
                tries += 1;
                std::thread::sleep(look::SERVICE_RETRY);
            }
            other => return other,
        }
    }
}

/// A conversation to follow: what the subscription is keyed on.
#[derive(Debug, Clone)]
pub struct Followed {
    pub client: Client,
    pub id: Id,
    /// Changes each time the window opens a conversation, so that opening it again follows it
    /// again from its start.
    pub generation: u64,
}

impl Hash for Followed {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
        self.generation.hash(state);
    }
}

/// The events of the conversation, its stored ones then the live ones; the thread that reads
/// them ends with the stream.
pub fn follow(followed: &Followed) -> impl Stream<Item = Value> + use<> {
    let (sender, receiver) = mpsc::unbounded();
    let Followed { client, id, .. } = followed.clone();
    let spawned = std::thread::Builder::new()
        .name("follow".into())
        .spawn(move || {
            let Ok((handle, events)) = with_service(&client, |c| c.follow_with(&id)) else {
                return;
            };
            // Ends the reading as soon as the window leaves the conversation.
            let watch = sender.clone();
            let stopper = std::thread::spawn(move || {
                while !watch.is_closed() {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
                handle.stop();
            });
            for event in events {
                if sender.unbounded_send(event).is_err() {
                    break;
                }
            }
            sender.close_channel();
            let _ = stopper.join();
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "the conversation cannot be followed");
    }
    receiver
}
