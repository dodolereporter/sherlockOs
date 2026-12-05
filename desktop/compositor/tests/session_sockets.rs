//! The private sockets of the session (lot A-30): the compositor of a real session opens its
//! Wayland socket with `State::listen`, in `XDG_RUNTIME_DIR`, and must open there, next to it,
//! the shell's socket, Sherlock's consent socket and Sherlock's windows socket. Before A-30 only
//! the tests' `listen_at` opened the last two: in the session, Sherlock found nobody to ask and
//! every action ended « unavailable », and the windows server found no compositor.
//!
//! `listen` reads `XDG_RUNTIME_DIR`, so the compositor's side runs in a process of its own (this
//! same test binary, run with `--ignored`) whose environment the test sets.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::Command;

    use compositor::State;
    use smithay::reexports::calloop::EventLoop;

    /// The compositor's side: started by the test below, never on its own (`A30_LISTEN` unset).
    #[test]
    #[ignore = "run by the_session_opens_the_consent_and_windows_sockets"]
    fn session_listen_child() {
        if std::env::var_os("A30_LISTEN").is_none() {
            return;
        }
        let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap());
        let event_loop = EventLoop::try_new().unwrap();
        let mut state = State::new(&event_loop).unwrap();
        let name = state.listen(&event_loop).unwrap();
        let wayland = dir.join(&name);
        // Where sherlockd looks for them (`CompositorWindow::of_session` and its neighbours).
        let mut missing = Vec::new();
        for suffix in ["-shell", "-consent", "-sherlock"] {
            let mut socket = name.clone();
            socket.push(suffix);
            if !dir.join(&socket).exists() {
                missing.push(socket);
            }
        }
        assert_eq!(
            compositor::consent::socket_path(&wayland),
            dir.join(format!("{}-consent", name.to_string_lossy()))
        );
        state.shutdown();
        assert!(missing.is_empty(), "not opened by listen: {missing:?}");
    }

    #[test]
    fn the_session_opens_the_consent_and_windows_sockets() {
        let dir = std::env::temp_dir().join(format!("compositor-a30-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let private = std::os::unix::fs::PermissionsExt::from_mode(0o700);
        std::fs::set_permissions(&dir, private).unwrap();
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::session_listen_child",
                "--ignored",
                "--test-threads=1",
            ])
            .env("A30_LISTEN", "1")
            .env("XDG_RUNTIME_DIR", &dir)
            .env_remove("WAYLAND_DISPLAY")
            .status()
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(status.success(), "the session's listen misses a socket");
    }
}
