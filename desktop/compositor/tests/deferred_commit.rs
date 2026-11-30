//! A commit applied after its request was read (lot D-24j): with explicit synchronization
//! (`linux-drm-syncobj-v1`), a Vulkan client's commit waits until its GPU has drawn the buffer,
//! then is applied from another source of the loop. On the reference laptop (RADV), the login
//! screen showed for an instant, then stayed still until the mouse moved: the frame of the
//! commit was built when its request was read, before its buffer and its frame callback were
//! current, and nothing drew again once they were. QEMU offers no explicit synchronization and
//! never showed it.
//!
//! Without a card, the test holds the commit with a blocker of its own, as `syncobj.rs` does
//! with the acquire point, and plays the screen with the real session's `Pacing`: a frame when
//! the redraw epoch moved, the frame callbacks sent with it, then the vertical blank.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use std::{
        fs::{File, OpenOptions},
        os::{fd::AsFd, unix::net::UnixStream},
        sync::{
            Arc,
            atomic::{AtomicBool, AtomicUsize, Ordering},
        },
        time::Duration,
    };

    use compositor::{State, pacing::Pacing};
    use smithay::{
        output::Output,
        reexports::{calloop, wayland_server::Resource},
        wayland::{
            compositor::{self as server, Blocker, BlockerState, CompositorHandler as _},
            seat::WaylandFocus,
        },
    };
    use wayland_client::{
        Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
        protocol::{
            wl_buffer::WlBuffer,
            wl_callback::{self, WlCallback},
            wl_compositor::WlCompositor,
            wl_registry,
            wl_shm::{Format, WlShm},
            wl_shm_pool::WlShmPool,
            wl_surface::WlSurface,
        },
    };
    use wayland_protocols::xdg::shell::client::{
        xdg_surface::{self, XdgSurface},
        xdg_toplevel::{self, XdgToplevel},
        xdg_wm_base::{self, XdgWmBase},
    };

    #[derive(Default)]
    struct Seen {
        globals: Vec<(u32, String, u32)>,
        size: Option<(i32, i32)>,
        configured: bool,
        /// Frame callbacks received.
        done: usize,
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
                seen.done += 1;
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
                seen.configured = true;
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

    delegate_noop!(Seen: WlCompositor);
    delegate_noop!(Seen: ignore WlSurface);
    delegate_noop!(Seen: ignore WlShm);
    delegate_noop!(Seen: WlShmPool);
    delegate_noop!(Seen: ignore WlBuffer);

    /// Holds a commit until released, as an acquire point not signalled yet.
    struct Gpu(Arc<AtomicBool>);

    impl Blocker for Gpu {
        fn state(&self) -> BlockerState {
            match self.0.load(Ordering::SeqCst) {
                true => BlockerState::Released,
                false => BlockerState::Pending,
            }
        }
    }

    /// A screen of the real session, without the drawing: `udev.rs`'s cycle.
    struct Screen {
        output: Output,
        pacing: Pacing,
        frames: usize,
    }

    impl Screen {
        /// One vertical blank: a frame if one is due, its frame callbacks sent with it.
        fn blank(&mut self, state: &mut State) {
            let epoch = state.redraw_epoch();
            if self.pacing.wants_frame(epoch) {
                self.pacing.drawn(epoch, true, false);
                self.frames += 1;
                state.send_frames(&self.output);
            }
            self.pacing.presented();
        }
    }

    struct Harness {
        event_loop: calloop::EventLoop<'static, State>,
        state: State,
        conn: Connection,
        queue: EventQueue<Seen>,
        registry: wl_registry::WlRegistry,
        seen: Seen,
        screen: Screen,
        _files: Vec<File>,
    }

    impl Harness {
        /// The login screen's compositor and one screen, its client connected.
        fn start() -> Self {
            let event_loop = calloop::EventLoop::try_new().unwrap();
            let mut state = State::new(&event_loop).unwrap();
            state.enter_greeter_mode();
            let output = state.add_output((1366, 768).into(), 1.0);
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
                screen: Screen {
                    output,
                    pacing: Pacing::default(),
                    frames: 0,
                },
                _files: Vec::new(),
            };
            h.turn_until("the globals", |h| !h.seen.globals.is_empty());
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

        /// One turn of the loop and of the client, then a vertical blank of the screen.
        fn turn(&mut self) {
            let _ = self.conn.flush();
            self.event_loop
                .dispatch(Some(Duration::from_millis(2)), &mut self.state)
                .unwrap();
            self.state.refresh();
            self.screen.blank(&mut self.state);
            let _ = self.conn.flush();
            if let Some(guard) = self.queue.prepare_read() {
                let _ = guard.read();
            }
            let _ = self.queue.dispatch_pending(&mut self.seen);
        }

        fn turn_until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
            for _ in 0..500 {
                self.turn();
                if done(self) {
                    return;
                }
            }
            panic!("timed out waiting for: {what}");
        }

        fn turns(&mut self, count: usize) {
            for _ in 0..count {
                self.turn();
            }
        }

        /// The client's window, shown with its first buffer, and the screen at rest.
        fn show(&mut self) -> WlSurface {
            let qh = self.queue.handle();
            let surface = self.bind::<WlCompositor>().create_surface(&qh, ());
            let _toplevel = self
                .bind::<XdgWmBase>()
                .get_xdg_surface(&surface, &qh, ())
                .get_toplevel(&qh, ());
            surface.commit();
            self.turn_until("the first configure", |h| h.seen.configured);
            self.attach(&surface);
            surface.commit();
            self.turn_until("the window shown", |h| h.state.focused_window().is_some());
            self.turns(20);
            surface
        }

        /// A new buffer on `surface`, not committed yet.
        fn attach(&mut self, surface: &WlSurface) {
            let (w, h) = self.seen.size.unwrap();
            let qh = self.queue.handle();
            let file = shm_file((w * h * 4) as u64);
            let pool = self
                .bind::<WlShm>()
                .create_pool(file.as_fd(), w * h * 4, &qh, ());
            let buffer = pool.create_buffer(0, w, h, w * 4, Format::Argb8888, &qh, ());
            surface.attach(Some(&buffer), 0, 0);
            surface.damage_buffer(0, 0, w, h);
            self._files.push(file);
        }

        /// The next commits of the window wait for `released`, as a GPU's acquire point.
        fn hold_commits(&mut self, released: Arc<AtomicBool>) {
            let window = self.state.focused_window().unwrap();
            let surface = window.wl_surface().unwrap().into_owned();
            server::add_pre_commit_hook::<State, _>(&surface, move |_, _, surface| {
                if !released.load(Ordering::SeqCst) {
                    server::add_blocker(surface, Gpu(released.clone()));
                }
            });
        }

        /// The GPU is done: the commits waiting are applied, from a source of the loop of their
        /// own, as `syncobj.rs` does.
        fn release(&mut self, released: &AtomicBool) {
            released.store(true, Ordering::SeqCst);
            let window = self.state.focused_window().unwrap();
            let surface = window.wl_surface().unwrap().into_owned();
            let client = surface.client().unwrap();
            let (ping, source) = calloop::ping::make_ping().unwrap();
            self.event_loop
                .handle()
                .insert_source(source, move |_, _, state: &mut State| {
                    let dh = state.display_handle.clone();
                    state
                        .client_compositor_state(&client)
                        .blocker_cleared(state, &dh);
                })
                .unwrap();
            ping.ping();
        }
    }

    fn shm_file(size: u64) -> File {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("deferred-commit-{}-{n}", std::process::id());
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

    #[test]
    fn a_commit_applied_once_its_gpu_is_done_is_drawn_and_its_frame_callback_sent() {
        let mut h = Harness::start();
        let surface = h.show();
        // At rest: nothing drawn.
        let frames = h.screen.frames;
        h.turns(10);
        assert_eq!(h.screen.frames, frames, "the screen draws at rest");
        // The client draws its next image and waits for its frame callback; the GPU is not
        // done yet.
        let released = Arc::new(AtomicBool::new(false));
        h.hold_commits(released.clone());
        let qh = h.queue.handle();
        h.attach(&surface);
        let _callback = surface.frame(&qh, ());
        surface.commit();
        let done = h.seen.done;
        h.turns(10);
        assert_eq!(
            h.seen.done, done,
            "a frame callback before the GPU was done"
        );
        // The GPU is done: the commit is applied. A frame comes, and the callback with it,
        // with no other change (no input, no other client).
        let frames = h.screen.frames;
        h.release(&released);
        h.turn_until("the frame callback of the deferred commit", |h| {
            h.seen.done > done
        });
        assert!(h.screen.frames > frames);
    }

    #[test]
    fn a_client_that_asks_for_a_frame_without_drawing_gets_it() {
        let mut h = Harness::start();
        let surface = h.show();
        // `frame` then `commit`, no new buffer, nothing damaged: the frame is due anyway.
        let qh = h.queue.handle();
        let done = h.seen.done;
        let _callback = surface.frame(&qh, ());
        surface.commit();
        h.turn_until("the frame callback", |h| h.seen.done > done);
    }
}
