//! The Games interface's state (ADR 0062, lots J-24 and J-27): the games of every source
//! (`games::source`, never a launcher's files), the screen shown and where the controller's
//! focus is, the pictures, the movements, and every change run off the interface thread.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use games::source::{self, Art, Capabilities, Id, Library, Listed, Progress, Source, Status, Tool};
use iced::{Event, Size, Subscription, Task, event, keyboard, window};
use sherlock_ui::games::{self as look, text as t};
use sherlock_ui::i18n::Tr;

use crate::focus::{Direction, Focus, Rows};
use crate::motion::Motion;
use crate::onboarding::{self as onboard, Choice, Onboarding, Presence, Service};
use crate::osk::{self, Keyboard};
use crate::pad::{self, Controller, Kind, Press};
use crate::quick::{self, Ask, Item, Quick as Menu};

/// How often the downloads are read again, and the whole library.
const QUICK: Duration = Duration::from_secs(1);
const FULL: Duration = Duration::from_secs(60);
/// How long a game may take to show up as running before the interface gives up waiting.
const START_TIMEOUT: Duration = Duration::from_secs(90);
/// A keyboard arrow this soon after the same move of a controller is Steam's copy of it (its
/// desktop configuration turns the cross into arrows): left out.
pub const ECHO: Duration = Duration::from_millis(150);
/// The service other `sherlockos-games` hand the Quick Access menu's toggle to.
pub const SERVICE: &str = "sherlockos-games";
/// How long the menu takes to leave the screen before a screenshot.
const SCREENSHOT_DELAY: Duration = Duration::from_millis(350);

/// The Quick Access menu's surface: the whole screen, in front of a game in full screen, its
/// keyboard taken while it is open.
fn quick_surface() -> iced_exwlshell::reexport::NewLayerShellSettings {
    use iced_exwlshell::reexport::{
        Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings,
    };
    NewLayerShellSettings {
        anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
        layer: Layer::Overlay,
        size: LayerSize::FILL,
        exclusive_zone: Some(-1),
        keyboard_interactivity: KeyboardInteractivity::Exclusive,
        namespace: Some(String::from("sherlockos-quick-access")),
        ..NewLayerShellSettings::default()
    }
}

/// Starts `program` with `args`, in a process group of its own, reaped on a thread.
fn run(program: PathBuf, args: Vec<String>) -> Task<Message> {
    use std::os::unix::process::CommandExt;
    let mut command = std::process::Command::new(&program);
    command
        .args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    sherlock_ui::gpu::for_child(&mut command);
    match command.process_group(0).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
            Task::none()
        }
        Err(error) => Task::done(Message::Done(Err(error.to_string()))),
    }
}

/// The vibrations: their length in milliseconds, their strong and weak motors out of 65535.
const RUMBLE_TEST: (u16, u16, u16) = (400, 40_000, 20_000);
const RUMBLE_DONE: (u16, u16, u16) = (120, 24_000, 12_000);
/// The file that lets the compositor show Steam's sign-in window (ADR 0062).
const SIGN_IN_MARK: &str = "sherlockos-steam-signin";

pub type Sources = Arc<Vec<Box<dyn Source>>>;

/// The id of the grids' scrollable, which the focus moves.
pub const GRID: &str = "games-grid";

/// The tabs of the header, as the board orders them; « Téléchargements » added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    /// The home: « Reprendre », « Pendant que tu joues », the downloads, the whole library.
    Library,
    Recent,
    Favorites,
    Controllers,
    Downloads,
}

impl Tab {
    pub const ALL: [Self; 5] = [
        Self::Library,
        Self::Recent,
        Self::Favorites,
        Self::Controllers,
        Self::Downloads,
    ];

    pub fn label(self) -> Tr {
        match self {
            Self::Library => t::LIBRARY,
            Self::Recent => t::RECENT,
            Self::Favorites => t::FAVORITES,
            Self::Controllers => t::CONTROLLERS,
            Self::Downloads => t::DOWNLOADS,
        }
    }
}

/// What is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    /// No source of games is installed.
    NoSource,
    /// No account signed in yet (Steam).
    SignIn,
    Tab(Tab),
    Game(Id),
}

/// A sheet over a game's page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    Install,
    Move,
    Proton,
    Repair,
    Uninstall,
    /// Sherlock's « Rendre compatible »: why the game fails, and the fixes to try (lot J-31).
    Sherlock,
    /// « Prêt à jouer » found something before the launch.
    Ready,
}

/// What a part of the screen does when chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Desktop,
    Tab(Tab),
    Open(Id),
    Play(Id),
    /// A library chosen in the install or move sheet, by its index.
    Library(usize),
    Pause,
    Continue,
    CancelDownload(Id),
    Verify(Id),
    Sheet(Sheet),
    Tool(Option<String>),
    Confirm,
    Back,
    SignIn,
    /// Puts the game in « Favoris », or takes it out.
    Favorite(Id),
    /// Asks Sherlock why the game fails.
    Sherlock(Id),
    /// A fix of Sherlock's diagnosis, by its place.
    Fix(usize),
    /// « Jouer quand même » after « Prêt à jouer ».
    PlayAnyway(Id),
    /// Opens a launcher's own interface, by its source's key.
    Launcher(&'static str),
    /// Opens the game's page in its launcher.
    OpenIn(Id),
    /// Opens the keyboard to search the library.
    Search,
    /// A key of the on-screen keyboard, by its row and column.
    Key(usize, usize),
    /// Makes a controller vibrate, by its event device.
    Rumble(String),
    /// A choice on a step of the onboarding (lot J-34).
    Onboard(Choice),
    /// « Se connecter », « Installer » or « Afficher » on a service's card.
    Connect(Service),
    /// « Terminé » under a service's own window.
    ConnectDone,
    /// « Comptes et services » in the header: the onboarding again, from « Tes comptes ».
    Accounts,
    /// A library chosen in « Où installer tes jeux », by its index.
    Place(usize),
}

/// What « Prêt à jouer » found before a launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Warning {
    /// Bytes left on the game's library.
    Space(u64),
    /// A dedicated card, without the driver that runs games on it.
    Driver,
    /// Files of the game to verify.
    Damaged,
}

/// A change under way.
#[derive(Debug, Clone)]
pub struct Busy {
    pub label: String,
    /// Bytes done and in all, for a move.
    pub bytes: Option<(Arc<AtomicU64>, u64)>,
}

/// The whole library, read now and then.
#[derive(Debug, Clone, Default)]
pub struct Full {
    pub games: Vec<Listed>,
    pub libraries: Vec<Library>,
    pub tools: Vec<Tool>,
    pub signed_in: bool,
    /// What each source can do, by its key.
    pub capabilities: HashMap<String, Capabilities>,
    /// Proton or native, the Documents' link, of each game, read with the library.
    pub details: HashMap<Id, source::Details>,
}

/// What is read every second.
#[derive(Debug, Clone, Default)]
pub struct Quick {
    pub downloads: Vec<(Id, Progress)>,
    pub running: Option<Id>,
    pub signed_in: bool,
}

/// The speed of a download, from the bytes seen a moment ago.
#[derive(Debug, Clone, Copy)]
pub struct Rate {
    pub seen: (Instant, u64),
    /// Bytes per second, smoothed.
    pub speed: f64,
}

/// A game's pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Picture {
    Cover,
    Hero,
    /// The hero, small and blurred: the background of the screens.
    Backdrop,
    Logo,
}

#[iced_exwlshell::to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    Loaded(Box<Full>),
    Refreshed(Box<Quick>),
    Tick(Instant),
    Frame(Instant),
    Press(Press),
    Key(Press),
    Activate(Target),
    Picture(Id, Picture, Option<crate::picture::Pic>),
    /// A change ended: what to say.
    Done(Result<Tr, String>),
    /// The machine made ready for a game (J-25), and put back.
    Entered(crate::surroundings::Kept),
    Left,
    Resized(Size),
    Closed(window::Id),
    /// A controller pressed, released, came or went.
    Pad(pad::Event),
    /// A button or key let go.
    Released(Press),
    /// Text typed on a physical keyboard.
    Typed(String),
    /// The pointer pressed or let go the confirmation held.
    HoldStart,
    HoldEnd,
    /// Another `sherlockos-games` asked something: the guide button's or Super + G's
    /// Quick Access menu.
    Service(launcher::service::Request),
    /// The Quick Access menu: opened or closed, what it shows read, a change made, a network
    /// joined.
    QuickToggle,
    /// A part of the menu clicked, or its value changed by the pointer.
    QuickItem(quick::Item),
    QuickAdjust(quick::Item, bool),
    QuickRead(Box<quick::Status>),
    QuickDone(Result<(), String>),
    Joined(Result<system_services::network::Outcome, String>),
    /// Sherlock's diagnosis of a game.
    Diagnosed(Id, Box<games::compat::Diagnosis>),
    /// The services of « Tes comptes », read again.
    Probed(Vec<(Service, Presence)>),
    /// A service installed from its card.
    Installed(Service, Result<(), String>),
}

pub struct App {
    pub sources: Sources,
    pub full: Full,
    pub quick: Quick,
    /// The library was read once.
    pub loaded: bool,
    pub screen: Screen,
    pub sheet: Option<Sheet>,
    pub focus: Focus,
    /// The focus of each tab, given back when it is shown again.
    tab_focus: HashMap<Tab, Focus>,
    /// The tab a game's page goes back to.
    pub last_tab: Tab,
    pub pictures: HashMap<(Id, Picture), crate::picture::Pic>,
    /// Pictures asked for, so that each is decoded once.
    asked: std::collections::HashSet<(Id, Picture)>,
    pub busy: Option<Busy>,
    pub notice: Option<String>,
    /// Installs waiting for the one under way: the game and its library.
    pub queue: VecDeque<(Id, PathBuf)>,
    /// The downloads paused by « Mettre en pause ».
    pub paused: bool,
    pub rates: HashMap<Id, Rate>,
    /// A game asked to start, since when.
    pub starting: Option<(Id, Instant)>,
    /// What was changed for the game running, to be put back when it ends.
    pub kept: Option<crate::surroundings::Kept>,
    /// The machine has a dedicated card.
    pub dedicated: bool,
    /// A controller was seen.
    pub controller: bool,
    last_pad: Option<(Press, Instant)>,
    last_full: Instant,
    pub documents: PathBuf,
    /// The window's size at a scale of 1.
    pub screen_size: Size,
    pub motion: Motion,
    /// The games the user put in « Favoris », in our own file (every source alike).
    pub favorites: Vec<Id>,
    favorites_file: Option<PathBuf>,
    /// The vendors of the integrated and the dedicated cards (« AMD », « NVIDIA »).
    pub cards: (Option<&'static str>, Option<&'static str>),
    /// The controllers plugged in, the family of the one used last.
    pub controllers: Vec<Controller>,
    pub kind: Kind,
    /// A destructive confirmation held since then.
    pub hold: Option<Instant>,
    /// The on-screen keyboard, when open.
    pub keyboard: Option<Keyboard>,
    /// The library's search.
    pub search: String,
    /// The Quick Access menu, when open, and its surface; the keyboard of a Wi-Fi password.
    pub menu: Option<Menu>,
    quick_window: Option<window::Id>,
    pub quick_keyboard: Option<(Keyboard, system_services::network::Network)>,
    pub quick_places: Option<quick::Places>,
    /// Sherlock's diagnosis of a game: under way (`None`) since then, or done.
    pub diagnosis: Option<(Id, Option<games::compat::Diagnosis>, Instant)>,
    /// What « Prêt à jouer » found before a launch.
    pub warnings: Vec<Warning>,
    /// The session's places, as the sources read them.
    pub places: Option<source::Places>,
    /// Requests of the other `sherlockos-games` (`--quick-access`).
    service: Option<launcher::service::Inbox>,
    /// The time shown in the header, the clock's when `None` (the captures fix it).
    pub clock: Option<String>,
    /// The pictures cropped to the boxes they fill, by picture and size.
    crops: std::cell::RefCell<HashMap<(usize, u32, u32), iced::widget::image::Handle>>,
    window: Option<window::Id>,
    /// Started by the session of the game mode: « Bureau » switches the session.
    session: bool,
    /// The onboarding, while shown (lot J-34), and what it keeps between two starts.
    pub onboarding: Option<Onboarding>,
    pub saved: onboard::Saved,
    state_file: Option<PathBuf>,
    /// The services of « Tes comptes », as read last.
    pub accounts: Vec<(Service, Presence)>,
    /// A service signing in through its own window, over our frame, since then.
    pub connecting: Option<(Service, Instant)>,
    /// A service just signed in: its card glows.
    pub connected: Option<(Service, Instant)>,
    /// The variables Steam's client gets, for the sources found again.
    offload: Vec<(String, String)>,
}

impl App {
    pub fn new(session: bool) -> (Self, Task<Message>) {
        let places = source::Places::of_session();
        let home = places.as_ref().map(|p| p.home.clone()).unwrap_or_default();
        let config = places
            .as_ref()
            .map(|p| p.config_home.clone())
            .unwrap_or_default();
        let offload = crate::offload::variables(std::path::Path::new("/sys/class/drm"));
        let quick_places = quick::Places::of_session();
        // MangoHud under the games, hidden, for the Quick Access menu's frame limit.
        let limiter = quick_places
            .as_ref()
            .map(quick::limiter_variables)
            .unwrap_or_default();
        let variables: Vec<(String, String)> = offload.iter().cloned().chain(limiter).collect();
        let mut app = Self::with_sources(discover(places.as_ref(), &variables), session);
        app.offload = variables;
        app.quick_places = quick_places;
        // Steam shown by the user in a previous run: hidden again until he opens it.
        steam_shown(false);
        app.places = places.clone();
        app.service = launcher::instance::runtime_dir().and_then(|dir| {
            match launcher::service::listen(&dir, SERVICE)
                .and_then(|s| s.map(|s| s.spawn()).transpose())
            {
                Ok(inbox) => inbox,
                Err(error) => {
                    tracing::warn!(%error, "no Quick Access menu from Super + G");
                    None
                }
            }
        });
        app.dedicated = !offload.is_empty();
        app.documents = games::documents::folder(&home, &config);
        let file = config.join("sherlockos/games-favorites");
        app.favorites = crate::favorites::read(&file);
        app.favorites_file = Some(file);
        app.cards = crate::offload::vendors(std::path::Path::new("/sys/class/drm"));
        // Steam installed, never started: its folder comes with its first sign-in.
        if app.sources.is_empty()
            && app
                .quick_places
                .as_ref()
                .is_some_and(|p| p.program("steam").is_some())
        {
            app.screen = Screen::SignIn;
        }
        let state = onboard::state_file(&home);
        app.saved = onboard::load(&state);
        app.state_file = Some(state);
        if onboard::shows_by_itself(session, &app.saved) {
            app.onboarding = Some(Onboarding::first(app.saved.library.clone()));
            app.focus = Focus::at(0, 0);
        }
        let load = Task::batch([app.load(), app.probe()]);
        (app, load)
    }

    /// The interface on `sources`, nothing read yet.
    pub fn with_sources(sources: Sources, session: bool) -> Self {
        let now = Instant::now();
        Self {
            screen: if sources.is_empty() {
                Screen::NoSource
            } else {
                Screen::Tab(Tab::Library)
            },
            sources,
            full: Full::default(),
            quick: Quick::default(),
            loaded: false,
            sheet: None,
            focus: Focus::at(1, 0),
            tab_focus: HashMap::new(),
            last_tab: Tab::Library,
            pictures: HashMap::new(),
            asked: std::collections::HashSet::new(),
            busy: None,
            notice: None,
            queue: VecDeque::new(),
            paused: false,
            rates: HashMap::new(),
            starting: None,
            kept: None,
            dedicated: false,
            controller: false,
            last_pad: None,
            last_full: now,
            documents: PathBuf::new(),
            screen_size: Size::new(look::REFERENCE.0, look::REFERENCE.1),
            motion: Motion::new(now),
            favorites: Vec::new(),
            favorites_file: None,
            controllers: Vec::new(),
            kind: Kind::default(),
            hold: None,
            keyboard: None,
            search: String::new(),
            menu: None,
            quick_window: None,
            quick_keyboard: None,
            quick_places: None,
            service: None,
            diagnosis: None,
            warnings: Vec::new(),
            places: None,
            cards: (None, None),
            clock: None,
            crops: std::cell::RefCell::new(HashMap::new()),
            window: None,
            session,
            onboarding: None,
            saved: onboard::Saved::default(),
            state_file: None,
            accounts: Vec::new(),
            connecting: None,
            connected: None,
            offload: Vec::new(),
        }
    }

    pub fn open_window(
        &mut self,
        settings: iced_exwlshell::actions::IcedXdgWindowSettings,
    ) -> Task<Message> {
        let (id, open) = Message::base_window_open(settings);
        self.window = Some(id);
        Task::batch([open, window::maximize(id, true)])
    }

    /// The interface's scale: the board's sizes grow with the screen (a television at 1080p),
    /// never below 1.
    pub fn scale_factor(&self) -> f32 {
        let (w, h) = look::REFERENCE;
        (self.screen_size.width / w)
            .min(self.screen_size.height / h)
            .clamp(1.0, look::MAX_SCALE)
    }

    /// The window's size as the view lays it out.
    pub fn logical(&self) -> Size {
        let scale = self.scale_factor();
        Size::new(
            self.screen_size.width / scale,
            self.screen_size.height / scale,
        )
    }

    fn load(&self) -> Task<Message> {
        if self.sources.is_empty() {
            return Task::none();
        }
        let sources = self.sources.clone();
        Task::perform(
            async move {
                let mut full = Full {
                    signed_in: sources.iter().all(|s| s.signed_in()),
                    ..Full::default()
                };
                for source in sources.iter() {
                    let games = source.games();
                    for game in games.iter().filter(|g| g.installed) {
                        full.details
                            .insert(game.id.clone(), source.details(&game.id));
                    }
                    full.games.extend(games);
                    full.libraries.extend(source.libraries());
                    full.tools.extend(source.tools());
                    full.capabilities
                        .insert(source.key().to_owned(), source.capabilities());
                }
                sort(&mut full.games);
                Box::new(full)
            },
            Message::Loaded,
        )
    }

    fn refresh(&self) -> Task<Message> {
        if self.sources.is_empty() {
            return Task::none();
        }
        let sources = self.sources.clone();
        Task::perform(
            async move {
                Box::new(Quick {
                    downloads: sources.iter().flat_map(|s| s.downloads()).collect(),
                    running: sources.iter().find_map(|s| s.running()),
                    signed_in: sources.iter().all(|s| s.signed_in()),
                })
            },
            Message::Refreshed,
        )
    }

    pub fn source(&self, id: &Id) -> Option<&dyn Source> {
        source::source_of(&self.sources, id)
    }

    pub fn capabilities(&self, id: &Id) -> Capabilities {
        self.full
            .capabilities
            .get(id.source())
            .copied()
            .unwrap_or_default()
    }

    /// The game of `id`, as last read.
    pub fn game(&self, id: &Id) -> Option<&Listed> {
        self.full.games.iter().find(|g| &g.id == id)
    }

    /// Where the download of `id` stands, as read a second ago.
    pub fn progress(&self, id: &Id) -> Option<Progress> {
        self.quick
            .downloads
            .iter()
            .find(|(d, _)| d == id)
            .map(|(_, p)| *p)
    }

    pub fn queued(&self, id: &Id) -> bool {
        self.queue.iter().any(|(q, _)| q == id)
    }

    /// Ready to play: installed, and no download of it under way.
    pub fn playable(&self, id: &Id) -> bool {
        self.game(id).is_some_and(|g| g.installed) && self.progress(id).is_none()
    }

    /// The games of a tab's grid.
    pub fn grid(&self, tab: Tab) -> Vec<&Listed> {
        let games = self.full.games.iter();
        match tab {
            Tab::Library if self.search.is_empty() => games.collect(),
            Tab::Library => {
                let query = osk::fold(&self.search);
                games
                    .filter(|g| osk::fold(&g.name).contains(&query))
                    .collect()
            }
            Tab::Recent => games.filter(|g| g.last_played.is_some()).collect(),
            Tab::Favorites => games.filter(|g| self.favorites.contains(&g.id)).collect(),
            Tab::Downloads | Tab::Controllers => Vec::new(),
        }
    }

    /// The row where a tab's grid starts: after the header, and the hero on the home.
    pub fn grid_start(&self) -> usize {
        match self.screen {
            Screen::Tab(Tab::Library) => 2,
            _ => 1,
        }
    }

    /// The game of the hero: the last played that is ready.
    pub fn hero(&self) -> Option<&Listed> {
        self.full
            .games
            .iter()
            .find(|g| g.last_played.is_some() && self.playable(&g.id))
            .or_else(|| self.full.games.iter().find(|g| self.playable(&g.id)))
    }

    /// The downloads, the one under way first, then the queue.
    pub fn downloads(&self) -> Vec<&Listed> {
        let mut shown: Vec<&Listed> = self
            .quick
            .downloads
            .iter()
            .filter_map(|(id, _)| self.game(id))
            .collect();
        shown.extend(self.queue.iter().filter_map(|(id, _)| self.game(id)));
        shown
    }

    /// The parts of the screen, in rows, as the view draws them.
    pub fn targets(&self) -> Vec<Vec<Target>> {
        if let Some((service, _)) = self.connecting {
            return vec![vec![match service {
                Service::Steam => Target::Back,
                _ => Target::ConnectDone,
            }]];
        }
        if let Some(onboarding) = &self.onboarding {
            return self.onboarding_targets(onboarding);
        }
        if self.keyboard.is_some() {
            return osk::LAYOUT
                .iter()
                .enumerate()
                .map(|(r, keys)| (0..keys.len()).map(|c| Target::Key(r, c)).collect())
                .collect();
        }
        if let (Screen::Game(id), Some(sheet)) = (&self.screen, self.sheet) {
            return self.sheet_targets(id, sheet);
        }
        let header = || -> Vec<Target> {
            std::iter::once(Target::Desktop)
                .chain(Tab::ALL.into_iter().map(Target::Tab))
                .chain([Target::Search, Target::Accounts])
                .collect()
        };
        match &self.screen {
            Screen::NoSource => vec![vec![Target::Desktop]],
            Screen::SignIn => vec![vec![Target::Desktop], vec![Target::SignIn]],
            Screen::Tab(tab @ (Tab::Library | Tab::Recent | Tab::Favorites)) => {
                let mut rows = vec![header()];
                if *tab == Tab::Library {
                    rows.push(match self.hero() {
                        Some(hero) => {
                            vec![Target::Play(hero.id.clone()), Target::Open(hero.id.clone())]
                        }
                        None => Vec::new(),
                    });
                }
                for line in self.grid(*tab).chunks(look::COLUMNS) {
                    rows.push(line.iter().map(|g| Target::Open(g.id.clone())).collect());
                }
                if *tab == Tab::Library {
                    let launchers = self.launchers();
                    if !launchers.is_empty() {
                        rows.push(
                            launchers
                                .into_iter()
                                .map(|(key, _)| Target::Launcher(key))
                                .collect(),
                        );
                    }
                }
                rows
            }
            Screen::Tab(Tab::Controllers) => {
                let mut rows = vec![header()];
                for pad in &self.controllers {
                    rows.push(if pad.rumble {
                        vec![Target::Rumble(pad.device.clone())]
                    } else {
                        Vec::new()
                    });
                }
                rows
            }
            Screen::Tab(Tab::Downloads) => {
                let mut rows = vec![header()];
                let downloads = self.downloads();
                if !downloads.is_empty() && self.pausable() {
                    rows.push(vec![if self.paused {
                        Target::Continue
                    } else {
                        Target::Pause
                    }]);
                }
                for game in downloads {
                    rows.push(vec![
                        Target::Open(game.id.clone()),
                        Target::CancelDownload(game.id.clone()),
                    ]);
                }
                rows
            }
            Screen::Game(id) => self.game_targets(id),
        }
    }

    /// Whether a source of the downloads can pause them.
    fn pausable(&self) -> bool {
        self.downloads()
            .iter()
            .any(|g| self.capabilities(&g.id).pause)
    }

    pub fn game_targets(&self, id: &Id) -> Vec<Vec<Target>> {
        let can = self.capabilities(id);
        let mut main = Vec::new();
        let mut more = Vec::new();
        let installed = self.game(id).is_some_and(|g| g.installed);
        match self.progress(id).map(|p| p.status) {
            None if self.queued(id) => main.push(Target::CancelDownload(id.clone())),
            None if installed => {
                if can.launch {
                    main.push(Target::Play(id.clone()));
                }
                let offered = [
                    (can.verify, Target::Verify(id.clone())),
                    (
                        can.relocate && self.full.libraries.len() > 1,
                        Target::Sheet(Sheet::Move),
                    ),
                    (can.compat_tools, Target::Sheet(Sheet::Proton)),
                    (can.repair_prefix, Target::Sheet(Sheet::Repair)),
                    (can.uninstall, Target::Sheet(Sheet::Uninstall)),
                ];
                more.extend(offered.into_iter().filter(|(ok, _)| *ok).map(|(_, t)| t));
            }
            None if can.install => main.push(Target::Sheet(Sheet::Install)),
            None => {}
            Some(Status::Damaged) => {
                if can.verify {
                    main.push(Target::Verify(id.clone()));
                }
                if can.uninstall {
                    more.push(Target::Sheet(Sheet::Uninstall));
                }
            }
            Some(Status::Validating | Status::Uninstalling | Status::Installed) => {}
            Some(Status::Downloading | Status::Queued | Status::Paused) => {
                if can.pause {
                    main.push(if self.paused {
                        Target::Continue
                    } else {
                        Target::Pause
                    });
                }
                main.push(Target::CancelDownload(id.clone()));
            }
        }
        if self.game(id).is_some() {
            more.insert(0, Target::Favorite(id.clone()));
        }
        if installed && can.logs {
            more.push(Target::Sherlock(id.clone()));
        }
        if self
            .source(id)
            .and_then(|s| s.open_in_launcher(id))
            .is_some()
        {
            more.push(Target::OpenIn(id.clone()));
        }
        vec![vec![Target::Back], main, more]
    }

    fn sheet_targets(&self, id: &Id, sheet: Sheet) -> Vec<Vec<Target>> {
        let mut rows: Vec<Vec<Target>> = match sheet {
            Sheet::Install => (0..self.full.libraries.len())
                .map(|i| vec![Target::Library(i)])
                .collect(),
            Sheet::Move => {
                let here = self.installed_in(id);
                self.full
                    .libraries
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| Some(&l.path) != here.as_ref())
                    .map(|(i, _)| vec![Target::Library(i)])
                    .collect()
            }
            Sheet::Proton => std::iter::once(None)
                .chain(self.full.tools.iter().map(|t| Some(t.name.clone())))
                .map(|tool| vec![Target::Tool(tool)])
                .collect(),
            Sheet::Repair | Sheet::Uninstall => vec![vec![Target::Confirm]],
            Sheet::Sherlock => match &self.diagnosis {
                Some((_, Some(found), _)) => (0..found.steps.len())
                    .map(|i| vec![Target::Fix(i)])
                    .collect(),
                _ => Vec::new(),
            },
            Sheet::Ready => vec![vec![Target::PlayAnyway(id.clone())]],
        };
        rows.push(vec![Target::Back]);
        rows
    }

    /// The library a game is installed in, if its source has libraries.
    fn installed_in(&self, id: &Id) -> Option<PathBuf> {
        self.source(id)?.library_of(id)
    }

    pub fn rows(&self) -> Rows {
        Rows(self.targets().iter().map(Vec::len).collect())
    }

    /// The part the focus is on.
    pub fn focused(&self) -> Option<Target> {
        let focus = self.focus.clamp(&self.rows());
        self.targets()
            .get(focus.row)
            .and_then(|row| row.get(focus.column))
            .cloned()
    }

    pub fn is_focused(&self, target: &Target) -> bool {
        self.focused().as_ref() == Some(target)
    }

    /// The game the focus is on, or the page's.
    pub fn focused_game(&self) -> Option<Id> {
        if let Screen::Game(id) = &self.screen {
            return Some(id.clone());
        }
        match self.focused() {
            Some(Target::Open(id) | Target::Play(id) | Target::CancelDownload(id)) => Some(id),
            _ => self.hero().map(|g| g.id.clone()),
        }
    }

    fn show(&mut self, screen: Screen) -> Task<Message> {
        if let Screen::Tab(tab) = self.screen {
            self.tab_focus.insert(tab, self.focus);
        }
        if let Screen::Tab(tab) = screen {
            self.last_tab = tab;
        }
        self.screen = screen;
        self.sheet = None;
        self.focus = match &self.screen {
            Screen::Tab(tab) => self.tab_focus.get(tab).copied().unwrap_or(Focus::at(1, 0)),
            _ => Focus::at(1, 0),
        }
        .clamp(&self.rows());
        self.motion.screen_changed();
        self.focus_changed()
    }

    fn open_sheet(&mut self, sheet: Sheet) {
        self.sheet = Some(sheet);
        self.focus = Focus::at(0, 0).clamp(&self.rows());
        self.motion.focus_moved();
    }

    fn back(&mut self) -> Task<Message> {
        if self.sheet.take().is_some() {
            self.focus = Focus::at(1, 0).clamp(&self.rows());
            self.motion.focus_moved();
        } else if let Screen::Game(_) = self.screen {
            return self.show(Screen::Tab(self.last_tab));
        }
        Task::none()
    }

    /// After the focus moved: the cover grows, the background follows, the shelf slides, the
    /// pictures of the game come.
    fn focus_changed(&mut self) -> Task<Message> {
        self.motion.focus_moved();
        let game = self.focused_game();
        self.motion
            .show_backdrop(game.as_ref().map(|g| g.as_str().to_owned()));
        self.motion.parallax_to(self.focus.column);
        let mut scroll = Task::none();
        if let Screen::Tab(tab @ (Tab::Library | Tab::Recent | Tab::Favorites)) = self.screen {
            let start = self.grid_start();
            let line = look::COVER_HEIGHT + look::UNDER_COVER + look::GRID_GAP;
            let mut room = self.page_room() - look::GRID_TITLE;
            if tab == Tab::Library && self.focus.row <= start {
                room -= look::HERO_HEIGHT + look::GAP;
            }
            let launchers = usize::from(tab == Tab::Library && !self.launchers().is_empty());
            let lines = self.grid(tab).len().div_ceil(look::COLUMNS) + launchers;
            let visible = ((room / line).floor() as usize).max(1);
            let first = first_shown(self.focus.row.saturating_sub(start), lines, visible);
            self.motion.slide_to(start, first, line);
            scroll = self.scroll_grid();
        }
        match game {
            Some(id) => {
                let mut wanted = vec![Picture::Backdrop];
                if matches!(self.screen, Screen::Game(_)) {
                    wanted.extend([Picture::Hero, Picture::Logo]);
                }
                if self.hero().is_some_and(|h| h.id == id) {
                    wanted.extend([Picture::Hero, Picture::Logo]);
                }
                let pictures: Vec<Task<Message>> =
                    wanted.into_iter().map(|p| self.picture(&id, p)).collect();
                Task::batch(pictures.into_iter().chain([scroll]))
            }
            None => scroll,
        }
    }

    /// Moves the grid to where its slide is now.
    fn scroll_grid(&self) -> Task<Message> {
        let offset = iced::widget::scrollable::AbsoluteOffset {
            x: 0.0,
            y: self.motion.slide(self.grid_start()),
        };
        iced::widget::operation::scroll_to(GRID, offset)
    }

    /// How many covers of a shelf fit across the screen.
    pub fn shelf_capacity(&self) -> usize {
        look::COLUMNS
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(full) => return self.loaded(*full),
            Message::Refreshed(quick) => return self.refreshed(*quick),
            Message::Tick(now) if self.menu.is_some() => {
                if let Some(places) = &self.quick_places {
                    quick::link_discord_sockets(places);
                }
                let _ = now;
                return Task::batch([self.refresh(), self.read_quick()]);
            }
            Message::Tick(now) => {
                if let Some(places) = &self.quick_places {
                    quick::link_discord_sockets(places);
                }
                if let Some((_, since)) = &self.starting
                    && now.duration_since(*since) > START_TIMEOUT
                {
                    self.starting = None;
                }
                if now.duration_since(self.last_full) > FULL {
                    self.last_full = now;
                    return Task::batch([self.load(), self.refresh(), self.probe()]);
                }
                return Task::batch([self.refresh(), self.probe()]);
            }
            Message::Frame(now) => {
                self.motion.now = now;
                if let Some(since) = self.hold
                    && now.saturating_duration_since(since) >= look::HOLD
                {
                    self.hold = None;
                    pad::rumble(None, RUMBLE_DONE.0, RUMBLE_DONE.1, RUMBLE_DONE.2);
                    if self.menu.is_some() {
                        return self.quit_game();
                    }
                    return self.confirm();
                }
                if self.motion.sliding(self.grid_start()) {
                    return self.scroll_grid();
                }
            }
            Message::Press(press) => {
                self.controller = true;
                self.last_pad = Some((press, Instant::now()));
                return self.press(press);
            }
            Message::Key(press) => {
                let echo = self
                    .last_pad
                    .is_some_and(|(p, at)| p == press && at.elapsed() < ECHO);
                if !echo {
                    return self.press(press);
                }
            }
            Message::Activate(target) => return self.activate(target),
            Message::Picture(id, kind, Some(handle)) => {
                self.pictures.insert((id, kind), handle);
            }
            Message::Picture(..) => {}
            Message::Done(result) => {
                self.busy = None;
                self.notice = Some(match result {
                    Ok(said) => said.get().to_owned(),
                    Err(reason) => sherlock_ui::t!("games-failed", reason = reason),
                });
                return Task::batch([self.load(), self.refresh()]);
            }
            Message::Entered(kept) => {
                if self.quick.running.is_some() {
                    self.kept = Some(kept);
                } else {
                    // The game ended before the machine was ready: put back at once.
                    return Task::perform(async move { crate::surroundings::leave(kept) }, |()| {
                        Message::Left
                    });
                }
            }
            Message::Left => {}
            Message::Resized(size) => {
                // The size at a scale of 1, whatever scale the window has now.
                let scale = self.scale_factor();
                self.screen_size = Size::new(size.width * scale, size.height * scale);
            }
            Message::Closed(id) if Some(id) == self.window => return iced::exit(),
            Message::Pad(pad::Event::Press(press, kind)) => {
                self.kind = kind;
                // « Ta manette »: a button's first press only lights it.
                if self.connecting.is_none()
                    && self.onboarding.as_mut().is_some_and(|o| o.try_press(press))
                {
                    self.controller = true;
                    return Task::none();
                }
                return self.update(Message::Press(press));
            }
            Message::Pad(pad::Event::Release(press)) | Message::Released(press) => {
                if press == Press::Select {
                    self.hold = None;
                }
            }
            Message::Pad(pad::Event::Connected(controller)) => {
                self.controller = true;
                self.kind = controller.kind;
                self.controllers.retain(|c| c.device != controller.device);
                self.controllers.push(controller);
                self.focus = self.focus.clamp(&self.rows());
            }
            Message::Pad(pad::Event::Gone(device)) => {
                self.controllers.retain(|c| c.device != device);
                self.controller = !self.controllers.is_empty();
                self.focus = self.focus.clamp(&self.rows());
            }
            Message::Typed(text) if self.quick_keyboard.is_some() => {
                if let Some((keyboard, _)) = &mut self.quick_keyboard {
                    keyboard.type_text(&text);
                }
            }
            Message::Typed(text) => {
                if let Some(keyboard) = &mut self.keyboard {
                    keyboard.type_text(&text);
                    self.search = keyboard.text.trim().to_owned();
                }
            }
            Message::HoldStart => {
                if self.holding_needed() && self.hold.is_none() {
                    self.hold = Some(Instant::now());
                    self.motion.now = Instant::now();
                }
            }
            Message::HoldEnd => self.hold = None,
            Message::Service(launcher::service::Request::Toggle) | Message::QuickToggle => {
                return self.toggle_quick();
            }
            Message::Service(_) => {}
            Message::Diagnosed(id, found) => {
                if let Some((asked, diagnosis, _)) = &mut self.diagnosis
                    && *asked == id
                {
                    *diagnosis = Some(*found);
                    if self.sheet == Some(Sheet::Sherlock) {
                        self.focus = Focus::at(0, 0).clamp(&self.rows());
                    }
                }
            }
            Message::Probed(accounts) => return self.probed(accounts),
            Message::Installed(service, Ok(())) => {
                self.accounts.retain(|(s, _)| *s != service);
                return self.connect(service);
            }
            Message::Installed(service, Err(reason)) => {
                self.accounts.retain(|(s, _)| *s != service);
                self.notice = Some(sherlock_ui::t!("games-failed", reason = reason));
                return self.probe();
            }
            Message::QuickItem(item) => return self.quick_at(item, None),
            Message::QuickAdjust(item, up) => return self.quick_at(item, Some(up)),
            Message::QuickRead(status) => {
                if let Some(menu) = &mut self.menu {
                    menu.status = *status;
                }
            }
            Message::QuickDone(result) => {
                if let Err(reason) = result {
                    self.notice = Some(sherlock_ui::t!("games-failed", reason = reason));
                }
                return self.read_quick();
            }
            Message::Joined(result) => {
                self.notice = Some(match result {
                    Ok(system_services::network::Outcome::Joined) => t::DONE.get().to_owned(),
                    Ok(system_services::network::Outcome::WrongPassword) => {
                        t::WRONG_PASSWORD.get().to_owned()
                    }
                    Ok(_) => t::NOT_JOINED.get().to_owned(),
                    Err(reason) => sherlock_ui::t!("games-failed", reason = reason),
                });
                return self.read_quick();
            }
            _ => {}
        }
        Task::none()
    }

    fn loaded(&mut self, full: Full) -> Task<Message> {
        self.last_full = Instant::now();
        let first = !self.loaded;
        self.loaded = true;
        if !full.signed_in && self.screen != Screen::NoSource {
            self.screen = Screen::SignIn;
            self.focus = Focus::at(1, 0);
        }
        let covers: Vec<Id> = full.games.iter().map(|g| g.id.clone()).collect();
        self.full = full;
        self.focus = self.focus.clamp(&self.rows());
        let mut tasks: Vec<Task<Message>> = covers
            .iter()
            .map(|id| self.picture(id, Picture::Cover))
            .collect();
        if let Some(hero) = self.hero().map(|g| g.id.clone()) {
            tasks.push(self.picture(&hero, Picture::Hero));
            tasks.push(self.picture(&hero, Picture::Logo));
        }
        if first {
            self.motion.screen_changed();
            tasks.push(self.focus_changed());
        }
        if self.session && self.full.signed_in {
            let sources = self.sources.clone();
            tasks.push(Task::perform(
                async move {
                    for source in sources.iter() {
                        if let Err(error) = source.start_background() {
                            tracing::warn!(%error, source = source.key(), "not started");
                        }
                    }
                },
                |()| Message::Left,
            ));
        }
        Task::batch(tasks)
    }

    pub fn refreshed(&mut self, quick: Quick) -> Task<Message> {
        let now = Instant::now();
        for (id, progress) in &quick.downloads {
            if progress.total == 0 {
                self.rates.remove(id);
                continue;
            }
            let done = progress.done;
            let rate = self.rates.entry(id.clone()).or_insert(Rate {
                seen: (now, done),
                speed: 0.0,
            });
            let seconds = now.duration_since(rate.seen.0).as_secs_f64();
            if seconds >= 0.9 {
                let speed = done.saturating_sub(rate.seen.1) as f64 / seconds;
                rate.speed = if rate.speed == 0.0 {
                    speed
                } else {
                    rate.speed * 0.8 + speed * 0.2
                };
                rate.seen = (now, done);
            }
        }
        let new_game = quick
            .downloads
            .iter()
            .any(|(id, _)| self.game(id).is_none());
        let finished = self
            .quick
            .downloads
            .iter()
            .any(|(id, _)| !quick.downloads.iter().any(|(d, _)| d == id));
        let signed_in_now = quick.signed_in && !self.quick.signed_in;
        let mut tasks = Vec::new();
        match (&self.quick.running, &quick.running) {
            (None, Some(id)) => {
                tracing::info!(game = id.as_str(), "a game started");
                tasks.push(Task::perform(
                    async { crate::surroundings::enter() },
                    Message::Entered,
                ));
            }
            (Some(id), None) => {
                tracing::info!(game = id.as_str(), "the game ended");
                if let Some(kept) = self.kept.take() {
                    tasks.push(Task::perform(
                        async move { crate::surroundings::leave(kept) },
                        |()| Message::Left,
                    ));
                }
            }
            _ => {}
        }
        if let Some((id, _)) = &self.starting
            && quick.running.as_ref() == Some(id)
        {
            self.starting = None;
        }
        self.quick = quick;
        if self.screen == Screen::SignIn && self.quick.signed_in {
            sign_in_mark(false);
            tasks.push(self.show(Screen::Tab(Tab::Library)));
        }
        if new_game || finished || signed_in_now {
            tasks.push(self.load());
        }
        // The next install of the queue, once nothing downloads.
        if self.quick.downloads.is_empty()
            && !self.paused
            && self.busy.is_none()
            && let Some((id, library)) = self.queue.pop_front()
        {
            tasks.push(self.install_now(id, library));
        }
        self.focus = self.focus.clamp(&self.rows());
        Task::batch(tasks)
    }

    fn press(&mut self, press: Press) -> Task<Message> {
        if press == Press::Home {
            return self.toggle_quick();
        }
        if self.menu.is_some() {
            return self.quick_press(press);
        }
        if self.keyboard.is_some() {
            return self.keyboard_press(press);
        }
        if self.onboarding.is_some() || self.connecting.is_some() {
            return self.onboarding_press(press);
        }
        match press {
            Press::Move(direction) => {
                let moved = self.focus.moved(&self.rows(), direction);
                if moved != self.focus {
                    self.focus = moved;
                    return self.focus_changed();
                }
            }
            Press::Select if self.holding_needed() => {
                if self.hold.is_none() {
                    self.hold = Some(Instant::now());
                    self.motion.now = Instant::now();
                }
            }
            Press::Select => {
                if let Some(target) = self.focused() {
                    return self.activate(target);
                }
            }
            Press::Back | Press::Erase => return self.back(),
            Press::Sherlock => {
                let game = match self.focused() {
                    Some(Target::Open(id) | Target::Play(id)) => Some(id),
                    _ => match &self.screen {
                        Screen::Game(id) => Some(id.clone()),
                        _ => None,
                    },
                };
                if let Some(id) = game.filter(|id| self.capabilities(id).logs) {
                    return self.ask_sherlock(id);
                }
            }
            Press::Options | Press::Menu => {
                if let Some(Target::Open(id) | Target::Play(id)) = self.focused() {
                    return self.open_game(id);
                }
            }
            Press::Previous | Press::Next => {
                let tab = match &self.screen {
                    Screen::Tab(tab) => *tab,
                    Screen::Game(_) if self.sheet.is_none() => self.last_tab,
                    _ => return Task::none(),
                };
                let i = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0);
                let next = match press {
                    Press::Next => (i + 1).min(Tab::ALL.len() - 1),
                    _ => i.saturating_sub(1),
                };
                if Screen::Tab(Tab::ALL[next]) != self.screen {
                    return self.show(Screen::Tab(Tab::ALL[next]));
                }
            }
            Press::Home => return self.show(Screen::Tab(Tab::Library)),
        }
        Task::none()
    }

    fn open_game(&mut self, id: Id) -> Task<Message> {
        self.show(Screen::Game(id))
    }

    fn activate(&mut self, target: Target) -> Task<Message> {
        self.notice = None;
        // The focus follows a click, so that the controller goes on from there.
        if let Some((row, column)) = self
            .targets()
            .iter()
            .enumerate()
            .find_map(|(r, row)| row.iter().position(|t| *t == target).map(|c| (r, c)))
        {
            self.focus = Focus::at(row, column);
        }
        match target {
            Target::Desktop => return self.desktop(),
            Target::Tab(tab) => {
                if self.screen != Screen::Tab(tab) {
                    return self.show(Screen::Tab(tab));
                }
            }
            Target::Open(id) => return self.open_game(id),
            Target::Play(id) => return self.play(id),
            Target::Sheet(sheet) => {
                self.open_sheet(sheet);
                // The library chosen in the onboarding comes first.
                if let (Sheet::Install, Some(at)) = (
                    sheet,
                    self.saved.library.as_ref().and_then(|chosen| {
                        self.full.libraries.iter().position(|l| &l.path == chosen)
                    }),
                ) {
                    self.focus = Focus::at(at, 0).clamp(&self.rows());
                }
            }
            Target::Library(index) => return self.library_chosen(index),
            Target::Pause => {
                self.paused = true;
                return self.on_sources(
                    "",
                    |s| s.capabilities().pause,
                    |s| s.pause_downloads(),
                    t::PAUSED,
                );
            }
            Target::Continue => {
                self.paused = false;
                return self.on_sources(
                    "",
                    |s| s.capabilities().pause,
                    |s| s.resume_downloads(),
                    t::DONE,
                );
            }
            Target::CancelDownload(id) => {
                self.queue.retain(|(q, _)| *q != id);
                if self.progress(&id).is_some() {
                    return self.change(id, t::CANCEL.get().to_owned(), None, |s, id| {
                        s.uninstall(id).map(|()| t::DONE)
                    });
                }
            }
            Target::Verify(id) => {
                return self.change(id, t::VALIDATING.get().to_owned(), None, |s, id| {
                    s.verify(id).map(|()| t::VALIDATING)
                });
            }
            Target::Tool(tool) => {
                let Screen::Game(id) = self.screen.clone() else {
                    return Task::none();
                };
                self.sheet = None;
                return self.change(id, t::STEAM_RESTART.get().to_owned(), None, move |s, id| {
                    s.choose_tool(id, tool.as_deref()).map(|()| t::DONE)
                });
            }
            Target::Confirm => return self.confirm(),
            Target::Sherlock(id) => return self.ask_sherlock(id),
            Target::Launcher(key) => {
                let launch = self
                    .sources
                    .iter()
                    .find(|s| s.key() == key)
                    .and_then(|s| s.launcher());
                return self.open_launcher(key, launch);
            }
            Target::OpenIn(id) => {
                let launch = self.source(&id).and_then(|s| s.open_in_launcher(&id));
                let key = self.source(&id).map_or("", |s| s.key());
                return self.open_launcher(key, launch);
            }
            Target::Fix(index) => return self.apply_fix(index),
            Target::PlayAnyway(id) => {
                self.sheet = None;
                self.warnings.clear();
                return self.launch(id);
            }
            Target::Search => {
                self.keyboard = Some(Keyboard::new(&self.search, false));
                self.motion.focus_moved();
            }
            Target::Key(row, column) => {
                if let Some(keyboard) = &mut self.keyboard {
                    keyboard.focus = Focus::at(row, column);
                }
                return self.keyboard_press(Press::Select);
            }
            Target::Rumble(device) => {
                pad::rumble(Some(&device), RUMBLE_TEST.0, RUMBLE_TEST.1, RUMBLE_TEST.2)
            }
            Target::Favorite(id) => {
                if let Some(at) = self.favorites.iter().position(|f| *f == id) {
                    self.favorites.remove(at);
                } else {
                    self.favorites.push(id);
                }
                if let Some(file) = &self.favorites_file
                    && let Err(error) = crate::favorites::write(file, &self.favorites)
                {
                    tracing::warn!(%error, "the favorites are not written");
                }
            }
            Target::Back if self.connecting.is_some() => return self.end_connect(true),
            Target::Back => return self.back(),
            Target::SignIn => return self.connect(Service::Steam),
            Target::Onboard(choice) => return self.onboard(choice),
            Target::Connect(service) => return self.connect(service),
            Target::ConnectDone => return self.end_connect(false),
            Target::Accounts => {
                self.onboarding = Some(Onboarding::again(self.saved.library.clone()));
                self.focus = Focus::at(0, 0).clamp(&self.rows());
                self.motion.screen_changed();
                return self.probe();
            }
            Target::Place(index) => {
                let path = self.full.libraries.get(index).map(|l| l.path.clone());
                if let (Some(onboarding), Some(path)) = (&mut self.onboarding, path) {
                    onboarding.library = Some(path);
                }
            }
        }
        Task::none()
    }

    /// Whether the focused part is a destructive confirmation, which is held, not pressed.
    pub fn holding_needed(&self) -> bool {
        if self.sheet == Some(Sheet::Sherlock)
            && let (Some(Target::Fix(i)), Some((_, Some(found), _))) =
                (self.focused(), &self.diagnosis)
        {
            return found
                .steps
                .get(i)
                .is_some_and(|f| f.level() == games::compat::Level::Destructive);
        }
        if let Some(menu) = &self.menu {
            return self.quick_keyboard.is_none()
                && menu.focused(self.quick_running()) == Some(Item::Quit);
        }
        matches!(self.sheet, Some(Sheet::Uninstall | Sheet::Repair))
            && self.focused() == Some(Target::Confirm)
    }

    /// How far the confirmation held is, from 0 to 1.
    pub fn held(&self) -> f32 {
        self.hold.map_or(0.0, |since| {
            crate::motion::progress(since, look::HOLD, self.motion.now)
        })
    }

    pub fn is_quick_window(&self, id: window::Id) -> bool {
        self.quick_window == Some(id)
    }

    /// Whether a game runs now.
    pub fn quick_running(&self) -> bool {
        self.quick.running.is_some()
    }

    /// Opens the Quick Access menu over everything, or closes it.
    fn toggle_quick(&mut self) -> Task<Message> {
        if let Some(id) = self.quick_window.take() {
            self.menu = None;
            self.quick_keyboard = None;
            self.hold = None;
            return Task::done(Message::RemoveWindow(id));
        }
        self.menu = Some(Menu::default());
        self.motion.focus_moved();
        let (id, open) = Message::layershell_open(quick_surface());
        self.quick_window = Some(id);
        Task::batch([open, self.read_quick()])
    }

    fn read_quick(&self) -> Task<Message> {
        if self.menu.is_none() {
            return Task::none();
        }
        let places = self.quick_places.clone();
        Task::perform(
            async move { Box::new(quick::read(places).await) },
            Message::QuickRead,
        )
    }

    /// A press while the Quick Access menu is open.
    fn quick_press(&mut self, press: Press) -> Task<Message> {
        let playing = self.quick_running();
        if let Some((keyboard, network)) = &mut self.quick_keyboard {
            let outcome = match press {
                Press::Move(direction) => {
                    keyboard.focus = keyboard.focus.moved(&Keyboard::rows(), direction);
                    return Task::none();
                }
                Press::Select => match keyboard.key(keyboard.focus) {
                    Some(key) => keyboard.press(key),
                    None => osk::Outcome::Typed,
                },
                Press::Options | Press::Sherlock | Press::Erase => {
                    keyboard.press(osk::Key::Backspace)
                }
                Press::Menu => osk::Outcome::Done,
                Press::Back => {
                    self.quick_keyboard = None;
                    return Task::none();
                }
                _ => osk::Outcome::Typed,
            };
            if outcome == osk::Outcome::Done {
                let (password, network) = (keyboard.text.clone(), network.clone());
                self.quick_keyboard = None;
                self.notice = Some(t::JOINING.get().to_owned());
                return Task::perform(quick::join(network, Some(password)), Message::Joined);
            }
            return Task::none();
        }
        let Some(menu) = &mut self.menu else {
            return Task::none();
        };
        let ask = match press {
            Press::Move(direction) => {
                let ask = menu.moved(direction, playing);
                self.motion.focus_moved();
                ask
            }
            Press::Select if self.hold.is_none() => menu.select(playing),
            Press::Back | Press::Menu => Ask::Close,
            _ => Ask::Nothing,
        };
        self.quick_ask(ask)
    }

    /// The pointer on a part of the menu: chosen, or its value moved (`up`).
    fn quick_at(&mut self, item: Item, up: Option<bool>) -> Task<Message> {
        let playing = self.quick_running();
        let Some(menu) = &mut self.menu else {
            return Task::none();
        };
        if let Some((row, column)) = menu
            .rows(playing)
            .iter()
            .enumerate()
            .find_map(|(r, line)| line.iter().position(|i| *i == item).map(|c| (r, c)))
        {
            menu.focus = Focus::at(row, column);
        }
        let ask = match up {
            Some(up) => menu.moved(
                if up {
                    Direction::Right
                } else {
                    Direction::Left
                },
                playing,
            ),
            // Held with the pointer: its own press and release.
            None if item == Item::Quit => Ask::Nothing,
            None => menu.select(playing),
        };
        self.quick_ask(ask)
    }

    /// Does what the menu asked.
    fn quick_ask(&mut self, ask: Ask) -> Task<Message> {
        let Some(menu) = &mut self.menu else {
            return Task::none();
        };
        let places = self.quick_places.clone();
        match ask {
            Ask::Nothing => Task::none(),
            Ask::Close => self.toggle_quick(),
            Ask::HoldQuit => {
                self.hold = Some(Instant::now());
                self.motion.now = Instant::now();
                Task::none()
            }
            Ask::Join(network, true) => {
                self.quick_keyboard = Some((Keyboard::new("", true), network));
                Task::none()
            }
            Ask::Join(network, false) => {
                self.notice = Some(t::JOINING.get().to_owned());
                Task::perform(quick::join(network, None), Message::Joined)
            }
            Ask::Screenshot => {
                let close = self.toggle_quick();
                let file = places.map(|p| p.runtime.join(quick::SCREENSHOT_FILE));
                let shot = Task::perform(
                    async move {
                        // The menu gone from the screen first.
                        std::thread::sleep(SCREENSHOT_DELAY);
                        match file {
                            Some(file) => std::fs::write(file, b"").map_err(|e| e.to_string()),
                            None => Err(String::from("XDG_RUNTIME_DIR")),
                        }
                    },
                    |result| match result {
                        Ok(()) => Message::Left,
                        Err(reason) => Message::Done(Err(reason)),
                    },
                );
                Task::batch([close, shot])
            }
            Ask::Discord => {
                let how = menu.status.discord;
                let command = places.as_ref().and_then(|p| quick::discord_command(p, how));
                let Some((program, args)) = command else {
                    self.notice = Some(t::NO_FLATPAK.get().to_owned());
                    return Task::none();
                };
                if how == quick::Discord::Absent {
                    // Installed from Flathub, then opened.
                    self.notice = Some(t::DISCORD_INSTALLING.get().to_owned());
                    return Task::perform(
                        async move {
                            let done = std::process::Command::new(&program)
                                .args(&args)
                                .stdin(std::process::Stdio::null())
                                .status()
                                .map_err(|e| e.to_string())?;
                            if done.success() {
                                Ok(())
                            } else {
                                Err(format!("flatpak {}", done.code().unwrap_or(-1)))
                            }
                        },
                        Message::QuickDone,
                    );
                }
                let close = self.toggle_quick();
                Task::batch([close, run(program, args)])
            }
            Ask::Terminal => {
                let Some(program) = places.as_ref().and_then(quick::terminal) else {
                    self.notice = Some(t::NO_TERMINAL.get().to_owned());
                    return Task::none();
                };
                let close = self.toggle_quick();
                Task::batch([close, run(program, Vec::new())])
            }
            Ask::Desktop => {
                let close = self.toggle_quick();
                Task::batch([close, self.desktop()])
            }
            change => {
                // Shown at once, made off the interface thread, then read again.
                match &change {
                    Ask::Volume(v) => {
                        if let Some(sound) = &mut menu.status.sound {
                            sound.volume = *v;
                            sound.muted = *v == 0;
                        }
                    }
                    Ask::Brightness(b) => menu.status.brightness = Some(*b),
                    Ask::Fps(f) => menu.status.fps = *f,
                    _ => {}
                }
                let status = menu.status.clone();
                Task::perform(quick::apply(change, status, places), Message::QuickDone)
            }
        }
    }

    /// Ends the game running, as Steam's « Arrêter » does.
    fn quit_game(&mut self) -> Task<Message> {
        let Some(id) = self.quick.running.clone() else {
            return self.toggle_quick();
        };
        let close = self.toggle_quick();
        let stop = self.change(id, t::QUITTING.get().to_owned(), None, |s, id| {
            s.stop(id).map(|()| t::DONE)
        });
        Task::batch([close, stop])
    }

    /// A press while the on-screen keyboard is open: the focus moves on its keys, A types,
    /// X or Y erases, Start validates, B closes it and keeps the text.
    fn keyboard_press(&mut self, press: Press) -> Task<Message> {
        let Some(keyboard) = &mut self.keyboard else {
            return Task::none();
        };
        let outcome = match press {
            Press::Move(direction) => {
                keyboard.focus = keyboard.focus.moved(&Keyboard::rows(), direction);
                self.focus = keyboard.focus;
                self.motion.focus_moved();
                return Task::none();
            }
            Press::Select => match keyboard.key(keyboard.focus) {
                Some(key) => keyboard.press(key),
                None => osk::Outcome::Typed,
            },
            Press::Options | Press::Sherlock | Press::Erase => keyboard.press(osk::Key::Backspace),
            Press::Menu => osk::Outcome::Done,
            Press::Back | Press::Home => osk::Outcome::Done,
            Press::Previous | Press::Next => osk::Outcome::Typed,
        };
        self.focus = keyboard.focus;
        self.search = keyboard.text.trim().to_owned();
        if outcome == osk::Outcome::Done {
            self.keyboard = None;
            let tab = Screen::Tab(Tab::Library);
            return if self.screen == tab {
                self.focus = Focus::at(self.grid_start(), 0).clamp(&self.rows());
                self.focus_changed()
            } else {
                self.show(tab)
            };
        }
        Task::none()
    }

    fn confirm(&mut self) -> Task<Message> {
        if self.sheet == Some(Sheet::Sherlock)
            && let Some(Target::Fix(i)) = self.focused()
        {
            return self.apply_fix(i);
        }
        let (Screen::Game(id), Some(sheet)) = (self.screen.clone(), self.sheet) else {
            return Task::none();
        };
        self.sheet = None;
        match sheet {
            Sheet::Uninstall => {
                let shown = self.show(Screen::Tab(self.last_tab));
                let change = self.change(id, t::UNINSTALLING.get().to_owned(), None, |s, id| {
                    s.uninstall(id).map(|()| t::DONE)
                });
                Task::batch([shown, change])
            }
            Sheet::Repair => {
                let stamp = stamp();
                self.change(id, t::WORKING.get().to_owned(), None, move |s, id| {
                    s.repair_prefix(id, &stamp).map(|()| t::DONE)
                })
            }
            _ => Task::none(),
        }
    }

    fn library_chosen(&mut self, index: usize) -> Task<Message> {
        let (Screen::Game(id), Some(sheet)) = (self.screen.clone(), self.sheet) else {
            return Task::none();
        };
        let Some(library) = self.full.libraries.get(index).map(|l| l.path.clone()) else {
            return Task::none();
        };
        self.sheet = None;
        match sheet {
            Sheet::Install => {
                if !self.quick.downloads.is_empty() || self.busy.is_some() || self.paused {
                    self.queue.push_back((id, library));
                    self.notice = Some(t::QUEUED.get().to_owned());
                    Task::none()
                } else {
                    self.install_now(id, library)
                }
            }
            Sheet::Move => {
                let total = self.game(&id).and_then(|g| g.size).unwrap_or(0);
                let done = Arc::new(AtomicU64::new(0));
                let seen = done.clone();
                self.change(
                    id,
                    t::MOVE.get().to_owned(),
                    Some((done, total)),
                    move |s, id| {
                        s.relocate(id, &library, &mut |bytes| {
                            seen.store(bytes, Ordering::Relaxed)
                        })
                        .map(|()| t::DONE)
                    },
                )
            }
            _ => Task::none(),
        }
    }

    /// Asks the source of `id` to install it in `library`.
    fn install_now(&mut self, id: Id, library: PathBuf) -> Task<Message> {
        self.change(id, t::STEAM_RESTART.get().to_owned(), None, move |s, id| {
            s.install_game(id, &library).map(|()| t::QUEUED)
        })
    }

    /// « Jouer »: « Prêt à jouer » first; a sheet says what it found, the game starts at once
    /// otherwise.
    fn play(&mut self, id: Id) -> Task<Message> {
        self.warnings = self.ready(&id);
        if self.warnings.is_empty() {
            return self.launch(id);
        }
        let shown = if self.screen == Screen::Game(id.clone()) {
            Task::none()
        } else {
            self.show(Screen::Game(id))
        };
        self.open_sheet(Sheet::Ready);
        shown
    }

    /// What could go wrong if `id` started now: little room left where it saves, a dedicated
    /// card without its driver, files to verify.
    pub fn ready(&self, id: &Id) -> Vec<Warning> {
        let mut found = Vec::new();
        let library = self.source(id).and_then(|s| s.library_of(id));
        if let Some(space) = library
            .and_then(|l| self.full.libraries.iter().find(|x| x.path == l))
            .and_then(|l| l.space)
            && space.free < look::READY_SPACE
        {
            found.push(Warning::Space(space.free));
        }
        if self.cards.1.is_some() && !self.dedicated {
            found.push(Warning::Driver);
        }
        if self
            .progress(id)
            .is_some_and(|p| p.status == Status::Damaged)
        {
            found.push(Warning::Damaged);
        }
        found
    }

    /// Asks Sherlock why `id` fails: its page, the sheet, the diagnosis off the interface
    /// thread. Nothing is changed without the user's choice of a fix.
    fn ask_sherlock(&mut self, id: Id) -> Task<Message> {
        let shown = if self.screen == Screen::Game(id.clone()) {
            Task::none()
        } else {
            self.show(Screen::Game(id.clone()))
        };
        self.diagnosis = Some((id.clone(), None, Instant::now()));
        self.motion.now = Instant::now();
        self.open_sheet(Sheet::Sherlock);
        let Some(places) = self.places.clone() else {
            return shown;
        };
        let sources = self.sources.clone();
        let diagnose = Task::perform(
            async move {
                let found = match source::source_of(&sources, &id) {
                    Some(source) => games::compat::diagnose(source, &id, &places),
                    None => games::compat::judge(&games::compat::Facts::default()),
                };
                (id, Box::new(found))
            },
            |(id, found)| Message::Diagnosed(id, found),
        );
        Task::batch([shown, diagnose])
    }

    /// Applies the fix chosen in Sherlock's sheet, then asks again.
    fn apply_fix(&mut self, index: usize) -> Task<Message> {
        let Some((id, Some(found), _)) = self.diagnosis.clone() else {
            return Task::none();
        };
        let (Some(fix), Some(places)) = (found.steps.get(index).cloned(), self.places.clone())
        else {
            return Task::none();
        };
        let label = sherlock_ui::games_compat::fix(fix.key())
            .map_or_else(|| t::WORKING.get().to_owned(), |t| t.get().to_owned());
        self.sheet = None;
        self.diagnosis = None;
        self.change(id, label, None, move |source, id| {
            games::compat::apply(source, id, &fix, &places).map(|()| t::FIXED)
        })
    }

    /// The launchers of the session that open their own interface: their key and name.
    pub fn launchers(&self) -> Vec<(&'static str, &'static str)> {
        self.sources
            .iter()
            .filter(|s| s.launcher().is_some())
            .map(|s| (s.key(), s.name()))
            .collect()
    }

    /// Opens a launcher as it is, in our frame: Steam's windows show while the user has it
    /// open himself (ADR 0062, amended by lot J-32).
    fn open_launcher(&mut self, key: &str, launch: Option<source::Launch>) -> Task<Message> {
        let Some(launch) = launch else {
            return Task::none();
        };
        if key == games::source::steam::KEY {
            steam_shown(true);
        }
        run(launch.program, launch.args)
    }

    fn launch(&mut self, id: Id) -> Task<Message> {
        // A direct « Jouer »: Steam's windows hidden again.
        steam_shown(false);
        let Some(source) = self.source(&id) else {
            return Task::none();
        };
        let launch = source.launch(&id);
        self.starting = Some((id.clone(), Instant::now()));
        let documents = self.documents.clone();
        let sources = self.sources.clone();
        Task::perform(
            async move {
                let source = source::source_of(&sources, &id).ok_or("")?;
                // The prefix's Documents are the user's before the game reads them.
                if let Err(error) = source.before_launch(&id, &documents) {
                    tracing::warn!(%error, game = id.as_str(), "not ready before the launch");
                }
                let launch = launch.map_err(|e| e.to_string())?;
                spawn(&launch).map(|()| t::STARTING)
            },
            |result: Result<Tr, String>| match result {
                Ok(_) => Message::Tick(Instant::now()),
                Err(reason) => Message::Done(Err(reason)),
            },
        )
    }

    fn desktop(&mut self) -> Task<Message> {
        if !self.session {
            return iced::exit();
        }
        let program = std::env::var_os("SHERLOCKOS_BIN")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/lib/sherlockos"))
            .join("sherlockos-mode");
        match std::process::Command::new(&program).arg("desktop").spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || child.wait());
            }
            Err(error) => {
                tracing::warn!(%error, ?program, "cannot go back to the desktop");
                self.notice = Some(sherlock_ui::t!("games-failed", reason = error.to_string()));
            }
        }
        Task::none()
    }

    /// Runs `call` on every source that `which` keeps, off the interface thread.
    fn on_sources(
        &mut self,
        _label: &str,
        which: fn(&dyn Source) -> bool,
        call: fn(&dyn Source) -> Result<(), source::Error>,
        said: Tr,
    ) -> Task<Message> {
        if self.busy.is_some() {
            self.notice = Some(t::WORKING.get().to_owned());
            return Task::none();
        }
        self.busy = Some(Busy {
            label: t::WORKING.get().to_owned(),
            bytes: None,
        });
        let sources = self.sources.clone();
        Task::perform(
            async move {
                for source in sources.iter().filter(|s| which(s.as_ref())) {
                    call(source.as_ref()).map_err(|e| e.to_string())?;
                }
                Ok(said)
            },
            Message::Done,
        )
    }

    /// Runs a change of `id`'s source off the interface thread, shown under way.
    fn change(
        &mut self,
        id: Id,
        label: String,
        bytes: Option<(Arc<AtomicU64>, u64)>,
        call: impl FnOnce(&dyn Source, &Id) -> Result<Tr, source::Error> + Send + 'static,
    ) -> Task<Message> {
        if self.busy.is_some() {
            self.notice = Some(t::WORKING.get().to_owned());
            return Task::none();
        }
        self.busy = Some(Busy { label, bytes });
        let sources = self.sources.clone();
        Task::perform(
            async move {
                let source = source::source_of(&sources, &id).ok_or_else(|| format!("{id}"))?;
                call(source, &id).map_err(|e| e.to_string())
            },
            Message::Done,
        )
    }

    /// Decodes a picture of `id` off the interface thread, once.
    fn picture(&mut self, id: &Id, kind: Picture) -> Task<Message> {
        let key = (id.clone(), kind);
        if self.asked.contains(&key) {
            return Task::none();
        }
        self.asked.insert(key);
        let art = match kind {
            Picture::Cover => Art::Portrait,
            Picture::Hero | Picture::Backdrop => Art::Hero,
            Picture::Logo => Art::Logo,
        };
        let path = self.source(id).and_then(|s| {
            s.art(id, art).or_else(|| {
                (kind == Picture::Backdrop)
                    .then(|| s.art(id, Art::Header))
                    .flatten()
            })
        });
        let Some(path) = path else {
            return Task::none();
        };
        let id = id.clone();
        Task::perform(
            async move {
                match kind {
                    Picture::Backdrop => crate::picture::backdrop(&path),
                    Picture::Hero => crate::picture::decode(&path, look::HERO_PIXELS),
                    Picture::Logo => crate::picture::decode(&path, look::LOGO_PIXELS),
                    Picture::Cover => crate::picture::decode(&path, look::COVER_PIXELS),
                }
            },
            move |handle| Message::Picture(id, kind, handle),
        )
    }

    /// `pic` cropped to fill a `width` by `height` box, made once per size.
    pub fn fitted(
        &self,
        pic: &crate::picture::Pic,
        width: f32,
        height: f32,
        radius: f32,
    ) -> iced::widget::image::Handle {
        let key = (
            pic.key(),
            width.round() as u32,
            height.round() as u32 * 64 + radius.round() as u32,
        );
        let mut crops = self.crops.borrow_mut();
        if crops.len() > look::CROPS_KEPT {
            crops.clear();
        }
        crops
            .entry(key)
            .or_insert_with(|| pic.cropped(width, height, radius))
            .clone()
    }

    pub fn handle(&self, id: &Id, kind: Picture) -> Option<&crate::picture::Pic> {
        self.pictures.get(&(id.clone(), kind))
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let tick =
            if self.sources.is_empty() && self.onboarding.is_none() && self.connecting.is_none() {
                Subscription::none()
            } else {
                Subscription::run(ticks).map(Message::Tick)
            };
        let diagnosing = self.diagnosis.as_ref().is_some_and(|(_, found, since)| {
            found.is_none() || since.elapsed() < look::STEPS_SHOWN
        });
        let glowing = self
            .connected
            .is_some_and(|(_, at)| at.elapsed() < look::CONNECTED_GLOW);
        let frames = if self.motion.moving(!self.loaded)
            || self.hold.is_some()
            || diagnosing
            || glowing
            || self.connecting.is_some()
        {
            window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        };
        let keys = event::listen_with(|event, status, id| match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. })
                if status == event::Status::Ignored =>
            {
                use keyboard::key::Named;
                let press = match key.as_ref() {
                    keyboard::Key::Named(Named::ArrowUp) => Press::Move(Direction::Up),
                    keyboard::Key::Named(Named::ArrowDown) => Press::Move(Direction::Down),
                    keyboard::Key::Named(Named::ArrowLeft) => Press::Move(Direction::Left),
                    keyboard::Key::Named(Named::ArrowRight) => Press::Move(Direction::Right),
                    keyboard::Key::Named(Named::Enter | Named::Space) => Press::Select,
                    keyboard::Key::Named(Named::Escape) => Press::Back,
                    keyboard::Key::Named(Named::Backspace) => Press::Erase,
                    keyboard::Key::Named(Named::ContextMenu) => Press::Options,
                    keyboard::Key::Named(Named::PageUp) => Press::Previous,
                    keyboard::Key::Named(Named::PageDown) => Press::Next,
                    keyboard::Key::Character(c) => return Some(Message::Typed(c.to_string())),
                    _ => return None,
                };
                Some(Message::Key(press))
            }
            Event::Keyboard(keyboard::Event::KeyReleased { key, .. }) => match key.as_ref() {
                keyboard::Key::Named(keyboard::key::Named::Enter | keyboard::key::Named::Space) => {
                    Some(Message::Released(Press::Select))
                }
                _ => None,
            },
            Event::Window(window::Event::Resized(size)) => Some(Message::Resized(size)),
            Event::Window(window::Event::Closed) => Some(Message::Closed(id)),
            _ => None,
        });
        let service = match &self.service {
            Some(inbox) => Subscription::run_with(inbox.clone(), launcher::service::Inbox::stream)
                .map(Message::Service),
            None => Subscription::none(),
        };
        Subscription::batch([
            tick,
            service,
            frames,
            keys,
            Subscription::run(pad::events).map(Message::Pad),
        ])
    }

    /// The bytes per second and the seconds left of a download.
    pub fn rate(&self, id: &Id) -> Option<(f64, Option<u64>)> {
        let rate = self.rates.get(id)?;
        let progress = self.progress(id)?;
        let left = (rate.speed > 1.0)
            .then(|| (progress.total.saturating_sub(progress.done) as f64 / rate.speed) as u64);
        Some((rate.speed, left))
    }
}

/// The first cover shown of a shelf of `count` covers, `shown` at once, `focus` focused: the
/// focused one is kept away from the right edge, one cover before it peeking.
pub fn first_shown(focus: usize, count: usize, shown: usize) -> usize {
    if count <= shown {
        return 0;
    }
    let keep = shown.saturating_sub(2);
    focus.saturating_sub(keep).min(count - shown)
}

/// The sources of the session, each configured with `variables` (the dedicated card's, the
/// frame limit's).
fn discover(places: Option<&source::Places>, variables: &[(String, String)]) -> Sources {
    let settings = source::Settings {
        offload: variables.to_vec(),
        prepare: sherlock_ui::gpu::for_child,
    };
    let mut found = places.map(source::discover).unwrap_or_default();
    for source in &mut found {
        source.configure(&settings);
    }
    Arc::new(found)
}

/// The last played first, then by name.
fn sort(games: &mut [Listed]) {
    let played = |g: &Listed| match g.last_played {
        Some(source::LastPlayed::Seconds(s)) => s,
        Some(source::LastPlayed::Text(_)) => 1,
        None => 0,
    };
    games.sort_by(|a, b| {
        played(b)
            .cmp(&played(a))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

/// Starts a game's launcher, in a process group of its own, reaped on a thread.
fn spawn(launch: &source::Launch) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let mut command = std::process::Command::new(&launch.program);
    command
        .args(&launch.args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    sherlock_ui::gpu::for_child(&mut command);
    let mut child = command
        .process_group(0)
        .spawn()
        .map_err(|e| e.to_string())?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// An instant every `QUICK`, on a thread that ends once nobody listens.
fn ticks() -> impl iced::futures::Stream<Item = Instant> + use<> {
    let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
    let started = std::thread::Builder::new()
        .name("games-ticks".into())
        .spawn(move || {
            while !sender.is_closed() {
                std::thread::sleep(QUICK);
                if sender.unbounded_send(Instant::now()).is_err() {
                    return;
                }
            }
        });
    if let Err(error) = started {
        tracing::warn!(%error, "the library will not be read again");
    }
    receiver
}

/// The file that lets the compositor show Steam's own interface, opened by the user.
const STEAM_SHOWN: &str = "sherlockos-steam-shown";

/// Creates or removes it.
fn steam_shown(shown: bool) {
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else {
        return;
    };
    let path = PathBuf::from(dir).join(STEAM_SHOWN);
    let done = if shown {
        std::fs::write(&path, b"")
    } else {
        std::fs::remove_file(&path)
    };
    if let Err(error) = done
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "the mark of Steam shown is not changed");
    }
}

/// Creates or removes the file that lets the compositor show Steam's sign-in window.
fn sign_in_mark(shown: bool) {
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else {
        return;
    };
    let path = PathBuf::from(dir).join(SIGN_IN_MARK);
    let done = if shown {
        std::fs::write(&path, b"")
    } else {
        std::fs::remove_file(&path)
    };
    if let Err(error) = done
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "the sign-in mark is not changed");
    }
}

/// Today as `20261204-2146`, for a prefix put aside.
fn stamp() -> String {
    let now = appearance_config::epoch_now();
    match appearance_config::local(now) {
        Ok(tm) => format!(
            "{:04}{:02}{:02}-{:02}{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min
        ),
        Err(_) => now.to_string(),
    }
}

pub(crate) mod steps;
#[cfg(test)]
pub(crate) mod tests;
