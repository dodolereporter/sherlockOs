//! The lock screen: one lock surface per screen. Every screen shows the background, the date and
//! the time; the screen of the pointer (the one whose lock surface the compositor gives the
//! keyboard to) also shows the form: Sherlock in 3D in his bubble, the user's name, the password
//! pill and the machine buttons (`form`). They come with the lock, one after the other, once the
//! compositor's curtain is down (lot D-24d), and leave after a while without input; a key, a
//! click or the pointer bring them back. Every size follows the height of its screen
//! (`sherlock_ui::lock::screen`).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iced::futures::channel::mpsc;
use iced::widget::{Space, button, column, container, image, row, stack, text, text_input};
use iced::{
    Alignment, Background, Border, Color as IcedColor, Element, Event, Font, Length, Padding, Size,
    Subscription, Task, keyboard, mouse, window,
};
use iced_exwlshell::to_exwlshell_message;
use sherlock_3d::Model;
use sherlock_ui::color::{self, Color};
use sherlock_ui::component;
use sherlock_ui::focus::Focusable;
use sherlock_ui::icon::Icon;
use sherlock_ui::lock::CURTAIN;
use sherlock_ui::lock::screen::{self as ui, Colors};
use sherlock_ui::motion::Animation;
use sherlock_ui::{strings, typography};
use system_services::secret::Secret;

use crate::admin::{self, Admin, Effect};
use crate::background::{Picture, Pictures};
use crate::form::{self, Form, Input, Outcome};
use crate::machine::{Armed, Departure, Machine, Runner};
use crate::pam::{AuthError, Authenticator};
use crate::status::Status;
use crate::switch::{Switched, Switcher};
use crate::view::{self, Avatar, color_of, fade, rise, spinner};

/// The elements of the screen, from the time (0) to the machine buttons.
const LAST: u32 = 4;

/// The still picture of Sherlock, until his model is read or without it (the login screen
/// shows it too).
pub const SHERLOCK: &[u8] = include_bytes!("../../../docs/design/images/sherlock-neutre.png");

/// The model of Sherlock, once read (it is not part of `Message`'s `Debug`).
#[derive(Clone)]
pub struct Mascot(pub Arc<Model>);

impl std::fmt::Debug for Mascot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Mascot")
    }
}

/// What the text field holds in place of the `i`-th character of the hidden password (lot
/// D-25m): a character of the private use area, which nobody types, different at each place so
/// that an erase in the middle is found where it was; the field draws dots anyway.
fn mask(i: usize) -> char {
    char::from_u32(0xE000 + (i % 6400) as u32).unwrap_or('\u{E000}')
}

/// The masks of a hidden password of `length` characters.
pub(crate) fn masks(length: usize) -> String {
    (0..length).map(mask).collect()
}

/// The password after the field went from `shown` (what it held: `password`, or its masks) to
/// `new`: the characters `new` kept at both ends stand for the password's, the ones between are
/// what was typed or pasted (lot D-25m). Built in one allocation, never grown, so that no copy is
/// left behind; the caller's `new` is a `Secret` too.
pub(crate) fn edited(password: &Secret, shown: &Secret, new: &str) -> Secret {
    let (old, shown) = (password.as_str(), shown.as_str());
    let length = shown.chars().count();
    let prefix = shown
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .count();
    let rest = length.min(new.chars().count()) - prefix;
    let suffix = shown
        .chars()
        .rev()
        .zip(new.chars().rev())
        .take(rest)
        .take_while(|(a, b)| a == b)
        .count();
    let byte = |text: &str, chars: usize| {
        text.char_indices()
            .nth(chars)
            .map_or(text.len(), |(i, _)| i)
    };
    let new_end = new.chars().count() - suffix;
    let mut text = String::with_capacity(old.len() + new.len());
    text.push_str(&old[..byte(old, prefix)]);
    text.push_str(&new[byte(new, prefix)..byte(new, new_end)]);
    text.push_str(&old[byte(old, length - suffix)..]);
    Secret::new(text)
}

/// The id of the button « Changer d'utilisateur ».
pub fn switch_user_button() -> iced::widget::Id {
    iced::widget::Id::new("switch-user")
}

/// The id of the password field.
pub fn field() -> iced::widget::Id {
    iced::widget::Id::new("password")
}

#[to_exwlshell_message]
#[derive(Debug, Clone)]
pub enum Message {
    /// A lock surface, on one screen.
    Surface(window::Id),
    /// Its size, in logical pixels.
    Resized(window::Id, Size),
    /// The pointer or the keyboard is on that surface's screen.
    Here(window::Id),
    /// A key, a click or the pointer on that surface: it may bring the form.
    Input(window::Id, Input),
    /// A click on that surface: it may bring the form, and the field keeps the keyboard.
    Pressed(window::Id),
    Typed(Secret),
    Submit,
    Checked(Result<(), AuthError>),
    /// The eye: shows or hides the password.
    ShowPassword,
    Machine(Machine),
    /// « Changer d'utilisateur » (ADR 0056).
    SwitchUser,
    /// How the switch ended.
    Switched(Switched),
    /// Whether logind wants an administrator's password to do that (ADR 0056 amended).
    AdminNeeded(Machine, bool),
    /// The form of the administrator's password.
    Admin(admin::Message),
    Clock(Clock),
    /// Every second while the form shows: it may leave.
    /// with the time since boot, suspension included (`CLOCK_BOOTTIME`): a jump in it is a
    /// sleep the monotonic clock did not see.
    Tick(Instant, Duration),
    Frame(Instant),
    /// The model of Sherlock, read on a thread at start; `None` without it (the still picture).
    Mascot(Option<Mascot>),
    /// The pictures behind the screen, dark and light, read on a thread once the size of the
    /// screens is known.
    Background(Pictures),
    /// The scale of a surface's screen.
    Rescaled(f32),
    /// The theme of the appearance file.
    Theme(color::Theme),
    /// The network, the layout and the battery, read again (lot D-25i).
    Status(Status),
    /// Long after a restart or a power off ran: the screen may come back.
    GiveUp,
}

/// The time shown, to the minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Clock {
    pub weekday: u8,
    pub day: u8,
    pub month: u8,
    pub hour: u8,
    pub minute: u8,
}

impl Clock {
    /// The local time now, from the C library like the bar.
    pub fn now() -> Option<Self> {
        let epoch = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        let tm = appearance_config::local(i64::try_from(epoch).ok()?).ok()?;
        let field = |v: i32| u8::try_from(v).ok();
        Some(Self {
            // Monday is 1 and Sunday 7.
            weekday: field(if tm.tm_wday == 0 { 7 } else { tm.tm_wday })?,
            day: field(tm.tm_mday)?,
            month: field(tm.tm_mon + 1)?,
            hour: field(tm.tm_hour)?,
            minute: field(tm.tm_min)?,
        })
    }
}

/// Where the password stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    Typing,
    /// PAM is checking it, since then.
    Checking(Duration),
    /// It was refused, then: the pill shakes and empties.
    Refused(Duration, Refusal),
    /// Unlocked: the screen leaves, since then.
    Leaving(Duration),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Wrong,
    TooMany,
    Unavailable,
    Busy,
}

pub struct Lock {
    /// The login name, which PAM checks.
    user: String,
    /// The name shown: the full name of the account, or the login name (lot Q-107).
    shown: String,
    password: Secret,
    reveal: bool,
    phase: Phase,
    surfaces: Vec<window::Id>,
    sizes: HashMap<window::Id, Size>,
    primary: Option<window::Id>,
    /// The form going from one screen to another (lot Q-62).
    moving: Option<crate::moving::Move>,
    clock: Clock,
    armed: Armed,
    /// The line of the bottom corner, once read (lot D-25i).
    status: Option<Status>,
    /// A restart or a power off on its way: Sherlock waves, the screen goes black.
    departure: Option<Departure>,
    /// When the screen came: the clock of the animations.
    start: Instant,
    now: Instant,
    /// The time of the world, `Instant::now` but in the tests: at rest, neither frames nor
    /// ticks come, so `now` is stale when an input brings the form (`input`).
    wall: fn() -> Instant,
    /// A key ended the entrance of what shows.
    entered: bool,
    /// The form, shown on demand.
    form: Form,
    /// Something was typed since the form came.
    typed: bool,
    /// « Veille » was confirmed: Sherlock sleeps until the next input.
    asleep: bool,
    mascot: Option<Mascot>,
    /// The time since boot at the last tick.
    last_boot: Option<Duration>,
    /// The rescue mode (`rescue`).
    rescue: bool,
    /// The dark and light pictures behind the screen, and when they were read.
    background: Option<(image::Handle, image::Handle)>,
    /// `None` when read before the first frame: shown at once.
    background_at: Option<Duration>,
    /// When the last key came in the field: Sherlock looks at it.
    last_key: Option<Duration>,
    /// The first frame was drawn: the entrance starts from it at the latest.
    drawn: bool,
    /// How many times the field was given the keyboard (the tests).
    focus_requests: u32,
    /// The size, in pixels, the background was asked for.
    asked: Option<(u32, u32)>,
    /// The largest scale of the screens.
    scale: f32,
    theme: color::ThemeFade,
    authenticator: Arc<dyn Authenticator>,
    /// A check of PAM holds its thread (lot D-25m).
    checking: Arc<AtomicBool>,
    runner: Arc<dyn Runner>,
    /// What runs « Changer d'utilisateur »; `None`: no button (the rescue mode).
    switcher: Option<Arc<dyn Switcher>>,
    /// A switch runs.
    switching: bool,
    /// Why the last switch did not happen, under the pill until something is typed.
    switch_notice: Option<Switched>,
    /// logind and polkit, asked before a power off or a restart; `None`: never asked.
    admin_check: Option<Arc<dyn Admin>>,
    /// The administrator's password asked, other sessions being open.
    admin: Option<admin::Form>,
}

impl Lock {
    pub fn new(
        user: String,
        authenticator: Arc<dyn Authenticator>,
        runner: Arc<dyn Runner>,
    ) -> Self {
        let now = Instant::now();
        Self {
            shown: user.clone(),
            user,
            password: Secret::default(),
            reveal: false,
            phase: Phase::Typing,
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
            wall: Instant::now,
            entered: false,
            form: Form::default(),
            typed: false,
            asleep: false,
            mascot: None,
            last_boot: None,
            rescue: false,
            background: None,
            background_at: None,
            last_key: None,
            drawn: false,
            focus_requests: 0,
            asked: None,
            scale: 1.0,
            theme: color::ThemeFade::default(),
            authenticator,
            checking: Arc::default(),
            runner,
            switcher: None,
            switching: false,
            switch_notice: None,
            admin_check: None,
            admin: None,
        }
        .with_form()
    }

    /// The form comes with the lock (lot D-24d): its elements rise one after the other once the
    /// curtain of the compositor is down.
    fn with_form(mut self) -> Self {
        self.form.show(CURTAIN);
        self
    }

    /// The rescue mode (`--rescue`, lot D-25c): what the compositor starts once the lock screen
    /// failed three times. In software, without Sherlock, background or animation: the user's
    /// name, the password field, checked by PAM exactly as in the normal mode, and a line that
    /// says it is the rescue lock screen. The field always shows.
    /// The name shown above the field, the account's full name, in place of the login name;
    /// PAM still checks the login name. An empty one leaves the login name.
    pub fn with_shown_name(mut self, name: &str) -> Self {
        let name = name.trim();
        if !name.is_empty() {
            self.shown = name.to_owned();
        }
        self
    }

    /// The button « Changer d'utilisateur », run by `switcher` (ADR 0056).
    pub fn with_switcher(mut self, switcher: Arc<dyn Switcher>) -> Self {
        self.switcher = Some(switcher);
        self
    }

    /// A power off or a restart asks logind first whether it wants an administrator's password
    /// (other sessions open, ADR 0056 amended).
    pub fn with_admin(mut self, admin: Arc<dyn Admin>) -> Self {
        self.admin_check = Some(admin);
        self
    }

    /// The form of the administrator's password shows.
    pub fn admin(&self) -> Option<&admin::Form> {
        self.admin.as_ref()
    }

    /// A switch of user runs.
    pub fn switching(&self) -> bool {
        self.switching
    }

    pub fn rescue(mut self) -> Self {
        self.rescue = true;
        self.switcher = None;
        self.entered = true;
        self.form = Form::default();
        self.form.show(Duration::ZERO);
        self
    }

    /// The form shows.
    pub fn form_shown(&self) -> bool {
        self.form.shown()
    }

    /// How many times the field was given the keyboard: each case where macOS keeps it in the
    /// field asks for it again (the tests).
    pub fn focus_requests(&self) -> u32 {
        self.focus_requests
    }

    /// Gives the keyboard to the password field: whatever took it (a click elsewhere, Escape in
    /// the field, the spinner in its place), the next key goes there.
    fn focus_field(&mut self) -> Task<Message> {
        self.focus_requests += 1;
        if self.admin.is_some() {
            return iced::widget::operation::focus(admin::field());
        }
        iced::widget::operation::focus(field())
    }

    /// Sherlock looks down at the field now.
    pub fn looks_at_field(&self) -> bool {
        form::gaze(self.field(), self.elapsed())
    }

    /// What Sherlock shows now.
    pub fn mood(&self) -> sherlock_3d::Mood {
        if self.departure.is_some() {
            // He waves goodbye before the machine stops (lot D-25i).
            return sherlock_3d::Mood::Wave;
        }
        form::mood(self.field(), self.elapsed())
    }

    /// The restart or power off on its way, if any.
    pub fn departure(&self) -> Option<Departure> {
        self.departure
    }

    fn field(&self) -> form::Field {
        form::Field {
            phase: self.phase,
            empty: self.password.is_empty(),
            peek: self.reveal,
            typed: self.typed,
            asleep: self.asleep,
            last_key: self.last_key,
        }
    }

    /// The form left: the field empties, the eye closes.
    fn clear(&mut self) {
        self.password = Secret::default();
        (self.reveal, self.typed) = (false, false);
        self.armed.disarm();
        self.switch_notice = None;
        // The administrator's password too: nothing typed waits.
        self.admin = None;
        if matches!(self.phase, Phase::Refused(..)) {
            self.phase = Phase::Typing;
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// How present the form is on the screen `id` while it moves between screens (lot Q-62);
    /// `None` when it does not move there.
    pub fn form_moving(&self, id: window::Id) -> Option<f32> {
        self.moving.and_then(|m| m.presence(id, self.elapsed()))
    }

    pub fn primary(&self) -> Option<window::Id> {
        self.primary
    }

    pub fn armed(&self) -> Option<Machine> {
        self.armed.get()
    }

    /// What the text field holds (lot D-25m): the password itself only while the eye shows it;
    /// otherwise one mask per character, which the field draws as dots, so that iced's own
    /// copies of its value (rebuilt at every frame, freed without being wiped) never hold the
    /// password.
    fn shown(&self) -> Secret {
        match self.reveal {
            true => Secret::new(self.password.as_str().to_owned()),
            false => Secret::new(masks(self.password_len())),
        }
    }

    pub fn password_len(&self) -> usize {
        self.password.as_str().chars().count()
    }

    /// The clock of the animations, set by the tests.
    pub fn set_now(&mut self, now: Instant) {
        self.now = now;
    }

    /// The clock of the animations at `elapsed` from the start of the screen (the tests).
    pub fn set_elapsed(&mut self, elapsed: Duration) {
        self.now = self.start + elapsed;
    }

    /// What gives the time of the world, set by the tests.
    pub fn set_wall(&mut self, wall: fn() -> Instant) {
        self.wall = wall;
    }

    pub fn set_clock(&mut self, clock: Clock) {
        self.clock = clock;
    }

    pub fn elapsed(&self) -> Duration {
        self.now.saturating_duration_since(self.start)
    }

    fn animating(&self) -> bool {
        let t = self.elapsed();
        let entrance = !self.entered && t < CURTAIN + Duration::from_millis(1200);
        // The gaze comes back from the field once the keys stop; the pictures fade in.
        let gaze = self
            .last_key
            .is_some_and(|at| t < at + ui::TYPING_GAZE + Duration::from_millis(100));
        let picture = self
            .background_at
            .is_some_and(|at| t < at + ui::PICTURE_FADE);
        let form = self
            .form
            .changed()
            .is_some_and(|at| t < at + Duration::from_millis(1200));
        let phase = match self.phase {
            Phase::Typing => false,
            Phase::Checking(_) => true,
            Phase::Refused(at, _) => t < at + ui::SHAKE + Duration::from_millis(400),
            Phase::Leaving(_) => true,
        };
        let departure = self.departure.is_some_and(|d| d.animating(t));
        let moving = self.moving.is_some_and(|m| m.running(t));
        entrance || form || phase || gaze || picture || departure || moving || self.theme.running()
    }

    /// Reads the background once the screens are known, or again for a larger screen: at the
    /// size of the largest one, in pixels.
    fn ask_background(&mut self) -> Task<Message> {
        if self.rescue {
            return Task::none();
        }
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
        crate::in_background(
            "background",
            move || crate::background::load(|key| std::env::var_os(key), needed),
            |pictures| pictures.map(Message::Background),
        )
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let frames = if self.animating() {
            window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        };
        let ticks = if self.form.shown() {
            Subscription::run(ticks).map(|(now, boot)| Message::Tick(now, boot))
        } else {
            Subscription::none()
        };
        let appearance = match appearance_config::path() {
            Some(path) => Subscription::run_with(path, |path| appearance(path)).map(Message::Theme),
            None => Subscription::none(),
        };
        Subscription::batch([
            frames,
            ticks,
            appearance,
            Subscription::run(clock).map(Message::Clock),
            Subscription::run(status_line).map(Message::Status),
            iced::event::listen_with(on_event),
        ])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Surface(id) => {
                self.surfaces.push(id);
                if self.primary.is_none() {
                    self.primary = Some(id);
                }
                return self.focus_field();
            }
            Message::Resized(id, size) => {
                // The first size of the screen of the field: its widgets exist from now on, so
                // the field takes the keyboard as soon as the form shows.
                let first = self.sizes.insert(id, size).is_none();
                let background = self.ask_background();
                if first && self.primary == Some(id) {
                    return Task::batch([background, self.focus_field()]);
                }
                return background;
            }
            Message::Rescaled(scale) => {
                self.scale = self.scale.max(scale);
                return self.ask_background();
            }
            Message::Theme(theme) => self.theme.set(theme, Instant::now()),
            Message::Here(id) => {
                if self.primary != Some(id) && self.surfaces.contains(&id) {
                    if let Some(old) = self.primary {
                        let reduced = sherlock_ui::motion::reduced();
                        self.moving = crate::moving::Move::begin(
                            self.moving,
                            old,
                            id,
                            self.elapsed(),
                            reduced,
                        );
                    }
                    self.primary = Some(id);
                    return self.focus_field();
                }
            }
            Message::Input(id, input) => return self.input(id, input),
            Message::Pressed(id) => {
                let task = self.input(id, Input::Pointer);
                if self.form.shown() && matches!(self.phase, Phase::Typing | Phase::Refused(..)) {
                    return Task::batch([task, self.focus_field()]);
                }
                return task;
            }
            Message::Typed(typed) => {
                if self.form.shown() && matches!(self.phase, Phase::Typing | Phase::Refused(..)) {
                    self.typed |= !typed.is_empty();
                    self.last_key = Some(self.elapsed());
                    self.password = edited(&self.password, &self.shown(), typed.as_str());
                    self.phase = Phase::Typing;
                    self.armed.disarm();
                    self.switch_notice = None;
                }
            }
            Message::ShowPassword => {
                self.reveal = !self.reveal;
                return self.focus_field();
            }
            Message::Submit => return self.submit(),
            Message::Checked(Ok(())) => {
                tracing::info!("unlocked");
                self.phase = Phase::Leaving(self.elapsed());
            }
            Message::Checked(Err(err)) => {
                tracing::warn!("authentication: {err}");
                let refusal = match err {
                    AuthError::Refused => Refusal::Wrong,
                    AuthError::TooManyTries => Refusal::TooMany,
                    AuthError::Unavailable(_) => Refusal::Unavailable,
                    AuthError::Busy => Refusal::Busy,
                };
                self.phase = Phase::Refused(self.elapsed(), refusal);
                return self.focus_field();
            }
            Message::Machine(_) if self.departure.is_some() => {}
            Message::Machine(machine) => {
                let now = Instant::now();
                if self.armed.click(machine, now) && crate::machine::departs(machine) {
                    if let Some(check) = self.admin_check.clone() {
                        // Other sessions open: an administrator's password first.
                        return crate::in_background(
                            "logind",
                            move || Some(check.needed(machine)),
                            move |needed| needed.map(|n| Message::AdminNeeded(machine, n)),
                        );
                    }
                    return self.update(Message::AdminNeeded(machine, false));
                } else if self.armed.get().is_none() {
                    // Confirmed (a click that only arms leaves the button armed).
                    tracing::info!(verb = machine.verb(), "machine command");
                    if machine == Machine::Sleep {
                        // Nothing typed waits for whoever opens the lid.
                        self.form.hide(self.elapsed());
                        self.clear();
                        self.asleep = true;
                    }
                    self.runner.run(machine);
                }
                if self.form.shown() {
                    return self.focus_field();
                }
            }
            Message::AdminNeeded(_, _) if self.departure.is_some() => {}
            Message::AdminNeeded(machine, false) => {
                // Sherlock waves, the screen fades to black, then the command (`depart`).
                tracing::info!(verb = machine.verb(), "machine command, after the wave");
                self.departure = Some(Departure::new(machine, self.elapsed()));
            }
            Message::AdminNeeded(machine, true) => {
                tracing::info!(
                    verb = machine.verb(),
                    "other sessions open: an administrator?"
                );
                self.admin = Some(admin::Form::new(machine));
                self.form.input(self.elapsed(), Input::Pointer);
                return self.focus_field();
            }
            Message::Admin(message) => return self.admin_message(message),
            Message::SwitchUser => return self.switch_user(),
            Message::Switched(switched) => {
                self.switching = false;
                tracing::info!(?switched, "switch user");
                if switched == Switched::Done {
                    // Another console shows: nothing typed waits here meanwhile.
                    self.form.hide(self.elapsed());
                    self.clear();
                } else {
                    self.switch_notice = Some(switched);
                    if self.form.shown() {
                        return self.focus_field();
                    }
                }
            }
            Message::Clock(clock) => {
                self.clock = clock;
                self.armed.expire(Instant::now());
            }
            Message::Tick(now, boot) => {
                self.now = now;
                // A jump of the time since boot between two ticks: the machine slept (the lid,
                // or « Veille »). The form leaves and the field empties.
                let slept = self
                    .last_boot
                    .is_some_and(|last| boot.saturating_sub(last) > form::WAKE_GAP);
                self.last_boot = Some(boot);
                if slept {
                    tracing::info!("woken up: the form leaves, the field empties");
                    if !self.rescue {
                        self.form.hide(self.elapsed());
                    }
                    self.clear();
                    return Task::none();
                }
                let busy = matches!(self.phase, Phase::Checking(_) | Phase::Leaving(_))
                    || self.admin.as_ref().is_some_and(admin::Form::checking);
                // The rescue screen keeps its field: it has nothing else to show.
                if !self.rescue && self.form.tick(self.elapsed(), busy) {
                    self.clear();
                }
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
            }
            Message::Status(status) => self.status = Some(status),
            Message::GiveUp => {
                if self.departure.is_some_and(|d| d.given_up(self.elapsed())) {
                    tracing::warn!("still here after the machine command: the screen comes back");
                    self.departure = None;
                }
            }
            Message::Frame(now) => {
                if self.first_frame(now) {
                    // The field takes the keyboard with the first frame, whatever came before.
                    return self.focus_field();
                }
                self.now = now;
                self.theme.tick(now);
                if let Some(task) = self.depart() {
                    return task;
                }
                if let Phase::Leaving(at) = self.phase
                    && self.elapsed() >= at + ui::exit_length(LAST)
                {
                    // The lock ends, then the program. THE ONLY CLEAN EXIT, AND IT UNLOCKS: the
                    // toolkit (exwlshellev) sends `unlock_and_destroy` on every clean exit while
                    // the lock is held, so `iced::exit()` and `UnLock` must never be reached but
                    // after PAM accepted the password (`Checked(Ok)`). An error ends the program
                    // without a clean exit (`main` aborts on a panic): the compositor keeps the
                    // session locked. `tests/render.rs` checks it.
                    return Task::done(Message::UnLock).chain(iced::exit());
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// A message of the form of the administrator's password.
    fn admin_message(&mut self, message: admin::Message) -> Task<Message> {
        // An input: the form stays (`form::FORM_TIMEOUT` counts from it).
        let elapsed = self.elapsed();
        let Some(form) = self.admin.as_mut() else {
            return Task::none();
        };
        let effect = form.update(message);
        self.form.input(elapsed, Input::Pointer);
        match effect {
            Effect::None => self.focus_field(),
            Effect::Leave(machine, password) => {
                let Some(check) = self.admin_check.clone() else {
                    return Task::none();
                };
                crate::in_background(
                    "polkit",
                    move || Some(check.leave(machine, password)),
                    |done| done.map(|d| Message::Admin(admin::Message::Done(d))),
                )
            }
            Effect::Close => {
                self.admin = None;
                self.focus_field()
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

    /// « Changer d'utilisateur »: `sherlockos-switch-user` on a thread of its own; once at a
    /// time, never while the machine is leaving.
    fn switch_user(&mut self) -> Task<Message> {
        let Some(switcher) = self.switcher.clone() else {
            return Task::none();
        };
        if self.switching || self.departure.is_some() {
            return Task::none();
        }
        tracing::info!("switch user asked");
        self.switching = true;
        self.switch_notice = None;
        self.armed.disarm();
        let switch = crate::in_background(
            "switch-user",
            move || Some(switcher.switch()),
            |switched| switched.map(Message::Switched),
        );
        if self.form.shown() {
            return Task::batch([switch, self.focus_field()]);
        }
        switch
    }

    /// Runs the restart or power off once the screen is black, and wakes up when it should have
    /// happened long ago.
    fn depart(&mut self) -> Option<Task<Message>> {
        let now = self.elapsed();
        let departure = self.departure.as_mut()?;
        if !departure.due(now) {
            return None;
        }
        self.runner.run(departure.machine);
        let wait = departure.give_up_in(now);
        Some(Task::perform(crate::machine::after(wait), |()| {
            Message::GiveUp
        }))
    }

    /// The first frame, at `now`: a lock screen slower than the curtain starts its entrance
    /// from it, so that it is seen whole. `true` for the first one.
    fn first_frame(&mut self, now: Instant) -> bool {
        if std::mem::replace(&mut self.drawn, true) {
            return false;
        }
        if !self.rescue
            && now.saturating_duration_since(self.start) > CURTAIN
            && let Some(start) = now.checked_sub(CURTAIN)
        {
            self.start = start;
        }
        true
    }

    /// A key, a click or the pointer on the surface `id`.
    fn input(&mut self, id: window::Id, input: Input) -> Task<Message> {
        // At rest, the clock of the animations stopped with the last frame: an input counts
        // from the time of the world, or the form would come in the past, skip its entrance and
        // leave at the next tick, as if `FORM_TIMEOUT` had passed (Q-44).
        self.now = self.now.max((self.wall)());
        self.asleep = false;
        let key = matches!(input, Input::Key { .. });
        // The rescue screen always shows its field: the keys go there, the pointer picks it.
        if self.rescue {
            return match key {
                true => Task::none(),
                false => self.update(Message::Here(id)),
            };
        }
        let mut task = Task::none();
        if !key {
            task = self.update(Message::Here(id));
        }
        if !self.form.shown() {
            // Nothing of what is typed: only that an input came to the lock at rest (D-25g).
            tracing::info!(key, "input on the lock at rest");
        } else if let Input::Key { key: k, .. } = &input {
            match *k {
                // Escape in the administrator's form: back to the password of the session.
                form::Key::Escape if self.admin.as_ref().is_some_and(|a| !a.checking()) => {
                    self.admin = None;
                    self.form.input(self.elapsed(), Input::Pointer);
                    return self.focus_field();
                }
                // Escape empties the field and leaves the form; on an empty field, it sends the
                // form away.
                form::Key::Escape
                    if !self.password.is_empty()
                        && matches!(self.phase, Phase::Typing | Phase::Refused(..)) =>
                {
                    self.password = Secret::default();
                    self.phase = Phase::Typing;
                    self.form.input(self.elapsed(), Input::Pointer);
                    return self.focus_field();
                }
                // Tab goes from the field to the buttons, and back.
                form::Key::Tab { back } => {
                    self.form.input(self.elapsed(), input);
                    self.entered = true;
                    return sherlock_ui::focus::advance(match back {
                        true => sherlock_ui::focus::Direction::Previous,
                        false => sherlock_ui::focus::Direction::Next,
                    });
                }
                _ => {}
            }
        }
        match self.form.input(self.elapsed(), input) {
            Outcome::Shown { typed } => {
                // Nothing of what is typed: only that the form came (lot D-25g).
                tracing::info!(key, "form shown");
                self.entered = false;
                self.typed = false;
                // The ticks start again with the form: no jump to compare with yet.
                self.last_boot = None;
                if let Some(typed) = typed {
                    // The key that brought the form starts the password.
                    let old = std::mem::take(&mut self.password);
                    let mut text = String::with_capacity(old.as_str().len() + typed.as_str().len());
                    text.push_str(old.as_str());
                    text.push_str(typed.as_str());
                    self.password = Secret::new(text);
                    self.typed = true;
                    self.last_key = Some(self.elapsed());
                }
                return Task::batch([task, self.focus_field()]);
            }
            Outcome::Hidden => self.clear(),
            // A key once the form shows ends its entrance.
            Outcome::Nothing => self.entered |= key,
        }
        task
    }

    fn submit(&mut self) -> Task<Message> {
        if !self.form.shown() || self.password.is_empty() || !matches!(self.phase, Phase::Typing) {
            return Task::none();
        }
        self.entered = true;
        self.phase = Phase::Checking(self.elapsed());
        // The field empties now: the password goes to PAM, and nowhere else.
        let password = std::mem::take(&mut self.password);
        tracing::info!("authentication: checking");
        // On a thread of its own, with a limit: the interface never waits for PAM (D-25f).
        let receiver = crate::pam::check_in_background(
            self.authenticator.clone(),
            &self.checking,
            self.user.clone(),
            password,
            crate::pam::TIMEOUT,
        );
        Task::perform(receiver, |result| {
            Message::Checked(
                result.unwrap_or_else(|_| Err(AuthError::Unavailable("no answer".into()))),
            )
        })
    }

    /// Progress of element `index` (0 for the time, then the bubble, the name, the pill and the
    /// machine buttons, `LAST`), from 0 to 1, times the exit. The time enters once the curtain
    /// is down; the others come with the form, 70 ms apart, and leave with it in reverse order,
    /// as they do once unlocked. A key ends the entrance. Unclamped: the spring overshoots a
    /// little.
    fn progress(&self, index: u32) -> f32 {
        let t = self.elapsed();
        let entrance = match (index, self.form.changed()) {
            (0, _) if self.entered => 1.0,
            (0, _) => Animation::new(ui::SPRING, 0.0, 1.0, CURTAIN).value(t),
            (_, None) => 0.0,
            (_, Some(_)) if self.form.shown() && self.entered => 1.0,
            (_, Some(at)) if self.form.shown() => {
                Animation::new(ui::SPRING, 0.0, 1.0, at + ui::STAGGER * (index - 1)).value(t)
            }
            (_, Some(at)) => Animation::new(
                ui::SPRING,
                1.0,
                0.0,
                at + ui::STAGGER * LAST.saturating_sub(index),
            )
            .value(t),
        };
        let exit = match self.phase {
            Phase::Leaving(at) => ui::exit(index, LAST, t.saturating_sub(at)),
            _ => 1.0,
        };
        entrance as f32 * exit
    }

    /// `progress`, between 0 and 1: an opacity (the tests read it).
    pub fn presence(&self, index: u32) -> f32 {
        self.progress(index).clamp(0.0, 1.0)
    }

    pub fn view(&self, id: window::Id) -> Element<'_, Message> {
        let colors = Colors::of(color::palette());
        if self.rescue {
            return self.rescue_view(id, &colors);
        }
        let size = self
            .sizes
            .get(&id)
            .copied()
            .unwrap_or(Size::new(1920.0, 1080.0));
        let height = size.height;
        // The form on its screen, or still leaving this one, or arriving (lot Q-62).
        let shift = self.moving.and_then(|m| m.presence(id, self.elapsed()));
        let primary = self.primary.is_none_or(|p| p == id) || shift.is_some();
        let presence = |index| self.presence(index) * shift.unwrap_or(1.0);
        let time = rise(
            column![
                text(
                    ui::date(self.clock.weekday, self.clock.day, self.clock.month)
                        .unwrap_or_default()
                )
                .size(ui::DATE_SIZE)
                .color(fade(colors.text, self.presence(0))),
                text(strings::clock(self.clock.hour, self.clock.minute))
                    .size(ui::clock_size(height))
                    .color(fade(colors.text, self.presence(0))),
            ]
            .align_x(Alignment::Center),
            self.presence(0),
        );
        let mut page = column![
            Space::new().height(ui::top(height)),
            time,
            Space::new().height(Length::Fill)
        ]
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .height(Length::Fill);
        let form = self.form.shown() || self.presence(1) > 0.01 || self.presence(4) > 0.01;
        if primary && form {
            page = page
                .push(rise(self.bubble(height, &colors), presence(1)))
                .push(Space::new().height(ui::BUBBLE_GAP))
                .push(rise(
                    view::name(self.shown.as_str(), fade(colors.text, presence(2))),
                    presence(2),
                ))
                .push(Space::new().height(ui::NAME_GAP));
            page = match &self.admin {
                // Other sessions open: the warning and the administrator's password, in place
                // of the pill and the buttons (ADR 0056 amended).
                Some(admin) => {
                    let spinner = spinner(self.elapsed(), colors.text);
                    let form = admin.view(&colors, presence(3), spinner, Message::Admin);
                    page.push(rise(form, presence(3)))
                        .push(Space::new().height(ui::machine_gap(height)))
                }
                None => page
                    .push(rise(self.pill(&colors), presence(3)))
                    .push(Space::new().height(ui::HINT_GAP))
                    .push(self.hint(&colors))
                    .push(Space::new().height(ui::machine_gap(height)))
                    .push(rise(self.machines(&colors), presence(4))),
            }
            .push(Space::new().height(ui::bottom(height)));
        }
        // The pictures, faded in over the compositor's own; never a plain background.
        let opacity = self.background_at.map_or(1.0, |at| {
            view::picture_opacity(self.elapsed().saturating_sub(at))
        });
        let mut layers = stack![view::backdrop(self.background.as_ref(), opacity), page];
        if primary && form {
            let line = view::status_line(self.status.as_ref(), &colors, self.presence(4));
            layers = layers.push(view::in_corner(line));
        }
        if let Some(departure) = self.departure {
            layers = layers.push(view::black(departure.black(self.elapsed())));
        }
        layers.width(Length::Fill).height(Length::Fill).into()
    }

    /// The rescue screen: its line, and on the screen of the pointer the name and the field, in
    /// the middle of the plain background.
    fn rescue_view(&self, id: window::Id, colors: &Colors) -> Element<'_, Message> {
        let mut page = column![
            text(ui::RESCUE.get())
                .size(ui::NAME_SIZE)
                .color(colors.secondary)
        ]
        .align_x(Alignment::Center)
        .spacing(ui::NAME_GAP);
        if self.primary.is_none_or(|p| p == id) {
            page = page
                .push(
                    text(self.shown.as_str())
                        .size(ui::NAME_SIZE)
                        .font(Font {
                            weight: iced::font::Weight::Semibold,
                            ..typography::UI
                        })
                        .color(colors.text),
                )
                .push(self.pill(colors))
                .push(self.hint(colors));
        }
        let fill = colors.background;
        container(page)
            .center(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(fill.into())),
                ..container::Style::default()
            })
            .into()
    }

    /// Sherlock in his bubble (`view::bubble`, shared with the login screen); he looks down at
    /// the field while keys come in it.
    fn bubble(&self, height: f32, colors: &Colors) -> Element<'_, Message> {
        let diameter = ui::bubble(height);
        let avatar = Avatar {
            // In the light mode (« Effets visuels » other than full, lot D-26p), the still
            // picture of the boards.
            mascot: self
                .mascot
                .as_ref()
                .filter(|_| sherlock_ui::motion::effects() == sherlock_ui::motion::Effects::Full),
            mood: self.mood(),
            gaze: self
                .looks_at_field()
                .then(|| view::field_point(diameter, 0.0)),
            paused: !self.form.shown(),
        };
        view::bubble(avatar, diameter, self.progress(1), colors)
    }

    /// The pill: the field, the eye and the arrow; a circle with the spinner while PAM checks.
    fn pill(&self, colors: &Colors) -> Element<'_, Message> {
        let t = self.elapsed();
        let presence = self.presence(3);
        let (fill, edge) = (
            fade(colors.field, presence),
            fade(colors.field_border, presence),
        );
        let style = move |_: &iced::Theme| container::Style {
            background: Some(Background::Color(fill)),
            border: Border::default()
                .rounded(ui::FIELD_RADIUS)
                .width(1.0)
                .color(edge),
            ..container::Style::default()
        };
        let shrink = match self.phase {
            Phase::Checking(at) => Animation::new(ui::SPRING, 0.0, 1.0, at).value(t) as f32,
            _ => 0.0,
        };
        let width = ui::FIELD_WIDTH + (ui::FIELD_HEIGHT - ui::FIELD_WIDTH) * shrink.clamp(0.0, 1.0);
        let content: Element<'_, Message> = if let Phase::Checking(at) = self.phase {
            spinner(t.saturating_sub(at), colors.text)
        } else {
            let text_color = fade(colors.text, presence);
            let placeholder = fade(colors.placeholder, presence);
            // Read-only while the form leaves: no key goes into a field on its way out.
            let input = text_input(ui::PASSWORD.get(), self.shown().as_str())
                .id(field())
                .secure(!self.reveal)
                .on_input_maybe(
                    self.form
                        .shown()
                        .then_some(|typed| Message::Typed(Secret::new(typed))),
                )
                .on_submit(Message::Submit)
                .size(ui::FIELD_TEXT_SIZE)
                .padding(Padding::default().left(ui::FIELD_RADIUS - 4.0))
                .style(move |_, _| text_input::Style {
                    background: Background::Color(IcedColor::TRANSPARENT),
                    border: Border::default(),
                    icon: placeholder,
                    placeholder,
                    value: text_color,
                    selection: fade(colors_selection(), presence),
                });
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
        };
        let pill = container(content)
            .width(width)
            .height(ui::FIELD_HEIGHT)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(style);
        // The shake of a refusal: three swings that die out.
        let dx = match self.phase {
            Phase::Refused(at, _) => {
                let p = (t.saturating_sub(at)).as_secs_f32() / ui::SHAKE.as_secs_f32();
                if p < 1.0 {
                    ui::SHAKE_AMPLITUDE * (p * ui::SHAKES * std::f32::consts::TAU).sin() * (1.0 - p)
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        row![
            Space::new().width(ui::SHAKE_AMPLITUDE + dx),
            pill,
            Space::new().width(ui::SHAKE_AMPLITUDE - dx),
        ]
        .into()
    }

    fn field_button(&self, icon: Icon, message: Message, colors: &Colors) -> Element<'_, Message> {
        let tint = fade(colors.text, self.presence(3));
        let hover = colors.button_hover;
        // Tab reaches it; Enter or Space presses it (`sherlock_ui::focus`).
        let pressed = button(
            container(component::icon(icon, ui::FIELD_ICON, color_of(tint)))
                .center(ui::FIELD_BUTTON),
        )
        .on_press(message.clone())
        .padding(0)
        .style(move |_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                .then(|| Background::Color(hover.into())),
            border: Border::default().rounded(ui::FIELD_BUTTON / 2.0),
            ..button::Style::default()
        });
        Focusable::new(pressed, Some(message), ui::FIELD_BUTTON / 2.0).into()
    }

    /// The line under the pill: why the password was refused.
    fn hint(&self, colors: &Colors) -> Element<'_, Message> {
        let words = match self.phase {
            Phase::Refused(_, Refusal::Wrong) => ui::WRONG.get(),
            Phase::Refused(_, Refusal::TooMany) => ui::TOO_MANY.get(),
            Phase::Refused(_, Refusal::Unavailable) => ui::UNAVAILABLE.get(),
            Phase::Refused(_, Refusal::Busy) => ui::BUSY.get(),
            _ => match self.switch_notice {
                Some(Switched::NoRoom) => ui::SWITCH_NO_ROOM.get(),
                Some(Switched::Failed) => ui::SWITCH_FAILED.get(),
                _ => "",
            },
        };
        text(words)
            .size(ui::HINT_SIZE)
            .height(ui::HINT_SIZE * typography::LINE_HEIGHT)
            .color(colors.error)
            .into()
    }

    fn machines(&self, colors: &Colors) -> Element<'_, Message> {
        let mut buttons = Vec::with_capacity(4);
        if self.switcher.is_some() {
            buttons.push(self.round_button(
                Icon::Person,
                ui::SWITCH_USER.get(),
                false,
                Message::SwitchUser,
                colors,
            ));
        }
        for machine in Machine::ALL {
            let armed = self.armed.get() == Some(machine);
            let (icon, label) = match machine {
                Machine::Sleep => (Icon::Sleep, ui::SLEEP.get()),
                Machine::Reboot => (Icon::Restart, ui::REBOOT.get()),
                Machine::PowerOff => (Icon::Power, ui::POWER_OFF.get()),
            };
            let label = if armed { ui::CONFIRM.get() } else { label };
            buttons.push(self.round_button(icon, label, armed, Message::Machine(machine), colors));
        }
        row(buttons).spacing(ui::MACHINE_GAP).into()
    }

    /// A round button of the bottom row, its label under it; amber while `armed`.
    fn round_button(
        &self,
        icon: Icon,
        label: &'static str,
        armed: bool,
        message: Message,
        colors: &Colors,
    ) -> Element<'_, Message> {
        let presence = self.presence(4);
        let (fill, hover, edge) = (
            fade(if armed { colors.armed } else { colors.button }, presence),
            fade(colors.button_hover, presence),
            fade(colors.field_border, presence),
        );
        let round = button(
            container(component::icon(
                icon,
                ui::MACHINE_ICON,
                color_of(fade(colors.text, presence)),
            ))
            .center(ui::MACHINE_BUTTON),
        )
        .on_press(message.clone())
        .padding(0)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(match status {
                button::Status::Hovered | button::Status::Pressed => hover,
                _ => fill,
            })),
            border: Border::default()
                .rounded(ui::MACHINE_BUTTON / 2.0)
                .width(1.0)
                .color(edge),
            ..button::Style::default()
        });
        let mut round = Focusable::new(round, Some(message.clone()), ui::MACHINE_BUTTON / 2.0);
        if matches!(message, Message::SwitchUser) {
            round = round.id(switch_user_button());
        }
        column![
            round,
            text(label)
                .size(ui::MACHINE_LABEL_SIZE)
                .color(fade(colors.secondary, presence)),
        ]
        .spacing(6)
        .align_x(Alignment::Center)
        .into()
    }
}

fn colors_selection() -> Color {
    color::palette().selected_row
}

fn on_event(event: Event, _status: iced::event::Status, id: window::Id) -> Option<Message> {
    match event {
        Event::Mouse(mouse::Event::CursorEntered) => Some(Message::Here(id)),
        Event::Mouse(mouse::Event::CursorMoved { .. }) => Some(Message::Input(id, Input::Pointer)),
        Event::Mouse(mouse::Event::ButtonPressed(_)) => Some(Message::Pressed(id)),
        Event::Window(window::Event::Focused) => Some(Message::Here(id)),
        Event::Window(window::Event::Rescaled(scale)) => Some(Message::Rescaled(scale)),
        Event::Window(window::Event::Resized(size) | window::Event::Opened { size, .. }) => {
            Some(Message::Resized(id, size))
        }
        Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            text,
            modifiers,
            ..
        }) => {
            let key = match key {
                keyboard::Key::Named(keyboard::key::Named::Tab) => form::Key::Tab {
                    back: modifiers.shift(),
                },
                keyboard::Key::Named(keyboard::key::Named::Space) => form::Key::Space,
                keyboard::Key::Named(keyboard::key::Named::Enter) => form::Key::Enter,
                keyboard::Key::Named(keyboard::key::Named::Escape) => form::Key::Escape,
                _ => form::Key::Other,
            };
            let text = text.map(|t| Secret::new(t.to_string()));
            Some(Message::Input(id, Input::Key { key, text }))
        }
        _ => None,
    }
}

/// The themes of the appearance file, followed on a thread of its own.
fn appearance(path: &std::path::Path) -> mpsc::UnboundedReceiver<color::Theme> {
    let (sender, receiver) = mpsc::unbounded();
    let follow = appearance_config::follow_themes(path.to_path_buf(), move |theme| {
        sender.unbounded_send(theme).is_ok()
    });
    if let Err(error) = follow {
        tracing::warn!(%error, "the lock screen will not follow the appearance file");
    }
    receiver
}

/// The time since boot, suspension included (`CLOCK_BOOTTIME`); zero if it cannot be read.
fn since_boot() -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `clock_gettime` writes into `time`, a valid timespec owned here.
    let status = unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut time) };
    if status != 0 {
        return Duration::ZERO;
    }
    let secs = u64::try_from(time.tv_sec).unwrap_or(0);
    let nanos = u32::try_from(time.tv_nsec).unwrap_or(0);
    Duration::new(secs, nanos)
}

/// A tick every second, with the time since boot, from a thread of its own, while the
/// subscription lives.
fn ticks() -> mpsc::UnboundedReceiver<(Instant, Duration)> {
    let (sender, receiver) = mpsc::unbounded();
    let spawned = std::thread::Builder::new()
        .name("ticks".into())
        .spawn(move || {
            while sender
                .unbounded_send((Instant::now(), since_boot()))
                .is_ok()
            {
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    if let Err(err) = spawned {
        tracing::warn!("ticks: {err}");
    }
    receiver
}

/// The network, the layout and the battery of the bottom corner (lot D-25i).
pub fn status_line() -> mpsc::UnboundedReceiver<Status> {
    crate::status::watch(crate::status::Sources::machine())
}

/// The time, read again every few seconds on a thread of its own: sent when the minute changes.
pub fn clock() -> mpsc::UnboundedReceiver<Clock> {
    let (sender, receiver) = mpsc::unbounded();
    let spawned = std::thread::Builder::new()
        .name("clock".into())
        .spawn(move || {
            let mut last = None;
            loop {
                let now = Clock::now();
                if now.is_some() && now != last {
                    last = now;
                    if let Some(now) = now
                        && sender.unbounded_send(now).is_err()
                    {
                        return;
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    if let Err(err) = spawned {
        tracing::warn!("clock: {err}");
    }
    receiver
}

#[cfg(test)]
mod field_tests {
    use super::*;

    /// The field holds masks only; its edits land on the password (lot D-25m).
    #[test]
    fn the_hidden_field_holds_masks_and_its_edits_reach_the_password() {
        let password = Secret::new("abc".into());
        let shown = Secret::new(masks(3));
        let edit = |new: String| edited(&password, &shown, &new).as_str().to_owned();
        // Typed at the end, at the start, in the middle; several characters pasted.
        assert_eq!(edit(format!("{}d", masks(3))), "abcd");
        assert_eq!(edit(format!("é{}", masks(3))), "éabc");
        let m = masks(3);
        let m: Vec<char> = m.chars().collect();
        assert_eq!(edit(format!("{}X{}{}", m[0], m[1], m[2])), "aXbc");
        assert_eq!(edit(format!("{}{}€€{}", m[0], m[1], m[2])), "ab€€c");
        // Erased at the end, at the start, in the middle, all of it; a selection replaced.
        assert_eq!(edit(masks(2)), "ab");
        assert_eq!(edit(format!("{}{}", m[1], m[2])), "bc");
        assert_eq!(edit(format!("{}{}", m[0], m[2])), "ac");
        assert_eq!(edit(String::new()), "");
        assert_eq!(edit(format!("{}z", m[0])), "az");
        // From an empty field.
        let empty = Secret::default();
        assert_eq!(edited(&empty, &empty, "pw").as_str(), "pw");
    }

    #[test]
    fn the_revealed_field_edits_the_password_itself() {
        let password = Secret::new("motdepasse".into());
        let shown = Secret::new("motdepasse".into());
        assert_eq!(edited(&password, &shown, "motdepase").as_str(), "motdepase");
        assert_eq!(
            edited(&password, &shown, "motdepasse!").as_str(),
            "motdepasse!"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoPam;

    impl Authenticator for NoPam {
        fn check(&self, _: &str, _: Secret) -> Result<(), AuthError> {
            Err(AuthError::Refused)
        }
    }

    struct NoRunner;

    impl Runner for NoRunner {
        fn run(&self, _: Machine) {}
    }

    fn lock() -> Lock {
        Lock::new("camille".into(), Arc::new(NoPam), Arc::new(NoRunner))
    }

    /// The author's lock screen showed the login name (lot Q-107): the full name is shown, the
    /// login name is still the one PAM checks.
    #[test]
    fn the_full_name_is_shown_and_the_login_name_checked() {
        let lock = lock().with_shown_name("Camille Martin");
        assert_eq!(lock.shown, "Camille Martin");
        assert_eq!(lock.user, "camille");
        let lock = lock.rescue();
        assert_eq!(lock.shown, "Camille Martin");
    }

    #[test]
    fn without_a_full_name_the_login_name_is_shown() {
        assert_eq!(lock().shown, "camille");
        assert_eq!(lock().with_shown_name("  ").shown, "camille");
    }
}
