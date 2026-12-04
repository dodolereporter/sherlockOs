//! The application's state: the conversations of the list, the one open and its thread, the
//! field. Every call to the service runs off the interface thread; the conversation open is
//! followed by a subscription, its stored events then the live ones.

use iced::{Event, Subscription, Task, event, keyboard, window};
use serde_json::Value;
use sherlock_conversations::client::{Client, ClientError};
use sherlock_conversations::{Id, Source, Summary};
use sherlock_ui::animated::clock;
use sherlock_ui::i18n::Tr;
use sherlock_ui::sherlock::steps;
use sherlock_ui::sherlock_app::text as t;

use crate::conversations::{self, Followed};
use crate::instance::{self, Asked};
use crate::project::{Edit, Settings};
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
    /// The search of the list (lot A-28d3), and what the service found for that query.
    Search(String),
    Found(Result<Vec<(Summary, Option<String>)>, String>, String),
    /// Renaming the conversation open: started, its field, kept, and the service's answer.
    Rename,
    RenameInput(String),
    RenameDone,
    Renamed(Result<(), String>),
    /// Deleting it: asked, confirmed, and the service's answer.
    Delete,
    ConfirmDelete,
    Deleted(Result<(), String>),
    /// A file taken off the next request (lot A-28f).
    Remove(usize),
    /// A link of Sherlock's words clicked, and a code block's « Copier » (lot A-28d2).
    Link(String),
    Copy(String),
    Window(WindowAction),
    WindowClosed(window::Id),
    Instance(Asked),
    /// The projects (lot A-28g).
    Project(Edit),
    /// The journal shown or hidden, read, and its filter: all of it or the conversation's
    /// (lot A-28e).
    Journal,
    JournalRead(Vec<crate::journal::Entry>),
    JournalAll(bool),
    /// A frame, while a part of the conversation comes in (lot A-31).
    Frame(std::time::Instant),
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
    /// The search of the list, and what it found (`None` while it is empty).
    pub query: String,
    pub hits: Option<Vec<(Summary, Option<String>)>>,
    /// The new name being typed, while the conversation open is renamed.
    pub renaming: Option<String>,
    /// « Supprimer » pressed once: the next press deletes.
    pub confirm_delete: bool,
    /// The files attached to the next request (lot A-28f): they stay with the conversation.
    pub attached: Vec<String>,
    /// The projects (lot A-28g), the one chosen in the list, and the settings being written.
    pub projects: Vec<sherlock_conversations::projects::Project>,
    pub project: Option<String>,
    pub settings: Option<Settings>,
    /// Sherlock's data folder, where the projects' memories are.
    pub root: Option<std::path::PathBuf>,
    /// The journal, while it is shown, and whether all of it is; where it is read.
    pub journal: Option<Vec<crate::journal::Entry>>,
    pub journal_all: bool,
    pub journal_path: Option<std::path::PathBuf>,
    /// The window opened on Wayland.
    main: Option<window::Id>,
    /// The time of the last frame or event (`sherlock_ui::animated::clock`), and when the
    /// conversation open was opened: it fades in (lot A-31).
    pub now: std::time::Duration,
    pub opened: Option<std::time::Duration>,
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
            query: String::new(),
            hits: None,
            renaming: None,
            confirm_delete: false,
            attached: Vec::new(),
            projects: Vec::new(),
            project: None,
            settings: None,
            root: sherlock_conversations::default_root(),
            journal: None,
            journal_all: false,
            journal_path: crate::journal::path(),
            main: None,
            now: std::time::Duration::ZERO,
            opened: None,
        };
        let opened = match asked {
            Some(Asked::Open(id)) => app.update(Message::Open(id)),
            Some(Asked::Attach(path)) => app.update(Message::Instance(Asked::Attach(path))),
            _ => Task::none(),
        };
        let listed = app_list(&app);
        let projects = app.list_projects();
        (app, Task::batch([listed, projects, opened]))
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
    pub(crate) fn call<T: Send + 'static>(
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
                self.settings = None;
                if self.open.as_ref() != Some(&id) {
                    self.renaming = None;
                    self.confirm_delete = false;
                    self.attached.clear();
                    self.open = Some(id);
                    self.generation += 1;
                    self.thread = Thread::default();
                    self.notice = None;
                    self.now = clock();
                    self.opened = Some(self.now);
                }
            }
            Message::New => {
                self.settings = None;
                self.attached.clear();
                self.renaming = None;
                self.confirm_delete = false;
                self.open = None;
                self.thread = Thread::default();
                self.notice = None;
            }
            Message::Event(event) => {
                // Only what comes live comes in; the stored events show at once.
                self.now = clock();
                let now = self.thread.live.then_some(self.now);
                self.thread.apply(&event, now);
                // Opened again: the files of its last request come back above the field.
                if event["event"] == "live" && self.attached.is_empty() {
                    self.attached = self.thread.attached.clone();
                }
                if !self.thread.live {
                    return Task::none();
                }
                // A decision of the broker shows in the journal open.
                let decided = matches!(event["event"].as_str(), Some("state" | "answer"));
                let journal = match decided && self.journal.is_some() {
                    true => self.read_journal(),
                    false => Task::none(),
                };
                let ends = matches!(
                    event["event"].as_str(),
                    Some("request" | "answer" | "failed" | "stopped")
                );
                let list = match ends {
                    true => app_list(self),
                    false => Task::none(),
                };
                return Task::batch([journal, list]);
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
            Message::Search(query) => {
                self.query = query.clone();
                if query.trim().is_empty() {
                    self.hits = None;
                    return Task::none();
                }
                let asked = query.clone();
                return self.call(
                    move |c| c.search(&asked),
                    move |found| Message::Found(found, query.clone()),
                );
            }
            // Only the answer to the query still typed counts.
            Message::Found(found, query) if query == self.query => match found {
                Ok(hits) => self.hits = Some(hits),
                Err(why) => self.notice = Some(notice(&why)),
            },
            Message::Found(..) => {}
            Message::Rename => {
                let title = self.open_summary().map(|s| s.title.clone());
                self.renaming = Some(title.unwrap_or_default());
                self.confirm_delete = false;
                return iced::widget::operation::focus(crate::view::RENAME);
            }
            Message::RenameInput(title) => {
                if self.renaming.is_some() {
                    self.renaming = Some(title);
                }
            }
            Message::RenameDone => {
                let (Some(title), Some(id)) = (self.renaming.take(), self.open.clone()) else {
                    return Task::none();
                };
                if title.trim().is_empty() {
                    return Task::none();
                }
                return self.call(move |c| c.rename(&id, &title), Message::Renamed);
            }
            Message::Delete => self.confirm_delete = true,
            Message::ConfirmDelete => {
                let Some(id) = self.open.clone() else {
                    return Task::none();
                };
                self.confirm_delete = false;
                return self.call(move |c| c.delete(&id), Message::Deleted);
            }
            Message::Deleted(Ok(())) => {
                let _ = self.update(Message::New);
                return self.refresh();
            }
            Message::Renamed(Ok(())) => return self.refresh(),
            Message::Renamed(Err(why)) | Message::Deleted(Err(why)) => {
                self.notice = Some(notice(&why));
            }
            Message::Link(url) => crate::outside::open_link(&url),
            Message::Copy(text) => crate::outside::copy(&text),
            Message::Instance(Asked::Open(id)) => return self.update(Message::Open(id)),
            Message::Instance(Asked::New) => return self.update(Message::New),
            Message::Instance(Asked::Show) => {}
            Message::Instance(Asked::Attach(path)) => {
                let path = path.display().to_string();
                if !self.attached.contains(&path)
                    && self.attached.len() < sherlock_conversations::service::MAX_ATTACHMENTS
                {
                    self.attached.push(path);
                }
            }
            Message::Project(edit) => return self.edit(edit),
            Message::Journal => {
                if self.journal.take().is_none() {
                    self.journal = Some(Vec::new());
                    return self.read_journal();
                }
            }
            Message::JournalRead(entries) => {
                if self.journal.is_some() {
                    self.journal = Some(entries);
                }
            }
            Message::JournalAll(all) => self.journal_all = all,
            Message::Frame(at) => self.now = sherlock_ui::animated::at(at),
            Message::Remove(index) => {
                if index < self.attached.len() {
                    self.attached.remove(index);
                }
            }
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
            // In the project chosen in the list, if one is.
            None => self.call(
                {
                    let project = self.project.clone();
                    move |c| c.create(Source::App, project.as_deref())
                },
                move |made| Message::Created(made, text.clone()),
            ),
        }
    }

    fn ask(&mut self, id: Id, text: String) -> Task<Message> {
        self.sending = true;
        let asked = text.clone();
        let attached = self.attached.clone();
        self.call(
            move |c| c.ask_with(&id, &asked, &attached),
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
        // Frames only while something comes in.
        let now = clock();
        let opening = self.opened.is_some_and(|at| now < at + steps::APPEAR);
        let frames = match opening || self.thread.moving(now) {
            true => window::frames().map(Message::Frame),
            false => Subscription::none(),
        };
        Subscription::batch([
            followed,
            frames,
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

impl App {
    /// Reads the journal's end off the interface thread.
    fn read_journal(&self) -> Task<Message> {
        let Some(path) = self.journal_path.clone() else {
            return Task::none();
        };
        Task::perform(
            async move { crate::journal::read(&path) },
            Message::JournalRead,
        )
    }

    /// The entries of the journal shown: all of them, or those of the conversation open (its
    /// session in the journal).
    pub fn journal_shown(&self) -> Vec<&crate::journal::Entry> {
        let Some(entries) = &self.journal else {
            return Vec::new();
        };
        let open = self.open.as_ref().map(Id::as_str);
        entries
            .iter()
            .filter(|e| self.journal_all || (open.is_some() && e.session.as_deref() == open))
            .collect()
    }

    /// The conversations the list shows: those found, or all of them; only the project's
    /// when one is chosen. Each with the line found, if any.
    pub fn shown(&self) -> Vec<(&Summary, Option<&str>)> {
        let all: Vec<(&Summary, Option<&str>)> = match &self.hits {
            Some(hits) => hits.iter().map(|(s, e)| (s, e.as_deref())).collect(),
            None => self.list.iter().map(|s| (s, None)).collect(),
        };
        match &self.project {
            Some(project) => all
                .into_iter()
                .filter(|(s, _)| s.project.as_ref() == Some(project))
                .collect(),
            None => all,
        }
    }

    /// Reads the list again, and the search with it.
    pub(crate) fn refresh(&mut self) -> Task<Message> {
        let search = match self.query.trim().is_empty() {
            true => Task::none(),
            false => self.update(Message::Search(self.query.clone())),
        };
        Task::batch([app_list(self), search])
    }
}
