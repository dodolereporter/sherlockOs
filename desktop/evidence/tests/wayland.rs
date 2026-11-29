//! Evidence on Wayland, the real program, against the compositor without a screen (lots Q-63
//! and Q-64): the clipboard of files and the drag and drop with another application, both
//! ways, while the compositor creates the objects that carry them (`wl_data_offer`).

#[cfg(test)]
mod support;

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::os::fd::{AsFd as _, OwnedFd};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};

    use compositor::State;
    use smithay::backend::input::{ButtonState, KeyState};
    use smithay::input::keyboard::Keycode;
    use smithay::reexports::calloop::EventLoop;
    use smithay::utils::{Logical, Rectangle};
    use smithay::wayland::selection::data_device::request_data_device_client_selection;
    use smithay::wayland::selection::primary_selection::request_primary_client_selection;
    use wayland_client::protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::{DndAction, WlDataDeviceManager},
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
        wl_keyboard::WlKeyboard,
        wl_pointer::{self, WlPointer},
        wl_registry::{self, WlRegistry},
        wl_seat::{self, WlSeat},
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
        wl_surface::WlSurface,
    };
    use wayland_client::{
        Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop, event_created_child,
    };
    use wayland_protocols::wp::primary_selection::zv1::client::{
        zwp_primary_selection_device_manager_v1::ZwpPrimarySelectionDeviceManagerV1 as PrimaryManager,
        zwp_primary_selection_device_v1::{self, ZwpPrimarySelectionDeviceV1 as PrimaryDevice},
        zwp_primary_selection_offer_v1::ZwpPrimarySelectionOfferV1 as PrimaryOffer,
        zwp_primary_selection_source_v1::{self, ZwpPrimarySelectionSourceV1 as PrimarySource},
    };
    use wayland_protocols::xdg::shell::client::{
        xdg_surface::{self, XdgSurface},
        xdg_toplevel::XdgToplevel,
        xdg_wm_base::{self, XdgWmBase},
    };

    /// A small but real PDF.
    const PDF: &[u8] = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
    2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
    3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]>>endobj\n\
    trailer<</Root 1 0 R>>\n%%EOF\n";

    const BTN_LEFT: u32 = 0x110;
    const BTN_MIDDLE: u32 = 0x112;
    const KEY_BACKSPACE: u32 = 22;
    const KEY_HOME: u32 = 110;
    const KEY_END: u32 = 115;
    const KEY_L: u32 = 46;
    // xkb codes: evdev + 8.
    const KEY_DOWN: u32 = 116;
    const KEY_CTRL: u32 = 37;
    const KEY_C: u32 = 54;
    const KEY_SHIFT: u32 = 50;
    const KEY_V: u32 = 55;

    /// The other application: a window of 120 × 90, a data device.
    #[derive(Default)]
    struct Other {
        globals: Vec<(u32, String, u32)>,
        configured: Option<u32>,
        pressed: Option<u32>,
        /// The serial of its keyboard's last enter.
        keyed: Option<u32>,
        offers: Vec<(WlDataOffer, Vec<String>)>,
        /// The drag over its window: the offer, and whether it was dropped.
        over: Option<WlDataOffer>,
        dropped: bool,
    }

    impl Dispatch<WlRegistry, ()> for Other {
        fn event(
            state: &mut Self,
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
                state.globals.push((name, interface, version));
            }
        }
    }

    impl Dispatch<XdgWmBase, ()> for Other {
        fn event(
            _: &mut Self,
            base: &XdgWmBase,
            event: xdg_wm_base::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let xdg_wm_base::Event::Ping { serial } = event {
                base.pong(serial);
            }
        }
    }

    impl Dispatch<XdgSurface, ()> for Other {
        fn event(
            state: &mut Self,
            surface: &XdgSurface,
            event: xdg_surface::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let xdg_surface::Event::Configure { serial } = event {
                surface.ack_configure(serial);
                state.configured = Some(serial);
            }
        }
    }

    impl Dispatch<WlSeat, ()> for Other {
        fn event(
            _: &mut Self,
            seat: &WlSeat,
            event: wl_seat::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_seat::Event::Capabilities {
                capabilities: WEnum::Value(c),
            } = event
            {
                if c.contains(wl_seat::Capability::Pointer) {
                    seat.get_pointer(qh, ());
                }
                if c.contains(wl_seat::Capability::Keyboard) {
                    seat.get_keyboard(qh, ());
                }
            }
        }
    }

    impl Dispatch<WlPointer, ()> for Other {
        fn event(
            state: &mut Self,
            _: &WlPointer,
            event: wl_pointer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_pointer::Event::Button { serial, .. } = event {
                state.pressed = Some(serial);
            }
        }
    }

    impl Dispatch<WlDataDevice, ()> for Other {
        fn event(
            state: &mut Self,
            _: &WlDataDevice,
            event: wl_data_device::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_data_device::Event::DataOffer { id } => state.offers.push((id, Vec::new())),
                wl_data_device::Event::Enter {
                    serial,
                    id: Some(offer),
                    ..
                } => {
                    offer.accept(serial, Some("text/uri-list".into()));
                    offer.set_actions(DndAction::Copy, DndAction::Copy);
                    state.over = Some(offer);
                }
                wl_data_device::Event::Drop => state.dropped = true,
                _ => {}
            }
        }

        event_created_child!(Other, WlDataDevice, [
            wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
        ]);
    }

    impl Dispatch<WlDataOffer, ()> for Other {
        fn event(
            state: &mut Self,
            offer: &WlDataOffer,
            event: wl_data_offer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_data_offer::Event::Offer { mime_type } = event
                && let Some((_, types)) = state.offers.iter_mut().find(|(o, _)| o == offer)
            {
                types.push(mime_type);
            }
        }
    }

    /// What the other application drags: a list with one file.
    struct Dragged(String);

    impl Dispatch<WlDataSource, Dragged> for Other {
        fn event(
            _: &mut Self,
            _: &WlDataSource,
            event: wl_data_source::Event,
            dragged: &Dragged,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_data_source::Event::Send { fd, mime_type } = event {
                // GNOME's list says first whether to copy or move.
                let data = match mime_type.as_str() {
                    "x-special/gnome-copied-files" => {
                        format!("copy\n{}", dragged.0.trim_end())
                    }
                    _ => dragged.0.clone(),
                };
                let _ = std::fs::File::from(fd).write_all(data.as_bytes());
            }
        }
    }

    delegate_noop!(Other: WlCompositor);
    delegate_noop!(Other: ignore WlSurface);
    delegate_noop!(Other: ignore WlShm);
    delegate_noop!(Other: WlShmPool);
    delegate_noop!(Other: ignore WlBuffer);
    impl Dispatch<WlKeyboard, ()> for Other {
        fn event(
            state: &mut Self,
            _: &WlKeyboard,
            event: wayland_client::protocol::wl_keyboard::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wayland_client::protocol::wl_keyboard::Event::Enter { serial, .. } => {
                    state.keyed = Some(serial);
                }
                wayland_client::protocol::wl_keyboard::Event::Leave { .. } => state.keyed = None,
                _ => {}
            }
        }
    }
    delegate_noop!(Other: WlDataDeviceManager);
    delegate_noop!(Other: PrimaryManager);
    delegate_noop!(Other: ignore PrimaryOffer);

    impl Dispatch<PrimaryDevice, ()> for Other {
        fn event(
            _: &mut Self,
            _: &PrimaryDevice,
            _: zwp_primary_selection_device_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }

        event_created_child!(Other, PrimaryDevice, [
            zwp_primary_selection_device_v1::EVT_DATA_OFFER_OPCODE => (PrimaryOffer, ()),
        ]);
    }

    /// What the other application selects (lot E-17).
    struct Selected(String);

    impl Dispatch<PrimarySource, Selected> for Other {
        fn event(
            _: &mut Self,
            _: &PrimarySource,
            event: zwp_primary_selection_source_v1::Event,
            selected: &Selected,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let zwp_primary_selection_source_v1::Event::Send { fd, .. } = event {
                let _ = std::fs::File::from(fd).write_all(selected.0.as_bytes());
            }
        }
    }
    delegate_noop!(Other: ignore XdgToplevel);

    /// The compositor, Evidence in a folder holding `rapport.pdf`, and the other application.
    struct Bench {
        event_loop: EventLoop<'static, State>,
        state: State,
        evidence: Child,
        log: PathBuf,
        folder: PathBuf,
        conn: Connection,
        queue: EventQueue<Other>,
        other: Other,
        time: u32,
    }

    impl Bench {
        fn start(name: &str) -> Self {
            Self::start_with(name, |_| {})
        }

        /// `start`, with `prepare` filling the folder before Evidence lists it.
        fn start_with(name: &str, prepare: impl Fn(&std::path::Path)) -> Self {
            Self::start_on(name, prepare, None)
        }

        /// `start_with`, Evidence on the session bus at `bus` (a document portal of the tests).
        fn start_on(name: &str, prepare: impl Fn(&std::path::Path), bus: Option<&str>) -> Self {
            let tmp = std::env::temp_dir()
                .join(format!("evidence-wayland-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            let (home, runtime) = (tmp.join("home"), tmp.join("run"));
            let folder = home.join("Documents");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::create_dir_all(&runtime).unwrap();
            std::fs::write(folder.join("rapport.pdf"), PDF).unwrap();
            prepare(&folder);
            let event_loop: EventLoop<'static, State> = EventLoop::try_new().unwrap();
            let mut state = State::new(&event_loop).unwrap();
            state.add_output((1440, 900).into(), 1.0);
            let socket = runtime.join("wayland-test");
            state.listen_at(socket.clone(), &event_loop).unwrap();
            let log = tmp.join("evidence.log");
            let out = std::fs::File::create(&log).unwrap();
            let evidence = Command::new(env!("CARGO_BIN_EXE_evidence"))
                .arg(&folder)
                .env_clear()
                .env("HOME", &home)
                .env("XDG_RUNTIME_DIR", &runtime)
                .env("WAYLAND_DISPLAY", &socket)
                .env("PATH", "/usr/bin:/bin")
                .env("RUST_LOG", "info,evidence=debug,sherlock_ui::scroll=trace")
                .envs(bus.map(|b| ("DBUS_SESSION_BUS_ADDRESS", b.to_owned())))
                .stdout(out.try_clone().unwrap())
                .stderr(out)
                .spawn()
                .unwrap();
            let conn =
                Connection::from_socket(std::os::unix::net::UnixStream::connect(&socket).unwrap())
                    .unwrap();
            let queue = conn.new_event_queue();
            let mut bench = Self {
                event_loop,
                state,
                evidence,
                log,
                folder,
                conn,
                queue,
                other: Other::default(),
                time: 0,
            };
            bench.wait("Evidence's window", |b| b.evidence_window().is_some());
            bench
        }

        /// Runs the compositor and the other application for `span`.
        fn pump(&mut self, span: Duration) {
            let start = Instant::now();
            while start.elapsed() < span {
                self.turn();
            }
        }

        fn turn(&mut self) {
            let _ = self.conn.flush();
            self.event_loop
                .dispatch(Some(Duration::from_millis(5)), &mut self.state)
                .unwrap();
            self.state.refresh();
            if let Some(guard) = self.queue.prepare_read() {
                let _ = guard.read();
            }
            self.queue.dispatch_pending(&mut self.other).unwrap();
        }

        fn wait(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
            let start = Instant::now();
            while !done(self) {
                assert!(self.alive(), "Evidence stopped:\n{}", self.log_tail());
                assert!(
                    start.elapsed() < Duration::from_secs(30),
                    "timed out: {what}\n{}",
                    self.log_tail()
                );
                self.turn();
            }
        }

        fn alive(&mut self) -> bool {
            self.evidence.try_wait().ok().flatten().is_none()
        }

        fn log_tail(&self) -> String {
            let text = std::fs::read_to_string(&self.log).unwrap_or_default();
            let lines: Vec<&str> = text.lines().collect();
            lines[lines.len().saturating_sub(40)..].join("\n")
        }

        /// Evidence's window, once it shows something.
        fn evidence_window(&self) -> Option<Rectangle<i32, Logical>> {
            self.state
                .space
                .elements()
                .filter(|w| State::title(w).as_deref() == Some("Evidence"))
                .find_map(|w| self.state.space.element_geometry(w))
                .filter(|r| r.size.w > 0)
        }

        /// Where the first row of the listing is, in the screen: on its name.
        fn first_row(&self) -> (f64, f64) {
            use sherlock_ui::metrics as m;
            let window = self.evidence_window().unwrap();
            let x =
                m::SIDEBAR_WIDTH + m::BORDER_WIDTH + m::LIST_PADDING + m::LIST_ROW_PADDING + 60.0;
            let y = m::TITLE_BAR_HEIGHT
                + m::TOOLBAR_HEIGHT
                + m::LIST_HEADER_HEIGHT
                + 3.0 * m::BORDER_WIDTH
                + m::LIST_TOP_GAP
                + m::LIST_ROW_HEIGHT / 2.0;
            (
                f64::from(window.loc.x) + f64::from(x),
                f64::from(window.loc.y) + f64::from(y),
            )
        }

        fn key(&mut self, code: u32, state: KeyState) {
            self.time += 1;
            self.state
                .keyboard_key(Keycode::new(code), state, self.time);
        }

        fn press(&mut self, at: (f64, f64)) {
            self.time += 1;
            self.state.pointer_motion(at.into(), self.time);
            self.time += 1;
            self.state
                .pointer_button(BTN_LEFT, ButtonState::Pressed, self.time);
        }

        fn release(&mut self) {
            self.time += 1;
            self.state
                .pointer_button(BTN_LEFT, ButtonState::Released, self.time);
        }

        /// Moves the pointer to `to` in a few steps, button held or not.
        fn move_to(&mut self, from: (f64, f64), to: (f64, f64)) {
            for step in 1..=10 {
                let t = f64::from(step) / 10.0;
                let at = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                self.time += 1;
                self.state.pointer_motion(at.into(), self.time);
                self.pump(Duration::from_millis(30));
            }
        }

        /// The other application's window, 120 × 90, its data device.
        fn open_other(&mut self) -> (WlSurface, WlDataDevice, WlDataDeviceManager) {
            let qh = self.queue.handle();
            let _registry = self.conn.display().get_registry(&qh, ());
            self.wait("the globals", |b| {
                b.other.globals.iter().any(|g| g.1 == "wl_shm")
            });
            let bind = |b: &Self, name: &str, max: u32| {
                let (id, _, v) = b
                    .other
                    .globals
                    .iter()
                    .find(|g| g.1 == name)
                    .cloned()
                    .unwrap();
                (id, v.min(max))
            };
            let registry = _registry;
            let (id, v) = bind(self, "wl_compositor", 4);
            let compositor: WlCompositor = registry.bind(id, v, &qh, ());
            let (id, v) = bind(self, "xdg_wm_base", 2);
            let wm_base: XdgWmBase = registry.bind(id, v, &qh, ());
            let (id, _) = bind(self, "wl_shm", 1);
            let shm: WlShm = registry.bind(id, 1, &qh, ());
            let (id, v) = bind(self, "wl_seat", 5);
            let seat: WlSeat = registry.bind(id, v, &qh, ());
            let (id, v) = bind(self, "wl_data_device_manager", 3);
            let manager: WlDataDeviceManager = registry.bind(id, v, &qh, ());
            let device = manager.get_data_device(&seat, &qh, ());
            let surface = compositor.create_surface(&qh, ());
            let xdg = wm_base.get_xdg_surface(&surface, &qh, ());
            let toplevel = xdg.get_toplevel(&qh, ());
            toplevel.set_title("Autre".into());
            surface.commit();
            self.wait("its configure", |b| b.other.configured.is_some());
            let (w, h) = (120, 90);
            let size = w * h * 4;
            let file = tempfile_of(size as u64);
            let pool = shm.create_pool(file.as_fd(), size, &qh, ());
            let buffer = pool.create_buffer(0, w, h, w * 4, Format::Argb8888, &qh, ());
            surface.attach(Some(&buffer), 0, 0);
            surface.commit();
            std::mem::forget(file);
            self.wait("its window", |b| b.other_window().is_some());
            // Beside Evidence's window, below it: a press on either never hides the other.
            let window = self
                .state
                .space
                .elements()
                .find(|w| State::title(w).as_deref() == Some("Autre"))
                .cloned()
                .unwrap();
            self.state.space.map_element(window, (1310, 800), true);
            self.pump(Duration::from_millis(100));
            eprintln!(
                "evidence {:?}, other {:?}, focused {:?}, keyed {:?}",
                self.evidence_window(),
                self.other_window(),
                self.state.focused_window().map(|w| State::title(&w)),
                self.other.keyed
            );
            (surface, device, manager)
        }

        fn other_window(&self) -> Option<Rectangle<i32, Logical>> {
            self.state
                .space
                .elements()
                .filter(|w| State::title(w).as_deref() == Some("Autre"))
                .find_map(|w| self.state.space.element_geometry(w))
                .filter(|r| r.size.w > 0)
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = self.evidence.kill();
            let _ = self.evidence.wait();
            self.state.shutdown();
        }
    }

    /// A file of `size` bytes for a shared memory buffer.
    fn tempfile_of(size: u64) -> std::fs::File {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("evidence-wayland-shm-{}-{n}", std::process::id()));
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(&path).unwrap();
        file.set_len(size).unwrap();
        file
    }

    /// Reads what the selection holds as `mime`, through the compositor.
    fn read_selection(bench: &mut Bench, mime: &str) -> String {
        let (mut reader, writer) = std::os::unix::net::UnixStream::pair().unwrap();
        request_data_device_client_selection(&bench.state.seat, mime.into(), OwnedFd::from(writer))
            .expect("a selection");
        bench.pump(Duration::from_millis(500));
        reader.set_nonblocking(true).unwrap();
        let mut text = String::new();
        let _ = reader.read_to_string(&mut text);
        text
    }

    fn uri(path: &Path) -> String {
        format!("file://{}", path.display())
    }

    /// Lot Q-63: the compositor offers a selection of its own (a `wl_data_offer` it creates)
    /// while Evidence runs, then Ctrl+C on a PDF: Evidence lives on, and its selection holds the
    /// file.
    #[test]
    fn a_copy_of_a_pdf_and_the_offers_of_the_compositor() {
        let mut bench = Bench::start("copy");
        bench.state.copy_png(std::sync::Arc::from(vec![0u8; 16]));
        bench.pump(Duration::from_secs(1));
        assert!(bench.alive(), "Evidence stopped:\n{}", bench.log_tail());
        bench.key(KEY_DOWN, KeyState::Pressed);
        bench.key(KEY_DOWN, KeyState::Released);
        bench.pump(Duration::from_millis(500));
        bench.key(KEY_CTRL, KeyState::Pressed);
        bench.key(KEY_C, KeyState::Pressed);
        bench.key(KEY_C, KeyState::Released);
        bench.key(KEY_CTRL, KeyState::Released);
        bench.pump(Duration::from_secs(1));
        let pdf = bench.folder.join("rapport.pdf");
        let list = read_selection(&mut bench, "text/uri-list");
        assert_eq!(list.trim(), uri(&pdf));
        // « Copier le chemin » (Ctrl+Maj+C): the text clipboard, served on the same
        // connection as the files.
        bench.key(KEY_CTRL, KeyState::Pressed);
        bench.key(KEY_SHIFT, KeyState::Pressed);
        bench.key(KEY_C, KeyState::Pressed);
        bench.key(KEY_C, KeyState::Released);
        bench.key(KEY_SHIFT, KeyState::Released);
        bench.key(KEY_CTRL, KeyState::Released);
        bench.pump(Duration::from_secs(1));
        let text = read_selection(&mut bench, "text/plain;charset=utf-8");
        assert_eq!(text, pdf.display().to_string());
        // Offered again by the compositor, then by Evidence: it lives on.
        bench.state.copy_png(std::sync::Arc::from(vec![0u8; 16]));
        bench.pump(Duration::from_secs(1));
        assert!(bench.alive(), "Evidence stopped:\n{}", bench.log_tail());
    }

    /// Lot Q-64: a file of Evidence dragged onto another application's window arrives there; a
    /// file of the other application dragged into Evidence is copied into its folder.
    #[test]
    fn files_are_dragged_both_ways() {
        let mut bench = Bench::start("drag");
        let (surface, device, manager) = bench.open_other();
        let qh = bench.queue.handle();
        let other = bench.other_window().unwrap();
        let target = (
            f64::from(other.loc.x + other.size.w / 2),
            f64::from(other.loc.y + other.size.h / 2),
        );
        // Out of Evidence: press on the PDF's row, move over the other window, let go.
        let row = bench.first_row();
        bench.press(row);
        bench.pump(Duration::from_millis(300));
        bench.move_to(row, target);
        bench.wait("the drag over the other window", |b| b.other.over.is_some());
        bench.release();
        bench.wait("the drop", |b| b.other.dropped);
        let offer = bench.other.over.clone().unwrap();
        let (mut reader, writer) = std::os::unix::net::UnixStream::pair().unwrap();
        offer.receive("text/uri-list".into(), writer.as_fd());
        drop(writer);
        bench.pump(Duration::from_millis(500));
        reader.set_nonblocking(true).unwrap();
        let mut list = String::new();
        let _ = reader.read_to_string(&mut list);
        assert_eq!(list.trim(), uri(&bench.folder.join("rapport.pdf")));
        offer.finish();
        offer.destroy();
        bench.pump(Duration::from_millis(300));
        assert!(bench.alive(), "Evidence stopped:\n{}", bench.log_tail());

        // Into Evidence: a file of the other application, dropped on Evidence's empty listing.
        let outside = bench.folder.parent().unwrap().join("note.txt");
        std::fs::write(&outside, "une note").unwrap();
        bench.other.pressed = None;
        bench.press(target);
        bench.wait("the press in the other window", |b| {
            b.other.pressed.is_some()
        });
        let serial = bench.other.pressed.unwrap();
        let source = manager.create_data_source(&qh, Dragged(format!("{}\r\n", uri(&outside))));
        source.offer("text/uri-list".into());
        source.set_actions(DndAction::Copy | DndAction::Move);
        device.start_drag(Some(&source), &surface, None, serial);
        bench.pump(Duration::from_millis(200));
        let window = bench.evidence_window().unwrap();
        let empty = (
            f64::from(window.loc.x) + f64::from(sherlock_ui::metrics::SIDEBAR_WIDTH) + 200.0,
            f64::from(window.loc.y + window.size.h) - 120.0,
        );
        bench.move_to(target, empty);
        bench.pump(Duration::from_millis(500));
        bench.release();
        let copied = bench.folder.join("note.txt");
        bench.wait("the file copied into Evidence's folder", |_| {
            copied.exists()
        });
        assert_eq!(std::fs::read_to_string(&copied).unwrap(), "une note");
        assert!(bench.alive(), "Evidence stopped:\n{}", bench.log_tail());
    }

    /// Lot Q-63, as on the laptop: another application owns the clipboard with several types;
    /// Evidence takes the focus and gets its offer, on each of its data devices; the other one
    /// changes it while Evidence is shown. Evidence lives on, and pastes the other's file.
    #[test]
    fn another_application_owns_the_clipboard() {
        let mut bench = Bench::start("selection");
        let (_surface, device, manager) = bench.open_other();
        let qh = bench.queue.handle();
        let other = bench.other_window().unwrap();
        let inside = (
            f64::from(other.loc.x + other.size.w / 2),
            f64::from(other.loc.y + other.size.h / 2),
        );
        let outside = bench.folder.parent().unwrap().join("photo.txt");
        std::fs::write(&outside, "une photo").unwrap();
        let list = format!("{}\r\n", uri(&outside));
        for round in 0..3 {
            // The other window takes the keyboard, and sets the clipboard.
            bench.press(inside);
            bench.release();
            bench.wait("the other window's keyboard", |b| b.other.keyed.is_some());
            let source = manager.create_data_source(&qh, Dragged(list.clone()));
            for mime in [
                "text/uri-list",
                "x-special/gnome-copied-files",
                "text/plain;charset=utf-8",
                "text/plain",
                "UTF8_STRING",
            ] {
                source.offer(mime.into());
            }
            device.set_selection(Some(&source), bench.other.keyed.unwrap());
            bench.pump(Duration::from_millis(300));
            // Evidence takes the focus: the offer comes to it.
            let window = bench.evidence_window().unwrap();
            let empty = (
                f64::from(window.loc.x) + f64::from(sherlock_ui::metrics::SIDEBAR_WIDTH) + 200.0,
                f64::from(window.loc.y + window.size.h) - 120.0,
            );
            bench.press(empty);
            bench.release();
            bench.pump(Duration::from_secs(1));
            assert!(
                bench.alive(),
                "round {round}, Evidence stopped:\n{}",
                bench.log_tail()
            );
        }
        let held = read_selection(&mut bench, "text/uri-list");
        assert_eq!(held, list, "the other application's clipboard");
        // Ctrl+V: the other's file is copied into Evidence's folder.
        bench.key(KEY_CTRL, KeyState::Pressed);
        bench.key(KEY_V, KeyState::Pressed);
        bench.key(KEY_V, KeyState::Released);
        bench.key(KEY_CTRL, KeyState::Released);
        let copied = bench.folder.join("photo.txt");
        bench.wait("the file pasted", |_| copied.exists());
        assert!(bench.alive(), "Evidence stopped:\n{}", bench.log_tail());
    }

    fn read_primary(bench: &mut Bench) -> String {
        let (mut reader, writer) = std::os::unix::net::UnixStream::pair().unwrap();
        if let Err(error) = request_primary_client_selection(
            &bench.state.seat,
            "text/plain;charset=utf-8".into(),
            OwnedFd::from(writer),
        ) {
            panic!("no primary selection: {error:?}\n{}", bench.log_tail());
        }
        bench.pump(Duration::from_millis(500));
        reader.set_nonblocking(true).unwrap();
        let mut text = String::new();
        let _ = reader.read_to_string(&mut text);
        text
    }

    /// Lot E-17: Ctrl+L selects the folder in the path field, which is the primary selection;
    /// another application's selection comes into the field under the middle button.
    #[test]
    fn the_primary_selection_goes_both_ways() {
        use sherlock_ui::metrics as m;
        let mut bench = Bench::start("primary");
        let tap = |bench: &mut Bench, code: u32| {
            bench.key(code, KeyState::Pressed);
            bench.key(code, KeyState::Released);
            bench.pump(Duration::from_millis(60));
        };
        let ctrl = |bench: &mut Bench, code: u32| {
            bench.key(KEY_CTRL, KeyState::Pressed);
            bench.pump(Duration::from_millis(60));
            tap(bench, code);
            bench.key(KEY_CTRL, KeyState::Released);
            bench.pump(Duration::from_millis(200));
        };
        let window = bench.evidence_window().unwrap();
        // The path field, in the middle of the toolbar.
        let field = (
            f64::from(window.loc.x + window.size.w / 2),
            f64::from(window.loc.y)
                + f64::from(m::TITLE_BAR_HEIGHT + m::BORDER_WIDTH + m::TOOLBAR_HEIGHT / 2.0),
        );
        ctrl(&mut bench, KEY_L);
        // The field shows the folder with a slash after it, to go on typing.
        let folder = format!("{}/", bench.folder.display());
        assert_eq!(read_primary(&mut bench), folder);
        // Another application selects a word.
        let (_surface, _device, _manager) = bench.open_other();
        let qh = bench.queue.handle();
        let global = |bench: &Bench, name: &str| {
            bench
                .other
                .globals
                .iter()
                .find(|g| g.1 == name)
                .map(|g| (g.0, g.2))
                .unwrap()
        };
        let registry = bench.conn.display().get_registry(&qh, ());
        let (id, _) = global(&bench, "zwp_primary_selection_device_manager_v1");
        let manager: PrimaryManager = registry.bind(id, 1, &qh, ());
        let (id, version) = global(&bench, "wl_seat");
        let seat: WlSeat = registry.bind(id, version.min(5), &qh, ());
        let device = manager.get_device(&seat, &qh, ());
        let other = bench.other_window().unwrap();
        bench.press((
            f64::from(other.loc.x + other.size.w / 2),
            f64::from(other.loc.y + other.size.h / 2),
        ));
        bench.release();
        bench.wait("the other window's keyboard", |b| b.other.keyed.is_some());
        let source = manager.create_source(&qh, Selected(String::from("clavier")));
        for mime in ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"] {
            source.offer(mime.into());
        }
        device.set_selection(Some(&source), bench.other.keyed.unwrap());
        bench.pump(Duration::from_millis(300));
        // Back in Evidence: the path field emptied, the middle button pastes the word there.
        bench.press(field);
        bench.release();
        bench.pump(Duration::from_millis(300));
        ctrl(&mut bench, KEY_L);
        tap(&mut bench, KEY_BACKSPACE);
        bench.state.pointer_motion(field.into(), 1_000);
        for state in [ButtonState::Pressed, ButtonState::Released] {
            bench.time += 1;
            bench.state.pointer_button(BTN_MIDDLE, state, bench.time);
        }
        bench.pump(Duration::from_millis(600));
        // Selected, the field's text is the primary selection again: the other's word.
        tap(&mut bench, KEY_END);
        bench.key(KEY_SHIFT, KeyState::Pressed);
        bench.pump(Duration::from_millis(60));
        tap(&mut bench, KEY_HOME);
        bench.key(KEY_SHIFT, KeyState::Released);
        bench.pump(Duration::from_millis(200));
        assert_eq!(read_primary(&mut bench), "clavier");
        assert!(bench.alive(), "Evidence stopped:\n{}", bench.log_tail());
    }

    /// The steps of the scroll areas traced so far (lot Q-84): layouts, frames, springs,
    /// glides and bounces, with their values.
    fn scroll_notes(bench: &Bench) -> Vec<(String, f32)> {
        let text = std::fs::read_to_string(&bench.log).unwrap_or_default();
        text.lines()
            .filter_map(|line| {
                let (_, rest) = line.split_once("sherlock_ui::scroll: ")?;
                let (what, value) = rest.split_once(" value=")?;
                Some((what.to_owned(), value.trim().parse().ok()?))
            })
            .collect()
    }

    /// Runs the compositor for `span`, its screen asking for frames as a real one does: the
    /// scroll areas draw, and their frames can be counted.
    fn frames(bench: &mut Bench, span: Duration) {
        let start = Instant::now();
        while start.elapsed() < span {
            bench.turn();
            let outputs: Vec<_> = bench.state.space.outputs().cloned().collect();
            for output in &outputs {
                bench.state.send_frames(output);
            }
        }
    }

    /// Runs the compositor until the listing is still: no layout for half a second (the
    /// icons and the folder's watch come in on their own), ten seconds at most.
    fn settle(bench: &mut Bench) {
        let layouts = |b: &Bench| {
            scroll_notes(b)
                .iter()
                .filter(|(w, _)| w == "layout")
                .count()
        };
        let start = Instant::now();
        loop {
            let before = layouts(bench);
            frames(bench, Duration::from_millis(500));
            if layouts(bench) == before || start.elapsed() > Duration::from_secs(10) {
                break;
            }
        }
    }

    /// The fingers on the touchpad scroll by `dy`, 8 ms after the last event by the
    /// compositor's clock: or lift, with `None`.
    fn finger(bench: &mut Bench, dy: Option<f64>) {
        use smithay::backend::input::{Axis, AxisSource};
        use smithay::input::pointer::AxisFrame;
        bench.time += 8;
        let frame = AxisFrame::new(bench.time).source(AxisSource::Finger);
        let frame = match dy {
            Some(dy) => frame.value(Axis::Vertical, dy),
            None => frame.stop(Axis::Vertical),
        };
        let pointer = bench.state.seat.get_pointer().unwrap();
        pointer.axis(&mut bench.state, frame);
        pointer.frame(&mut bench.state);
    }

    /// Lot Q-84, the touchpad at the end of a long listing, through the compositor as on the
    /// laptop, its moves counted rather than timed: pushed past the end by a slow finger, the
    /// listing stretches without a relayout and without springing back until the fingers
    /// lift, then springs back once; a quick lift glides on, and a glide that meets the end
    /// bounces off it.
    #[test]
    fn the_touchpad_holds_the_stretch_then_glides_and_bounces() {
        let mut bench = Bench::start("touchpad");
        for i in 0..150 {
            std::fs::write(bench.folder.join(format!("note-{i:03}.txt")), "x").unwrap();
        }
        // The folder is watched: the listing takes the new files in.
        frames(&mut bench, Duration::from_millis(1500));
        let at = bench.first_row();
        bench.time += 1;
        bench.state.pointer_motion(at.into(), bench.time);
        bench.key(KEY_END, KeyState::Pressed);
        bench.key(KEY_END, KeyState::Released);
        settle(&mut bench);

        // A slow finger past the end: a move every tenth of a second.
        let start = scroll_notes(&bench).len();
        for _ in 0..8 {
            finger(&mut bench, Some(6.0));
            frames(&mut bench, Duration::from_millis(100));
        }
        let held = scroll_notes(&bench)[start..].to_vec();
        let count =
            |notes: &[(String, f32)], what: &str| notes.iter().filter(|(w, _)| w == what).count();
        assert_eq!(
            count(&held, "spring"),
            0,
            "no spring while the fingers stay: {held:?}"
        );
        assert_eq!(
            count(&held, "layout"),
            0,
            "no relayout while stretched: {held:?}"
        );
        let stretch: Vec<f32> = held
            .iter()
            .filter(|(w, _)| w == "draw")
            .map(|n| n.1)
            .collect();
        assert!(
            stretch.len() >= 8 && stretch.len() <= 8 * 4,
            "a frame or so per move: {stretch:?}"
        );
        assert!(
            stretch.windows(2).all(|w| w[1] >= w[0] - 0.01),
            "only grows: {stretch:?}"
        );
        assert!(*stretch.last().unwrap() > 5.0, "stretched: {stretch:?}");

        // The lift: one spring back, to the end.
        finger(&mut bench, None);
        frames(&mut bench, Duration::from_millis(800));
        let lifted = scroll_notes(&bench)[start + held.len()..].to_vec();
        assert_eq!(count(&lifted, "spring"), 1, "{lifted:?}");
        let back: Vec<f32> = lifted
            .iter()
            .filter(|(w, _)| w == "draw")
            .map(|n| n.1)
            .collect();
        assert!(
            back.windows(2).all(|w| w[1] <= w[0] + 0.01),
            "back smoothly: {back:?}"
        );
        assert!(
            back.last().is_some_and(|s| s.abs() < 0.5),
            "at its end: {back:?}"
        );

        // Up a little, then a quick flick down: it glides into the end and bounces off it.
        for _ in 0..10 {
            finger(&mut bench, Some(-20.0));
            frames(&mut bench, Duration::from_millis(8));
        }
        // The fingers rest before they lift: no glide.
        bench.time += 100;
        frames(&mut bench, Duration::from_millis(100));
        finger(&mut bench, None);
        frames(&mut bench, Duration::from_millis(300));
        let start = scroll_notes(&bench).len();
        for _ in 0..6 {
            finger(&mut bench, Some(30.0));
            frames(&mut bench, Duration::from_millis(8));
        }
        finger(&mut bench, None);
        frames(&mut bench, Duration::from_millis(1500));
        let flick = scroll_notes(&bench)[start..].to_vec();
        assert_eq!(count(&flick, "glide"), 1, "{flick:?}");
        assert_eq!(count(&flick, "bounce"), 1, "{flick:?}");
        let peak = flick
            .iter()
            .filter(|(w, _)| w == "draw")
            .map(|n| n.1.abs())
            .fold(0.0, f32::max);
        assert!(peak > 1.0 && peak < 60.0, "a small bounce: {peak} px");
        assert!(bench.alive(), "Evidence stopped:\n{}", bench.log_tail());
    }

    /// Lot E-19, as on the laptop: a file dragged onto a folder of the same window moves into
    /// it, the drag going through the compositor as any other.
    #[test]
    fn a_file_is_dragged_onto_a_folder_of_the_same_window() {
        // The folder comes first in the listing, the file second.
        let mut bench = Bench::start_with("drag-inside", |folder| {
            std::fs::create_dir(folder.join("dossier")).unwrap();
        });
        let moved = bench.folder.join("dossier/rapport.pdf");
        let folder_row = bench.first_row();
        let file_row = (
            folder_row.0,
            folder_row.1 + f64::from(sherlock_ui::metrics::LIST_ROW_HEIGHT),
        );
        bench.press(file_row);
        bench.pump(Duration::from_millis(300));
        bench.move_to(file_row, folder_row);
        bench.pump(Duration::from_millis(500));
        bench.release();
        bench.wait("the file moved into the folder", |_| moved.exists());
        assert!(!bench.folder.join("rapport.pdf").exists());
        assert!(bench.alive(), "Evidence stopped:\n{}", bench.log_tail());
    }

    /// Where the sidebar's first favourite (the home folder) is, in the screen.
    fn home_place(bench: &Bench) -> (f64, f64) {
        use sherlock_ui::metrics as m;
        let window = bench.evidence_window().unwrap();
        let (top, _, _) = m::SIDEBAR_PADDING;
        let (section_top, _, section_bottom) = m::NAV_SECTION_PADDING;
        let label = sherlock_ui::typography::SECTION_LABEL_SIZE * 1.3;
        let y = m::TITLE_BAR_HEIGHT
            + m::TOOLBAR_HEIGHT
            + 2.0 * m::BORDER_WIDTH
            + top
            + section_top
            + label
            + section_bottom
            + m::NAV_ITEM_HEIGHT / 2.0;
        (
            f64::from(window.loc.x) + 60.0,
            f64::from(window.loc.y) + f64::from(y),
        )
    }

    /// Lot E-19: a file dragged onto a place of the sidebar moves into it.
    #[test]
    fn a_file_is_dragged_onto_a_place_of_the_sidebar() {
        let mut bench = Bench::start("drag-sidebar");
        let row = bench.first_row();
        let home = bench.folder.parent().unwrap().join("rapport.pdf");
        bench.press(row);
        bench.pump(Duration::from_millis(300));
        let place = home_place(&bench);
        bench.move_to(row, place);
        bench.pump(Duration::from_millis(500));
        bench.release();
        bench.wait("the file moved into the home folder", |_| home.exists());
        assert!(!bench.folder.join("rapport.pdf").exists());
        assert!(bench.alive(), "Evidence stopped:\n{}", bench.log_tail());
    }

    /// Lot E-19: copied in Evidence, a file is given to a sandboxed application through the
    /// document portal: the other application reads only the portal's key, and gets the file.
    #[test]
    fn a_sandboxed_application_gets_the_file_through_the_portal() {
        let bus = super::support::portal::Bus::start();
        let mut bench = Bench::start_on("portal", |_| {}, Some(&bus.address));
        bench.pump(Duration::from_secs(2));
        let row = bench.first_row();
        bench.press(row);
        bench.release();
        bench.pump(Duration::from_millis(300));
        bench.key(KEY_CTRL, KeyState::Pressed);
        bench.pump(Duration::from_millis(60));
        bench.key(KEY_C, KeyState::Pressed);
        bench.key(KEY_C, KeyState::Released);
        bench.key(KEY_CTRL, KeyState::Released);
        bench.pump(Duration::from_millis(300));
        let key = read_selection(&mut bench, "application/vnd.portal.filetransfer");
        assert!(!key.is_empty(), "a key:\n{}", bench.log_tail());
        let files = evidence::portal::retrieve_on(&bus.connect(), &key);
        assert_eq!(files, Some(vec![bench.folder.join("rapport.pdf")]));
        assert!(bench.alive(), "Evidence stopped:\n{}", bench.log_tail());
    }
}
