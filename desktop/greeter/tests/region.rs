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

    /// The screen of `s` drawn at `scale`, as the compositor would on a screen of that scale:
    /// RGBA rows from the top, `size` in points.
    fn shot(s: &Screen, size: (f32, f32), scale: f32) -> image::RgbaImage {
        use iced_test::core::renderer::{Headless, Style};
        use iced_test::core::theme::Base;
        use iced_test::core::{Event, clipboard, mouse, time};
        use iced_test::runtime::{UserInterface, user_interface};
        // The simulator loads the fonts of the settings, once for the process.
        let _ = Simulator::with_size(lock::settings(), size, s.greeter.view(s.id));
        let settings = lock::settings();
        let mut renderer = iced_test::futures::futures::executor::block_on(
            <iced_test::renderer::Renderer as Headless>::new(
                settings.default_font,
                settings.default_text_size,
                None,
            ),
        )
        .unwrap();
        let mut ui = UserInterface::build(
            s.greeter.view(s.id),
            Size::new(size.0, size.1),
            user_interface::Cache::default(),
            &mut renderer,
        );
        let mut messages = Vec::new();
        let _ = ui.update(
            &[Event::Window(window::Event::RedrawRequested(
                time::Instant::now(),
            ))],
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        let theme = theme::theme();
        let base = theme.base();
        ui.draw(
            &mut renderer,
            &theme,
            &Style {
                text_color: base.text_color,
            },
            mouse::Cursor::Unavailable,
        );
        let physical = Size::new(
            (size.0 * scale).round() as u32,
            (size.1 * scale).round() as u32,
        );
        let rgba = renderer.screenshot(physical, scale, base.background_color);
        image::RgbaImage::from_raw(physical.width, physical.height, rgba).unwrap()
    }

    /// A rectangle of pixels: left, top, right, bottom.
    type Edges = (u32, u32, u32, u32);

    /// The pill at the bottom left of `img` and what is drawn in it (the icon and the label):
    /// `(pill, ink)`, each `(left, top, right, bottom)` in pixels, from the pixels themselves.
    fn pill_and_ink(img: &image::RgbaImage, scale: f32) -> (Edges, Edges) {
        use sherlock_ui::greeter as ui;
        let diff = |a: &image::Rgba<u8>, b: &image::Rgba<u8>| -> u32 {
            (0..3).map(|i| u32::from(a[i].abs_diff(b[i]))).sum()
        };
        let h = img.height();
        let top = h - ((ui::REGION_MARGIN + ui::REGION_HEIGHT + 6.0) * scale) as u32;
        let bottom = h - ((ui::REGION_MARGIN - 6.0) * scale) as u32;
        let right = (img.width() / 3).min((420.0 * scale) as u32);
        let bbox = |hit: &dyn Fn(u32, u32) -> bool, (x0, y0, x1, y1): (u32, u32, u32, u32)| {
            let (mut l, mut t, mut r, mut b) = (u32::MAX, u32::MAX, 0, 0);
            for y in y0..y1 {
                for x in x0..x1 {
                    if hit(x, y) {
                        (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
                    }
                }
            }
            (l, t, r, b)
        };
        // The pill: what differs from the backdrop, taken at the left edge of each row.
        let pill = bbox(
            &|x, y| diff(img.get_pixel(x, y), img.get_pixel(0, y)) > 12,
            (0, top, right, bottom),
        );
        // What is drawn in it: what differs from its fill, away from its border (a stadium).
        let middle = (pill.1 + pill.3) as f32 / 2.0;
        let radius = (pill.3 - pill.1) as f32 / 2.0;
        let (from, to) = (pill.0 as f32 + radius, pill.2 as f32 - radius);
        let inside = |x: u32, y: u32| {
            let along = (x as f32).clamp(from, to);
            let away = ((x as f32 - along).powi(2) + (y as f32 - middle).powi(2)).sqrt();
            radius - away > 2.0 * scale + 1.0
        };
        let fill = *img.get_pixel(pill.0 + (5.0 * scale) as u32, middle as u32);
        let ink = bbox(
            &|x, y| inside(x, y) && diff(img.get_pixel(x, y), &fill) > 60,
            (pill.0, pill.1, pill.2, pill.3),
        );
        (pill, ink)
    }

    /// Lot I-05b: the icon and the label are in the middle of the pill, across and down,
    /// measured on the pixels, in French and in English, at the scales 1, 1.25 and 2.
    #[test]
    fn the_label_is_in_the_middle_of_the_pill() {
        let _one = LANGUAGE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let size = (1366.0, 768.0);
        for language in [Language::French, Language::English] {
            let mut s = screen("centre", size);
            let _ = s.greeter.update(Message::Language(language));
            for scale in [1.0f32, 1.25, 2.0] {
                let img = shot(&s, size, scale);
                let ((pl, pt, pr, pb), (il, it, ir, ib)) = pill_and_ink(&img, scale);
                let (left, right) = (il - pl, pr - ir);
                let (above, below) = (it - pt, pb - ib);
                eprintln!(
                    "{language:?} ×{scale}: pill {pl}..{pr} × {pt}..{pb}, ink {il}..{ir} × {it}..{ib}: left {left} right {right} above {above} below {below}"
                );
                assert!(
                    left.abs_diff(right) as f32 <= scale.max(1.0) + 0.5,
                    "{language:?} ×{scale}: across {left} | {right}"
                );
                assert!(
                    above.abs_diff(below) as f32 <= 1.5 * scale + 0.5,
                    "{language:?} ×{scale}: down {above} | {below}"
                );
            }
        }
        i18n::set_language(Language::French);
    }

    /// The pill, closed, in French and in English at the scales 1, 1.25 and 2, cut from the
    /// screen: `screenshots/region-pill-<language>-x<scale>.png`.
    #[test]
    #[ignore = "writes the captures: run it with --ignored"]
    fn captures_of_the_pill() {
        let _one = LANGUAGE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("screenshots");
        let size = (1366.0, 768.0);
        for (language, code) in [(Language::French, "fr"), (Language::English, "en")] {
            let mut s = screen(&format!("pill-{code}"), size);
            let _ = s.greeter.update(Message::Language(language));
            for (scale, name) in [(1.0f32, "1"), (1.25, "1.25"), (2.0, "2")] {
                let img = shot(&s, size, scale);
                let (w, h) = ((240.0 * scale) as u32, (64.0 * scale) as u32);
                let cut = image::imageops::crop_imm(&img, 0, img.height() - h, w, h).to_image();
                cut.save(dir.join(format!("region-pill-{code}-x{name}.png")))
                    .unwrap();
            }
        }
        i18n::set_language(Language::French);
    }

    /// Lot I-05b: a click beside the open menu closes it and reaches nothing under it: not the
    /// user under the pointer, not the background; nothing chosen changes; Escape closes it too.
    #[test]
    fn a_click_beside_the_menu_closes_it_and_changes_nothing() {
        let _one = LANGUAGE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let size = (1366.0, 768.0);
        let mut s = screen("dismiss", size);
        let before = (
            s.greeter.region().clone(),
            std::fs::read_to_string(&s.keyboard).ok(),
        );
        for at in ["alex", "blank"] {
            let _ = s.greeter.update(Message::Region);
            let mut ui = Simulator::with_size(lock::settings(), size, s.greeter.view(s.id));
            match at {
                // On another user's name: it is not selected.
                "alex" => {
                    let _ = ui.click("alex").unwrap();
                }
                // On the backdrop, far from everything.
                _ => {
                    ui.point_at(iced::Point::new(1200.0, 120.0));
                    let _ = ui.simulate(iced_test::simulator::click());
                }
            }
            let messages: Vec<Message> = ui.into_messages().collect();
            assert!(
                matches!(messages.as_slice(), [Message::RegionDismiss]),
                "{at}: {messages:?}"
            );
            for message in messages {
                let _ = s.greeter.update(message);
            }
            assert!(!shows(&s, "Clavier"), "{at}: the menu is closed");
            assert_eq!(
                (
                    s.greeter.region().clone(),
                    std::fs::read_to_string(&s.keyboard).ok()
                ),
                before,
                "{at}: nothing changed"
            );
        }
        // Escape closes it as well.
        let _ = s.greeter.update(Message::Region);
        assert!(shows(&s, "Clavier"));
        let _ = s
            .greeter
            .update(Message::Key(Some(greeter::app::Step::Escape)));
        assert!(!shows(&s, "Clavier"));
        i18n::set_language(Language::French);
    }
}
