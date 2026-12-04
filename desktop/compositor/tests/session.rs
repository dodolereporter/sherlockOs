//! The start script of the real session (lot D-35b), run with fake programs: a fake compositor
//! that records what it is given and launches the shell part as the real one does, fake shell
//! programs, a fake keyring and polkit agent, and a fake `dbus-update-activation-environment`.
//! Everything runs under `env -i`, with a home and XDG folders of the test's own, and a `PATH`
//! that holds only the fakes and links to the few system tools the script needs: no real
//! service, bus, keyring or agent of the machine is ever reached.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/session/sherlockos-session");

    /// The system tools the script uses, linked into the test's `PATH`.
    const TOOLS: [&str; 13] = [
        "sh", "dirname", "readlink", "mkdir", "mv", "awk", "date", "wc", "cat", "sleep", "env",
        "kill", "rm",
    ];

    struct Session {
        dir: PathBuf,
    }

    fn write(path: &Path, body: &str) {
        std::fs::write(path, body).unwrap();
        let status = Command::new("chmod").arg("+x").arg(path).status().unwrap();
        assert!(status.success());
    }

    impl Session {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("session-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            for sub in ["bin", "path", "home", "run", "out"] {
                std::fs::create_dir_all(dir.join(sub)).unwrap();
            }
            let o = dir.join("out");
            let o = o.display();
            // The compositor records its arguments and environment, then runs the shell part
            // with a display, long enough for the shell programs to start.
            write(
                &dir.join("bin/compositor"),
                &format!(
                    "#!/bin/sh\necho \"$@\" > '{o}/args'\nenv > '{o}/env'\n\
                     [ \"$1\" = --xwayland ] && shift && export DISPLAY=:9\n\
                     WAYLAND_DISPLAY=wayland-test \"$@\" &\nsleep 2\n"
                ),
            );
            for program in ["bar", "dock", "notifications", "sherlockos-autostart"] {
                write(
                    &dir.join("bin").join(program),
                    &format!("#!/bin/sh\necho > '{o}/{program}'\nsleep 3\n"),
                );
            }
            let path = dir.join("path");
            for tool in TOOLS {
                let found = Command::new("sh")
                    .args(["-c", &format!("command -v {tool}")])
                    .output()
                    .unwrap();
                let found = String::from_utf8(found.stdout).unwrap();
                if found.trim().starts_with('/') {
                    std::os::unix::fs::symlink(found.trim(), path.join(tool)).unwrap();
                }
            }
            write(
                &path.join("dbus-update-activation-environment"),
                &format!("#!/bin/sh\necho \"$@\" > '{o}/activation'\n"),
            );
            Self { dir }
        }

        /// A fake program in the test's `PATH`.
        fn fake(&self, name: &str, body: &str) {
            write(&self.dir.join("path").join(name), body);
        }

        /// Runs the script with `vars`, and returns its log.
        fn run(&self, vars: &[(&str, String)]) -> String {
            let (status, log) = self.run_status(vars);
            assert!(status.success(), "{status}");
            log
        }

        /// Runs the script with `vars`, and returns how it ended and its log.
        fn run_status(&self, vars: &[(&str, String)]) -> (std::process::ExitStatus, String) {
            self.run_status_with(&[], vars)
        }

        /// The same, with `args` given to the script.
        fn run_status_with(
            &self,
            args: &[&str],
            vars: &[(&str, String)],
        ) -> (std::process::ExitStatus, String) {
            let d = &self.dir;
            let mut command = Command::new("env");
            command
                .arg("-i")
                .arg(format!("PATH={}", d.join("path").display()))
                .arg(format!("HOME={}", d.join("home").display()))
                .arg(format!("XDG_RUNTIME_DIR={}", d.join("run").display()))
                .arg(format!("SHERLOCKOS_BIN={}", d.join("bin").display()))
                .arg(format!("SHERLOCKOS_DATA={}", d.join("data").display()))
                .arg("SHERLOCKOS_SESSION_BUS=shared");
            for (key, value) in vars {
                command.arg(format!("{key}={value}"));
            }
            let status = command.arg("sh").arg(SCRIPT).args(args).status().unwrap();
            let log = d.join("home/.local/state/sherlockos/session.log");
            (status, std::fs::read_to_string(log).unwrap_or_default())
        }

        fn out(&self, name: &str) -> String {
            std::fs::read_to_string(self.dir.join("out").join(name)).unwrap_or_default()
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn the_session_starts_xwayland_its_keyring_and_its_polkit_agent() {
        let s = Session::new("full");
        let o = s.dir.join("out");
        s.fake(
            "gnome-keyring-daemon",
            &format!(
                "#!/bin/sh\necho \"$@\" > '{}/keyring'\n\
                 echo GNOME_KEYRING_CONTROL=/run/test/keyring\n",
                o.display()
            ),
        );
        let agent = s.dir.join("agent");
        write(
            &agent,
            &format!("#!/bin/sh\necho > '{}/agent'\nsleep 3\n", o.display()),
        );
        let agents = format!(
            "/nowhere/polkit-kde-authentication-agent-1 {}",
            agent.display()
        );
        // The portals started before the session are started again with its environment
        // (lot D-28f), and the document portal is started (lot E-19): fakes that record
        // every call they get.
        for tool in ["pkill", "systemctl"] {
            s.fake(
                tool,
                &format!("#!/bin/sh\necho \"$@\" >> '{}/{tool}'\n", o.display()),
            );
        }
        let log = s.run(&[("SHERLOCKOS_POLKIT_AGENTS", agents)]);
        assert!(s.out("pkill").contains("-x"), "{log}");
        assert!(s.out("pkill").contains("sherlock-portal"), "{log}");
        let restarted = s.out("systemctl");
        assert_eq!(
            restarted.lines().collect::<Vec<_>>(),
            [
                "--user try-restart xdg-desktop-portal.service",
                "--user start xdg-document-portal.service"
            ]
        );
        assert_eq!(s.out("args").split_whitespace().next(), Some("--xwayland"));
        assert_eq!(s.out("keyring").trim(), "--start --components=secrets");
        let env = s.out("env");
        // The programs' folder is given, not added to the PATH (lot Q-39).
        let (bin, path) = (s.dir.join("bin"), s.dir.join("path"));
        assert!(
            env.lines()
                .any(|l| l == format!("SHERLOCKOS_BIN={}", bin.display())),
            "{env}"
        );
        assert!(
            env.lines().any(|l| l == format!("PATH={}", path.display())),
            "{env}"
        );
        assert!(
            env.contains("GNOME_KEYRING_CONTROL=/run/test/keyring"),
            "{env}"
        );
        assert!(log.contains("keyring: gnome-keyring-daemon"), "{log}");
        let started = format!("polkit agent: {}", agent.display());
        assert!(log.contains(&started), "{log}");
        assert!(o.join("agent").exists(), "{log}");
        assert!(o.join("bar").exists(), "{log}");
        assert!(o.join("sherlockos-autostart").exists(), "{log}");
        // The portals learn the name of the session and where its setting is.
        let activation = s.out("activation");
        assert!(activation.starts_with("--systemd "), "{activation}");
        for var in ["WAYLAND_DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_DATA_DIRS"] {
            assert!(activation.contains(var), "{activation}");
        }
        assert!(env.contains("XDG_CURRENT_DESKTOP=SherlockOS"), "{env}");
        let data = format!("XDG_DATA_DIRS={}:", s.dir.join("data").display());
        assert!(env.contains(&data), "{env}");
    }

    /// The proxy of the old X11 tray (lot D-45b): started with XWayland's display when it is
    /// installed, left out when it is not, or when `SHERLOCKOS_XEMBED=0`.
    /// Lot I-07: the language and the regional formats Control Room wrote reach the programs
    /// of the session; a line a shell would read as more than a word, or another variable,
    /// does not.
    #[test]
    fn the_session_takes_its_language_and_formats_from_locale_conf() {
        let s = Session::new("locale");
        let config = s.dir.join("home/.config");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(
            config.join("locale.conf"),
            "LANG=en_US.UTF-8\nLANGUAGE=en:fr\nLC_TIME=fr_FR.UTF-8\n\
             LC_NUMERIC=$(touch pwned)\nPATH=/nowhere\n# a comment\n",
        )
        .unwrap();
        s.run(&[]);
        let env = s.out("env");
        for line in ["LANG=en_US.UTF-8", "LANGUAGE=en:fr", "LC_TIME=fr_FR.UTF-8"] {
            assert!(env.lines().any(|l| l == line), "{line} missing:\n{env}");
        }
        assert!(!env.lines().any(|l| l.starts_with("LC_NUMERIC=")), "{env}");
        assert!(!env.lines().any(|l| l == "PATH=/nowhere"), "{env}");
        assert!(!s.dir.join("pwned").exists() && !s.dir.join("home/pwned").exists());
    }

    #[test]
    fn the_x11_tray_proxy_starts_when_it_is_installed() {
        let s = Session::new("xembed");
        let o = s.dir.join("out");
        s.fake(
            "xembedsniproxy",
            &format!(
                "#!/bin/sh\necho \"$DISPLAY\" > '{}/xembed'\nsleep 3\n",
                o.display()
            ),
        );
        let log = s.run(&[]);
        assert!(log.contains("X11 tray icons: "), "{log}");
        assert_eq!(s.out("xembed").trim(), ":9", "{log}");

        let off = Session::new("xembed-off");
        off.fake(
            "xembedsniproxy",
            &format!(
                "#!/bin/sh\necho > '{}/xembed'\n",
                off.dir.join("out").display()
            ),
        );
        let log = off.run(&[("SHERLOCKOS_XEMBED", String::from("0"))]);
        assert!(!log.contains("X11 tray icons"), "{log}");
        assert!(!off.dir.join("out/xembed").exists(), "{log}");

        // Not installed: nothing said, the shell starts.
        let none = Session::new("xembed-none");
        let log = none.run(&[]);
        assert!(!log.contains("X11 tray icons"), "{log}");
        assert!(none.dir.join("out/bar").exists(), "{log}");
    }

    /// Lot A-28h: the conversations' service of Sherlock starts with the session, when it is
    /// installed.
    #[test]
    fn the_conversations_service_starts_with_the_session() {
        let s = Session::new("conversations");
        let o = s.dir.join("out");
        write(
            &s.dir.join("bin/sherlock-conversations"),
            &format!(
                "#!/bin/sh\necho \"$@\" > '{}/conversations'\nsleep 3\n",
                o.display()
            ),
        );
        let log = s.run(&[]);
        assert_eq!(s.out("conversations").trim(), "--serve", "{log}");
    }

    #[test]
    fn without_agent_nor_keyring_the_session_says_so_and_goes_on() {
        let s = Session::new("bare");
        let log = s.run(&[
            (
                "SHERLOCKOS_POLKIT_AGENTS",
                String::from("/nowhere/agent absent-agent"),
            ),
            ("SHERLOCKOS_XWAYLAND", String::from("0")),
            ("SHERLOCKOS_AUTOSTART", String::from("0")),
            // No PAM service for the lock screen (lot D-25a).
            ("SHERLOCKOS_PAM_DIR", String::from("/nowhere/pam.d")),
        ]);
        assert!(log.contains("warning: no polkit agent installed"), "{log}");
        assert!(
            log.contains("warning: /nowhere/pam.d/sherlockos-lock is missing"),
            "{log}"
        );
        assert!(log.contains("keyring: none"), "{log}");
        assert!(!s.out("args").contains("--xwayland"), "{}", s.out("args"));
        assert!(s.dir.join("out/bar").exists(), "{log}");
        assert!(!s.dir.join("out/sherlockos-autostart").exists(), "{log}");
    }

    /// Lot J-23 (ADR 0062): `--game` starts our Games interface and nothing of the desktop; the
    /// programs learn the mode.
    #[test]
    fn the_game_mode_starts_only_the_games_interface() {
        let s = Session::new("game");
        let o = s.dir.join("out");
        write(
            &s.dir.join("bin/sherlockos-games"),
            &format!(
                "#!/bin/sh\necho \"$@\" > '{}/games'\nsleep 3\n",
                o.display()
            ),
        );
        let (status, log) = s.run_status_with(&["--game"], &[]);
        assert!(status.success(), "{log}");
        assert_eq!(s.out("games").trim(), "--session", "{log}");
        for program in ["bar", "dock", "notifications", "sherlockos-autostart"] {
            assert!(
                !s.dir.join("out").join(program).exists(),
                "{program}: {log}"
            );
        }
        let env = s.out("env");
        assert!(env.lines().any(|l| l == "SHERLOCKOS_MODE=game"), "{env}");
        assert!(log.contains("mode: game"), "{log}");
    }

    /// Without `sherlockos-games`, the game mode falls back on the desktop, and says so.
    #[test]
    fn the_game_mode_without_the_games_interface_falls_back_on_the_desktop() {
        let s = Session::new("game-missing");
        let (status, log) = s.run_status_with(&["--game"], &[]);
        assert!(status.success(), "{log}");
        assert!(log.contains("sherlockos-games is not installed"), "{log}");
        assert!(s.dir.join("out/bar").exists(), "{log}");
        assert!(s.out("env").lines().any(|l| l == "SHERLOCKOS_MODE=desktop"));
    }

    /// `sherlockos-mode` leaves the mode asked for in the next-mode file; the compositor stops;
    /// the script starts it again in that mode, once, and the session ends after it.
    #[test]
    fn a_requested_mode_restarts_the_compositor_in_that_mode() {
        let s = Session::new("switch");
        let o = s.dir.join("out");
        write(
            &s.dir.join("bin/sherlockos-games"),
            &format!("#!/bin/sh\necho > '{}/games'\nsleep 3\n", o.display()),
        );
        // The first run asks for the game mode and stops; the next ones only count themselves.
        write(
            &s.dir.join("bin/compositor"),
            &format!(
                "#!/bin/sh\necho \"$SHERLOCKOS_MODE\" >> '{o}/modes'\n\
                 [ \"$(wc -l < '{o}/modes')\" -eq 1 ] && echo game > \"$SHERLOCKOS_NEXT_MODE\"\n\
                 exit 0\n",
                o = o.display()
            ),
        );
        let (status, log) = s.run_status_with(&[], &[("SHERLOCKOS_XWAYLAND", String::from("0"))]);
        assert!(status.success(), "{log}");
        assert_eq!(s.out("modes"), "desktop\ngame\n", "{log}");
        assert!(log.contains("switching to the game mode"), "{log}");
        assert!(!s.dir.join("run/sherlockos-next-mode").exists());

        // A file that holds anything else ends the session, as without it.
        let bad = Session::new("switch-bad");
        write(
            &bad.dir.join("bin/compositor"),
            &format!(
                "#!/bin/sh\necho x >> '{o}/modes'\necho nonsense > \"$SHERLOCKOS_NEXT_MODE\"\n",
                o = bad.dir.join("out").display()
            ),
        );
        let (status, log) = bad.run_status_with(&[], &[("SHERLOCKOS_XWAYLAND", String::from("0"))]);
        assert!(status.success(), "{log}");
        assert_eq!(bad.out("modes"), "x\n", "{log}");
        assert!(!bad.dir.join("run/sherlockos-next-mode").exists());
    }

    /// The mode script: validates its argument, refuses while locked, writes the file whole.
    #[test]
    fn the_mode_script_writes_the_request_and_refuses_while_locked() {
        const MODE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/session/sherlockos-mode");
        let s = Session::new("mode-script");
        write(&s.dir.join("bin/sherlockos-games"), "#!/bin/sh\n");
        let next = s.dir.join("run/sherlockos-next-mode");
        let mark = s.dir.join("run/sherlockos-locked");
        let run = |args: &[&str], extra: &[String]| {
            Command::new("env")
                .arg("-i")
                .arg(format!("PATH={}", s.dir.join("path").display()))
                .arg(format!("SHERLOCKOS_BIN={}", s.dir.join("bin").display()))
                .arg(format!("XDG_RUNTIME_DIR={}", s.dir.join("run").display()))
                .args(extra)
                .arg("sh")
                .arg(MODE)
                .args(args)
                .output()
                .unwrap()
        };
        let session = [format!("SHERLOCKOS_NEXT_MODE={}", next.display())];
        assert_eq!(run(&["--current"], &[]).stdout, b"desktop\n");
        let game = [String::from("SHERLOCKOS_MODE=game")];
        assert_eq!(run(&["--current"], &game).stdout, b"game\n");
        // A wrong word, no word, or outside a session: nothing is written.
        assert!(!run(&["sleep"], &session).status.success());
        assert!(!run(&[], &session).status.success());
        assert!(!run(&["game"], &[]).status.success());
        assert!(!next.exists());
        // Already in that mode: nothing to restart.
        assert!(run(&["desktop"], &session).status.success());
        assert!(!next.exists());
        assert!(run(&["game"], &session).status.success());
        assert_eq!(std::fs::read_to_string(&next).unwrap(), "game\n");
        // Locked: refused, the file stays as it was.
        std::fs::remove_file(&next).unwrap();
        std::fs::write(&mark, "").unwrap();
        assert!(!run(&["game"], &session).status.success());
        assert!(!next.exists());
        std::fs::remove_file(&mark).unwrap();
        // The game mode not installed: refused.
        std::fs::remove_file(s.dir.join("bin/sherlockos-games")).unwrap();
        assert!(!run(&["game"], &session).status.success());
        assert!(!next.exists());
    }

    /// The compositor stops while locked (lot D-25j): the logind session ends, instead of the
    /// console it was started from coming back. Unlocked, the session just ends.
    #[test]
    fn a_compositor_that_stops_while_locked_ends_the_logind_session() {
        let s = Session::new("locked");
        let o = s.dir.join("out");
        s.fake(
            "loginctl",
            &format!(
                "#!/bin/sh\n[ \"$1\" = terminate-session ] && echo \"$@\" >> '{}/loginctl'\nexit 0\n",
                o.display()
            ),
        );
        // A compositor that locks, then stops (or crashes) without unlocking.
        write(
            &s.dir.join("bin/compositor"),
            "#!/bin/sh\n: > \"$SHERLOCKOS_LOCK_MARK\"\nexit 0\n",
        );
        let vars = [
            ("XDG_SESSION_ID", String::from("7")),
            ("SHERLOCKOS_XWAYLAND", String::from("0")),
        ];
        let (status, log) = s.run_status(&vars);
        assert!(!status.success());
        assert_eq!(s.out("loginctl").trim(), "terminate-session 7", "{log}");
        assert!(log.contains("stopped while locked"), "{log}");
        assert!(!s.dir.join("run/sherlockos-locked").exists());

        // A mark left by a crash before is not taken for a lock: the compositor that locks and
        // unlocks leaves the session to end by itself.
        std::fs::remove_file(o.join("loginctl")).unwrap();
        std::fs::write(s.dir.join("run/sherlockos-locked"), "").unwrap();
        write(
            &s.dir.join("bin/compositor"),
            "#!/bin/sh\n: > \"$SHERLOCKOS_LOCK_MARK\"\nrm \"$SHERLOCKOS_LOCK_MARK\"\n",
        );
        let log = s.run(&vars);
        assert!(!o.join("loginctl").exists(), "{log}");
    }
}
