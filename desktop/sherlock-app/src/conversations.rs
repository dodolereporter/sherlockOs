//! The window's way to the conversations' service (`docs/sherlock-conversations.md`): its
//! client, the service started when nobody answers, and a conversation followed on a thread of
//! its own as a stream of events, which ends as soon as the window leaves it.

use std::hash::{Hash, Hasher};

use iced::futures::Stream;
use iced::futures::channel::mpsc;
use serde_json::Value;
use sherlock_conversations::Id;
use sherlock_conversations::client::{Client, ClientError};

/// Where the service listens: in the session's runtime folder.
pub fn client() -> Option<Client> {
    Client::of_session()
}

/// Runs `call` on the service, started when nobody listens (`Client::with_service`).
/// Blocking: off the interface thread.
pub fn with_service<T>(
    client: &Client,
    call: impl Fn(&Client) -> Result<T, ClientError>,
) -> Result<T, ClientError> {
    client.with_service(call)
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
