//! Sherlock's companion on the screen (lot A-24d), the second of his three presences: the
//! mascot in a small round bubble near a corner of the screen, above the windows, showing what
//! he does (`sherlock-state`, as the panel and the head of the bar do). It is moved by dragging
//! it, and hidden by its button, which writes `companion = off` in `sherlock.conf`: Control
//! Room's switch shows it again. Nothing moves under « Réduire les animations ».
//!
//! It runs with the session (`sherlockos-companion`), on the shell socket, and follows
//! `sherlock.conf` and the state on a thread of its own: with `companion = off`, it has no
//! surface at all.

pub mod place;

use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::{container, mouse_area, stack};
use iced::window::Id;
use iced::{Element, Length, Point, Subscription, Task};
use iced_exwlshell::actions::RegionActionCB;
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings,
};
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use iced_exwlshell::shell::{ShellInfo, ShellType};
use iced_exwlshell::to_layer_message;
use sherlock_3d::{Model, Mood, Sherlock3d};
use sherlock_state::State;
use sherlock_ui::component::{self as ui};
use sherlock_ui::icon::Icon;
use sherlock_ui::presence::{COMPANION, COMPANION_ROOM, text};
use sherlock_ui::{color, theme};

pub use place::Place;

/// The layer-shell namespace: the compositor's rules name the companion by it.
pub const NAMESPACE: &str = "sherlockos-companion";

/// What the companion shows of each state of Sherlock: the panel's mood too (lot A-24e).
pub fn mood(state: State) -> Mood {
    Mood::from(state)
}

/// The side of its surface: the bubble and its room.
pub fn side() -> u32 {
    (COMPANION + 2.0 * COMPANION_ROOM).ceil() as u32
}

/// Where its files are: `sherlock.conf` and the state, the session's unless a test says.
#[derive(Debug, Clone, Default)]
pub struct Files {
    pub settings: Option<PathBuf>,
    pub state: Option<PathBuf>,
    pub place: Option<PathBuf>,
}

impl Files {
    pub fn of_session() -> Self {
        Self {
            settings: desktop_config::sherlock::config_file(|key| std::env::var_os(key)),
            state: sherlock_state::session_path(),
            place: place::path(),
        }
    }
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    /// The surface iced_exwlshell made for the companion.
    Surface(Id),
    /// Sherlock's state, and whether the companion shows (`companion` of `sherlock.conf`).
    Follow(State, bool),
    /// His model, read on the pool the first time he shows.
    Model(Option<Arc<Model>>),
    /// The pointer on the bubble, in its surface.
    Moved(Point),
    Pressed,
    Released,
    Hovered(bool),
    /// Its button: `companion = off`.
    Hide,
}

/// The companion.
pub struct Companion {
    pub files: Files,
    pub surface: Option<Id>,
    pub shown: bool,
    pub state: State,
    pub model: Option<Arc<Model>>,
    model_asked: bool,
    pub place: Place,
    /// The pointer on the bubble, in its surface; where it was pressed, while it is held; and
    /// whether it moved since.
    pointer: Option<Point>,
    pressed: Option<Point>,
    pub dragged: bool,
    pub hovered: bool,
}

impl Companion {
    pub fn new(files: Files) -> Self {
        let place = files.place.as_deref().map(place::read).unwrap_or_default();
        Self {
            files,
            surface: None,
            shown: false,
            state: State::Rest,
            model: None,
            model_asked: false,
            place,
            pointer: None,
            pressed: None,
            dragged: false,
            hovered: false,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Surface(id) if Some(id) == self.surface => self.input_region(id),
            Message::Follow(state, shown) => {
                self.state = state;
                self.show(shown)
            }
            Message::Model(model) => {
                self.model = model;
                Task::none()
            }
            Message::Hovered(over) => {
                self.hovered = over;
                Task::none()
            }
            Message::Pressed => {
                self.pressed = self.pointer;
                self.dragged = false;
                Task::none()
            }
            Message::Moved(point) => self.moved(point),
            Message::Released => {
                self.pressed = None;
                if std::mem::take(&mut self.dragged)
                    && let Some(path) = self.files.place.clone()
                {
                    place::save(path, self.place);
                }
                Task::none()
            }
            Message::Hide => {
                tracing::info!("the companion hidden by its button");
                if let Some(path) = self.files.settings.clone() {
                    hide_in(path);
                }
                self.show(false)
            }
            _ => Task::none(),
        }
    }

    /// The pointer moved to `point`: held on the bubble, it drags it there.
    fn moved(&mut self, point: Point) -> Task<Message> {
        self.pointer = Some(point);
        // The surface moves with the drag: the pointer stays near where it was pressed in it,
        // and each move away from that point moves the surface as much.
        let Some(pressed) = self.pressed else {
            return Task::none();
        };
        let (dx, dy) = (point.x - pressed.x, point.y - pressed.y);
        if dx.abs() < 0.5 && dy.abs() < 0.5 {
            return Task::none();
        }
        self.dragged = true;
        self.place = self.place.moved(dx, dy);
        match self.surface {
            Some(id) => Task::done(Message::MarginChange {
                id,
                margin: self.place.margin(),
            }),
            None => Task::none(),
        }
    }

    /// Shows the companion, or takes its surface away.
    fn show(&mut self, shown: bool) -> Task<Message> {
        if shown == self.shown {
            return Task::none();
        }
        self.shown = shown;
        if !shown {
            tracing::info!("the companion goes");
            return self
                .surface
                .take()
                .map_or_else(Task::none, |id| Task::done(Message::RemoveWindow(id)));
        }
        tracing::info!("the companion comes");
        let (id, open) = Message::layershell_open(self.layer());
        self.surface = Some(id);
        let model = if self.model_asked {
            Task::none()
        } else {
            self.model_asked = true;
            let settings = self.files.settings.clone();
            Task::perform(
                async move {
                    // Dressed for the date, unless `seasons = off` (lot M-02).
                    let date = desktop_config::sherlock::seasons(settings.as_deref())
                        .then(sherlock_3d::season::today)
                        .flatten();
                    sherlock_3d::locate::open(date).map(Arc::new)
                },
                Message::Model,
            )
        };
        Task::batch([open, model])
    }

    /// Its surface: above the windows, near the lower right corner, where it was left.
    pub fn layer(&self) -> NewLayerShellSettings {
        NewLayerShellSettings {
            anchor: Anchor::Bottom | Anchor::Right,
            layer: Layer::Top,
            size: LayerSize::px(side(), side()),
            exclusive_zone: Some(0),
            margin: Some(self.place.margin()),
            keyboard_interactivity: KeyboardInteractivity::None,
            namespace: Some(String::from(NAMESPACE)),
            ..NewLayerShellSettings::default()
        }
    }

    /// Only the bubble takes the pointer: its room for the shadow lets the clicks through.
    fn input_region(&self, id: Id) -> Task<Message> {
        let (at, side) = (COMPANION_ROOM as i32, COMPANION.ceil() as i32);
        let callback = RegionActionCB::new(move |region| {
            if let Err(error) = region.add(at, at, side, side) {
                tracing::warn!(%error, "cannot set the companion's input region");
            }
        });
        Task::done(Message::SetInputRegion { id, callback })
    }

    pub fn view(&self, _id: Id) -> Element<'_, Message> {
        let reduced = sherlock_ui::motion::reduced();
        let mascot = Sherlock3d::new(self.model.clone())
            .mood(mood(self.state))
            .follow_pointer(!reduced)
            .head_follows(!reduced)
            .paused(reduced)
            .width(COMPANION)
            .height(COMPANION);
        let bubble = container(mascot)
            .width(COMPANION)
            .height(COMPANION)
            .clip(true)
            .style(sherlock_ui::presence::companion_bubble);
        let held = mouse_area(bubble)
            .on_press(Message::Pressed)
            .on_release(Message::Released)
            .on_move(Message::Moved)
            .on_enter(Message::Hovered(true))
            .on_exit(Message::Hovered(false))
            .interaction(if self.pressed.is_some() {
                iced::mouse::Interaction::Grabbing
            } else {
                iced::mouse::Interaction::Grab
            });
        let mut layers = stack![held];
        if self.hovered && self.pressed.is_none() {
            let hide =
                ui::icon_button(Icon::Close, text::HIDE_COMPANION.get(), Some(Message::Hide));
            layers = layers.push(container(hide).align_right(COMPANION));
        }
        container(layers)
            .padding(COMPANION_ROOM)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let files = (self.files.state.clone(), self.files.settings.clone());
        Subscription::run_with(files, follow).map(|(state, shown)| Message::Follow(state, shown))
    }
}

/// The state and whether the companion shows, at once and at each change of either, from a
/// thread of its own (as the head of the bar, lot A-24b).
fn follow(
    files: &(Option<PathBuf>, Option<PathBuf>),
) -> impl iced::futures::Stream<Item = (State, bool)> + use<> {
    let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
    let (state, settings) = files.clone();
    let spawned = std::thread::Builder::new()
        .name(String::from("companion-follow"))
        .spawn(move || {
            let mut last = None;
            loop {
                let now = state.as_deref().map_or(State::Rest, sherlock_state::read);
                let shown = settings
                    .as_deref()
                    .and_then(|path| desktop_config::sherlock::Config::read(path).ok())
                    .unwrap_or_default()
                    .companion;
                if last != Some((now, shown)) {
                    if sender.unbounded_send((now, shown)).is_err() {
                        return;
                    }
                    last = Some((now, shown));
                }
                std::thread::sleep(sherlock_state::PACE);
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "the companion does not follow Sherlock's state");
    }
    receiver
}

/// Writes `companion = off` into `sherlock.conf` at `path`, the rest of the file kept, off the
/// interface thread.
fn hide_in(path: PathBuf) {
    let spawned = std::thread::Builder::new()
        .name(String::from("companion-hide"))
        .spawn(move || {
            if let Err(error) = hide(&path) {
                tracing::warn!(%error, "the companion's setting not written");
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "cannot write the companion's setting");
    }
}

/// `companion = off` in the file at `path`, written whole. The line is always written, even
/// while off is the default (lot A-25): if the default changes again, a companion the user hid
/// stays hidden.
pub fn hide(path: &std::path::Path) -> std::io::Result<()> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = path.with_extension("new");
    std::fs::write(&new, desktop_config::conf::set(&text, "companion", "off"))?;
    std::fs::rename(&new, path)
}

/// Runs the companion until the session ends.
pub fn run() -> Result<(), iced_exwlshell::Error> {
    launcher::apply_theme();
    let boot = || (Companion::new(Files::of_session()), Task::none());
    iced_exwlshell::daemon(boot, namespace, Companion::update, Companion::view)
        .theme(|_: &Companion, _| Some(theme::theme()))
        .style(|_, _| iced::theme::Style {
            background_color: color::TRANSPARENT.into(),
            text_color: color::palette().text_primary.into(),
        })
        .subscription(Companion::subscription)
        .on_new_shell(|info: ShellInfo| {
            (info.shell == ShellType::LayerShell).then_some(Message::Surface(info.window))
        })
        .settings(launcher::settings())
        .wl_settings(ExWlSettings {
            with_connection: Some(shell_protocol::connect.into()),
            layer_settings: LayerShellSettings {
                start_mode: StartMode::Background,
                ..LayerShellSettings::default()
            },
            ..ExWlSettings::default()
        })
        .run()
}

fn namespace() -> String {
    String::from(NAMESPACE)
}
