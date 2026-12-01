//! X11 menus over the dock (lot D-24l): an override-redirect window (the menu, the tooltip of an
//! X11 application) is drawn in front of the bar and the dock and takes the pointer there, as
//! the menus of the Wayland windows do (lot D-24k). A Wayland client plays the dock, an X11
//! client (x11rb) a window and its menu reaching across the dock; each in a thread of its own,
//! the compositor's loop in the test's.
//!
//! It needs `Xwayland` on the machine, as `tests/xwayland.rs` does.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use std::{
        cell::Cell,
        fs::File,
        io::Write as _,
        os::{fd::AsFd, unix::net::UnixStream},
        rc::Rc,
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    use compositor::{State, render::Item};
    use smithay::{
        backend::input::ButtonState,
        desktop::{Window, layer_map_for_output},
        reexports::calloop::EventLoop,
        wayland::seat::WaylandFocus,
    };
    use wayland_client::{
        Connection, Dispatch, QueueHandle, delegate_noop,
        globals::{GlobalListContents, registry_queue_init},
        protocol::{
            wl_buffer::WlBuffer,
            wl_compositor::WlCompositor,
            wl_registry,
            wl_shm::{Format, WlShm},
            wl_shm_pool::WlShmPool,
            wl_surface::WlSurface,
        },
    };
    use wayland_protocols_wlr::layer_shell::v1::client::{
        zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
        zwlr_layer_surface_v1::{self, Anchor, ZwlrLayerSurfaceV1},
    };
    use x11rb::{
        connection::Connection as _,
        protocol::{
            Event,
            xproto::{ConnectionExt as _, CreateWindowAux, EventMask, WindowClass},
        },
        rust_connection::RustConnection,
    };

    const SCREEN: (i32, i32) = (1440, 900);
    const DOCK_HEIGHT: i32 = 76;
    /// The X11 menu: across the dock, at the bottom of the screen.
    const MENU: (i16, i16, u16, u16) = (100, 840, 200, 60);
    const BTN_LEFT: u32 = 0x110;
    const STEP: Duration = Duration::from_secs(10);
    const XWAYLAND_STARTUP: Duration = Duration::from_secs(120);

    #[derive(Default)]
    struct Dock {
        configured: bool,
    }

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Dock {
        fn event(
            _: &mut Self,
            _: &wl_registry::WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<ZwlrLayerSurfaceV1, ()> for Dock {
        fn event(
            dock: &mut Self,
            surface: &ZwlrLayerSurfaceV1,
            event: zwlr_layer_surface_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let zwlr_layer_surface_v1::Event::Configure { serial, .. } = event {
                surface.ack_configure(serial);
                dock.configured = true;
            }
        }
    }

    delegate_noop!(Dock: WlCompositor);
    delegate_noop!(Dock: ignore WlSurface);
    delegate_noop!(Dock: ignore WlShm);
    delegate_noop!(Dock: WlShmPool);
    delegate_noop!(Dock: ignore WlBuffer);
    delegate_noop!(Dock: ZwlrLayerShellV1);

    /// The dock, a Wayland client: the top layer along the bottom, drawn once; it stays until
    /// `quit` speaks.
    fn dock_client(stream: UnixStream, quit: mpsc::Receiver<()>) {
        let conn = Connection::from_socket(stream).unwrap();
        let (globals, mut queue) = registry_queue_init::<Dock>(&conn).unwrap();
        let qh = queue.handle();
        let compositor: WlCompositor = globals.bind(&qh, 1..=6, ()).unwrap();
        let shm: WlShm = globals.bind(&qh, 1..=1, ()).unwrap();
        let layer_shell: ZwlrLayerShellV1 = globals.bind(&qh, 1..=4, ()).unwrap();
        let surface = compositor.create_surface(&qh, ());
        let layer =
            layer_shell.get_layer_surface(&surface, None, Layer::Top, "dock".into(), &qh, ());
        layer.set_anchor(Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_size(0, DOCK_HEIGHT as u32);
        surface.commit();
        let mut dock = Dock::default();
        while !dock.configured {
            queue.blocking_dispatch(&mut dock).unwrap();
        }
        let (w, h) = (SCREEN.0, DOCK_HEIGHT);
        let path = std::env::temp_dir().join(format!("x11-menus-dock-{}", std::process::id()));
        let mut file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(&path).unwrap();
        file.write_all(&vec![0xFF; (w * h * 4) as usize]).unwrap();
        let pool = shm.create_pool(file.as_fd(), w * h * 4, &qh, ());
        let buffer = pool.create_buffer(0, w, h, w * 4, Format::Argb8888, &qh, ());
        surface.attach(Some(&buffer), 0, 0);
        surface.damage_buffer(0, 0, w, h);
        surface.commit();
        queue.roundtrip(&mut dock).unwrap();
        let _ = quit.recv();
    }

    /// The X11 client: a window, and its menu across the dock, which says when it is pressed.
    fn x11_client(display: u32, pressed: mpsc::Sender<()>, quit: mpsc::Receiver<()>) {
        let (conn, screen) = RustConnection::connect(Some(&format!(":{display}"))).unwrap();
        let root = conn.setup().roots[screen].root;
        let white = conn.setup().roots[screen].white_pixel;
        let open = |(x, y, w, h): (i16, i16, u16, u16), menu: bool| {
            let window = conn.generate_id().unwrap();
            let aux = CreateWindowAux::new()
                .background_pixel(white)
                .override_redirect(u32::from(menu))
                .event_mask(EventMask::BUTTON_PRESS);
            conn.create_window(
                0,
                window,
                root,
                x,
                y,
                w,
                h,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &aux,
            )
            .unwrap();
            conn.map_window(window).unwrap();
            window
        };
        open((0, 0, 400, 300), false);
        let menu = open(MENU, true);
        conn.flush().unwrap();
        loop {
            while let Some(event) = conn.poll_for_event().unwrap() {
                if let Event::ButtonPress(press) = event
                    && press.event == menu
                {
                    let _ = pressed.send(());
                }
            }
            match quit.recv_timeout(Duration::from_millis(5)) {
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                _ => return,
            }
        }
    }

    fn run_within(
        event_loop: &mut EventLoop<'static, State>,
        state: &mut State,
        budget: Duration,
        what: &str,
        mut done: impl FnMut(&State) -> bool,
    ) {
        let deadline = Instant::now() + budget;
        while Instant::now() < deadline {
            event_loop
                .dispatch(Some(Duration::from_millis(5)), state)
                .unwrap();
            state.refresh();
            if done(state) {
                return;
            }
        }
        panic!("timed out waiting for: {what}");
    }

    fn x11_menu(state: &State) -> Option<Window> {
        state
            .space
            .elements()
            .find(|w| {
                w.x11_surface().is_some_and(|s| s.is_override_redirect())
                    && w.wl_surface().is_some()
            })
            .cloned()
    }

    #[test]
    fn an_x11_menu_over_the_dock_is_drawn_in_front_and_takes_the_click() {
        let mut event_loop = EventLoop::try_new().unwrap();
        let mut state = State::new(&event_loop).unwrap();
        state.share_layer_shell();
        state.add_output(SCREEN.into(), 1.0);
        let wayland =
            std::env::temp_dir().join(format!("compositor-x11-menus-{}", std::process::id()));
        state.listen_at(wayland, &event_loop).unwrap();
        let started = Rc::new(Cell::new(None));
        let done = started.clone();
        state.set_first_x_display(compositor::TEST_X_DISPLAY);
        state
            .start_xwayland(&event_loop, move |_, display| done.set(Some(display)))
            .unwrap();
        run_within(
            &mut event_loop,
            &mut state,
            XWAYLAND_STARTUP,
            "XWayland startup",
            |_| started.get().is_some(),
        );
        let display = started.get().flatten().expect("XWayland did not start");

        // The dock.
        let (server, client) = UnixStream::pair().unwrap();
        state.insert_client(server);
        let (dock_quit, quit) = mpsc::channel();
        let dock = thread::spawn(move || dock_client(client, quit));
        let output = state.space.outputs().next().unwrap().clone();
        run_within(&mut event_loop, &mut state, STEP, "the dock", |_| {
            layer_map_for_output(&output)
                .layers()
                .any(|l| l.namespace() == "dock")
        });
        // The X11 window and its menu.
        let (pressed, presses) = mpsc::channel();
        let (x11_quit, quit) = mpsc::channel();
        let x11 = thread::spawn(move || x11_client(display, pressed, quit));
        run_within(&mut event_loop, &mut state, STEP, "the X11 menu", |s| {
            x11_menu(s).is_some()
        });
        // Its content, and the dock's, before they are compared.
        for _ in 0..40 {
            event_loop
                .dispatch(Some(Duration::from_millis(5)), &mut state)
                .unwrap();
            state.refresh();
        }
        let menu = x11_menu(&state).unwrap();
        let menu_surface = menu.wl_surface().unwrap().into_owned();
        let dock_surface = layer_map_for_output(&output)
            .layers()
            .find(|l| l.namespace() == "dock")
            .unwrap()
            .wl_surface()
            .clone();

        // Drawn in front of the dock.
        let (_, view) = state.views().into_iter().next().unwrap();
        let now = state.now() + Duration::from_secs(5);
        let (items, _) = compositor::render::items(&state, (&output, &view), None, false, now);
        let place = |wanted: &WlSurfaceServer| {
            items.iter().position(|item| match item {
                Item::Surface { surface, .. } | Item::Window { surface, .. } => surface == wanted,
                _ => false,
            })
        };
        let (menu_at, dock_at) = (place(&menu_surface), place(&dock_surface));
        assert!(
            menu_at.is_some() && dock_at.is_some(),
            "{menu_at:?} {dock_at:?}"
        );
        assert!(menu_at < dock_at, "the dock is in front of the X11 menu");

        // A click where the menu crosses the dock reaches the menu.
        let at = (
            f64::from(MENU.0 + 50),
            f64::from(SCREEN.1 - DOCK_HEIGHT / 2),
        );
        state.pointer_motion(at.into(), 10);
        state.pointer_button(BTN_LEFT, ButtonState::Pressed, 11);
        state.pointer_button(BTN_LEFT, ButtonState::Released, 12);
        let deadline = Instant::now() + STEP;
        let mut reached = false;
        while Instant::now() < deadline && !reached {
            event_loop
                .dispatch(Some(Duration::from_millis(5)), &mut state)
                .unwrap();
            state.refresh();
            reached = presses.try_recv().is_ok();
        }
        assert!(reached, "the press did not reach the X11 menu");

        x11_quit.send(()).unwrap();
        dock_quit.send(()).unwrap();
        // The threads end once their connection is not needed: the loop answers them meanwhile.
        for _ in 0..20 {
            event_loop
                .dispatch(Some(Duration::from_millis(5)), &mut state)
                .unwrap();
        }
        x11.join().unwrap();
        dock.join().unwrap();
    }

    type WlSurfaceServer = smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
}
