//! Drag and drop and the clipboard of files with the other applications (lot E-03), on the
//! Wayland connection of the window.
//!
//! winit, under iced, neither starts a drag nor receives a drop on Wayland, and iced's clipboard
//! only knows text. Evidence speaks `wl_data_device` itself, on the window's own connection
//! (`Backend::from_foreign_display`), with an event queue of its own in a thread: its own
//! `wl_seat`, `wl_pointer` (for the serial of the press that starts a drag) and `wl_keyboard`
//! (for the serial of the key that copies), a data device, and the drag icon's surface. The
//! interface thread sends it `Command`s and gets `Event`s back.
//!
//! What comes from the others is bounded (`transfer::MAX_BYTES`, `PATIENCE` per piece) and read
//! off the interface thread.

use std::{
    fs::File,
    io::{Read as _, Write as _},
    os::fd::{AsFd as _, AsRawFd as _, FromRawFd as _, OwnedFd},
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use iced::futures::channel::mpsc as stream;
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
    backend::{Backend, ObjectId},
    event_created_child,
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_compositor::WlCompositor,
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::{DndAction, WlDataDeviceManager},
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
        wl_keyboard::{self, WlKeyboard},
        wl_pointer::{self, WlPointer},
        wl_registry::{self, WlRegistry},
        wl_seat::{self, WlSeat},
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
        wl_surface::WlSurface,
    },
};

use wayland_protocols::wp::primary_selection::zv1::client::{
    zwp_primary_selection_device_manager_v1::ZwpPrimarySelectionDeviceManagerV1 as PrimaryManager,
    zwp_primary_selection_device_v1::{self, ZwpPrimarySelectionDeviceV1 as PrimaryDevice},
    zwp_primary_selection_offer_v1::{self, ZwpPrimarySelectionOfferV1 as PrimaryOffer},
    zwp_primary_selection_source_v1::{self, ZwpPrimarySelectionSourceV1 as PrimarySource},
};

use crate::transfer::{self, Mode};

/// Longest wait for the other application to write the next piece of a list.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long the icon of a refused drag stays, for the compositor to glide it back.
const ICON_LINGER: Duration = sherlock_ui::drag::RETURN;
/// Pace of the thread when nothing comes.
const TICK: Duration = Duration::from_millis(16);

/// The picture under the pointer during a drag: straight-alpha RGBA, at `scale` pixels per
/// logical pixel, with the pointer at `hotspot` (logical) in it.
#[derive(Debug, Clone)]
pub struct Icon {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub scale: i32,
    pub hotspot: (i32, i32),
}

/// What the interface asks.
#[derive(Debug)]
pub enum Command {
    /// The window's surface, which drags start from: the thread starts before the window
    /// exists, with the connection (lot E-19).
    Surface(Handles),
    /// The pointer, pressed on an item, moved far enough: drag these files, shown by the
    /// first ones (`drag_image`).
    Drag(Vec<PathBuf>, Vec<crate::drag_image::Item>),
    /// Ctrl + C or Ctrl + X: these files go to the clipboard.
    Clip(Mode, Vec<PathBuf>),
    /// Ctrl + V: the files of the clipboard, if it holds some (`Event::Pasted`).
    Paste,
    /// The text clipboard of the fields and of « Copier le chemin » (`SessionText`, lot Q-63):
    /// this text to the clipboard; the clipboard's text, to `reply`.
    ClipText(String),
    ReadText(mpsc::Sender<Option<String>>),
    /// The same for the primary selection (lot E-17): the text selected in a field; the text
    /// another application selected, for the middle button.
    SelectText(String),
    ReadSelected(mpsc::Sender<Option<String>>),
    /// The action wanted for a drop on the window, from the keys held: copy with Ctrl.
    Prefer(Action),
    /// A drop on the window cannot land where the pointer is (not a folder, the folder dragged
    /// itself): it is refused until `accept` again.
    Accept(bool),
}

/// What the drop does with the files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Copy,
    Move,
}

/// What happens on the Wayland side.
#[derive(Debug, Clone)]
pub enum Event {
    /// Files are dragged over the window, at that logical point.
    Over(f32, f32),
    /// They left it, or the drag was cancelled.
    Left,
    /// They were dropped there, to be copied or moved.
    Dropped(f32, f32, Action, Vec<PathBuf>),
    /// The drag started here is over: taken, or not.
    DragEnded(bool),
    /// The files of the clipboard (`None`: none).
    Pasted(Option<(Mode, Vec<PathBuf>)>),
}

/// The thread, for the interface.
#[derive(Debug, Clone)]
pub struct Link {
    commands: mpsc::Sender<Command>,
}

impl Link {
    pub fn send(&self, command: Command) {
        if self.commands.send(command).is_err() {
            tracing::warn!("drag and drop thread gone: nothing is dragged, dropped or pasted");
        }
    }

    /// A link to no thread: the commands come out of the receiver.
    #[cfg(test)]
    pub(crate) fn for_tests() -> (Self, mpsc::Receiver<Command>) {
        let (commands, received) = mpsc::channel();
        (Self { commands }, received)
    }
}

/// The raw pointers of the window's `wl_display` and `wl_surface`, as numbers to cross threads.
#[derive(Debug, Clone, Copy)]
pub struct Handles {
    display: usize,
    surface: usize,
}

/// The Wayland pointers of `window`, if it is on Wayland.
pub fn handles(window: &dyn iced::window::Window) -> Option<Handles> {
    use iced::window::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
    let display = match window.display_handle().ok()?.as_raw() {
        RawDisplayHandle::Wayland(d) => d.display.as_ptr() as usize,
        _ => return None,
    };
    let surface = match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Wayland(w) => w.surface.as_ptr() as usize,
        _ => return None,
    };
    Some(Handles { display, surface })
}

/// The connection Evidence gives its Wayland runtime (`shell::run`, lot Q-63).
static SHARED: std::sync::OnceLock<Connection> = std::sync::OnceLock::new();

/// The thread started with the connection, before the window: its link and its events,
/// handed to the interface once.
static EARLY: std::sync::Mutex<Option<(Link, stream::UnboundedReceiver<Event>)>> =
    std::sync::Mutex::new(None);

/// Evidence runs on `iced_exwlshell` with this connection: the drag and drop uses it too. The
/// thread starts now, so that its pointer follows every press from the first one (lot E-19: a
/// drag right after the window opened went without a press, « no press seen »).
pub fn share(connection: Connection) {
    let _ = SHARED.set(connection.clone());
    if let Some(started) = spawn(connection, None)
        && let Ok(mut early) = EARLY.lock()
    {
        *early = Some(started);
    }
}

/// Starts the thread on `conn`; `surface`, the window's, may come later (`Command::Surface`).
fn spawn(
    conn: Connection,
    surface: Option<WlSurface>,
) -> Option<(Link, stream::UnboundedReceiver<Event>)> {
    let (commands, received) = mpsc::channel();
    let (events, stream) = stream::unbounded();
    let spawned = thread::Builder::new()
        .name("evidence-dnd".into())
        .spawn(move || run(conn, surface, received, events));
    if let Ok(mut link) = TEXT_LINK.lock() {
        *link = Some(commands.clone());
    }
    match spawned {
        Ok(_) => Some((Link { commands }, stream)),
        Err(err) => {
            tracing::warn!("no drag and drop: {err}");
            None
        }
    }
}

/// The window's surface on `conn`, from its raw pointer.
fn surface_of(conn: &Connection, handles: Handles) -> Option<WlSurface> {
    // SAFETY: `surface` is the window's live `wl_surface`, of the same display, kept by the
    // runtime as long as the window. It is only named in requests (`start_drag`), never
    // destroyed here.
    let id =
        unsafe { ObjectId::from_ptr(WlSurface::interface(), handles.surface as *mut _) }.ok()?;
    WlSurface::from_id(conn, id).ok()
}

/// The thread started with the connection (`share`), for the interface as it is built (lot
/// Q-87): a press that comes before the window's `Opened` has come back is a press that may drag.
/// The window's surface follows with `Command::Surface`.
pub fn early() -> Option<(Link, stream::UnboundedReceiver<Event>)> {
    EARLY.lock().ok().and_then(|mut e| e.take())
}

/// Starts the thread on the window's connection, when none started with it (`early`). The
/// events come through the receiver.
pub fn start(handles: Handles) -> Option<(Link, stream::UnboundedReceiver<Event>)> {
    let conn = match SHARED.get() {
        // The runtime's own connection, the same state of the protocol: this thread reads
        // into an event queue of its own.
        Some(shared) => shared.clone(),
        // winit (X11 aside: on an old compositor) gives only its display: a second state
        // over libwayland's, as winit's clipboard does.
        // SAFETY: `display` is the `wl_display` of the window that iced keeps open for the
        // whole life of the application (Evidence has one window, and quits with it).
        // libwayland-client is thread-safe: this connection reads into an event queue of its
        // own.
        None => Connection::from_backend(unsafe {
            Backend::from_foreign_display(handles.display as *mut _)
        }),
    };
    let surface = surface_of(&conn, handles)?;
    spawn(conn, Some(surface))
}

/// The text types offered and read, the preferred first.
const TEXTS: [&str; 3] = [transfer::TEXT, "UTF8_STRING", "text/plain"];
/// How long a field waits for the clipboard's text: the clipboard of iced reads at once.
const TEXT_PATIENCE: Duration = Duration::from_millis(400);

/// The thread's commands, for the text clipboard of the runtime.
static TEXT_LINK: std::sync::Mutex<Option<mpsc::Sender<Command>>> = std::sync::Mutex::new(None);

/// The text clipboard of the fields under `iced_exwlshell` (lot Q-63): served by this thread,
/// on the runtime's own connection, instead of smithay-clipboard's second state of the
/// protocol over the same socket. The primary selection (selecting copies, the middle button
/// pastes, lot E-17) goes the same way, with `zwp_primary_selection_v1`.
pub struct SessionText;

impl SessionText {
    fn send(command: Command) -> bool {
        let link = TEXT_LINK.lock().ok().and_then(|l| l.clone());
        link.is_some_and(|l| l.send(command).is_ok())
    }
}

impl iced_exwlshell::TextClipboard for SessionText {
    fn read(&self, kind: iced::advanced::clipboard::Kind) -> Option<String> {
        let (reply, answer) = mpsc::channel();
        let command = match kind {
            iced::advanced::clipboard::Kind::Standard => Command::ReadText(reply),
            iced::advanced::clipboard::Kind::Primary => Command::ReadSelected(reply),
        };
        if !Self::send(command) {
            return None;
        }
        answer.recv_timeout(TEXT_PATIENCE).ok().flatten()
    }

    fn write(&mut self, kind: iced::advanced::clipboard::Kind, contents: String) {
        Self::send(match kind {
            iced::advanced::clipboard::Kind::Standard => Command::ClipText(contents),
            iced::advanced::clipboard::Kind::Primary => Command::SelectText(contents),
        });
    }
}

/// What a reading thread hands back.
enum Read {
    Dropped(WlDataOffer, Option<(Mode, Vec<PathBuf>)>),
    Pasted(Option<(Mode, Vec<PathBuf>)>),
}

/// The types of files Evidence reads, the one it prefers first: the lists of paths, then the
/// document portal's key (lot E-19), which a sandboxed application offers because its paths
/// may mean nothing outside its sandbox.
const RECEIVED: [&str; 3] = [
    transfer::GNOME_FILES,
    transfer::URI_LIST,
    crate::portal::FILE_TRANSFER,
];

/// The files of `offer`, read first as `mime`. When the list names no file of this machine
/// (a sandbox's own paths) and the offer has the portal's key too, the key is read and the
/// portal gives the files. On a reading thread only: it waits on the other application and
/// calls the session bus.
fn files_of(
    offer: &WlDataOffer,
    mime: &str,
    portal: bool,
    data: Option<Vec<u8>>,
) -> Option<(Mode, Vec<PathBuf>)> {
    if mime == crate::portal::FILE_TRANSFER {
        let key = String::from_utf8_lossy(&data?).into_owned();
        return crate::portal::retrieve(&key).map(|paths| (Mode::Copy, paths));
    }
    let listed = data.and_then(|d| transfer::decode(mime, &d));
    let here = listed
        .as_ref()
        .is_some_and(|(_, paths)| paths.iter().any(|p| p.exists()));
    if here || !portal {
        return listed;
    }
    tracing::info!("the list names no file here: the document portal's key is read");
    let key = read_now(offer, crate::portal::FILE_TRANSFER)?;
    let key = String::from_utf8_lossy(&key).into_owned();
    crate::portal::retrieve(&key).map(|paths| (Mode::Copy, paths))
}

/// Reads `mime` from `offer` on this thread.
fn read_now(offer: &WlDataOffer, mime: &str) -> Option<Vec<u8>> {
    let (reader, writer) = std::io::pipe().ok()?;
    offer.receive(mime.to_string(), writer.as_fd());
    drop(writer);
    if let Some(backend) = offer.backend().upgrade() {
        let _ = backend.flush();
    }
    read_bounded(OwnedFd::from(reader))
}

/// The state of the thread.
struct Worker {
    events: stream::UnboundedSender<Event>,
    reads: mpsc::Sender<Read>,
    globals: Vec<(u32, String, u32)>,
    registry: WlRegistry,
    seat: Option<WlSeat>,
    device: Option<WlDataDevice>,
    compositor: Option<WlCompositor>,
    shm: Option<WlShm>,
    manager: Option<WlDataDeviceManager>,
    /// Serial of the last press of the pointer on the window, and of the last key.
    pressed: Option<u32>,
    /// The surface under the pointer, and the one the button was pressed on: a drag starts from
    /// it when the window's surface has not come yet (lot Q-87).
    pointed: Option<WlSurface>,
    pressed_on: Option<WlSurface>,
    keyed: Option<u32>,
    /// Serial of the last key or button: what the primary selection is set with.
    input: Option<u32>,
    primary_manager: Option<PrimaryManager>,
    primary_device: Option<PrimaryDevice>,
    /// Types of the primary selection's offers, and its current one.
    primary_offers: Vec<(PrimaryOffer, Vec<String>)>,
    primary: Option<PrimaryOffer>,
    /// Types of the offers received, by offer.
    offers: Vec<(WlDataOffer, Vec<String>)>,
    /// The clipboard's offer.
    selection: Option<WlDataOffer>,
    /// The offer dragged over the window, with its serial and where it is.
    over: Option<Over>,
    /// The offer dropped, being read: the `leave` that follows the drop does not end it.
    dropped: Option<Over>,
    preferred: Action,
    accept: bool,
    /// The drag started here: its source and icon.
    dragging: Option<(WlDataSource, Option<WlSurface>)>,
    /// Icons to destroy once the compositor has glided them back.
    lingering: Vec<(WlSurface, Instant)>,
}

struct Over {
    offer: WlDataOffer,
    serial: u32,
    at: (f32, f32),
    action: Option<Action>,
}

/// What a data source gives.
struct Given {
    mode: Mode,
    paths: Vec<PathBuf>,
    drag: bool,
    /// A text instead of files (`Command::ClipText`).
    text: Option<String>,
}

fn run(
    conn: Connection,
    mut surface: Option<WlSurface>,
    commands: mpsc::Receiver<Command>,
    events: stream::UnboundedSender<Event>,
) {
    let mut queue: EventQueue<Worker> = conn.new_event_queue();
    let qh = queue.handle();
    let (reads, read) = mpsc::channel();
    let mut worker = Worker {
        events,
        reads,
        globals: Vec::new(),
        registry: conn.display().get_registry(&qh, ()),
        seat: None,
        device: None,
        compositor: None,
        shm: None,
        manager: None,
        pressed: None,
        pointed: None,
        pressed_on: None,
        keyed: None,
        input: None,
        primary_manager: None,
        primary_device: None,
        primary_offers: Vec::new(),
        primary: None,
        offers: Vec::new(),
        selection: None,
        over: None,
        dropped: None,
        preferred: Action::Move,
        accept: true,
        dragging: None,
        lingering: Vec::new(),
    };
    if let Err(err) = queue.roundtrip(&mut worker) {
        tracing::warn!("no drag and drop: {err}");
        return;
    }
    worker.bind(&qh);
    loop {
        if let Err(err) = queue.dispatch_pending(&mut worker) {
            tracing::warn!("drag and drop stopped: {err}");
            return;
        }
        loop {
            match commands.try_recv() {
                Ok(Command::Surface(handles)) => surface = surface_of(&conn, handles),
                Ok(command) => worker.command(command, surface.as_ref(), &qh),
                Err(mpsc::TryRecvError::Empty) => break,
                // The interface is gone.
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }
        while let Ok(done) = read.try_recv() {
            worker.read_done(done);
        }
        let now = Instant::now();
        worker.lingering.retain(|(icon, until)| {
            let keep = *until > now;
            if !keep {
                icon.destroy();
            }
            keep
        });
        if conn.flush().is_err() {
            return;
        }
        if let Some(guard) = queue.prepare_read() {
            let fd = guard.connection_fd();
            if readable(fd.as_raw_fd(), TICK) {
                // Nothing to read is not an error; a broken connection shows at the dispatch.
                let _ = guard.read();
            }
        } else {
            thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Waits at most `wait` for `fd` to be readable.
fn readable(fd: i32, wait: Duration) -> bool {
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let ms = i32::try_from(wait.as_millis()).unwrap_or(i32::MAX);
    // SAFETY: one valid `pollfd`, on the stack, for the duration of the call.
    unsafe { libc::poll(&mut poll, 1, ms) > 0 }
}

impl Worker {
    fn bind(&mut self, qh: &QueueHandle<Self>) {
        let find = |name: &str| {
            self.globals
                .iter()
                .find(|g| g.1 == name)
                .map(|g| (g.0, g.2))
        };
        let registry = &self.registry;
        if let Some((id, v)) = find(WlSeat::interface().name) {
            self.seat = Some(registry.bind(id, v.min(5), qh, ()));
        }
        if let Some((id, v)) = find(WlCompositor::interface().name) {
            self.compositor = Some(registry.bind(id, v.min(4), qh, ()));
        }
        if let Some((id, _)) = find(WlShm::interface().name) {
            self.shm = Some(registry.bind(id, 1, qh, ()));
        }
        if let Some((id, v)) = find(WlDataDeviceManager::interface().name) {
            let manager: WlDataDeviceManager = registry.bind(id, v.min(3), qh, ());
            if let Some(seat) = &self.seat {
                self.device = Some(manager.get_data_device(seat, qh, ()));
            }
            self.manager = Some(manager);
        }
        if let Some((id, _)) = find(PrimaryManager::interface().name) {
            let manager: PrimaryManager = registry.bind(id, 1, qh, ());
            if let Some(seat) = &self.seat {
                self.primary_device = Some(manager.get_device(seat, qh, ()));
            }
            self.primary_manager = Some(manager);
        }
        // What the compositor offers, said once: a drag that never starts is read here first
        // (lot E-21).
        tracing::info!(
            seat = self.seat.is_some(),
            data_device = self.device.is_some(),
            primary_selection = self.primary_device.is_some(),
            "drag and drop ready"
        );
        if self.device.is_none() {
            tracing::warn!("no drag and drop: the compositor offers no data device for the seat");
        }
    }

    fn send(&self, event: Event) {
        let _ = self.events.unbounded_send(event);
    }

    fn command(&mut self, command: Command, surface: Option<&WlSurface>, qh: &QueueHandle<Self>) {
        match command {
            // Taken by the thread's loop.
            Command::Surface(_) => {}
            Command::Drag(paths, items) => {
                // Drawn here, off the interface thread: a photo's thumbnail is decoded.
                let icon = crate::drag_image::build(&items, paths.len());
                // The window's surface, or, before it came, the one the button was pressed on.
                match surface.cloned().or_else(|| self.pressed_on.clone()) {
                    Some(surface) => self.drag(paths, icon, &surface, qh),
                    None => {
                        tracing::info!("drag not started: no surface");
                        self.send(Event::DragEnded(false));
                    }
                }
            }
            Command::Clip(mode, paths) => {
                let (Some(manager), Some(device), Some(serial)) =
                    (&self.manager, &self.device, self.keyed)
                else {
                    return;
                };
                let source = manager.create_data_source(
                    qh,
                    Given {
                        mode,
                        paths,
                        drag: false,
                        text: None,
                    },
                );
                transfer::OFFERED
                    .iter()
                    .for_each(|t| source.offer(t.to_string()));
                device.set_selection(Some(&source), serial);
            }
            Command::Paste => self.paste(),
            Command::ClipText(text) => {
                let (Some(manager), Some(device), Some(serial)) =
                    (&self.manager, &self.device, self.keyed)
                else {
                    return;
                };
                let source = manager.create_data_source(
                    qh,
                    Given {
                        mode: Mode::Copy,
                        paths: Vec::new(),
                        drag: false,
                        text: Some(text),
                    },
                );
                TEXTS.iter().for_each(|t| source.offer(t.to_string()));
                device.set_selection(Some(&source), serial);
            }
            Command::ReadText(reply) => {
                let offer = self.selection.clone();
                let mime = offer.as_ref().and_then(|offer| {
                    let types = self.types_of(offer);
                    TEXTS.into_iter().find(|t| types.iter().any(|s| s == t))
                });
                match (offer, mime) {
                    (Some(offer), Some(mime)) => receive(&offer, mime, move |data| {
                        let text = data.map(|d| String::from_utf8_lossy(&d).into_owned());
                        let _ = reply.send(text);
                    }),
                    _ => {
                        let _ = reply.send(None);
                    }
                }
            }
            Command::SelectText(text) => {
                let (Some(manager), Some(device), Some(serial)) =
                    (&self.primary_manager, &self.primary_device, self.input)
                else {
                    return;
                };
                let source = manager.create_source(qh, Selected(text));
                TEXTS.iter().for_each(|t| source.offer(t.to_string()));
                device.set_selection(Some(&source), serial);
            }
            Command::ReadSelected(reply) => {
                let found = self.primary.as_ref().and_then(|offer| {
                    let types = &self.primary_offers.iter().find(|o| o.0 == *offer)?.1;
                    let mime = TEXTS.into_iter().find(|t| types.iter().any(|s| s == t))?;
                    Some((offer.clone(), mime))
                });
                let Some((offer, mime)) = found else {
                    let _ = reply.send(None);
                    return;
                };
                let Ok((reader, writer)) = std::io::pipe() else {
                    let _ = reply.send(None);
                    return;
                };
                offer.receive(mime.to_string(), writer.as_fd());
                drop(writer);
                let _ = thread::Builder::new()
                    .name("evidence-receive".into())
                    .spawn(move || {
                        let text = read_bounded(OwnedFd::from(reader))
                            .map(|d| String::from_utf8_lossy(&d).into_owned());
                        let _ = reply.send(text);
                    });
            }
            Command::Prefer(action) => {
                self.preferred = action;
                self.answer();
            }
            Command::Accept(accept) => {
                self.accept = accept;
                self.answer();
            }
        }
    }

    fn drag(
        &mut self,
        paths: Vec<PathBuf>,
        icon: Option<Icon>,
        surface: &WlSurface,
        qh: &QueueHandle<Self>,
    ) {
        let (Some(manager), Some(device)) = (&self.manager, &self.device) else {
            tracing::warn!("drag not started: no data device");
            self.send(Event::DragEnded(false));
            return;
        };
        let Some(serial) = self.pressed else {
            tracing::info!("drag not started: no press seen");
            self.send(Event::DragEnded(false));
            return;
        };
        let count = paths.len();
        let source = manager.create_data_source(
            qh,
            Given {
                mode: Mode::Copy,
                paths,
                drag: true,
                text: None,
            },
        );
        transfer::OFFERED
            .iter()
            .for_each(|t| source.offer(t.to_string()));
        source.set_actions(DndAction::Copy | DndAction::Move);
        tracing::info!(files = count, serial, offered = ?transfer::OFFERED, "drag started");
        let icon = icon.and_then(|icon| self.icon_surface(&icon, qh));
        device.start_drag(Some(&source), surface, icon.as_ref(), serial);
        if let Some((old, old_icon)) = self.dragging.replace((source, icon)) {
            old.destroy();
            if let Some(old_icon) = old_icon {
                old_icon.destroy();
            }
        }
    }

    /// A surface showing `icon`, from a shared memory buffer.
    fn icon_surface(&self, icon: &Icon, qh: &QueueHandle<Self>) -> Option<WlSurface> {
        let (compositor, shm) = (self.compositor.as_ref()?, self.shm.as_ref()?);
        let stride = icon.width.checked_mul(4)?;
        let size = usize::try_from(stride.checked_mul(icon.height)?).ok()?;
        if icon.rgba.len() != size || size == 0 {
            return None;
        }
        // ARGB8888 is little-endian BGRA, premultiplied.
        let mut pixels = Vec::with_capacity(size);
        for p in icon.rgba.as_chunks::<4>().0 {
            let a = u16::from(p[3]);
            let pre = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
            pixels.extend_from_slice(&[pre(p[2]), pre(p[1]), pre(p[0]), p[3]]);
        }
        let mut file = memfd()?;
        file.write_all(&pixels).ok()?;
        let len = i32::try_from(size).ok()?;
        let pool = shm.create_pool(file.as_fd(), len, qh, ());
        let (w, h, s) = (
            i32::try_from(icon.width).ok()?,
            i32::try_from(icon.height).ok()?,
            i32::try_from(stride).ok()?,
        );
        let buffer = pool.create_buffer(0, w, h, s, Format::Argb8888, qh, ());
        pool.destroy();
        let surface = compositor.create_surface(qh, ());
        surface.set_buffer_scale(icon.scale.max(1));
        // The pointer at the hotspot: the icon's corner is that far from it.
        surface.attach(Some(&buffer), -icon.hotspot.0, -icon.hotspot.1);
        surface.damage(0, 0, w, h);
        surface.commit();
        Some(surface)
    }

    /// Accepts the offer dragged over the window, or refuses it, with the actions wanted.
    fn answer(&self) {
        let Some(over) = &self.over else {
            return;
        };
        let chosen = self.chosen(&over.offer);
        if let (Some(mime), true) = (chosen, self.accept) {
            over.offer.accept(over.serial, Some(mime.to_string()));
            let preferred = match self.preferred {
                Action::Copy => DndAction::Copy,
                Action::Move => DndAction::Move,
            };
            over.offer
                .set_actions(DndAction::Copy | DndAction::Move, preferred);
        } else {
            over.offer.accept(over.serial, None);
            over.offer
                .set_actions(DndAction::empty(), DndAction::empty());
        }
    }

    /// The type of files Evidence takes from `offer`, the one it prefers.
    fn chosen(&self, offer: &WlDataOffer) -> Option<&'static str> {
        let types = self.types_of(offer);
        RECEIVED.into_iter().find(|r| types.iter().any(|t| t == r))
    }

    fn types_of(&self, offer: &WlDataOffer) -> &[String] {
        self.offers
            .iter()
            .find(|o| o.0 == *offer)
            .map(|o| o.1.as_slice())
            .unwrap_or_default()
    }

    fn forget(&mut self, offer: &WlDataOffer) {
        self.offers.retain(|o| o.0 != *offer);
        offer.destroy();
    }

    fn paste(&mut self) {
        let Some(offer) = self.selection.clone() else {
            tracing::debug!("nothing to paste: no selection");
            self.send(Event::Pasted(None));
            return;
        };
        let types = self.types_of(&offer).to_vec();
        let Some(mime) = self.chosen(&offer) else {
            tracing::info!(?types, "paste: no files offered");
            self.send(Event::Pasted(None));
            return;
        };
        tracing::info!(?types, chosen = mime, "paste");
        let reads = self.reads.clone();
        let portal = types.iter().any(|t| t == crate::portal::FILE_TRANSFER);
        let read = offer.clone();
        receive(&offer, mime, move |data| {
            let _ = reads.send(Read::Pasted(files_of(&read, mime, portal, data)));
        });
    }

    fn read_done(&mut self, done: Read) {
        match done {
            Read::Pasted(files) => {
                tracing::info!(files = files.as_ref().map_or(0, |f| f.1.len()), "pasted");
                self.send(Event::Pasted(files));
            }
            Read::Dropped(offer, files) => {
                let over = self.dropped.take().filter(|o| o.offer == offer);
                if let (Some((_, paths)), Some(over)) = (files, over) {
                    let action = over.action.unwrap_or(self.preferred);
                    // A sandbox's document is copied, never taken from it.
                    let action = if paths.iter().any(|p| crate::portal::is_document(p)) {
                        Action::Copy
                    } else {
                        action
                    };
                    tracing::info!(files = paths.len(), ?action, "drop received");
                    // Version 3: the drop is done once read; the files are copied or moved
                    // by Evidence, off the interface thread.
                    if offer.version() >= 3 {
                        offer.finish();
                    }
                    self.send(Event::Dropped(over.at.0, over.at.1, action, paths));
                } else {
                    self.send(Event::Left);
                }
                self.forget(&offer);
            }
        }
    }
}

/// Reads `mime` from `offer` in a thread, at most `transfer::MAX_BYTES`, and hands the bytes
/// to `done` (`None` if it failed or went past the bound).
fn receive(offer: &WlDataOffer, mime: &str, done: impl FnOnce(Option<Vec<u8>>) + Send + 'static) {
    let Ok((reader, writer)) = std::io::pipe() else {
        done(None);
        return;
    };
    offer.receive(mime.to_string(), writer.as_fd());
    drop(writer);
    let spawned = thread::Builder::new()
        .name("evidence-receive".into())
        .spawn(move || done(read_bounded(OwnedFd::from(reader))));
    if let Err(err) = spawned {
        tracing::warn!("list of files not read: {err}");
    }
}

/// Up to `transfer::MAX_BYTES` from `fd`, each piece awaited `PATIENCE` at most.
fn read_bounded(fd: OwnedFd) -> Option<Vec<u8>> {
    let mut file = File::from(fd);
    let mut data = Vec::new();
    let mut piece = [0; 16 << 10];
    loop {
        if !readable(file.as_raw_fd(), PATIENCE) {
            return None;
        }
        match file.read(&mut piece) {
            Ok(0) => return Some(data),
            Ok(n) if data.len() + n <= transfer::MAX_BYTES => data.extend_from_slice(&piece[..n]),
            _ => return None,
        }
    }
}

/// An anonymous file in memory, for the icon's pixels.
fn memfd() -> Option<File> {
    // SAFETY: a constant name ending with NUL, and flags of the man page.
    let fd = unsafe { libc::memfd_create(c"evidence-drag-icon".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return None;
    }
    // SAFETY: `fd` was just created and is owned by nothing else.
    Some(unsafe { File::from_raw_fd(fd) })
}

impl Dispatch<WlRegistry, ()> for Worker {
    fn event(
        worker: &mut Self,
        _: &WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            worker.globals.push((name, interface, version));
        }
    }
}

impl Dispatch<WlSeat, ()> for Worker {
    fn event(
        _: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            if caps.contains(wl_seat::Capability::Pointer) {
                tracing::info!("drag and drop: the pointer is followed");
                seat.get_pointer(qh, ());
            }
            if caps.contains(wl_seat::Capability::Keyboard) {
                seat.get_keyboard(qh, ());
            }
        }
    }
}

impl Dispatch<WlPointer, ()> for Worker {
    fn event(
        worker: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter { surface, .. } => worker.pointed = Some(surface),
            wl_pointer::Event::Leave { .. } => worker.pointed = None,
            // Only a button still held may start a drag: the press's serial, until its release.
            wl_pointer::Event::Button {
                serial,
                state: WEnum::Value(state),
                ..
            } => {
                worker.input = Some(serial);
                (worker.pressed, worker.pressed_on) = match state {
                    wl_pointer::ButtonState::Pressed => (Some(serial), worker.pointed.clone()),
                    _ => (None, None),
                };
            }
            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for Worker {
    fn event(
        worker: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { serial, .. } => worker.keyed = Some(serial),
            wl_keyboard::Event::Key { serial, .. } => {
                worker.keyed = Some(serial);
                worker.input = Some(serial);
            }
            // The keymap is winit's business: its file is closed here.
            wl_keyboard::Event::Keymap { fd, .. } => drop(fd),
            _ => {}
        }
    }
}

impl Dispatch<WlDataDevice, ()> for Worker {
    fn event(
        worker: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::DataOffer { id } => worker.offers.push((id, Vec::new())),
            wl_data_device::Event::Selection { id } => {
                if let Some(old) = std::mem::replace(&mut worker.selection, id)
                    && worker.over.as_ref().is_none_or(|o| o.offer != old)
                {
                    worker.forget(&old);
                }
            }
            wl_data_device::Event::Enter {
                serial, x, y, id, ..
            } => {
                let Some(offer) = id else {
                    return;
                };
                let at = (x as f32, y as f32);
                tracing::info!(?at, types = ?worker.types_of(&offer), "drag entered the window");
                worker.over = Some(Over {
                    offer,
                    serial,
                    at,
                    action: None,
                });
                worker.accept = true;
                worker.answer();
                worker.send(Event::Over(at.0, at.1));
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                if let Some(over) = worker.over.as_mut() {
                    over.at = (x as f32, y as f32);
                    let at = over.at;
                    worker.send(Event::Over(at.0, at.1));
                }
            }
            wl_data_device::Event::Leave => {
                if let Some(over) = worker.over.take() {
                    worker.forget(&over.offer);
                }
                worker.send(Event::Left);
            }
            wl_data_device::Event::Drop => {
                let Some(over) = worker.over.take() else {
                    return;
                };
                let offer = over.offer.clone();
                let Some(mime) = worker.chosen(&offer) else {
                    worker.send(Event::Left);
                    return;
                };
                let types = worker.types_of(&offer).to_vec();
                tracing::info!(?types, chosen = mime, "drop");
                let portal = types.iter().any(|t| t == crate::portal::FILE_TRANSFER);
                worker.dropped = Some(over);
                let reads = worker.reads.clone();
                let read = offer.clone();
                receive(&offer, mime, move |data| {
                    let files = files_of(&read, mime, portal, data);
                    let _ = reads.send(Read::Dropped(read, files));
                });
            }
            _ => {}
        }
    }

    event_created_child!(Worker, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
    ]);
}

impl Dispatch<WlDataOffer, ()> for Worker {
    fn event(
        worker: &mut Self,
        offer: &WlDataOffer,
        event: wl_data_offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_offer::Event::Offer { mime_type } => {
                if let Some(types) = worker.offers.iter_mut().find(|o| o.0 == *offer) {
                    // Bounded: a client offering thousands of types gets the first ones.
                    if types.1.len() < 64 {
                        types.1.push(mime_type);
                    }
                }
            }
            wl_data_offer::Event::Action {
                dnd_action: WEnum::Value(action),
            } => {
                if let Some(over) = worker.over.as_mut().filter(|o| o.offer == *offer) {
                    over.action = match action {
                        a if a.contains(DndAction::Copy) => Some(Action::Copy),
                        a if a.contains(DndAction::Move) => Some(Action::Move),
                        _ => None,
                    };
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlDataSource, Given> for Worker {
    fn event(
        worker: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        given: &Given,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd }
                if mime_type == crate::portal::FILE_TRANSFER && given.text.is_none() =>
            {
                // The portal's key, asked on the session bus off this thread: the files go to
                // the portal as descriptors, the reader gets them in its sandbox (lot E-19).
                let paths = given.paths.clone();
                tracing::info!(
                    files = paths.len(),
                    "files asked through the document portal"
                );
                let _ = thread::Builder::new()
                    .name("evidence-portal".into())
                    .spawn(move || {
                        if let Some(key) = crate::portal::export(&paths) {
                            let _ = File::from(fd).write_all(key.as_bytes());
                        }
                    });
            }
            wl_data_source::Event::Send { mime_type, fd } => {
                let data = match &given.text {
                    Some(text) if TEXTS.contains(&mime_type.as_str()) => {
                        Some(text.clone().into_bytes())
                    }
                    Some(_) => None,
                    None => transfer::encode(&mime_type, given.mode, &given.paths),
                };
                let Some(data) = data else {
                    return;
                };
                // Written off this thread: the reader may be slow, or never read.
                let _ = thread::Builder::new()
                    .name("evidence-send".into())
                    .spawn(move || {
                        let _ = File::from(fd).write_all(&data);
                    });
            }
            wl_data_source::Event::Cancelled if given.drag => {
                worker.drag_ended(source, false);
            }
            wl_data_source::Event::Cancelled => source.destroy(),
            wl_data_source::Event::DndFinished => worker.drag_ended(source, true),
            _ => {}
        }
    }
}

impl Worker {
    fn drag_ended(&mut self, source: &WlDataSource, taken: bool) {
        tracing::info!(taken, "drag ended");
        source.destroy();
        let Some((dragged, icon)) = self.dragging.take() else {
            return;
        };
        if dragged != *source {
            self.dragging = Some((dragged, icon));
            return;
        }
        if let Some(icon) = icon {
            match taken {
                true => icon.destroy(),
                // The compositor glides it back while it lives.
                false => self.lingering.push((icon, Instant::now() + ICON_LINGER)),
            }
        }
        self.send(Event::DragEnded(taken));
    }
}

impl Dispatch<WlBuffer, ()> for Worker {
    fn event(
        _: &mut Self,
        buffer: &WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}

wayland_client::delegate_noop!(Worker: ignore WlCompositor);
wayland_client::delegate_noop!(Worker: ignore WlSurface);
wayland_client::delegate_noop!(Worker: ignore WlShm);
wayland_client::delegate_noop!(Worker: ignore WlShmPool);
wayland_client::delegate_noop!(Worker: ignore WlDataDeviceManager);

/// The text selected in a field, given as the primary selection (lot E-17).
struct Selected(String);

impl Dispatch<PrimaryManager, ()> for Worker {
    fn event(
        _: &mut Self,
        _: &PrimaryManager,
        _: <PrimaryManager as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<PrimaryDevice, ()> for Worker {
    fn event(
        worker: &mut Self,
        _: &PrimaryDevice,
        event: zwp_primary_selection_device_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_primary_selection_device_v1::Event::DataOffer { offer } => {
                worker.primary_offers.push((offer, Vec::new()));
            }
            zwp_primary_selection_device_v1::Event::Selection { id } => {
                if let Some(old) = std::mem::replace(&mut worker.primary, id) {
                    worker.primary_offers.retain(|o| o.0 != old);
                    old.destroy();
                }
            }
            _ => {}
        }
    }

    event_created_child!(Worker, PrimaryDevice, [
        zwp_primary_selection_device_v1::EVT_DATA_OFFER_OPCODE => (PrimaryOffer, ()),
    ]);
}

impl Dispatch<PrimaryOffer, ()> for Worker {
    fn event(
        worker: &mut Self,
        offer: &PrimaryOffer,
        event: zwp_primary_selection_offer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_primary_selection_offer_v1::Event::Offer { mime_type } = event
            && let Some((_, types)) = worker.primary_offers.iter_mut().find(|(o, _)| o == offer)
            && types.len() < 64
        {
            types.push(mime_type);
        }
    }
}

impl Dispatch<PrimarySource, Selected> for Worker {
    fn event(
        _: &mut Self,
        source: &PrimarySource,
        event: zwp_primary_selection_source_v1::Event,
        selected: &Selected,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_primary_selection_source_v1::Event::Send { mime_type, fd }
                if TEXTS.contains(&mime_type.as_str()) =>
            {
                let text = selected.0.clone();
                // Written off this thread: the reader may be slow, or never read.
                let _ = thread::Builder::new()
                    .name("evidence-send".into())
                    .spawn(move || {
                        let _ = File::from(fd).write_all(text.as_bytes());
                    });
            }
            zwp_primary_selection_source_v1::Event::Cancelled => source.destroy(),
            _ => {}
        }
    }
}
