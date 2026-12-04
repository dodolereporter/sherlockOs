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
    /// What a pane's folder holds, read off the window's thread.
    Context(PaneId, Box<crate::context::Context>),
    /// A block: text selected in its output, its buttons, Sherlock's under it.
    OutputSelected((PaneId, u64), String),
    Block(PaneId, u64, BlockAction),
    /// A recipe of the sidebar or the palette, run in a new block.
    RunRecipe(String),
    /// « Ouvrir un terminal dedans »: a new tab in a container of the project.
    OpenContainer(String),
    /// The palette, the history and the question to Sherlock.
    PaletteInput(String),
    PaletteMove(i32),
    PaletteSubmit,
    PaletteChoose(usize),
    ClosePalette,
    /// The menus in the bar: served, or an entry clicked.
    MenuBar(crate::menubar::Event),
}

/// What a block's buttons do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockAction {
    Copy,
    Rerun,
    Fold,
    Fix,
    Explain,
    /// Runs Sherlock's command: the user's own click.
    RunFix,
    Dismiss,
}

/// What the overlay at the top asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteMode {
    Commands,
    History,
    Ask,
}

/// The overlay: its mode, what is typed, the entry chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub mode: PaletteMode,
    pub query: String,
    pub chosen: usize,
}

/// An entry of the palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Action(Action, &'static str, Option<&'static str>),
    Recipe(String, Option<String>),
    History(String),
}

impl Entry {
    pub fn label(&self) -> String {
        match self {
            Self::Action(_, label, _) => (*label).to_owned(),
            Self::Recipe(command, _) => look::palette_recipe(command),
            Self::History(command) => command.clone(),
        }
    }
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
    /// The block it is about; a fix's conversation is followed without the panel shown, its
    /// command then proposed in the block.
    pub origin: Option<(PaneId, u64)>,
    pub fix: bool,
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
    /// The project's sidebar is wanted (shown when the window is wide enough).
    pub sidebar: bool,
    pub palette: Option<Palette>,
    pub history: crate::history::History,
    /// The last text selected in a block's output, for « Copier ».
    pub selected: Option<String>,
    /// Sherlock under the failed blocks, by pane and block.
    pub help: HashMap<(PaneId, u64), crate::help::Help>,
    /// The menus served in the bar, to tell them the sidebar's state.
    menubar: Option<crate::menubar::MenuBar>,
    /// The time the prompt shows, fixed: for the captures. The machine's otherwise.
    pub clock: Option<String>,
}

/// The id of the palette's field, for the focus.
pub const PALETTE_FIELD: &str = "palette";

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
            sidebar: true,
            palette: None,
            history: crate::history::History::default(),
            selected: None,
            help: HashMap::new(),
            clock: None,
            menubar: None,
        }
    }

    /// Loads the user's shell history, for the suggestions and Ctrl + R.
    pub fn load_history(&mut self) {
        let shell = crate::integration::Shell::of(&crate::integration::user_shell());
        if let Some(kind) = shell.history() {
            self.history = crate::history::History::load(kind);
        }
    }

    pub fn menubar_state(&self) -> crate::menubar::State {
        crate::menubar::State {
            sidebar: self.sidebar,
        }
    }

    fn sync_menubar(&self) {
        if let Some(menubar) = &self.menubar {
            menubar.update(self.menubar_state());
        }
    }

    /// The sidebar shows: wanted, room for it, and a project with recipes or containers.
    pub fn sidebar_shown(&self) -> bool {
        let project = self.focused().is_some_and(|pane| {
            pane.context.recipes.is_some() || !pane.context.services.is_empty()
        });
        self.sidebar && project && self.size.width >= look::SIDEBAR_FROM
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
                directory: self.focused().and_then(Pane::folder),
                inside: None,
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
                self.fix_answered();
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
            Message::Context(id, context) => {
                if let Some(pane) = self.panes.get_mut(&id) {
                    pane.context = *context;
                }
            }
            Message::OutputSelected(_, text) => {
                self.selected = Some(text.clone());
                return iced::clipboard::write_primary(text);
            }
            Message::Block(id, block, action) => return self.block_action(id, block, action),
            Message::RunRecipe(command) => self.run_command(&command),
            Message::OpenContainer(container) => self.open_container(&container),
            Message::PaletteInput(query) => {
                if let Some(palette) = &mut self.palette {
                    palette.query = query;
                    palette.chosen = 0;
                }
            }
            Message::PaletteMove(step) => {
                let count = self.palette_entries().len();
                if let Some(palette) = &mut self.palette
                    && count > 0
                {
                    let chosen = palette.chosen as i32 + step;
                    palette.chosen = chosen.rem_euclid(count as i32) as usize;
                }
            }
            Message::PaletteSubmit => {
                let chosen = self.palette.as_ref().map_or(0, |p| p.chosen);
                return self.palette_choose(chosen);
            }
            Message::PaletteChoose(index) => return self.palette_choose(index),
            Message::ClosePalette => self.palette = None,
            Message::MenuBar(crate::menubar::Event::Ready(menubar)) => {
                menubar.update(self.menubar_state());
                self.menubar = Some(menubar);
            }
            Message::MenuBar(crate::menubar::Event::Click(action)) => {
                let task = self.action(action);
                self.sync_menubar();
                return task;
            }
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
            Note::Block(event) => return self.block_event(id, event),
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
                    .or_else(|| self.selected.clone())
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
            Action::Palette => return self.open_palette(PaletteMode::Commands),
            Action::History => return self.open_palette(PaletteMode::History),
            Action::Ask => return self.open_palette(PaletteMode::Ask),
            Action::ToggleSidebar => {
                self.sidebar = !self.sidebar;
                self.sync_menubar();
            }
            Action::CopyOutput => {
                let last = self.focused().and_then(|p| p.session.blocks.last());
                if let Some(block) = last {
                    return iced::clipboard::write(block.output.text());
                }
            }
            Action::Rerun => {
                let last = self.focused().and_then(|p| {
                    p.session
                        .blocks
                        .iter()
                        .rev()
                        .find(|b| !b.command.is_empty())
                        .map(|b| b.command.clone())
                });
                if let Some(command) = last {
                    self.run_command(&command);
                }
            }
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
        // Among blocks, the last one that ran a command; on a classic grid, read between prompts.
        let block = self.focused().and_then(|pane| {
            let block = pane
                .session
                .blocks
                .iter()
                .rev()
                .find(|b| !b.command.is_empty())?;
            Some((pane.id, block.id))
        });
        if let Some((pane, block)) = block {
            return self.block_action(pane, block, BlockAction::Explain);
        }
        let last = self
            .focused()
            .and_then(|pane| crate::explain::last(&*pane.term.lock()));
        let Some(last) = last else {
            self.notice = Some(t::EXPLAIN_NOTHING.get().to_owned());
            return Task::none();
        };
        let request = crate::explain::request(&last);
        self.ask_sherlock(request, None, false)
    }

    /// Sends `request` to Sherlock as a new conversation, followed in the panel; `origin` is the
    /// block it is about, `fix` when his command is to be proposed in the block.
    fn ask_sherlock(
        &mut self,
        request: String,
        origin: Option<(PaneId, u64)>,
        fix: bool,
    ) -> Task<Message> {
        self.notice = None;
        self.panel = Some(Panel {
            id: None,
            thread: sherlock_app::thread::Thread::default(),
            generation: self.panel.as_ref().map_or(0, |p| p.generation + 1),
            origin,
            fix,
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

    /// A mark of a pane's shell: its blocks follow; at each prompt its folder is read again.
    fn block_event(&mut self, id: PaneId, event: crate::blocks::BlockEvent) -> Task<Message> {
        use crate::blocks::BlockEvent;
        let Some(pane) = self.panes.get_mut(&id) else {
            return Task::none();
        };
        let prompt = matches!(event, BlockEvent::Prompt);
        if let BlockEvent::Started { command, .. } = &event {
            self.history.push(command);
        }
        let branch = pane.branch();
        if let Some(block) = pane.session.apply(event, branch)
            && let Some(code) = block.code
            && let Some(help) = crate::help::first_word(&block.command, &block.output.text(), code)
        {
            self.help.insert((id, block.id), help);
        }
        if !prompt {
            return Task::none();
        }
        if let Some(command) = pane.pending.take() {
            pane.run(&command);
        }
        self.refresh_context(id)
    }

    /// Reads what the folder of pane `id` holds, off the window's thread.
    fn refresh_context(&self, id: PaneId) -> Task<Message> {
        let Some(folder) = self.panes.get(&id).and_then(Pane::folder) else {
            return Task::none();
        };
        Task::perform(
            async move { Box::new(crate::context::read(&folder)) },
            move |context| Message::Context(id, context),
        )
    }

    fn block_action(&mut self, id: PaneId, block: u64, action: BlockAction) -> Task<Message> {
        let Some(pane) = self.panes.get_mut(&id) else {
            return Task::none();
        };
        let Some(found) = pane.session.block_mut(block) else {
            return Task::none();
        };
        match action {
            BlockAction::Fold => found.expanded = !found.expanded,
            BlockAction::Copy => {
                let text = if found.command.is_empty() {
                    found.output.text()
                } else {
                    format!("$ {}\n{}", found.command, found.output.text())
                };
                return iced::clipboard::write(text);
            }
            BlockAction::Rerun => {
                let command = found.command.clone();
                self.run_command(&command);
            }
            BlockAction::Explain | BlockAction::Fix => {
                let last = crate::explain::Last {
                    command: found.command.clone(),
                    output: found.output.text().lines().map(str::to_owned).collect(),
                };
                let fix = action == BlockAction::Fix;
                let what = if fix {
                    t::FIX_REQUEST.get()
                } else {
                    t::EXPLAIN_REQUEST.get()
                };
                if fix {
                    self.help.insert((id, block), crate::help::Help::Asking);
                }
                let request = crate::explain::request_as(what, &last);
                return self.ask_sherlock(request, Some((id, block)), fix);
            }
            BlockAction::RunFix => {
                if let Some(crate::help::Help::Proposed { command, .. }) =
                    self.help.get(&(id, block)).cloned()
                {
                    self.help.insert((id, block), crate::help::Help::Dismissed);
                    self.run_command(&command);
                }
            }
            BlockAction::Dismiss => {
                self.help.insert((id, block), crate::help::Help::Dismissed);
            }
        }
        Task::none()
    }

    /// Sherlock answered a fix: his command shows in the block, waiting for « Lancer ».
    fn fix_answered(&mut self) {
        let Some(panel) = &self.panel else {
            return;
        };
        let (Some(origin), true) = (panel.origin, panel.fix) else {
            return;
        };
        if panel.thread.running || panel.thread.parts.is_empty() {
            return;
        }
        let said = panel.thread.parts.iter().rev().find_map(|part| match part {
            sherlock_app::thread::Part::Said(text) => Some(text.clone()),
            _ => None,
        });
        let failed = panel
            .thread
            .parts
            .iter()
            .any(|part| matches!(part, sherlock_app::thread::Part::Failed(_)));
        let Some(said) = said else {
            if failed {
                self.help.insert(origin, crate::help::Help::NoFix);
            }
            return;
        };
        let help = match crate::help::proposed(&said) {
            Some(command) => crate::help::Help::Proposed {
                destructive: crate::help::destructive(&command),
                command,
            },
            None => crate::help::Help::NoFix,
        };
        self.help.insert(origin, help);
    }

    /// Runs `command` in the pane with the keyboard, as a new block; in a new tab when a
    /// command runs there already.
    fn run_command(&mut self, command: &str) {
        let busy = self
            .focused()
            .is_none_or(|p| p.session.running.is_some() || !p.session.integrated);
        if !busy {
            if let Some(pane) = self.focused() {
                pane.run(command);
            }
            return;
        }
        if let Some(mut pane) = self.spawn(false) {
            pane.pending = Some(command.to_owned());
            self.add_tab(pane);
        }
    }

    /// A new tab with a shell in container `name` of the project.
    fn open_container(&mut self, name: &str) {
        let launch = Launch {
            command: ["docker", "exec", "-it", name, "sh"]
                .map(str::to_owned)
                .to_vec(),
            directory: self.focused().and_then(Pane::folder),
            inside: Some(crate::pane::Inside::Container(name.to_owned())),
        };
        let Some(notes) = self.notes.clone() else {
            return;
        };
        let size = self.focused().map_or(FIRST_SIZE, Pane::size);
        let cell = crate::grid::cell_size(self.font_size);
        let id = self.next;
        self.next += 1;
        match Pane::spawn(id, &launch, size, cell, notes) {
            Ok(pane) => self.add_tab(pane),
            Err(error) => tracing::warn!(%error, "no terminal in the container"),
        }
    }

    fn open_palette(&mut self, mode: PaletteMode) -> Task<Message> {
        self.menu = None;
        self.palette = Some(Palette {
            mode,
            query: String::new(),
            chosen: 0,
        });
        iced::widget::operation::focus(PALETTE_FIELD)
    }

    /// The palette's entries for what is typed: the project's recipes and the window's actions,
    /// or the history; none for a question to Sherlock.
    pub fn palette_entries(&self) -> Vec<Entry> {
        let Some(palette) = &self.palette else {
            return Vec::new();
        };
        let query = palette.query.to_lowercase();
        match palette.mode {
            PaletteMode::Ask => Vec::new(),
            PaletteMode::History => self
                .history
                .search(&palette.query, 60)
                .into_iter()
                .map(|c| Entry::History(c.to_owned()))
                .collect(),
            PaletteMode::Commands => {
                let mut entries: Vec<Entry> = Vec::new();
                if let Some(found) = self.focused().and_then(|p| p.context.recipes.as_ref()) {
                    entries.extend(
                        found
                            .recipes
                            .iter()
                            .map(|r| Entry::Recipe(r.command(), r.description.clone())),
                    );
                }
                let actions = [
                    (
                        Action::Ask,
                        t::ACTION_ASK.get(),
                        Some(look::keys::ASK.get()),
                    ),
                    (Action::Rerun, t::ACTION_RERUN.get(), None),
                    (Action::CopyOutput, t::ACTION_COPY_OUTPUT.get(), None),
                    (
                        Action::Explain,
                        t::EXPLAIN.get(),
                        Some(look::keys::EXPLAIN.get()),
                    ),
                    (
                        Action::History,
                        t::ACTION_HISTORY.get(),
                        Some(look::keys::HISTORY.get()),
                    ),
                    (
                        Action::Search,
                        t::SEARCH.get(),
                        Some(look::keys::SEARCH.get()),
                    ),
                    (
                        Action::NewTab,
                        t::NEW_TAB.get(),
                        Some(look::keys::NEW_TAB.get()),
                    ),
                    (
                        Action::NewWindow,
                        t::ACTION_NEW_WINDOW.get(),
                        Some(look::keys::NEW_WINDOW.get()),
                    ),
                    (
                        Action::SplitRight,
                        t::SPLIT_RIGHT.get(),
                        Some(look::keys::SPLIT_RIGHT.get()),
                    ),
                    (
                        Action::SplitDown,
                        t::SPLIT_DOWN.get(),
                        Some(look::keys::SPLIT_DOWN.get()),
                    ),
                    (
                        Action::ToggleSidebar,
                        t::ACTION_SIDEBAR.get(),
                        Some(look::keys::SIDEBAR.get()),
                    ),
                    (
                        Action::ClearHistory,
                        t::CLEAR.get(),
                        Some(look::keys::CLEAR.get()),
                    ),
                    (Action::ZoomIn, t::ACTION_ZOOM_IN.get(), None),
                    (Action::ZoomOut, t::ACTION_ZOOM_OUT.get(), None),
                    (Action::ZoomReset, t::ACTION_ZOOM_RESET.get(), None),
                ];
                entries.extend(
                    actions
                        .into_iter()
                        .map(|(action, label, keys)| Entry::Action(action, label, keys)),
                );
                entries
                    .into_iter()
                    .filter(|e| query.is_empty() || e.label().to_lowercase().contains(&query))
                    .collect()
            }
        }
    }

    fn palette_choose(&mut self, index: usize) -> Task<Message> {
        let Some(palette) = self.palette.clone() else {
            return Task::none();
        };
        if palette.mode == PaletteMode::Ask {
            self.palette = None;
            if palette.query.trim().is_empty() {
                return Task::none();
            }
            return self.ask_free(&palette.query);
        }
        let entry = self.palette_entries().into_iter().nth(index);
        self.palette = None;
        match entry {
            Some(Entry::Action(action, ..)) => self.action(action),
            Some(Entry::Recipe(command, _)) => {
                self.run_command(&command);
                Task::none()
            }
            // From the history, the command waits on the line: the user runs it.
            Some(Entry::History(command)) => {
                if let Some(pane) = self.focused() {
                    pane.write(format!("\x05\x15{command}").into_bytes());
                }
                Task::none()
            }
            None => Task::none(),
        }
    }

    /// Ctrl + Shift + S: a question to Sherlock, with the folder and the last block.
    fn ask_free(&mut self, question: &str) -> Task<Message> {
        let folder = self
            .focused()
            .and_then(Pane::folder)
            .map(|f| crate::context::tilde(&f))
            .unwrap_or_default();
        let mut request = format!(
            "{}\n\n{} {}\n{}",
            t::ASK_REQUEST.get(),
            sherlock_ui::i18n::Tr("terminal-ask-question").get(),
            question.trim(),
            sherlock_ui::t!("terminal-ask-context", folder = folder),
        );
        let last = self.focused().and_then(|p| {
            p.session
                .blocks
                .iter()
                .rev()
                .find(|b| !b.command.is_empty())
        });
        if let Some(block) = last {
            let last = crate::explain::Last {
                command: block.command.clone(),
                output: block.output.text().lines().map(str::to_owned).collect(),
            };
            request.push_str("\n\n");
            request.push_str(&crate::explain::request_as("", &last));
        }
        self.ask_sherlock(request, None, false)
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
        let palette_keys = if self.palette.is_some() {
            iced::event::listen_with(|event, _, _| match event {
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, .. }) => {
                    use iced::keyboard::key::Named;
                    match key {
                        iced::keyboard::Key::Named(Named::ArrowDown) => {
                            Some(Message::PaletteMove(1))
                        }
                        iced::keyboard::Key::Named(Named::ArrowUp) => {
                            Some(Message::PaletteMove(-1))
                        }
                        iced::keyboard::Key::Named(Named::Escape) => Some(Message::ClosePalette),
                        _ => None,
                    }
                }
                _ => None,
            })
        } else {
            Subscription::none()
        };
        let menubar = if crate::menubar::enabled() {
            Subscription::run_with(crate::menubar::Start(self.menubar_state()), |start| {
                crate::menubar::events(start.0.clone())
            })
            .map(Message::MenuBar)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            menubar,
            palette_keys,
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
