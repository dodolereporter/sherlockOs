//! The application's state: the conversations of the list, the one open and its thread, the
//! field. Every call to the service runs off the interface thread; the conversation open is
//! followed by a subscription, its stored events then the live ones.

use iced::{Event, Subscription, Task, event, keyboard, window};
use serde_json::Value;
use sherlock_conversations::client::{Client, ClientError};
use sherlock_conversations::{Id, Source, Summary};
use sherlock_ui::i18n::Tr;
use sherlock_ui::sherlock_app::text as t;

use crate::conversations::{self, Followed};
use crate::instance::{self, Asked};
use crate::thread::Thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Drag,
    Minimize,
    Maximize,
    Close,
}

#[iced_exwlshell::to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    /// The list read again, or the service's word for why not.
    Listed(Result<Vec<Summary>, String>),
    Open(Id),
    New,
    /// An event of the conversation open.
    Event(Value),
    Compose(String),
    Send,
    /// A conversation made for the first request, the request with it.
    Created(Result<Summary, String>, String),
    Asked(Result<(), String>, String),
    Stop,
    Stopped(Result<(), String>),
    /// A link of Sherlock's words clicked, and a code block's « Copier » (lot A-28d2).
    Link(String),
    Copy(String),
    Window(WindowAction),
    WindowClosed(window::Id),
    Instance(Asked),
}

/// The application.
pub struct App {
    client: Option<Client>,
    pub list: Vec<Summary>,
    pub open: Option<Id>,
    pub thread: Thread,
    generation: u64,
    pub composer: String,
    /// A request handed to the service, not accepted yet.
    pub sending: bool,
    /// What went wrong last, under the field.
    pub notice: Option<Tr>,
    /// The window opened on Wayland.
    main: Option<window::Id>,
}

/// The service's word for a failure.
fn word(error: ClientError) -> String {
    match error {
        ClientError::Refused(word) => word,
        ClientError::Io(_) => "io".into(),
    }
}

/// What the window says for the service's word.
pub fn notice(word: &str) -> Tr {
    match word {
        "busy" => t::BUSY,
        "full" => t::FULL,
        "newer" => t::NEWER,
        _ => t::NO_SERVICE,
    }
}

impl App {
    /// The application on the service at `client`, the conversation `asked` open.
    pub fn new(client: Option<Client>, asked: Option<Asked>) -> (Self, Task<Message>) {
        let mut app = Self {
            client,
            list: Vec::new(),
            open: None,
            thread: Thread::default(),
            generation: 0,
            composer: String::new(),
            sending: false,
            notice: None,
            main: None,
        };
        let opened = match asked {
            Some(Asked::Open(id)) => app.update(Message::Open(id)),
            _ => Task::none(),
        };
        let listed = app_list(&app);
        (app, Task::batch([listed, opened]))
    }

    /// Opens the window on Wayland (`shell::run`).
    pub fn open_window(
        &mut self,
        settings: iced_exwlshell::actions::IcedXdgWindowSettings,
    ) -> Task<Message> {
        let (id, open) = Message::base_window_open(settings);
        self.main = Some(id);
        open
    }

    pub fn title(&self) -> String {
        let name = t::APP_NAME.get();
        match self.open_summary() {
            Some(summary) if !summary.title.is_empty() => format!("{} — {name}", summary.title),
            _ => name.to_owned(),
        }
    }

    /// The conversation open, as the list has it.
    pub fn open_summary(&self) -> Option<&Summary> {
        let open = self.open.as_ref()?;
        self.list.iter().find(|s| s.id == open.as_str())
    }

    /// Calls the service off the interface thread; `done` makes the message of its result.
    fn call<T: Send + 'static>(
        &self,
        call: impl Fn(&Client) -> Result<T, ClientError> + Send + 'static,
        done: impl Fn(Result<T, String>) -> Message + Send + 'static,
    ) -> Task<Message> {
        let Some(client) = self.client.clone() else {
            return Task::done(done(Err("io".into())));
        };
        Task::perform(
            async move { conversations::with_service(&client, call).map_err(word) },
            done,
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Listed(Ok(list)) => self.list = list,
            Message::Listed(Err(why)) => self.notice = Some(notice(&why)),
            Message::Open(id) => {
                if self.open.as_ref() != Some(&id) {
                    self.open = Some(id);
                    self.generation += 1;
                    self.thread = Thread::default();
                    self.notice = None;
                }
            }
            Message::New => {
                self.open = None;
                self.thread = Thread::default();
                self.notice = None;
            }
            Message::Event(event) => {
                self.thread.apply(&event);
                let ends = matches!(
                    event["event"].as_str(),
                    Some("request" | "answer" | "failed" | "stopped")
                );
                if ends && self.thread.live {
                    return app_list(self);
                }
            }
            Message::Compose(text) => self.composer = text,
            Message::Send => return self.send(),
            Message::Created(Ok(summary), text) => {
                let Some(id) = Id::parse(&summary.id) else {
                    return Task::none();
                };
                self.list.insert(0, summary);
                let _ = self.update(Message::Open(id.clone()));
                return self.ask(id, text);
            }
            Message::Created(Err(why), _) | Message::Asked(Err(why), _) => {
                self.sending = false;
                self.notice = Some(notice(&why));
            }
            Message::Asked(Ok(()), _) => {
                self.sending = false;
                self.notice = None;
                self.composer.clear();
            }
            Message::Stop => {
                if let Some(id) = self.open.clone() {
                    return self.call(move |c| c.stop(&id), Message::Stopped);
                }
            }
            Message::Stopped(_) => {}
            Message::Link(url) => crate::outside::open_link(&url),
            Message::Copy(text) => crate::outside::copy(&text),
            Message::Instance(Asked::Open(id)) => return self.update(Message::Open(id)),
            Message::Instance(Asked::New) => return self.update(Message::New),
            Message::Instance(Asked::Show) => {}
            Message::WindowClosed(id) if self.main == Some(id) => return iced::exit(),
            Message::WindowClosed(_) => {}
            Message::Window(action) => {
                let Some(id) = self.main else {
                    return Task::none();
                };
                return match action {
                    WindowAction::Drag => window::drag(id),
                    WindowAction::Minimize => window::minimize(id, true),
                    WindowAction::Maximize => window::toggle_maximize(id),
                    WindowAction::Close => iced::exit(),
                };
            }
            _ => {}
        }
        Task::none()
    }

    /// Sends the field: in the conversation open, or in a new one made for it.
    fn send(&mut self) -> Task<Message> {
        let text = self.composer.trim().to_owned();
        if text.is_empty() || self.sending || self.thread.running {
            return Task::none();
        }
        self.sending = true;
        match self.open.clone() {
            Some(id) => self.ask(id, text),
            None => self.call(
                |c| c.create(Source::App, None),
                move |made| Message::Created(made, text.clone()),
            ),
        }
    }

    fn ask(&mut self, id: Id, text: String) -> Task<Message> {
        self.sending = true;
        let asked = text.clone();
        self.call(
            move |c| c.ask(&id, &asked),
            move |done| Message::Asked(done, text.clone()),
        )
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let followed = match (&self.client, &self.open) {
            (Some(client), Some(id)) => Subscription::run_with(
                Followed {
                    client: client.clone(),
                    id: id.clone(),
                    generation: self.generation,
                },
                conversations::follow,
            )
            .map(Message::Event),
            _ => Subscription::none(),
        };
        let keys = event::listen_with(|event, _, _| match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if modifiers.command() && key.as_ref() == keyboard::Key::Character("n") =>
            {
                Some(Message::New)
            }
            Event::Window(window::Event::CloseRequested) => {
                Some(Message::Window(WindowAction::Close))
            }
            _ => None,
        });
        Subscription::batch([
            followed,
            keys,
            Subscription::run(instance::asked).map(Message::Instance),
            window::close_events().map(Message::WindowClosed),
        ])
    }
}

/// Reads the list again.
fn app_list(app: &App) -> Task<Message> {
    app.call(|c| c.list(), Message::Listed)
}
