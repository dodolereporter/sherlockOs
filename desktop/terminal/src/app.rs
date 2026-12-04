//! The window's state: the tabs, each a grid of panes, the panes' terminals, the search, the
//! right-click menu and Sherlock's panel; and how every message changes them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Direction as Way, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};
use iced::futures::channel::mpsc::UnboundedSender;
use iced::widget::pane_grid::{self, Axis};
use iced::{Subscription, Task, window};
use serde_json::Value;
use sherlock_conversations::client::Client;
use sherlock_conversations::{Id, Source};
use sherlock_ui::color::{Theme, ThemeFade};
use sherlock_ui::terminal::{self as look, text as t};

use crate::grid::{GridEvent, Highlights};
use crate::input::{Action, Direction};
use crate::pane::{GridSize, Launch, Note, Pane, PaneId};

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
    /// The channel the panes tell the window through, once its subscription runs.
    Ready(UnboundedSender<(PaneId, Note)>),
    Note(PaneId, Note),
    Grid(PaneId, GridEvent),
    Action(Action),
    /// A tab clicked, or its close button.
    SelectTab(usize),
    CloseTab(usize),
    /// The split between two panes dragged.
    Resized(pane_grid::ResizeEvent),
    /// What the clipboard held, to paste into the pane with the keyboard.
    Pasted(Option<String>),
    /// The right-click menu's entries, and its closing.
    Menu(MenuAction),
    CloseMenu,
    /// The search: its field, the previous or next match, its closing.
    SearchInput(String),
    SearchNext(bool),
    CloseSearch,
    /// Sherlock's answer: the conversation made and asked, its events, the panel closed.
    Asked(Result<Id, String>),
    Event(Value),
    ClosePanel,
    OpenInSherlock,
    OpenLink(String),
    CopyText(String),
    Theme(Theme),
    Frame(Instant),
    /// The window's new size, where the menu must fit.
    WindowSize(iced::Size),
    Window(WindowAction),
    WindowClosed(window::Id),
    /// A message of the shown conversation that asks for nothing here.
    Nothing,
}

/// An entry of the right-click menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    Copy,
    Paste,
    SelectAll,
    OpenLink(String),
    CopyLink(String),
    SplitRight,
    SplitDown,
    Search,
    Explain,
    ClosePane,
}

/// The right-click menu: where it opens in the window, the link under the pointer.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    pub at: iced::Point,
    pub link: Option<String>,
}

/// A tab: its panes, and the one with the keyboard.
pub struct Tab {
    pub panes: pane_grid::State<PaneId>,
    pub focus: pane_grid::Pane,
}

/// The search of the pane with the keyboard.
pub struct Search {
    pub query: String,
    regex: Option<RefCell<RegexSearch>>,
    /// The match chosen, in the grid.
    pub current: Option<Match>,
    /// Matches found in the whole scrollback, for the count.
    pub count: usize,
}

/// Sherlock's panel: the conversation asked about the last error, followed.
pub struct Panel {
    pub id: Option<Id>,
    pub thread: sherlock_app::thread::Thread,
    pub generation: u64,
}

/// The window.
pub struct App {
    notes: Option<UnboundedSender<(PaneId, Note)>>,
    pub panes: HashMap<PaneId, Pane>,
    pub tabs: Vec<Tab>,
    pub active: usize,
    next: PaneId,
    pub font_size: f32,
    /// What the first pane runs (`-e`), and where.
    launch: Launch,
    pub menu: Option<Menu>,
    pub search: Option<Search>,
    pub panel: Option<Panel>,
    client: Option<Client>,
    pub notice: Option<String>,
    theme: ThemeFade,
    main: Option<window::Id>,
    /// The window's size, in logical pixels.
    pub size: iced::Size,
}

/// The id of the search's field, for the focus.
pub const SEARCH_FIELD: &str = "search";

/// The size a pane starts with, before its first layout.
const FIRST_SIZE: GridSize = GridSize {
    columns: 80,
    lines: 24,
};

impl App {
    /// The window; its first pane comes with the channel of the panes (`Message::Ready`).
    pub fn new(launch: Launch, client: Option<Client>) -> Self {
        Self {
            notes: None,
            panes: HashMap::new(),
            tabs: Vec::new(),
            active: 0,
            next: 1,
            font_size: look::FONT_SIZE,
            launch,
            menu: None,
            search: None,
            panel: None,
            client,
            notice: None,
            theme: ThemeFade::default(),
            main: None,
            size: iced::Size::new(look::WINDOW.0, look::WINDOW.1),
        }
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
        match self.focused().and_then(Pane::label) {
            Some(label) => format!("{label} — {name}"),
            None => name.to_owned(),
        }
    }

    /// The pane with the keyboard.
    pub fn focused(&self) -> Option<&Pane> {
        let tab = self.tabs.get(self.active)?;
        self.panes.get(tab.panes.get(tab.focus)?)
    }

    fn focused_id(&self) -> Option<PaneId> {
        self.focused().map(|p| p.id)
    }

    /// Adds `pane` in a new tab, made active: what the tests draw.
    pub fn add_tab(&mut self, pane: Pane) {
        let (panes, focus) = pane_grid::State::new(pane.id);
        self.next = self.next.max(pane.id + 1);
        self.panes.insert(pane.id, pane);
        self.tabs.push(Tab { panes, focus });
        self.active = self.tabs.len() - 1;
    }

    /// Adds `pane` beside the pane with the keyboard, which it takes.
    pub fn add_split(&mut self, pane: Pane, axis: Axis) {
        let id = pane.id;
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return self.add_tab(pane);
        };
        self.next = self.next.max(id + 1);
        if let Some((new, _)) = tab.panes.split(axis, tab.focus, id) {
            tab.focus = new;
            self.panes.insert(id, pane);
        }
    }

    /// A new terminal, beside the folder of the pane with the keyboard; `launch` for the first.
    fn spawn(&mut self, first: bool) -> Option<Pane> {
        let notes = self.notes.clone()?;
        let launch = if first {
            self.launch.clone()
        } else {
            Launch {
                command: Vec::new(),
                directory: self.focused().and_then(Pane::directory),
            }
        };
        let size = self.focused().map_or(FIRST_SIZE, Pane::size);
        let cell = crate::grid::cell_size(self.font_size);
        let id = self.next;
        self.next += 1;
        match Pane::spawn(id, &launch, size, cell, notes) {
            Ok(pane) => Some(pane),
            Err(error) => {
                tracing::error!(%error, "the shell cannot start");
                self.notice = Some(t::NO_SHELL.get().to_owned());
                None
            }
        }
    }

    fn new_tab(&mut self) {
        let first = self.tabs.is_empty() && self.panes.is_empty();
        if let Some(pane) = self.spawn(first) {
            self.add_tab(pane);
        }
    }

    fn split(&mut self, axis: Axis) {
        if let Some(pane) = self.spawn(false) {
            self.add_split(pane, axis);
        }
    }

    /// Closes pane `id`; its tab with its last pane; the window with the last tab.
    fn close_pane(&mut self, id: PaneId) -> Task<Message> {
        self.panes.remove(&id);
        let found = self
            .tabs
            .iter()
            .position(|tab| tab.panes.iter().any(|(_, p)| *p == id));
        let Some(index) = found else {
            return Task::none();
        };
        let tab = &mut self.tabs[index];
        let grid_pane = tab.panes.iter().find(|(_, p)| **p == id).map(|(g, _)| *g);
        if tab.panes.len() > 1
            && let Some(grid_pane) = grid_pane
            && let Some((_, sibling)) = tab.panes.close(grid_pane)
        {
            if tab.focus == grid_pane {
                tab.focus = sibling;
            }
            return Task::none();
        }
        self.close_tab(index)
    }

    fn close_tab(&mut self, index: usize) -> Task<Message> {
        if index >= self.tabs.len() {
            return Task::none();
        }
        let tab = self.tabs.remove(index);
        for (_, id) in tab.panes.iter() {
            self.panes.remove(id);
        }
        if self.tabs.is_empty() {
            return iced::exit();
        }
        if self.active >= self.tabs.len() || self.active > index {
            self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
        }
        self.after_focus_change();
        Task::none()
    }

    fn focus_pane(&mut self, id: PaneId) {
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            if let Some((grid_pane, _)) = tab.panes.iter().find(|(_, p)| **p == id) {
                tab.focus = *grid_pane;
                self.active = index;
            }
        }
        self.after_focus_change();
    }

    /// The search and the menu belong to the pane that had the keyboard.
    fn after_focus_change(&mut self) {
        if let Some(search) = &mut self.search {
            search.current = None;
        }
        self.menu = None;
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Ready(notes) => {
                self.notes = Some(notes);
                if self.tabs.is_empty() {
                    self.new_tab();
                }
            }
            Message::Note(id, note) => return self.note(id, note),
            Message::Grid(id, event) => return self.grid(id, event),
            Message::Action(action) => return self.action(action),
            Message::SelectTab(index) if index < self.tabs.len() => {
                self.active = index;
                self.after_focus_change();
            }
            Message::SelectTab(_) => {}
            Message::CloseTab(index) => return self.close_tab(index),
            Message::Resized(pane_grid::ResizeEvent { split, ratio }) => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.panes.resize(split, ratio);
                }
            }
            Message::Pasted(Some(text)) => {
                if let Some(pane) = self.focused() {
                    pane.paste(&text);
                }
            }
            Message::Pasted(None) => {}
            Message::Menu(action) => {
                self.menu = None;
                return self.menu_action(action);
            }
            Message::CloseMenu => self.menu = None,
            Message::SearchInput(query) => self.search_for(query),
            Message::SearchNext(forward) => self.search_next(forward),
            Message::CloseSearch => {
                self.search = None;
                if let Some(pane) = self.focused() {
                    pane.term.lock().scroll_display(Scroll::Bottom);
                }
            }
            Message::Asked(Ok(id)) => {
                if let Some(panel) = &mut self.panel {
                    panel.id = Some(id);
                    panel.generation += 1;
                }
            }
            Message::Asked(Err(word)) => {
                self.panel = None;
                self.notice = Some(sherlock_app::app::notice(&word).get().to_owned());
            }
            Message::Event(event) => {
                if let Some(panel) = &mut self.panel {
                    panel.thread.apply(&event, None);
                }
            }
            Message::ClosePanel => self.panel = None,
            Message::OpenInSherlock => {
                if let Some(id) = self.panel.as_ref().and_then(|p| p.id.clone()) {
                    open_in_sherlock(&id);
                }
            }
            Message::OpenLink(url) => sherlock_app::outside::open_link(&url),
            Message::CopyText(text) => return iced::clipboard::write(text),
            Message::Theme(theme) => self.theme.set(theme, Instant::now()),
            Message::WindowSize(size) => self.size = size,
            Message::Frame(now) => {
                self.theme.tick(now);
            }
            Message::WindowClosed(id) if self.main == Some(id) => return iced::exit(),
            Message::WindowClosed(_) | Message::Nothing => {}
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

    fn note(&mut self, id: PaneId, note: Note) -> Task<Message> {
        let Some(pane) = self.panes.get_mut(&id) else {
            return Task::none();
        };
        match note {
            Note::Wakeup => pane.woken(),
            Note::Title(title) => pane.title = Some(title),
            Note::ResetTitle => pane.title = None,
            Note::Copy(text, true) => return iced::clipboard::write_primary(text),
            Note::Copy(text, false) => return iced::clipboard::write(text),
            Note::Bell => {}
            // A shell that ends well takes its pane with it; one that fails stays, its code shown
            // (the end of the reading that follows changes nothing).
            Note::Exited(_) if pane.exited.is_some() => {}
            Note::Exited(code) if code.unwrap_or(0) == 0 => return self.close_pane(id),
            Note::Exited(code) => {
                let line = format!("\r\n\x1b[2m{}\x1b[0m", look::exited(code.unwrap_or(1)));
                pane.feed(line.as_bytes());
                pane.exited = Some(code);
            }
        }
        Task::none()
    }

    fn grid(&mut self, id: PaneId, event: GridEvent) -> Task<Message> {
        match event {
            GridEvent::Focus => self.focus_pane(id),
            GridEvent::Resize(size, cell) => {
                if let Some(pane) = self.panes.get_mut(&id) {
                    pane.resize(size, cell);
                }
            }
            GridEvent::Shortcut(action) => return self.action(action),
            GridEvent::Selected(text) => return iced::clipboard::write_primary(text),
            GridEvent::Menu(at, link) => self.menu = Some(Menu { at, link }),
            GridEvent::Open(url) => sherlock_app::outside::open_link(&url),
        }
        Task::none()
    }

    fn action(&mut self, action: Action) -> Task<Message> {
        self.menu = None;
        match action {
            Action::NewTab => self.new_tab(),
            Action::NewWindow => new_window(),
            Action::ClosePane => {
                if let Some(id) = self.focused_id() {
                    return self.close_pane(id);
                }
            }
            Action::Copy => {
                if let Some(text) = self
                    .focused()
                    .and_then(|p| p.term.lock().selection_to_string())
                {
                    return iced::clipboard::write(text);
                }
            }
            Action::Paste => return iced::clipboard::read().map(Message::Pasted),
            Action::PastePrimary => return iced::clipboard::read_primary().map(Message::Pasted),
            Action::Search => {
                if self.search.is_none() {
                    self.search = Some(Search {
                        query: String::new(),
                        regex: None,
                        current: None,
                        count: 0,
                    });
                }
                return iced::widget::operation::focus(SEARCH_FIELD);
            }
            Action::SplitRight => self.split(Axis::Vertical),
            Action::SplitDown => self.split(Axis::Horizontal),
            Action::NextTab | Action::PreviousTab if !self.tabs.is_empty() => {
                let count = self.tabs.len();
                self.active = if action == Action::NextTab {
                    (self.active + 1) % count
                } else {
                    (self.active + count - 1) % count
                };
                self.after_focus_change();
            }
            Action::NextTab | Action::PreviousTab => {}
            Action::Tab(index) if index < self.tabs.len() => {
                self.active = index;
                self.after_focus_change();
            }
            Action::Tab(_) => {}
            Action::Focus(direction) => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    let way = match direction {
                        Direction::Left => pane_grid::Direction::Left,
                        Direction::Right => pane_grid::Direction::Right,
                        Direction::Up => pane_grid::Direction::Up,
                        Direction::Down => pane_grid::Direction::Down,
                    };
                    if let Some(next) = tab.panes.adjacent(tab.focus, way) {
                        tab.focus = next;
                    }
                }
            }
            Action::ScrollPage(pages) => {
                if let Some(pane) = self.focused() {
                    let page = pane.size().lines.saturating_sub(1).max(1) as i32;
                    pane.scroll(pages * page);
                }
            }
            Action::ScrollTop | Action::ScrollBottom => {
                if let Some(pane) = self.focused() {
                    let to = if action == Action::ScrollTop {
                        Scroll::Top
                    } else {
                        Scroll::Bottom
                    };
                    pane.term.lock().scroll_display(to);
                }
            }
            Action::ClearHistory => {
                if let Some(pane) = self.focused() {
                    pane.clear_history();
                }
            }
            Action::SelectAll => {
                if let Some(pane) = self.focused() {
                    let mut term = pane.term.lock();
                    let start = Point::new(term.topmost_line(), Column(0));
                    let end = Point::new(term.bottommost_line(), term.last_column());
                    let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
                    selection.update(end, Side::Right);
                    term.selection = Some(selection);
                }
            }
            Action::ZoomIn | Action::ZoomOut | Action::ZoomReset => {
                let (low, high) = look::FONT_SIZE_RANGE;
                self.font_size = match action {
                    Action::ZoomIn => (self.font_size + look::FONT_SIZE_STEP).min(high),
                    Action::ZoomOut => (self.font_size - look::FONT_SIZE_STEP).max(low),
                    _ => look::FONT_SIZE,
                };
            }
            Action::Explain => return self.explain(),
        }
        Task::none()
    }

    fn menu_action(&mut self, action: MenuAction) -> Task<Message> {
        match action {
            MenuAction::Copy => self.action(Action::Copy),
            MenuAction::Paste => self.action(Action::Paste),
            MenuAction::SelectAll => self.action(Action::SelectAll),
            MenuAction::OpenLink(url) => {
                sherlock_app::outside::open_link(&url);
                Task::none()
            }
            MenuAction::CopyLink(url) => iced::clipboard::write(url),
            MenuAction::SplitRight => self.action(Action::SplitRight),
            MenuAction::SplitDown => self.action(Action::SplitDown),
            MenuAction::Search => self.action(Action::Search),
            MenuAction::Explain => self.action(Action::Explain),
            MenuAction::ClosePane => self.action(Action::ClosePane),
        }
    }

    /// A new query: a literal text, case ignored when it has no capital; the first match
    /// above the bottom chosen.
    fn search_for(&mut self, query: String) {
        let Some(search) = &mut self.search else {
            return;
        };
        search.query = query;
        search.current = None;
        search.count = 0;
        search.regex = None;
        if search.query.is_empty() {
            return;
        }
        let escaped = regex_escaped(&search.query);
        let pattern = if search.query.chars().any(char::is_uppercase) {
            escaped
        } else {
            format!("(?i){escaped}")
        };
        search.regex = RegexSearch::new(&pattern).ok().map(RefCell::new);
        self.count_matches();
        self.search_next(false);
    }

    fn count_matches(&mut self) {
        let term = self.focused_pane_term();
        let (Some(search), Some(pane)) = (&mut self.search, term) else {
            return;
        };
        let Some(regex) = &search.regex else {
            return;
        };
        let term = pane.lock();
        let start = Point::new(term.topmost_line(), Column(0));
        let end = Point::new(term.bottommost_line(), term.last_column());
        let mut regex = regex.borrow_mut();
        search.count = RegexIter::new(start, end, Way::Right, &*term, &mut regex)
            .take(MAX_COUNT)
            .count();
    }

    fn focused_pane_term(
        &self,
    ) -> Option<
        std::sync::Arc<
            alacritty_terminal::sync::FairMutex<alacritty_terminal::Term<crate::pane::Listener>>,
        >,
    > {
        self.focused().map(|p| std::sync::Arc::clone(&p.term))
    }

    /// The match after (or before) the one chosen; from the bottom the first time. The view
    /// scrolls to show it.
    fn search_next(&mut self, forward: bool) {
        let Some(term) = self.focused_pane_term() else {
            return;
        };
        let Some(search) = &mut self.search else {
            return;
        };
        let Some(regex) = &search.regex else {
            return;
        };
        let mut term = term.lock();
        let mut regex = regex.borrow_mut();
        let (origin, way) = match (&search.current, forward) {
            (Some(current), true) => (*current.end(), Way::Right),
            (Some(current), false) => (*current.start(), Way::Left),
            (None, _) => (
                Point::new(term.bottommost_line(), term.last_column()),
                Way::Left,
            ),
        };
        let origin = match way {
            Way::Right => origin.add(&*term, alacritty_terminal::index::Boundary::Grid, 1),
            Way::Left => origin.sub(&*term, alacritty_terminal::index::Boundary::Grid, 1),
        };
        let side = if way == Way::Right {
            Side::Left
        } else {
            Side::Right
        };
        search.current = term.search_next(&mut regex, origin, way, side, None);
        if let Some(found) = &search.current {
            term.scroll_to_point(*found.start());
        }
    }

    /// The matches on the screen of the pane with the keyboard, for the grid to paint.
    pub fn highlights(&self) -> Option<Highlights> {
        let search = self.search.as_ref()?;
        let regex = search.regex.as_ref()?;
        let pane = self.focused()?;
        let term = pane.term.lock();
        let offset = term.grid().display_offset() as i32;
        let top = Point::new(alacritty_terminal::index::Line(-offset), Column(0));
        let bottom = Point::new(
            alacritty_terminal::index::Line(term.screen_lines() as i32 - 1 - offset),
            term.last_column(),
        );
        let mut regex = regex.borrow_mut();
        let matches = RegexIter::new(top, bottom, Way::Right, &*term, &mut regex)
            .take(MAX_COUNT)
            .collect();
        Some(Highlights {
            matches,
            current: search.current.clone(),
        })
    }

    /// « Expliquer la dernière erreur »: the last command and its output, to Sherlock.
    fn explain(&mut self) -> Task<Message> {
        let last = self
            .focused()
            .and_then(|pane| crate::explain::last(&*pane.term.lock()));
        let Some(last) = last else {
            self.notice = Some(t::EXPLAIN_NOTHING.get().to_owned());
            return Task::none();
        };
        self.notice = None;
        let request = crate::explain::request(&last);
        self.panel = Some(Panel {
            id: None,
            thread: sherlock_app::thread::Thread::default(),
            generation: self.panel.as_ref().map_or(0, |p| p.generation + 1),
        });
        let Some(client) = self.client.clone() else {
            return Task::done(Message::Asked(Err("io".into())));
        };
        Task::perform(
            async move {
                sherlock_app::conversations::with_service(&client, |c| {
                    let made = c.create(Source::App, None)?;
                    let id = Id::parse(&made.id).ok_or_else(|| {
                        sherlock_conversations::client::ClientError::Refused("unknown".into())
                    })?;
                    c.ask(&id, &request)?;
                    Ok(id)
                })
                .map_err(|error| match error {
                    sherlock_conversations::client::ClientError::Refused(word) => word,
                    sherlock_conversations::client::ClientError::Io(_) => "io".into(),
                })
            },
            Message::Asked,
        )
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let notes = Subscription::run(crate::shell::notes);
        let followed = match (&self.client, &self.panel) {
            (
                Some(client),
                Some(Panel {
                    id: Some(id),
                    generation,
                    ..
                }),
            ) => Subscription::run_with(
                sherlock_app::conversations::Followed {
                    client: client.clone(),
                    id: id.clone(),
                    generation: *generation,
                },
                sherlock_app::conversations::follow,
            )
            .map(Message::Event),
            _ => Subscription::none(),
        };
        let appearance = match appearance_config::path() {
            Some(path) => Subscription::run_with(path, |path| crate::shell::appearance(path))
                .map(Message::Theme),
            None => Subscription::none(),
        };
        let frames = if self.theme.running() {
            window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            notes,
            followed,
            appearance,
            frames,
            window::close_events().map(Message::WindowClosed),
            window::resize_events().map(|(_, size)| Message::WindowSize(size)),
        ])
    }
}

/// Matches counted at most: past it, the count says « 999 ».
const MAX_COUNT: usize = 999;

/// `text` as a regular expression that matches it literally.
pub fn regex_escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if "\\.+*?()|[]{}^$#&-~".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Ctrl + Shift + N: another window, its own process.
fn new_window() {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    match std::process::Command::new(program)
        .stdin(std::process::Stdio::null())
        .spawn()
    {
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(error) => tracing::warn!(%error, "no new window"),
    }
}

/// The conversation in Sherlock's application, where it goes on.
fn open_in_sherlock(id: &Id) {
    let started = std::process::Command::new("sherlock-app")
        .args(["--open", id.as_str()])
        .stdin(std::process::Stdio::null())
        .spawn();
    match started {
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(error) => tracing::warn!(%error, "Sherlock's application does not start"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_searched_literally() {
        assert_eq!(regex_escaped("a.b (c)"), "a\\.b \\(c\\)");
        assert_eq!(regex_escaped("é"), "é");
    }
}
