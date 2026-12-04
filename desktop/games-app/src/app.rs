//! The Games interface's state (ADR 0062, lot J-24): Steam's library read from its files, the
//! screen shown and where the controller's focus is, and every change to Steam run off the
//! interface thread with the client stopped around it.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use games::client::{Address, Client};
use games::steam::{Art, Game, Library, Status, Steam};
use games::{documents, ops, proton};
use iced::widget::image::Handle;
use iced::{Event, Subscription, Task, event, keyboard, window};
use sherlock_ui::games::text as t;
use sherlock_ui::i18n::Tr;

use crate::focus::{Direction, Focus, Rows};
use crate::pad::{self, Press};

/// How often the manifests are read again, and the whole library.
const QUICK: Duration = Duration::from_secs(1);
const FULL: Duration = Duration::from_secs(60);
/// How long a game may take to show up as running before the interface gives up waiting.
const START_TIMEOUT: Duration = Duration::from_secs(90);
/// A keyboard arrow this soon after the same move of a controller is Steam's copy of it (its
/// desktop configuration turns the cross into arrows): left out.
const ECHO: Duration = Duration::from_millis(150);
/// The file that lets the compositor show Steam's sign-in window (ADR 0062).
const SIGN_IN_MARK: &str = "sherlockos-steam-signin";

/// The sections of the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Library,
    Recent,
    Downloads,
}

impl Section {
    pub const ALL: [Self; 3] = [Self::Library, Self::Recent, Self::Downloads];

    pub fn label(self) -> Tr {
        match self {
            Self::Library => t::LIBRARY,
            Self::Recent => t::RECENT,
            Self::Downloads => t::DOWNLOADS,
        }
    }
}

/// What is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// Steam's client is not installed.
    NoSteam,
    /// No account signed in yet.
    SignIn,
    Home(Section),
    Game(u32),
}

/// A sheet over a game's page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    Install,
    Move,
    Proton,
    Repair,
    Uninstall,
}

/// What a part of the screen does when chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Desktop,
    Section(Section),
    Open(u32),
    Play(u32),
    /// A library chosen in the install or move sheet, by its index.
    Library(usize),
    Pause,
    Continue,
    CancelDownload(u32),
    Verify(u32),
    Sheet(Sheet),
    Tool(Option<String>),
    Confirm,
    Back,
    SignIn,
}

/// A change to Steam under way.
#[derive(Debug, Clone)]
pub struct Busy {
    pub label: String,
    /// Bytes done and in all, for a move.
    pub bytes: Option<(Arc<AtomicU64>, u64)>,
}

/// The whole library, read now and then.
#[derive(Debug, Clone, Default)]
pub struct Full {
    pub games: Vec<Game>,
    pub libraries: Vec<Library>,
    pub tools: Vec<proton::Tool>,
    pub signed_in: bool,
}

/// What is read every second.
#[derive(Debug, Clone, Default)]
pub struct Quick {
    pub manifests: Vec<games::steam::Manifest>,
    pub running: Option<u32>,
    pub signed_in: bool,
}

/// The speed of a download, from the bytes seen a moment ago.
#[derive(Debug, Clone, Copy)]
pub struct Rate {
    seen: (Instant, u64),
    /// Bytes per second, smoothed.
    pub speed: f64,
}

#[iced_exwlshell::to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    Loaded(Box<Full>),
    Refreshed(Box<Quick>),
    Tick(Instant),
    Press(Press),
    Key(Press),
    Activate(Target),
    Picture(u32, Art, Option<Handle>),
    /// A change to Steam ended: what to say.
    Done(Result<Tr, String>),
    /// The machine made ready for a game (J-25), and put back.
    Entered(crate::surroundings::Kept),
    Left,
    Closed(window::Id),
}

pub struct App {
    pub steam: Option<Steam>,
    client: Option<Client>,
    pub full: Full,
    pub quick: Quick,
    pub screen: Screen,
    pub sheet: Option<Sheet>,
    pub focus: Focus,
    /// The focus of the home screen, given back when a page closes.
    home_focus: Focus,
    pub covers: HashMap<u32, Handle>,
    pub heroes: HashMap<u32, Handle>,
    pub busy: Option<Busy>,
    pub notice: Option<String>,
    /// Installs waiting for the one Steam downloads: the game and its library.
    pub queue: VecDeque<(u32, PathBuf)>,
    /// The client stopped by « Mettre en pause ».
    pub paused: bool,
    pub rates: HashMap<u32, Rate>,
    /// A game asked to start, since when.
    pub starting: Option<(u32, Instant)>,
    /// What was changed for the game running, to be put back when it ends.
    pub kept: Option<crate::surroundings::Kept>,
    /// The dedicated card's name for the chips, if the machine has one.
    pub dedicated: bool,
    /// A controller was seen.
    pub controller: bool,
    last_pad: Option<(Press, Instant)>,
    last_full: Instant,
    pub documents: PathBuf,
    window: Option<window::Id>,
    /// Started by the session of the game mode: « Bureau » switches the session.
    session: bool,
}

impl App {
    pub fn new(session: bool) -> (Self, Task<Message>) {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        let steam = Steam::find(&home);
        let offload = crate::offload::variables(std::path::Path::new("/sys/class/drm"));
        let client = steam.clone().map(|s| Client {
            prepare: sherlock_ui::gpu::for_child,
            ..Client::new(s, offload.clone())
        });
        let app = Self {
            screen: if steam.is_some() {
                Screen::Home(Section::Library)
            } else {
                Screen::NoSteam
            },
            steam,
            client,
            full: Full::default(),
            quick: Quick::default(),
            sheet: None,
            focus: Focus::at(1, 0),
            home_focus: Focus::at(1, 0),
            covers: HashMap::new(),
            heroes: HashMap::new(),
            busy: None,
            notice: None,
            queue: VecDeque::new(),
            paused: false,
            rates: HashMap::new(),
            starting: None,
            kept: None,
            dedicated: !offload.is_empty(),
            controller: false,
            last_pad: None,
            last_full: Instant::now(),
            documents: documents::folder(&home, &config),
            window: None,
            session,
        };
        let load = app.load();
        (app, load)
    }

    pub fn open_window(
        &mut self,
        settings: iced_exwlshell::actions::IcedXdgWindowSettings,
    ) -> Task<Message> {
        let (id, open) = Message::base_window_open(settings);
        self.window = Some(id);
        Task::batch([open, window::maximize(id, true)])
    }

    fn load(&self) -> Task<Message> {
        let Some(steam) = self.steam.clone() else {
            return Task::none();
        };
        Task::perform(
            async move {
                Box::new(Full {
                    games: steam.games(),
                    libraries: steam.libraries(),
                    tools: proton::tools(&steam),
                    signed_in: steam.signed_in(),
                })
            },
            Message::Loaded,
        )
    }

    fn refresh(&self) -> Task<Message> {
        let Some(steam) = self.steam.clone() else {
            return Task::none();
        };
        Task::perform(
            async move {
                Box::new(Quick {
                    manifests: steam.manifests(),
                    running: steam.running(),
                    signed_in: steam.signed_in(),
                })
            },
            Message::Refreshed,
        )
    }

    /// The game of `appid`, as last read.
    pub fn game(&self, appid: u32) -> Option<&Game> {
        self.full.games.iter().find(|g| g.appid == appid)
    }

    /// The manifest of a game, as read a second ago.
    pub fn manifest(&self, appid: u32) -> Option<&games::steam::Manifest> {
        self.quick
            .manifests
            .iter()
            .find(|m| m.appid == appid)
            .or_else(|| self.game(appid).and_then(|g| g.manifest.as_ref()))
    }

    /// The games a section shows.
    pub fn shown(&self, section: Section) -> Vec<&Game> {
        let games = self.full.games.iter();
        match section {
            Section::Library => games.collect(),
            Section::Recent => games.filter(|g| g.last_played > 0).take(12).collect(),
            Section::Downloads => games
                .filter(|g| {
                    self.queue.iter().any(|(id, _)| *id == g.appid)
                        || self
                            .manifest(g.appid)
                            .is_some_and(|m| m.status() != Status::Installed)
                })
                .collect(),
        }
    }

    /// The game of « Reprendre »: the last played that is installed.
    pub fn hero(&self) -> Option<&Game> {
        self.full.games.iter().find(|g| {
            g.last_played > 0
                && self
                    .manifest(g.appid)
                    .is_some_and(|m| m.status() == Status::Installed)
        })
    }

    /// The parts of the screen, in rows, as the view draws them.
    pub fn targets(&self) -> Vec<Vec<Target>> {
        if let (Screen::Game(appid), Some(sheet)) = (self.screen, self.sheet) {
            return self.sheet_targets(appid, sheet);
        }
        match self.screen {
            Screen::NoSteam => vec![vec![Target::Desktop]],
            Screen::SignIn => vec![vec![Target::Desktop], vec![Target::SignIn]],
            Screen::Home(section) => {
                let mut rows = vec![
                    std::iter::once(Target::Desktop)
                        .chain(Section::ALL.into_iter().map(Target::Section))
                        .collect(),
                ];
                if section != Section::Downloads
                    && let Some(hero) = self.hero()
                {
                    rows.push(vec![Target::Play(hero.appid), Target::Open(hero.appid)]);
                } else {
                    rows.push(Vec::new());
                }
                let shown = self.shown(section);
                for line in shown.chunks(sherlock_ui::games::COLUMNS) {
                    rows.push(line.iter().map(|g| Target::Open(g.appid)).collect());
                }
                rows
            }
            Screen::Game(appid) => self.game_targets(appid),
        }
    }

    fn game_targets(&self, appid: u32) -> Vec<Vec<Target>> {
        let mut main = Vec::new();
        let mut more = Vec::new();
        match self.manifest(appid).map(|m| m.status()) {
            None if self.queue.iter().any(|(id, _)| *id == appid) => {
                main.push(Target::CancelDownload(appid));
            }
            None => main.push(Target::Sheet(Sheet::Install)),
            Some(Status::Installed) => {
                main.push(Target::Play(appid));
                more.extend([
                    Target::Verify(appid),
                    Target::Sheet(Sheet::Move),
                    Target::Sheet(Sheet::Proton),
                    Target::Sheet(Sheet::Repair),
                    Target::Sheet(Sheet::Uninstall),
                ]);
            }
            Some(Status::Damaged) => {
                main.push(Target::Verify(appid));
                more.push(Target::Sheet(Sheet::Uninstall));
            }
            Some(Status::Validating | Status::Uninstalling) => {}
            Some(Status::Downloading | Status::Queued | Status::Paused) => {
                main.push(if self.paused {
                    Target::Continue
                } else {
                    Target::Pause
                });
                main.push(Target::CancelDownload(appid));
            }
        }
        vec![vec![Target::Back], main, more]
    }

    fn sheet_targets(&self, appid: u32, sheet: Sheet) -> Vec<Vec<Target>> {
        let mut rows: Vec<Vec<Target>> = match sheet {
            Sheet::Install => (0..self.full.libraries.len())
                .map(|i| vec![Target::Library(i)])
                .collect(),
            Sheet::Move => {
                let here = self.manifest(appid).map(|m| m.library.clone());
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
        };
        rows.push(vec![Target::Back]);
        rows
    }

    fn rows(&self) -> Rows {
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

    fn show(&mut self, screen: Screen) {
        if let Screen::Home(_) = self.screen {
            self.home_focus = self.focus;
        }
        self.screen = screen;
        self.sheet = None;
        self.focus = match screen {
            Screen::Home(_) => self.home_focus,
            Screen::Game(_) => Focus::at(1, 0),
            _ => Focus::at(1, 0),
        }
        .clamp(&self.rows());
    }

    fn open_sheet(&mut self, sheet: Sheet) {
        self.sheet = Some(sheet);
        self.focus = Focus::at(0, 0).clamp(&self.rows());
    }

    fn back(&mut self) {
        if self.sheet.take().is_some() {
            self.focus = Focus::at(1, 0).clamp(&self.rows());
        } else if let Screen::Game(_) = self.screen {
            self.show(Screen::Home(Section::Library));
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(full) => {
                self.last_full = Instant::now();
                let wanted: Vec<u32> = full
                    .games
                    .iter()
                    .map(|g| g.appid)
                    .filter(|id| !self.covers.contains_key(id))
                    .collect();
                if !full.signed_in && self.screen != Screen::NoSteam {
                    self.screen = Screen::SignIn;
                    self.focus = Focus::at(1, 0);
                }
                self.full = *full;
                self.focus = self.focus.clamp(&self.rows());
                let mut tasks: Vec<Task<Message>> = wanted
                    .into_iter()
                    .map(|id| self.picture(id, Art::Portrait))
                    .collect();
                if let Some(hero) = self.hero().map(|g| g.appid) {
                    tasks.push(self.picture(hero, Art::Hero));
                }
                if self.session && self.full.signed_in {
                    tasks.push(self.client_call(
                        |client| client.start().map(|()| t::DONE).map_err(|e| e.to_string()),
                        false,
                    ));
                }
                return Task::batch(tasks);
            }
            Message::Refreshed(quick) => return self.refreshed(*quick),
            Message::Tick(now) => {
                if let Some((_, since)) = self.starting
                    && now.duration_since(since) > START_TIMEOUT
                {
                    self.starting = None;
                }
                if now.duration_since(self.last_full) > FULL {
                    self.last_full = now;
                    return Task::batch([self.load(), self.refresh()]);
                }
                return self.refresh();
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
            Message::Picture(appid, Art::Hero, Some(handle)) => {
                self.heroes.insert(appid, handle);
            }
            Message::Picture(appid, _, Some(handle)) => {
                self.covers.insert(appid, handle);
            }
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
            Message::Closed(id) if Some(id) == self.window => return iced::exit(),
            _ => {}
        }
        Task::none()
    }

    fn refreshed(&mut self, quick: Quick) -> Task<Message> {
        let now = Instant::now();
        for manifest in &quick.manifests {
            let Some((done, _)) = manifest.progress() else {
                self.rates.remove(&manifest.appid);
                continue;
            };
            let rate = self.rates.entry(manifest.appid).or_insert(Rate {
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
            .manifests
            .iter()
            .any(|m| self.game(m.appid).is_none_or(|g| g.manifest.is_none()));
        let signed_in_now = quick.signed_in && !self.quick.signed_in;
        let mut tasks = Vec::new();
        match (self.quick.running, quick.running) {
            (None, Some(appid)) => {
                tracing::info!(appid, "a game started");
                tasks.push(Task::perform(
                    async { crate::surroundings::enter() },
                    Message::Entered,
                ));
            }
            (Some(appid), None) => {
                tracing::info!(appid, "the game ended");
                if let Some(kept) = self.kept.take() {
                    tasks.push(Task::perform(
                        async move { crate::surroundings::leave(kept) },
                        |()| Message::Left,
                    ));
                }
            }
            _ => {}
        }
        if let Some((appid, _)) = self.starting
            && quick.running == Some(appid)
        {
            self.starting = None;
        }
        self.quick = quick;
        if self.screen == Screen::SignIn && self.quick.signed_in {
            sign_in_mark(false);
            self.show(Screen::Home(Section::Library));
        }
        if new_game || signed_in_now {
            tasks.push(self.load());
        }
        // The next install of the queue, once Steam downloads nothing.
        let downloading = self.quick.manifests.iter().any(|m| {
            matches!(
                m.status(),
                Status::Downloading | Status::Queued | Status::Paused
            )
        });
        if !downloading
            && !self.paused
            && self.busy.is_none()
            && let Some((appid, library)) = self.queue.pop_front()
        {
            tasks.push(self.install_now(appid, library));
        }
        self.focus = self.focus.clamp(&self.rows());
        Task::batch(tasks)
    }

    fn press(&mut self, press: Press) -> Task<Message> {
        match press {
            Press::Move(direction) => {
                self.focus = self.focus.moved(&self.rows(), direction);
            }
            Press::Select => {
                if let Some(target) = self.focused() {
                    return self.activate(target);
                }
            }
            Press::Back => self.back(),
            Press::Options => {
                if let Some(Target::Open(appid) | Target::Play(appid)) = self.focused() {
                    self.show(Screen::Game(appid));
                }
            }
            Press::Previous | Press::Next => {
                if let Screen::Home(section) = self.screen {
                    let i = Section::ALL.iter().position(|s| *s == section).unwrap_or(0);
                    let next = match press {
                        Press::Next => (i + 1).min(Section::ALL.len() - 1),
                        _ => i.saturating_sub(1),
                    };
                    self.screen = Screen::Home(Section::ALL[next]);
                    self.focus = Focus::at(0, next + 1);
                }
            }
            Press::Home => self.show(Screen::Home(Section::Library)),
        }
        Task::none()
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
            Target::Section(section) => {
                self.screen = Screen::Home(section);
                self.focus = self.focus.clamp(&self.rows());
            }
            Target::Open(appid) => {
                self.show(Screen::Game(appid));
                if !self.heroes.contains_key(&appid) {
                    return self.picture(appid, Art::Hero);
                }
            }
            Target::Play(appid) => return self.play(appid),
            Target::Sheet(sheet) => self.open_sheet(sheet),
            Target::Library(index) => return self.library_chosen(index),
            Target::Pause => {
                self.paused = true;
                return self.client_call(
                    |client| client.stop().map(|()| t::PAUSED).map_err(|e| e.to_string()),
                    true,
                );
            }
            Target::Continue => {
                self.paused = false;
                return self.client_call(
                    |client| client.start().map(|()| t::DONE).map_err(|e| e.to_string()),
                    true,
                );
            }
            Target::CancelDownload(appid) => {
                self.queue.retain(|(id, _)| *id != appid);
                if let Some(manifest) = self.manifest(appid).cloned() {
                    return self.with_client_stopped(t::CANCEL.get().to_owned(), move || {
                        ops::uninstall(&manifest).map_err(|e| e.to_string())?;
                        Ok(t::DONE)
                    });
                }
            }
            Target::Verify(appid) => {
                return self.client_call(
                    move |client| {
                        client
                            .open(Address::Validate(appid))
                            .map(|()| t::VALIDATING)
                            .map_err(|e| e.to_string())
                    },
                    false,
                );
            }
            Target::Tool(tool) => {
                let (Screen::Game(appid), Some(steam)) = (self.screen, self.steam.clone()) else {
                    return Task::none();
                };
                self.sheet = None;
                let config = proton::config_file(&steam);
                return self.with_client_stopped(t::STEAM_RESTART.get().to_owned(), move || {
                    ops::choose_tool(&config, appid, tool.as_deref()).map_err(|e| e.to_string())?;
                    Ok(t::DONE)
                });
            }
            Target::Confirm => return self.confirm(),
            Target::Back => self.back(),
            Target::SignIn => {
                sign_in_mark(true);
                return self.client_call(
                    |client| {
                        client
                            .start()
                            .map(|()| t::SIGN_IN)
                            .map_err(|e| e.to_string())
                    },
                    false,
                );
            }
        }
        Task::none()
    }

    fn confirm(&mut self) -> Task<Message> {
        let (Screen::Game(appid), Some(sheet)) = (self.screen, self.sheet) else {
            return Task::none();
        };
        let Some(manifest) = self.manifest(appid).cloned() else {
            return Task::none();
        };
        self.sheet = None;
        match sheet {
            Sheet::Uninstall => {
                self.show(Screen::Home(Section::Library));
                self.with_client_stopped(t::UNINSTALLING.get().to_owned(), move || {
                    ops::uninstall(&manifest).map_err(|e| e.to_string())?;
                    Ok(t::DONE)
                })
            }
            Sheet::Repair => {
                let stamp = stamp();
                self.with_client_stopped(t::WORKING.get().to_owned(), move || {
                    ops::repair_prefix(&manifest.library, appid, &stamp)
                        .map_err(|e| e.to_string())?;
                    Ok(t::DONE)
                })
            }
            _ => Task::none(),
        }
    }

    fn library_chosen(&mut self, index: usize) -> Task<Message> {
        let (Screen::Game(appid), Some(sheet)) = (self.screen, self.sheet) else {
            return Task::none();
        };
        let Some(library) = self.full.libraries.get(index).map(|l| l.path.clone()) else {
            return Task::none();
        };
        self.sheet = None;
        match sheet {
            Sheet::Install => {
                let downloading = self
                    .quick
                    .manifests
                    .iter()
                    .any(|m| m.status() != Status::Installed);
                if downloading || self.busy.is_some() || self.paused {
                    self.queue.push_back((appid, library));
                    self.notice = Some(t::QUEUED.get().to_owned());
                    Task::none()
                } else {
                    self.install_now(appid, library)
                }
            }
            Sheet::Move => {
                let Some(manifest) = self.manifest(appid).cloned() else {
                    return Task::none();
                };
                let total = ops::size(&manifest.folder());
                let done = Arc::new(AtomicU64::new(0));
                let seen = done.clone();
                let busy = Busy {
                    label: t::MOVE.get().to_owned(),
                    bytes: Some((done, total)),
                };
                self.with_client_stopped_busy(busy, move || {
                    ops::move_to(&manifest, &library, &mut |bytes| {
                        seen.store(bytes, Ordering::Relaxed)
                    })
                    .map_err(|e| e.to_string())?;
                    Ok(t::DONE)
                })
            }
            _ => Task::none(),
        }
    }

    /// Writes the manifest of `appid` in `library` and starts the client again, which then
    /// downloads it (ADR 0062).
    fn install_now(&mut self, appid: u32, library: PathBuf) -> Task<Message> {
        let Some(game) = self.game(appid).cloned() else {
            return Task::none();
        };
        let Some(installdir) = game.installdir.clone() else {
            // Without its folder's name, Steam's own dialog asks it, shown in our frame.
            return self.client_call(
                move |client| {
                    client
                        .open(Address::Install(appid))
                        .map(|()| t::INSTALL)
                        .map_err(|e| e.to_string())
                },
                false,
            );
        };
        self.with_client_stopped(t::STEAM_RESTART.get().to_owned(), move || {
            ops::queue_install(&library, appid, &game.name, &installdir)
                .map_err(|e| e.to_string())?;
            Ok(t::QUEUED)
        })
    }

    fn play(&mut self, appid: u32) -> Task<Message> {
        let Some(manifest) = self.manifest(appid).cloned() else {
            return Task::none();
        };
        self.starting = Some((appid, Instant::now()));
        let documents = self.documents.clone();
        let Some(client) = self.client.clone() else {
            return Task::none();
        };
        Task::perform(
            async move {
                // The prefix's Documents are the user's before the game reads them.
                let compatdata = ops::prefix(&manifest.library, appid);
                if let Err(error) = documents::link(&compatdata, &documents, appid) {
                    tracing::warn!(%error, appid, "the prefix's Documents are not linked");
                }
                client
                    .open(Address::Run(appid))
                    .map(|()| t::STARTING)
                    .map_err(|e| e.to_string())
            },
            |result| match result {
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

    /// Runs `call` with the client off the interface thread; `busy` shows it under way.
    fn client_call(
        &mut self,
        call: impl FnOnce(&Client) -> Result<Tr, String> + Send + 'static,
        busy: bool,
    ) -> Task<Message> {
        let Some(client) = self.client.clone() else {
            return Task::none();
        };
        if busy {
            self.busy = Some(Busy {
                label: t::WORKING.get().to_owned(),
                bytes: None,
            });
        }
        Task::perform(async move { call(&client) }, Message::Done)
    }

    fn with_client_stopped(
        &mut self,
        label: String,
        change: impl FnOnce() -> Result<Tr, String> + Send + 'static,
    ) -> Task<Message> {
        self.with_client_stopped_busy(Busy { label, bytes: None }, change)
    }

    /// Stops the client, makes `change` to its files, starts it again (unless paused).
    fn with_client_stopped_busy(
        &mut self,
        busy: Busy,
        change: impl FnOnce() -> Result<Tr, String> + Send + 'static,
    ) -> Task<Message> {
        let Some(client) = self.client.clone() else {
            return Task::none();
        };
        if self.busy.is_some() {
            self.notice = Some(t::WORKING.get().to_owned());
            return Task::none();
        }
        self.busy = Some(busy);
        let paused = self.paused;
        Task::perform(
            async move {
                client.stop().map_err(|e| e.to_string())?;
                let result = change();
                if !paused {
                    client.start().map_err(|e| e.to_string())?;
                }
                result
            },
            Message::Done,
        )
    }

    /// Decodes a piece of art of `appid` off the interface thread.
    fn picture(&self, appid: u32, art: Art) -> Task<Message> {
        let Some(path) = self.steam.as_ref().and_then(|s| s.art(appid, art)) else {
            return Task::none();
        };
        let height = match art {
            Art::Hero => sherlock_ui::games::HERO_PIXELS,
            _ => sherlock_ui::games::COVER_PIXELS,
        };
        Task::perform(
            async move { crate::picture::decode(&path, height) },
            move |handle| Message::Picture(appid, art, handle),
        )
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let tick = if self.steam.is_some() {
            Subscription::run(ticks).map(Message::Tick)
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
                    keyboard::Key::Named(Named::Escape | Named::Backspace) => Press::Back,
                    keyboard::Key::Named(Named::ContextMenu) => Press::Options,
                    keyboard::Key::Named(Named::PageUp) => Press::Previous,
                    keyboard::Key::Named(Named::PageDown) => Press::Next,
                    _ => return None,
                };
                Some(Message::Key(press))
            }
            Event::Window(window::Event::Closed) => Some(Message::Closed(id)),
            _ => None,
        });
        Subscription::batch([
            tick,
            keys,
            Subscription::run(pad::presses).map(Message::Press),
        ])
    }

    /// The bytes per second and the seconds left of a download.
    pub fn rate(&self, appid: u32) -> Option<(f64, Option<u64>)> {
        let rate = self.rates.get(&appid)?;
        let (done, total) = self.manifest(appid)?.progress()?;
        let left =
            (rate.speed > 1.0).then(|| (total.saturating_sub(done) as f64 / rate.speed) as u64);
        Some((rate.speed, left))
    }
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

#[cfg(test)]
mod tests;
