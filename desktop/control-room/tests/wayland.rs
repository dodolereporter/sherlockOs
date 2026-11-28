//! Control Room on Wayland, the real program, against the compositor without a screen (lot
//! CR-01): its text clipboard, served on the runtime's own connection, with another
//! application, both ways; and its primary selection (lot E-17).

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::os::fd::{AsFd as _, OwnedFd};
    use std::path::PathBuf;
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

    const BTN_LEFT: u32 = 0x110;
    const BTN_MIDDLE: u32 = 0x112;
    const KEY_BACKSPACE: u32 = 22;
    // xkb codes: evdev + 8. The keys used are where they are in both the US and the French
    // layouts (the compositor takes the layout of the machine): the selection is made with
    // Shift+Home, not Ctrl+A.
    const KEY_CTRL: u32 = 37;
    const KEY_SHIFT: u32 = 50;
    const KEY_HOME: u32 = 110;
    const KEY_END: u32 = 115;
    const KEY_C: u32 = 54;
    const KEY_F: u32 = 41;
    const KEY_V: u32 = 55;
    const KEY_S: u32 = 39;
    const KEY_O: u32 = 32;
    const KEY_N: u32 = 57;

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

    impl Dispatch<PrimarySource, Dragged> for Other {
        fn event(
            _: &mut Self,
            _: &PrimarySource,
            event: zwp_primary_selection_source_v1::Event,
            selected: &Dragged,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let zwp_primary_selection_source_v1::Event::Send { fd, .. } = event {
                let _ = std::fs::File::from(fd).write_all(selected.0.as_bytes());
            }
        }
    }
    delegate_noop!(Other: ignore XdgToplevel);

    /// The compositor, Control Room, and the other application.
    struct Bench {
        event_loop: EventLoop<'static, State>,
        state: State,
        program: Child,
        log: PathBuf,
        conn: Connection,
        queue: EventQueue<Other>,
        other: Other,
        time: u32,
    }

    impl Bench {
        fn start() -> Self {
            // One folder, socket and shared memory per bench: the tests run side by side.
            static BENCHES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = BENCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let tmp = std::env::temp_dir()
                .join(format!("control-room-wayland-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            let (home, runtime) = (tmp.join("home"), tmp.join("run"));
            std::fs::create_dir_all(&home).unwrap();
            std::fs::create_dir_all(&runtime).unwrap();
            let event_loop: EventLoop<'static, State> = EventLoop::try_new().unwrap();
            let mut state = State::new(&event_loop).unwrap();
            state.add_output((1440, 900).into(), 1.0);
            let socket = runtime.join("wayland-test");
            state.listen_at(socket.clone(), &event_loop).unwrap();
            let log = tmp.join("control-room.log");
            let out = std::fs::File::create(&log).unwrap();
            let program = Command::new(env!("CARGO_BIN_EXE_control-room"))
                .env_clear()
                .env("HOME", &home)
                .env("XDG_RUNTIME_DIR", &runtime)
                .env("WAYLAND_DISPLAY", &socket)
                .env("PATH", "/usr/bin:/bin")
                .env("RUST_LOG", "info")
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
                program,
                log,
                conn,
                queue,
                other: Other::default(),
                time: 0,
            };
            bench.wait("Control Room's window", |b| {
                b.window("Control Room").is_some()
            });
            bench.pump(Duration::from_secs(1));
            bench
        }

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
                assert!(self.alive(), "Control Room stopped:\n{}", self.log_tail());
                assert!(
                    start.elapsed() < Duration::from_secs(30),
                    "timed out: {what}\n{}",
                    self.log_tail()
                );
                self.turn();
            }
        }

        fn alive(&mut self) -> bool {
            self.program.try_wait().ok().flatten().is_none()
        }

        fn log_tail(&self) -> String {
            let text = std::fs::read_to_string(&self.log).unwrap_or_default();
            let lines: Vec<&str> = text.lines().collect();
            lines[lines.len().saturating_sub(40)..].join("\n")
        }

        fn window(&self, title: &str) -> Option<Rectangle<i32, Logical>> {
            self.state
                .space
                .elements()
                .filter(|w| State::title(w).as_deref() == Some(title))
                .find_map(|w| self.state.space.element_geometry(w))
                .filter(|r| r.size.w > 0)
        }

        fn other_window(&self) -> Option<Rectangle<i32, Logical>> {
            self.window("Autre")
        }

        fn key(&mut self, code: u32) {
            for state in [KeyState::Pressed, KeyState::Released] {
                self.time += 1;
                self.state
                    .keyboard_key(Keycode::new(code), state, self.time);
            }
            self.pump(Duration::from_millis(60));
        }

        fn ctrl(&mut self, code: u32) {
            self.time += 1;
            self.state
                .keyboard_key(Keycode::new(KEY_CTRL), KeyState::Pressed, self.time);
            // Held a moment, as a hand does: the runtime takes the modifiers in a batch of
            // their own.
            self.pump(Duration::from_millis(60));
            self.key(code);
            self.time += 1;
            self.state
                .keyboard_key(Keycode::new(KEY_CTRL), KeyState::Released, self.time);
            self.pump(Duration::from_millis(200));
        }

        /// Selects the field's text: Shift+Home, the cursor being at its end.
        fn select_all(&mut self) {
            self.key(KEY_END);
            self.time += 1;
            self.state
                .keyboard_key(Keycode::new(KEY_SHIFT), KeyState::Pressed, self.time);
            self.pump(Duration::from_millis(60));
            self.key(KEY_HOME);
            self.time += 1;
            self.state
                .keyboard_key(Keycode::new(KEY_SHIFT), KeyState::Released, self.time);
            self.pump(Duration::from_millis(100));
        }

        fn middle(&mut self, at: (f64, f64)) {
            self.time += 1;
            self.state.pointer_motion(at.into(), self.time);
            for state in [ButtonState::Pressed, ButtonState::Released] {
                self.time += 1;
                self.state.pointer_button(BTN_MIDDLE, state, self.time);
            }
            self.pump(Duration::from_millis(600));
        }

        fn click(&mut self, at: (f64, f64)) {
            self.time += 1;
            self.state.pointer_motion(at.into(), self.time);
            for state in [ButtonState::Pressed, ButtonState::Released] {
                self.time += 1;
                self.state.pointer_button(BTN_LEFT, state, self.time);
            }
            self.pump(Duration::from_millis(200));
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
            (surface, device, manager)
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = self.program.kill();
            let _ = self.program.wait();
            self.state.shutdown();
        }
    }

    fn tempfile_of(size: u64) -> std::fs::File {
        static FILES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = FILES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("control-room-shm-{}-{n}", std::process::id()));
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

    fn read_selection(bench: &mut Bench, mime: &str) -> String {
        let (mut reader, writer) = std::os::unix::net::UnixStream::pair().unwrap();
        if let Err(error) = request_data_device_client_selection(
            &bench.state.seat,
            mime.into(),
            OwnedFd::from(writer),
        ) {
            panic!("no selection: {error:?}\n{}", bench.log_tail());
        }
        bench.pump(Duration::from_millis(500));
        reader.set_nonblocking(true).unwrap();
        let mut text = String::new();
        let _ = reader.read_to_string(&mut text);
        text
    }

    /// Lot CR-01: Control Room runs on Wayland; the text of its search field goes to the
    /// clipboard (Ctrl+A, Ctrl+C), and another application's text comes into it (Ctrl+V).
    #[test]
    fn the_text_clipboard_goes_both_ways() {
        let mut bench = Bench::start();
        let window = bench.window("Control Room").unwrap();
        let inside = (
            f64::from(window.loc.x + window.size.w / 2),
            f64::from(window.loc.y + window.size.h / 2),
        );
        bench.click(inside);
        bench.ctrl(KEY_F);
        for key in [KEY_S, KEY_O, KEY_N] {
            bench.key(key);
        }
        bench.select_all();
        bench.ctrl(KEY_C);
        assert_eq!(
            read_selection(&mut bench, "text/plain;charset=utf-8"),
            "son"
        );
        // Another application sets the clipboard; Control Room takes it into its field.
        let (_surface, device, manager) = bench.open_other();
        let qh = bench.queue.handle();
        let other = bench.other_window().unwrap();
        bench.click((
            f64::from(other.loc.x + other.size.w / 2),
            f64::from(other.loc.y + other.size.h / 2),
        ));
        bench.wait("the other window's keyboard", |b| b.other.keyed.is_some());
        let source = manager.create_data_source(&qh, Dragged(String::from("clavier")));
        for mime in ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"] {
            source.offer(mime.into());
        }
        device.set_selection(Some(&source), bench.other.keyed.unwrap());
        bench.pump(Duration::from_millis(300));
        bench.click(inside);
        bench.ctrl(KEY_F);
        bench.select_all();
        bench.ctrl(KEY_V);
        bench.select_all();
        bench.ctrl(KEY_C);
        assert_eq!(
            read_selection(&mut bench, "text/plain;charset=utf-8"),
            "clavier"
        );
        assert!(bench.alive(), "Control Room stopped:\n{}", bench.log_tail());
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

    /// Lot E-17: the text selected in Control Room's search field is the primary selection;
    /// another application's selection comes into the field under the middle button.
    #[test]
    fn the_primary_selection_goes_both_ways() {
        let mut bench = Bench::start();
        let window = bench.window("Control Room").unwrap();
        // The search field, at the top of the sidebar.
        let field = (
            f64::from(window.loc.x)
                + f64::from(sherlock_ui::control_room::SIDEBAR_PADDING.1)
                + 100.0,
            f64::from(window.loc.y)
                + f64::from(
                    sherlock_ui::metrics::TITLE_BAR_HEIGHT
                        + sherlock_ui::metrics::BORDER_WIDTH
                        + sherlock_ui::control_room::SIDEBAR_PADDING.0
                        + sherlock_ui::metrics::FIELD_HEIGHT / 2.0,
                ),
        );
        bench.click(field);
        for key in [KEY_S, KEY_O, KEY_N] {
            bench.key(key);
        }
        bench.select_all();
        assert_eq!(read_primary(&mut bench), "son");
        // Another application selects a word.
        let (_surface, _device, _manager) = bench.open_other();
        let qh = bench.queue.handle();
        let (id, version) = bench
            .other
            .globals
            .iter()
            .find(|g| g.1 == "zwp_primary_selection_device_manager_v1")
            .map(|g| (g.0, g.2))
            .expect("the compositor's primary selection");
        let registry = bench.conn.display().get_registry(&qh, ());
        let manager: PrimaryManager = registry.bind(id, version.min(1), &qh, ());
        let (id, version) = bench
            .other
            .globals
            .iter()
            .find(|g| g.1 == "wl_seat")
            .map(|g| (g.0, g.2))
            .unwrap();
        let seat: WlSeat = registry.bind(id, version.min(5), &qh, ());
        let device = manager.get_device(&seat, &qh, ());
        let other = bench.other_window().unwrap();
        bench.click((
            f64::from(other.loc.x + other.size.w / 2),
            f64::from(other.loc.y + other.size.h / 2),
        ));
        bench.wait("the other window's keyboard", |b| b.other.keyed.is_some());
        let source = manager.create_source(&qh, Dragged(String::from("clavier")));
        for mime in ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"] {
            source.offer(mime.into());
        }
        device.set_selection(Some(&source), bench.other.keyed.unwrap());
        bench.pump(Duration::from_millis(300));
        assert_eq!(read_primary(&mut bench), "clavier");
        // Back in Control Room: the field emptied, the middle button pastes the other's word.
        bench.click(field);
        bench.select_all();
        bench.key(KEY_BACKSPACE);
        bench.middle(field);
        bench.select_all();
        bench.ctrl(KEY_C);
        assert_eq!(
            read_selection(&mut bench, "text/plain;charset=utf-8"),
            "clavier"
        );
        assert!(bench.alive(), "Control Room stopped:\n{}", bench.log_tail());
    }
}
