//! « Changer d'utilisateur » (ADR 0056, lot D-24m) against a fake logind and a fake systemd, on
//! a private bus started by the test (its own `dbus-daemon`, never the machine's): the sessions
//! read with their consoles, the session that asks locked, the first free console started, a
//! login screen already waiting shown instead, no room with five sessions, a refusal of polkit
//! reported; and `sherlockos-switch-user` itself, its exit codes.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::sync::{Arc, Mutex};

    use system_services::Problem;
    use system_services::seats::{self, Choice, Class, Seats};
    use zbus::zvariant::OwnedObjectPath;

    /// What the fakes were asked, in order.
    type Calls = Arc<Mutex<Vec<String>>>;

    /// A session of the fake logind: id, user, console, class, state.
    #[derive(Clone)]
    struct Fake {
        id: &'static str,
        user: &'static str,
        console: u32,
        class: &'static str,
        state: &'static str,
    }

    const fn fake(id: &'static str, user: &'static str, console: u32, class: &'static str) -> Fake {
        Fake {
            id,
            user,
            console,
            class,
            state: "online",
        }
    }

    fn session_path(id: &str) -> OwnedObjectPath {
        format!("/org/freedesktop/login1/session/_{id}")
            .try_into()
            .unwrap()
    }

    struct Manager {
        sessions: Vec<Fake>,
        calls: Calls,
    }

    #[zbus::interface(name = "org.freedesktop.login1.Manager")]
    impl Manager {
        fn list_sessions(&self) -> Vec<(String, u32, String, String, OwnedObjectPath)> {
            self.sessions
                .iter()
                .map(|s| {
                    let seat = if s.console > 0 { "seat0" } else { "" };
                    (
                        s.id.into(),
                        1000,
                        s.user.into(),
                        seat.into(),
                        session_path(s.id),
                    )
                })
                .collect()
        }

        #[zbus(name = "GetSessionByPID")]
        fn get_session_by_pid(&self, _pid: u32) -> OwnedObjectPath {
            session_path(self.sessions[0].id)
        }

        fn activate_session(&self, id: String) {
            self.calls.lock().unwrap().push(format!("activate {id}"));
        }
    }

    struct Session {
        fake: Fake,
        calls: Calls,
    }

    #[zbus::interface(name = "org.freedesktop.login1.Session")]
    impl Session {
        #[zbus(property, name = "VTNr")]
        fn vt_nr(&self) -> u32 {
            self.fake.console
        }

        #[zbus(property)]
        fn class(&self) -> String {
            self.fake.class.into()
        }

        #[zbus(property)]
        fn state(&self) -> String {
            self.fake.state.into()
        }

        #[zbus(property)]
        fn active(&self) -> bool {
            self.fake.console == 1
        }

        fn lock(&self) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("lock {}", self.fake.id));
        }
    }

    struct Seat(Calls);

    #[zbus::interface(name = "org.freedesktop.login1.Seat")]
    impl Seat {
        fn switch_to(&self, console: u32) {
            self.0.lock().unwrap().push(format!("chvt {console}"));
        }
    }

    struct Systemd {
        running: Vec<u32>,
        refuse: bool,
        calls: Calls,
    }

    impl Systemd {
        fn job(&self, verb: &str, unit: &str) -> zbus::fdo::Result<OwnedObjectPath> {
            if self.refuse {
                return Err(zbus::fdo::Error::AccessDenied("polkit says no".into()));
            }
            self.calls.lock().unwrap().push(format!("{verb} {unit}"));
            Ok("/org/freedesktop/systemd1/job/1".try_into().unwrap())
        }
    }

    #[zbus::interface(name = "org.freedesktop.systemd1.Manager")]
    impl Systemd {
        fn get_unit(&self, name: String) -> zbus::fdo::Result<OwnedObjectPath> {
            self.running
                .iter()
                .find(|&&c| seats::unit(c) == name)
                .map(|c| {
                    format!("/org/freedesktop/systemd1/unit/_{c}")
                        .try_into()
                        .unwrap()
                })
                .ok_or_else(|| zbus::fdo::Error::Failed(format!("Unit {name} not loaded.")))
        }

        fn start_unit(&self, name: String, mode: String) -> zbus::fdo::Result<OwnedObjectPath> {
            assert_eq!(mode, "replace");
            self.job("start", &name)
        }

        fn stop_unit(&self, name: String, mode: String) -> zbus::fdo::Result<OwnedObjectPath> {
            assert_eq!(mode, "replace");
            self.job("stop", &name)
        }
    }

    struct Unit;

    #[zbus::interface(name = "org.freedesktop.systemd1.Unit")]
    impl Unit {
        #[zbus(property)]
        fn active_state(&self) -> String {
            "active".into()
        }
    }

    /// A private bus with the fakes on it, killed on drop.
    struct Bus {
        daemon: Child,
        address: String,
        dir: PathBuf,
        calls: Calls,
        _services: Vec<zbus::blocking::Connection>,
    }

    impl Bus {
        fn start(name: &str, sessions: &[Fake], running: &[u32], refuse: bool) -> Self {
            let dir =
                std::env::temp_dir().join(format!("greeter-switch-{name}-{}", std::process::id()));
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
            let mut daemon = Command::new("dbus-daemon")
                .arg(format!("--config-file={}", config.display()))
                .args(["--nofork", "--print-address"])
                .stdout(Stdio::piped())
                .spawn()
                .expect("dbus-daemon (package dbus-daemon) is needed by these tests");
            let mut address = String::new();
            BufReader::new(daemon.stdout.take().unwrap())
                .read_line(&mut address)
                .unwrap();
            let address = address.trim().to_owned();
            let calls = Calls::default();
            let mut logind = zbus::blocking::connection::Builder::address(address.as_str())
                .unwrap()
                .serve_at(
                    "/org/freedesktop/login1",
                    Manager {
                        sessions: sessions.to_vec(),
                        calls: calls.clone(),
                    },
                )
                .unwrap()
                .serve_at("/org/freedesktop/login1/seat/seat0", Seat(calls.clone()))
                .unwrap();
            for session in sessions {
                let object = Session {
                    fake: session.clone(),
                    calls: calls.clone(),
                };
                logind = logind.serve_at(session_path(session.id), object).unwrap();
            }
            let logind = logind
                .name("org.freedesktop.login1")
                .unwrap()
                .build()
                .unwrap();
            let mut systemd = zbus::blocking::connection::Builder::address(address.as_str())
                .unwrap()
                .serve_at(
                    "/org/freedesktop/systemd1",
                    Systemd {
                        running: running.to_vec(),
                        refuse,
                        calls: calls.clone(),
                    },
                )
                .unwrap();
            for console in running {
                systemd = systemd
                    .serve_at(format!("/org/freedesktop/systemd1/unit/_{console}"), Unit)
                    .unwrap();
            }
            let systemd = systemd
                .name("org.freedesktop.systemd1")
                .unwrap()
                .build()
                .unwrap();
            Self {
                daemon,
                address,
                dir,
                calls,
                _services: vec![logind, systemd],
            }
        }

        fn seats(&self) -> Seats {
            let bus = zbus::blocking::connection::Builder::address(self.address.as_str())
                .unwrap()
                .build()
                .unwrap();
            Seats::on(bus)
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }

        /// `sherlockos-switch-user` run against this bus: its exit code.
        fn run_program(&self) -> Option<i32> {
            Command::new(env!("CARGO_BIN_EXE_sherlockos-switch-user"))
                .env("DBUS_SYSTEM_BUS_ADDRESS", &self.address)
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .code()
        }
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    const FIRST: Fake = fake("2", "alice", 1, "user");

    #[test]
    fn the_sessions_are_read_with_their_console_and_class() {
        let manager = Fake {
            state: "closing",
            ..fake("5", "bob", 0, "manager")
        };
        let bus = Bus::start(
            "read",
            &[FIRST, fake("3", "greeter", 8, "greeter"), manager],
            &[],
            false,
        );
        let sessions = bus.seats().sessions().unwrap();
        assert_eq!(sessions.len(), 3);
        assert_eq!(
            (
                sessions[0].user.as_str(),
                sessions[0].console,
                sessions[0].class,
                sessions[0].active
            ),
            ("alice", 1, Class::User, true)
        );
        assert!(sessions[0].is_open_user());
        assert_eq!(
            (sessions[1].console, sessions[1].class),
            (8, Class::Greeter)
        );
        assert_eq!(
            (sessions[2].class, sessions[2].closing),
            (Class::Other, true)
        );
    }

    #[test]
    fn switching_locks_the_session_and_starts_the_first_free_console() {
        let bus = Bus::start("first", &[FIRST, fake("4", "bob", 8, "user")], &[], false);
        let choice = bus.seats().switch_user().unwrap();
        assert_eq!(choice, Some(Choice::Start(9)));
        assert_eq!(
            bus.calls(),
            ["lock 2", "start sherlockos-greetd@9.service"],
            "locked first, then the unit of console 9 started; greetd shows its console itself"
        );
    }

    #[test]
    fn a_login_screen_already_waiting_is_shown() {
        let waiting = [FIRST, fake("6", "greeter", 10, "greeter")];
        let bus = Bus::start("waiting", &waiting, &[10], false);
        assert_eq!(bus.seats().switch_user().unwrap(), Some(Choice::Show(10)));
        assert_eq!(
            bus.calls(),
            ["lock 2", "start sherlockos-greetd@10.service", "chvt 10"]
        );
        // Its unit running, its login screen not there yet: the same.
        let starting = Bus::start("starting", &[FIRST], &[11], false);
        assert_eq!(
            starting.seats().switch_user().unwrap(),
            Some(Choice::Show(11))
        );
        assert!(starting.calls().contains(&"chvt 11".to_owned()));
    }

    #[test]
    fn five_more_sessions_leave_no_room_and_nothing_starts() {
        let full = [
            FIRST,
            fake("10", "u8", 8, "user"),
            fake("11", "u9", 9, "user"),
            fake("12", "u10", 10, "user"),
            fake("13", "u11", 11, "user"),
            fake("14", "u12", 12, "user"),
        ];
        let bus = Bus::start("full", &full, &[], false);
        assert_eq!(bus.seats().switch_user().unwrap(), None);
        assert_eq!(bus.calls(), ["lock 2"]);
        // The program says so with its own exit code.
        assert_eq!(bus.run_program(), Some(i32::from(seats::NO_ROOM)));
    }

    #[test]
    fn a_refusal_of_polkit_is_reported() {
        let bus = Bus::start("refused", &[FIRST], &[], true);
        let problem = bus.seats().switch_user().unwrap_err();
        assert!(matches!(problem, Problem::Refused(_)), "{problem:?}");
        assert_eq!(bus.run_program(), Some(1));
    }

    #[test]
    fn the_program_starts_the_login_screen() {
        let bus = Bus::start("program", &[FIRST], &[], false);
        assert_eq!(bus.run_program(), Some(0));
        assert_eq!(bus.calls(), ["lock 2", "start sherlockos-greetd@8.service"]);
    }

    #[test]
    fn a_login_screen_stops_its_console_and_activates_a_session() {
        let bus = Bus::start("stop", &[FIRST], &[8], false);
        let seats = bus.seats();
        seats.activate("2").unwrap();
        seats.stop(8).unwrap();
        assert_eq!(
            bus.calls(),
            ["activate 2", "stop sherlockos-greetd@8.service"]
        );
        assert!(seats.running(8) && !seats.running(9));
    }

    /// The login screen of a second console started again once its session ended (ADR 0056,
    /// lot D-24o): the first console's session activated, this console's login screen stopped;
    /// without the marker, nothing happens.
    #[test]
    fn a_second_console_whose_session_ended_goes_back_and_stops() {
        let bus = Bus::start("ended", &[fake("4", "bob", 9, "user"), FIRST], &[8], false);
        let seats = bus.seats();
        let marker = bus.dir.join("session-8");
        assert!(!greeter::switch_ended(&seats, 8, &marker));
        assert!(bus.calls().is_empty());
        std::fs::write(&marker, "sam").unwrap();
        assert!(greeter::switch_ended(&seats, 8, &marker));
        assert_eq!(
            bus.calls(),
            ["activate 2", "stop sherlockos-greetd@8.service"]
        );
        assert!(!marker.exists());
    }
}
