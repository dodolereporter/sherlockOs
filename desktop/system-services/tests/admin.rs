//! Powering off with an administrator's password (ADR 0056 amended), against a fake polkit, a
//! fake logind and a fake helper of polkit, on a private bus started by the test (never the
//! machine's): the agent of this process registered, polkit's question answered with the
//! password through the helper, logind powering off; a wrong password refused; the agent gone
//! afterwards.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::sync::{Arc, Mutex};

    use system_services::Problem;
    use system_services::admin::{self, Helper, Leave};
    use system_services::secret::Secret;
    use zbus::zvariant::{OwnedValue, Value};

    const FAKE: &str = "pas-le-vrai-mot-de-passe";

    /// What happened, in order.
    type Seen = Arc<Mutex<Vec<String>>>;
    /// The agent registered: its bus name and path.
    type Agent = Arc<Mutex<Option<(String, String)>>>;

    struct Authority {
        agent: Agent,
        seen: Seen,
    }

    #[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
    impl Authority {
        fn register_authentication_agent(
            &self,
            #[zbus(header)] header: zbus::message::Header<'_>,
            subject: (String, HashMap<String, OwnedValue>),
            _locale: String,
            path: String,
        ) {
            let pid = subject.1.get("pid").and_then(|v| u32::try_from(v).ok());
            assert_eq!(subject.0, "unix-process");
            assert_eq!(pid, Some(std::process::id()));
            assert!(subject.1.contains_key("start-time"));
            let sender = header.sender().unwrap().to_string();
            *self.agent.lock().unwrap() = Some((sender, path));
            self.seen.lock().unwrap().push("register".into());
        }

        fn unregister_authentication_agent(
            &self,
            _subject: (String, HashMap<String, OwnedValue>),
            _path: String,
        ) {
            *self.agent.lock().unwrap() = None;
            self.seen.lock().unwrap().push("unregister".into());
        }
    }

    /// logind: other people's sessions open, so polkit asks the agent before powering off.
    struct Logind {
        agent: Agent,
        seen: Seen,
    }

    #[zbus::interface(name = "org.freedesktop.login1.Manager")]
    impl Logind {
        fn can_power_off(&self) -> String {
            "challenge".into()
        }

        async fn power_off(
            &self,
            #[zbus(connection)] bus: &zbus::Connection,
            interactive: bool,
        ) -> zbus::fdo::Result<()> {
            assert!(interactive, "polkit may ask");
            let (name, path) = self.agent.lock().unwrap().clone().unwrap();
            // SAFETY: getuid cannot fail.
            let uid = unsafe { libc::getuid() };
            let identities = vec![
                ("unix-user", HashMap::from([("uid", Value::from(4242u32))])),
                ("unix-user", HashMap::from([("uid", Value::from(uid))])),
            ];
            let details: HashMap<&str, &str> = HashMap::new();
            let asked = bus
                .call_method(
                    Some(name.as_str()),
                    path.as_str(),
                    Some("org.freedesktop.PolicyKit1.AuthenticationAgent"),
                    "BeginAuthentication",
                    &(
                        "org.freedesktop.login1.power-off-multiple-sessions",
                        "Authentication is required",
                        "",
                        details,
                        "c00k1e",
                        identities,
                    ),
                )
                .await;
            match asked {
                Ok(_) => {
                    self.seen.lock().unwrap().push("poweroff".into());
                    Ok(())
                }
                Err(_) => Err(zbus::fdo::Error::AccessDenied("not authorized".into())),
            }
        }
    }

    struct Bus {
        daemon: Child,
        address: String,
        dir: PathBuf,
        seen: Seen,
        _services: Vec<zbus::blocking::Connection>,
    }

    impl Bus {
        fn start(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("admin-{name}-{}", std::process::id()));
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
            let (agent, seen) = (Agent::default(), Seen::default());
            let builder =
                || zbus::blocking::connection::Builder::address(address.as_str()).unwrap();
            let authority = Authority {
                agent: agent.clone(),
                seen: seen.clone(),
            };
            let polkit = builder()
                .serve_at("/org/freedesktop/PolicyKit1/Authority", authority)
                .unwrap()
                .name("org.freedesktop.PolicyKit1")
                .unwrap()
                .build()
                .unwrap();
            let logind = Logind {
                agent,
                seen: seen.clone(),
            };
            let logind = builder()
                .serve_at("/org/freedesktop/login1", logind)
                .unwrap()
                .name("org.freedesktop.login1")
                .unwrap()
                .build()
                .unwrap();
            Self {
                daemon,
                address,
                dir,
                seen,
                _services: vec![polkit, logind],
            }
        }

        fn connect(&self) -> zbus::blocking::Connection {
            zbus::blocking::connection::Builder::address(self.address.as_str())
                .unwrap()
                .build()
                .unwrap()
        }

        /// polkit's helper on a socket of its own: it reads the user and the cookie, asks the
        /// password, and says SUCCESS for `FAKE` only. What it was told goes to `seen`.
        fn helper(&self) -> Helper {
            let path = self.dir.join("agent-helper.socket");
            let listener = UnixListener::bind(&path).unwrap();
            let seen = self.seen.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let stream = stream.unwrap();
                    let mut writer = stream.try_clone().unwrap();
                    let mut lines = BufReader::new(stream);
                    let mut read = || {
                        let mut line = String::new();
                        lines.read_line(&mut line).unwrap();
                        line.trim_end().to_owned()
                    };
                    let (user, cookie) = (read(), read());
                    writer
                        .write_all(b"PAM_PROMPT_ECHO_OFF Password: \n")
                        .unwrap();
                    let right = read() == FAKE;
                    seen.lock()
                        .unwrap()
                        .push(format!("helper {user} {cookie} {right}"));
                    let end: &[u8] = if right { b"SUCCESS\n" } else { b"FAILURE\n" };
                    writer.write_all(end).unwrap();
                }
            });
            Helper::Socket(path)
        }

        fn seen(&self) -> Vec<String> {
            self.seen.lock().unwrap().clone()
        }
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn me() -> (u32, String) {
        // SAFETY: getuid cannot fail.
        let uid = unsafe { libc::getuid() };
        let name = std::env::var("USER").unwrap_or_default();
        (uid, name)
    }

    #[test]
    fn the_administrators_password_powers_off_through_polkit() {
        let bus = Bus::start("right");
        let helper = bus.helper();
        let connection = bus.connect();
        assert_eq!(
            admin::can(&connection, Leave::PowerOff).unwrap(),
            "challenge"
        );
        let (uid, _) = me();
        admin::leave_as_admin(
            &connection,
            Leave::PowerOff,
            Secret::new(FAKE.into()),
            Some(uid),
            helper,
        )
        .unwrap();
        let seen = bus.seen();
        assert_eq!(seen.first().map(String::as_str), Some("register"));
        assert!(
            seen[1].starts_with("helper ") && seen[1].ends_with(" c00k1e true"),
            "the preferred administrator, polkit's cookie: {seen:?}"
        );
        assert_eq!(&seen[2..], ["poweroff", "unregister"]);
        // The user of the preferred uid, not polkit's first identity.
        let name = me().1;
        if !name.is_empty() {
            assert_eq!(seen[1], format!("helper {name} c00k1e true"));
        }
    }

    #[test]
    fn a_wrong_password_is_refused_and_nothing_powers_off() {
        let bus = Bus::start("wrong");
        let helper = bus.helper();
        let problem = admin::leave_as_admin(
            &bus.connect(),
            Leave::PowerOff,
            Secret::new("faux".into()),
            None,
            helper,
        )
        .unwrap_err();
        assert!(matches!(problem, Problem::Refused(_)), "{problem:?}");
        let seen = bus.seen();
        assert!(!seen.contains(&"poweroff".to_owned()), "{seen:?}");
        assert_eq!(seen.last().map(String::as_str), Some("unregister"));
    }

    #[test]
    fn without_polkit_nothing_powers_off() {
        let bus = Bus::start("absent");
        // The helper's socket missing: the agent cannot answer, logind refuses.
        let helper = Helper::Socket(bus.dir.join("missing.socket"));
        let problem = admin::leave_as_admin(
            &bus.connect(),
            Leave::PowerOff,
            Secret::new(FAKE.into()),
            None,
            helper,
        )
        .unwrap_err();
        assert!(matches!(problem, Problem::Refused(_)), "{problem:?}");
    }
}
