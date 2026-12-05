//! The application: its state, its messages and what each one changes. A setting changed is
//! written to its file at once, or `SAVE_DELAY` after the last step of a slider; the program
//! that reads the file follows it live.

use std::collections::HashMap;
use std::ffi::OsString;
use std::sync::Arc;
use std::time::{Duration, Instant};

use appearance_config::{Mode, TimeOfDay};
use desktop_config::keyboard as keyboard_config;
use desktop_config::touchpad::{self, Click, SwipeDown};
use dock_config::{AutoHide, Position};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{image, operation};
use iced::{Event, Subscription, Task, event, window};
use sherlock_ui::color::{Theme, ThemeFade};
use sherlock_ui::control_room::{self as cr, texts};
use sherlock_ui::focus;
use sherlock_ui::motion::{Animation, Fade, SCALE_PRECISION};
use sherlock_ui::{dock, wallpapers};

use mime_apps::Catalog;
use system_services::Problem;
use system_services::audio::{Device, Pactl};

use crate::apps::{self, Choice, Kind};
use crate::displays;
use crate::pages::displays::{Change as DisplayChange, Displays};
use crate::pages::network::{Change as NetworkChange, Net};
use crate::search::{self, Hit, Page, Setting};
use crate::settings::{File, Paths, Settings};
use crate::sound::{self, Audio};
use crate::thumbnails;

/// Identifier of the search field.
pub const SEARCH: &str = "search";

/// What the application starts with.
#[derive(Debug, Clone)]
pub struct Config {
    pub paths: Paths,
    pub page: Page,
}

impl Config {
    /// The files of the environment, the first page open. `None` without a home folder.
    pub fn from_env() -> Option<Self> {
        Some(Self {
            paths: Paths::from_env()?,
            page: Page::Appearance,
        })
    }
}

/// An hour of the automatic theme, in minutes since midnight, as a dropdown menu shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hour(pub u32);

impl std::fmt::Display for Hour {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&texts::hour(self.0))
    }
}

/// A delay before the lock, in minutes (0: never), as a dropdown menu shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Delay(pub u32);

impl std::fmt::Display for Delay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            0 => f.write_str(texts::NEVER.get()),
            60 => f.write_str(texts::ONE_HOUR.get()),
            n => f.write_str(&texts::minutes(n)),
        }
    }
}

/// The card that renders the session, in its menu (lot D-40).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainCardChoice(pub desktop_config::graphics::MainCard);

impl std::fmt::Display for MainCardChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let at = desktop_config::graphics::MainCard::ALL
            .iter()
            .position(|m| *m == self.0)
            .unwrap_or(0);
        f.write_str(texts::MAIN_CARDS[at].get())
    }
}

/// The seconds the screens darken before the lock (lot D-25o): « Non » for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Warning(pub u32);

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            0 => f.write_str(texts::NO_WARNING.get()),
            n => f.write_str(&texts::seconds(n)),
        }
    }
}

/// The warnings the lock page offers, and `current` if it is another one.
pub(crate) fn warnings(current: u32) -> Vec<Warning> {
    let mut warnings: Vec<Warning> = cr::LOCK_WARNINGS.iter().copied().map(Warning).collect();
    if !warnings.contains(&Warning(current)) {
        warnings.push(Warning(current));
        warnings.sort_by_key(|w| w.0);
    }
    warnings
}

/// A change of Sherlock's alerts (lot A-22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alert {
    Disk(bool),
    DiskPercent(Percent),
    Units(bool),
    Battery(bool),
    BatteryPercent(Percent),
    Updates(bool),
}

/// A presence of Sherlock on or off (lot A-24c, `sherlock.conf`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Panel(bool),
    Companion(bool),
    Bar(bool),
    /// The outfit by the date (lot M-02).
    Seasons(bool),
}

/// A threshold in percent, as the menus show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Percent(pub u8);

impl std::fmt::Display for Percent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&texts::threshold(self.0))
    }
}

/// The thresholds of `offered`, and `current` if it is another one, in order.
pub(crate) fn percents(offered: &[u8], current: u8) -> Vec<Percent> {
    let mut all: Vec<u8> = offered.to_vec();
    if !all.contains(&current) {
        all.push(current);
        all.sort_unstable();
    }
    all.into_iter().map(Percent).collect()
}

/// The delays the lock page offers, and `current` if it is another one.
pub(crate) fn delays(current: u32) -> Vec<Delay> {
    let mut delays: Vec<Delay> = cr::LOCK_DELAYS.iter().copied().map(Delay).collect();
    if !delays.contains(&Delay(current)) {
        delays.push(Delay(current));
        // « Jamais » stays last.
        delays.sort_by_key(|d| if d.0 == 0 { u32::MAX } else { d.0 });
    }
    delays
}

/// A keyboard layout of the menu: the system's, one of `KEYBOARD_LAYOUTS` (its index), or
/// another one written in the file, which the menu shows but does not offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutChoice {
    System,
    Known(usize),
    Other,
}

impl LayoutChoice {
    /// The choice that `config` holds: its first layout (lot I-07: the others are on the
    /// « Langue et région » page).
    pub(crate) fn of(config: &keyboard_config::Config) -> Self {
        match keyboards(config).first() {
            None => Self::System,
            Some((layout, variant)) => {
                known_layout(layout, variant).map_or(Self::Other, Self::Known)
            }
        }
    }

    /// What the menu offers: the system's, then every known layout.
    pub(crate) fn offered() -> Vec<Self> {
        let known = (0..cr::KEYBOARD_LAYOUTS.len()).map(Self::Known);
        std::iter::once(Self::System).chain(known).collect()
    }
}

impl std::fmt::Display for LayoutChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Self::System => texts::SYSTEM_LAYOUT.get(),
            Self::Known(i) => cr::KEYBOARD_LAYOUTS.get(*i).map_or("", |(_, _, n)| n.get()),
            Self::Other => texts::OTHER_LAYOUT.get(),
        };
        f.write_str(name)
    }
}

/// The index in `KEYBOARD_LAYOUTS` of a layout and its variant.
pub(crate) fn known_layout(layout: &str, variant: &str) -> Option<usize> {
    cr::KEYBOARD_LAYOUTS
        .iter()
        .position(|(l, v, _)| *l == layout && *v == variant)
}

/// The layouts of `config`, in order: xkb's lists, `fr,us` with the variants `,intl`.
pub(crate) fn keyboards(config: &keyboard_config::Config) -> Vec<(String, String)> {
    let Some(layouts) = &config.layout else {
        return Vec::new();
    };
    let variants: Vec<&str> = config.variant.split(',').collect();
    layouts
        .split(',')
        .enumerate()
        .map(|(i, l)| {
            (
                l.to_owned(),
                variants.get(i).copied().unwrap_or("").to_owned(),
            )
        })
        .collect()
}

/// `config` with the layouts `list`: none leaves the system's.
fn set_keyboards(config: &mut keyboard_config::Config, list: &[(String, String)]) {
    if list.is_empty() {
        config.layout = None;
        config.variant.clear();
        return;
    }
    config.layout = Some(
        list.iter()
            .map(|(l, _)| l.as_str())
            .collect::<Vec<_>>()
            .join(","),
    );
    let variants: Vec<&str> = list.iter().map(|(_, v)| v.as_str()).collect();
    config.variant = if variants.iter().all(|v| v.is_empty()) {
        String::new()
    } else {
        variants.join(",")
    };
}

/// A time zone of the menu: its name, what it shows (« Paris · France (UTC+1) ») and the words
/// it is found by (its cities and countries, without accents).
#[derive(Debug, Clone)]
pub struct ZoneChoice {
    pub zone: String,
    pub label: String,
    pub words: String,
}

impl PartialEq for ZoneChoice {
    fn eq(&self, other: &Self) -> bool {
        self.zone == other.zone
    }
}

impl std::fmt::Display for ZoneChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

impl ZoneChoice {
    /// `zone` shown with the offset it has now; its countries, the main one first.
    pub fn new(zone: &str, countries: &[String], offset: Option<i32>) -> Self {
        let label = texts::zone_label(zone, countries.first().map(String::as_str), offset);
        let mut words = vec![label.clone(), zone.replace('_', " ")];
        words.extend(countries.iter().map(|c| sherlock_ui::i18n::country_name(c)));
        Self {
            zone: zone.to_owned(),
            label,
            words: fold(&words.join(" ")),
        }
    }

    /// Whether every word of `filter` is found in its words.
    pub fn matches(&self, filter: &str) -> bool {
        fold(filter)
            .split_whitespace()
            .all(|word| self.words.contains(word))
    }
}

/// `text` in lower case, without accents: what a search compares.
pub(crate) fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ș' | 'ş' => 's',
            'ț' | 'ţ' => 't',
            '’' | '\'' | '-' => ' ',
            c => c,
        })
        .collect()
}

/// The zones of the list at `list`, each with its offset of now read from `zoneinfo`.
pub(crate) fn zone_choices(list: &std::path::Path, zoneinfo: &std::path::Path) -> Vec<ZoneChoice> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    system_services::time::zones_with_countries(list)
        .iter()
        .map(|(zone, countries)| {
            let offset = system_services::time::offset(zoneinfo, zone, now);
            ZoneChoice::new(zone, countries, offset)
        })
        .collect()
}

/// A choice of a list that is the system's or one of a table (`LANGUAGES`, `REGIONS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    System,
    Known(usize),
}

/// A language of the menu, a region of the menu, a keyboard to add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguagePick(pub Pick);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionPick(pub Pick);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddPick(pub Option<usize>);

impl std::fmt::Display for LanguagePick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            Pick::System => texts::SYSTEM_DEFAULT.get(),
            Pick::Known(i) => cr::LANGUAGES.get(i).map_or("", |(_, n)| n.get()),
        })
    }
}

impl std::fmt::Display for RegionPick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            Pick::System => texts::SYSTEM_DEFAULT.get(),
            Pick::Known(i) => cr::REGIONS.get(i).map_or("", |(_, n)| n.get()),
        })
    }
}

impl std::fmt::Display for AddPick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            None => texts::ADD_KEYBOARD.get(),
            Some(i) => cr::KEYBOARD_LAYOUTS.get(i).map_or("", |(_, _, n)| n.get()),
        })
    }
}

/// What the sound page knows of the devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sound {
    Loading,
    Ready(Audio),
    Unavailable,
}

/// A setting changed by the interface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    Mode(Mode),
    LightFrom(Hour),
    DarkFrom(Hour),
    Wallpaper(&'static str),
    FollowTheme(bool),
    DockSize(u8),
    Magnification(bool),
    MagnificationFactor(u8),
    AutoHide(AutoHide),
    Position(Position),
    /// Sherlock and the downloads stack in the dock, how the stack shows and opens (lot D-26l).
    DockSherlock(bool),
    StackShown(bool),
    StackView(dock_config::stack::View),
    StackDisplay(dock_config::stack::Display),
    StackSort(dock_config::stack::Sort),
    /// What the bar shows beside its icons (« Barre », lot D-26s).
    BarDate(bool),
    BarSeconds(bool),
    BarPercent(bool),
    Click(Click),
    TapToClick(bool),
    NaturalScroll(bool),
    Speed(u8),
    Typing(bool),
    ShowClicks(bool),
    TapAndDrag(bool),
    DragLock(bool),
    SwipeDown(SwipeDown),
    Layout(LayoutChoice),
    RepeatDelay(u8),
    RepeatRate(u8),
    LockAfter(Delay),
    LockWarning(Warning),
    /// After how long the screens go off (« Énergie », lot D-32).
    ScreenOff(Delay),
    ClipboardHistory(bool),
    ClipboardKeep(bool),
    /// Sherlock's alerts (lot A-22): a watcher on or off, a threshold.
    Alert(Alert),
    /// Where Sherlock shows itself (lot A-24c).
    Presence(Presence),
    MainCard(MainCardChoice),
    ReduceMotion(bool),
    ReduceTransparency(bool),
    IncreaseContrast(bool),
    Effects(appearance_config::Effects),
    /// « Langue et région » (lot I-07): the language and the region of the session, a layout
    /// added, removed or moved, the time zone following the location.
    InterfaceLanguage(Pick),
    Region(Pick),
    AddKeyboard(usize),
    RemoveKeyboard(usize),
    MoveKeyboard(usize, bool),
}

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
    /// A dropdown's field pressed: its list opens in a popup (lot CR-01b); a choice in it; a
    /// window closed by the compositor (a popup on a click elsewhere, or the window).
    OpenList(Box<sherlock_ui::list_button::List<Message>>),
    Picked(Box<Message>),
    WindowClosed(window::Id),
    Go(Page),
    /// « Demander à Sherlock » in the header of a page: his panel, the page named in it.
    AskSherlock(Page),
    Search(String),
    /// Enter in the search field: the first setting found.
    OpenFirst,
    Open(Setting),
    ToggleSidebar,
    Escape,
    FocusSearch,
    Focus(focus::Direction),
    Frame(Instant),
    Theme(Theme),
    Window(WindowAction),
    Thumbnails(Arc<thumbnails::Loaded>),
    /// The changes written, from off the interface thread.
    Written(Arc<Written>),
    Set(Change),
    /// The devices read, or the reason they are not.
    Audio(Result<Audio, Problem>),
    SetSound(sound::Change),
    /// `pactl` made the change at the head of the queue, and read the devices again.
    SoundSet(Result<Audio, Problem>),
    Catalog(Arc<Catalog>),
    SetApp(Kind, Choice),
    /// A settings file changed elsewhere.
    FilesChanged,
    /// The files as they are now, read off the interface thread.
    Reloaded(Arc<(Settings, Vec<File>)>),
    /// The sound devices changed elsewhere.
    SoundChanged,
    /// The « Réseau » page.
    Network(NetworkChange),
    /// Sherlock's memory on its page (lot A-23b).
    Memory(crate::memory::Change),
    /// Another `control-room` asked for a page: this window shows it.
    Show(Page),
    /// Text typed in the field where the keyboard is tried.
    TryKeys(String),
    /// Whether the default application of a kind was written.
    AppWritten(Kind, bool),
    /// The Bluetooth page: BlueZ read, an action asked or ended (lot D-26o).
    Bluetooth(crate::bluetooth::Msg),
    /// The « Énergie » page: the battery, the backlight and the profiles read, a change asked
    /// or done (lot D-32).
    Energy(crate::energy::Msg),
    KeyLight(crate::keylight::Msg),
    /// « À propos »: the system and the machine read (lot D-26e); its link to the release notes.
    About(Box<crate::about::About>),
    OpenReleaseNotes,
    /// « Mises à jour » (lot D-26k): the settings and the state read, a change, an action of
    /// the service asked.
    Updates(crate::updates::Msg),
    /// « Utilisateurs » (lot D-26r): the accounts read, a form, a change asked or ended.
    Users(crate::users::Msg),
    /// « Conteneurs » (lot D-26s): Docker read, a container started or stopped; its
    /// documentation opened.
    Containers(crate::containers::Msg),
    OpenDockerDocs,
    /// « Jeu et carte graphique » (lot D-26s): the cards and their drivers read, NVIDIA's
    /// modules installed.
    Graphics(crate::graphics::Msg),
    /// « Modules » (lot S-30e): the modules read, a plan asked, an addition or a removal started
    /// and followed.
    Modules(crate::modules::Msg),
    /// « Sécurité » (ADR 0059): Secure Boot's and the TPM's state read, an action asked or ended.
    Security(crate::security::Msg),
    /// « Recommandations » (lot D-60): a check read, an action of a row done.
    Recommendations(crate::recommendations::Msg),
    /// Where the page scrolls to for the setting opened: from, to.
    ScrollTo(Option<(f64, f64)>),
    /// The « Écrans » page: the compositor's screens and what is changed of them.
    Displays(DisplayChange),
    /// A time zone chosen by hand, and whether the system took it (lot I-07).
    SetTimeZone(String),
    /// The words typed to find a time zone: a city, a country.
    ZoneFilter(String),
    TimeZoneSet(bool),
}

/// Something that comes in and goes out: a spring from 0 to 1, and a fade.
#[derive(Debug, Clone, Copy)]
pub struct Slide {
    spring: Animation,
    fade: Fade,
}

impl Slide {
    pub fn at_rest(shown: bool) -> Self {
        let value = if shown { 1.0 } else { 0.0 };
        Self {
            spring: Animation::new(cr::PAGE_SPRING, value, value, Duration::ZERO),
            fade: Fade::new(value as f32, value as f32, Duration::ZERO, Duration::ZERO),
        }
    }

    /// Coming in from nothing at `now`.
    pub fn coming(now: Duration) -> Self {
        Self {
            spring: Animation::new(cr::PAGE_SPRING, 0.0, 1.0, now),
            fade: Fade::new(0.0, 1.0, now, cr::PAGE_FADE),
        }
    }

    /// Heads for shown or hidden from where it is.
    pub fn show(&mut self, now: Duration, shown: bool) {
        let target = if shown { 1.0 } else { 0.0 };
        if self.spring.target() != target {
            self.spring.retarget(now, target);
            self.fade.retarget(now, target as f32, cr::SIDEBAR_FADE);
        }
    }

    pub fn shown(&self) -> bool {
        self.spring.target() == 1.0
    }

    pub fn running(&self, now: Duration) -> bool {
        !self.fade.is_done(now) || !self.spring.is_done(now, SCALE_PRECISION)
    }

    /// From 0, hidden, to 1, in place: a little beyond on the spring's overshoot.
    pub fn progress(&self, now: Duration) -> f32 {
        self.spring.value(now) as f32
    }

    pub fn opacity(&self, now: Duration) -> f32 {
        self.fade.value(now).clamp(0.0, 1.0)
    }
}

pub struct App {
    pub(crate) paths: Paths,
    pub(crate) settings: Settings,
    pub(crate) page: Page,
    /// The page coming in.
    pub(crate) page_slide: Slide,
    /// The page going out, and since when.
    pub(crate) leaving: Option<(Page, Duration)>,
    /// The page scrolling to the setting the search opened: from, to, on a spring.
    scroll: Option<Animation>,
    /// When the results of the search came, for their staggered entrance.
    pub(crate) hits_since: Duration,
    /// Kinds of default application whose writing failed: their row says so.
    pub(crate) apps_failed: Vec<Kind>,
    pub(crate) query: String,
    pub(crate) hits: Vec<Hit>,
    /// The setting opened from the search, lit while it fades.
    pub(crate) spotlight: Option<(Setting, Fade)>,
    /// The folded sidebar, over the page in a narrow window.
    pub(crate) sidebar: Slide,
    pub(crate) thumbnails: HashMap<&'static str, image::Handle>,
    /// The installed wallpapers, once found off the interface thread.
    pub(crate) installed: Option<Vec<&'static wallpapers::Wallpaper>>,
    pub(crate) sound: Sound,
    /// The Bluetooth page's view of BlueZ (lot D-26o).
    pub(crate) bluetooth: crate::bluetooth::State,
    /// The battery, the backlight and the energy profiles (lot D-32).
    pub(crate) energy: crate::energy::Energy,
    /// The lit keyboards and other devices found: the page shows only when there are some (lot
    /// H-10).
    pub(crate) keylight: crate::keylight::KeyLight,
    /// The system and the machine, once read (« À propos », lot D-26e), and where from.
    pub(crate) about: Option<crate::about::About>,
    pub(crate) security: crate::security::View,
    /// The health checks, read at the start and as their page opens (lot D-60).
    pub(crate) recommendations: crate::recommendations::Recommendations,
    pub(crate) about_roots: crate::about::Roots,
    /// What `sherlockos-update` is set to and did (lot D-26k).
    pub(crate) updates: crate::updates::View,
    /// The accounts and what is changed of them (lot D-26r).
    pub(crate) users: crate::users::Users,
    /// Docker and its containers (lot D-26s).
    pub(crate) containers: crate::containers::Containers,
    /// The graphics cards and their drivers (lot D-26s).
    pub(crate) graphics: crate::graphics::Graphics,
    /// The modules, their plans and their runs (lot S-30e).
    pub(crate) modules: crate::modules::Modules,
    /// The installed applications and their associations, once read.
    pub(crate) catalog: Option<Arc<Catalog>>,
    /// Files that cannot be changed: unreadable, not text, or not writable. Their settings
    /// are shown dimmed, and never written.
    pub(crate) locked: Vec<File>,
    /// Changes not written yet, in their order, and when to write them.
    pending: Vec<Change>,
    /// Volumes waiting for their slider to rest.
    volumes: Vec<(Device, u8)>,
    /// What `pactl` is still to be asked, in order, the last volume of each device only, and
    /// whether it is busy: one call at a time, as the media keys do.
    pub(crate) sound_queue: Vec<sound::Change>,
    pub(crate) sound_busy: bool,
    /// What was typed in the field where the keyboard is tried.
    pub(crate) trial: String,
    save_at: Option<Instant>,
    /// The batch of changes being written, off the interface thread.
    writing: Option<Writes>,
    /// The window closes once the changes waiting are written.
    closing: bool,
    pub(crate) theme: ThemeFade,
    origin: Instant,
    /// The screens, while the « Écrans » page is open or a change waits for « Garder ».
    pub(crate) displays: Displays,
    /// The Wi-Fi, while the « Réseau » page is open.
    pub(crate) network: Net,
    /// Sherlock's memory, read when its page opens (lot A-23b).
    pub(crate) memory: crate::memory::Memory,
    /// The window opened on Wayland (`shell`), else none: iced's only window (lot CR-01).
    pub(crate) main: Option<window::Id>,
    /// The launcher's service, where « Demander à Sherlock » goes (lot A-32).
    pub(crate) sherlock_socket: Option<std::path::PathBuf>,
    /// The open dropdown list, in its popup (lot CR-01b).
    pub(crate) list: Option<(window::Id, sherlock_ui::list_button::List<Message>)>,
    /// The time zones offered, the system's, and whether the last one chosen was refused
    /// (« Langue et région », lot I-07).
    pub(crate) zones: Vec<ZoneChoice>,
    pub(crate) zone_filter: String,
    pub(crate) zone: Option<String>,
    pub(crate) zone_refused: bool,
}

impl App {
    /// Opens the window on Wayland (`shell::run`, lot CR-01).
    pub fn open_window(
        &mut self,
        settings: iced_exwlshell::actions::IcedXdgWindowSettings,
    ) -> Task<Message> {
        let (id, open) = Message::base_window_open(settings);
        self.main = Some(id);
        open
    }

    /// `act` on the window: the one opened on Wayland, else iced's only window.
    fn on_window(
        &self,
        act: impl Fn(window::Id) -> Task<Message> + Send + 'static,
    ) -> Task<Message> {
        match self.main {
            Some(id) => act(id),
            None => window::latest().and_then(act),
        }
    }

    /// The view of a window of the Wayland daemon: the main window, or a dropdown's list. Its
    /// fields have the primary selection (lot E-17).
    pub fn view_window(&self, window: window::Id) -> iced::Element<'_, Message> {
        sherlock_ui::primary::primary(self.list_view(window).unwrap_or_else(|| self.view())).into()
    }

    pub fn new(config: Config) -> (Self, Task<Message>) {
        let (settings, locked) = Settings::load(&config.paths);
        let dirs = config.paths.wallpaper_dirs.clone();
        let app = Self {
            main: None,
            sherlock_socket: sherlock_ui::ask::session_socket(),
            list: None,
            paths: config.paths,
            settings,
            page: config.page,
            page_slide: Slide::at_rest(true),
            leaving: None,
            scroll: None,
            hits_since: Duration::ZERO,
            apps_failed: Vec::new(),
            query: String::new(),
            hits: Vec::new(),
            spotlight: None,
            sidebar: Slide::at_rest(false),
            thumbnails: HashMap::new(),
            installed: None,
            sound: Sound::Loading,
            bluetooth: crate::bluetooth::State::default(),
            energy: crate::energy::Energy::default(),
            keylight: crate::keylight::KeyLight::default(),
            about: None,
            security: crate::security::View::default(),
            recommendations: crate::recommendations::Recommendations::default(),
            about_roots: crate::about::Roots::default(),
            updates: crate::updates::View::default(),
            users: crate::users::Users::default(),
            containers: crate::containers::Containers::default(),
            graphics: crate::graphics::Graphics::default(),
            modules: crate::modules::Modules::default(),
            catalog: None,
            locked,
            sound_queue: Vec::new(),
            sound_busy: false,
            trial: String::new(),
            pending: Vec::new(),
            volumes: Vec::new(),
            save_at: None,
            writing: None,
            closing: false,
            theme: ThemeFade::default(),
            origin: Instant::now(),
            displays: Displays::new(crate::pages::displays::has_nvidia()),
            network: Net::default(),
            memory: crate::memory::Memory::at(sherlock_memory::default_path()),
            zones: zone_choices(
                std::path::Path::new(system_services::time::ZONES),
                std::path::Path::new(system_services::time::ZONEINFO),
            ),
            zone_filter: String::new(),
            zone: system_services::time::current(std::path::Path::new(
                system_services::time::LOCALTIME,
            )),
            zone_refused: false,
        };
        let load = Task::perform(async move { thumbnails::load(&dirs) }, |found| {
            Message::Thumbnails(Arc::new(found))
        });
        let pactl = app.pactl();
        let audio = Task::perform(async move { sound::read(&pactl) }, Message::Audio);
        let catalog = app.load_catalog();
        let mut app = app;
        let bluetooth = match app.page {
            Page::Bluetooth => app.bluetooth.open().map(Message::Bluetooth),
            _ => Task::none(),
        };
        let network = match app.page == Page::Network {
            true => app.open_network(),
            false => Task::none(),
        };
        let about = match app.page == Page::About {
            true => app.read_about(),
            false => Task::none(),
        };
        let energy = match app.page == Page::Energy {
            true => app.energy.update(crate::energy::Msg::Tick),
            false => Task::none(),
        };
        let energy = energy.map(Message::Energy);
        // Which lit devices there are, to show or hide their page.
        let keylight = app
            .keylight
            .update(crate::keylight::Msg::Detect)
            .map(Message::KeyLight);
        let updates = match app.page == Page::Updates {
            true => Task::batch([
                app.updates.update(crate::updates::Msg::Tick),
                app.updates.update(crate::updates::Msg::ReadExtras),
            ]),
            false => Task::none(),
        };
        let updates = updates.map(Message::Updates);
        let users = match app.page == Page::Users {
            true => app.users.update(crate::users::Msg::Tick),
            false => Task::none(),
        };
        let users = users.map(Message::Users);
        let opened = app.opened(app.page);
        // The sidebar counts what the checks found, whatever page is open.
        let health = app
            .recommendations
            .update(crate::recommendations::Msg::Refresh)
            .map(Message::Recommendations);
        (
            app,
            Task::batch([
                load, audio, catalog, bluetooth, network, about, energy, keylight, updates, users,
                opened, health,
            ]),
        )
    }

    /// Whether `page` is in the sidebar: all of them, but « Éclairage du clavier », which
    /// waits for a lit device (lot H-10).
    pub(crate) fn page_shown(&self, page: Page) -> bool {
        page != Page::KeyLight || self.keylight.found()
    }

    /// The sidebar's sections with the pages shown.
    pub(crate) fn sections(&self) -> Vec<(search::Section, Vec<Page>)> {
        Page::sections()
            .into_iter()
            .map(|(section, pages)| {
                let shown = pages.into_iter().filter(|p| self.page_shown(*p)).collect();
                (section, shown)
            })
            .filter(|(_, pages): &(_, Vec<Page>)| !pages.is_empty())
            .collect()
    }

    fn pactl(&self) -> Pactl {
        Pactl {
            program: self.paths.pactl.clone(),
        }
    }

    /// Reads the applications and their associations off the interface thread.
    fn load_catalog(&self) -> Task<Message> {
        let (dirs, desktops, locales) = (
            self.paths.apps.clone(),
            self.paths.desktops.clone(),
            self.paths.locales.clone(),
        );
        Task::perform(
            async move { Arc::new(Catalog::load(dirs, &desktops, &locales)) },
            Message::Catalog,
        )
    }

    /// What the pages of lot D-26s read as they open: Docker, its containers and the room
    /// they take; the graphics cards and their drivers.
    fn opened(&mut self, page: Page) -> Task<Message> {
        match page {
            Page::Containers => {
                let open = crate::containers::Msg::Open;
                self.containers.update(open).map(Message::Containers)
            }
            Page::Graphics => {
                let open = crate::graphics::Msg::Open;
                self.graphics.update(open).map(Message::Graphics)
            }
            Page::Modules => {
                let open = crate::modules::Msg::Open;
                self.modules.update(open).map(Message::Modules)
            }
            // Secure Boot's and the TPM's state, read as the page opens (ADR 0059).
            Page::Security => {
                let read = crate::security::Msg::Read;
                self.security.update(read).map(Message::Security)
            }
            // The checks, read again unless a round is still under way (the start's).
            Page::Recommendations if !self.recommendations.checking() => self
                .recommendations
                .update(crate::recommendations::Msg::Refresh)
                .map(Message::Recommendations),
            _ => Task::none(),
        }
    }

    /// Reads the system and the machine off the interface thread.
    fn read_about(&self) -> Task<Message> {
        let roots = self.about_roots.clone();
        Task::perform(async move { crate::about::read(&roots) }, |about| {
            Message::About(Box::new(about))
        })
    }

    /// The default browser's command that opens the release notes of the system whose home
    /// is `home` (`HOME_URL` of `os-release`): none without a home or a browser.
    pub(crate) fn browser_for(&self, home: Option<&str>) -> Option<(OsString, Vec<OsString>)> {
        self.browser_on(&format!("{}/releases", home?.trim_end_matches('/')))
    }

    /// The default browser's command that opens `url`: none without a browser.
    pub(crate) fn browser_on(&self, url: &str) -> Option<(OsString, Vec<OsString>)> {
        let catalog = self.catalog.as_ref()?;
        let browser = catalog.default_for("x-scheme-handler/https")?;
        catalog.command(browser, &[std::path::PathBuf::from(url)])
    }

    /// Time on the clock of the animations.
    pub(crate) fn now(&self) -> Duration {
        self.origin.elapsed()
    }

    pub fn title(&self) -> String {
        texts::APP_NAME.get().to_owned()
    }

    fn animating(&self) -> bool {
        let now = self.now();
        self.page_slide.running(now)
            || self.leaving.is_some()
            || self.scroll.is_some()
            || self.hits_since + cr::HITS_ENTRANCE > now
            || self.sidebar.running(now)
            || self.spotlight.is_some()
            || self.theme.running()
            || self.save_at.is_some()
            || self.displays.confirm.is_some()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let frames = if self.animating() {
            window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        };
        let tab = keyboard::listen()
            .filter_map(focus::tab)
            .map(Message::Focus);
        let keys = event::listen_with(|event, _, _| match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                match key.as_ref() {
                    Key::Named(Named::Escape) => Some(Message::Escape),
                    Key::Character("f") if modifiers.command() => Some(Message::FocusSearch),
                    _ => None,
                }
            }
            Event::Window(window::Event::CloseRequested) => {
                Some(Message::Window(WindowAction::Close))
            }
            _ => None,
        });
        let appearance = Subscription::run_with(self.paths.appearance.clone(), |path| {
            let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
            let follow = appearance_config::follow_themes(path.clone(), move |theme| {
                sender.unbounded_send(theme).is_ok()
            });
            if let Err(error) = follow {
                tracing::warn!(%error, "Control Room will not follow the appearance file");
            }
            receiver
        })
        .map(Message::Theme);
        // Its own Wayland connection, only while the screens are shown or a change waits.
        let screens = match self.page == Page::Displays || self.displays.confirm.is_some() {
            true => Subscription::run(follow_screens)
                .map(|e| Message::Displays(DisplayChange::Event(e))),
            false => Subscription::none(),
        };
        // Changes made elsewhere: the files, and the sound while its page is open.
        let files = Subscription::run_with(self.followed_files(), crate::follow::files)
            .map(|()| Message::FilesChanged);
        let sound = match self.page == Page::Sound {
            true => Subscription::run_with(self.paths.pactl.clone(), crate::follow::sound)
                .map(|()| Message::SoundChanged),
            false => Subscription::none(),
        };
        let bluetooth = if self.page == Page::Bluetooth {
            Subscription::run(crate::bluetooth::changes).map(Message::Bluetooth)
        } else {
            Subscription::none()
        };
        // The networks around, read again while their page is open; the pages other
        // `control-room` ask for.
        let network = match self.page == Page::Network {
            true => Subscription::run_with((), crate::network::ticks)
                .map(|()| Message::Network(NetworkChange::Tick)),
            false => Subscription::none(),
        };
        // The battery and the brightness, read again while their page is open (lot D-32).
        let energy = match self.page == Page::Energy {
            true => Subscription::run_with((), crate::energy::ticks)
                .map(|()| Message::Energy(crate::energy::Msg::Tick)),
            false => Subscription::none(),
        };
        // The settings and the state of the updates, read again while their page is open.
        let updates = match self.page == Page::Updates {
            true => Subscription::run_with((), crate::energy::ticks)
                .map(|()| Message::Updates(crate::updates::Msg::Tick)),
            false => Subscription::none(),
        };
        // Docker's containers and the cards' sleep, read again while their page is open (lot
        // D-26s).
        let containers = match self.page == Page::Containers {
            true => Subscription::run_with((), crate::energy::ticks)
                .map(|()| Message::Containers(crate::containers::Msg::Tick)),
            false => Subscription::none(),
        };
        let graphics = match self.page == Page::Graphics {
            true => Subscription::run_with((), crate::energy::ticks)
                .map(|()| Message::Graphics(crate::graphics::Msg::Tick)),
            false => Subscription::none(),
        };
        // A module's run, followed while its page is open (lot S-30e).
        let modules = match self.page == Page::Modules {
            true => Subscription::run_with((), crate::energy::ticks)
                .map(|()| Message::Modules(crate::modules::Msg::Tick)),
            false => Subscription::none(),
        };
        let asked = Subscription::run(crate::instance::asked).map(Message::Show);
        // A popup the compositor closed, or the window (lot CR-01b).
        let closed = window::close_events().map(Message::WindowClosed);
        Subscription::batch([
            frames, tab, keys, appearance, screens, files, sound, bluetooth, network, energy,
            updates, containers, graphics, modules, asked, closed,
        ])
    }

    /// The files Control Room shows, followed while it is open.
    fn followed_files(&self) -> crate::follow::Files {
        let mut files: Vec<_> = File::ALL
            .iter()
            .map(|f| self.paths.of(*f).to_owned())
            .collect();
        files.push(self.paths.apps.config_home.join("mimeapps.list"));
        crate::follow::Files(files)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let before = self.page;
        let task = self.handle(message);
        // The Bluetooth page reads BlueZ and scans while it is open, and stops when it is left.
        let follow = match (before == Page::Bluetooth, self.page == Page::Bluetooth) {
            (false, true) => self.bluetooth.open(),
            (true, false) => self.bluetooth.close(),
            _ => Task::none(),
        };
        Task::batch([task, follow.map(Message::Bluetooth)])
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        let now = self.now();
        match message {
            Message::Bluetooth(message) => {
                return self.bluetooth.update(message).map(Message::Bluetooth);
            }
            Message::Go(page) => return self.go(page),
            Message::AskSherlock(page) => {
                let request = sherlock_ui::t!("sherlock-ask-help", topic = page.name());
                sherlock_ui::ask::ask_at(self.sherlock_socket.clone(), request);
            }
            Message::Show(page) => {
                let shown = self.go(page);
                let raise = self.on_window(window::gain_focus);
                return Task::batch([shown, raise]);
            }
            Message::Network(change) => return self.update_network(change),
            Message::About(about) => self.about = Some(*about),
            Message::OpenReleaseNotes => {
                let home = self.about.as_ref().and_then(|a| a.home.clone());
                if let Some((program, args)) = self.browser_for(home.as_deref()) {
                    return Task::future(async move {
                        crate::about::launch(program, args);
                    })
                    .discard();
                }
            }
            Message::Energy(message) => {
                return self.energy.update(message).map(Message::Energy);
            }
            Message::KeyLight(message) => {
                return self.keylight.update(message).map(Message::KeyLight);
            }
            Message::Updates(message) => {
                return self.updates.update(message).map(Message::Updates);
            }
            Message::Users(message) => {
                return self.users.update(message).map(Message::Users);
            }
            Message::Containers(message) => {
                return self.containers.update(message).map(Message::Containers);
            }
            Message::OpenDockerDocs => {
                if let Some((program, args)) = self.browser_on(crate::containers::DOCS) {
                    return Task::future(async move {
                        crate::about::launch(program, args);
                    })
                    .discard();
                }
            }
            Message::Graphics(message) => {
                return self.graphics.update(message).map(Message::Graphics);
            }
            Message::Modules(message) => {
                return self.modules.update(message).map(Message::Modules);
            }
            Message::Security(message) => {
                return self.security.update(message).map(Message::Security);
            }
            Message::Recommendations(message) => {
                return self
                    .recommendations
                    .update(message)
                    .map(Message::Recommendations);
            }
            Message::Memory(change) => return self.memory.update(change),
            Message::Search(query) => {
                // A page hidden (no lit device) holds nothing to find.
                let mut hits = search::search(&query);
                hits.retain(|hit| self.page_shown(hit.setting.page()));
                // A new list of results comes in, one after the other.
                if hits
                    .iter()
                    .map(|h| h.setting)
                    .ne(self.hits.iter().map(|h| h.setting))
                {
                    self.hits_since = now;
                }
                self.hits = hits;
                self.query = query;
            }
            Message::OpenFirst => {
                if let Some(hit) = self.hits.first() {
                    return self.update(Message::Open(hit.setting));
                }
            }
            Message::Open(setting) => {
                let opened = self.go(setting.page());
                let fade = Fade::new(1.0, 0.0, now, cr::SPOTLIGHT);
                self.spotlight = Some((setting, fade));
                // The page scrolls to the setting, once it is laid out.
                let scroll = crate::scroll::find(setting).map(Message::ScrollTo);
                return Task::batch([opened, scroll]);
            }
            Message::ScrollTo(Some((from, to))) => {
                self.scroll = Some(Animation::new(cr::PAGE_SPRING, from, to, now));
            }
            Message::FilesChanged => {
                // Our own changes, waiting or being written, are read back when written.
                if self.writing.is_some() || !self.pending.is_empty() {
                    return Task::none();
                }
                let paths = self.paths.clone();
                let read = Task::perform(async move { Settings::load(&paths) }, |read| {
                    Message::Reloaded(Arc::new(read))
                });
                return Task::batch([read, self.load_catalog()]);
            }
            Message::Reloaded(read) => {
                if self.writing.is_none() && self.pending.is_empty() {
                    let (settings, locked) = (*read).clone();
                    self.settings = settings;
                    self.locked = locked;
                }
            }
            Message::SoundChanged => {
                // A change of ours on its way shows itself when `pactl` answers.
                if !self.sound_busy && self.sound_queue.is_empty() && self.volumes.is_empty() {
                    let pactl = self.pactl();
                    return Task::perform(async move { sound::read(&pactl) }, Message::Audio);
                }
            }
            Message::AppWritten(kind, ok) => {
                self.apps_failed.retain(|k| *k != kind);
                if !ok {
                    self.apps_failed.push(kind);
                }
            }
            Message::ToggleSidebar => {
                let shown = !self.sidebar.shown();
                self.sidebar.show(now, shown);
            }
            Message::OpenList(list) => return self.open_list(*list),
            Message::Picked(choice) => {
                let close = self.close_list();
                return Task::batch([close, self.handle(*choice)]);
            }
            Message::WindowClosed(id) => {
                if self.main == Some(id) {
                    return iced::exit();
                }
                self.popup_closed(id);
            }
            Message::Escape if self.list.is_some() => return self.close_list(),
            Message::Escape => {
                if self.sidebar.shown() {
                    self.sidebar.show(now, false);
                } else if !self.query.is_empty() {
                    self.query.clear();
                    self.hits.clear();
                }
            }
            Message::FocusSearch => return operation::focus(SEARCH),
            Message::Focus(direction) => return focus::advance(direction),
            Message::Frame(instant) => {
                self.theme.tick(instant);
                self.tick_displays(instant);
                if self
                    .leaving
                    .is_some_and(|(_, at)| now >= at + cr::PAGE_FADE)
                {
                    self.leaving = None;
                }
                if let Some(scroll) = self.scroll {
                    if scroll.is_done(now, SCALE_PRECISION) {
                        self.scroll = None;
                    }
                    let y = scroll.value(now) as f32;
                    let to = operation::AbsoluteOffset {
                        x: None,
                        y: Some(y),
                    };
                    let moved = operation::scroll_to(crate::scroll::PAGE, to);
                    if self.save_at.is_some_and(|at| instant >= at) {
                        return Task::batch([moved, self.flush()]);
                    }
                    return moved;
                }
                if self.spotlight.as_ref().is_some_and(|(_, f)| f.is_done(now)) {
                    self.spotlight = None;
                }
                if self.save_at.is_some_and(|at| instant >= at) {
                    return self.flush();
                }
            }
            Message::Theme(theme) => self.theme.set(theme, Instant::now()),
            Message::Window(WindowAction::Close) => {
                // Closing writes the settings and sets the volumes still waiting first; while
                // a batch is written, the window closes once it is (`written`).
                self.closing = true;
                let waiting = self.flush();
                if self.writing.is_some() {
                    return waiting;
                }
                return waiting.chain(close_window());
            }
            Message::Window(action) => {
                return self.on_window(move |id| match action {
                    WindowAction::Drag => window::drag(id),
                    WindowAction::Minimize => window::minimize(id, true),
                    WindowAction::Maximize => window::toggle_maximize(id),
                    // The program ends with its window, on either runtime.
                    WindowAction::Close => iced::exit(),
                });
            }
            Message::Written(written) => return self.written(&written),
            Message::Thumbnails(found) => {
                self.installed = Some(found.installed.clone());
                self.thumbnails = found
                    .thumbnails
                    .iter()
                    .map(|t| {
                        let pixels = t.pixels.clone();
                        (t.id, image::Handle::from_rgba(t.width, t.height, pixels))
                    })
                    .collect();
            }
            Message::Set(change) => {
                if !self.can_change(file_of(change)) {
                    return Task::none();
                }
                // Shown at once; written from the file as it is on the disk when it is written.
                apply(&mut self.settings, change);
                self.pending.push(change);
                if is_continuous(change) {
                    self.save_at = Some(Instant::now() + cr::SAVE_DELAY);
                } else {
                    return self.flush();
                }
            }
            Message::SoundSet(read) => {
                self.sound_busy = false;
                let next = self.next_sound();
                // While other changes wait, the page keeps showing them, not this answer.
                if self.sound_busy {
                    return next;
                }
                return self.update(Message::Audio(read));
            }
            Message::Audio(read) => {
                self.sound = match read {
                    Ok(audio) => Sound::Ready(audio),
                    Err(problem) => {
                        tracing::warn!(%problem, "no sound devices");
                        Sound::Unavailable
                    }
                };
            }
            Message::SetSound(change) => {
                // Shown at once; the volume is set once the slider rests.
                if let Sound::Ready(audio) = &mut self.sound {
                    audio.show(&change);
                }
                match change {
                    sound::Change::Volume(device, v) => {
                        self.volumes.retain(|(d, _)| *d != device);
                        self.volumes.push((device, v));
                        self.save_at = Some(Instant::now() + cr::SAVE_DELAY);
                    }
                    change => {
                        self.queue_sound(change);
                        return self.next_sound();
                    }
                }
            }
            Message::Catalog(catalog) => self.catalog = Some(catalog),
            Message::Displays(change) => self.update_displays(change),
            Message::SetTimeZone(zone) => {
                if !system_services::time::valid(&zone) {
                    return Task::none();
                }
                self.zone = Some(zone.clone());
                self.zone_refused = false;
                return Task::perform(
                    async move {
                        let bus = crate::bluetooth::action_bus().await.ok()?;
                        system_services::time::set_zone(&bus, &zone).await.ok()
                    },
                    |done| Message::TimeZoneSet(done.is_some()),
                );
            }
            Message::ZoneFilter(text) => {
                self.zone_filter = text.chars().take(64).collect();
            }
            Message::TimeZoneSet(done) => {
                self.zone_refused = !done;
                if !done {
                    self.zone = system_services::time::current(std::path::Path::new(
                        system_services::time::LOCALTIME,
                    ));
                }
            }
            Message::TryKeys(text) => {
                self.trial = text.chars().take(cr::TRIAL_MAX).collect();
            }
            Message::SetApp(kind, choice) => {
                let paths = self.paths.clone();
                let reload = self.load_catalog();
                let write = Task::perform(
                    async move { apps::set(&paths.apps, &paths.desktops, kind, &choice.id) },
                    move |written| {
                        if let Err(error) = &written {
                            tracing::warn!(%error, ?kind, "default application not written");
                        }
                        // The row says it was not written, under the menu back at the old one.
                        Message::AppWritten(kind, written.is_ok())
                    },
                );
                return write.chain(reload);
            }
            // The surface requests of `iced_exwlshell`, which its runtime takes before
            // `update`.
            _ => {}
        }
        Task::none()
    }

    /// Asks `pactl` for `change` off the interface thread, then shows the devices again.
    /// Puts `change` in the queue of `pactl`: a volume replaces the one of its device still
    /// waiting, in its place; a choice of device goes last.
    fn queue_sound(&mut self, change: sound::Change) {
        if let sound::Change::Volume(device, _) = change {
            let waiting = self
                .sound_queue
                .iter_mut()
                .find(|c| matches!(c, sound::Change::Volume(d, _) if *d == device));
            if let Some(waiting) = waiting {
                *waiting = change;
                return;
            }
        }
        self.sound_queue.push(change);
    }

    /// Asks `pactl` for the change at the head of the queue, unless it is busy: the changes
    /// reach it one after the other, in the order they were made.
    fn next_sound(&mut self) -> Task<Message> {
        if self.sound_busy || self.sound_queue.is_empty() {
            return Task::none();
        }
        let change = self.sound_queue.remove(0);
        self.sound_busy = true;
        let pactl = self.pactl();
        Task::perform(
            async move { sound::apply(&pactl, &change) },
            Message::SoundSet,
        )
    }

    /// Opens `page`: it comes in, and the folded sidebar goes. The « Réseau » page reads the
    /// Wi-Fi: the task returned.
    fn go(&mut self, page: Page) -> Task<Message> {
        let now = self.now();
        if page != self.page {
            // The page left fades out under the one coming in.
            self.leaving = Some((self.page, now));
            self.page = page;
            self.page_slide = Slide::coming(now);
            self.spotlight = None;
            self.scroll = None;
            if page == Page::Network {
                self.sidebar.show(now, false);
                return self.open_network();
            }
            // Sherlock's memory, read again each time its page opens: Sherlock may have added
            // to it (lot A-23b).
            if page == Page::Sherlock {
                self.sidebar.show(now, false);
                return self.memory.read();
            }
            // The system and the machine, read as the page opens (lot D-26e).
            if page == Page::About {
                self.sidebar.show(now, false);
                return self.read_about();
            }
            // The battery, the backlight and the profiles, read as the page opens (lot D-32).
            if page == Page::Energy {
                self.sidebar.show(now, false);
                let tick = crate::energy::Msg::Tick;
                return self.energy.update(tick).map(Message::Energy);
            }
            // The settings and the state of the updates, read as the page opens (lot D-26k).
            if page == Page::Updates {
                self.sidebar.show(now, false);
                let tick = self.updates.update(crate::updates::Msg::Tick);
                let extras = self.updates.update(crate::updates::Msg::ReadExtras);
                return Task::batch([tick, extras]).map(Message::Updates);
            }
            // Docker, the graphics cards (lot D-26s), Secure Boot and the TPM (ADR 0059), the
            // modules (lot S-30e): read as their page opens.
            if matches!(
                page,
                Page::Containers
                    | Page::Graphics
                    | Page::Security
                    | Page::Modules
                    | Page::Recommendations
            ) {
                self.sidebar.show(now, false);
                return self.opened(page);
            }
            // The accounts, read as the page opens (lot D-26r); a form left is closed.
            if page == Page::Users {
                self.sidebar.show(now, false);
                self.users.form = crate::users::Form::None;
                let tick = self.users.update(crate::users::Msg::Tick);
                return tick.map(Message::Users);
            }
        }
        self.sidebar.show(now, false);
        Task::none()
    }

    /// The message of `change`, none when its file is locked: the control is disabled.
    pub(crate) fn message(&self, change: Change) -> Option<Message> {
        self.can_change(file_of(change))
            .then_some(Message::Set(change))
    }

    /// `on_change` when the settings of `file` can be changed: a switch or a slider then
    /// answers, and is disabled otherwise.
    pub(crate) fn enabled<T>(
        &self,
        file: File,
        on_change: fn(T) -> Message,
    ) -> Option<fn(T) -> Message> {
        self.can_change(file).then_some(on_change)
    }

    /// Whether the settings of `file` can be changed.
    pub(crate) fn can_change(&self, file: File) -> bool {
        !self.locked.contains(&file)
    }

    /// Writes the changes waiting, off the interface thread (`Writes::run`), one batch at a
    /// time and in their order: while a batch is written, the next changes wait. The volumes
    /// waiting go to `pactl`, in order. Both are in the task returned.
    pub fn flush(&mut self) -> Task<Message> {
        self.save_at = None;
        for (device, v) in std::mem::take(&mut self.volumes) {
            self.queue_sound(sound::Change::Volume(device, v));
        }
        let write = self.write_next();
        Task::batch([write, self.next_sound()])
    }

    /// Starts writing the changes waiting, unless a batch is being written.
    fn write_next(&mut self) -> Task<Message> {
        if self.writing.is_some() {
            return Task::none();
        }
        let changes: Vec<Change> = std::mem::take(&mut self.pending)
            .into_iter()
            .filter(|c| self.can_change(file_of(*c)))
            .collect();
        if changes.is_empty() {
            return Task::none();
        }
        let job = Writes {
            settings: self.settings.clone(),
            paths: self.paths.clone(),
            changes,
        };
        self.writing = Some(job.clone());
        Task::perform(async move { job.run() }, |written| {
            Message::Written(Arc::new(written))
        })
    }

    /// A batch is written: the settings show the files as written, with the changes made
    /// since on top; a file that could not be written becomes locked. The next batch starts,
    /// and a window waiting to close closes once nothing is left.
    fn written(&mut self, written: &Written) -> Task<Message> {
        self.writing = None;
        for (file, error) in &written.failed {
            tracing::warn!(%error, ?file, "setting not written: the file is now locked");
            if !self.locked.contains(file) {
                self.locked.push(*file);
            }
        }
        self.settings = written.settings.clone();
        for change in &self.pending {
            apply(&mut self.settings, *change);
        }
        let next = self.write_next();
        if self.closing && self.writing.is_none() {
            return next.chain(close_window());
        }
        next
    }

    /// Writes synchronously what the tasks would write: the tests do not run the tasks.
    #[cfg(test)]
    pub fn finish_writes(&mut self) {
        let _ = self.write_next();
        while let Some(job) = self.writing.clone() {
            let _ = self.written(&job.run());
        }
    }

    /// Puts the animations at their end, for a capture.
    pub fn settle(&mut self) {
        self.page_slide = Slide::at_rest(true);
        self.leaving = None;
        self.hits_since = Duration::ZERO;
        self.sidebar = Slide::at_rest(self.sidebar.shown());
        self.spotlight = None;
    }
}

/// The changes of a batch, with the settings and the files they start from.
#[derive(Debug, Clone)]
pub(crate) struct Writes {
    settings: Settings,
    paths: Paths,
    changes: Vec<Change>,
}

/// What a batch wrote: the settings as the files now say, and the files that failed.
#[derive(Debug, Clone)]
pub struct Written {
    settings: Settings,
    failed: Vec<(File, String)>,
}

impl Writes {
    /// File by file: each file is read again as it is now, takes its changes, and only the
    /// keys they touch are written (`Settings::update`). Reads, writes and flushes to the
    /// disk: never on the interface thread.
    fn run(self) -> Written {
        let Self {
            mut settings,
            paths,
            changes,
        } = self;
        let mut failed = Vec::new();
        for file in File::ALL {
            let mine: Vec<Change> = changes
                .iter()
                .copied()
                .filter(|c| file_of(*c) == file)
                .collect();
            if mine.is_empty() {
                continue;
            }
            let updated = settings.update(file, &paths, |settings| {
                for change in mine {
                    apply(settings, change);
                }
            });
            if let Err(error) = updated {
                failed.push((file, error.to_string()));
            }
        }
        Written { settings, failed }
    }
}

/// Closes the window: the program ends with it, whichever runtime holds it (the Wayland
/// daemon would otherwise go on with no window).
fn close_window() -> Task<Message> {
    iced::exit()
}

/// The screens of the compositor, from a thread of their own (`displays::run`), which stops
/// once the subscription is dropped.
fn follow_screens() -> impl iced::futures::Stream<Item = displays::Event> {
    let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
    let started = std::thread::Builder::new()
        .name("screens".into())
        .spawn(move || displays::run(|event| sender.unbounded_send(event).is_ok()));
    if let Err(error) = started {
        tracing::warn!(%error, "the screens cannot be read");
    }
    receiver
}

/// The file that holds a change.
pub(crate) fn file_of(change: Change) -> File {
    match change {
        Change::Mode(_)
        | Change::LightFrom(_)
        | Change::DarkFrom(_)
        | Change::ReduceMotion(_)
        | Change::ReduceTransparency(_)
        | Change::IncreaseContrast(_)
        | Change::Effects(_) => File::Appearance,
        Change::Wallpaper(_) | Change::FollowTheme(_) => File::Wallpaper,
        Change::DockSize(_)
        | Change::Magnification(_)
        | Change::MagnificationFactor(_)
        | Change::AutoHide(_)
        | Change::Position(_)
        | Change::DockSherlock(_)
        | Change::StackShown(_)
        | Change::StackView(_)
        | Change::StackDisplay(_)
        | Change::StackSort(_) => File::Dock,
        Change::BarDate(_) | Change::BarSeconds(_) | Change::BarPercent(_) => File::Bar,
        Change::ShowClicks(_) => File::Pointer,
        Change::LockAfter(_) | Change::LockWarning(_) => File::Lock,
        Change::ScreenOff(_) => File::Power,
        Change::Layout(_)
        | Change::RepeatDelay(_)
        | Change::RepeatRate(_)
        | Change::AddKeyboard(_)
        | Change::RemoveKeyboard(_)
        | Change::MoveKeyboard(..) => File::Keyboard,
        Change::InterfaceLanguage(_) | Change::Region(_) => File::Locale,
        Change::ClipboardHistory(_) | Change::ClipboardKeep(_) => File::Clipboard,
        Change::Alert(_) => File::Alerts,
        Change::Presence(_) => File::Sherlock,
        Change::MainCard(_) => File::Graphics,
        _ => File::Touchpad,
    }
}

/// Makes the change in the settings.
fn apply(s: &mut Settings, change: Change) {
    let time = |Hour(minutes): Hour| TimeOfDay::new(minutes / 60 % 24, minutes % 60, 0);
    match change {
        Change::Mode(mode) => s.appearance.mode = mode,
        Change::LightFrom(hour) => {
            if let Some(t) = time(hour).filter(|t| *t != s.appearance.dark_from) {
                s.appearance.light_from = t;
            }
        }
        Change::DarkFrom(hour) => {
            if let Some(t) = time(hour).filter(|t| *t != s.appearance.light_from) {
                s.appearance.dark_from = t;
            }
        }
        Change::Wallpaper(id) => {
            s.wallpaper.wallpaper = Some(id.to_owned());
            s.wallpaper.path = None;
        }
        Change::FollowTheme(on) => s.wallpaper.follow_theme = on,
        Change::DockSize(v) => s.dock.icon_size = from_share(v, ICON_SIZES).round(),
        Change::Magnification(on) => s.dock.magnification = on,
        Change::MagnificationFactor(v) => {
            s.dock.magnification_factor = (from_share(v, FACTORS) * 10.0).round() / 10.0;
        }
        Change::AutoHide(when) => s.dock.auto_hide = when,
        Change::Position(edge) => s.dock.position = edge,
        Change::DockSherlock(on) => s.dock.sherlock = on,
        Change::StackShown(on) => s.dock.stack.shown = on,
        Change::StackView(view) => s.dock.stack.view = view,
        Change::StackDisplay(display) => s.dock.stack.display = display,
        Change::StackSort(sort) => s.dock.stack.sort = sort,
        Change::BarDate(on) => s.bar.show_date = on,
        Change::BarSeconds(on) => s.bar.show_seconds = on,
        Change::BarPercent(on) => s.bar.battery_percent = on,
        Change::Click(click) => s.touchpad.click = click,
        Change::TapToClick(on) => s.touchpad.tap_to_click = on,
        Change::NaturalScroll(on) => s.touchpad.natural_scroll = on,
        Change::Speed(v) => {
            let speed = f64::from(from_share(v, SPEEDS));
            s.touchpad.speed = (speed * 100.0).round() / 100.0;
        }
        Change::Typing(on) => s.touchpad.disable_while_typing = on,
        Change::ShowClicks(on) => s.pointer.show_clicks = on,
        Change::TapAndDrag(on) => s.touchpad.tap_and_drag = on,
        Change::DragLock(on) => s.touchpad.drag_lock = on,
        Change::SwipeDown(what) => s.touchpad.swipe_down = what,
        Change::Layout(LayoutChoice::System) => {
            s.keyboard.layout = None;
            s.keyboard.variant.clear();
        }
        // The first layout replaced; the others stay (« Langue et région »).
        Change::Layout(LayoutChoice::Known(i)) => {
            if let Some((layout, variant, _)) = cr::KEYBOARD_LAYOUTS.get(i) {
                let mut list = keyboards(&s.keyboard);
                let first = ((*layout).to_owned(), (*variant).to_owned());
                list.retain(|k| *k != first);
                list.insert(0, first);
                set_keyboards(&mut s.keyboard, &list);
            }
        }
        Change::AddKeyboard(i) => {
            let mut list = keyboards(&s.keyboard);
            if let Some((layout, variant, _)) = cr::KEYBOARD_LAYOUTS.get(i) {
                let added = ((*layout).to_owned(), (*variant).to_owned());
                if !list.contains(&added) && list.len() < cr::MAX_KEYBOARDS {
                    list.push(added);
                    set_keyboards(&mut s.keyboard, &list);
                }
            }
        }
        Change::RemoveKeyboard(at) => {
            let mut list = keyboards(&s.keyboard);
            if at < list.len() {
                list.remove(at);
                set_keyboards(&mut s.keyboard, &list);
            }
        }
        Change::MoveKeyboard(at, up) => {
            let mut list = keyboards(&s.keyboard);
            let to = if up { at.checked_sub(1) } else { Some(at + 1) };
            if let Some(to) = to.filter(|to| *to < list.len() && at < list.len()) {
                list.swap(at, to);
                set_keyboards(&mut s.keyboard, &list);
            }
        }
        Change::InterfaceLanguage(pick) => {
            s.locale.language = match pick {
                Pick::System => None,
                Pick::Known(i) => cr::LANGUAGES.get(i).map(|(l, _)| (*l).to_owned()),
            };
        }
        Change::Region(pick) => {
            s.locale.region = match pick {
                Pick::System => None,
                Pick::Known(i) => cr::REGIONS.get(i).map(|(l, _)| (*l).to_owned()),
            };
        }
        Change::Layout(LayoutChoice::Other) => {}
        Change::RepeatDelay(v) => {
            let step = cr::REPEAT_DELAY_STEP as f32;
            s.keyboard.repeat_delay = ((from_share(v, DELAYS) / step).round() * step) as u32;
        }
        Change::RepeatRate(v) => s.keyboard.repeat_rate = from_share(v, RATES).round() as u32,
        Change::LockAfter(Delay(minutes)) => s.lock.idle_minutes = minutes,
        Change::LockWarning(Warning(seconds)) => s.lock.warn_seconds = seconds,
        Change::ScreenOff(Delay(minutes)) => s.power.screen_off_minutes = minutes,
        Change::ClipboardHistory(on) => s.clipboard.history = on,
        Change::Alert(Alert::Disk(on)) => s.alerts.disk = on,
        Change::Alert(Alert::DiskPercent(Percent(p))) => s.alerts.disk_percent = p,
        Change::Alert(Alert::Units(on)) => s.alerts.units = on,
        Change::Alert(Alert::Battery(on)) => s.alerts.battery = on,
        Change::Alert(Alert::BatteryPercent(Percent(p))) => s.alerts.battery_percent = p,
        Change::Alert(Alert::Updates(on)) => s.alerts.updates = on,
        Change::Presence(Presence::Panel(on)) => s.sherlock.panel = on,
        Change::Presence(Presence::Companion(on)) => s.sherlock.companion = on,
        Change::Presence(Presence::Bar(on)) => s.sherlock.bar = on,
        Change::Presence(Presence::Seasons(on)) => s.sherlock.seasons = on,
        Change::ClipboardKeep(on) => s.clipboard.keep_on_disk = on,
        Change::MainCard(MainCardChoice(main)) => s.graphics.main_card = main,
        Change::ReduceMotion(on) => s.appearance.accessibility.reduce_motion = on,
        Change::ReduceTransparency(on) => s.appearance.accessibility.reduce_transparency = on,
        Change::IncreaseContrast(on) => s.appearance.accessibility.increase_contrast = on,
        Change::Effects(effects) => s.appearance.accessibility.effects = effects,
    }
}

impl App {
    /// The id of the wallpaper chosen in the collection, `None` for an image of the user's.
    pub(crate) fn wallpaper(&self) -> Option<&str> {
        let config = &self.settings.wallpaper;
        match config.path {
            Some(_) => None,
            None => Some(config.wallpaper.as_deref().unwrap_or(wallpapers::DEFAULT)),
        }
    }

    /// The sliders, from 0 to 100.
    pub(crate) fn dock_size(&self) -> u8 {
        to_share(self.settings.dock.icon_size, ICON_SIZES)
    }

    pub(crate) fn magnification_factor(&self) -> u8 {
        to_share(self.settings.dock.magnification_factor, FACTORS)
    }

    pub(crate) fn repeat_delay(&self) -> u8 {
        to_share(self.settings.keyboard.repeat_delay as f32, DELAYS)
    }

    pub(crate) fn repeat_rate(&self) -> u8 {
        to_share(self.settings.keyboard.repeat_rate as f32, RATES)
    }

    pub(crate) fn speed(&self) -> u8 {
        to_share(self.settings.touchpad.speed as f32, SPEEDS)
    }
}

/// The bounds of each slider.
const ICON_SIZES: (f32, f32) = (dock::ICON_SIZE_MIN, dock::ICON_SIZE_MAX);
const FACTORS: (f32, f32) = (dock::MAGNIFICATION_MIN, dock::MAGNIFICATION_MAX);
const SPEEDS: (f32, f32) = (
    touchpad::SPEED_RANGE.0 as f32,
    touchpad::SPEED_RANGE.1 as f32,
);

const DELAYS: (f32, f32) = (
    keyboard_config::REPEAT_DELAY_RANGE.0 as f32,
    keyboard_config::REPEAT_DELAY_RANGE.1 as f32,
);
const RATES: (f32, f32) = (
    keyboard_config::REPEAT_RATE_RANGE.0 as f32,
    keyboard_config::REPEAT_RATE_RANGE.1 as f32,
);

/// A slider moves by steps: its file is written once it rests.
fn is_continuous(change: Change) -> bool {
    matches!(
        change,
        Change::DockSize(_)
            | Change::MagnificationFactor(_)
            | Change::Speed(_)
            | Change::RepeatDelay(_)
            | Change::RepeatRate(_)
    )
}

/// The value at `share` percent of `(low, high)`.
fn from_share(share: u8, (low, high): (f32, f32)) -> f32 {
    low + (high - low) * f32::from(share.min(100)) / 100.0
}

/// Where `value` is between `low` and `high`, in percent.
fn to_share(value: f32, (low, high): (f32, f32)) -> u8 {
    let share = (value - low) / (high - low) * 100.0;
    share.round().clamp(0.0, 100.0) as u8
}

/// The hours a dropdown of the automatic theme offers: every `HOUR_STEP` minutes, and
/// `current` if it falls between two; never `other`, the hour of the other theme.
pub(crate) fn hours(current: TimeOfDay, other: TimeOfDay) -> Vec<Hour> {
    let mut hours: Vec<Hour> = (0..24 * 60)
        .step_by(cr::HOUR_STEP as usize)
        .map(Hour)
        .collect();
    let current = Hour(current.minutes());
    if !hours.contains(&current) {
        hours.push(current);
        hours.sort();
    }
    hours.retain(|h| h.0 != other.minutes());
    hours
}
