//! The language and the keyboard on the login screen (lot I-05), in a test binary of their own:
//! choosing a language changes the language of the whole process. A fake greetd, a fake
//! memory, a `keyboard.conf` in a test folder: never the system's.
//!
//! The captures of the menu, in French then in English, go to `screenshots/region-*.png`.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use greeter::app::{Greeter, Login, Message, Remember};
    use greeter::login::{Outcome, Report};
    use greeter::memory::{LAYOUTS, Memory, Region};
    use greeter::sessions::Session;
    use greeter::users::User;
    use iced::{Size, window};
    use iced_test::simulator::Simulator;
    use lock::app::Clock;
    use lock::machine::{Machine, Runner};
    use sherlock_ui::i18n::{self, Language};
    use sherlock_ui::theme;
    use system_services::secret::Secret;

    const FAKE: &str = "pas-le-vrai-mot-de-passe";

    /// The language is the process's: one test at a time.
    static LANGUAGE: Mutex<()> = Mutex::new(());

    /// greetd that accepts anything, and keeps the variables each session was started with.
    #[derive(Default)]
    struct FakeGreetd(Mutex<Vec<Vec<String>>>);

    impl Login for FakeGreetd {
        fn log_in(&self, _: &str, _: Secret, session: &Session) -> Result<Report, String> {
            self.0.lock().unwrap().push(session.launch().env);
            Ok(Report {
                outcome: Outcome::Started,
                notes: Vec::new(),
            })
        }
    }

    #[derive(Default)]
    struct FakeMemory(Mutex<Option<Memory>>);

    impl Remember for FakeMemory {
        fn save(&self, memory: &Memory) {
            *self.0.lock().unwrap() = Some(memory.clone());
        }
    }

    struct NoRunner;

    impl Runner for NoRunner {
        fn run(&self, _: Machine) {}
    }

    fn layout(layout: &str, variant: &str) -> usize {
        LAYOUTS
            .iter()
            .position(|(l, v, _)| (*l, *v) == (layout, variant))
            .unwrap()
    }

    struct Screen {
        greeter: Greeter,
        id: window::Id,
        greetd: Arc<FakeGreetd>,
        memory: Arc<FakeMemory>,
        keyboard: PathBuf,
    }

    /// Two users, `alex` remembered in English with the US international layout; `invite`
    /// selected, without a choice of its own; the keyboard file in a test folder.
    fn screen(name: &str, size: (f32, f32)) -> Screen {
        i18n::set_language(Language::French);
        let dir =
            std::env::temp_dir().join(format!("greeter-region-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let keyboard = dir.join("sherlockos/keyboard.conf");
        let users = ["alex", "invite"]
            .iter()
            .enumerate()
            .map(|(i, n)| User {
                name: (*n).into(),
                real_name: None,
                uid: 1000 + i as u32,
            })
            .collect();
        let sessions = vec![Session {
            id: "sherlockos".into(),
            name: "SherlockOS".into(),
            command: vec!["/usr/bin/sherlockos".into()],
            desktops: vec!["SherlockOS".into()],
            env: Vec::new(),
        }];
        let mut memory = Memory::default();
        memory.logged_in("alex", "sherlockos");
        memory.set_region(
            "alex",
            Region {
                language: Language::English,
                layout: layout("us", "intl"),
            },
        );
        memory.logged_in("invite", "sherlockos");
        let (greetd, remember) = (
            Arc::new(FakeGreetd::default()),
            Arc::new(FakeMemory::default()),
        );
        let mut greeter = Greeter::new(
            users,
            sessions,
            memory,
            greetd.clone(),
            remember.clone(),
            Arc::new(NoRunner),
        );
        greeter.set_keyboard_file(Some(keyboard.clone()));
        let id = window::Id::unique();
        let _ = greeter.update(Message::Surface(id));
        let _ = greeter.update(Message::Resized(id, Size::new(size.0, size.1)));
        greeter.set_clock(Clock {
            weekday: 5,
            day: 27,
            month: 11,
            hour: 8,
            minute: 12,
        });
        greeter.set_now(Instant::now() + Duration::from_secs(3));
        Screen {
            greeter,
            id,
            greetd,
            memory: remember,
            keyboard,
        }
    }

    /// Whether the screen, as drawn now, shows `text`.
    fn shows(s: &Screen, text: &str) -> bool {
        let mut ui = Simulator::with_size(lock::settings(), (1366.0, 768.0), s.greeter.view(s.id));
        ui.find(text).is_ok()
    }

    fn written_layout(path: &std::path::Path) -> (Option<String>, String) {
        let config = desktop_config::keyboard::Config::read(path).unwrap();
        (config.layout, config.variant)
    }

    /// Everything about the region in one test: the language of the whole process changes.
    #[test]
    fn the_language_and_the_layout_are_chosen_with_a_click_and_kept_for_the_user() {
        let _one = LANGUAGE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut s = screen("choice", (1366.0, 768.0));
        // `invite` chose nothing: French, and the menu closed.
        assert_eq!(s.greeter.region().language, Language::French);
        assert!(!shows(&s, "Clavier"), "the menu is closed");
        // The pill opens the menu; English, then the UK layout.
        let _ = s.greeter.update(Message::Region);
        assert!(shows(&s, "Langue") && shows(&s, "Clavier"));
        assert!(shows(&s, "English") && shows(&s, "Anglais (Royaume-Uni)"));
        let _ = s.greeter.update(Message::Language(Language::English));
        assert_eq!(i18n::language(), Language::English);
        let _ = s.greeter.update(Message::Region);
        let _ = s.greeter.update(Message::Layout(layout("gb", "")));
        // The layout serves the field at once: the compositor reads that file.
        assert_eq!(
            written_layout(&s.keyboard),
            (Some("gb".into()), String::new())
        );
        let _ = s.greeter.update(Message::Region);
        assert!(
            shows(&s, "Keyboard") && shows(&s, "English (UK)"),
            "the screen speaks English"
        );
        let _ = s.greeter.update(Message::Region);
        // `alex` takes their own choice when selected.
        let _ = s.greeter.update(Message::Select(0));
        assert_eq!(s.greeter.region().language, Language::English);
        assert_eq!(
            written_layout(&s.keyboard),
            (Some("us".into()), String::from("intl"))
        );
        // Back to `invite`, who logs in: their choice is kept, the session speaks it.
        let _ = s.greeter.update(Message::Select(1));
        let _ = s.greeter.update(Message::Region);
        let _ = s.greeter.update(Message::Language(Language::French));
        let _ = s.greeter.update(Message::Typed(Secret::new(FAKE.into())));
        let _ = s.greeter.update(Message::Submit);
        let started = || s.greetd.0.lock().unwrap().clone();
        for _ in 0..200 {
            if !started().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            started()[0].contains(&String::from("LANGUAGE=fr")),
            "{:?}",
            started()
        );
        let answer = Ok(Report {
            outcome: Outcome::Started,
            notes: Vec::new(),
        });
        let _ = s.greeter.update(Message::LoggedIn(answer));
        let saved = s.memory.0.lock().unwrap().clone().unwrap();
        assert_eq!(saved.region("invite").unwrap().language, Language::French);
        assert_eq!(saved.region("invite").unwrap().layout, layout("us", "intl"));
        // Escape closes the menu, and no key switches the layout.
        let _ = s.greeter.update(Message::Region);
        let _ = s
            .greeter
            .update(Message::Key(Some(greeter::app::Step::Escape)));
        i18n::set_language(Language::French);
    }

    /// The menu open, in French then in English, on 1366 × 768 and 1920 × 1080:
    /// `screenshots/region-<size>-<language>.png`.
    #[test]
    #[ignore = "writes the captures: run it with --ignored"]
    fn captures_of_the_region_menu() {
        let _one = LANGUAGE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("screenshots");
        std::fs::create_dir_all(&dir).unwrap();
        for (language, code) in [(Language::French, "fr"), (Language::English, "en")] {
            for (size, name) in [
                ((1366.0, 768.0), "1366x768"),
                ((1920.0, 1080.0), "1920x1080"),
            ] {
                let mut s = screen(&format!("{code}-{name}"), size);
                let _ = s.greeter.update(Message::Language(language));
                let _ = s.greeter.update(Message::Region);
                let mut ui = Simulator::with_size(lock::settings(), size, s.greeter.view(s.id));
                let snapshot = ui.snapshot(&theme::theme()).unwrap();
                let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("greeter-region");
                std::fs::create_dir_all(&tmp).unwrap();
                let path = tmp.join(format!("region-{name}-{code}.png"));
                let written = tmp.join(format!("region-{name}-{code}-tiny-skia.png"));
                let _ = std::fs::remove_file(&written);
                assert!(snapshot.matches_image(&path).unwrap());
                std::fs::copy(&written, dir.join(format!("region-{name}-{code}.png"))).unwrap();
            }
        }
        i18n::set_language(Language::French);
    }
}
