//! The menus of the windows (xdg_popup) in front of the bar and the dock (lot D-24k): the
//! author's report, « le dock est devant le menu contextuel au clic droit d'Evidence ». The
//! anchored surfaces of the top layer used to be drawn before every window and its menus, and
//! to take the pointer first. Now a window's menu is drawn in front of the dock and takes the
//! click there, as on GNOME, KDE and macOS; the overlay layer stays in front of it.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use std::{
        fs::{File, OpenOptions},
        io::Write as _,
        os::{fd::AsFd, unix::net::UnixStream},
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };

    use compositor::{
        State,
        render::{Item, Scene},
        wallpaper,
    };
    use smithay::{
        backend::{
            egl::{EGLContext, EGLDevice, EGLDisplay},
            input::ButtonState,
            renderer::gles::GlesRenderer,
        },
        reexports::{calloop, wayland_server::Resource},
        utils::{Logical, Point, Rectangle},
    };
    use wayland_client::{
        Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
        protocol::{
            wl_buffer::WlBuffer,
            wl_compositor::WlCompositor,
            wl_pointer::{self, WlPointer},
            wl_registry,
            wl_seat::WlSeat,
            wl_shm::{Format, WlShm},
            wl_shm_pool::WlShmPool,
            wl_surface::WlSurface,
        },
    };
    use wayland_protocols::xdg::shell::client::{
        xdg_popup::{self, XdgPopup},
        xdg_positioner::{Anchor as PopupAnchor, ConstraintAdjustment, Gravity, XdgPositioner},
        xdg_surface::{self, XdgSurface},
        xdg_toplevel::{self, XdgToplevel},
        xdg_wm_base::{self, XdgWmBase},
    };
    use wayland_protocols_wlr::layer_shell::v1::client::{
        zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
        zwlr_layer_surface_v1::{self, Anchor, ZwlrLayerSurfaceV1},
    };

    const BTN_RIGHT: u32 = 0x111;
    const SCREEN: (i32, i32) = (1440, 900);
    const DOCK_HEIGHT: i32 = 76;
    // Plain colors of the test's own, to tell the surfaces apart on the capture.
    const DOCK_COLOR: [u8; 3] = [0xF4, 0xEB, 0xE3];
    const WINDOW_COLOR: [u8; 3] = [0x40, 0x60, 0x80];
    const MENU_COLOR: [u8; 3] = [0x16, 0x22, 0x38];

    #[derive(Default)]
    struct Seen {
        globals: Vec<(u32, String, u32)>,
        /// Configures received, by xdg_surface or layer surface.
        configures: usize,
        size: Option<(i32, i32)>,
        /// The protocol id of the surface the pointer is on.
        entered: Option<u32>,
        /// The surface the pointer was on at each press.
        pressed: Vec<Option<u32>>,
        /// The last place and size given to a menu, from its parent's geometry.
        popup: Option<(i32, i32, i32, i32)>,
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

    impl Dispatch<WlPointer, ()> for Seen {
        fn event(
            seen: &mut Self,
            _: &WlPointer,
            event: wl_pointer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_pointer::Event::Enter { surface, .. } => {
                    seen.entered = Some(surface.id().protocol_id());
                }
                wl_pointer::Event::Leave { .. } => seen.entered = None,
                wl_pointer::Event::Button {
                    state: wayland_client::WEnum::Value(wl_pointer::ButtonState::Pressed),
                    ..
                } => seen.pressed.push(seen.entered),
                _ => {}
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
                seen.configures += 1;
            }
        }
    }

    impl Dispatch<XdgToplevel, ()> for Seen {
        fn event(
            seen: &mut Self,
            _: &XdgToplevel,
            event: xdg_toplevel::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let xdg_toplevel::Event::Configure { width, height, .. } = event {
                seen.size = Some((width, height));
            }
        }
    }

    impl Dispatch<XdgPopup, ()> for Seen {
        fn event(
            seen: &mut Self,
            _: &XdgPopup,
            event: xdg_popup::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let xdg_popup::Event::Configure {
                x,
                y,
                width,
                height,
            } = event
            {
                seen.popup = Some((x, y, width, height));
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
                seen.configures += 1;
            }
        }
    }

    delegate_noop!(Seen: WlCompositor);
    delegate_noop!(Seen: ignore WlSurface);
    delegate_noop!(Seen: ignore WlSeat);
    delegate_noop!(Seen: ignore WlShm);
    delegate_noop!(Seen: WlShmPool);
    delegate_noop!(Seen: ignore WlBuffer);
    delegate_noop!(Seen: XdgPositioner);
    delegate_noop!(Seen: ZwlrLayerShellV1);

    struct Harness {
        event_loop: calloop::EventLoop<'static, State>,
        state: State,
        conn: Connection,
        queue: EventQueue<Seen>,
        registry: wl_registry::WlRegistry,
        seen: Seen,
        _files: Vec<File>,
    }

    impl Harness {
        /// One screen of the reference size, and a client that may anchor surfaces (it plays
        /// both Evidence and the dock).
        fn start() -> Self {
            let event_loop = calloop::EventLoop::try_new().unwrap();
            let mut state = State::new(&event_loop).unwrap();
            state.share_layer_shell();
            state.add_output(SCREEN.into(), 1.0);
            let (server_side, client_side) = UnixStream::pair().unwrap();
            state.insert_client(server_side);
            let conn = Connection::from_socket(client_side).unwrap();
            let queue = conn.new_event_queue();
            let registry = conn.display().get_registry(&queue.handle(), ());
            let mut h = Self {
                event_loop,
                state,
                conn,
                queue,
                registry,
                seen: Seen::default(),
                _files: Vec::new(),
            };
            h.run_until("the globals", |h| !h.seen.globals.is_empty());
            let _pointer = h.bind::<WlSeat>().get_pointer(&h.queue.handle(), ());
            h
        }

        fn bind<I: Proxy + 'static>(&self) -> I
        where
            Seen: Dispatch<I, ()>,
        {
            let name = I::interface().name;
            let (id, _, version) = self.seen.globals.iter().find(|g| g.1 == name).unwrap();
            self.registry.bind(
                *id,
                (*version).min(I::interface().version),
                &self.queue.handle(),
                (),
            )
        }

        fn run_until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
            for _ in 0..1000 {
                let _ = self.conn.flush();
                self.event_loop
                    .dispatch(Some(Duration::from_millis(2)), &mut self.state)
                    .unwrap();
                self.state.refresh();
                if let Some(guard) = self.queue.prepare_read() {
                    let _ = guard.read();
                }
                let _ = self.queue.dispatch_pending(&mut self.seen);
                if done(self) {
                    return;
                }
            }
            panic!("timed out waiting for: {what}");
        }

        fn settle(&mut self) {
            let mut turns = 0;
            self.run_until("nothing", |_| {
                turns += 1;
                turns > 30
            });
        }

        fn draw(&mut self, surface: &WlSurface, (w, h): (i32, i32), color: [u8; 3]) {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("window-menus-test-{}-{n}", std::process::id()));
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(true)
                .open(&path)
                .unwrap();
            std::fs::remove_file(&path).unwrap();
            // Argb8888 is stored blue, green, red, alpha.
            let [r, g, b] = color;
            let pixels: Vec<u8> = (0..w * h).flat_map(|_| [b, g, r, 255]).collect();
            (&file).write_all(&pixels).unwrap();
            let qh = self.queue.handle();
            let pool = self
                .bind::<WlShm>()
                .create_pool(file.as_fd(), w * h * 4, &qh, ());
            let buffer = pool.create_buffer(0, w, h, w * 4, Format::Argb8888, &qh, ());
            surface.attach(Some(&buffer), 0, 0);
            surface.damage_buffer(0, 0, w, h);
            surface.commit();
            self._files.push(file);
        }

        /// The dock: the top layer, along the bottom of the screen.
        fn dock(&mut self) -> WlSurface {
            let qh = self.queue.handle();
            let surface = self.bind::<WlCompositor>().create_surface(&qh, ());
            let dock = self.bind::<ZwlrLayerShellV1>().get_layer_surface(
                &surface,
                None,
                Layer::Top,
                "dock".into(),
                &qh,
                (),
            );
            dock.set_anchor(Anchor::Bottom | Anchor::Left | Anchor::Right);
            dock.set_size(0, DOCK_HEIGHT as u32);
            let before = self.seen.configures;
            surface.commit();
            self.run_until("the dock configure", |h| h.seen.configures > before);
            self.draw(&surface, (SCREEN.0, DOCK_HEIGHT), DOCK_COLOR);
            self.settle();
            surface
        }

        /// A window of 600 × 500 and its xdg_surface.
        fn window(&mut self) -> (WlSurface, XdgSurface) {
            self.window_sized((600, 500))
        }

        /// A window of `size` and its xdg_surface.
        fn window_sized(&mut self, size: (i32, i32)) -> (WlSurface, XdgSurface) {
            let qh = self.queue.handle();
            let surface = self.bind::<WlCompositor>().create_surface(&qh, ());
            let xdg = self.bind::<XdgWmBase>().get_xdg_surface(&surface, &qh, ());
            let _toplevel = xdg.get_toplevel(&qh, ());
            let before = self.seen.configures;
            surface.commit();
            self.run_until("the window configure", |h| h.seen.configures > before);
            self.draw(&surface, size, WINDOW_COLOR);
            self.run_until("the window shown", |h| h.state.focused_window().is_some());
            self.settle();
            (surface, xdg)
        }

        /// A context menu of the window, opened at the bottom of the window and reaching the
        /// bottom of the screen: across the dock.
        fn menu(&mut self, parent: &XdgSurface) -> WlSurface {
            let window = self.state.focused_window().unwrap();
            let area = self.state.space.element_geometry(&window).unwrap();
            let height = SCREEN.1 - (area.loc.y + area.size.h);
            assert!(
                height > DOCK_HEIGHT,
                "the window reaches the dock: {area:?}"
            );
            let qh = self.queue.handle();
            let wm_base = self.bind::<XdgWmBase>();
            let positioner = wm_base.create_positioner(&qh, ());
            positioner.set_size(240, height);
            positioner.set_anchor_rect(100, area.size.h - 1, 1, 1);
            positioner.set_anchor(PopupAnchor::BottomLeft);
            positioner.set_gravity(Gravity::BottomRight);
            let surface = self.bind::<WlCompositor>().create_surface(&qh, ());
            let xdg = wm_base.get_xdg_surface(&surface, &qh, ());
            let _popup = xdg.get_popup(Some(parent), &positioner, &qh, ());
            let before = self.seen.configures;
            surface.commit();
            self.run_until("the menu configure", |h| h.seen.configures > before);
            self.draw(&surface, (240, height), MENU_COLOR);
            self.settle();
            surface
        }

        /// A menu of 300 × 300 asked for at the bottom right corner of the window, going right
        /// and down, which the positioner allows to `adjust`: where the compositor places it,
        /// on the screen.
        fn corner_menu(
            &mut self,
            parent: &XdgSurface,
            adjust: ConstraintAdjustment,
        ) -> Rectangle<i32, Logical> {
            let window = self.state.focused_window().unwrap();
            let area = self.state.space.element_geometry(&window).unwrap();
            let qh = self.queue.handle();
            let wm_base = self.bind::<XdgWmBase>();
            let positioner = wm_base.create_positioner(&qh, ());
            positioner.set_size(300, 300);
            positioner.set_anchor_rect(area.size.w - 1, area.size.h - 1, 1, 1);
            positioner.set_anchor(PopupAnchor::BottomRight);
            positioner.set_gravity(Gravity::BottomRight);
            positioner.set_constraint_adjustment(adjust);
            let surface = self.bind::<WlCompositor>().create_surface(&qh, ());
            let xdg = wm_base.get_xdg_surface(&surface, &qh, ());
            let _popup = xdg.get_popup(Some(parent), &positioner, &qh, ());
            self.seen.popup = None;
            surface.commit();
            self.run_until("the menu configure", |h| h.seen.popup.is_some());
            let (x, y, w, h) = self.seen.popup.unwrap();
            Rectangle::new((area.loc.x + x, area.loc.y + y).into(), (w, h).into())
        }

        /// The screen as the session draws it, once the window has opened; `None` without a
        /// software EGL device, which the CI has.
        fn capture(&mut self) -> Option<compositor::capture::Image> {
            let Some(mut renderer) = software_renderer() else {
                assert!(
                    std::env::var_os("CI").is_none(),
                    "the CI has Mesa's EGL: its software device must be found"
                );
                return None;
            };
            // The menu fades in over `MENU_FADE` of the wall clock, from its first frame.
            std::thread::sleep(sherlock_ui::motion::MENU_FADE + Duration::from_millis(50));
            let scene = Scene::new(&mut renderer).unwrap();
            let mut textures = wallpaper::Textures::default();
            let (output, _) = self.state.views().into_iter().next().unwrap();
            let now = self.state.now() + Duration::from_secs(5);
            compositor::capture::screen_at(
                &scene,
                &mut renderer,
                &mut textures,
                &mut self.state,
                &output,
                now,
            )
        }

        /// The front-first order of what the screen draws, as the protocol ids of the
        /// surfaces.
        fn drawn(&self) -> Vec<u32> {
            let (output, view) = self.state.views().into_iter().next().unwrap();
            let now = self.state.now() + Duration::from_secs(5);
            let (items, _) =
                compositor::render::items(&self.state, (&output, &view), None, false, now);
            items
                .iter()
                .filter_map(|item| match item {
                    Item::Surface { surface, .. } | Item::Window { surface, .. } => {
                        Some(surface.id().protocol_id())
                    }
                    _ => None,
                })
                .collect()
        }
    }

    fn position(drawn: &[u32], surface: &WlSurface) -> usize {
        let id = surface.id().protocol_id();
        drawn
            .iter()
            .position(|d| *d == id)
            .unwrap_or_else(|| panic!("surface {id} not drawn: {drawn:?}"))
    }

    #[test]
    fn a_window_menu_over_the_dock_is_drawn_in_front_and_takes_the_click() {
        let mut h = Harness::start();
        let dock = h.dock();
        let (window, xdg) = h.window();
        let menu = h.menu(&xdg);
        // Drawn: the menu in front of the dock, the dock in front of the window.
        let drawn = h.drawn();
        assert!(
            position(&drawn, &menu) < position(&drawn, &dock),
            "the dock is in front of the menu: {drawn:?}"
        );
        assert!(position(&drawn, &dock) < position(&drawn, &window));
        // A click where the menu crosses the dock reaches the menu.
        let shown = h.state.focused_window().unwrap();
        let area = h.state.space.element_geometry(&shown).unwrap();
        let at: Point<f64, Logical> = (
            f64::from(area.loc.x + 220),
            f64::from(SCREEN.1 - DOCK_HEIGHT / 2),
        )
            .into();
        h.state.pointer_motion(at, 10);
        h.state.pointer_button(BTN_RIGHT, ButtonState::Pressed, 11);
        h.state.pointer_button(BTN_RIGHT, ButtonState::Released, 12);
        h.run_until("the press", |h| !h.seen.pressed.is_empty());
        assert_eq!(
            h.seen.pressed,
            vec![Some(menu.id().protocol_id())],
            "the press went to the dock ({}) or elsewhere",
            dock.id().protocol_id()
        );
        // Beside the menu, the dock still takes the pointer.
        let beside: Point<f64, Logical> = (5.0, f64::from(SCREEN.1 - 5)).into();
        assert!(
            !Rectangle::<f64, Logical>::new(
                (f64::from(area.loc.x + 100), 0.0).into(),
                (240.0, f64::from(SCREEN.1)).into()
            )
            .contains(beside)
        );
        h.state.pointer_motion(beside, 13);
        h.run_until("the dock under the pointer", |h| {
            h.seen.entered == Some(dock.id().protocol_id())
        });
        // Drawn by the GLES scene of the session, on Mesa's software device: the menu's color
        // where it crosses the dock, the dock's beside it, written for the review.
        let Some(image) = h.capture() else {
            return;
        };
        let dir = target_tmp().join("window-menus");
        std::fs::create_dir_all(&dir).unwrap();
        image::save_buffer(
            dir.join("menu-over-dock.png"),
            &image.rgba,
            image.width,
            image.height,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
        let pixel = |p: Point<f64, Logical>| {
            let i = ((p.y as u32 * image.width + p.x as u32) * 4) as usize;
            [image.rgba[i], image.rgba[i + 1], image.rgba[i + 2]]
        };
        // Within the rounding of the renderer.
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
        assert!(
            near(pixel(at), MENU_COLOR),
            "the menu is not drawn over the dock: {:?}",
            pixel(at)
        );
        assert!(near(pixel(beside), DOCK_COLOR), "{:?}", pixel(beside));
    }

    /// `target/tmp` of the workspace, where the tests write what is to be looked at.
    fn target_tmp() -> std::path::PathBuf {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        std::env::var_os("CARGO_TARGET_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| manifest.join("../../target"))
            .join("tmp")
    }

    /// A renderer on Mesa's software device, if there is one; the CI has one.
    fn software_renderer() -> Option<GlesRenderer> {
        let software = |d: &EGLDevice| {
            d.extensions()
                .iter()
                .any(|e| e == "EGL_MESA_device_software")
        };
        let device = EGLDevice::enumerate().ok()?.find(software)?;
        // SAFETY: nothing else in this test creates EGL displays, so none of them can be
        // terminated behind smithay's back.
        let display = unsafe { EGLDisplay::new(device) }.ok()?;
        let context = EGLContext::new(&display).ok()?;
        // SAFETY: the context was just created and is used by this thread only.
        unsafe { GlesRenderer::new(context) }.ok()
    }

    #[test]
    fn a_window_menu_near_the_bottom_right_corner_stays_on_the_screen() {
        let screen: Rectangle<i32, Logical> = Rectangle::from_size(SCREEN.into());
        let both = |x, y| x | y;
        for (adjust, how) in [
            (
                both(ConstraintAdjustment::FlipX, ConstraintAdjustment::FlipY),
                "flipped",
            ),
            (
                both(ConstraintAdjustment::SlideX, ConstraintAdjustment::SlideY),
                "slid",
            ),
        ] {
            let mut h = Harness::start();
            let (_, xdg) = h.window_sized((1300, 800));
            let window = h.state.focused_window().unwrap();
            let area = h.state.space.element_geometry(&window).unwrap();
            // Asked for, it would leave the screen on the right and at the bottom.
            assert!(area.loc.x + area.size.w + 300 > SCREEN.0, "{area:?}");
            assert!(area.loc.y + area.size.h + 300 > SCREEN.1, "{area:?}");
            let menu = h.corner_menu(&xdg, adjust);
            assert_eq!(menu.size, (300, 300).into(), "{how}");
            assert!(
                screen.contains_rect(menu),
                "{how}: {menu:?} leaves the screen"
            );
            let corner = area.loc + area.size;
            match how {
                // On the other side of the corner: above it and on its left.
                "flipped" => assert_eq!(
                    menu.loc + menu.size,
                    corner - Point::<i32, Logical>::from((1, 1))
                ),
                // Pushed against the edges of the screen.
                _ => assert_eq!(menu.loc + menu.size, screen.size.to_point()),
            }
        }
        // A menu that allows nothing stays where it asked, as the protocol wants.
        let mut h = Harness::start();
        let (_, xdg) = h.window_sized((1300, 800));
        let menu = h.corner_menu(&xdg, ConstraintAdjustment::empty());
        assert!(!screen.contains_rect(menu), "{menu:?}");
    }
}
