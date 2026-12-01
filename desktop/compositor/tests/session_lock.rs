//! The session lock (lot D-25a, ADR 0023), without a screen: a test lock client takes the lock
//! through `ext-session-lock-v1`, beside an ordinary client that shows a window. The frames are
//! read as the list of items each screen would draw; the input goes through the entry points of
//! the backends. A frame shown is reported by hand (`lock_frame_shown`), as the backends do at
//! the vertical blank.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use std::{
        cell::RefCell,
        ffi::OsString,
        fs::{File, OpenOptions},
        os::{fd::AsFd, unix::net::UnixStream},
        rc::Rc,
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };

    use std::io::Write as _;

    use compositor::{
        State,
        damage::{Key, Part},
        lock::Programs,
        power::{Phase, Then},
        render::Item,
    };
    use smithay::{
        backend::input::{ButtonState, KeyState},
        input::keyboard::Keycode,
        reexports::{calloop::EventLoop, wayland_server::Resource as _},
    };
    use wayland_client::{
        Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
        protocol::{
            wl_buffer::WlBuffer,
            wl_callback::{self, WlCallback},
            wl_compositor::WlCompositor,
            wl_keyboard::{self, WlKeyboard},
            wl_output::WlOutput,
            wl_pointer::{self, WlPointer},
            wl_registry,
            wl_seat::WlSeat,
            wl_shm::{Format, WlShm},
            wl_shm_pool::WlShmPool,
            wl_surface::WlSurface,
        },
    };
    use wayland_protocols::ext::session_lock::v1::client::{
        ext_session_lock_manager_v1::ExtSessionLockManagerV1,
        ext_session_lock_surface_v1::{self, ExtSessionLockSurfaceV1},
        ext_session_lock_v1::{self, ExtSessionLockV1},
    };
    use wayland_protocols::wp::idle_inhibit::zv1::client::{
        zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1,
        zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
    };
    use wayland_protocols::xdg::shell::client::{
        xdg_surface::{self, XdgSurface},
        xdg_toplevel::XdgToplevel,
        xdg_wm_base::{self, XdgWmBase},
    };
    use wayland_protocols_wlr::layer_shell::v1::client::{
        zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
        zwlr_layer_surface_v1::{self, Anchor, ZwlrLayerSurfaceV1},
    };

    // xkb codes: the evdev codes of linux/input-event-codes.h, plus 8.
    const KEY_SUPER: u32 = 125 + 8;
    const KEY_L: u32 = 38 + 8;
    const KEY_A: u32 = 16 + 8;
    const KEY_LEFTSHIFT: u32 = 42 + 8;
    const KEY_SPACE: u32 = 57 + 8;
    const KEY_TAB: u32 = 15 + 8;
    const KEY_ENTER: u32 = 28 + 8;
    const KEY_ESC: u32 = 1 + 8;
    const KEY_LEFTCTRL: u32 = 29 + 8;
    const KEY_LEFTALT: u32 = 56 + 8;
    const KEY_BACKSPACE: u32 = 14 + 8;
    const BTN_LEFT: u32 = 0x110;

    /// What a client has received.
    #[derive(Default)]
    struct Seen {
        globals: Vec<(u32, String, u32)>,
        keys: Vec<u32>,
        presses: usize,
        window_configured: bool,
        layer_configured: bool,
        lock_size: Option<(u32, u32)>,
        /// Every configure of the lock surfaces.
        lock_sizes: Vec<(u32, u32)>,
        locked: bool,
        finished: bool,
        /// Frame callbacks done.
        frames: usize,
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for Seen {
        fn event(
            seen: &mut Self,
            _: &wl_registry::WlRegistry,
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
                seen.globals.push((name, interface, version));
            }
        }
    }

    impl Dispatch<WlKeyboard, ()> for Seen {
        fn event(
            seen: &mut Self,
            _: &WlKeyboard,
            event: wl_keyboard::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_keyboard::Event::Key { key, .. } = event {
                seen.keys.push(key);
            }
        }
    }

    impl Dispatch<WlPointer, ()> for Seen {
        fn event(
            seen: &mut Self,
            _: &WlPointer,
            event: wl_pointer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_pointer::Event::Button { .. } = event {
                seen.presses += 1;
            }
        }
    }

    impl Dispatch<XdgWmBase, ()> for Seen {
        fn event(
            _: &mut Self,
            wm_base: &XdgWmBase,
            event: xdg_wm_base::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let xdg_wm_base::Event::Ping { serial } = event {
                wm_base.pong(serial);
            }
        }
    }

    impl Dispatch<XdgSurface, ()> for Seen {
        fn event(
            seen: &mut Self,
            surface: &XdgSurface,
            event: xdg_surface::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let xdg_surface::Event::Configure { serial } = event {
                surface.ack_configure(serial);
                seen.window_configured = true;
            }
        }
    }

    impl Dispatch<ZwlrLayerSurfaceV1, ()> for Seen {
        fn event(
            seen: &mut Self,
            surface: &ZwlrLayerSurfaceV1,
            event: zwlr_layer_surface_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let zwlr_layer_surface_v1::Event::Configure { serial, .. } = event {
                surface.ack_configure(serial);
                seen.layer_configured = true;
            }
        }
    }

    impl Dispatch<ExtSessionLockV1, ()> for Seen {
        fn event(
            seen: &mut Self,
            _: &ExtSessionLockV1,
            event: ext_session_lock_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                ext_session_lock_v1::Event::Locked => seen.locked = true,
                ext_session_lock_v1::Event::Finished => seen.finished = true,
                _ => {}
            }
        }
    }

    impl Dispatch<ExtSessionLockSurfaceV1, ()> for Seen {
        fn event(
            seen: &mut Self,
            surface: &ExtSessionLockSurfaceV1,
            event: ext_session_lock_surface_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let ext_session_lock_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } = event
            {
                surface.ack_configure(serial);
                seen.lock_size = Some((width, height));
                seen.lock_sizes.push((width, height));
            }
        }
    }

    impl Dispatch<WlCallback, ()> for Seen {
        fn event(
            seen: &mut Self,
            _: &WlCallback,
            event: wl_callback::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_callback::Event::Done { .. } = event {
                seen.frames += 1;
            }
        }
    }

    delegate_noop!(Seen: WlCompositor);
    delegate_noop!(Seen: ignore WlSurface);
    delegate_noop!(Seen: ignore WlSeat);
    delegate_noop!(Seen: ignore WlShm);
    delegate_noop!(Seen: WlShmPool);
    delegate_noop!(Seen: ignore WlBuffer);
    delegate_noop!(Seen: ignore WlOutput);
    delegate_noop!(Seen: ignore XdgToplevel);
    delegate_noop!(Seen: ZwlrLayerShellV1);
    delegate_noop!(Seen: ExtSessionLockManagerV1);
    delegate_noop!(Seen: ZwpIdleInhibitManagerV1);
    delegate_noop!(Seen: ZwpIdleInhibitorV1);

    /// How a client reaches the compositor.
    enum Socket {
        Ordinary,
        Shell,
        LockProgram,
    }

    /// A client connected to the compositor.
    struct Peer {
        conn: Connection,
        queue: EventQueue<Seen>,
        seen: Seen,
        registry: wl_registry::WlRegistry,
        /// Keeps the buffers' memory alive.
        files: Vec<File>,
        /// Hung: reads and answers nothing any more.
        frozen: bool,
    }

    impl Peer {
        fn qh(&self) -> QueueHandle<Seen> {
            self.queue.handle()
        }

        fn bind<I: Proxy + 'static>(&self) -> I
        where
            Seen: Dispatch<I, ()>,
        {
            let name = I::interface().name;
            let (id, _, version) = self.seen.globals.iter().find(|g| g.1 == name).unwrap();
            self.registry
                .bind(*id, (*version).min(I::interface().version), &self.qh(), ())
        }

        /// The connection ended with a protocol error.
        fn dead(&self) -> bool {
            self.conn.protocol_error().is_some()
        }

        /// A buffer of `w` × `h`, attached and committed.
        fn show(&mut self, surface: &WlSurface, w: i32, h: i32) {
            let shm: WlShm = self.bind();
            let file = shm_file((w * h * 4) as u64);
            let pool = shm.create_pool(file.as_fd(), w * h * 4, &self.qh(), ());
            let buffer = pool.create_buffer(0, w, h, w * 4, Format::Argb8888, &self.qh(), ());
            surface.attach(Some(&buffer), 0, 0);
            surface.commit();
            self.files.push(file);
        }
    }

    fn shm_file(size: u64) -> File {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("session-lock-test-{}-{n}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let file = OpenOptions::new()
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

    /// A lock taken by a client, and its surface on the screen.
    struct Locking {
        lock: ExtSessionLockV1,
        surface: WlSurface,
    }

    struct Harness {
        event_loop: EventLoop<'static, State>,
        state: State,
        peers: Vec<Peer>,
    }

    impl Harness {
        /// One screen of 800 × 600; the lock programs are `client`, then `rescue`.
        fn start(client: &[&str], rescue: &[&str]) -> Self {
            let event_loop = EventLoop::try_new().unwrap();
            let mut state = State::new(&event_loop).unwrap();
            state.add_output((800, 600).into(), 1.0);
            let command = |args: &[&str]| args.iter().map(OsString::from).collect::<Vec<_>>();
            state.set_lock_programs(Programs {
                client: command(client),
                rescue: Some(command(rescue)),
                swaylock: None,
            });
            Self {
                event_loop,
                state,
                peers: Vec::new(),
            }
        }

        /// A new ordinary client, with the globals listed. Returns its index.
        fn connect(&mut self) -> usize {
            self.connect_as(Socket::Ordinary)
        }

        /// A new client of the shell socket, which offers layer-shell (lot D-46).
        fn connect_shell(&mut self) -> usize {
            self.connect_as(Socket::Shell)
        }

        /// A new client on a connection the compositor takes as the lock program's, as it does
        /// for the program it starts.
        fn connect_program(&mut self) -> usize {
            self.connect_as(Socket::LockProgram)
        }

        fn connect_as(&mut self, socket: Socket) -> usize {
            let (server_side, client_side) = UnixStream::pair().unwrap();
            match socket {
                Socket::LockProgram => self.state.insert_lock_program(server_side),
                Socket::Shell => self.state.insert_shell_client(server_side),
                Socket::Ordinary => self.state.insert_client(server_side),
            }
            let conn = Connection::from_socket(client_side).unwrap();
            let queue = conn.new_event_queue();
            let registry = conn.display().get_registry(&queue.handle(), ());
            self.peers.push(Peer {
                conn,
                queue,
                seen: Seen::default(),
                registry,
                files: Vec::new(),
                frozen: false,
            });
            let i = self.peers.len() - 1;
            self.run_until("the globals", |h| !h.peers[i].seen.globals.is_empty());
            i
        }

        /// Runs the compositor and the clients until `done` is true.
        fn run_until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
            for _ in 0..3000 {
                for peer in &mut self.peers {
                    let _ = peer.conn.flush();
                }
                self.event_loop
                    .dispatch(Some(Duration::from_millis(5)), &mut self.state)
                    .unwrap();
                self.state.refresh();
                for peer in self.peers.iter_mut().filter(|p| !p.frozen) {
                    if let Some(guard) = peer.queue.prepare_read() {
                        // Nothing to read is not an error, nor a connection that ended.
                        let _ = guard.read();
                    }
                    let _ = peer.queue.dispatch_pending(&mut peer.seen);
                }
                if done(self) {
                    return;
                }
            }
            panic!("timed out waiting for: {what}");
        }

        /// Client `i` shows a window of 100 × 80, listening to the keyboard and the pointer.
        fn show_window(&mut self, i: usize) -> WlSurface {
            let peer = &self.peers[i];
            let (qh, seat) = (peer.qh(), peer.bind::<WlSeat>());
            let _pointer = seat.get_pointer(&qh, ());
            let _keyboard = seat.get_keyboard(&qh, ());
            let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
            let wm_base: XdgWmBase = peer.bind();
            let toplevel = wm_base
                .get_xdg_surface(&surface, &qh, ())
                .get_toplevel(&qh, ());
            toplevel.set_title("window".into());
            surface.commit();
            self.run_until("the window's configure", |h| {
                h.peers[i].seen.window_configured
            });
            self.peers[i].show(&surface, 100, 80);
            self.run_until("the window shown", |h| h.window_items() == 1);
            surface
        }

        /// Client `i` asks for the lock and a surface on the screen, and shows it once
        /// configured. `None` if the compositor refused the lock.
        fn lock(&mut self, i: usize) -> Option<Locking> {
            let locking = self.take_lock(i)?;
            self.peers[i].show(&locking.surface, 800, 600);
            self.run_until("the lock surface shown", |h| h.lock_surface_drawn());
            Some(locking)
        }

        /// Client `i` asks for the lock and a surface on the screen, and waits for its
        /// configure without showing anything: a lock program still starting.
        fn take_lock(&mut self, i: usize) -> Option<Locking> {
            let peer = &self.peers[i];
            let (qh, seat) = (peer.qh(), peer.bind::<WlSeat>());
            let _keyboard = seat.get_keyboard(&qh, ());
            let _pointer = seat.get_pointer(&qh, ());
            let output: WlOutput = peer.bind();
            // What the compositor pings; the client answers from its loop (`Seen`).
            let _wm_base: XdgWmBase = peer.bind();
            let manager: ExtSessionLockManagerV1 = peer.bind();
            let lock = manager.lock(&qh, ());
            let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
            let _lock_surface = lock.get_lock_surface(&surface, &output, &qh, ());
            self.run_until("the lock surface configured, or the lock refused", |h| {
                let seen = &h.peers[i].seen;
                seen.lock_size.is_some() || seen.finished
            });
            if self.peers[i].seen.finished {
                return None;
            }
            assert_eq!(self.peers[i].seen.lock_size, Some((800, 600)));
            Some(Locking { lock, surface })
        }

        /// The screen shows a locked frame: the lock is confirmed.
        fn show_frame(&mut self) {
            let output = self.state.outputs()[0].clone();
            self.state.lock_frame_shown(&output);
        }

        /// Once the curtain is down, the screen shows a locked frame: only such a frame confirms
        /// the lock (lot D-24e).
        fn show_locked_frame(&mut self) {
            self.run_until("the curtain down", |h| {
                h.state.curtain_lowering(h.state.now()).is_none()
            });
            self.show_frame();
        }

        fn items(&self) -> Vec<Item> {
            let (output, view) = self.state.views().remove(0);
            compositor::render::items(&self.state, (&output, &view), None, false, self.state.now())
                .0
        }

        fn window_items(&self) -> usize {
            let items = self.items();
            items
                .iter()
                .filter(|i| matches!(i, Item::Window { .. }))
                .count()
        }

        /// Every client surface drawn, by the client that owns it.
        fn drawn_surfaces(&self) -> Vec<smithay::reexports::wayland_server::Client> {
            self.items()
                .iter()
                .filter_map(|item| match item {
                    Item::Surface { surface, .. } | Item::Window { surface, .. } => {
                        surface.client()
                    }
                    _ => None,
                })
                .collect()
        }

        fn lock_surface_drawn(&self) -> bool {
            self.items()
                .iter()
                .any(|i| matches!(i, Item::Surface { .. }))
        }

        fn key(&mut self, code: u32) {
            for state in [KeyState::Pressed, KeyState::Released] {
                self.state.keyboard_key(Keycode::new(code), state, 10);
            }
        }

        fn chord(&mut self, held: u32, code: u32) {
            self.state
                .keyboard_key(Keycode::new(held), KeyState::Pressed, 10);
            self.key(code);
            self.state
                .keyboard_key(Keycode::new(held), KeyState::Released, 11);
        }

        fn click(&mut self, x: f64, y: f64) {
            self.state.pointer_motion((x, y).into(), 20);
            self.state
                .pointer_button(BTN_LEFT, ButtonState::Pressed, 21);
            self.state
                .pointer_button(BTN_LEFT, ButtonState::Released, 22);
        }

        /// Runs the loop for a while, without waiting for anything.
        fn settle(&mut self) {
            let mut turns = 0;
            self.run_until("nothing", |_| {
                turns += 1;
                turns > 20
            });
        }
    }

    /// The evdev code a client receives for an xkb code.
    fn evdev(code: u32) -> u32 {
        code - 8
    }

    #[test]
    fn once_locked_only_the_lock_surface_is_drawn_and_gets_input() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        let locker = h.connect_program();
        let locking = h.lock(locker).unwrap();
        assert!(h.state.is_locked());
        // The lock is confirmed once the screen has shown a locked frame.
        assert!(!h.peers[locker].seen.locked);
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);

        // Only the lock surface is drawn, in front of the background.
        let drawn = h.drawn_surfaces();
        assert_eq!(drawn.len(), 1, "only the lock surface is drawn");
        assert_eq!(h.window_items(), 0);
        let items = h.items();
        assert!(
            matches!(items.last(), Some(Item::Shape { .. })),
            "background behind"
        );
        assert!(locking.surface.is_alive());

        // The keyboard and the pointer reach the lock surface, not the window under it.
        h.peers[app].seen.keys.clear();
        h.key(KEY_A);
        h.click(400.0, 300.0);
        h.run_until("the key and the click on the lock", |h| {
            let seen = &h.peers[locker].seen;
            seen.keys.contains(&evdev(KEY_A)) && seen.presses == 2
        });
        assert!(h.peers[app].seen.keys.is_empty());
        assert_eq!(h.peers[app].seen.presses, 0);

        // The shortcuts of the compositor do nothing: Mission Control, the launcher's key.
        h.chord(KEY_SUPER, KEY_TAB);
        assert!(!h.state.overview_open());
        assert!(h.state.is_locked());
    }

    #[test]
    fn no_client_can_show_anything_over_the_lock() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        // A client of the shell socket, the only one that may anchor surfaces (lot D-46): even
        // its overlay stays hidden.
        let app = h.connect_shell();
        let locker = h.connect_program();
        let _locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);

        // A new window and an overlay surface anchored to every edge, with the keyboard.
        h.show_window_while_locked(app);
        let peer = &h.peers[app];
        let qh = peer.qh();
        let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
        let shell: ZwlrLayerShellV1 = peer.bind();
        let layer = shell.get_layer_surface(&surface, None, Layer::Overlay, "over".into(), &qh, ());
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive);
        surface.commit();
        h.run_until("the overlay configured", |h| {
            h.peers[app].seen.layer_configured
        });
        h.peers[app].show(&surface, 800, 600);
        h.settle();

        assert_eq!(
            h.drawn_surfaces().len(),
            1,
            "only the lock surface is drawn"
        );
        h.peers[app].seen.keys.clear();
        h.key(KEY_A);
        h.click(400.0, 300.0);
        h.settle();
        assert!(h.peers[app].seen.keys.is_empty(), "no key for the overlay");
        assert_eq!(h.peers[app].seen.presses, 0);
        assert!(h.peers[locker].seen.keys.contains(&evdev(KEY_A)));
    }

    impl Harness {
        /// `show_window`, while locked: the window is placed, never drawn.
        fn show_window_while_locked(&mut self, i: usize) {
            let peer = &self.peers[i];
            let (qh, seat) = (peer.qh(), peer.bind::<WlSeat>());
            let _pointer = seat.get_pointer(&qh, ());
            let _keyboard = seat.get_keyboard(&qh, ());
            let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
            let wm_base: XdgWmBase = peer.bind();
            let _toplevel = wm_base
                .get_xdg_surface(&surface, &qh, ())
                .get_toplevel(&qh, ());
            surface.commit();
            self.run_until("the window's configure", |h| {
                h.peers[i].seen.window_configured
            });
            self.peers[i].show(&surface, 100, 80);
            self.run_until("the window placed", |h| {
                h.state.space.elements().count() == 1
            });
        }
    }

    #[test]
    fn only_the_lock_that_holds_the_session_unlocks_it() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        let window = h.show_window(app);
        let locker = h.connect_program();
        let locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);

        // Another client's lock is refused: `finished`. Its unlock is a protocol error, and the
        // session stays locked.
        let intruder = h.connect();
        assert!(h.lock(intruder).is_none());
        let manager: ExtSessionLockManagerV1 = h.peers[intruder].bind();
        let qh = h.peers[intruder].qh();
        manager.lock(&qh, ()).unlock_and_destroy();
        h.run_until("the intruder's error", |h| h.peers[intruder].dead());
        assert!(h.state.is_locked());
        assert_eq!(h.window_items(), 0);

        // The lock that holds it unlocks: the window is drawn and gets the keyboard back.
        locking.lock.unlock_and_destroy();
        h.run_until("unlocked", |h| !h.state.is_locked());
        assert_eq!(h.window_items(), 1);
        h.peers[app].seen.keys.clear();
        h.key(KEY_A);
        h.run_until("the key on the window", |h| {
            h.peers[app].seen.keys.contains(&evdev(KEY_A))
        });
        assert!(window.is_alive());
    }

    #[test]
    fn an_unlock_before_locked_is_refused() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let locker = h.connect_program();
        let locking = h.lock(locker).unwrap();
        // No frame shown yet: `locked` was not sent, the unlock is a protocol error.
        locking.lock.unlock_and_destroy();
        h.run_until("the error", |h| h.peers[locker].dead());
        assert!(h.state.is_locked());
        assert!(!h.lock_surface_drawn());
    }

    impl Harness {
        /// Items of the curtain drawn now (lot D-24e): without its pictures, the tests draw it
        /// plain.
        fn curtain_items(&self) -> usize {
            self.items()
                .iter()
                .filter(|item| {
                    matches!(item, Item::Shape { key, .. } if matches!(key.part, Part::Curtain(_)))
                })
                .count()
        }

        /// Client `i` asks for the lock and a surface on the screen, without drawing it yet.
        fn ask_lock(&mut self, i: usize) -> Locking {
            let peer = &self.peers[i];
            let (qh, seat) = (peer.qh(), peer.bind::<WlSeat>());
            let _keyboard = seat.get_keyboard(&qh, ());
            let output: WlOutput = peer.bind();
            let _wm_base: XdgWmBase = peer.bind();
            let manager: ExtSessionLockManagerV1 = peer.bind();
            let lock = manager.lock(&qh, ());
            let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
            let _lock_surface = lock.get_lock_surface(&surface, &output, &qh, ());
            self.run_until("the lock surface configured", |h| {
                h.peers[i].seen.lock_size.is_some()
            });
            Locking { lock, surface }
        }
    }

    /// The lock of lot D-24e (ADR 0023 amended): the last frame of the desktop is frozen while
    /// the desktop is still drawn, then the curtain comes down over it, and nothing alive of
    /// the desktop is drawn; the lock surface shows once the curtain is down, and `locked` is
    /// sent only after a frame with it down.
    #[test]
    fn the_curtain_comes_down_over_the_frozen_desktop_then_the_lock_shows() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        // A freezer that remembers what it was asked to draw: the desktop, not locked yet.
        let frozen = Rc::new(RefCell::new(Vec::new()));
        let seen = frozen.clone();
        h.state.set_freezer(Box::new(move |state, output| {
            let (_, view) = state.views().remove(0);
            let items = compositor::render::items(state, (output, &view), None, false, state.now());
            let windows = items
                .0
                .iter()
                .filter(|i| matches!(i, Item::Window { .. }))
                .count();
            seen.borrow_mut().push((state.is_locked(), windows));
            None
        }));
        let locker = h.connect_program();
        let locking = h.ask_lock(locker);
        assert!(h.state.is_locked());
        assert_eq!(
            *frozen.borrow(),
            [(false, 1)],
            "the desktop, frozen before the lock"
        );
        h.peers[locker].show(&locking.surface, 800, 600);
        h.settle();
        let lowering = h.state.curtain_lowering(h.state.now());
        assert!(lowering.is_some(), "the curtain still comes down");
        // Coming down: the curtain only, over the frozen frame; no window, no lock surface.
        assert_eq!(h.window_items(), 0);
        assert!(h.drawn_surfaces().is_empty());
        assert!(h.curtain_items() > 0);
        // A frame shown now does not confirm the lock.
        h.show_frame();
        h.settle();
        assert!(!h.peers[locker].seen.locked);
        // Down: the lock surface in front of the curtain, and the frozen frame gone.
        h.run_until("the lock surface shown", |h| h.lock_surface_drawn());
        assert!(h.state.curtain_lowering(h.state.now()).is_none());
        assert_eq!(h.state.frozen_frames(), 0);
        assert!(h.curtain_items() > 0);
        assert_eq!(h.window_items(), 0);
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
    }

    /// A lock program slow to draw: the curtain stays down, alone, and nothing of the desktop
    /// shows meanwhile.
    #[test]
    fn a_slow_lock_program_leaves_the_curtain_down() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        let locker = h.connect_program();
        let _locking = h.ask_lock(locker);
        let end = std::time::Instant::now() + sherlock_ui::lock::CURTAIN * 3;
        while std::time::Instant::now() < end {
            h.settle();
            assert_eq!(h.window_items(), 0);
            assert!(h.drawn_surfaces().is_empty());
            assert!(h.curtain_items() > 0);
        }
        assert!(h.state.curtain_lowering(h.state.now()).is_none());
    }

    /// Unlocked, the curtain goes up off the live desktop, which is drawn only once the unlock
    /// was accepted.
    #[test]
    fn once_unlocked_the_curtain_goes_up_off_the_live_desktop() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        let locker = h.connect_program();
        let locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        assert_eq!(h.window_items(), 0);
        locking.lock.unlock_and_destroy();
        h.run_until("unlocked", |h| !h.state.is_locked());
        // Going up: the curtain in front of the desktop, drawn again.
        assert_eq!(h.window_items(), 1);
        let items = h.items();
        let first = items.iter().position(
            |i| matches!(i, Item::Shape { key, .. } if matches!(key.part, Part::Curtain(_))),
        );
        let window = items.iter().position(|i| matches!(i, Item::Window { .. }));
        assert!(
            first.unwrap() < window.unwrap(),
            "the curtain in front of the window"
        );
        // The desktop revealed (D-24g): the window reappears, the wallpaper zooms back.
        let now = h.state.now();
        let shown = h.state.space.elements().next().unwrap().clone();
        let visual = h.state.window_visual(&shown, now).unwrap();
        assert!(visual.opacity < 1.0, "{}", visual.opacity);
        assert!(h.state.wallpaper_zoom(now).is_some_and(|z| z > 1.0));
        h.run_until("the curtain up", |h| h.curtain_items() == 0);
        assert_eq!(h.window_items(), 1);
        let later = h.state.now() + std::time::Duration::from_millis(800);
        assert_eq!(h.state.window_visual(&shown, later).unwrap().opacity, 1.0);
        assert_eq!(h.state.wallpaper_zoom(later), None);
    }

    #[test]
    fn a_killed_lock_client_leaves_the_session_locked_then_the_rescue_shows() {
        // The lock program never locks: three failures, then the rescue program, which is not
        // there either, then the rescue screen of the compositor.
        let mut h = Harness::start(&["true"], &["/nonexistent/swaylock"]);
        let app = h.connect();
        h.show_window(app);
        let locker = h.connect_program();
        let _locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);

        // The lock client is killed: its connection ends without an unlock.
        let killed = h.peers.remove(locker);
        drop(killed);
        h.run_until("the lock surface gone", |h| !h.lock_surface_drawn());
        assert!(h.state.is_locked());
        assert_eq!(h.drawn_surfaces().len(), 0, "the plain background only");
        assert_eq!(h.window_items(), 0);

        h.run_until("the rescue screen", |h| h.state.lock_rescue_shown());
        assert!(h.state.is_locked());
        let labels = h
            .items()
            .iter()
            .filter(|i| matches!(i, Item::Label { .. }))
            .count();
        assert_eq!(labels, 2, "« Verrouillé » and the hint");
        h.peers[app].seen.keys.clear();
        h.key(KEY_A);
        h.click(400.0, 300.0);
        h.settle();
        assert!(h.peers[app].seen.keys.is_empty());
        assert_eq!(h.peers[app].seen.presses, 0);

        // Enter tries the lock programs again.
        h.key(KEY_ENTER);
        assert!(!h.state.lock_rescue_shown());
        assert!(h.state.is_locked());
    }

    #[test]
    fn once_the_lock_program_is_dead_another_client_can_neither_lock_nor_unlock() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let locker = h.connect_program();
        let _locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        let killed = h.peers.remove(locker);
        drop(killed);
        h.run_until("the lock surface gone", |h| !h.lock_surface_drawn());

        // A client that connects after its death is refused, and its unlock is an error.
        let other = h.connect();
        assert!(h.lock(other).is_none());
        let manager: ExtSessionLockManagerV1 = h.peers[other].bind();
        let qh = h.peers[other].qh();
        manager.lock(&qh, ()).unlock_and_destroy();
        h.run_until("the error", |h| h.peers[other].dead());
        assert!(h.state.is_locked());
        assert!(!h.lock_surface_drawn());

        // The next lock program is accepted, and confirmed at once: the screen already shows
        // the lock.
        let program = h.connect_program();
        let _locking = h.lock(program).unwrap();
        h.run_until("locked", |h| h.peers[program].seen.locked);
    }

    #[test]
    fn an_ordinary_client_cannot_lock_the_session() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        let other = h.connect();
        assert!(h.lock(other).is_none(), "refused: finished");
        assert!(!h.state.is_locked());
        assert_eq!(h.window_items(), 1);
    }

    #[test]
    fn the_surfaces_of_a_lock_given_up_before_locked_go_with_it() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let locker = h.connect_program();
        let locking = h.lock(locker).unwrap();
        assert!(h.lock_surface_drawn());
        // Destroying a lock before `locked` is allowed: the client stays connected.
        locking.lock.destroy();
        h.run_until("the surface no longer drawn", |h| !h.lock_surface_drawn());
        assert!(h.state.is_locked());
        h.peers[locker].seen.keys.clear();
        h.key(KEY_A);
        h.settle();
        assert!(
            h.peers[locker].seen.keys.is_empty(),
            "no key for an orphan surface"
        );
    }

    /// The console left for another session (ADR 0056, lot D-24p), or a text console: the
    /// session locks at once, its curtain already down (nothing frozen, nothing can be drawn
    /// while away), so that coming back shows the lock only. The login screen locks nothing.
    #[test]
    fn leaving_the_console_locks_with_the_curtain_already_down() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        let frozen = Rc::new(RefCell::new(0));
        let seen = frozen.clone();
        h.state.set_freezer(Box::new(move |_, _| {
            *seen.borrow_mut() += 1;
            None
        }));
        h.state.console_left();
        assert!(h.state.is_locked());
        assert_eq!(*frozen.borrow(), 0, "nothing frozen while away");
        assert!(
            h.state.curtain_lowering(h.state.now()).is_none(),
            "down at once"
        );
        assert_eq!(h.window_items(), 0);
        assert!(h.curtain_items() > 0);
        // Back, then left again: still locked.
        h.state.set_lock_console_away(false);
        h.state.console_left();
        assert!(h.state.is_locked());

        let mut greeter = Harness::start(&["sleep", "5"], &["false"]);
        greeter.state.enter_greeter_mode();
        greeter.state.console_left();
        assert!(
            !greeter.state.is_locked(),
            "the login screen has nothing to lock"
        );
    }

    #[test]
    fn super_l_locks_at_once() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        h.chord(KEY_SUPER, KEY_L);
        assert!(h.state.is_locked());
        assert_eq!(h.drawn_surfaces().len(), 0, "the plain background only");
        assert_eq!(h.window_items(), 0);
        // What the window received before the lock: Super pressed.
        h.settle();
        h.peers[app].seen.keys.clear();
        h.key(KEY_A);
        h.settle();
        assert!(h.peers[app].seen.keys.is_empty());
    }

    /// The reference screens: a small laptop, the author's screen, a 2560 × 1600 at 1.5 and a
    /// 4K at 2. Each gets a lock surface of its logical size, drawn on it alone.
    const SCREENS: [((i32, i32), f64); 4] = [
        ((1366, 768), 1.0),
        ((1920, 1080), 1.0),
        ((2560, 1600), 1.5),
        ((3840, 2160), 2.0),
    ];

    /// A harness whose screens are `SCREENS`, side by side.
    fn start_on_every_screen(client: &[&str], rescue: &[&str]) -> Harness {
        let mut h = Harness::start(client, rescue);
        let first = h.state.outputs()[0].clone();
        h.state.remove_screen(&first);
        for (size, scale) in SCREENS {
            h.state.add_output(size.into(), scale);
        }
        h
    }

    /// The id of the surface that has the keyboard, as its client knows it.
    fn keyboard_on(h: &Harness) -> Option<u32> {
        h.state.keyboard_focus().map(|s| s.id().protocol_id())
    }

    /// Lot Q-61: the lock shows its form on the screen of the pointer; the keys go to that
    /// screen's lock surface, from the moment the pointer gets there.
    #[test]
    fn locked_on_two_screens_the_keyboard_follows_the_pointer() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        h.state.add_output((1920, 1080).into(), 1.0);
        let locker = h.connect_program();
        let peer = &h.peers[locker];
        let qh = peer.qh();
        let seat: WlSeat = peer.bind();
        let _keyboard = seat.get_keyboard(&qh, ());
        let _pointer = seat.get_pointer(&qh, ());
        let _wm_base: XdgWmBase = peer.bind();
        let manager: ExtSessionLockManagerV1 = peer.bind();
        let lock = manager.lock(&qh, ());
        let outputs: Vec<(u32, u32)> = peer
            .seen
            .globals
            .iter()
            .filter(|g| g.1 == "wl_output")
            .map(|g| (g.0, g.2))
            .collect();
        let mut surfaces = Vec::new();
        for (name, version) in outputs {
            let output: WlOutput = peer.registry.bind(name, version.min(4), &qh, ());
            let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
            let _lock_surface = lock.get_lock_surface(&surface, &output, &qh, ());
            surfaces.push(surface);
        }
        h.run_until("a configure per screen", |h| {
            h.peers[locker].seen.lock_sizes.len() == 2
        });
        for (surface, (w, h_)) in surfaces.iter().zip(h.peers[locker].seen.lock_sizes.clone()) {
            h.peers[locker].show(surface, w as i32, h_ as i32);
        }
        h.show_locked_frame();
        h.settle();
        let ids: Vec<u32> = surfaces.iter().map(|s| s.id().protocol_id()).collect();
        h.state.pointer_motion((400.0, 300.0).into(), 1);
        h.key(KEY_A);
        h.settle();
        assert_eq!(keyboard_on(&h), Some(ids[0]), "the first screen's");
        // The pointer on the second screen: the keyboard goes there at once.
        h.state.pointer_motion((800.0 + 960.0, 540.0).into(), 2);
        assert_eq!(keyboard_on(&h), Some(ids[1]), "the second screen's");
        h.peers[locker].seen.keys.clear();
        h.key(KEY_A);
        h.settle();
        assert!(h.peers[locker].seen.keys.contains(&evdev(KEY_A)));
        assert_eq!(keyboard_on(&h), Some(ids[1]));
        // And back.
        h.state.pointer_motion((10.0, 10.0).into(), 3);
        assert_eq!(keyboard_on(&h), Some(ids[0]));
    }

    /// Lot Q-61: the login screen covers every screen with an overlay that takes the keyboard,
    /// and shows its form on the pointer's; the keys go to the surface of that screen.
    #[test]
    fn the_exclusive_overlay_of_the_pointers_screen_has_the_keyboard() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        h.state.add_output((1920, 1080).into(), 1.0);
        let greeter = h.connect_shell();
        let peer = &h.peers[greeter];
        let qh = peer.qh();
        let seat: WlSeat = peer.bind();
        let _keyboard = seat.get_keyboard(&qh, ());
        let _pointer = seat.get_pointer(&qh, ());
        let shell: ZwlrLayerShellV1 = peer.bind();
        let outputs: Vec<(u32, u32)> = peer
            .seen
            .globals
            .iter()
            .filter(|g| g.1 == "wl_output")
            .map(|g| (g.0, g.2))
            .collect();
        let mut surfaces = Vec::new();
        let mut layers = Vec::new();
        for (name, version) in outputs {
            let output: WlOutput = peer.registry.bind(name, version.min(4), &qh, ());
            let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
            let layer = shell.get_layer_surface(
                &surface,
                Some(&output),
                Layer::Overlay,
                "greeter".into(),
                &qh,
                (),
            );
            layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
            layer.set_keyboard_interactivity(
                zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive,
            );
            surface.commit();
            surfaces.push(surface);
            layers.push(layer);
        }
        h.run_until("the overlays configured", |h| {
            h.peers[greeter].seen.layer_configured
        });
        h.settle();
        h.peers[greeter].show(&surfaces[0], 800, 600);
        h.peers[greeter].show(&surfaces[1], 1920, 1080);
        h.settle();
        let ids: Vec<u32> = surfaces.iter().map(|s| s.id().protocol_id()).collect();
        h.state.pointer_motion((800.0 + 960.0, 540.0).into(), 1);
        h.state.pointer_motion((400.0, 300.0).into(), 1);
        assert_eq!(keyboard_on(&h), Some(ids[0]));
        h.state.pointer_motion((800.0 + 960.0, 540.0).into(), 2);
        assert_eq!(keyboard_on(&h), Some(ids[1]), "the form's screen");
        h.peers[greeter].seen.keys.clear();
        h.key(KEY_A);
        h.settle();
        assert!(h.peers[greeter].seen.keys.contains(&evdev(KEY_A)));
        assert_eq!(keyboard_on(&h), Some(ids[1]));
    }

    /// Lot Q-68: duplicated (Super + P), two screens of different sizes over the same place:
    /// the anchored surface of each screen, as the dock's, still gets its frame callbacks.
    #[test]
    fn duplicated_the_anchored_surface_of_each_screen_gets_its_frames() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        h.state.add_output((1920, 1080).into(), 1.0);
        let dock = h.connect_shell();
        let peer = &h.peers[dock];
        let qh = peer.qh();
        let shell: ZwlrLayerShellV1 = peer.bind();
        let outputs: Vec<(u32, u32)> = peer
            .seen
            .globals
            .iter()
            .filter(|g| g.1 == "wl_output")
            .map(|g| (g.0, g.2))
            .collect();
        let mut surfaces = Vec::new();
        let mut layers = Vec::new();
        for (name, version) in outputs {
            let output: WlOutput = peer.registry.bind(name, version.min(4), &qh, ());
            let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
            let layer = shell.get_layer_surface(
                &surface,
                Some(&output),
                Layer::Top,
                "dock".into(),
                &qh,
                (),
            );
            layer.set_anchor(Anchor::Bottom);
            layer.set_size(400, 60);
            surface.commit();
            surfaces.push(surface);
            layers.push(layer);
        }
        h.run_until("the docks configured", |h| {
            h.peers[dock].seen.layer_configured
        });
        h.settle();
        for surface in &surfaces {
            h.peers[dock].show(surface, 400, 60);
        }
        h.settle();
        h.state
            .project(desktop_config::displays::Projection::Duplicate, false);
        h.settle();
        let outputs = h.state.outputs();
        assert_eq!(outputs.len(), 2);
        for (surface, output) in surfaces.iter().zip(&outputs) {
            let before = h.peers[dock].seen.frames;
            let _callback = surface.frame(&h.peers[dock].qh(), ());
            surface.commit();
            h.settle();
            h.state.send_frames(output);
            h.run_until("the frame callback of this screen's dock", |h| {
                h.peers[dock].seen.frames > before
            });
        }
    }

    /// Lot Q-82: duplicated, the second screen mirrors the laptop's: it draws its scene, its
    /// bar included (the bar is anchored to the laptop's screen only, as the shell does); the
    /// pointer over the bar reaches the bar, not the mirror's empty layers; the bar gets its
    /// frame callbacks.
    #[test]
    fn duplicated_the_second_screen_mirrors_the_first_and_the_bar_keeps_its_input() {
        use compositor::render::Item;
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        h.state.add_output((1920, 1080).into(), 1.0);
        let bar = h.connect_shell();
        let peer = &h.peers[bar];
        let qh = peer.qh();
        let shell: ZwlrLayerShellV1 = peer.bind();
        let seat: WlSeat = peer.bind();
        let _pointer = seat.get_pointer(&qh, ());
        let (name, version) = peer
            .seen
            .globals
            .iter()
            .find(|g| g.1 == "wl_output")
            .map(|g| (g.0, g.2))
            .unwrap();
        let output: WlOutput = peer.registry.bind(name, version.min(4), &qh, ());
        let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
        let layer =
            shell.get_layer_surface(&surface, Some(&output), Layer::Top, "bar".into(), &qh, ());
        layer.set_anchor(Anchor::Top | Anchor::Left | Anchor::Right);
        layer.set_size(0, 36);
        surface.commit();
        h.run_until("the bar configured", |h| h.peers[bar].seen.layer_configured);
        h.settle();
        h.peers[bar].show(&surface, 800, 36);
        h.settle();
        h.state
            .project(desktop_config::displays::Projection::Duplicate, false);
        h.settle();
        let outputs = h.state.outputs();
        let (laptop, second) = (outputs[0].clone(), outputs[1].clone());
        assert_eq!(h.state.mirror_of(&second), Some(laptop.clone()));
        assert_eq!(h.state.mirror_of(&laptop), None);
        // The mirror draws the laptop's scene, the bar included, fitted to its 1920 × 1080.
        let views = h.state.views();
        let view = views.iter().find(|(o, _)| *o == second).unwrap().1;
        let (shown, mirror) = h.state.shown_as(&second, view);
        assert_eq!(shown, laptop);
        assert_eq!(mirror.area.size, (800, 600).into());
        let (items, _) =
            compositor::render::items(&h.state, (&shown, &mirror), None, false, h.state.now());
        let server = smithay::desktop::layer_map_for_output(&laptop)
            .layers()
            .next()
            .unwrap()
            .wl_surface()
            .clone();
        assert!(
            items
                .iter()
                .any(|i| matches!(i, Item::Surface { surface, .. } if *surface == server)),
            "the mirror draws the bar"
        );
        // A click on the bar reaches it: the mirror, over the same place, takes no input.
        let presses = h.peers[bar].seen.presses;
        h.click(400.0, 18.0);
        h.run_until("the click on the bar", |h| {
            h.peers[bar].seen.presses > presses
        });
        // Its frame callbacks come with the laptop's frames.
        let before = h.peers[bar].seen.frames;
        let _callback = surface.frame(&h.peers[bar].qh(), ());
        surface.commit();
        h.settle();
        h.state.send_frames(&laptop);
        h.run_until("the bar's frame callback", |h| {
            h.peers[bar].seen.frames > before
        });
    }

    #[test]
    fn every_screen_gets_a_lock_surface_of_its_own_size() {
        let mut h = start_on_every_screen(&["sleep", "5"], &["false"]);
        let locker = h.connect_program();
        let peer = &h.peers[locker];
        let qh = peer.qh();
        let manager: ExtSessionLockManagerV1 = peer.bind();
        let lock = manager.lock(&qh, ());
        let outputs: Vec<(u32, u32)> = peer
            .seen
            .globals
            .iter()
            .filter(|g| g.1 == "wl_output")
            .map(|g| (g.0, g.2))
            .collect();
        assert_eq!(outputs.len(), SCREENS.len());
        let mut surfaces = Vec::new();
        for (name, version) in outputs {
            let output: WlOutput = peer.registry.bind(name, version.min(4), &qh, ());
            let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
            let _lock_surface = lock.get_lock_surface(&surface, &output, &qh, ());
            surfaces.push(surface);
        }
        h.run_until("a configure per screen", |h| {
            h.peers[locker].seen.lock_sizes.len() == SCREENS.len()
        });
        // The logical size of each screen, in the order the screens were added.
        let mut expected: Vec<(u32, u32)> = h
            .state
            .views()
            .iter()
            .map(|(_, view)| (view.area.size.w as u32, view.area.size.h as u32))
            .collect();
        let mut sizes = h.peers[locker].seen.lock_sizes.clone();
        assert_eq!(
            expected,
            [(1366, 768), (1920, 1080), (1707, 1067), (1920, 1080)]
        );
        expected.sort();
        sizes.sort();
        assert_eq!(sizes, expected);
        for (surface, (w, h_)) in surfaces.iter().zip(h.peers[locker].seen.lock_sizes.clone()) {
            h.peers[locker].show(surface, w as i32, h_ as i32);
        }
        // Once the curtain is down (lot D-24e).
        h.run_until("the curtain down", |h| {
            h.state.curtain_lowering(h.state.now()).is_none()
        });
        h.settle();
        // Each screen draws one surface, its own, over the whole screen.
        for (output, view) in h.state.views() {
            let items =
                compositor::render::items(&h.state, (&output, &view), None, false, h.state.now()).0;
            let drawn: Vec<_> = items
                .iter()
                .filter_map(|i| match i {
                    Item::Surface { origin, scale, .. } => Some((*origin, *scale)),
                    _ => None,
                })
                .collect();
            assert_eq!(drawn, [(view.frame.loc, view.scale)], "{output:?}");
            let background = items
                .iter()
                .any(|i| matches!(i, Item::Shape { rect, .. } if *rect == view.frame));
            assert!(background, "the background covers the screen");
        }
    }

    #[test]
    fn the_rescue_screen_is_centered_on_every_screen() {
        let mut h = start_on_every_screen(&["true"], &["/nonexistent/swaylock"]);
        h.chord(KEY_SUPER, KEY_L);
        h.run_until("the rescue screen", |h| h.state.lock_rescue_shown());
        for (output, view) in h.state.views() {
            let items =
                compositor::render::items(&h.state, (&output, &view), None, false, h.state.now()).0;
            let labels: Vec<_> = items
                .iter()
                .filter_map(|i| match i {
                    Item::Label { rect, .. } => Some(*rect),
                    _ => None,
                })
                .collect();
            assert_eq!(labels.len(), 2, "{output:?}");
            let frame = view.frame;
            let center = frame.loc.x + frame.size.w / 2;
            for rect in &labels {
                assert!(
                    frame.contains_rect(*rect),
                    "{output:?}: {rect:?} out of {frame:?}"
                );
                let middle = rect.loc.x + rect.size.w / 2;
                assert!((middle - center).abs() <= 1, "{output:?}: not centered");
            }
            // Their height follows the scale of the screen.
            let height = labels[0].size.h as f64 / view.scale;
            assert!((height - 24.0).abs() <= 1.0, "{output:?}: {height}");
        }
    }

    #[test]
    fn the_session_locks_after_the_delay_without_input() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let handle = h.event_loop.handle();
        h.state.watch_idle(&handle, None).unwrap();
        // Never: a second and a half without input leaves it unlocked.
        h.state.set_idle_lock(None);
        let start = std::time::Instant::now();
        h.run_until("a while", |_| start.elapsed() > Duration::from_millis(1500));
        assert!(!h.state.is_locked());
        h.state.set_idle_lock(Some(Duration::from_millis(300)));
        h.run_until("the lock after the delay", |h| h.state.is_locked());
    }

    /// A private bus with a fake logind: its manager answers `GetSessionByPID` and `Inhibit`
    /// (one end of a pipe; the other is kept, to see when the compositor lets it go).
    struct FakeLogind {
        daemon: std::process::Child,
        address: String,
        connection: zbus::blocking::Connection,
        _dir: std::path::PathBuf,
    }

    impl Drop for FakeLogind {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
            let _ = std::fs::remove_dir_all(&self._dir);
        }
    }

    struct Manager(std::sync::Arc<std::sync::Mutex<Vec<std::io::PipeReader>>>);

    const SESSION: &str = "/org/freedesktop/login1/session/test";

    #[zbus::interface(name = "org.freedesktop.login1.Manager")]
    impl Manager {
        #[zbus(name = "GetSessionByPID")]
        fn get_session_by_pid(&self, _pid: u32) -> zbus::zvariant::OwnedObjectPath {
            SESSION.try_into().unwrap()
        }

        fn inhibit(
            &self,
            what: String,
            _who: String,
            _why: String,
            mode: String,
        ) -> zbus::zvariant::OwnedFd {
            assert_eq!((what.as_str(), mode.as_str()), ("sleep", "delay"));
            let (reader, writer) = std::io::pipe().unwrap();
            self.0.lock().unwrap().push(reader);
            std::os::fd::OwnedFd::from(writer).into()
        }
    }

    fn fake_logind(name: &str) -> FakeLogind {
        use std::io::BufRead as _;
        let dir = std::env::temp_dir().join(format!("lock-logind-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("bus.conf");
        std::fs::write(
            &config,
            format!(
                "<busconfig><type>system</type><listen>unix:dir={}</listen>\
                 <auth>EXTERNAL</auth><policy context=\"default\">\
                 <allow send_destination=\"*\" eavesdrop=\"true\"/><allow eavesdrop=\"true\"/>\
                 <allow own=\"*\"/></policy></busconfig>",
                dir.display()
            ),
        )
        .unwrap();
        let mut daemon = std::process::Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("dbus-daemon (package dbus-daemon) is needed by these tests");
        let mut address = String::new();
        std::io::BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let address = address.trim().to_owned();
        let connection = zbus::blocking::connection::Builder::address(address.as_str())
            .unwrap()
            .serve_at("/org/freedesktop/login1", Manager(Default::default()))
            .unwrap()
            .name("org.freedesktop.login1")
            .unwrap()
            .build()
            .unwrap();
        FakeLogind {
            daemon,
            address,
            connection,
            _dir: dir,
        }
    }

    impl FakeLogind {
        fn signal(&self, path: &str, interface: &str, name: &str, body: &impl serde_like::Body) {
            body.emit(&self.connection, path, interface, name);
        }
    }

    /// The bodies of the two signals: none, or a boolean.
    mod serde_like {
        pub trait Body {
            fn emit(&self, c: &zbus::blocking::Connection, path: &str, iface: &str, name: &str);
        }
        impl Body for () {
            fn emit(&self, c: &zbus::blocking::Connection, path: &str, iface: &str, name: &str) {
                c.emit_signal(None::<&str>, path, iface, name, &()).unwrap();
            }
        }
        impl Body for bool {
            fn emit(&self, c: &zbus::blocking::Connection, path: &str, iface: &str, name: &str) {
                c.emit_signal(None::<&str>, path, iface, name, &(*self,))
                    .unwrap();
            }
        }
    }

    #[test]
    fn logind_locks_the_session_of_this_process() {
        let logind = fake_logind("lock");
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let handle = h.event_loop.handle();
        h.state
            .watch_logind(&handle, Some(logind.address.clone()))
            .unwrap();
        h.run_until("the sleep inhibitor", |h| h.state.holds_sleep_inhibitor());
        // Another session's lock does nothing.
        let session = "org.freedesktop.login1.Session";
        logind.signal(
            "/org/freedesktop/login1/session/other",
            session,
            "Lock",
            &(),
        );
        h.settle();
        assert!(!h.state.is_locked());
        logind.signal(SESSION, session, "Lock", &());
        h.run_until("the lock of logind", |h| h.state.is_locked());
    }

    #[test]
    fn before_the_sleep_the_session_locks_then_lets_the_machine_sleep() {
        let logind = fake_logind("sleep");
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        let handle = h.event_loop.handle();
        h.state
            .watch_logind(&handle, Some(logind.address.clone()))
            .unwrap();
        h.run_until("the sleep inhibitor", |h| h.state.holds_sleep_inhibitor());
        let manager = "org.freedesktop.login1.Manager";
        logind.signal("/org/freedesktop/login1", manager, "PrepareForSleep", &true);
        h.run_until("locked before the sleep", |h| h.state.is_locked());
        assert_eq!(h.window_items(), 0);
        // The order: the lock, then the old television, then the inhibitor released (lot D-38).
        assert!(matches!(
            h.state.power_phase(),
            Phase::Leaving {
                then: Then::Sleep,
                ..
            }
        ));
        assert!(h.state.holds_sleep_inhibitor());
        h.show_locked_frame();
        h.run_until("the inhibitor released", |h| {
            !h.state.holds_sleep_inhibitor()
        });
        assert!(h.state.is_locked());
        assert!(h.state.screens_dark(), "released once the screens are dark");
        // At wake-up, a new one is taken; the session is still locked.
        logind.signal(
            "/org/freedesktop/login1",
            manager,
            "PrepareForSleep",
            &false,
        );
        h.run_until("a new inhibitor", |h| h.state.holds_sleep_inhibitor());
        assert!(h.state.is_locked());
        assert!(matches!(
            h.state.power_phase(),
            Phase::Coming { .. } | Phase::On
        ));
    }

    /// The lock program of `the_rescue_mode_takes_the_lock_and_comes_back_when_killed`: this
    /// test binary, started by the compositor of that test with the connection it opened
    /// (`WAYLAND_SOCKET`). It locks, writes its pid into the file `LOCK_CHILD` names once
    /// `locked` comes, then waits to be killed. Without `LOCK_CHILD`, it does nothing.
    #[test]
    #[ignore = "started by the compositor of another test, as its lock program"]
    fn lock_program_child() {
        let Some(mark) = std::env::var_os("LOCK_CHILD") else {
            return;
        };
        let conn = Connection::connect_to_env().unwrap();
        let mut queue = conn.new_event_queue();
        let registry = conn.display().get_registry(&queue.handle(), ());
        let mut seen = Seen::default();
        queue.roundtrip(&mut seen).unwrap();
        let mut peer = Peer {
            conn,
            queue,
            seen,
            registry,
            files: Vec::new(),
            frozen: false,
        };
        let qh = peer.qh();
        let output: WlOutput = peer.bind();
        let manager: ExtSessionLockManagerV1 = peer.bind();
        let lock = manager.lock(&qh, ());
        let surface = peer.bind::<WlCompositor>().create_surface(&qh, ());
        let _lock_surface = lock.get_lock_surface(&surface, &output, &qh, ());
        while peer.seen.lock_size.is_none() && !peer.seen.finished {
            peer.queue.blocking_dispatch(&mut peer.seen).unwrap();
        }
        let (w, h) = peer.seen.lock_size.unwrap();
        // A program slow to start: its first image comes late (lot D-25h).
        if let Some(delay) = std::env::var("LOCK_CHILD_DELAY_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
        {
            std::thread::sleep(Duration::from_millis(delay));
        }
        peer.show(&surface, w as i32, h as i32);
        while !peer.seen.locked {
            peer.queue.blocking_dispatch(&mut peer.seen).unwrap();
        }
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(mark)
            .unwrap();
        writeln!(file, "{}", std::process::id()).unwrap();
        drop(file);
        while peer.queue.blocking_dispatch(&mut peer.seen).is_ok() {}
    }

    #[test]
    fn the_rescue_mode_takes_the_lock_and_comes_back_when_killed() {
        let dir = std::env::temp_dir().join(format!("lock-rescue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (started, mark) = (dir.join("started"), dir.join("locked"));
        // The lock program never locks; its rescue mode is the child above.
        let client = format!("echo client >> {}", started.display());
        let exe = std::env::current_exe().unwrap();
        let child = format!("LOCK_CHILD={}", mark.display());
        let rescue = [
            "env",
            child.as_str(),
            exe.to_str().unwrap(),
            "--exact",
            "tests::lock_program_child",
            "--ignored",
            "--test-threads=1",
        ];
        let mut h = Harness::start(&["sh", "-c", client.as_str()], &rescue);
        let app = h.connect();
        h.show_window(app);
        h.chord(KEY_SUPER, KEY_L);
        // Only a frame with the curtain down confirms the lock (lot D-24e).
        h.run_until("the curtain down", |h| {
            h.state.curtain_lowering(h.state.now()).is_none()
        });
        h.show_locked_frame();
        let pids = |mark: &std::path::Path| {
            std::fs::read_to_string(mark)
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        h.run_until("the rescue mode locked", |h| {
            h.state.lock_confirmed() && pids(&mark).len() == 1
        });
        assert_eq!(h.state.lock_stage(), compositor::lock::Stage::Rescue);
        let clients = std::fs::read_to_string(&started).unwrap();
        assert_eq!(
            clients.lines().count(),
            3,
            "three tries of the lock program first"
        );
        assert!(h.lock_surface_drawn(), "the rescue's surface is drawn");
        assert_eq!(h.window_items(), 0);

        // An ordinary client can neither take the lock nor unlock while the rescue holds it.
        let other = h.connect();
        assert!(h.lock(other).is_none());
        assert!(h.state.is_locked());

        // The rescue killed: the session stays locked, another rescue takes the lock.
        let first = pids(&mark)[0].clone();
        let killed = std::process::Command::new("kill")
            .args(["-KILL", first.as_str()])
            .status()
            .unwrap();
        assert!(killed.success());
        h.run_until("the rescue gone", |h| !h.state.lock_confirmed());
        assert!(h.state.is_locked());
        h.run_until("the rescue again", |h| {
            h.state.lock_confirmed() && pids(&mark).len() == 2
        });
        assert_eq!(h.state.lock_stage(), compositor::lock::Stage::Rescue);
        let second = pids(&mark)[1].clone();
        let _ = std::process::Command::new("kill")
            .args(["-KILL", second.as_str()])
            .status();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Waits for the animation of the screens to end (`DURATION`, 350 ms).
    fn after_the_animation(h: &mut Harness) {
        let end = std::time::Instant::now() + sherlock_ui::screen_off::DURATION;
        h.run_until("the animation", |_| std::time::Instant::now() > end);
        h.settle();
    }

    #[test]
    fn the_screens_go_off_like_a_television_and_draw_nothing_once_dark() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        h.state.screens_off(Then::Stay);
        let Phase::Leaving { since, .. } = h.state.power_phase() else {
            panic!("the screens go off");
        };
        let (output, view) = h.state.views().remove(0);
        let at = |h: &Harness, ms: u64| {
            let now = since + Duration::from_millis(ms);
            compositor::render::items(&h.state, (&output, &view), None, false, now)
        };
        // At first, the whole picture, squashed more and more.
        let squashed = |items: &[Item]| {
            items.iter().find_map(|i| match i {
                Item::Squashed { rect, .. } => Some(rect.size.h),
                _ => None,
            })
        };
        let (start, animating) = at(&h, 0);
        assert!(animating);
        assert_eq!(squashed(&start), Some(600), "the whole picture");
        let middle = squashed(&at(&h, 100).0).unwrap();
        assert!(middle < 600 && middle > 3, "{middle}");
        // Then a line and its halo, no picture any more.
        let (line, _) = at(&h, 250);
        assert_eq!(squashed(&line), None);
        let shapes = line
            .iter()
            .filter(|i| matches!(i, Item::Shape { .. }))
            .count();
        assert_eq!(shapes, 3, "the line, its halo and the black");
        // The last frame is black.
        let (last, _) = at(&h, 350);
        assert_eq!(last.len(), 1, "black only");

        after_the_animation(&mut h);
        assert!(h.state.screens_dark());
        // At rest, dark: black only, and nothing animates, so no frame is asked for.
        let (items, animating) = at(&h, 5_000);
        assert_eq!(items.len(), 1);
        assert!(!animating);

        // A key brings the screens back and goes nowhere else.
        h.settle();
        h.peers[app].seen.keys.clear();
        h.key(KEY_A);
        assert!(matches!(h.state.power_phase(), Phase::Coming { .. }));
        after_the_animation(&mut h);
        assert_eq!(h.state.power_phase(), Phase::On);
        assert!(
            h.peers[app].seen.keys.is_empty(),
            "the waking key is not typed"
        );
        h.key(KEY_A);
        h.run_until("the next key typed", |h| {
            h.peers[app].seen.keys.contains(&evdev(KEY_A))
        });
    }

    #[test]
    fn super_shift_escape_locks_and_turns_the_screens_off() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        const KEY_SHIFT: u32 = 42 + 8;
        const KEY_ESCAPE: u32 = 1 + 8;
        for (code, state) in [
            (KEY_SUPER, KeyState::Pressed),
            (KEY_SHIFT, KeyState::Pressed),
            (KEY_ESCAPE, KeyState::Pressed),
            (KEY_ESCAPE, KeyState::Released),
            (KEY_SHIFT, KeyState::Released),
            (KEY_SUPER, KeyState::Released),
        ] {
            h.state.keyboard_key(Keycode::new(code), state, 10);
        }
        assert!(h.state.is_locked());
        assert!(matches!(
            h.state.power_phase(),
            Phase::Leaving {
                then: Then::Stay,
                ..
            }
        ));
    }

    #[test]
    fn a_video_holds_off_the_lock_and_the_screens_off() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        let surface = h.show_window(app);
        let manager: ZwpIdleInhibitManagerV1 = h.peers[app].bind();
        let qh = h.peers[app].qh();
        let inhibitor = manager.create_inhibitor(&surface, &qh, ());
        h.settle();
        assert!(h.state.idle_inhibited());
        let handle = h.event_loop.handle();
        h.state.watch_idle(&handle, None).unwrap();
        h.state.set_idle_lock(Some(Duration::from_millis(300)));
        h.state
            .set_screen_off_delay(Some(Duration::from_millis(300)));
        let end = std::time::Instant::now() + Duration::from_millis(1600);
        h.run_until("a while", |_| std::time::Instant::now() > end);
        assert!(!h.state.is_locked(), "the video holds the lock off");
        assert_eq!(h.state.power_phase(), Phase::On, "and the screens on");
        // The video ends: the inactivity counts again, then the lock and the screens off.
        inhibitor.destroy();
        h.run_until("the lock and the screens off", |h| {
            h.state.is_locked() && h.state.power_phase() != Phase::On
        });
    }

    /// Lot D-25o: the inactivity's lock warns first. Over the warning, the veil rises to
    /// `LOCK_DIM` with a countdown in front of everything; an input lifts it gently and the
    /// lock waits again; without one, the session locks at the end and the veil fades out
    /// under the curtain.
    #[test]
    fn the_screens_darken_with_a_countdown_before_the_idle_lock_and_any_input_lifts_it() {
        use sherlock_ui::screen_off::LOCK_DIM;
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        let handle = h.event_loop.handle();
        h.state.watch_idle(&handle, None).unwrap();
        h.state.set_idle_lock(Some(Duration::from_millis(3500)));
        h.state.set_lock_warning(Duration::from_secs(3));
        let veil = |h: &Harness| {
            h.items().iter().find_map(|i| match i {
                Item::Shape { key, alpha, .. } if *key == Key::of(None, Part::IdleVeil) => {
                    Some(*alpha)
                }
                _ => None,
            })
        };
        assert_eq!(veil(&h), None);
        h.run_until("the veil", |h| h.state.dim().0 > 0.0);
        assert!(!h.state.is_locked(), "the veil comes before the lock");
        let left = h.state.locking_in().expect("a countdown");
        assert!((1..=3).contains(&left), "{left} s left");
        // The countdown in front, then the veil, over everything.
        let first = h.items();
        assert!(
            matches!(&first[0], Item::Label { key, .. } if *key == Key::of(None, Part::IdleWarning))
        );
        assert!(
            matches!(&first[1], Item::Shape { key, .. } if *key == Key::of(None, Part::IdleVeil))
        );
        // It darkens slowly, past the old veil, towards `LOCK_DIM`.
        h.run_until("the veil darker", |h| h.state.dim().0 >= 0.4);
        assert!(!h.state.is_locked() && h.state.dim().0 <= LOCK_DIM);

        // An input: the countdown goes, the veil lifts gently, the lock waits again.
        h.key(KEY_A);
        assert_eq!(h.state.locking_in(), None);
        let lifting = h.state.dim();
        assert!(
            lifting.0 > 0.0 && lifting.1,
            "lifting gently, not at once: {lifting:?}"
        );
        h.run_until("lighter", |h| h.state.dim().0 < lifting.0);
        h.run_until("the veil lifted", |h| h.state.dim().0 == 0.0);
        assert!(!h.state.is_locked());
        assert_eq!(veil(&h), None);

        // No input again: the warning, then the lock at its end.
        h.run_until("the warning again", |h| h.state.locking_in().is_some());
        let warned = std::time::Instant::now();
        h.run_until("the lock", |h| h.state.is_locked());
        assert!(
            warned.elapsed() >= Duration::from_secs(2),
            "{:?}",
            warned.elapsed()
        );
        h.run_until("no veil over the lock", |h| h.state.dim().0 == 0.0);
        assert_eq!(h.state.locking_in(), None);
    }

    /// Lot D-25o: without a warning (`warn-seconds = 0`), the inactivity locks at once.
    #[test]
    fn without_a_warning_the_idle_lock_comes_without_a_veil() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        let handle = h.event_loop.handle();
        h.state.watch_idle(&handle, None).unwrap();
        h.state.set_idle_lock(Some(Duration::from_millis(1500)));
        h.state.set_lock_warning(Duration::ZERO);
        h.run_until("the lock", |h| {
            assert_eq!(h.state.dim().0, 0.0, "no veil");
            h.state.is_locked()
        });
    }

    /// Runs the loop for `duration`.
    fn wait(h: &mut Harness, duration: Duration) {
        let start = std::time::Instant::now();
        h.run_until("a while", |_| start.elapsed() > duration);
    }

    #[test]
    fn a_lock_program_that_hangs_is_killed_and_started_again_the_session_staying_locked() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        let locker = h.connect_program();
        let _locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        let syncs = h.state.log_sync_requests();
        assert!(syncs >= 1, "the log is written to disk at the lock");
        h.state.set_lock_ping_timeout(Duration::from_millis(300));

        // A lock program that answers stays, key after key.
        h.key(KEY_A);
        wait(&mut h, Duration::from_millis(1100));
        h.key(KEY_A);
        wait(&mut h, Duration::from_millis(600));
        assert!(h.state.lock_program_connected());
        assert_eq!(h.state.lock_attempts(), 0, "nothing started again");

        // It hangs: the next input pings it, and nothing answers.
        h.peers[locker].frozen = true;
        wait(&mut h, Duration::from_millis(1100));
        h.click(400.0, 300.0);
        h.run_until("the hung lock program replaced", |h| {
            h.state.lock_attempts() == 1
        });
        assert!(h.state.is_locked(), "the session stays locked");
        assert!(!h.lock_surface_drawn());
        assert_eq!(h.window_items(), 0, "nothing of the session shows");
        assert_eq!(h.state.lock_stage(), compositor::lock::Stage::Client);
        // While locked, the log goes on being written to disk.
        wait(
            &mut h,
            compositor::lock::LOG_SYNC + Duration::from_millis(200),
        );
        assert!(h.state.log_sync_requests() > syncs + 1);
    }

    #[test]
    fn the_console_switch_works_while_locked() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let switched = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = switched.clone();
        h.state
            .set_switch_vt(Box::new(move |vt| seen.borrow_mut().push(vt)));
        let locker = h.connect_program();
        let _locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        h.settle();
        h.peers[locker].seen.keys.clear();
        // Ctrl + Alt + F2.
        const KEY_LEFTCTRL: u32 = 29 + 8;
        const KEY_LEFTALT: u32 = 56 + 8;
        const KEY_F2: u32 = 60 + 8;
        for code in [KEY_LEFTCTRL, KEY_LEFTALT] {
            h.state
                .keyboard_key(Keycode::new(code), KeyState::Pressed, 10);
        }
        h.key(KEY_F2);
        for code in [KEY_LEFTALT, KEY_LEFTCTRL] {
            h.state
                .keyboard_key(Keycode::new(code), KeyState::Released, 11);
        }
        h.settle();
        assert_eq!(*switched.borrow(), [2]);
        assert!(h.state.is_locked(), "the session stays locked");
        assert!(
            !h.peers[locker].seen.keys.contains(&evdev(KEY_F2)),
            "the switch goes to no client"
        );
    }

    #[test]
    fn with_the_screens_off_the_lock_program_still_gets_frames_and_is_not_taken_for_hung() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let locker = h.connect_program();
        let locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        h.state.set_lock_ping_timeout(Duration::from_millis(300));
        h.state.screens_off(Then::Stay);
        after_the_animation(&mut h);
        assert!(h.state.screens_dark());

        // Dark, nothing is drawn, but the frame callback it waits for still comes, slowly.
        let qh = h.peers[locker].qh();
        let _callback = locking.surface.frame(&qh, ());
        locking.surface.commit();
        h.run_until("a frame callback while dark", |h| {
            h.peers[locker].seen.frames >= 1
        });
        // It presents again.
        h.peers[locker].show(&locking.surface, 800, 600);
        // A key while dark wakes the screens: no ping counts while they are off.
        wait(&mut h, Duration::from_millis(1100));
        h.key(KEY_A);
        after_the_animation(&mut h);
        assert_eq!(h.state.power_phase(), Phase::On);
        // Back on, it answers its pings, and stays.
        wait(&mut h, Duration::from_millis(1100));
        h.key(KEY_A);
        wait(&mut h, Duration::from_millis(600));
        assert!(h.lock_surface_drawn(), "its image shows");
        assert!(h.state.lock_program_connected());
        assert_eq!(h.state.lock_attempts(), 0, "never taken for hung");
        assert!(h.state.is_locked());
    }

    #[test]
    fn locked_with_the_screens_off_the_first_key_wakes_them_and_reaches_the_lock() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let locker = h.connect_program();
        let _locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        h.state.screens_off(Then::Stay);
        after_the_animation(&mut h);
        h.settle();
        h.peers[locker].seen.keys.clear();
        h.key(KEY_A);
        assert!(matches!(h.state.power_phase(), Phase::Coming { .. }));
        h.run_until("the key on the lock", |h| {
            h.peers[locker].seen.keys.contains(&evdev(KEY_A))
        });
    }

    #[test]
    fn locked_for_inactivity_over_a_launcher_a_notification_and_a_window_the_keys_go_to_the_lock() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        // The resident launcher: an overlay that takes the keyboard for itself, on the shell
        // socket, the only one with layer-shell (lot D-46).
        let shell_client = h.connect_shell();
        let peer = &h.peers[shell_client];
        let qh = peer.qh();
        let _seat = peer.bind::<WlSeat>();
        let launcher = peer.bind::<WlCompositor>().create_surface(&qh, ());
        let shell: ZwlrLayerShellV1 = peer.bind();
        let layer =
            shell.get_layer_surface(&launcher, None, Layer::Overlay, "launcher".into(), &qh, ());
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive);
        launcher.commit();
        h.run_until("the launcher configured", |h| {
            h.peers[shell_client].seen.layer_configured
        });
        h.peers[shell_client].show(&launcher, 800, 600);
        // A notification on the top layer.
        let peer = &h.peers[shell_client];
        let note = peer.bind::<WlCompositor>().create_surface(&qh, ());
        let banner =
            shell.get_layer_surface(&note, None, Layer::Top, "notification".into(), &qh, ());
        banner.set_anchor(Anchor::Top | Anchor::Right);
        banner.set_size(300, 80);
        note.commit();
        h.settle();
        h.peers[shell_client].show(&note, 300, 80);
        h.settle();

        // The session locks for inactivity, then the lock program takes the lock.
        let handle = h.event_loop.handle();
        h.state.watch_idle(&handle, None).unwrap();
        h.state.set_idle_lock(Some(Duration::from_millis(300)));
        h.run_until("the lock after the delay", |h| h.state.is_locked());
        let locker = h.connect_program();
        let _locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);

        // A key and a tap reach the lock, and nothing else.
        h.settle();
        for peer in [app, shell_client] {
            h.peers[peer].seen.keys.clear();
        }
        h.key(KEY_A);
        h.click(400.0, 300.0);
        h.run_until("the key and the tap on the lock", |h| {
            let seen = &h.peers[locker].seen;
            seen.keys.contains(&evdev(KEY_A)) && seen.presses >= 1
        });
        assert!(h.peers[app].seen.keys.is_empty());
        assert!(h.peers[shell_client].seen.keys.is_empty());
    }

    #[test]
    fn a_lock_program_that_shows_nothing_after_a_key_is_replaced() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let locker = h.connect_program();
        let locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        h.state.set_lock_image_timeout(Duration::from_millis(300));
        // It shows what is typed: it stays.
        h.key(KEY_A);
        h.peers[locker].show(&locking.surface, 800, 600);
        wait(&mut h, Duration::from_millis(600));
        assert_eq!(h.state.lock_attempts(), 0);
        // A modifier alone types nothing: nothing is awaited.
        h.key(KEY_LEFTSHIFT);
        wait(&mut h, Duration::from_millis(600));
        assert_eq!(h.state.lock_attempts(), 0);
        // It answers its pings, but shows nothing after a key: replaced.
        h.key(KEY_A);
        h.run_until("the blind lock program replaced", |h| {
            h.state.lock_attempts() == 1
        });
        assert!(h.state.is_locked(), "the session stays locked");
    }

    /// The real lock program (`LOCK_PROGRAM`, `target/debug/sherlockos-lock`), in software, on
    /// this headless compositor: the form comes with the lock; sent away, one key on the lock
    /// at rest brings it back (lot D-25g).
    /// Ignored without the program: `cargo build -p lock` first.
    #[test]
    #[ignore = "needs the lock program built: LOCK_PROGRAM=target/debug/sherlockos-lock"]
    fn the_real_lock_program_shows_its_form_at_the_first_key() {
        let Ok(program) = std::env::var("LOCK_PROGRAM") else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("lock-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("lock.log");
        // A shell keeps the connection the compositor hands over (`WAYLAND_SOCKET`) and sends
        // the program's log to a file; a home of its own, software rendering, no real service.
        let script = format!(
            "exec env -u DBUS_SESSION_BUS_ADDRESS -u DISPLAY HOME={dir} XDG_CONFIG_HOME={dir} XDG_CACHE_HOME={dir} ICED_BACKEND=tiny-skia \
             RUST_LOG=info {program} 2>>{log}",
            dir = dir.display(),
            log = log.display()
        );
        let mut h = Harness::start(&["sh", "-c", &script], &["false"]);
        let output = h.state.outputs()[0].clone();
        let frames = |h: &mut Harness| {
            let output = h.state.outputs()[0].clone();
            h.state.send_lock_frames(&output, h.state.now());
        };
        h.state.lock_session();
        let start = std::time::Instant::now();
        while !h.state.lock_confirmed() && start.elapsed() < Duration::from_secs(20) {
            h.settle();
            h.state.lock_frame_shown(&output);
            frames(&mut h);
        }
        assert!(
            h.state.lock_confirmed(),
            "{}",
            std::fs::read_to_string(&log).unwrap_or_default()
        );
        // The form came with the lock (lot D-24d): its entrance played, then Escape sends it
        // away, and the lock is at rest.
        for _ in 0..200 {
            frames(&mut h);
            h.settle();
        }
        h.key(KEY_ESC);
        for _ in 0..100 {
            frames(&mut h);
            h.settle();
        }
        let read = || std::fs::read_to_string(&log).unwrap_or_default();
        assert!(!read().contains("form shown"));
        h.key(KEY_SPACE);
        let start = std::time::Instant::now();
        loop {
            frames(&mut h);
            h.settle();
            if read().contains("form shown") || start.elapsed() > Duration::from_secs(5) {
                break;
            }
        }
        let text = read();
        let _ = std::process::Command::new("pkill")
            .args(["-KILL", "-f", &program])
            .status();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(text.contains("form shown"), "one Space, no form:\n{text}");
    }

    /// Runs the loop for `duration` with client `i` hung: it reads and answers nothing.
    fn hang(h: &mut Harness, i: usize, duration: Duration) {
        h.peers[i].frozen = true;
        wait(h, duration);
        h.peers[i].frozen = false;
    }

    /// The incident of 14:17 (lot D-25h): under load, a key came before the lock program's
    /// first image, the program took 3 s to start, then its scene stalled for 2 s. Slow is not
    /// dead: it stays, with the default times.
    #[test]
    fn a_lock_program_slow_to_start_whose_scene_stalls_is_not_replaced() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        let locker = h.connect_program();
        let locking = h.take_lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);

        // A key and a tap before its first image, then 3 s answering nothing, pings included.
        h.key(KEY_A);
        h.click(400.0, 300.0);
        hang(&mut h, locker, Duration::from_secs(3));
        assert!(!h.state.lock_program_presented());
        h.peers[locker].show(&locking.surface, 800, 600);
        h.run_until("the first image", |h| h.state.lock_program_presented());
        assert_eq!(h.state.lock_attempts(), 0);

        // A key, then its scene stalls for 2 s, answering nothing, before the next image.
        h.key(KEY_A);
        hang(&mut h, locker, Duration::from_secs(2));
        h.peers[locker].show(&locking.surface, 800, 600);
        wait(&mut h, Duration::from_millis(500));
        assert_eq!(h.state.lock_attempts(), 0, "nothing started again");
        assert!(h.state.lock_program_connected());
        assert!(h.state.lock_confirmed() && h.lock_surface_drawn());
        assert!(h.peers[locker].seen.keys.contains(&evdev(KEY_A)));
        assert_eq!(h.window_items(), 0);
    }

    #[test]
    fn a_stall_of_the_compositor_does_not_count_against_the_lock_program() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let locker = h.connect_program();
        let locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        h.state.set_lock_image_timeout(Duration::from_millis(500));
        h.key(KEY_A);
        // Nothing runs for 2 s, the compositor included; then the image comes.
        std::thread::sleep(Duration::from_secs(2));
        h.peers[locker].show(&locking.surface, 800, 600);
        wait(&mut h, Duration::from_millis(300));
        assert_eq!(h.state.lock_attempts(), 0);
        assert!(h.state.lock_confirmed());
    }

    #[test]
    fn a_lock_program_frozen_before_or_after_its_first_image_is_replaced() {
        // Frozen before its first image: replaced once that image is late, whatever the keys.
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let app = h.connect();
        h.show_window(app);
        h.state
            .set_lock_first_image_timeout(Duration::from_millis(500));
        let locker = h.connect_program();
        let _locking = h.take_lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        h.peers[locker].frozen = true;
        h.key(KEY_A);
        h.run_until("the frozen program replaced", |h| {
            h.state.lock_attempts() == 1
        });
        assert!(h.state.is_locked(), "the session stays locked");
        assert!(!h.lock_surface_drawn());
        assert_eq!(h.window_items(), 0, "nothing of the session shows");

        // Frozen after its first image: replaced once a ping goes unanswered.
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        h.state.set_lock_ping_timeout(Duration::from_millis(300));
        let locker = h.connect_program();
        let _locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        h.peers[locker].frozen = true;
        h.key(KEY_A);
        h.run_until("the frozen program replaced", |h| {
            h.state.lock_attempts() == 1
        });
        assert!(h.state.is_locked());
        assert!(!h.lock_surface_drawn());
    }

    /// The rescue mode, slow to start and showing nothing after the keys, stays: it is judged
    /// only on its first image and on its life (lot D-25h).
    #[test]
    fn the_rescue_mode_slow_and_blind_to_keys_stays() {
        let dir = std::env::temp_dir().join(format!("lock-slow-rescue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mark = dir.join("locked");
        let exe = std::env::current_exe().unwrap();
        let child = format!("LOCK_CHILD={}", mark.display());
        let rescue = [
            "env",
            child.as_str(),
            "LOCK_CHILD_DELAY_MS=2000",
            exe.to_str().unwrap(),
            "--exact",
            "tests::lock_program_child",
            "--ignored",
            "--test-threads=1",
        ];
        let mut h = Harness::start(&["true"], &rescue);
        h.state.set_lock_image_timeout(Duration::from_millis(300));
        h.chord(KEY_SUPER, KEY_L);
        h.show_locked_frame();
        h.run_until("the rescue mode holds the lock", |h| {
            h.state.lock_confirmed() && h.state.lock_stage() == compositor::lock::Stage::Rescue
        });
        // Keys before its first image.
        h.key(KEY_A);
        h.key(KEY_A);
        h.run_until("its first image", |h| h.state.lock_program_presented());
        let attempts = h.state.lock_attempts();
        assert_eq!(
            attempts, 4,
            "three tries of the lock program, then the rescue"
        );
        // Keys it never shows.
        h.key(KEY_A);
        wait(&mut h, Duration::from_millis(1100));
        h.key(KEY_A);
        wait(&mut h, Duration::from_millis(1100));
        assert_eq!(h.state.lock_attempts(), attempts, "the rescue stays");
        assert!(h.state.lock_confirmed() && h.lock_surface_drawn());
        let pid = std::fs::read_to_string(&mark).unwrap_or_default();
        let _ = std::process::Command::new("kill")
            .args(["-KILL", pid.trim()])
            .status();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Ctrl + Alt + Backspace never stops the compositor while locked: it goes to the lock as
    /// a Backspace; the file that says the session is locked lives from the lock to the unlock
    /// (lot D-25j).
    #[test]
    fn ctrl_alt_backspace_does_nothing_while_locked_and_the_lock_is_marked() {
        let dir = std::env::temp_dir().join(format!("lock-mark-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mark = dir.join("sherlockos-locked");
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        h.state.set_lock_mark(Some(mark.clone()));
        let locker = h.connect_program();
        let locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        assert!(mark.exists(), "marked at the lock");

        for key in [KEY_LEFTCTRL, KEY_LEFTALT] {
            h.state
                .keyboard_key(Keycode::new(key), KeyState::Pressed, 10);
        }
        h.key(KEY_BACKSPACE);
        for key in [KEY_LEFTALT, KEY_LEFTCTRL] {
            h.state
                .keyboard_key(Keycode::new(key), KeyState::Released, 11);
        }
        h.run_until("the Backspace on the lock", |h| {
            h.peers[locker].seen.keys.contains(&evdev(KEY_BACKSPACE))
        });
        assert!(h.state.is_locked());

        locking.lock.unlock_and_destroy();
        h.run_until("unlocked", |h| !h.state.is_locked());
        assert!(!mark.exists(), "unmarked at the unlock");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The first screen of `harness` drawn by Mesa's software renderer: RGBA rows from the top.
    fn software_shot(
        harness: &mut Harness,
        renderer: &mut smithay::backend::renderer::gles::GlesRenderer,
        scene: &compositor::render::Scene,
        (w, h): (i32, i32),
    ) -> Vec<u8> {
        use compositor::{damage::Ids, wallpaper};
        use smithay::backend::allocator::Fourcc;
        use smithay::backend::renderer::{
            Bind as _, ExportMem as _, Offscreen as _, TextureMapping as _,
            damage::OutputDamageTracker, gles::GlesTexture,
        };
        let (mut ids, mut textures) = (Ids::default(), wallpaper::Textures::default());
        let views: Vec<_> = harness.state.views().into_iter().take(1).collect();
        let at = harness.state.now();
        let drawn = scene.screens(
            renderer,
            &mut ids,
            &mut harness.state,
            &mut textures,
            &views,
            None,
            at,
        );
        let elements = drawn.0.into_iter().next().unwrap();
        let mut texture: GlesTexture = renderer
            .create_buffer(Fourcc::Abgr8888, (w, h).into())
            .unwrap();
        let mut target = renderer.bind(&mut texture).unwrap();
        let mut tracker = OutputDamageTracker::new((w, h), 1.0, smithay::utils::Transform::Normal);
        let background = sherlock_ui::color::palette().desktop.premultiplied();
        tracker
            .render_output(renderer, &mut target, 0, &elements, background)
            .unwrap();
        let region = smithay::utils::Rectangle::from_size((w, h).into());
        let mapping = renderer
            .copy_framebuffer(&target, region, Fourcc::Abgr8888)
            .unwrap();
        let pixels = renderer.map_texture(&mapping).unwrap().to_vec();
        if mapping.flipped() {
            return pixels;
        }
        pixels
            .chunks(w as usize * 4)
            .rev()
            .flatten()
            .copied()
            .collect()
    }

    /// Lot I-05c: the real lock program, no input at all, the frame callbacks sent only when the
    /// compositor draws (something changed since its last frame, as `Pacing::wants_frame`),
    /// each frame drawn by the real scene (Mesa's software renderer). Its images keep coming,
    /// and the sequence goes to `screenshots/lock-noinput-<ms>.png`: the compositor's time
    /// before the program's first image, then the program's entrance and its clock.
    #[test]
    #[ignore = "needs the lock program built and Mesa's EGL: LOCK_PROGRAM=target/debug/sherlockos-lock"]
    fn the_real_lock_program_draws_without_any_input() {
        let Ok(program) = std::env::var("LOCK_PROGRAM") else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("lock-noinput-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("lock.log");
        let script = format!(
            "exec env -u DBUS_SESSION_BUS_ADDRESS -u DISPLAY HOME={dir} XDG_CONFIG_HOME={dir} XDG_CACHE_HOME={dir} ICED_BACKEND={backend} \
             RUST_LOG=info {program} 2>>{log}",
            backend = std::env::var("LOCK_BACKEND").unwrap_or_else(|_| "tiny-skia".into()),
            dir = dir.display(),
            log = log.display()
        );
        let mut h = Harness::start(&["sh", "-c", &script], &["false"]);
        let output = h.state.outputs()[0].clone();
        let mut device = smithay::backend::egl::EGLDevice::enumerate().unwrap();
        let device = device
            .find(smithay::backend::egl::EGLDevice::is_software)
            .unwrap();
        // SAFETY: the display lives as long as the renderer, in this test only.
        let display = unsafe { smithay::backend::egl::EGLDisplay::new(device) }.unwrap();
        let context = smithay::backend::egl::EGLContext::new(&display).unwrap();
        // SAFETY: the context was just made and is used by this renderer alone.
        let mut renderer =
            unsafe { smithay::backend::renderer::gles::GlesRenderer::new(context) }.unwrap();
        let scene = compositor::render::Scene::new(&mut renderer).unwrap();
        let marks = [60u128, 300, 600, 900, 1400, 2000, 3000, 3900];
        let shots = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("screenshots");
        let mut taken = Vec::new();
        h.state.lock_session();
        let mut epoch = h.state.redraw_epoch();
        let start = std::time::Instant::now();
        let mut seen = Vec::new();
        while start.elapsed() < Duration::from_secs(4) {
            h.settle();
            // A frame drawn when something changed: its callbacks go out.
            if h.state.redraw_epoch() != epoch {
                epoch = h.state.redraw_epoch();
                let _ = software_shot(&mut h, &mut renderer, &scene, (800, 600));
                h.state.lock_frame_shown(&output);
                h.state.send_lock_frames(&output, h.state.now());
            }
            let ms = start.elapsed().as_millis();
            if let Some(i) = marks.iter().position(|m| ms >= *m && !taken.contains(m)) {
                taken.push(marks[i]);
                let shot = software_shot(&mut h, &mut renderer, &scene, (800, 600));
                image::save_buffer(
                    shots.join(format!("lock-noinput-{:04}ms.png", marks[i])),
                    &shot,
                    800,
                    600,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            seen.push((start.elapsed().as_millis(), h.state.lock_images()));
        }
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::process::Command::new("pkill")
            .args(["-KILL", "-f", &program])
            .status();
        // Without any input, the images keep coming: the entrance, then the clock.
        let count = |until: u128| {
            seen.iter()
                .filter(|(ms, _)| *ms <= until)
                .map(|(_, n)| *n)
                .max()
                .unwrap_or(0)
        };
        assert!(count(2000) >= 5, "{seen:?}\n{text}");
        assert!(count(4000) > count(2000), "{seen:?}\n{text}");
    }

    /// Lot I-05c: the real lock program, the screens off a while (`DARK_SECS`, 70 s by default),
    /// then a key: an image at once, nothing killed.
    #[test]
    #[ignore = "needs the lock program built: LOCK_PROGRAM=target/debug/sherlockos-lock"]
    fn the_real_lock_program_comes_back_after_the_screens_were_off() {
        let Ok(program) = std::env::var("LOCK_PROGRAM") else {
            return;
        };
        let dark: u64 = std::env::var("DARK_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(70);
        let dir = std::env::temp_dir().join(format!("lock-dark-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("lock.log");
        let script = format!(
            "exec env -u DBUS_SESSION_BUS_ADDRESS -u DISPLAY HOME={dir} XDG_CONFIG_HOME={dir} XDG_CACHE_HOME={dir} ICED_BACKEND={backend} \
             RUST_LOG=info {program} 2>>{log}",
            backend = std::env::var("LOCK_BACKEND").unwrap_or_else(|_| "tiny-skia".into()),
            dir = dir.display(),
            log = log.display()
        );
        let mut h = Harness::start(&["sh", "-c", &script], &["false"]);
        let output = h.state.outputs()[0].clone();
        let mut epoch = h.state.redraw_epoch();
        // A compositor that draws when something changed, and nothing while dark.
        let mut turn = |h: &mut Harness| {
            h.settle();
            if !h.state.screens_dark() && h.state.redraw_epoch() != epoch {
                epoch = h.state.redraw_epoch();
                h.state.lock_frame_shown(&output);
                h.state.send_lock_frames(&output, h.state.now());
            }
        };
        h.state.lock_session();
        let start = std::time::Instant::now();
        while !h.state.lock_program_presented() && start.elapsed() < Duration::from_secs(20) {
            turn(&mut h);
        }
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            turn(&mut h);
        }
        h.state.screens_off(Then::Stay);
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(dark) {
            turn(&mut h);
        }
        let before = h.state.lock_images();
        h.key(KEY_A);
        let woke = std::time::Instant::now();
        let mut first = None;
        while woke.elapsed() < Duration::from_secs(10) {
            turn(&mut h);
            if first.is_none() && h.state.lock_images() > before {
                first = Some(woke.elapsed());
            }
            if woke.elapsed() > Duration::from_millis(1200)
                && woke.elapsed() < Duration::from_millis(1300)
            {
                h.key(KEY_A);
            }
        }
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::process::Command::new("pkill")
            .args(["-KILL", "-f", &program])
            .status();
        assert!(
            first.is_some_and(|f| f < Duration::from_secs(1)),
            "an image at once after the key: {first:?}\n{text}"
        );
        assert_eq!(
            h.state.lock_attempts(),
            1,
            "the first program, never replaced\n{text}"
        );
        assert!(h.state.lock_program_connected());
    }

    /// Lot I-05c, the laptop's log: locked by the inactivity, the screens off 13 minutes, then
    /// a key; the lock program (Mesa's Vulkan) waits for the frame callback of its last image,
    /// answers nothing meanwhile, and was killed 6 s later as hung. Now the frame callbacks go
    /// at once when the screens come back; until a frame of them is shown, the program is
    /// neither pinged nor timed; and a frame callback it waits for is sent before it is judged.
    /// The time off counts for nothing, whatever its length: 1.5 s here stand for the minutes.
    #[test]
    fn back_from_the_screens_off_the_lock_gets_its_frame_at_once_and_is_not_killed() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let locker = h.connect_program();
        let locking = h.lock(locker).unwrap();
        h.show_locked_frame();
        h.run_until("locked", |h| h.peers[locker].seen.locked);
        h.state.set_lock_ping_timeout(Duration::from_millis(300));
        h.state.screens_off(Then::Stay);
        after_the_animation(&mut h);
        wait(&mut h, Duration::from_millis(1500));
        // Its last image, and the frame callback it waits for before drawing again.
        let qh = h.peers[locker].qh();
        let _callback = locking.surface.frame(&qh, ());
        h.peers[locker].show(&locking.surface, 800, 600);
        h.settle();
        let frames = h.peers[locker].seen.frames;
        // A key: the screens come back, and the callback goes at once, not at the next tick.
        h.key(KEY_A);
        h.settle();
        assert!(matches!(h.state.power_phase(), Phase::Coming { .. }));
        assert!(
            h.peers[locker].seen.frames > frames,
            "the frame callback at once"
        );
        // It is busy drawing (or the screen slow to light): no frame of the screens back shown
        // yet, it is not pinged nor timed, however long.
        h.peers[locker].frozen = true;
        after_the_animation(&mut h);
        for _ in 0..4 {
            h.click(400.0, 300.0);
            wait(&mut h, Duration::from_millis(300));
        }
        assert_eq!(h.state.lock_attempts(), 0, "not taken for hung");
        // A frame of the screens back shown, it answers again: it stays.
        h.peers[locker].frozen = false;
        h.show_frame();
        h.click(400.0, 300.0);
        wait(&mut h, Duration::from_millis(600));
        assert!(h.state.lock_program_connected());
        assert_eq!(h.state.lock_attempts(), 0);
        // Hung while waiting for a frame callback the compositor owes it: it gets it before
        // being judged, and only then counts as hung if it still answers nothing.
        let _callback = locking.surface.frame(&qh, ());
        h.peers[locker].show(&locking.surface, 800, 600);
        h.settle();
        assert!(h.state.lock_waits_for_frames());
        h.peers[locker].frozen = true;
        wait(&mut h, Duration::from_millis(1100));
        h.click(400.0, 300.0);
        h.run_until("the owed callback sent", |h| {
            !h.state.lock_waits_for_frames()
        });
        assert_eq!(h.state.lock_attempts(), 0, "not judged while owed a frame");
        // Truly hung, owed nothing, the screens back: the watch still works.
        h.run_until("the hung lock program replaced", |h| {
            h.state.lock_attempts() == 1
        });
        assert!(h.state.is_locked());
    }

    /// Lot I-05c: until the lock program's first image, the compositor shows the time where
    /// the program draws it, from the first frame of the lock; the program's image replaces it.
    #[test]
    fn the_time_shows_from_the_first_frame_until_the_lock_programs_image() {
        let mut h = Harness::start(&["sleep", "5"], &["false"]);
        let locker = h.connect_program();
        let locking = h.take_lock(locker).unwrap();
        h.run_until("the curtain down", |h| {
            h.state.curtain_lowering(h.state.now()).is_none()
        });
        let clock = |h: &Harness| {
            h.items().iter().any(|i| {
                matches!(
                    i,
                    Item::Picture { key, .. } if format!("{key:?}").contains("WaitingClock")
                )
            })
        };
        assert!(!h.lock_surface_drawn());
        assert!(clock(&h), "the time, before the program's first image");
        h.peers[locker].show(&locking.surface, 800, 600);
        h.run_until("the lock surface shown", |h| h.lock_surface_drawn());
        assert!(!clock(&h), "the program's image replaces it");
        // The lines are the lock program's, in its language.
        let (date, time) = compositor::waiting_clock::lines((4, 26, 11, 9, 5));
        assert!(!date.is_empty() && time.contains("05"), "{date} {time}");
    }
}
