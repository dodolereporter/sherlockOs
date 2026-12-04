//! The login screen of a second console (`--switch`, ADR 0056, lot D-24o), with a fake greetd
//! and a fake logind: a user whose session is open is marked, and choosing them goes back to
//! that session (logind activates it), never through greetd; a session closed meanwhile gives
//! the password back; a login on this console writes its marker.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use greeter::app::{Greeter, Login, Message, Remember, Resumed, Seat};
    use greeter::login::{Outcome, Report};
    use greeter::memory::Memory;
    use greeter::sessions::Session;
    use greeter::users::User;
    use iced::{Size, window};
    use iced_test::simulator::Simulator;
    use lock::app::Phase;
    use lock::machine::{Machine, Runner};
    use system_services::secret::Secret;

    const FAKE: &str = "pas-le-vrai-mot-de-passe";

    /// greetd: who it was asked to log in.
    #[derive(Default)]
    struct FakeGreetd(Mutex<Vec<String>>);

    impl Login for FakeGreetd {
        fn log_in(&self, user: &str, password: Secret, _: &Session) -> Result<Report, String> {
            self.0.lock().unwrap().push(user.to_owned());
            let outcome = match password.as_str() == FAKE {
                true => Outcome::Started,
                false => Outcome::Refused,
            };
            Ok(Report {
                outcome,
                notes: Vec::new(),
            })
        }
    }

    struct Nothing;

    impl Remember for Nothing {
        fn save(&self, _: &Memory) {}
    }

    impl Runner for Nothing {
        fn run(&self, _: Machine) {}
    }

    /// logind: the sessions open, and the ones activated.
    #[derive(Default)]
    struct FakeLogind {
        open: Mutex<HashMap<String, String>>,
        activated: Mutex<Vec<String>>,
    }

    impl Seat for FakeLogind {
        fn open(&self) -> HashMap<String, String> {
            self.open.lock().unwrap().clone()
        }

        fn activate(&self, id: &str) -> Result<(), String> {
            self.activated.lock().unwrap().push(id.to_owned());
            Ok(())
        }
    }

    fn user(name: &str, real: &str, uid: u32) -> User {
        User {
            name: name.into(),
            real_name: Some(real.into()),
            uid,
        }
    }

    struct Screen {
        greeter: Greeter,
        primary: window::Id,
        greetd: Arc<FakeGreetd>,
        logind: Arc<FakeLogind>,
    }

    /// Alex's session open on another console, Sam's not; Alex selected.
    fn screen(marker: Option<PathBuf>) -> Screen {
        let logind = Arc::new(FakeLogind::default());
        logind
            .open
            .lock()
            .unwrap()
            .insert("alex".into(), "4".into());
        let greetd = Arc::new(FakeGreetd::default());
        let session = Session {
            id: "sherlockos".into(),
            name: "SherlockOS".into(),
            command: vec!["/usr/bin/sherlockos".into()],
            desktops: Vec::new(),
            env: Vec::new(),
        };
        let mut greeter = Greeter::new(
            vec![user("alex", "Alex", 1000), user("sam", "Sam", 1001)],
            vec![session],
            Memory::default(),
            greetd.clone(),
            Arc::new(Nothing),
            Arc::new(Nothing),
        )
        .with_switch(logind.clone(), marker);
        let primary = window::Id::unique();
        let _ = greeter.update(Message::Surface(primary));
        let _ = greeter.update(Message::Resized(primary, Size::new(1920.0, 1080.0)));
        // A fixed time: the captures are compared with the previous ones.
        greeter.set_clock(lock::app::Clock {
            weekday: 2,
            day: 1,
            month: 12,
            hour: 21,
            minute: 30,
        });
        greeter.set_now(Instant::now() + Duration::from_secs(3));
        Screen {
            greeter,
            primary,
            greetd,
            logind,
        }
    }

    fn shows(s: &Screen, text: &str) -> bool {
        let mut ui = Simulator::with_size(
            lock::settings(),
            (1920.0, 1080.0),
            s.greeter.view(s.primary),
        );
        ui.find(text).is_ok()
    }

    /// A capture in `target/tmp/greeter/`, on the pictures of the lock.
    fn snapshot(s: &Screen, name: &str) {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("greeter");
        std::fs::create_dir_all(&dir).unwrap();
        let mut ui = Simulator::with_size(
            lock::settings(),
            (1920.0, 1080.0),
            s.greeter.view(s.primary),
        );
        let snapshot = ui.snapshot(&sherlock_ui::theme::theme()).unwrap();
        assert!(
            snapshot
                .matches_image(dir.join(format!("{name}.png")))
                .unwrap()
        );
    }

    /// Waits for the thread of logind, as the runtime would.
    fn activated(s: &Screen) -> Vec<String> {
        for _ in 0..100 {
            if !s.logind.activated.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        s.logind.activated.lock().unwrap().clone()
    }

    #[test]
    fn a_user_with_a_session_open_goes_back_to_it_never_through_greetd() {
        let mut s = screen(None);
        assert_eq!(s.greeter.open_session(), Some("4"));
        assert!(shows(&s, "Revenir à ta session"));
        assert!(!shows(&s, "Mot de passe"), "no password asked here");
        snapshot(&s, "switch-open-session");
        // Clicked in the simulator, the pill asks for it.
        let mut ui = Simulator::with_size(
            lock::settings(),
            (1920.0, 1080.0),
            s.greeter.view(s.primary),
        );
        let _ = ui.click("Revenir à ta session").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages.iter().any(|m| matches!(m, Message::Resume)),
            "{messages:?}"
        );
        // Enter does the same.
        let _ = s.greeter.update(Message::Submit);
        assert!(matches!(s.greeter.phase(), Phase::Checking(_)));
        assert_eq!(activated(&s), ["4"]);
        let open = s.logind.open();
        let _ = s.greeter.update(Message::Resumed(Resumed::Done, open));
        assert!(matches!(s.greeter.phase(), Phase::Typing));
        assert!(
            s.greetd.0.lock().unwrap().is_empty(),
            "never logged in twice"
        );
    }

    #[test]
    fn a_user_without_a_session_logs_in_and_marks_the_console() {
        let marker = std::env::temp_dir().join(format!("greeter-marker-{}", std::process::id()));
        let _ = std::fs::remove_file(&marker);
        let mut s = screen(Some(marker.clone()));
        let _ = s.greeter.update(Message::Select(1));
        assert_eq!(s.greeter.open_session(), None);
        assert!(shows(&s, "Mot de passe"));
        let _ = s.greeter.update(Message::Typed(Secret::new(FAKE.into())));
        let _ = s.greeter.update(Message::Submit);
        for _ in 0..100 {
            if !s.greetd.0.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(*s.greetd.0.lock().unwrap(), ["sam"]);
        let started = Ok(Report {
            outcome: Outcome::Started,
            notes: Vec::new(),
        });
        let _ = s.greeter.update(Message::LoggedIn(started));
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "sam");
        std::fs::remove_file(&marker).unwrap();
    }

    #[test]
    fn a_session_closed_meanwhile_gives_the_password_back() {
        let mut s = screen(None);
        let _ = s.greeter.update(Message::Resume);
        let _ = s
            .greeter
            .update(Message::Resumed(Resumed::Closed, HashMap::new()));
        assert_eq!(s.greeter.open_session(), None);
        assert!(shows(
            &s,
            "Cette session a été fermée. Connecte-toi à nouveau."
        ));
        assert!(shows(&s, "Mot de passe"));
        // A refusal of logind says so, the way back still offered.
        let mut s = screen(None);
        let _ = s.greeter.update(Message::Resume);
        let open = s.logind.open();
        let _ = s
            .greeter
            .update(Message::Resumed(Resumed::Failed("denied".into()), open));
        assert!(shows(
            &s,
            "Impossible de revenir à cette session. Réessaie."
        ));
        assert!(shows(&s, "Revenir à ta session"));
    }

    #[test]
    fn the_screen_of_a_second_console_in_english() {
        sherlock_ui::i18n::set_thread_language(Some(sherlock_ui::i18n::Language::English));
        let s = screen(None);
        assert!(shows(&s, "Back to your session"));
        sherlock_ui::i18n::set_thread_language(None);
    }

    /// Powering off from this screen while sessions are open (ADR 0056 amended, lot D-24r): the
    /// warning and an administrator's password in place of the pill; Escape goes back; once
    /// accepted, the screen leaves, logind already stopping the machine.
    #[test]
    fn powering_off_here_asks_an_administrator() {
        use lock::admin::Message as Admin;
        let mut s = screen(None);
        let _ = s
            .greeter
            .update(Message::AdminNeeded(Machine::PowerOff, true));
        assert!(s.greeter.admin().is_some());
        assert_eq!(s.greeter.focus_target(), lock::admin::field());
        assert!(shows(
            &s,
            "D'autres sessions sont ouvertes. Éteindre l'ordinateur les fermera sans enregistrer leur travail."
        ));
        assert!(!shows(&s, "Revenir à ta session"));
        snapshot(&s, "admin-power-off");
        let _ = s
            .greeter
            .update(Message::Key(Some(greeter::app::Step::Escape)));
        assert!(s.greeter.admin().is_none());
        assert!(shows(&s, "Revenir à ta session"));
        let _ = s
            .greeter
            .update(Message::AdminNeeded(Machine::PowerOff, true));
        let _ = s
            .greeter
            .update(Message::Admin(Admin::Typed(Secret::new("x".into()))));
        let _ = s.greeter.update(Message::Admin(Admin::Submit));
        let _ = s.greeter.update(Message::Admin(Admin::Done(Ok(()))));
        assert!(s.greeter.admin().is_none());
        assert_eq!(
            s.greeter.departure().map(|d| d.machine),
            Some(Machine::PowerOff)
        );
    }
}
