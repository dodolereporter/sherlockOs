//! The text clipboard of Control Room's fields on Wayland (lot CR-01), as Evidence serves its
//! own (lot Q-63): a thread with a data device of its own on the runtime's Wayland connection,
//! on a queue of its own, instead of smithay-clipboard's second state of the protocol over the
//! same socket. Only the clipboard: the primary selection (the middle button) is not served.

use std::io::{Read as _, Write as _};
use std::os::fd::{AsFd as _, AsRawFd as _, OwnedFd};
use std::sync::{Mutex, OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use iced::advanced::clipboard::Kind;
use wayland_client::protocol::{
    wl_data_device::{self, WlDataDevice},
    wl_data_device_manager::WlDataDeviceManager,
    wl_data_offer::{self, WlDataOffer},
    wl_data_source::{self, WlDataSource},
    wl_keyboard::{self, WlKeyboard},
    wl_registry::{self, WlRegistry},
    wl_seat::{self, WlSeat},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop, event_created_child,
};

/// The text types offered and read, the preferred first.
const TEXTS: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];
/// How long a field waits for the clipboard's text: iced's clipboard reads at once.
const PATIENCE: Duration = Duration::from_millis(400);
/// Most bytes read from the clipboard.
const MAX_BYTES: usize = 1 << 20;

/// What the fields ask of the thread.
enum Command {
    Write(String),
    Read(mpsc::Sender<Option<String>>),
}

/// The runtime's connection, given by `shell::run`.
static SHARED: OnceLock<Connection> = OnceLock::new();
/// The thread's commands, once started.
static LINK: Mutex<Option<mpsc::Sender<Command>>> = Mutex::new(None);

/// Control Room runs on `iced_exwlshell` with this connection: the clipboard uses it too.
/// Its thread starts at once, to know the keyboard's serials before the first copy.
pub fn share(connection: Connection) {
    let _ = SHARED.set(connection.clone());
    if let Ok(mut link) = LINK.lock() {
        *link = start(connection);
    }
}

/// The clipboard of a window of the runtime (`iced_exwlshell::set_text_clipboard`).
pub fn session() -> Box<dyn iced_exwlshell::TextClipboard> {
    Box::new(Session)
}

struct Session;

impl Session {
    /// Sends `command` to the thread, started on first use.
    fn send(command: Command) -> bool {
        let Ok(mut link) = LINK.lock() else {
            return false;
        };
        if link.is_none() {
            *link = SHARED.get().cloned().and_then(start);
        }
        link.as_ref().is_some_and(|l| l.send(command).is_ok())
    }
}

impl iced_exwlshell::TextClipboard for Session {
    fn read(&self, kind: Kind) -> Option<String> {
        if kind != Kind::Standard {
            return None;
        }
        let (reply, answer) = mpsc::channel();
        if !Self::send(Command::Read(reply)) {
            return None;
        }
        answer.recv_timeout(PATIENCE).ok().flatten()
    }

    fn write(&mut self, kind: Kind, contents: String) {
        if kind == Kind::Standard {
            Self::send(Command::Write(contents));
        }
    }
}

/// Starts the thread on `connection`.
fn start(connection: Connection) -> Option<mpsc::Sender<Command>> {
    let (commands, received) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name("control-room-clipboard".into())
        .spawn(move || run(&connection, &received));
    match spawned {
        Ok(_) => Some(commands),
        Err(error) => {
            tracing::warn!(%error, "no clipboard");
            None
        }
    }
}

#[derive(Default)]
struct Worker {
    globals: Vec<(u32, String, u32)>,
    seat: Option<WlSeat>,
    manager: Option<WlDataDeviceManager>,
    device: Option<WlDataDevice>,
    /// The serial of the keyboard's last enter or key: what a selection is set with.
    keyed: Option<u32>,
    offers: Vec<(WlDataOffer, Vec<String>)>,
    selection: Option<WlDataOffer>,
}

fn run(connection: &Connection, commands: &mpsc::Receiver<Command>) {
    let mut queue = connection.new_event_queue();
    let qh = queue.handle();
    let mut worker = Worker::default();
    let registry = connection.display().get_registry(&qh, ());
    if let Err(error) = queue.roundtrip(&mut worker) {
        tracing::warn!(%error, "no clipboard");
        return;
    }
    let find = |name: &str| {
        worker
            .globals
            .iter()
            .find(|g| g.1 == name)
            .map(|g| (g.0, g.2))
    };
    if let Some((id, version)) = find(WlSeat::interface().name) {
        worker.seat = Some(registry.bind(id, version.min(5), &qh, ()));
    }
    if let (Some((id, version)), Some(seat)) =
        (find(WlDataDeviceManager::interface().name), &worker.seat)
    {
        let manager: WlDataDeviceManager = registry.bind(id, version.min(3), &qh, ());
        worker.device = Some(manager.get_data_device(seat, &qh, ()));
        worker.manager = Some(manager);
    }
    loop {
        if let Err(error) = queue.dispatch_pending(&mut worker) {
            tracing::warn!(%error, "clipboard stopped");
            return;
        }
        loop {
            match commands.try_recv() {
                Ok(command) => worker.command(command, &qh),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }
        if connection.flush().is_err() {
            return;
        }
        if let Some(guard) = queue.prepare_read() {
            if readable(guard.connection_fd().as_raw_fd(), Duration::from_millis(20)) {
                let _ = guard.read();
            }
        } else {
            thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Worker {
    fn command(&mut self, command: Command, qh: &QueueHandle<Self>) {
        match command {
            Command::Write(text) => {
                let (Some(manager), Some(device), Some(serial)) =
                    (&self.manager, &self.device, self.keyed)
                else {
                    tracing::debug!(keyed = ?self.keyed, "nothing copied: no keyboard serial yet");
                    return;
                };
                let source = manager.create_data_source(qh, Given(text));
                TEXTS.iter().for_each(|t| source.offer((*t).to_owned()));
                device.set_selection(Some(&source), serial);
            }
            Command::Read(reply) => {
                let found = self.selection.as_ref().and_then(|offer| {
                    let types = self.offers.iter().find(|o| o.0 == *offer)?;
                    let mime = TEXTS.into_iter().find(|t| types.1.iter().any(|s| s == t))?;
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
                offer.receive(mime.to_owned(), writer.as_fd());
                drop(writer);
                // Read off this thread: the owner may be slow, or never write.
                let _ = thread::Builder::new()
                    .name("control-room-paste".into())
                    .spawn(move || {
                        let text = read_bounded(OwnedFd::from(reader))
                            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
                        let _ = reply.send(text);
                    });
            }
        }
    }
}

/// Up to `MAX_BYTES`, each piece awaited `PATIENCE` at most.
fn read_bounded(fd: OwnedFd) -> Option<Vec<u8>> {
    let mut file = std::fs::File::from(fd);
    let start = Instant::now();
    let mut data = Vec::new();
    let mut piece = [0; 16 << 10];
    loop {
        if start.elapsed() > PATIENCE || !readable(file.as_raw_fd(), PATIENCE) {
            return None;
        }
        match file.read(&mut piece) {
            Ok(0) => return Some(data),
            Ok(n) if data.len() + n <= MAX_BYTES => data.extend_from_slice(&piece[..n]),
            _ => return None,
        }
    }
}

/// Waits at most `wait` for `fd` to be readable.
fn readable(fd: i32, wait: Duration) -> bool {
    let mut poll = libc_poll(fd);
    let ms = i32::try_from(wait.as_millis()).unwrap_or(i32::MAX);
    // SAFETY: one valid `pollfd`, on the stack, for the duration of the call.
    unsafe { libc::poll(&mut poll, 1, ms) > 0 }
}

fn libc_poll(fd: i32) -> libc::pollfd {
    libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    }
}

/// The text a source of the thread holds.
struct Given(String);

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
            capabilities: WEnum::Value(capabilities),
        } = event
            && capabilities.contains(wl_seat::Capability::Keyboard)
        {
            seat.get_keyboard(qh, ());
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
            wl_keyboard::Event::Enter { serial, .. } | wl_keyboard::Event::Key { serial, .. } => {
                worker.keyed = Some(serial);
            }
            // The keymap is the runtime's business: its file is closed here.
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
                if let Some(old) = std::mem::replace(&mut worker.selection, id) {
                    worker.offers.retain(|o| o.0 != old);
                    old.destroy();
                }
            }
            // A drag over the window: not this thread's, its offer goes.
            wl_data_device::Event::Enter {
                id: Some(offer), ..
            } => {
                worker.offers.retain(|o| o.0 != offer);
                offer.destroy();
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
        if let wl_data_offer::Event::Offer { mime_type } = event
            && let Some((_, types)) = worker.offers.iter_mut().find(|(o, _)| o == offer)
            && types.len() < 64
        {
            types.push(mime_type);
        }
    }
}

impl Dispatch<WlDataSource, Given> for Worker {
    fn event(
        _: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        given: &Given,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd }
                if TEXTS.contains(&mime_type.as_str()) =>
            {
                let text = given.0.clone();
                // Written off this thread: the reader may be slow, or never read.
                let _ = thread::Builder::new()
                    .name("control-room-copy".into())
                    .spawn(move || {
                        let _ = std::fs::File::from(fd).write_all(text.as_bytes());
                    });
            }
            wl_data_source::Event::Cancelled => source.destroy(),
            _ => {}
        }
    }
}

delegate_noop!(Worker: WlDataDeviceManager);
