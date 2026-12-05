//! The login screen: one overlay surface per screen. Every screen shows the background, the date
//! and the time; the screen of the pointer (the first one at start) also shows the form, from
//! the top: Sherlock in 3D in his bubble, the only avatar, the name of the user and, when there
//! are several, a discreet row of pills to choose another one (lot D-24d), the password pill,
//! the choice of the session and the machine buttons. The look and the motions are those of the
//! lock screen (`lock`), whose pieces it reuses; its own sizes and texts are in
//! `sherlock_ui::greeter`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::futures::channel::oneshot;
use iced::widget::{
    Space, button, column, container, image, mouse_area, pin, row, stack, text, text_input, tooltip,
};
use iced::{
    Alignment, Background, Border, Color as IcedColor, Element, Event, Length, Padding, Point,
    Size, Subscription, Task, keyboard, mouse, window,
};
use iced_exwlshell::to_exwlshell_message;
use lock::app::{Clock, Mascot, Phase, Refusal};
use lock::background::{Picture, Pictures};
use lock::machine::{Armed, Departure, Machine, Runner};
use lock::status::Status;
use lock::view::{self, Avatar, color_of, fade, rise, spinner};
use sherlock_ui::color;
use sherlock_ui::component;
use sherlock_ui::ellipsis::ellipsis;
use sherlock_ui::focus::Focusable;
use sherlock_ui::greeter as ui;
use sherlock_ui::i18n;
use sherlock_ui::icon::Icon;
use sherlock_ui::lock::screen::{self as screen, Colors};
use sherlock_ui::motion::Animation;
use sherlock_ui::{metrics, strings, theme, typography};
use system_services::secret::Secret;

use crate::login::{Outcome, Report};
use crate::trace::{self, Entrance};

/// How long the entrance runs, the frames asked for all along.
const ENTRANCE: Duration = Duration::from_millis(1400);
use crate::memory::{LAYOUTS, Memory, Region};
use crate::sessions::{GAME, SHERLOCKOS, Session};
use crate::users::{Account, User};

/// The elements of the screen, from the time (0) to the machine buttons.
const LAST: u32 = 5;

/// What logs a user in: greetd (`crate::Greetd`), or a fake in the tests.
pub trait Login: Send + Sync + 'static {
    fn log_in(&self, user: &str, password: Secret, session: &Session) -> Result<Report, String>;
}

/// The sessions open on the other consoles, for the login screen of a second console (ADR
/// 0056): logind (`crate::Logind`), or a fake in the tests.
pub trait Seat: Send + Sync + 'static {
    /// The users with a session open on a console: login name, then that session's id.
    fn open(&self) -> HashMap<String, String>;
    /// Makes the session `id` the active one: its console shows, its lock screen asks.
    fn activate(&self, id: &str) -> Result<(), String>;
}

/// How going back to an open session ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resumed {
    /// Its console shows.
    Done,
    /// It closed meanwhile: the user logs in.
    Closed,
    Failed(String),
}

/// Where the screen writes what it remembers: the file, or nothing in the tests.
pub trait Remember: Send + Sync + 'static {
    fn save(&self, memory: &Memory);
}

/// The ids of the two fields.
pub fn password_field() -> iced::widget::Id {
    iced::widget::Id::new("password")
}
pub fn name_field() -> iced::widget::Id {
    iced::widget::Id::new("name")
}
/// The id of the pill of the user of index `index`; `users.len()` is « Autre… ».
pub fn user_pill(index: usize) -> iced::widget::Id {
    iced::widget::Id::from(format!("user-{index}"))
}
/// The id of the button back to the choice of the user, beside the name.
pub fn back_button() -> iced::widget::Id {
    iced::widget::Id::new("back")
}

#[to_exwlshell_message]
#[derive(Debug, Clone)]
pub enum Message {
    /// An overlay surface, on one screen.
    Surface(window::Id),
    /// A click on that surface: the field keeps the keyboard.
    Pressed(window::Id),
    Resized(window::Id, Size),
    Rescaled(f32),
    /// The pointer or the keyboard is on that surface's screen.
    Here(window::Id),
    /// A key: it ends the entrance; the arrows choose the user while nothing is typed.
    Key(Option<Step>),
    /// A user of the pills, clicked or taken with Enter: the one past the last is « Autre… ».
    Select(usize),
    /// Back to the choice of the user: the button beside the name (lot D-24h).
    Back,
    /// A click on a field that has not the keyboard: it takes it.
    Field(Stage),
    OtherName(String),
    Typed(Secret),
    Submit,
    LoggedIn(Result<Report, String>),
    /// Whether logind wants an administrator's password to do that (ADR 0056 amended).
    AdminNeeded(Machine, bool),
    /// The form of the administrator's password.
    Admin(lock::admin::Message),
    /// Back to the open session of the selected user (`--switch`, ADR 0056).
    Resume,
    /// How it ended, with the sessions open now.
    Resumed(Resumed, HashMap<String, String>),
    ShowPassword,
    /// A session of the list.
    Session(usize),
    /// Shows or hides the other sessions.
    Others,
    Machine(Machine),
    Clock(Clock),
    Frame(Instant),
    Mascot(Option<Mascot>),
    Background(Pictures),
    Theme(color::Theme),
    /// What AccountsService says, once it answered.
    Accounts(Vec<Account>),
    /// The network, the layout and the battery, read again (lot D-25i).
    Status(Status),
    /// Long after a restart or a power off ran: the screen may come back.
    GiveUp,
    /// The pill of the language and the keyboard: its menu opens or closes (lot I-05).
    Region,
    /// A click beside the open menu: it closes, nothing changes.
    RegionDismiss,
    /// A language, a layout (its index in `memory::LAYOUTS`) chosen in that menu.
    Language(i18n::Language),
    Layout(usize),
}

/// Which part of the form has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The pills of the users: the arrows choose one, Enter takes it.
    Users,
    /// The name typed for « Autre… ».
    Name,
    /// The password.
    Password,
}

/// A key the screen treats apart: the arrows choose the user, Tab moves the focus between the
/// field and the buttons (backward with Shift), Escape empties the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Left,
    Right,
    Tab { back: bool },
    Escape,
}

pub struct Greeter {
    users: Vec<User>,
    /// The index of the selected user; `users.len()` is « Autre… ».
    selected: usize,
    /// Which part of the form has the keyboard (lot D-24h).
    stage: Stage,
    /// When the selection last changed.
    switched: Option<Duration>,
    other_name: String,
    sessions: Vec<Session>,
    session: Option<usize>,
    /// When the session last changed, and the place of the thumb before.
    session_switched: Option<(Duration, f32)>,
    show_others: bool,
    memory: Memory,
    password: Secret,
    reveal: bool,
    typed: bool,
    phase: Phase,
    /// What greetd or PAM said, shown under the pill.
    note: Option<String>,
    surfaces: Vec<window::Id>,
    sizes: HashMap<window::Id, Size>,
    primary: Option<window::Id>,
    /// The form going from one screen to another (lot Q-62).
    moving: Option<lock::moving::Move>,
    clock: Clock,
    armed: Armed,
    /// The line of the bottom corner, once read (lot D-25i).
    status: Option<Status>,
    /// A restart or a power off on its way: Sherlock waves, the screen goes black.
    departure: Option<Departure>,
    start: Instant,
    now: Instant,
    /// A key ended the entrance.
    entered: bool,
    mascot: Option<Mascot>,
    /// The dark and light pictures behind the screen, and when they were read.
    background: Option<(image::Handle, image::Handle)>,
    /// `None` when read before the first frame: shown at once.
    background_at: Option<Duration>,
    /// When the last key came in a field: Sherlock looks at it.
    last_key: Option<Duration>,
    /// The first frame was drawn: the entrance starts from it.
    drawn: bool,
    /// Its frames, for the log (lot D-24i).
    entrance: Entrance,
    /// How many times the field was given the keyboard (the tests).
    focus_requests: u32,
    asked: Option<(u32, u32)>,
    scale: f32,
    theme: color::ThemeFade,
    login: Arc<dyn Login>,
    remember: Arc<dyn Remember>,
    runner: Arc<dyn Runner>,
    /// The language and the layout chosen on the screen, and whether their menu is open (lot
    /// I-05).
    region: Region,
    region_menu: bool,
    /// Where the screen writes the layout, which the compositor of the login screen follows
    /// (the `keyboard.conf` of greetd's user); none in the tests unless they give one.
    keyboard_file: Option<PathBuf>,
    /// The login screen of a second console (`--switch`, ADR 0056): logind, and the users with
    /// a session open, by login name.
    seat: Option<Arc<dyn Seat>>,
    open: HashMap<String, String>,
    /// Written once someone logs in on this console: the screen started again then knows that
    /// the session ended (`crate::switch_ended`).
    marker: Option<PathBuf>,
    /// logind and polkit, asked before a power off or a restart; `None`: never asked.
    admin_check: Option<Arc<dyn lock::admin::Admin>>,
    /// The administrator's password asked, other sessions being open.
    admin: Option<lock::admin::Form>,
}

impl Greeter {
    /// The screen for `users` and `sessions`, the last user of `memory` selected.
    pub fn new(
        users: Vec<User>,
        sessions: Vec<Session>,
        memory: Memory,
        login: Arc<dyn Login>,
        remember: Arc<dyn Remember>,
        runner: Arc<dyn Runner>,
    ) -> Self {
        let now = Instant::now();
        let selected = memory
            .last_user
            .as_deref()
            .and_then(|last| users.iter().position(|u| u.name == last))
            .unwrap_or(0);
        let mut greeter = Self {
            users,
            selected,
            stage: Stage::Password,
            switched: None,
            other_name: String::new(),
            sessions,
            session: None,
            session_switched: None,
            show_others: false,
            memory,
            password: Secret::default(),
            reveal: false,
            typed: false,
            phase: Phase::Typing,
            note: None,
            surfaces: Vec::new(),
            sizes: HashMap::new(),
            primary: None,
            moving: None,
            clock: Clock::now().unwrap_or_default(),
            armed: Armed::default(),
            status: None,
            departure: None,
            start: now,
            now,
            entered: false,
            mascot: None,
            background: None,
            background_at: None,
            last_key: None,
            drawn: false,
            entrance: Entrance::new(now),
            focus_requests: 0,
            asked: None,
            scale: 1.0,
            theme: color::ThemeFade::default(),
            login,
            remember,
            runner,
            region: Region {
                language: i18n::language(),
                layout: 0,
            },
            region_menu: false,
            keyboard_file: None,
            seat: None,
            open: HashMap::new(),
            marker: None,
            admin_check: None,
            admin: None,
        };
        greeter.session = greeter.remembered_session();
        greeter.take_remembered_region();
        greeter.stage = greeter.field_stage();
        greeter
    }

    /// The login screen of a second console (ADR 0056): the users whose session is open are
    /// marked, and choosing one goes back to that session instead of logging in again; a login
    /// writes `marker`.
    pub fn with_switch(mut self, seat: Arc<dyn Seat>, marker: Option<PathBuf>) -> Self {
        self.open = seat.open();
        self.seat = Some(seat);
        self.marker = marker;
        self
    }

    /// A power off or a restart asks logind first whether it wants an administrator's password
    /// (other sessions open, ADR 0056 amended).
    pub fn with_admin(mut self, admin: Arc<dyn lock::admin::Admin>) -> Self {
        self.admin_check = Some(admin);
        self
    }

    /// The form of the administrator's password shows.
    pub fn admin(&self) -> Option<&lock::admin::Form> {
        self.admin.as_ref()
    }

    /// The session open of the selected user, if any.
    pub fn open_session(&self) -> Option<&str> {
        if self.other() {
            return None;
        }
        self.open.get(self.user_name()).map(String::as_str)
    }

    /// The layout is written to `path` from now on, read first to show the one in use.
    pub fn set_keyboard_file(&mut self, path: Option<PathBuf>) {
        if let Some(path) = &path
            && let Ok(config) = desktop_config::keyboard::Config::read(path)
        {
            let (layout, variant) = (config.layout.unwrap_or_default(), config.variant);
            if let Some(index) = LAYOUTS
                .iter()
                .position(|(l, v, _)| *l == layout && *v == variant)
            {
                self.region.layout = index;
            }
        }
        self.keyboard_file = path;
        self.take_remembered_region();
    }

    /// The language and the layout chosen, as the menu shows them.
    pub fn region(&self) -> &Region {
        &self.region
    }

    /// The selected user's language and layout, if they chose some: taken at once.
    fn take_remembered_region(&mut self) {
        let user = self.users.get(self.selected).map(|u| u.name.clone());
        if let Some(region) = user.and_then(|u| self.memory.region(&u).cloned()) {
            self.choose_language(region.language);
            self.choose_layout(region.layout);
        }
    }

    /// The screen speaks `language` from now on.
    fn choose_language(&mut self, language: i18n::Language) {
        self.region.language = language;
        i18n::set_language(language);
    }

    /// The layout of index `index` serves the fields at once: written to the compositor's
    /// `keyboard.conf`, which it follows.
    fn choose_layout(&mut self, index: usize) {
        let Some((layout, variant, _)) = LAYOUTS.get(index) else {
            return;
        };
        self.region.layout = index;
        let Some(path) = &self.keyboard_file else {
            return;
        };
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let (mut config, _) = desktop_config::keyboard::Config::parse_lenient(&text);
        config.layout = Some((*layout).to_owned());
        config.variant = (*variant).to_owned();
        let written = config.write_into(&text);
        let partial = path.with_extension("new");
        let saved = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&partial, written))
            .and_then(|()| std::fs::rename(&partial, path));
        if let Err(err) = saved {
            tracing::warn!(path = %path.display(), "keyboard layout not written: {err}");
        }
    }

    /// The session the selected user chose last time, else SherlockOS, else the first.
    fn remembered_session(&self) -> Option<usize> {
        let user = self.users.get(self.selected).map(|u| u.name.as_str());
        let remembered = user.and_then(|u| self.memory.session(u));
        let index = |id: &str| self.sessions.iter().position(|s| s.id == id);
        remembered
            .and_then(index)
            .or_else(|| index(SHERLOCKOS))
            .or((!self.sessions.is_empty()).then_some(0))
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn session(&self) -> Option<&Session> {
        self.sessions.get(self.session?)
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub fn password_len(&self) -> usize {
        self.password.as_str().chars().count()
    }

    pub fn set_now(&mut self, now: Instant) {
        self.now = now;
    }

    /// The clock of the animations at `elapsed` from the start of the screen (the tests).
    pub fn set_elapsed(&mut self, elapsed: Duration) {
        self.now = self.start + elapsed;
    }

    pub fn set_clock(&mut self, clock: Clock) {
        self.clock = clock;
    }

    /// « Autre… » is selected: a name is typed.
    fn other(&self) -> bool {
        self.selected >= self.users.len()
    }

    /// The name typed for « Autre… ».
    pub fn other_name(&self) -> &str {
        &self.other_name
    }

    /// The login name that will be sent.
    fn user_name(&self) -> &str {
        match self.users.get(self.selected) {
            Some(user) => &user.name,
            None => self.other_name.trim(),
        }
    }

    fn elapsed(&self) -> Duration {
        self.now.saturating_duration_since(self.start)
    }

    /// Sherlock looks down at the field now.
    pub fn looks_at_field(&self) -> bool {
        lock::form::gaze(self.field(), self.elapsed())
    }

    /// What Sherlock shows now: the moods of the lock screen.
    pub fn mood(&self) -> sherlock_3d::Mood {
        if self.departure.is_some() {
            // He waves goodbye before the machine stops (lot D-25i).
            return sherlock_3d::Mood::Wave;
        }
        lock::form::mood(self.field(), self.elapsed())
    }

    /// The restart or power off on its way, if any.
    pub fn departure(&self) -> Option<Departure> {
        self.departure
    }

    fn field(&self) -> lock::form::Field {
        lock::form::Field {
            phase: self.phase,
            empty: self.password.is_empty(),
            peek: self.reveal,
            typed: self.typed,
            asleep: false,
            last_key: self.last_key,
        }
    }

    /// The last of the choices the arrows go through: the users and « Autre… » when there are
    /// several users; with a single one, only them.
    fn last_choice(&self) -> usize {
        if self.users.len() > 1 {
            self.users.len()
        } else {
            0
        }
    }

    fn animating(&self) -> bool {
        let t = self.elapsed();
        let recent = |at: Option<Duration>, length: Duration| {
            at.is_some_and(|at| t < at + length + Duration::from_millis(100))
        };
        let phase = match self.phase {
            Phase::Typing => false,
            Phase::Checking(_) | Phase::Leaving(_) => true,
            Phase::Refused(at, _) => t < at + screen::SHAKE + Duration::from_millis(400),
        };
        let picture = self.background_at;
        (!self.entered && t < ENTRANCE)
            || recent(self.switched, ui::LOOK_AT_USER)
            || recent(
                self.session_switched.map(|s| s.0),
                Duration::from_millis(1100),
            )
            || recent(self.last_key, screen::TYPING_GAZE)
            || recent(picture, screen::PICTURE_FADE)
            || phase
            || self.departure.is_some_and(|d| d.animating(t))
            || self.moving.is_some_and(|m| m.running(t))
            || self.theme.running()
    }

    /// A frame came `now`: said in the log while the entrance runs (lot D-24i).
    fn note_frame(&mut self, now: Instant) {
        let at = self.elapsed();
        let running = !self.entered && at < ENTRANCE;
        if let Some(note) = self.entrance.frame(now, at, running) {
            trace::say(note);
        }
    }

    /// A key, or the password sent, ends the entrance: everything in place at once.
    fn end_entrance(&mut self) {
        if !std::mem::replace(&mut self.entered, true)
            && let Some(note) = self.entrance.key(self.elapsed())
        {
            trace::say(note);
        }
    }

    fn ask_background(&mut self) -> Task<Message> {
        let (w, h) = self.sizes.values().fold((0.0f32, 0.0f32), |(w, h), size| {
            (w.max(size.width), h.max(size.height))
        });
        let needed = (
            (w * self.scale).ceil() as u32,
            (h * self.scale).ceil() as u32,
        );
        let covered = self
            .asked
            .is_some_and(|(aw, ah)| aw >= needed.0 && ah >= needed.1);
        if needed.0 == 0 || needed.1 == 0 || covered {
            return Task::none();
        }
        self.asked = Some(needed);
        lock::in_background(
            "background",
            move || lock::background::load(|key| std::env::var_os(key), needed),
            |pictures| pictures.map(Message::Background),
        )
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let frames = if self.animating() {
            window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            frames,
            Subscription::run(lock::app::clock).map(Message::Clock),
            Subscription::run(lock::app::status_line).map(Message::Status),
            iced::event::listen_with(on_event),
        ])
    }

    /// Gives the keyboard back to the stage: whatever took it (a click elsewhere, Escape in the
    /// field, the spinner in its place), the next key goes there.
    fn focus(&mut self) -> Task<Message> {
        self.focus_requests += 1;
        iced::widget::operation::focus(self.focus_target())
    }

    /// The keyboard in the name of « Autre… », the name kept and selected: a key replaces it.
    fn focus_name(&mut self) -> Task<Message> {
        Task::batch([
            self.focus(),
            iced::widget::operation::select_all(name_field()),
        ])
    }

    /// Which part of the form has the keyboard.
    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// The field of the selected user: the name for « Autre… », else the password.
    fn field_stage(&self) -> Stage {
        if self.other() {
            Stage::Name
        } else {
            Stage::Password
        }
    }

    /// The id of what has the keyboard: the pill of the selected user, the name or the
    /// password.
    pub fn focus_target(&self) -> iced::widget::Id {
        if self.admin.is_some() {
            return lock::admin::field();
        }
        match self.stage {
            Stage::Users => user_pill(self.selected),
            Stage::Name => name_field(),
            Stage::Password => password_field(),
        }
    }

    /// How many times the field was given the keyboard (the tests).
    pub fn focus_requests(&self) -> u32 {
        self.focus_requests
    }

    /// The real names of AccountsService, and its system accounts left out. The selection
    /// stays on the same user, or on « Autre… ». While a login is under way, the list does not
    /// lose the user being logged in.
    pub fn take_accounts(&mut self, accounts: &[Account]) {
        let name = self.users.get(self.selected).map(|u| u.name.clone());
        let users = crate::users::merge(self.users.clone(), accounts);
        let place = name
            .as_ref()
            .map(|name| users.iter().position(|u| &u.name == name));
        let busy = matches!(self.phase, Phase::Checking(_) | Phase::Leaving(_));
        if busy && place == Some(None) {
            return;
        }
        self.selected = match place {
            Some(Some(index)) => index,
            // The selected user was a system account.
            Some(None) => 0,
            None => users.len(),
        };
        self.users = users;
        // The pills only while there are several users, the name only for « Autre… ».
        match self.stage {
            Stage::Users if self.users.len() < 2 => self.stage = self.field_stage(),
            Stage::Name if !self.other() => self.stage = Stage::Password,
            _ => {}
        }
    }

    /// greetd is checking, or the screen leaves: nothing of the form changes.
    fn busy(&self) -> bool {
        matches!(self.phase, Phase::Checking(_) | Phase::Leaving(_))
    }

    /// Another user than this one may be chosen: several users, or « Autre… » (the only choice
    /// when there is no user). A single user: never.
    fn can_go_back(&self) -> bool {
        self.users.len() > 1 || self.other()
    }

    /// The password emptied, with what goes with it: never sent for another user.
    fn clear_password(&mut self) {
        self.password = Secret::default();
        (self.reveal, self.typed, self.note) = (false, false, None);
        self.phase = Phase::Typing;
    }

    /// The selection moves to `index`, with that user's session and language; the password is
    /// emptied.
    fn choose(&mut self, index: usize) {
        let index = index.min(self.users.len());
        if index == self.selected {
            return;
        }
        self.selected = index;
        self.switched = Some(self.elapsed());
        self.session = self.remembered_session().or(self.session);
        self.take_remembered_region();
        self.clear_password();
    }

    /// A user taken, by a click on their pill (even while a password is typed) or Enter on it:
    /// the keyboard goes to their password, or to the name for « Autre… », kept and selected.
    fn select(&mut self, index: usize) -> Task<Message> {
        if self.busy() {
            return Task::none();
        }
        self.choose(index);
        if self.other() && self.stage != Stage::Name {
            // Back to the name: a password typed for it goes.
            self.clear_password();
            self.stage = Stage::Name;
            return self.focus_name();
        }
        self.stage = self.field_stage();
        self.focus()
    }

    /// Back to the choice of the user, from the password (Escape on an empty field, or the
    /// button beside the name): the password emptied, the pills take the keyboard, or the name
    /// for « Autre… ». A single user: the keyboard stays in the field.
    fn back(&mut self) -> Task<Message> {
        if self.busy() || !self.can_go_back() {
            return self.focus();
        }
        self.clear_password();
        if self.other() {
            self.stage = Stage::Name;
            return self.focus_name();
        }
        self.stage = Stage::Users;
        self.focus()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Surface(id) => {
                self.surfaces.push(id);
                tracing::info!(screens = self.surfaces.len(), "surface of a screen");
                if self.primary.is_none() {
                    self.primary = Some(id);
                }
                return self.focus();
            }
            Message::Resized(id, size) => {
                // The first size of the screen of the form: its widgets exist from now on, so
                // the field takes the keyboard at once.
                let first = self.sizes.insert(id, size).is_none();
                if first {
                    tracing::info!(
                        width = size.width,
                        height = size.height,
                        form = self.primary == Some(id),
                        "size of a screen"
                    );
                }
                let background = self.ask_background();
                if first && self.primary == Some(id) {
                    return Task::batch([background, self.focus()]);
                }
                return background;
            }
            Message::Region => {
                self.region_menu = !self.region_menu;
                return self.focus();
            }
            // A click beside the open menu closes it, changes nothing, and the field keeps the
            // keyboard (lot I-05b).
            Message::RegionDismiss => {
                self.region_menu = false;
                return self.focus();
            }
            Message::Language(language) => {
                self.choose_language(language);
                self.region_menu = false;
                return self.focus();
            }
            Message::Layout(index) => {
                self.choose_layout(index);
                self.region_menu = false;
                return self.focus();
            }
            Message::Pressed(id) => {
                let here = self.update(Message::Here(id));
                if matches!(self.phase, Phase::Typing | Phase::Refused(..)) {
                    return Task::batch([here, self.focus()]);
                }
                return here;
            }
            Message::Rescaled(scale) => {
                self.scale = self.scale.max(scale);
                return self.ask_background();
            }
            Message::Here(id) => {
                if self.primary != Some(id) && self.surfaces.contains(&id) {
                    if let Some(old) = self.primary {
                        let reduced = sherlock_ui::motion::reduced();
                        self.moving = lock::moving::Move::begin(
                            self.moving,
                            old,
                            id,
                            self.elapsed(),
                            reduced,
                        );
                    }
                    self.primary = Some(id);
                    return self.focus();
                }
            }
            Message::Key(step) => {
                self.end_entrance();
                // The arrows go through the users while nothing is typed; on the pills, the
                // keyboard stays on them.
                let choosing = match self.stage {
                    Stage::Users => true,
                    Stage::Name => self.other_name.is_empty(),
                    Stage::Password => {
                        self.password.is_empty() && !(self.other() && !self.other_name.is_empty())
                    }
                };
                let next = match step {
                    Some(Step::Left) => Some(self.selected.saturating_sub(1)),
                    Some(Step::Right) => Some((self.selected + 1).min(self.last_choice())),
                    _ => None,
                };
                if let Some(index) = next.filter(|_| choosing && !self.busy()) {
                    if self.stage == Stage::Users {
                        self.choose(index);
                        return self.focus();
                    }
                    return self.select(index);
                }
                match step {
                    // Tab from the pills takes the user, as Enter does; from the name, it goes
                    // on to the password.
                    Some(Step::Tab { back: false }) if self.stage == Stage::Users => {
                        return self.select(self.selected);
                    }
                    Some(Step::Tab { back: false }) if self.stage == Stage::Name => {
                        self.stage = Stage::Password;
                        return self.focus();
                    }
                    Some(Step::Tab { back }) => {
                        return sherlock_ui::focus::advance(match back {
                            true => sherlock_ui::focus::Direction::Previous,
                            false => sherlock_ui::focus::Direction::Next,
                        });
                    }
                    Some(Step::Escape) if self.region_menu => {
                        self.region_menu = false;
                        return self.focus();
                    }
                    // Back from the administrator's password.
                    Some(Step::Escape) if self.admin.as_ref().is_some_and(|a| !a.checking()) => {
                        self.admin = None;
                        return self.focus();
                    }
                    // Escape empties the password first; on an empty one, it goes back to the
                    // choice of the user; from the name of « Autre… », back to the pills.
                    Some(Step::Escape)
                        if matches!(self.phase, Phase::Typing | Phase::Refused(..)) =>
                    {
                        match self.stage {
                            Stage::Password if !self.password.is_empty() => {
                                self.password = Secret::default();
                                self.phase = Phase::Typing;
                            }
                            Stage::Password => return self.back(),
                            Stage::Name if self.users.len() > 1 => {
                                self.clear_password();
                                self.stage = Stage::Users;
                            }
                            Stage::Name | Stage::Users => {}
                        }
                        return self.focus();
                    }
                    _ => {}
                }
            }
            Message::Select(index) => return self.select(index),
            Message::Back => return self.back(),
            Message::Field(stage) => {
                if !self.busy() {
                    self.stage = match stage {
                        Stage::Users if self.users.len() > 1 => Stage::Users,
                        Stage::Name if self.other() => Stage::Name,
                        _ => Stage::Password,
                    };
                }
                return self.focus();
            }
            Message::OtherName(name) => {
                if matches!(self.phase, Phase::Typing | Phase::Refused(..)) {
                    // A password typed for another name is never sent for this one.
                    let before = self.other_name.trim();
                    if !before.is_empty() && before != name.trim() && !self.password.is_empty() {
                        self.clear_password();
                    }
                    self.stage = Stage::Name;
                    self.other_name = name;
                    self.phase = Phase::Typing;
                    self.last_key = Some(self.elapsed());
                }
            }
            Message::Typed(typed) => {
                if matches!(self.phase, Phase::Typing | Phase::Refused(..)) {
                    self.typed |= !typed.is_empty();
                    self.last_key = Some(self.elapsed());
                    self.password = typed;
                    self.stage = Stage::Password;
                    self.phase = Phase::Typing;
                    self.armed.disarm();
                }
            }
            Message::ShowPassword => {
                self.reveal = !self.reveal;
                return self.focus();
            }
            Message::Submit if self.open_session().is_some() => return self.resume(),
            Message::Submit => return self.submit(),
            Message::LoggedIn(result) => return self.logged_in(result),
            Message::Resume => return self.resume(),
            Message::Resumed(resumed, open) => {
                self.open = open;
                let now = self.elapsed();
                self.phase = Phase::Typing;
                match resumed {
                    Resumed::Done => self.note = None,
                    Resumed::Closed => self.note = Some(ui::SESSION_CLOSED.get().into()),
                    Resumed::Failed(reason) => {
                        tracing::warn!(reason, "cannot go back to the open session");
                        self.note = Some(ui::RESUME_FAILED.get().into());
                        self.phase = Phase::Refused(now, Refusal::Unavailable);
                    }
                }
                return self.focus();
            }
            Message::Session(index) => {
                if index < self.sessions.len() && Some(index) != self.session {
                    self.session_switched = Some((self.elapsed(), self.thumb()));
                    self.session = Some(index);
                }
                return self.focus();
            }
            Message::Others => {
                self.show_others = !self.show_others;
                return self.focus();
            }
            Message::Machine(_) if self.departure.is_some() => {}
            Message::Machine(machine) => {
                if self.armed.click(machine, Instant::now()) {
                    if lock::machine::departs(machine) {
                        if let Some(check) = self.admin_check.clone() {
                            // Other sessions open: an administrator's password first.
                            return lock::in_background(
                                "logind",
                                move || Some(check.needed(machine)),
                                move |needed| needed.map(|n| Message::AdminNeeded(machine, n)),
                            );
                        }
                        return self.update(Message::AdminNeeded(machine, false));
                    } else {
                        tracing::info!(verb = machine.verb(), "machine command");
                        self.runner.run(machine);
                    }
                }
                return self.focus();
            }
            Message::AdminNeeded(_, _) if self.departure.is_some() => {}
            Message::AdminNeeded(machine, false) => {
                // Sherlock waves, the screen fades to black, then the command.
                tracing::info!(verb = machine.verb(), "machine command, after the wave");
                self.departure = Some(Departure::new(machine, self.elapsed()));
            }
            Message::AdminNeeded(machine, true) => {
                tracing::info!(
                    verb = machine.verb(),
                    "other sessions open: an administrator?"
                );
                self.end_entrance();
                self.admin = Some(lock::admin::Form::new(machine));
                return self.focus();
            }
            Message::Admin(message) => return self.admin_message(message),
            Message::Status(status) => self.status = Some(status),
            Message::GiveUp => {
                if self.departure.is_some_and(|d| d.given_up(self.elapsed())) {
                    tracing::warn!("still here after the machine command: the screen comes back");
                    self.departure = None;
                }
            }
            Message::Clock(clock) => {
                self.clock = clock;
                self.armed.expire(Instant::now());
            }
            Message::Mascot(mascot) => self.mascot = mascot,
            Message::Background(Pictures { dark, light }) => {
                let handle =
                    |Picture {
                         width,
                         height,
                         rgba,
                     }| image::Handle::from_rgba(width, height, rgba);
                self.background = Some((handle(dark), handle(light)));
                self.background_at = self.drawn.then(|| self.elapsed());
                tracing::info!(drawn = self.drawn, "the picture behind is read");
            }
            Message::Theme(theme) => self.theme.set(theme, Instant::now()),
            Message::Accounts(accounts) => self.take_accounts(&accounts),
            Message::Frame(now) => {
                // The entrance starts from the first frame: it is seen whole.
                if !std::mem::replace(&mut self.drawn, true) {
                    if !self.entered {
                        self.start = now;
                    }
                    self.now = now;
                    self.note_frame(now);
                    // The field takes the keyboard with the first frame, whatever came before.
                    return self.focus();
                }
                self.now = now;
                self.note_frame(now);
                self.theme.tick(now);
                let elapsed = self.elapsed();
                if let Some(departure) = self.departure.as_mut()
                    && departure.due(elapsed)
                {
                    self.runner.run(departure.machine);
                    let wait = departure.give_up_in(elapsed);
                    return Task::perform(lock::machine::after(wait), |()| Message::GiveUp);
                }
                if let Phase::Leaving(at) = self.phase
                    && self.elapsed() >= at + ui::SUCCESS_HOLD + screen::exit_length(LAST)
                {
                    // The session starts once this program has left (greetd-ipc(7)).
                    return iced::exit();
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn submit(&mut self) -> Task<Message> {
        // Enter in the name of « Autre… »: on to its password.
        let editable = matches!(self.phase, Phase::Typing | Phase::Refused(..));
        if editable && self.stage == Stage::Name && self.password.is_empty() {
            if self.other_name.trim().is_empty() {
                self.note = Some(ui::NO_USER.into());
            } else {
                self.note = None;
                self.stage = Stage::Password;
            }
            return self.focus();
        }
        if !matches!(self.phase, Phase::Typing) || self.password.is_empty() {
            return self.focus();
        }
        let user = self.user_name().to_owned();
        if user.is_empty() {
            self.note = Some(ui::NO_USER.into());
            self.stage = Stage::Name;
            return self.focus();
        }
        let Some(mut session) = self.session().cloned() else {
            self.note = Some(ui::NO_SESSION.into());
            return Task::none();
        };
        // The session speaks the language chosen here (lot I-05).
        session
            .env
            .push(format!("LANGUAGE={}", self.region.language.code()));
        self.end_entrance();
        self.note = None;
        self.phase = Phase::Checking(self.elapsed());
        // The field empties now: the password goes to greetd, and nowhere else.
        let password = std::mem::take(&mut self.password);
        let login = self.login.clone();
        let (sender, receiver) = oneshot::channel();
        let spawned = std::thread::Builder::new()
            .name("greetd".into())
            .spawn(move || {
                let _ = sender.send(login.log_in(&user, password, &session));
            });
        if let Err(err) = spawned {
            return Task::done(Message::LoggedIn(Err(err.to_string())));
        }
        Task::perform(receiver, |result| {
            Message::LoggedIn(result.unwrap_or_else(|_| Err("no answer".into())))
        })
    }

    /// A message of the form of the administrator's password.
    fn admin_message(&mut self, message: lock::admin::Message) -> Task<Message> {
        use lock::admin::{Effect, Message as Admin};
        let Some(form) = self.admin.as_mut() else {
            return Task::none();
        };
        match form.update(message) {
            Effect::None => self.focus(),
            Effect::Leave(machine, password) => {
                let Some(check) = self.admin_check.clone() else {
                    return Task::none();
                };
                lock::in_background(
                    "polkit",
                    move || Some(check.leave(machine, password)),
                    |done| done.map(|d| Message::Admin(Admin::Done(d))),
                )
            }
            Effect::Close => {
                self.admin = None;
                self.focus()
            }
            Effect::Departed(machine) => {
                self.admin = None;
                tracing::info!(verb = machine.verb(), "the administrator allowed it");
                let departure = Departure::new(machine, self.elapsed()).already_run();
                self.departure = Some(departure);
                Task::none()
            }
        }
    }

    /// Back to the open session of the selected user: logind activates it, on a thread of its
    /// own; their own lock screen asks their password. A user is never logged in twice: two
    /// sessions of one user would share `XDG_RUNTIME_DIR` and its sockets.
    fn resume(&mut self) -> Task<Message> {
        let Some(seat) = self.seat.clone() else {
            return Task::none();
        };
        if !matches!(self.phase, Phase::Typing | Phase::Refused(..)) {
            return Task::none();
        }
        let user = self.user_name().to_owned();
        tracing::info!(user, "back to the open session");
        self.end_entrance();
        self.clear_password();
        self.note = None;
        self.phase = Phase::Checking(self.elapsed());
        let (sender, receiver) = oneshot::channel();
        let spawned = std::thread::Builder::new()
            .name("logind".into())
            .spawn(move || {
                // Read again: the session may have closed since the screen showed.
                let open = seat.open();
                let resumed = match open.get(&user) {
                    Some(id) => match seat.activate(id) {
                        Ok(()) => Resumed::Done,
                        Err(reason) => Resumed::Failed(reason),
                    },
                    None => Resumed::Closed,
                };
                let _ = sender.send(Message::Resumed(resumed, open));
            });
        if let Err(err) = spawned {
            let open = self.open.clone();
            return Task::done(Message::Resumed(Resumed::Failed(err.to_string()), open));
        }
        Task::perform(receiver, |message| {
            message.unwrap_or_else(|_| {
                Message::Resumed(Resumed::Failed("no answer".into()), HashMap::new())
            })
        })
    }

    fn logged_in(&mut self, result: Result<Report, String>) -> Task<Message> {
        let now = self.elapsed();
        let report = match result {
            Ok(report) => report,
            Err(err) => {
                tracing::warn!("greetd: {err}");
                self.note = Some(ui::FAILED.into());
                self.phase = Phase::Refused(now, Refusal::Unavailable);
                return self.focus();
            }
        };
        // What PAM said on the way: its last message.
        self.note = report.notes.last().map(|n| n.text.clone());
        match report.outcome {
            Outcome::Started => {
                let user = self.user_name().to_owned();
                tracing::info!(user, "logged in: the session starts once the screen leaves");
                if let Some(session) = self.session() {
                    let id = session.id.clone();
                    self.memory.logged_in(&user, &id);
                    self.memory.set_region(&user, self.region.clone());
                    self.remember.save(&self.memory);
                }
                // On a second console, the screen started again once this session ends goes
                // back to another one (ADR 0056).
                if let Some(marker) = &self.marker
                    && let Err(err) = std::fs::write(marker, user.as_bytes())
                {
                    tracing::warn!(path = %marker.display(), "cannot mark the session: {err}");
                }
                self.phase = Phase::Leaving(now);
                return Task::none();
            }
            Outcome::Refused => self.phase = Phase::Refused(now, Refusal::Wrong),
            Outcome::Unsupported(question) => {
                tracing::warn!(question, "PAM asked what the screen cannot answer");
                self.note = Some(ui::UNSUPPORTED.into());
                self.phase = Phase::Refused(now, Refusal::Unavailable);
            }
            Outcome::Failed(reason) => {
                tracing::warn!(reason, "greetd could not log in");
                self.note.get_or_insert_with(|| ui::FAILED.into());
                self.phase = Phase::Refused(now, Refusal::Unavailable);
            }
        }
        self.focus()
    }

    /// Progress of element `index` (0 the time, 1 the bubble, 2 the name and the pills, 3 the
    /// pill, 4 the sessions, 5 the machine buttons), from 0 to 1, times the exit: they rise in
    /// turn, then leave in reverse order once Sherlock was happy for `SUCCESS_HOLD`, the bubble
    /// shrinking. The background stays: the session starts from the same picture.
    fn progress(&self, index: u32) -> f32 {
        let t = self.elapsed();
        let entrance = if self.entered {
            1.0
        } else {
            Animation::new(screen::SPRING, 0.0, 1.0, screen::STAGGER * index).value(t)
        };
        let exit = match self.phase {
            Phase::Leaving(at) => {
                screen::exit(index, LAST, t.saturating_sub(at + ui::SUCCESS_HOLD))
            }
            _ => 1.0,
        };
        entrance as f32 * exit
    }

    fn presence(&self, index: u32) -> f32 {
        self.progress(index).clamp(0.0, 1.0)
    }

    /// The height of the pills and their gap under the name, when they show.
    fn chips_height(&self) -> f32 {
        if self.users.len() > 1 {
            ui::CHIPS_GAP + ui::CHIP_HEIGHT
        } else {
            0.0
        }
    }

    /// Where the thumb of the sessions stands: 0 on « Bureau », 1 on « Mode jeu », -1 (hidden)
    /// on another session.
    fn thumb(&self) -> f32 {
        let target = match self.session() {
            Some(session) if session.id == SHERLOCKOS => 0.0,
            Some(session) if session.id == GAME => 1.0,
            _ => -1.0,
        };
        match self.session_switched {
            Some((at, from)) => {
                Animation::new(ui::SEGMENT_SPRING, f64::from(from), f64::from(target), at)
                    .value(self.elapsed()) as f32
            }
            None => target,
        }
    }

    pub fn view(&self, id: window::Id) -> Element<'_, Message> {
        let colors = Colors::of(color::palette());
        let size = self
            .sizes
            .get(&id)
            .copied()
            .unwrap_or(Size::new(1920.0, 1080.0));
        let height = size.height;
        let time = rise(
            column![
                text(
                    screen::date(self.clock.weekday, self.clock.day, self.clock.month)
                        .unwrap_or_default()
                )
                .size(screen::DATE_SIZE)
                .color(fade(colors.text, self.presence(0))),
                text(strings::clock(self.clock.hour, self.clock.minute))
                    .size(screen::clock_size(height))
                    .color(fade(colors.text, self.presence(0))),
            ]
            .align_x(Alignment::Center),
            self.presence(0),
        );
        let mut page = column![
            Space::new().height(screen::top(height)),
            time,
            Space::new().height(Length::Fill)
        ]
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .height(Length::Fill);
        // The form on its screen, or still leaving this one, or arriving (lot Q-62).
        let shift = self.moving.and_then(|m| m.presence(id, self.elapsed()));
        let presence = |index| self.presence(index) * shift.unwrap_or(1.0);
        if self.primary.is_none_or(|p| p == id) || shift.is_some() {
            page = page
                .push(rise(self.bubble(size, &colors), presence(1)))
                .push(Space::new().height(screen::BUBBLE_GAP))
                .push(rise(self.identity(&colors), presence(2)))
                .push(Space::new().height(screen::NAME_GAP));
            page = match &self.admin {
                // Other sessions open: the warning and the administrator's password, in place
                // of the pill, the sessions and the buttons (ADR 0056 amended).
                Some(admin) => {
                    let spinner = spinner(self.elapsed(), colors.text);
                    let form = admin.view(&colors, presence(3), spinner, Message::Admin);
                    page.push(rise(form, presence(3)))
                        .push(Space::new().height(screen::machine_gap(height)))
                }
                None => page
                    .push(rise(self.pill(&colors), presence(3)))
                    .push(Space::new().height(screen::HINT_GAP))
                    .push(self.hint(&colors))
                    .push(Space::new().height(ui::SESSION_GAP))
                    .push(rise(self.sessions(&colors), presence(4)))
                    .push(Space::new().height(screen::machine_gap(height)))
                    .push(rise(self.machines(&colors), presence(5))),
            }
            .push(Space::new().height(screen::bottom(height)));
        }
        // The pictures, faded in over the compositor's own; never a plain background.
        let opacity = self.background_at.map_or(1.0, |at| {
            view::picture_opacity(self.elapsed().saturating_sub(at))
        });
        let line = view::status_line(self.status.as_ref(), &colors, self.presence(5));
        let mut layers = stack![
            view::backdrop(self.background.as_ref(), opacity),
            page,
            view::in_corner(line),
        ];
        // While the menu is open, a click anywhere else only closes it: it reaches nothing
        // under it (lot I-05b).
        if self.region_menu {
            layers = layers.push(
                mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
                    .on_press(Message::RegionDismiss),
            );
        }
        layers = layers.push(self.region_corner(&colors));
        if let Some(departure) = self.departure {
            layers = layers.push(view::black(departure.black(self.elapsed())));
        }
        layers.width(Length::Fill).height(Length::Fill).into()
    }

    /// The pill of the language and the keyboard, bottom left, and its menu above it when open
    /// (lot I-05): a click opens it; no key switches the layout behind the user's back.
    fn region_corner(&self, colors: &Colors) -> Element<'_, Message> {
        let presence = self.presence(5);
        let tint = color_of(fade(colors.secondary, presence));
        let (layout, variant, _) = LAYOUTS[self.region.layout.min(LAYOUTS.len() - 1)];
        let code = if variant.is_empty() {
            layout.to_uppercase()
        } else {
            format!("{} ({variant})", layout.to_uppercase())
        };
        let label = format!("{} · {code}", ui::language_name(self.region.language));
        let (fill, edge, hover) = (
            fade(colors.field, presence),
            fade(colors.field_border, presence),
            fade(colors.button_hover, presence),
        );
        let open = self.region_menu;
        let pill = button(
            // In the middle of the pill, across and down (lot I-05b).
            container(
                row![
                    component::icon(Icon::Keyboard, screen::STATUS_ICON, tint),
                    text(label).size(screen::STATUS_TEXT_SIZE).color(tint),
                ]
                .spacing(ui::REGION_GAP)
                .align_y(Alignment::Center),
            )
            .center_y(Length::Fill),
        )
        .on_press(Message::Region)
        .padding(Padding::from([0.0, ui::CHIP_PADDING]))
        .height(ui::REGION_HEIGHT)
        .style(move |_, status| button::Style {
            background: match (open, status) {
                (true, _) | (_, button::Status::Hovered | button::Status::Pressed) => {
                    Some(Background::Color(hover))
                }
                _ => Some(Background::Color(fill)),
            },
            border: Border::default()
                .rounded(ui::REGION_HEIGHT / 2.0)
                .width(1.0)
                .color(edge),
            ..button::Style::default()
        });
        let mut corner = column![].spacing(ui::CHIPS_GAP);
        if open {
            corner = corner.push(self.region_menu());
        }
        corner = corner.push(pill);
        container(corner)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::End)
            .padding(ui::REGION_MARGIN)
            .into()
    }

    /// The menu: the languages, each in its own words, then the layouts.
    fn region_menu(&self) -> Element<'_, Message> {
        use component::Trailing;
        let check = |on: bool| {
            if on {
                Trailing::Checked
            } else {
                Trailing::None
            }
        };
        let colors = Colors::of(color::palette());
        let section = |title: &'static str| -> Element<'_, Message> {
            container(
                text(title)
                    .size(screen::STATUS_TEXT_SIZE)
                    .color(color_of(fade(colors.secondary, 1.0))),
            )
            .padding(Padding::from([0.0, ui::CHIP_PADDING]))
            .center_y(ui::REGION_TITLE)
            .into()
        };
        let mut entries: Vec<Element<'_, Message>> = vec![section(ui::REGION_LANGUAGE.get())];
        for language in i18n::Language::ALL {
            let chosen = language == self.region.language;
            let entry = component::menu_item(
                ui::language_name(language),
                check(chosen),
                Some(Message::Language(language)),
            );
            entries.push(entry.into());
        }
        entries.push(component::menu_separator());
        entries.push(section(ui::REGION_KEYBOARD.get()));
        for (index, name) in ui::LAYOUT_NAMES.iter().enumerate() {
            let entry = component::menu_item(
                name.get(),
                check(index == self.region.layout),
                Some(Message::Layout(index)),
            );
            entries.push(entry.into());
        }
        component::menu(entries, ui::REGION_MENU_WIDTH).into()
    }

    /// Sherlock in his bubble, the same avatar as on the lock screen (`lock::view::bubble`). He
    /// looks at the pills when a user was just chosen, at the field while keys come in it.
    fn bubble(&self, size: Size, colors: &Colors) -> Element<'_, Message> {
        let diameter = screen::bubble(size.height);
        let t = self.elapsed();
        let chips = Point::new(
            diameter / 2.0,
            diameter
                + screen::BUBBLE_GAP
                + screen::NAME_SIZE
                + ui::CHIPS_GAP
                + ui::CHIP_HEIGHT / 2.0
                + screen::RISE,
        );
        let gaze = match self.switched {
            Some(at) if t < at + ui::LOOK_AT_USER => Some(chips),
            _ if self.stage == Stage::Users => Some(chips),
            _ => self
                .looks_at_field()
                .then(|| view::field_point(diameter, self.chips_height())),
        };
        let avatar = Avatar {
            mascot: self.mascot.as_ref(),
            mood: self.mood(),
            gaze,
            paused: false,
        };
        view::bubble(avatar, diameter, self.progress(1), colors)
    }

    /// The name, then the pills to choose another user when there are several. While another
    /// user may be chosen, the button back to that choice sits on the left of the name while
    /// the password has the keyboard, and the same room is kept on the right: the name stays in
    /// the middle, and nothing moves when the button shows.
    fn identity(&self, colors: &Colors) -> Element<'_, Message> {
        let mut name = self.name(colors);
        if self.can_go_back() {
            let shown = self.stage == Stage::Password
                && matches!(self.phase, Phase::Typing | Phase::Refused(..));
            let back = match shown {
                true => self.back_button(colors),
                false => Space::new().width(ui::BACK_BUTTON).into(),
            };
            name = row![back, name, Space::new().width(ui::BACK_BUTTON)]
                .spacing(ui::BACK_GAP)
                .align_y(Alignment::Center)
                .into();
        }
        if self.users.len() < 2 {
            return name;
        }
        column![name, Space::new().height(ui::CHIPS_GAP), self.chips(colors)]
            .align_x(Alignment::Center)
            .into()
    }

    /// The discreet round button back to the choice of the user: its icon, a glass on hover,
    /// Tab reaches it, Enter or Space presses it. Its label is its tooltip.
    fn back_button(&self, colors: &Colors) -> Element<'_, Message> {
        let presence = self.presence(2);
        let tint = color_of(fade(colors.secondary, presence));
        let hover = fade(colors.button_hover, presence);
        let pressed = button(
            container(component::icon(Icon::Back, ui::BACK_ICON, tint)).center(ui::BACK_BUTTON),
        )
        .on_press(Message::Back)
        .padding(0)
        .style(move |_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                .then_some(Background::Color(hover)),
            border: Border::default().rounded(ui::BACK_BUTTON / 2.0),
            ..button::Style::default()
        });
        let focusable =
            Focusable::new(pressed, Some(Message::Back), ui::BACK_BUTTON / 2.0).id(back_button());
        // iced 0.14 exposes nothing to screen readers: the label of an icon-only button shows
        // as a tooltip, until AccessKit (`docs/sherlock-ui.md`).
        tooltip(
            focusable,
            container(component::body(ui::BACK.get()))
                .padding(metrics::MENU_PADDING)
                .style(theme::tooltip),
            tooltip::Position::Left,
        )
        .into()
    }

    /// One small pill per user, by the name shown (« … » when too long), « Autre… » last; the
    /// selected one is of glass, the others show their glass on hover.
    fn chips(&self, colors: &Colors) -> Element<'_, Message> {
        let presence = self.presence(2);
        let labels = self
            .users
            .iter()
            .map(|user| user.shown().to_owned())
            .chain([ui::OTHER.get().to_owned()]);
        let chips = labels.enumerate().map(|(index, label)| {
            let selected = index == self.selected;
            let tint = fade(
                if selected {
                    colors.text
                } else {
                    colors.secondary
                },
                presence,
            );
            let (fill, edge, hover) = (
                fade(colors.field, presence),
                fade(colors.field_border, presence),
                fade(colors.button_hover, presence),
            );
            let label = ellipsis(label)
                .size(ui::CHIP_TEXT_SIZE)
                .color(color_of(tint));
            // A dot before the name of a user whose session is open (ADR 0056).
            let open = self
                .users
                .get(index)
                .is_some_and(|user| self.open.contains_key(&user.name));
            let label: Element<'_, Message> = match open {
                true => {
                    let dot = fade(color::palette().accent, presence);
                    row![
                        container(Space::new())
                            .width(ui::OPEN_DOT)
                            .height(ui::OPEN_DOT)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(dot)),
                                border: Border::default().rounded(ui::OPEN_DOT / 2.0),
                                ..container::Style::default()
                            }),
                        label
                    ]
                    .spacing(ui::OPEN_DOT_GAP)
                    .align_y(Alignment::Center)
                    .into()
                }
                false => label.into(),
            };
            let pill = button(
                container(label)
                    .max_width(ui::CHIP_MAX_WIDTH - 2.0 * ui::CHIP_PADDING)
                    .center_y(ui::CHIP_HEIGHT),
            )
            .on_press(Message::Select(index))
            .padding(Padding::from([0.0, ui::CHIP_PADDING]))
            .style(move |_, status| button::Style {
                background: match (selected, status) {
                    (true, _) => Some(Background::Color(fill)),
                    (_, button::Status::Hovered | button::Status::Pressed) => {
                        Some(Background::Color(hover))
                    }
                    _ => None,
                },
                border: Border::default()
                    .rounded(ui::CHIP_HEIGHT / 2.0)
                    .width(if selected { 1.0 } else { 0.0 })
                    .color(edge),
                ..button::Style::default()
            });
            // While the pills have the keyboard, the selected one is its only stop, ringed: the
            // arrows move the choice, Enter takes it.
            let stop = selected && self.stage == Stage::Users;
            Focusable::new(pill, Some(Message::Select(index)), ui::CHIP_HEIGHT / 2.0)
                .id(user_pill(index))
                .tab_stop(stop)
                .ring(stop)
                .into()
        });
        row(chips)
            .spacing(ui::CHIP_GAP)
            .align_y(Alignment::Center)
            .into()
    }

    /// The name of the selected user, or the field of a name for « Autre… ».
    fn name(&self, colors: &Colors) -> Element<'_, Message> {
        let presence = self.presence(2);
        if self.other() {
            let editable = matches!(self.phase, Phase::Typing | Phase::Refused(..));
            let input = text_input(ui::USER_NAME.get(), &self.other_name)
                .id(name_field())
                .on_input_maybe(editable.then_some(Message::OtherName))
                .on_submit(Message::Submit)
                .size(screen::FIELD_TEXT_SIZE)
                .padding(Padding::from([0.0, screen::FIELD_RADIUS]))
                .width(screen::FIELD_WIDTH)
                .style(field_style(colors, presence));
            let field = container(input)
                .height(screen::FIELD_HEIGHT)
                .align_y(Alignment::Center)
                .style(pill_style(colors, presence));
            return match editable && self.stage != Stage::Name {
                true => inactive(field, Stage::Name),
                false => field.into(),
            };
        }
        let shown = self
            .users
            .get(self.selected)
            .map(User::shown)
            .unwrap_or_default();
        // The name of a user just chosen fades in.
        let swap = match self.switched {
            Some(at) => Animation::new(ui::SWAP_SPRING, 0.0, 1.0, at).value(self.elapsed()) as f32,
            None => 1.0,
        };
        view::name(shown, fade(colors.text, presence * swap.clamp(0.0, 1.0)))
    }

    /// The password pill, as on the lock screen: a circle with the spinner while greetd checks.
    fn pill(&self, colors: &Colors) -> Element<'_, Message> {
        let t = self.elapsed();
        let presence = self.presence(3);
        let shrink = match self.phase {
            Phase::Checking(at) => Animation::new(screen::SPRING, 0.0, 1.0, at).value(t) as f32,
            Phase::Leaving(_) => 1.0,
            _ => 0.0,
        };
        let width = screen::FIELD_WIDTH
            + (screen::FIELD_HEIGHT - screen::FIELD_WIDTH) * shrink.clamp(0.0, 1.0);
        let content: Element<'_, Message> = match self.phase {
            Phase::Checking(at) => spinner(t.saturating_sub(at), colors.text),
            Phase::Leaving(_) => component::icon(
                Icon::Check,
                screen::FIELD_ICON,
                color_of(fade(colors.text, presence)),
            )
            .into(),
            _ if self.open_session().is_some() => self.resume_button(colors),
            _ => {
                let input = text_input(screen::PASSWORD.get(), self.password.as_str())
                    .id(password_field())
                    .secure(!self.reveal)
                    .on_input(|typed| Message::Typed(Secret::new(typed)))
                    .on_submit(Message::Submit)
                    .size(screen::FIELD_TEXT_SIZE)
                    .padding(Padding::default().left(screen::FIELD_RADIUS - 4.0))
                    .style(field_style(colors, presence));
                let eye = if self.reveal { Icon::EyeOff } else { Icon::Eye };
                row![
                    input.width(Length::Fill),
                    self.field_button(eye, Message::ShowPassword, colors),
                    self.field_button(Icon::ArrowRight, Message::Submit, colors),
                ]
                .align_y(Alignment::Center)
                .spacing(2)
                .padding(Padding::default().right(4.0))
                .into()
            }
        };
        let pill = container(content)
            .width(width)
            .height(screen::FIELD_HEIGHT)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(pill_style(colors, presence));
        let editable = matches!(self.phase, Phase::Typing | Phase::Refused(..));
        let pill = match editable && self.stage != Stage::Password {
            true => inactive(pill, Stage::Password),
            false => pill.into(),
        };
        let dx = match self.phase {
            Phase::Refused(at, _) => {
                let p = t.saturating_sub(at).as_secs_f32() / screen::SHAKE.as_secs_f32();
                if p < 1.0 {
                    screen::SHAKE_AMPLITUDE
                        * (p * screen::SHAKES * std::f32::consts::TAU).sin()
                        * (1.0 - p)
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        row![
            Space::new().width(screen::SHAKE_AMPLITUDE + dx),
            pill,
            Space::new().width(screen::SHAKE_AMPLITUDE - dx),
        ]
        .into()
    }

    /// The pill of a user whose session is open: « Revenir à ta session » and the arrow, one
    /// button, which has the keyboard as the field would.
    fn resume_button(&self, colors: &Colors) -> Element<'_, Message> {
        let presence = self.presence(3);
        let tint = fade(colors.text, presence);
        let hover = colors.button_hover;
        // The label is centred in the pill: a spacer as wide as the arrow's button balances it.
        let content = row![
            Space::new().width(screen::FIELD_BUTTON),
            text(ui::RESUME.get())
                .size(screen::FIELD_TEXT_SIZE)
                .color(tint)
                .width(Length::Fill)
                .align_x(Alignment::Center),
            container(component::icon(
                Icon::ArrowRight,
                screen::FIELD_ICON,
                color_of(tint)
            ))
            .center(screen::FIELD_BUTTON),
        ]
        .align_y(Alignment::Center)
        .padding(Padding::default().left(4.0).right(4.0));
        let pressed = button(content)
            .on_press(Message::Resume)
            .padding(0)
            .width(Length::Fill)
            .height(screen::FIELD_HEIGHT)
            .style(move |_, status| button::Style {
                background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                    .then(|| Background::Color(hover.into())),
                border: Border::default().rounded(screen::FIELD_RADIUS),
                ..button::Style::default()
            });
        Focusable::new(pressed, Some(Message::Resume), screen::FIELD_RADIUS)
            .id(password_field())
            .into()
    }

    fn field_button(&self, icon: Icon, message: Message, colors: &Colors) -> Element<'_, Message> {
        let tint = fade(colors.text, self.presence(3));
        let hover = colors.button_hover;
        // Tab reaches it; Enter or Space presses it (`sherlock_ui::focus`).
        let pressed = button(
            container(component::icon(icon, screen::FIELD_ICON, color_of(tint)))
                .center(screen::FIELD_BUTTON),
        )
        .on_press(message.clone())
        .padding(0)
        .style(move |_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                .then(|| Background::Color(hover.into())),
            border: Border::default().rounded(screen::FIELD_BUTTON / 2.0),
            ..button::Style::default()
        });
        Focusable::new(pressed, Some(message), screen::FIELD_BUTTON / 2.0).into()
    }

    /// The line under the pill: why the login failed, or what PAM said.
    fn hint(&self, colors: &Colors) -> Element<'_, Message> {
        let (words, tint) = match (self.phase, &self.note) {
            (Phase::Refused(_, Refusal::Wrong), _) => (screen::WRONG.get(), colors.error),
            (Phase::Refused(..), Some(note)) => (note.as_str(), colors.error),
            (_, Some(note)) => (note.as_str(), colors.secondary),
            _ => ("", colors.secondary),
        };
        text(words)
            .size(screen::HINT_SIZE)
            .height(screen::HINT_SIZE * typography::LINE_HEIGHT)
            .color(tint)
            .into()
    }

    /// « Bureau » or « Mode jeu » (grayed while the game session is not installed), a segmented control whose thumb
    /// slides; under it, « Autres sessions » opens the list of the others.
    fn sessions(&self, colors: &Colors) -> Element<'_, Message> {
        let presence = self.presence(4);
        let ours = self.sessions.iter().position(|s| s.id == SHERLOCKOS);
        let game = self.sessions.iter().position(|s| s.id == GAME);
        let thumb = self.thumb();
        let segment = |label: &'static str, message: Option<Message>, index: f32| {
            let enabled = message.is_some();
            let on = (thumb - index).abs() < 0.5;
            let tint = match (enabled, on) {
                (false, _) => fade(colors.secondary, presence * ui::DISABLED_OPACITY),
                (true, true) => fade(colors.text, presence),
                (true, false) => fade(colors.secondary, presence),
            };
            let hover = fade(colors.button_hover, presence);
            button(
                container(text(label).size(ui::SEGMENT_TEXT_SIZE).color(tint))
                    .center_x(ui::SEGMENT_WIDTH)
                    .center_y(ui::SEGMENT_HEIGHT - 2.0 * ui::SEGMENT_PADDING),
            )
            .on_press_maybe(message)
            .padding(0)
            .style(move |_, status| button::Style {
                background: (enabled
                    && !on
                    && matches!(status, button::Status::Hovered | button::Status::Pressed))
                .then_some(Background::Color(hover)),
                border: Border::default().rounded(ui::SEGMENT_HEIGHT / 2.0),
                ..button::Style::default()
            })
        };
        let segments = row![
            segment(ui::DESKTOP.get(), ours.map(Message::Session), 0.0),
            segment(ui::GAME.get(), game.map(Message::Session), 1.0),
        ];
        let thumb_fill = fade(
            colors.button_hover,
            presence * thumb.clamp(-1.0, 0.0).mul_add(1.0, 1.0),
        );
        let inner = ui::SEGMENT_HEIGHT - 2.0 * ui::SEGMENT_PADDING;
        let thumb_box = container(Space::new())
            .width(ui::SEGMENT_WIDTH)
            .height(inner)
            .style(move |_| container::Style {
                background: Some(Background::Color(thumb_fill)),
                border: Border::default().rounded(inner / 2.0),
                ..container::Style::default()
            });
        let control = container(
            stack![
                pin(thumb_box).x(ui::SEGMENT_WIDTH * thumb.max(0.0)),
                segments
            ]
            .width(2.0 * ui::SEGMENT_WIDTH)
            .height(inner),
        )
        .padding(ui::SEGMENT_PADDING)
        .style(pill_style(colors, presence));
        let mut part = column![control]
            .spacing(ui::OTHERS_GAP)
            .align_x(Alignment::Center);
        let others: Vec<(usize, &Session)> = self
            .sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| s.id != SHERLOCKOS && s.id != GAME)
            .collect();
        if !others.is_empty() {
            let current = self
                .session()
                .filter(|s| s.id != SHERLOCKOS && s.id != GAME);
            let label = match (self.show_others, current) {
                (true, _) => ui::HIDE_SESSIONS.get().to_owned(),
                (false, Some(session)) => ui::session_line(&session.name),
                (false, None) => ui::OTHER_SESSIONS.get().to_owned(),
            };
            part = part.push(link(label, Message::Others, colors, presence));
            if self.show_others {
                let list = others.into_iter().map(|(index, session)| {
                    link(
                        session.name.clone(),
                        Message::Session(index),
                        colors,
                        presence,
                    )
                });
                part = part.push(row(list).spacing(ui::OTHERS_ROW_GAP));
            }
        }
        part.into()
    }

    fn machines(&self, colors: &Colors) -> Element<'_, Message> {
        let presence = self.presence(5);
        let buttons = Machine::ALL.map(|machine| {
            let armed = self.armed.get() == Some(machine);
            let (icon, label) = match machine {
                Machine::Sleep => (Icon::Sleep, screen::SLEEP.get()),
                Machine::Reboot => (Icon::Restart, screen::REBOOT.get()),
                Machine::PowerOff => (Icon::Power, screen::POWER_OFF.get()),
            };
            let label = if armed { screen::CONFIRM.get() } else { label };
            let (fill, hover, edge) = (
                fade(if armed { colors.armed } else { colors.button }, presence),
                fade(colors.button_hover, presence),
                fade(colors.field_border, presence),
            );
            let round = button(
                container(component::icon(
                    icon,
                    screen::MACHINE_ICON,
                    color_of(fade(colors.text, presence)),
                ))
                .center(screen::MACHINE_BUTTON),
            )
            .on_press(Message::Machine(machine))
            .padding(0)
            .style(move |_, status| button::Style {
                background: Some(Background::Color(match status {
                    button::Status::Hovered | button::Status::Pressed => hover,
                    _ => fill,
                })),
                border: Border::default()
                    .rounded(screen::MACHINE_BUTTON / 2.0)
                    .width(1.0)
                    .color(edge),
                ..button::Style::default()
            });
            let round = Focusable::new(
                round,
                Some(Message::Machine(machine)),
                screen::MACHINE_BUTTON / 2.0,
            );
            column![
                round,
                text(label)
                    .size(screen::MACHINE_LABEL_SIZE)
                    .color(fade(colors.secondary, presence)),
            ]
            .spacing(6)
            .align_x(Alignment::Center)
            .into()
        });
        row(buttons).spacing(screen::MACHINE_GAP).into()
    }
}

/// A field that has not the keyboard: a click on it reaches it through `Message::Field`, so that
/// the stage always says where the keys go (a click straight in it would be taken back by the
/// stage's field).
fn inactive<'a>(field: impl Into<Element<'a, Message>>, stage: Stage) -> Element<'a, Message> {
    let target = mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
        .on_press(Message::Field(stage))
        .interaction(mouse::Interaction::Text);
    stack![field.into(), target].into()
}

/// A discreet text button.
fn link<'a>(
    label: String,
    message: Message,
    colors: &Colors,
    presence: f32,
) -> Element<'a, Message> {
    let (rest, hover) = (
        fade(colors.secondary, presence),
        fade(colors.text, presence),
    );
    button(text(label).size(ui::OTHERS_TEXT_SIZE))
        .on_press(message)
        .padding(0)
        .style(move |_, status| button::Style {
            text_color: match status {
                button::Status::Hovered | button::Status::Pressed => hover,
                _ => rest,
            },
            ..button::Style::default()
        })
        .into()
}

fn pill_style(
    colors: &Colors,
    presence: f32,
) -> impl Fn(&iced::Theme) -> container::Style + 'static {
    let (fill, edge) = (
        fade(colors.field, presence),
        fade(colors.field_border, presence),
    );
    move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border::default()
            .rounded(screen::FIELD_RADIUS)
            .width(1.0)
            .color(edge),
        ..container::Style::default()
    }
}

fn field_style(
    colors: &Colors,
    presence: f32,
) -> impl Fn(&iced::Theme, text_input::Status) -> text_input::Style + 'static {
    let (value, placeholder) = (
        fade(colors.text, presence),
        fade(colors.placeholder, presence),
    );
    let selection = fade(color::palette().selected_row, presence);
    move |_, _| text_input::Style {
        background: Background::Color(IcedColor::TRANSPARENT),
        border: Border::default(),
        icon: placeholder,
        placeholder,
        value,
        selection,
    }
}

fn on_event(event: Event, _status: iced::event::Status, id: window::Id) -> Option<Message> {
    match event {
        Event::Mouse(mouse::Event::CursorEntered) => Some(Message::Here(id)),
        Event::Mouse(mouse::Event::ButtonPressed(_)) => Some(Message::Pressed(id)),
        Event::Window(window::Event::Focused) => Some(Message::Here(id)),
        Event::Window(window::Event::Rescaled(scale)) => Some(Message::Rescaled(scale)),
        Event::Window(window::Event::Resized(size) | window::Event::Opened { size, .. }) => {
            Some(Message::Resized(id, size))
        }
        Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
            Some(Message::Key(match key {
                keyboard::Key::Named(keyboard::key::Named::ArrowLeft) => Some(Step::Left),
                keyboard::Key::Named(keyboard::key::Named::ArrowRight) => Some(Step::Right),
                keyboard::Key::Named(keyboard::key::Named::Tab) => Some(Step::Tab {
                    back: modifiers.shift(),
                }),
                keyboard::Key::Named(keyboard::key::Named::Escape) => Some(Step::Escape),
                _ => None,
            }))
        }
        _ => None,
    }
}
