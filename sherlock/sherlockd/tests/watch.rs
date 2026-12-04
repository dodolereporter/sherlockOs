//! Lot A-22: an alert is a notification with the action « Sherlock peut s'en occuper »; that
//! action, and that one only, hands its request to the launcher's service (`ask`). Against a
//! fake notification daemon on a private bus (its own `dbus-daemon`, never the session's) and a
//! fake launcher socket.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::path::Path;
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;

    use sherlockd::watch::{self, Notifier};
    use zbus::blocking::Connection;
    use zbus::zvariant::OwnedValue;

    const NAME: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";

    /// A private bus: its own `dbus-daemon`, killed on drop.
    struct Bus {
        daemon: Child,
        address: String,
    }

    impl Bus {
        fn start(dir: &Path) -> Self {
            std::fs::create_dir_all(dir).unwrap();
            let config = dir.join("bus.conf");
            std::fs::write(
                &config,
                format!(
                    "<busconfig><type>session</type><listen>unix:dir={}</listen>\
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
            Self {
                daemon,
                address: address.trim().to_owned(),
            }
        }

        fn connect(&self) -> Connection {
            zbus::blocking::connection::Builder::address(self.address.as_str())
                .unwrap()
                .build()
                .unwrap()
        }
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
        }
    }

    type Notify = (
        String,
        u32,
        String,
        String,
        String,
        Vec<String>,
        HashMap<String, OwnedValue>,
        i32,
    );

    /// A notification daemon that answers `Notify` with ids from 7 on, and reports what it got.
    fn fake_daemon(bus: &Bus) -> (Connection, mpsc::Receiver<Notify>) {
        let daemon = bus.connect();
        daemon.request_name(NAME).unwrap();
        let (sender, received) = mpsc::channel();
        let serving = daemon.clone();
        std::thread::spawn(move || {
            let mut next = 7u32;
            for message in zbus::blocking::MessageIterator::from(&serving).flatten() {
                let header = message.header();
                if header.message_type() != zbus::message::Type::MethodCall
                    || header.member().map(|m| m.as_str()) != Some("Notify")
                {
                    continue;
                }
                let Ok(notify) = message.body().deserialize::<Notify>() else {
                    continue;
                };
                serving.reply(&header, &next).unwrap();
                next += 1;
                let _ = sender.send(notify);
            }
        });
        (daemon, received)
    }

    /// A launcher's service: the lines it gets.
    fn fake_launcher(socket: &Path) -> mpsc::Receiver<String> {
        let listener = UnixListener::bind(socket).unwrap();
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                (&stream).write_all(b"ok\n").unwrap();
                let _ = sender.send(line);
            }
        });
        lines
    }

    #[test]
    fn the_action_of_an_alert_and_it_alone_opens_sherlock_s_panel_with_its_request() {
        let dir = std::env::temp_dir().join(format!("watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bus = Bus::start(&dir.join("bus"));
        let (daemon, notified) = fake_daemon(&bus);
        let socket = dir.join("launcher.sock");
        let asked = fake_launcher(&socket);
        let state = dir.join("sherlock/state");
        let notifier = Notifier::new(bus.connect(), socket)
            .unwrap()
            .publishing(Some(state.clone()));
        assert_eq!(sherlock_state::read(&state), sherlock_state::State::Rest);

        let alert = watch::unit_alert("system", "cups.service");
        let id = notifier.show(&alert).unwrap();
        assert_eq!(id, 7);
        // Shown: Sherlock's presences say it too (lot A-24c).
        assert_eq!(sherlock_state::read(&state), sherlock_state::State::Alert);
        let (app, _, _, title, body, actions, _, _) =
            notified.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            (app.as_str(), title.as_str()),
            ("Sherlock", "Un service est en panne")
        );
        assert!(body.contains("cups.service"));
        // An error says what it is, or has it repaired (lot A-32).
        assert_eq!(actions, ["explain", "Expliquer", "repair", "Réparer"]);

        let emit = |member: &str, body: &(u32, &str)| {
            daemon
                .emit_signal(None::<&str>, PATH, NAME, member, body)
                .unwrap();
        };
        // Another action does nothing; the alert's one asks the launcher, once.
        emit("ActionInvoked", &(id, "default"));
        emit("ActionInvoked", &(id, "repair"));
        let line = asked.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(line, format!("ask {}\n", alert.request));
        emit("ActionInvoked", &(id, "repair"));
        assert!(
            asked.recv_timeout(Duration::from_millis(300)).is_err(),
            "once"
        );

        // « Expliquer » writes the other request, the same way.
        let explained = notifier.show(&alert).unwrap();
        notified.recv_timeout(Duration::from_secs(5)).unwrap();
        emit("ActionInvoked", &(explained, "explain"));
        let line = asked.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(line, format!("ask {}\n", alert.explain.as_ref().unwrap()));
        assert!(alert.explain.as_ref().unwrap().contains("cups.service"));
        // The other alerts keep their one action.
        let battery = watch::updates_alert(2).unwrap();
        let waiting = notifier.show(&battery).unwrap();
        let (_, _, _, _, _, actions, _, _) = notified.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(actions, ["sherlock", "Sherlock peut s'en occuper"]);
        emit("ActionInvoked", &(waiting, "explain"));
        assert!(
            asked.recv_timeout(Duration::from_millis(300)).is_err(),
            "no explanation for it"
        );
        emit("ActionInvoked", &(waiting, "sherlock"));
        let line = asked.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(line, format!("ask {}\n", battery.request));

        // Closed without its action: its request is forgotten.
        let other = notifier
            .show(&watch::unit_alert("user", "syncthing.service"))
            .unwrap();
        daemon
            .emit_signal(
                None::<&str>,
                PATH,
                NAME,
                "NotificationClosed",
                &(other, 2u32),
            )
            .unwrap();
        std::thread::sleep(Duration::from_millis(200));
        emit("ActionInvoked", &(other, "repair"));
        assert!(
            asked.recv_timeout(Duration::from_millis(300)).is_err(),
            "forgotten"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
