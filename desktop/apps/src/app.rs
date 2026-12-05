//! State of the applications view, its messages, update and view: a floating glass panel after
//! the Apps of macOS Tahoe (lot UI-15), its search, its chips of categories, the recent
//! applications and a grid or a list that scrolls.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::keyboard::{self, key::Named};
use iced::mouse;
use iced::widget::operation::AbsoluteOffset;
use iced::widget::{
    Space, button, column, container, image, mouse_area, operation, pin, row, stack, text,
    text_input,
};
use iced::window::{self, Id};
use iced::{
    Alignment, ContentFit, Element, Event, Length, Padding, Point, Size, Subscription, Task, event,
};
use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize};
use iced_exwlshell::shell::{ShellEvent, ShellReceiver};
use iced_exwlshell::to_layer_message;
use launcher::app::{Spawn, hide_other, icon_handle, view_warm_up};
use launcher::service::{self, Inbox, Request};
use launcher::source::Command;
use launcher::startup;
use sherlock_ui::animated::reveal;
use sherlock_ui::apps::{self as look, text as texts};
use sherlock_ui::component::{self as ui, Trailing};
use sherlock_ui::dock::text as dock_texts;
use sherlock_ui::icon::Icon;
use sherlock_ui::launcher as glass;
use sherlock_ui::motion::{self, Animation};
use sherlock_ui::surface::{Elevation, shadowed};
use sherlock_ui::{color, metrics, typography};

use crate::backdrop::{self, Outcome, Picture};
use crate::catalog::{Catalog, Tile};
use crate::categories::Category;
use crate::icons::{self, Rasters};
use crate::recents;

/// Id of the search field, to give it the keyboard.
pub const QUERY: &str = "query";
/// Id of the scroll area of the applications, and of the cell the keyboard selected.
pub const GRID: &str = "grid";
pub const SELECTED: &str = "selected";

/// The keys the view acts on, whatever has the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Enter,
    Escape,
    /// Tab, Shift+Tab: the next chip, the previous one.
    Tab,
    BackTab,
}

/// How the applications are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Grid,
    List,
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    /// The Wayland handles of the view's surface, to drag an application to the dock (D-41d).
    DndReady(Option<dock::dnd::Handles>),
    Dnd(dock::dnd::Event),
    /// The pointer entered a tile, or left it, by its place.
    Hover(usize, bool),
    /// The left button went down, or up.
    Button(bool),
    Surface(Id),
    Resized(Size),
    Query(String),
    Key(Key),
    /// A tile clicked, by its place: the recent ones first, then those of the grid.
    Launch(usize),
    /// A chip chosen.
    Category(Category),
    /// The grid or the list chosen.
    Mode(Mode),
    /// The recent applications, read on the pool.
    Recents(Vec<String>),
    /// Where the scroll area goes for the selected cell to show (`reveal`).
    Reveal(Option<f32>),
    /// A click on the panel beside its controls: nothing but the keyboard back to the field.
    Inside,
    /// A click beside the panel: the view closes, as Spotlight does.
    Dismiss,
    /// The pointer moved: where a menu opens.
    Pointer(Point),
    /// A right click on a tile, by its place: its menu.
    Menu(usize),
    MenuPick(Entry),
    /// A click beside the menu: it closes.
    CloseMenu,
    Frame(Instant),
    /// A request of a client of the resident service (lot P-02).
    Service(Request),
    /// The scale of the surface: icons are drawn for it.
    Scale(f32),
    /// Icons drawn on the pool.
    Rasters(Arc<Rasters>),
    /// The applications read again for a new opening.
    Reloaded(Arc<Catalog>),
    /// The theme of the appearance file changed.
    Theme(color::Theme),
    /// The screen a surface of the view landed on: its logical size and scale, so that the
    /// icons are drawn before the first opening.
    Output(Option<(Size, f32)>),
    /// The blurred wallpaper, loaded on the pool (lot P-02c).
    Backdrop(Arc<Outcome>),
}

/// What reads the applications again at each opening of a resident view, off the interface's
/// thread.
pub type Reload = Arc<dyn Fn() -> Catalog + Send + Sync>;

/// What loads the blurred wallpaper for a screen in pixels and a theme, given the key of the
/// one shown, off the interface's thread (`backdrop::load`).
pub type Backdrop = Arc<dyn Fn((u32, u32), color::Theme, Option<u64>) -> Outcome + Send + Sync>;

/// The blurred wallpaper of this session, kept in its cache.
pub fn session_backdrop() -> Backdrop {
    Arc::new(|screen, theme, current| {
        let var = |key: &str| std::env::var_os(key);
        let cache = backdrop::cache_dir(var);
        backdrop::load(var, theme, screen, cache.as_deref(), current)
    })
}

/// Desktop file id of Evidence, which « Afficher dans Evidence » starts.
const EVIDENCE: &str = "evidence";

/// An entry of a tile's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// « Garder dans le Dock ».
    Keep,
    /// « Retirer du Dock ».
    Unpin,
    /// « Afficher dans Evidence »: the folder of its desktop file.
    Show,
    /// « Lancer avec la carte graphique dédiée » (ADR 0062).
    DedicatedGpu,
}

impl Entry {
    pub fn label(self) -> &'static str {
        match self {
            Self::Keep => dock_texts::KEEP.get(),
            Self::Unpin => dock_texts::UNPIN.get(),
            Self::Show => texts::SHOW.get(),
            Self::DedicatedGpu => dock_texts::ON_DEDICATED_GPU.get(),
        }
    }
}

/// The menu of a tile.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    /// The tile, by its place.
    pub place: usize,
    /// Where it opened.
    pub at: Point,
    /// Its entries, each with whether it acts.
    pub entries: Vec<(Entry, bool)>,
}

pub struct View {
    catalog: Arc<Catalog>,
    spawn: Spawn,
    pub query: String,
    /// The chip chosen, and the chips shown: « Toutes » and the categories that hold an
    /// application.
    pub category: Category,
    pub categories: Vec<Category>,
    pub mode: Mode,
    /// The tiles of the grid, by their place in the catalog: those of the category and the
    /// query.
    pub shown: Vec<usize>,
    /// The row « Récentes » above them, by their place in the catalog: only in « Toutes », in
    /// the grid, without a search, one row at most.
    pub recent: Vec<usize>,
    /// The desktop ids of the applications started lately, and their file.
    recent_ids: Vec<String>,
    recents_file: Option<PathBuf>,
    /// The tile chosen by the arrows or the search, by its place: the recent ones first.
    pub selected: Option<usize>,
    /// Size of the surface: the screen.
    pub size: Size,
    /// The side of the dock's icons, which the panel stays above.
    dock_icon: f32,
    /// How far the view is shown, 0 to 1: the glass's scale and opacity.
    presence: Animation,
    /// The tile started.
    pub launched: Option<usize>,
    origin: Instant,
    /// Time of the last event, from `origin`: the moment the view draws.
    now: Duration,
    surface: Option<Id>,
    /// The dock's configuration file, where pinning writes.
    dock_file: Option<PathBuf>,
    pointer: Point,
    /// The tile under the pointer, and the press on a tile that may become a drag: its place
    /// and where the button went down (lot D-41d).
    hovered: Option<usize>,
    press: Option<(usize, Point)>,
    /// An application dragged to the dock: the view stays, faded, until the drag ends.
    dragging: bool,
    /// The thread of that drag, on the surface's connection.
    dnd: Option<dock::dnd::Link>,
    /// The menu of a tile, while it is open.
    pub menu: Option<Menu>,
    /// Asked to close: it fades out, then the surface goes, or the program ends.
    pub closing: bool,
    /// The resident service's requests; `None`: the program ends when the view closes.
    service: Option<Inbox>,
    reload: Option<Reload>,
    /// The catalog was read for the opening to come.
    fresh: bool,
    /// The catalog is to be read again once the view is open.
    reload_due: bool,
    /// Scale of the surface, from the compositor.
    scale: f32,
    /// The icons drawn at their size on the screen, and whether more are being drawn.
    rasters: Rasters,
    drawing: bool,
    /// Whether the icons are drawn once as pixels; off, iced's SVG widget draws them at every
    /// size, as before lot P-02 (the `pages` example compares both).
    pub rasterize: bool,
    /// The small surface that readies the renderer as the service starts, and its frames.
    warming: Option<(Id, u8)>,
    /// The surface is hidden but kept (`park`).
    parked: bool,
    /// The screens the surfaces land on, from the runtime.
    outputs: Option<ShellReceiver>,
    frames: startup::Frames,
    /// The longest time spent building the view since the last frame.
    view_time: std::cell::Cell<Duration>,
    /// What the frames being counted show.
    moving: &'static str,
    /// The blurred wallpaper shown behind a surface drawn in software, and its key; `None`:
    /// the plain veil.
    backdrop: Option<(u64, image::Handle)>,
    /// What loads it, whether it is loading, and whether to load it again after.
    backdrop_loader: Option<Backdrop>,
    backdrop_loading: bool,
    backdrop_again: bool,
    /// The surface is new: its wallpaper is to be blurred once its size is known.
    backdrop_due: bool,
    /// `sherlockos-gpu-run`, when the machine has a dedicated card: the menu offers to start
    /// an application on it.
    gpu_run: Option<PathBuf>,
}

impl View {
    /// The view of `catalog`, opening; `spawn` starts the applications.
    pub fn new(catalog: Catalog, spawn: Spawn) -> Self {
        let (width, height) = metrics::REFERENCE_SCREEN;
        Self {
            catalog: Arc::new(Catalog::default()),
            spawn,
            query: String::new(),
            category: Category::All,
            categories: Vec::new(),
            mode: Mode::Grid,
            shown: Vec::new(),
            recent: Vec::new(),
            recent_ids: Vec::new(),
            recents_file: None,
            selected: None,
            size: Size::new(width, height),
            dock_icon: metrics::DOCK_ICON,
            presence: opening(0.0, 1.0, Duration::ZERO),
            launched: None,
            origin: Instant::now(),
            now: Duration::ZERO,
            surface: None,
            dock_file: dock_config::path(),
            pointer: Point::ORIGIN,
            hovered: None,
            press: None,
            dragging: false,
            dnd: None,
            menu: None,
            closing: false,
            service: None,
            reload: None,
            fresh: true,
            reload_due: false,
            scale: 1.0,
            rasters: Rasters::default(),
            drawing: false,
            rasterize: true,
            warming: None,
            parked: false,
            outputs: None,
            frames: startup::Frames::default(),
            view_time: std::cell::Cell::new(Duration::ZERO),
            moving: "open",
            backdrop: None,
            backdrop_loader: None,
            backdrop_loading: false,
            backdrop_again: false,
            backdrop_due: false,
            gpu_run: None,
        }
        .with_catalog(catalog)
    }

    fn with_catalog(mut self, catalog: Catalog) -> Self {
        self.set_catalog(Arc::new(catalog));
        self
    }

    fn set_catalog(&mut self, catalog: Arc<Catalog>) {
        self.catalog = catalog;
        self.categories = self.catalog.categories();
        if !self.categories.contains(&self.category) {
            self.category = Category::All;
        }
        self.refilter();
    }

    /// A resident view (lot P-02): hidden at first, shown and hidden by the requests of
    /// `inbox`, its applications read again by `reload` at each opening.
    pub fn resident(mut self, inbox: Inbox, reload: Reload) -> Self {
        self.service = Some(inbox);
        self.reload = Some(reload);
        self.closing = true;
        self.presence = opening(0.0, 0.0, Duration::ZERO);
        self
    }

    pub fn is_resident(&self) -> bool {
        self.service.is_some()
    }

    /// Whether the view is shown, or opening: not hidden nor closing.
    pub fn shown(&self) -> bool {
        self.surface.is_some() && !self.closing && !self.parked
    }

    /// Whether the view is hidden: no surface, or its surface parked.
    fn hidden(&self) -> bool {
        self.surface.is_none() || self.parked
    }

    /// Follows the screens the view's surfaces land on (`ExWlSettings::shell_broadcast`).
    pub fn with_outputs(mut self, outputs: ShellReceiver) -> Self {
        self.outputs = Some(outputs);
        self
    }

    /// Keeps the recent applications in `file` (`recents::file`): read at each opening, written
    /// at each start.
    pub fn with_recents_file(mut self, file: Option<PathBuf>) -> Self {
        self.recents_file = file;
        self
    }

    /// The recent applications, as if read from their file (the captures).
    pub fn with_recents(mut self, ids: Vec<String>) -> Self {
        self.recent_ids = ids;
        self.refilter();
        self
    }

    /// The icons drawn at their size on the screen.
    pub fn rasters(&self) -> &Rasters {
        &self.rasters
    }

    /// Opens the small surface that readies the renderer (`launcher::warm_surface`).
    pub fn warm_up(&mut self) -> Task<Message> {
        let (id, task) = Message::layershell_open(launcher::warm_surface(crate::NAMESPACE));
        self.warming = Some((id, 0));
        task
    }

    /// Loads the blurred wallpaper with `loader` (`session_backdrop`) for a surface drawn in
    /// software; without one, the plain veil.
    pub fn with_backdrop_loader(mut self, loader: Backdrop) -> Self {
        self.backdrop_loader = Some(loader);
        self
    }

    /// Shows `picture` behind, as if loaded.
    pub fn with_backdrop(mut self, picture: Picture) -> Self {
        self.set_backdrop(0, picture);
        self
    }

    /// Whether a blurred wallpaper is loaded.
    pub fn has_backdrop(&self) -> bool {
        self.backdrop.is_some()
    }

    fn set_backdrop(&mut self, key: u64, picture: Picture) {
        let handle = image::Handle::from_rgba(picture.width, picture.height, picture.rgba);
        self.backdrop = Some((key, handle));
    }

    /// Whether the surface needs a backdrop of its own: drawn in software, it has no alpha
    /// (ADR 0018); on the GPU, the compositor blurs the desktop behind the glass.
    fn opaque(&self) -> bool {
        self.backdrop_loader.is_some() && sherlock_ui::surface::gpu_drawn() != Some(true)
    }

    /// Loads the blurred wallpaper on the pool, if it may have changed: another screen, another
    /// theme, or an opening (the wallpaper may have changed meanwhile). Only for a surface
    /// drawn in software.
    fn load_backdrop(&mut self) -> Task<Message> {
        let Some(loader) = self.backdrop_loader.clone().filter(|_| self.opaque()) else {
            return Task::none();
        };
        if self.backdrop_loading {
            self.backdrop_again = true;
            return Task::none();
        }
        self.backdrop_loading = true;
        let screen = (
            (self.size.width * self.scale).round() as u32,
            (self.size.height * self.scale).round() as u32,
        );
        let (theme, current) = (color::active(), self.backdrop.as_ref().map(|(k, _)| *k));
        Task::perform(
            async move { Arc::new(loader(screen, theme, current)) },
            Message::Backdrop,
        )
    }

    /// The view, offering « Lancer avec la carte graphique dédiée » through `gpu_run`
    /// (`sherlockos-gpu-run`), which only a machine with a dedicated card has.
    pub fn with_gpu_run(mut self, gpu_run: Option<PathBuf>) -> Self {
        self.gpu_run = gpu_run;
        self
    }

    /// Pins to the dock in the file at `path` instead of the user's (the tests).
    pub fn with_dock_file(mut self, path: PathBuf) -> Self {
        self.dock_file = Some(path);
        self
    }

    /// The dock's file the menu writes.
    pub fn dock_file(&self) -> Option<&std::path::Path> {
        self.dock_file.as_deref()
    }

    /// The view already open, for the captures: no opening to wait for.
    pub fn opened(mut self) -> Self {
        self.presence = opening(1.0, 1.0, Duration::ZERO);
        self
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// The tile at `place`: the recent ones first, then those of the grid.
    fn tile_at(&self, place: usize) -> Option<&Tile> {
        let index = match place.checked_sub(self.recent.len()) {
            None => self.recent.get(place),
            Some(at) => self.shown.get(at),
        };
        index.and_then(|index| self.catalog.tiles().get(*index))
    }

    /// The tiles shown, by their places: the recent ones first.
    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        self.recent
            .iter()
            .chain(&self.shown)
            .filter_map(|index| self.catalog.tiles().get(*index))
    }

    /// How many places there are: the recent ones and those of the grid.
    fn count(&self) -> usize {
        self.recent.len() + self.shown.len()
    }

    /// The panel laid out for the surface's size.
    pub fn layout(&self) -> look::Layout {
        look::Layout::fit(self.size.width, self.size.height, self.dock_icon)
    }

    /// Columns of a line: those of the grid, one in the list.
    fn columns(&self) -> usize {
        match self.mode {
            Mode::Grid => self.layout().columns,
            Mode::List => 1,
        }
    }

    /// The lines the places are drawn on, each by its first place and its length: the row of
    /// the recent ones, then the grid's.
    fn lines(&self) -> Vec<(usize, usize)> {
        let columns = self.columns().max(1);
        let recent = (!self.recent.is_empty()).then_some((0, self.recent.len()));
        let grid = (0..self.shown.len()).step_by(columns).map(|at| {
            let len = columns.min(self.shown.len() - at);
            (self.recent.len() + at, len)
        });
        recent.into_iter().chain(grid).collect()
    }

    /// How far the view is shown at the last event.
    pub fn presence(&self) -> f64 {
        self.presence.value(self.now)
    }

    /// Whether something still moves: frames are asked for only that long.
    pub fn animating(&self) -> bool {
        let hidden = self.is_resident() && self.hidden();
        self.warming.is_some()
            || (!hidden && !self.presence.is_done(self.now, look::OPEN_PRECISION))
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let frames = if self.animating() {
            window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        };
        let service = match &self.service {
            Some(inbox) => {
                Subscription::run_with(inbox.clone(), Inbox::stream).map(Message::Service)
            }
            None => Subscription::none(),
        };
        // Followed while hidden only: once shown, the surface gives its own size.
        let outputs = match &self.outputs {
            Some(outputs) if self.hidden() => outputs.listen().map(output),
            _ => Subscription::none(),
        };
        Subscription::batch([
            event::listen_with(on_event),
            frames,
            service,
            outputs,
            Subscription::run(launcher::appearance).map(Message::Theme),
        ])
    }

    /// The time of the clock, never before the last event's.
    fn clock(&mut self) -> Duration {
        self.now = self.now.max(self.origin.elapsed());
        self.now
    }

    /// The glass goes towards `to`, shown (1) or gone (0), on its spring; at once with « Réduire
    /// les animations ».
    fn present(&mut self, to: f64) {
        let now = self.clock();
        if motion::reduced() {
            self.presence = opening(to, to, now);
        } else {
            self.presence.retarget(now, to);
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Surface(id) if self.warming.is_some_and(|(w, _)| w == id) => {}
            Message::Surface(id) => {
                self.surface = Some(id);
                if !self.closing {
                    let now = self.clock();
                    self.presence = opening(0.0, 1.0, now);
                    self.present(1.0);
                }
                // iced_exwlshell reports no size for a new surface: asked for, with its scale.
                let scale = window::scale_factor(id).map(Message::Scale);
                let size = window::size(id).map(Message::Resized);
                // The wallpaper is blurred once the size is known.
                self.backdrop_due = true;
                let dnd = window::run(id, dock::dnd::handles).map(Message::DndReady);
                let recents = self.load_recents();
                return Task::batch([operation::focus(QUERY), size, scale, dnd, recents]);
            }
            Message::Service(Request::Toggle) if self.shown() => return self.close(),
            Message::Service(Request::Toggle) => return self.show(),
            Message::Service(Request::Hide) if self.shown() => return self.close(),
            Message::Service(Request::Show) if !self.shown() => return self.show(),
            Message::Service(_) => {}
            Message::Scale(scale) if scale > 0.0 => {
                let changed = scale != self.scale;
                self.scale = scale;
                let backdrop = if changed {
                    self.load_backdrop()
                } else {
                    Task::none()
                };
                return Task::batch([self.draw_icons(), backdrop]);
            }
            Message::Backdrop(outcome) => {
                self.backdrop_loading = false;
                match Arc::unwrap_or_clone(outcome) {
                    Outcome::New(key, picture) => self.set_backdrop(key, picture),
                    Outcome::Nothing => self.backdrop = None,
                    Outcome::Unchanged => {}
                }
                if std::mem::take(&mut self.backdrop_again) {
                    return self.load_backdrop();
                }
            }
            Message::Rasters(rasters) => {
                self.drawing = false;
                self.rasters
                    .merge(Arc::try_unwrap(rasters).unwrap_or_else(|r| (*r).clone()));
                return self.draw_icons();
            }
            Message::Reloaded(catalog) => {
                self.set_catalog(catalog);
                return self.draw_icons();
            }
            Message::Recents(ids) => {
                self.recent_ids = ids;
                self.refilter();
            }
            Message::Theme(theme) => {
                let changed = theme != color::active();
                color::set_active(theme);
                // The wallpaper of the other theme, blurred.
                if changed {
                    return self.load_backdrop();
                }
            }
            // Hidden: the screen it will open on, its icons drawn meanwhile.
            Message::Output(Some((size, scale))) if self.hidden() => {
                tracing::debug!(?size, scale, "screen");
                let changed = size != self.size || scale != self.scale;
                if size != self.size {
                    self.size = size;
                    self.refilter();
                }
                self.scale = scale;
                let backdrop = if changed {
                    self.load_backdrop()
                } else {
                    Task::none()
                };
                return Task::batch([self.draw_icons(), backdrop]);
            }
            // The surface that readies the renderer is one pixel: not the screen.
            Message::Resized(size) if size.width > 1.0 && size.height > 1.0 => {
                let due = std::mem::take(&mut self.backdrop_due);
                if size == self.size && !due {
                    return Task::none();
                }
                tracing::debug!(?size, "surface size");
                if size != self.size {
                    self.size = size;
                    self.refilter();
                }
                return Task::batch([self.draw_icons(), self.load_backdrop()]);
            }
            Message::Query(query) => {
                self.menu = None;
                self.query = query;
                self.refilter();
                let typed = !self.query.trim().is_empty() && self.count() > 0;
                self.selected = typed.then_some(0);
                return scroll_top();
            }
            Message::Category(category) => return self.choose(category),
            Message::Mode(mode) => {
                self.mode = mode;
                self.refilter();
                return Task::batch([scroll_top(), operation::focus(QUERY)]);
            }
            Message::Reveal(Some(y)) => {
                let to = AbsoluteOffset {
                    x: None,
                    y: Some(y),
                };
                return operation::scroll_to(GRID, to);
            }
            Message::Reveal(None) => {}
            Message::Key(key) => return self.key(key),
            // With a menu open, a click elsewhere only closes it.
            Message::Launch(_) | Message::Dismiss | Message::CloseMenu | Message::Inside
                if self.menu.is_some() =>
            {
                self.menu = None;
            }
            Message::Inside => return operation::focus(QUERY),
            Message::Launch(_) if self.dragging => {}
            Message::Launch(place) => return self.launch(place),
            Message::Pointer(point) => {
                self.pointer = point;
                return self.drag_out();
            }
            Message::Hover(place, true) => self.hovered = Some(place),
            Message::Hover(place, false) if self.hovered == Some(place) => self.hovered = None,
            Message::Hover(..) => {}
            Message::Button(true) => self.press = self.hovered.map(|place| (place, self.pointer)),
            Message::Button(false) => self.press = None,
            Message::DndReady(handles) => {
                let Some((link, events)) = handles.and_then(dock::dnd::start) else {
                    return Task::none();
                };
                self.dnd = Some(link);
                return Task::run(events, Message::Dnd);
            }
            Message::Dnd(dock::dnd::Event::DragEnded(taken)) => {
                tracing::info!(taken, "drag to the dock ended");
                self.dragging = false;
                // The pointer reaches the view again at its next opening.
                if let Some(link) = &self.dnd {
                    link.send(dock::dnd::Command::Restore);
                }
                return self.frame(Instant::now());
            }
            Message::Dnd(_) => {}
            // Fading out, the view takes no more input: no menu opens nor runs (lot UI-06).
            Message::Menu(_) | Message::MenuPick(_) if self.closing => {}
            Message::Menu(place) => self.open_menu(place),
            Message::MenuPick(entry) => return self.pick(entry),
            Message::Dismiss => return self.close(),
            Message::Frame(at) => return self.frame(at),
            _ => {}
        }
        Task::none()
    }

    /// Reads the recent applications on the pool.
    fn load_recents(&self) -> Task<Message> {
        match self.recents_file.clone() {
            Some(file) => Task::perform(async move { recents::read(&file) }, Message::Recents),
            None => Task::none(),
        }
    }

    /// A frame: the time moves on; the surface goes once the view faded out.
    fn frame(&mut self, at: Instant) -> Task<Message> {
        self.now = self.now.max(at.saturating_duration_since(self.origin));
        self.frames.tick(at);
        self.frames.viewed(self.view_time.take());
        if let Some((id, seen)) = self.warming {
            if seen >= 1 {
                self.warming = None;
                startup::step("renderer ready", Duration::ZERO);
                return Task::done(Message::RemoveWindow(id));
            }
            self.warming = Some((id, seen + 1));
        }
        let done = self.presence.is_done(self.now, look::OPEN_PRECISION);
        if done {
            self.frames.report(self.moving);
        }
        if done
            && !self.closing
            && std::mem::take(&mut self.reload_due)
            && let Some(reload) = self.reload.clone()
        {
            return Task::perform(async move { Arc::new(reload()) }, Message::Reloaded);
        }
        // A drag to the dock still needs the surface: it goes once the drag ends.
        if !(self.closing && done) || self.dragging {
            return Task::none();
        }
        if !self.is_resident() {
            return iced::exit();
        }
        match self.surface {
            Some(id) if sherlock_ui::surface::gpu_drawn() == Some(true) => self.park(id),
            Some(id) => {
                self.surface = None;
                Task::done(Message::RemoveWindow(id))
            }
            None => Task::none(),
        }
    }

    /// Hides the surface without removing it: one transparent pixel in a corner, under the
    /// windows, without the keyboard. Its renderer keeps what it drew (the icons uploaded, the
    /// glyphs, the shaped names): a new surface took 60 ms more to show its first frame. On the
    /// GPU only, whose surfaces have alpha; in software the surface goes.
    fn park(&mut self, id: Id) -> Task<Message> {
        self.parked = true;
        // The field let go: its caret would blink, and draw the surface again, while hidden.
        let unfocus = iced::advanced::widget::operate(
            iced::advanced::widget::operation::focusable::unfocus(),
        );
        Task::batch([
            unfocus,
            Task::done(Message::KeyboardInteractivityChange {
                id,
                keyboard_interactivity: KeyboardInteractivity::None,
            }),
            Task::done(Message::LayerChange {
                id,
                layer: Layer::Background,
            }),
            Task::done(Message::LayoutChange {
                id,
                anchor: Anchor::Top | Anchor::Left,
                size: LayerSize::px(1, 1),
            }),
        ])
    }

    /// Brings the parked surface back over the screen, with the keyboard.
    fn unpark(&mut self, id: Id) -> Task<Message> {
        self.parked = false;
        let screen = crate::surface();
        Task::batch([
            Task::done(Message::LayoutChange {
                id,
                anchor: screen.anchor,
                size: screen.size,
            }),
            Task::done(Message::LayerChange {
                id,
                layer: screen.layer,
            }),
            Task::done(Message::KeyboardInteractivityChange {
                id,
                keyboard_interactivity: screen.keyboard_interactivity,
            }),
            operation::focus(QUERY),
        ])
    }

    /// Shows the view again, its search empty, on « Toutes », as a new view would be.
    fn show(&mut self) -> Task<Message> {
        let now = self.clock();
        // The frames of this opening only.
        self.frames = startup::Frames::default();
        self.query.clear();
        self.category = Category::All;
        self.menu = None;
        self.launched = None;
        self.closing = false;
        self.moving = "open";
        self.dock_icon = dock_icon(self.dock_file.as_deref());
        self.refilter();
        self.present(1.0);
        let mut tasks = vec![
            hide_other(service::LAUNCHER),
            self.load_backdrop(),
            self.load_recents(),
            scroll_top(),
        ];
        // Read again once the view is open, so that the reading never delays the opening.
        self.reload_due = !std::mem::replace(&mut self.fresh, false);
        match self.surface {
            Some(id) if self.parked => {
                // The opening starts from nothing, now.
                self.presence = opening(0.0, 1.0, now);
                self.present(1.0);
                tasks.push(self.unpark(id));
            }
            Some(_) => tasks.push(operation::focus(QUERY)),
            None => {
                let (id, task) = Message::layershell_open(crate::new_surface());
                self.surface = Some(id);
                tasks.push(task);
            }
        }
        Task::batch(tasks)
    }

    /// The pointer pressed on a tile went far enough: the application is dragged out, to the
    /// dock (lot D-41d), its icon under the pointer, and the view fades away as Launchpad does.
    fn drag_out(&mut self) -> Task<Message> {
        let Some((place, from)) = self.press else {
            return Task::none();
        };
        if self.dragging
            || self.closing
            || from.distance(self.pointer) < sherlock_ui::dock::DRAG_THRESHOLD
        {
            return Task::none();
        }
        let (Some(link), Some(tile)) = (&self.dnd, self.tile_at(place)) else {
            return Task::none();
        };
        let id = tile.id().to_owned();
        link.send(dock::dnd::Command::Drag {
            id: id.clone(),
            icon: self.catalog.icon(tile),
            side: self.icon_side(),
            scale: self.scale.ceil().max(1.0) as i32,
        });
        tracing::info!(id, "dragged to the dock");
        self.press = None;
        self.menu = None;
        self.dragging = true;
        self.close()
    }

    /// Side of an icon on the screen, in its pixels.
    fn icon_side(&self) -> u32 {
        icons::side(look::ICON, self.scale)
    }

    /// Draws on the pool the icons not drawn yet at their size on the screen, one batch at a
    /// time.
    fn draw_icons(&mut self) -> Task<Message> {
        if self.drawing || !self.rasterize {
            return Task::none();
        }
        let side = self.icon_side();
        let missing = self.catalog.tiles().iter().any(|tile| {
            self.catalog
                .icon(tile)
                .is_some_and(|path| self.rasters.get(&path, side).is_none())
        });
        if !missing {
            return Task::none();
        }
        self.drawing = true;
        let catalog = Arc::clone(&self.catalog);
        let done = if self.rasters.side == side {
            self.rasters.clone()
        } else {
            Rasters::default()
        };
        Task::perform(
            async move {
                let started = Instant::now();
                let rasters = icons::draw(&catalog, side, &done);
                tracing::info!(
                    icons = rasters.icons.len(),
                    side,
                    took_ms = startup::millis(started.elapsed()),
                    "icons drawn"
                );
                Arc::new(rasters)
            },
            Message::Rasters,
        )
    }

    /// The tiles of the category and the query, and the recent ones above them in « Toutes »,
    /// in the grid, without a search: one row of them at most. Nothing is selected.
    fn refilter(&mut self) {
        self.shown = self.catalog.filter(&self.query, self.category);
        let row = self.query.trim().is_empty()
            && self.category == Category::All
            && self.mode == Mode::Grid;
        self.recent = if row {
            let mut recent = self.catalog.places(&self.recent_ids);
            recent.truncate(self.layout().columns);
            recent
        } else {
            Vec::new()
        };
        self.selected = None;
    }

    /// Shows the applications of `category`, from the top.
    fn choose(&mut self, category: Category) -> Task<Message> {
        self.menu = None;
        self.category = category;
        self.refilter();
        Task::batch([scroll_top(), operation::focus(QUERY)])
    }

    fn key(&mut self, key: Key) -> Task<Message> {
        match key {
            Key::Enter => {
                let first = (!self.query.trim().is_empty()).then_some(0);
                match self.selected.or(first) {
                    Some(place) => self.launch(place),
                    None => Task::none(),
                }
            }
            // Escape closes the menu, empties the search, then closes the view.
            Key::Escape if self.menu.is_some() => {
                self.menu = None;
                Task::none()
            }
            Key::Escape if !self.query.is_empty() => {
                self.query.clear();
                self.refilter();
                scroll_top()
            }
            Key::Escape => self.close(),
            // The next chip, or the previous one, round.
            Key::Tab | Key::BackTab => {
                let count = self.categories.len().max(1);
                let at = self.categories.iter().position(|c| *c == self.category);
                let next = match (key, at) {
                    (Key::Tab, Some(at)) => (at + 1) % count,
                    (_, Some(at)) => (at + count - 1) % count,
                    _ => 0,
                };
                let category = self.categories.get(next).copied().unwrap_or_default();
                self.choose(category)
            }
            arrow => self.select(arrow),
        }
    }

    /// Moves the selection with an arrow and brings it into view; the first arrow selects the
    /// first tile. Left and Right go along the places, from a line to the next; Up and Down to
    /// the line above or below, in the same column or the last one of a shorter line.
    fn select(&mut self, arrow: Key) -> Task<Message> {
        if self.count() == 0 {
            return Task::none();
        }
        let lines = self.lines();
        let next = match self.selected {
            None => Some(0),
            Some(at) => {
                let line = lines
                    .iter()
                    .rposition(|(first, _)| *first <= at)
                    .unwrap_or(0);
                let column = at - lines.get(line).map_or(0, |(first, _)| *first);
                let on = |line: usize| {
                    lines
                        .get(line)
                        .map(|(first, len)| first + column.min(len.saturating_sub(1)))
                };
                match arrow {
                    Key::Left => at.checked_sub(1),
                    Key::Right => Some(at + 1),
                    Key::Up => line.checked_sub(1).and_then(on),
                    Key::Down => on(line + 1),
                    _ => None,
                }
            }
        };
        match next.filter(|n| *n < self.count()) {
            Some(next) => {
                self.selected = Some(next);
                crate::reveal::find(GRID, SELECTED).map(Message::Reveal)
            }
            None => Task::none(),
        }
    }

    /// Starts tile `place`; the view fades out once it is started, and the application goes
    /// first among the recent ones.
    fn launch(&mut self, place: usize) -> Task<Message> {
        // A second Enter, or a click while fading out, starts nothing.
        if self.closing {
            return Task::none();
        }
        let Some(tile) = self.tile_at(place) else {
            return Task::none();
        };
        let (command, id) = (tile.command.clone(), tile.id().to_owned());
        self.launched = Some(place);
        let record = match self.recents_file.clone() {
            Some(file) => Task::future(async move {
                if let Err(error) = recents::record(&file, &id) {
                    tracing::warn!(%error, "cannot keep the recent applications");
                }
            })
            .discard(),
            None => Task::none(),
        };
        Task::batch([record, self.start(command)])
    }

    /// Starts `command` once the compositor gave the activation token of the click (lot Q-52):
    /// an application already open that gets the launch brings its window forward with it.
    /// The view fades out meanwhile; a start that fails is only logged.
    fn start(&mut self, command: Command) -> Task<Message> {
        let spawn = Arc::clone(&self.spawn);
        let start = move |token: Option<String>| match spawn(&command, token.as_deref()) {
            Ok(pid) => tracing::info!(program = ?command.program, pid, "started"),
            Err(error) => tracing::error!(%error, "cannot start the application"),
        };
        let ask = match self.surface {
            Some(id) => Task::done(Message::RequestActivationToken {
                id,
                sink: launcher::launch::after_token(start),
            }),
            None => {
                start(None);
                Task::none()
            }
        };
        ask.chain(self.close())
    }

    /// Opens the menu of tile `place` where the pointer is.
    fn open_menu(&mut self, place: usize) {
        let Some(tile) = self.tile_at(place) else {
            return;
        };
        let pinned = self
            .dock_file
            .as_deref()
            .is_some_and(|path| dock::pins::is_pinned(path, tile.id()));
        let pin = if pinned { Entry::Unpin } else { Entry::Keep };
        let show = self.evidence().is_some();
        let mut entries = vec![(pin, self.dock_file.is_some()), (Entry::Show, show)];
        if self.gpu_run.is_some() {
            entries.insert(1, (Entry::DedicatedGpu, true));
        }
        self.menu = Some(Menu {
            place,
            at: self.pointer,
            entries,
        });
    }

    /// Evidence, when it is installed.
    fn evidence(&self) -> Option<&Tile> {
        self.catalog.tiles().iter().find(|t| t.id() == EVIDENCE)
    }

    fn pick(&mut self, entry: Entry) -> Task<Message> {
        let Some(menu) = self.menu.take() else {
            return Task::none();
        };
        let Some(tile) = self.tile_at(menu.place) else {
            return Task::none();
        };
        let id = tile.id().to_owned();
        match entry {
            Entry::Keep | Entry::Unpin => {
                let Some(path) = self.dock_file.clone() else {
                    return Task::none();
                };
                match dock::pins::set(&path, &id, entry == Entry::Keep) {
                    Ok(_) => tracing::info!(id, pinned = entry == Entry::Keep, "dock"),
                    Err(error) => tracing::error!(%error, "cannot write the dock's file"),
                }
                Task::none()
            }
            Entry::Show => self.show_in_evidence(menu.place),
            Entry::DedicatedGpu => {
                let Some(gpu_run) = self.gpu_run.clone() else {
                    return Task::none();
                };
                let command = tile.command.clone().on_dedicated_gpu(&gpu_run);
                self.start(command)
            }
        }
    }

    /// Opens Evidence on the folder of the desktop file of tile `place`, then fades out.
    fn show_in_evidence(&mut self, place: usize) -> Task<Message> {
        let folder = self
            .tile_at(place)
            .and_then(|t| t.entry.path.parent())
            .map(PathBuf::from);
        let command = self.evidence().zip(folder).and_then(|(evidence, folder)| {
            let (program, args) = evidence.entry.command(&[folder])?;
            Some(Command {
                program,
                args,
                dir: None,
                app: Some(evidence.entry.id.clone()),
            })
        });
        let Some(command) = command else {
            return Task::none();
        };
        self.start(command)
    }

    /// Fades the glass out; at the last frame, the surface goes, or the program ends.
    fn close(&mut self) -> Task<Message> {
        if self.closing {
            return Task::none();
        }
        self.closing = true;
        self.moving = "close";
        self.present(0.0);
        // Gone at once (« Réduire les animations »): no frame will come to end it.
        if self.presence.is_done(self.now, look::OPEN_PRECISION) {
            return self.frame(Instant::now());
        }
        Task::none()
    }

    pub fn view(&self, id: Id) -> Element<'_, Message> {
        if self.warming.is_some_and(|(w, _)| w == id) {
            return view_warm_up();
        }
        let started = Instant::now();
        let view = self.view_screen();
        self.view_time
            .set(self.view_time.get().max(started.elapsed()));
        view
    }

    /// The whole screen: the panel at its place, springing in and out; around it what closes
    /// the view on a click, which goes no further, as Spotlight does; the menu of a tile.
    pub fn view_screen(&self) -> Element<'_, Message> {
        let shown = self.presence() as f32;
        let opacity = shown.clamp(0.0, 1.0);
        let scale = look::OPEN_SCALE + (1.0 - look::OPEN_SCALE) * shown;
        let layout = self.layout();
        // The colors given when the view is built (the icons' tints) fade with it; `reveal`
        // fades those of the styles, given when it is drawn.
        let panel = color::with_opacity(opacity, || self.view_panel(&layout, opacity));
        let panel = reveal(panel).opacity(opacity).scale(scale, (0.5, 0.5));
        let panel = mouse_area(panel)
            .on_press(Message::Inside)
            .on_right_press(Message::Inside);
        let placed = container(panel)
            .padding(Padding {
                top: layout.top,
                ..Padding::ZERO
            })
            .center_x(Length::Fill);
        let beside = mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
            .on_press(Message::Dismiss)
            .on_right_press(Message::Dismiss)
            .on_middle_press(Message::Dismiss);
        let mut layers: Vec<Element<'_, Message>> = Vec::new();
        if self.opaque() {
            layers.push(self.view_backdrop(opacity));
        }
        layers.extend([beside.into(), placed.into()]);
        if let Some(menu) = &self.menu {
            layers.push(self.view_menu(menu));
        }
        stack(layers)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// Behind a surface drawn in software: the blurred wallpaper, or the veil.
    fn view_backdrop(&self, opacity: f32) -> Element<'_, Message> {
        match &self.backdrop {
            // An image takes its own opacity: `reveal` fades quads and texts.
            Some((_, picture)) => image(picture.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover)
                .opacity(opacity)
                .into(),
            None => reveal(
                container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(look::veil),
            )
            .opacity(opacity)
            .into(),
        }
    }

    /// The glass: the search row and its toggle, the chips, the applications that scroll. It
    /// asks the compositor for the blur behind it, and casts the shadow of floating panels.
    fn view_panel(&self, layout: &look::Layout, opacity: f32) -> Element<'_, Message> {
        let divider = container(Space::new())
            .width(Length::Fill)
            .height(metrics::BORDER_WIDTH)
            .style(glass::divider);
        let body = ui_scroll(self.view_body(layout, opacity));
        let content = column![self.view_search(), divider, self.view_chips(), body];
        let panel = container(content)
            .width(layout.width)
            .height(layout.height)
            .padding(look::PADDING + metrics::BORDER_WIDTH)
            .clip(true)
            .style(glass::panel);
        shadowed(panel, look::RADIUS, Elevation::Panel).into()
    }

    /// The launcher's search row, the grid and list toggle at its end.
    fn view_search(&self) -> Element<'_, Message> {
        let p = color::palette();
        let field = text_input(texts::PLACEHOLDER.get(), &self.query)
            .id(QUERY)
            .on_input(Message::Query)
            .size(glass::QUERY_SIZE)
            .padding(0)
            .style(glass::query);
        let mode =
            |mode, glyph, label| (glyph, label, self.mode == mode, Some(Message::Mode(mode)));
        let toggle = ui::icon_segmented(vec![
            mode(Mode::Grid, Icon::Grid, texts::GRID.get()),
            mode(Mode::List, Icon::Rows, texts::LIST.get()),
        ]);
        row![
            ui::icon(Icon::Search, glass::SEARCH_ICON, p.accent_text),
            field,
            toggle,
        ]
        .spacing(glass::GAP)
        .align_y(Alignment::Center)
        .padding([0.0, glass::SEARCH_PADDING])
        .height(look::SEARCH_HEIGHT)
        .into()
    }

    /// A chip for « Toutes » and each category that holds an application, on as many rows as
    /// the panel's width asks.
    fn view_chips(&self) -> Element<'_, Message> {
        let chips = self.categories.iter().map(|category| {
            let active = *category == self.category;
            look::chip(category.label(), active, Message::Category(*category))
        });
        container(
            row(chips)
                .spacing(look::CHIP_GAP)
                .wrap()
                .vertical_spacing(look::CHIP_GAP),
        )
        .padding(look::CHIPS_PADDING)
        .width(Length::Fill)
        .into()
    }

    /// The applications: the recent ones and the grid, or the list; « Aucune application ».
    fn view_body(&self, layout: &look::Layout, opacity: f32) -> Element<'_, Message> {
        if self.count() == 0 {
            let nothing = ui::body(texts::NOTHING.get()).color(color::palette().text_secondary);
            return container(nothing)
                .center_x(Length::Fill)
                .padding(look::CHIPS_PADDING)
                .into();
        }
        let mut items: Vec<Element<'_, Message>> = Vec::new();
        let label = |title: &str| {
            let (top, side, bottom) = glass::SECTION_PADDING;
            container(ui::section_label(title))
                .padding(Padding {
                    top,
                    right: side,
                    bottom,
                    left: side,
                })
                .into()
        };
        if !self.recent.is_empty() {
            items.push(label(texts::RECENT.get()));
            items.push(self.view_line(0, &self.recent, opacity));
            items.push(label(texts::APPLICATIONS.get()));
        }
        let first = self.recent.len();
        match self.mode {
            Mode::Grid => {
                for (line, tiles) in self.shown.chunks(layout.columns.max(1)).enumerate() {
                    let place = first + line * layout.columns.max(1);
                    items.push(self.view_line(place, tiles, opacity));
                }
            }
            Mode::List => {
                for (at, index) in self.shown.iter().enumerate() {
                    items.push(self.view_row(first + at, *index, opacity));
                }
            }
        }
        container(column(items))
            .padding([0.0, look::GRID_PADDING])
            .width(Length::Fill)
            .into()
    }

    /// A line of the grid: `tiles` from place `first` on.
    fn view_line(&self, first: usize, tiles: &[usize], opacity: f32) -> Element<'_, Message> {
        let cells = tiles
            .iter()
            .enumerate()
            .map(|(at, index)| self.view_cell(first + at, *index, opacity));
        row(cells).into()
    }

    /// An application of the grid: its icon, its name cut with « … ».
    fn view_cell(&self, place: usize, index: usize, opacity: f32) -> Element<'_, Message> {
        let Some(tile) = self.catalog.tiles().get(index) else {
            return Space::new().into();
        };
        // As wide as the name, at most the cell's: centered under the icon.
        let name = container(ui::ellipsis(tile.name())).center_x(look::label_width());
        let body = column![self.view_icon(tile, look::ICON, opacity), name]
            .spacing(look::LABEL_GAP)
            .align_x(Alignment::Center);
        let cell = button(container(body).center_x(Length::Fill))
            .padding(look::CELL_PADDING)
            .width(look::CELL_WIDTH)
            .height(look::cell_height())
            .style(look::cell(self.chosen(place), look::CELL_RADIUS));
        self.clickable(place, cell)
    }

    /// An application of the list: its icon, its name, its generic name or its category.
    fn view_row(&self, place: usize, index: usize, opacity: f32) -> Element<'_, Message> {
        let Some(tile) = self.catalog.tiles().get(index) else {
            return Space::new().into();
        };
        let p = color::palette();
        let line = match &tile.entry.generic_name {
            Some(generic) => generic.as_str(),
            None => tile.category.label(),
        };
        let words = column![
            ui::ellipsis(tile.name()).font(typography::UI_MEDIUM),
            ui::ellipsis(line)
                .size(typography::SMALL_SIZE)
                .color(p.text_secondary),
        ];
        let content = row![self.view_icon(tile, look::LIST_ICON, opacity), words]
            .spacing(glass::GAP)
            .align_y(Alignment::Center);
        let cell = button(container(content).center_y(Length::Fill))
            .padding([0.0, look::ROW_PADDING])
            .width(Length::Fill)
            .height(look::ROW_HEIGHT)
            .style(look::cell(self.chosen(place), glass::ROW_RADIUS));
        self.clickable(place, cell)
    }

    /// Whether the tile at `place` is lit: chosen by the keyboard, or under its menu.
    fn chosen(&self, place: usize) -> bool {
        self.selected == Some(place) || self.menu.as_ref().is_some_and(|m| m.place == place)
    }

    /// A tile that starts on a click, opens its menu on a right click, is followed for a drag
    /// to the dock, and is found by `reveal` when selected.
    fn clickable<'a>(
        &self,
        place: usize,
        cell: iced::widget::Button<'a, Message>,
    ) -> Element<'a, Message> {
        let cell = mouse_area(cell.on_press(Message::Launch(place)))
            .on_right_press(Message::Menu(place))
            .on_enter(Message::Hover(place, true))
            .on_exit(Message::Hover(place, false));
        let cell = container(cell);
        if self.selected == Some(place) {
            cell.id(SELECTED).into()
        } else {
            cell.into()
        }
    }

    /// The icon of `tile` at `side`, from its theme; its initial on a tile when no theme has
    /// one.
    fn view_icon(&self, tile: &Tile, side: f32, opacity: f32) -> Element<'_, Message> {
        match self.catalog.icon(tile) {
            // Smooth edges on the GPU, rasterized once per size step (UI-05). An image takes
            // its own opacity: `reveal` fades quads and texts.
            Some(path) => sherlock_ui::raster::icon(&icon_handle(&path), side)
                .opacity(opacity)
                .into(),
            None => {
                let initial = tile
                    .name()
                    .chars()
                    .next()
                    .and_then(|c| c.to_uppercase().next())
                    .unwrap_or('?');
                let body = side * look::ICON_BODY;
                let tile = container(
                    text(initial.to_string())
                        .font(typography::UI_SEMIBOLD)
                        .size(look::letter_size(body)),
                )
                .center(body)
                .style(look::tile(look::tile_radius(body)));
                container(tile).center(side).into()
            }
        }
    }

    /// The menu of a tile at the pointer, kept on the screen; a click beside closes it.
    fn view_menu(&self, menu: &Menu) -> Element<'_, Message> {
        let items = menu.entries.iter().map(|(entry, enabled)| {
            let pick = enabled.then_some(Message::MenuPick(*entry));
            ui::menu_item(entry.label(), Trailing::None, pick).into()
        });
        let width = look::MENU_WIDTH;
        let height =
            2.0 * metrics::MENU_PADDING + menu.entries.len() as f32 * metrics::MENU_ITEM_HEIGHT;
        let x = menu
            .at
            .x
            .min(self.size.width - width - look::MENU_MARGIN)
            .max(0.0);
        let y = menu
            .at
            .y
            .min(self.size.height - height - look::MENU_MARGIN)
            .max(0.0);
        let placed = pin(ui::floating_menu(items, width)).x(x).y(y);
        mouse_area(placed)
            .on_press(Message::CloseMenu)
            .on_right_press(Message::CloseMenu)
            .into()
    }
}

/// The scroll area of the applications: the desktop's own, with its overlay scroller and its
/// rubber band at the ends (lot UI-11).
fn ui_scroll<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    sherlock_ui::scroll::scroll(content)
        .id(GRID)
        .height(Length::Fill)
        .into()
}

/// Scrolls the applications back to their top.
fn scroll_top() -> Task<Message> {
    let top = AbsoluteOffset {
        x: None,
        y: Some(0.0),
    };
    operation::scroll_to(GRID, top)
}

/// The glass's presence going from `from` to `to`, starting at `start`, on its spring.
fn opening(from: f64, to: f64, start: Duration) -> Animation {
    Animation::new(look::OPEN_SPRING, from, to, start)
}

/// The side of the dock's icons at rest, from its configuration file; the default without one.
fn dock_icon(path: Option<&std::path::Path>) -> f32 {
    path.and_then(|path| dock_config::DockConfig::load(path).ok())
        .map_or(metrics::DOCK_ICON, |(config, _)| config.icon_size)
}

/// The logical size and scale of the screen a surface landed on.
fn output(event: ShellEvent) -> Message {
    let output = match event {
        ShellEvent::WindowOutputChanged {
            output: Some(output),
            ..
        }
        | ShellEvent::OutputAdded(output)
        | ShellEvent::OutputUpdated(output) => output,
        _ => return Message::Output(None),
    };
    let found = output.logical_size.filter(|(w, h)| *w > 0 && *h > 0);
    Message::Output(found.map(|(w, h)| {
        (
            Size::new(w as f32, h as f32),
            output.scale_factor.max(1) as f32,
        )
    }))
}

/// The arrows, Tab, Enter, Escape, the pointer, and the size of the surface, even when the
/// search field took them. A held Enter starts nothing more.
pub fn on_event(event: Event, _: event::Status, _: Id) -> Option<Message> {
    match event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            repeat,
            modifiers,
            ..
        }) => {
            let key = match key {
                keyboard::Key::Named(Named::ArrowLeft) => Key::Left,
                keyboard::Key::Named(Named::ArrowRight) => Key::Right,
                keyboard::Key::Named(Named::ArrowUp) => Key::Up,
                keyboard::Key::Named(Named::ArrowDown) => Key::Down,
                keyboard::Key::Named(Named::Enter) if !repeat => Key::Enter,
                keyboard::Key::Named(Named::Escape) => Key::Escape,
                keyboard::Key::Named(Named::Tab) if modifiers.shift() => Key::BackTab,
                keyboard::Key::Named(Named::Tab) => Key::Tab,
                _ => return None,
            };
            Some(Message::Key(key))
        }
        Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::Pointer(position)),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
            Some(Message::Button(true))
        }
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            Some(Message::Button(false))
        }
        Event::Window(window::Event::Resized(size)) => Some(Message::Resized(size)),
        _ => None,
    }
}
