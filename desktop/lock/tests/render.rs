//! The lock screen drawn without a screen, with a fake PAM and a fake `systemctl`: never the
//! system's PAM, never a real password. The screenshots go to `target/tmp/lock/`, on the
//! pictures of the lock: each state (rest without the form, the form shown, typing, the
//! password shown, spinner, error) in the dark and the light theme on 1920 × 1080 and 1366 × 768
//! screens, the rest and the form on the four reference screens (1366 × 768, 1920 × 1080, 2560 × 1600 at
//! 1.5, 3840 × 2160 at 2, drawn at their logical size), and a second screen, which shows the
//! time only. In software, Sherlock is his still picture.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use iced::{Size, window};
    use iced_test::simulator::Simulator;
    use lock::app::{Clock, Lock, Message, Phase};
    use lock::form::{Input, Key};
    use lock::machine::{Machine, Runner};
    use lock::pam::{AuthError, Authenticator};
    use lock::switch::{Switched, Switcher};
    use sherlock_3d::Mood;
    use sherlock_ui::{color, theme};
    use system_services::secret::Secret;

    /// A fake password, never the author's.
    const FAKE: &str = "pas-le-vrai-mot-de-passe";

    /// A PAM that accepts `FAKE` only, and remembers who asked.
    #[derive(Default)]
    struct FakePam(Mutex<Vec<String>>);

    impl Authenticator for FakePam {
        fn check(&self, user: &str, password: Secret) -> Result<(), AuthError> {
            self.0.lock().unwrap().push(user.to_owned());
            match password.as_str() == FAKE {
                true => Ok(()),
                false => Err(AuthError::Refused),
            }
        }
    }

    #[derive(Default)]
    struct FakeRunner(Mutex<Vec<Machine>>);

    impl Runner for FakeRunner {
        fn run(&self, machine: Machine) {
            self.0.lock().unwrap().push(machine);
        }
    }

    /// « Changer d'utilisateur » that never runs: the tests hand its answer to the lock.
    struct FakeSwitcher;

    impl Switcher for FakeSwitcher {
        fn switch(&self) -> Switched {
            Switched::Done
        }
    }

    struct Screen {
        lock: Lock,
        primary: window::Id,
        other: window::Id,
        pam: Arc<FakePam>,
        runner: Arc<FakeRunner>,
    }

    /// The lock on two screens of `size`, the first one under the pointer, at rest: the form
    /// that comes with the lock sent away.
    fn screen(size: (f32, f32)) -> Screen {
        let mut s = arriving(size);
        key(&mut s, Key::Escape, "\u{1b}");
        assert!(!s.lock.form_shown());
        s
    }

    /// The lock as it comes, the form with it.
    fn arriving(size: (f32, f32)) -> Screen {
        let (pam, runner) = (
            Arc::new(FakePam::default()),
            Arc::new(FakeRunner::default()),
        );
        let mut lock = Lock::new("sam".into(), pam.clone(), runner.clone())
            .with_switcher(Arc::new(FakeSwitcher));
        let (primary, other) = (window::Id::unique(), window::Id::unique());
        for id in [primary, other] {
            let _ = lock.update(Message::Surface(id));
            let _ = lock.update(Message::Resized(id, Size::new(size.0, size.1)));
        }
        lock.set_clock(Clock {
            weekday: 4,
            day: 26,
            month: 11,
            hour: 22,
            minute: 47,
        });
        // The pictures of the lock, at the size of the snapshot (drawn at scale 2).
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lock");
        let pixels = ((size.0 * 2.0) as u32, (size.1 * 2.0) as u32);
        let fitted = |name| lock::background::fitted(&assets.join(name), pixels).unwrap();
        let pictures = lock::background::Pictures {
            dark: fitted(lock::background::DARK),
            light: fitted(lock::background::LIGHT),
        };
        let _ = lock.update(Message::Background(pictures));
        lock.set_now(Instant::now() + Duration::from_secs(2));
        Screen {
            lock,
            primary,
            other,
            pam,
            runner,
        }
    }

    fn snapshot(lock: &Lock, id: window::Id, size: (f32, f32), name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lock");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.png"));
        let written = dir.join(format!("{name}-tiny-skia.png"));
        let _ = std::fs::remove_file(&written);
        let mut ui = Simulator::with_size(lock::settings(), size, lock.view(id));
        let snapshot = ui.snapshot(&theme::theme()).unwrap();
        assert!(snapshot.matches_image(&path).unwrap());
        assert!(
            std::fs::metadata(&written).unwrap().len() > 10_000,
            "{name}"
        );
        written
    }

    /// Lays `frames` side by side, `columns` per row, each reduced to a quarter of its side,
    /// into the board `name`.
    fn board(frames: &[image::RgbaImage], columns: u32, name: &str) -> PathBuf {
        let (w, h) = (frames[0].width() / 4, frames[0].height() / 4);
        let rows = (frames.len() as u32).div_ceil(columns);
        let gap = 8;
        let mut sheet = image::RgbaImage::from_pixel(
            columns * (w + gap) + gap,
            rows * (h + gap) + gap,
            image::Rgba([16, 16, 16, 255]),
        );
        for (index, frame) in frames.iter().enumerate() {
            let small = image::imageops::resize(frame, w, h, image::imageops::FilterType::Triangle);
            let (x, y) = (index as u32 % columns, index as u32 / columns);
            image::imageops::overlay(
                &mut sheet,
                &small,
                i64::from(gap + x * (w + gap)),
                i64::from(gap + y * (h + gap)),
            );
        }
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("lock")
            .join(format!("{name}.png"));
        sheet.save(&path).unwrap();
        path
    }

    /// `picture` reduced to cover `size` and cut to it, centered: how the compositor draws it.
    fn cover(path: &std::path::Path, size: (u32, u32)) -> image::RgbaImage {
        let picture = lock::background::fitted(path, size).unwrap();
        let full = image::RgbaImage::from_raw(picture.width, picture.height, picture.rgba).unwrap();
        let (x, y) = ((full.width() - size.0) / 2, (full.height() - size.1) / 2);
        image::imageops::crop_imm(&full, x, y, size.0, size.1).to_image()
    }

    /// What the compositor shows while the curtain moves: `under`, and the curtain over it,
    /// down by `down` of the screen (`sherlock_ui::lock::curtain`, which the compositor draws
    /// with).
    fn curtained(
        under: &image::RgbaImage,
        curtain: &image::RgbaImage,
        down: f32,
    ) -> image::RgbaImage {
        let mut frame = under.clone();
        let top = -((1.0 - down) * curtain.height() as f32).round() as i64;
        image::imageops::overlay(&mut frame, curtain, 0, top);
        frame
    }

    /// The form comes with the pointer, and its animations end.
    fn show_form(s: &mut Screen) {
        let _ = s.lock.update(Message::Input(s.primary, Input::Pointer));
        assert!(s.lock.form_shown());
        s.lock.set_now(Instant::now() + Duration::from_secs(4));
    }

    fn key(s: &mut Screen, key: Key, text: &str) {
        let text = Some(Secret::new(text.to_owned()));
        let _ = s
            .lock
            .update(Message::Input(s.primary, Input::Key { key, text }));
    }

    /// Waits for the fake PAM's answer, as the runtime would.
    fn checked(s: &mut Screen, expected: Result<(), AuthError>) {
        for _ in 0..100 {
            if s.pam.0.lock().unwrap().len() == 1 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(*s.pam.0.lock().unwrap(), ["sam"]);
        let _ = s.lock.update(Message::Checked(expected));
    }

    /// The theme is a global of the process: the captures take it one at a time. Each one is a
    /// test of its own, so that a runner with a process per test (`cargo nextest`, the CI) draws
    /// them side by side; the single test took five minutes of the CI (lot Q-18b).
    static THEME: Mutex<()> = Mutex::new(());

    /// Each state in `which` on a screen of `size`, the files named with `suffix`.
    fn states(which: color::Theme, size: (f32, f32), suffix: &str) {
        let _one = THEME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        color::set_active(which);
        let mut s = screen(size);
        snapshot(&s.lock, s.primary, size, &format!("rest{suffix}"));
        show_form(&mut s);
        snapshot(&s.lock, s.primary, size, &format!("form{suffix}"));
        snapshot(&s.lock, s.other, size, &format!("other-screen{suffix}"));

        let _ = s
            .lock
            .update(Message::Typed(Secret::new("motdepas".into())));
        snapshot(&s.lock, s.primary, size, &format!("typing{suffix}"));
        let _ = s.lock.update(Message::ShowPassword);
        snapshot(&s.lock, s.primary, size, &format!("peek{suffix}"));
        let _ = s.lock.update(Message::ShowPassword);

        let _ = s.lock.update(Message::Submit);
        assert!(matches!(s.lock.phase(), Phase::Checking(_)));
        assert_eq!(s.lock.password_len(), 0, "the field empties at once");
        s.lock.set_now(Instant::now() + Duration::from_millis(4300));
        snapshot(&s.lock, s.primary, size, &format!("spinner{suffix}"));

        checked(&mut s, Err(AuthError::Refused));
        assert!(matches!(s.lock.phase(), Phase::Refused(..)));
        // In the middle of the shake.
        s.lock.set_now(Instant::now() + Duration::from_millis(4350));
        snapshot(&s.lock, s.primary, size, &format!("error{suffix}"));
        color::set_active(color::Theme::Dark);
    }

    #[test]
    fn the_states_render_in_the_dark_theme() {
        states(color::Theme::Dark, (1920.0, 1080.0), "");
    }

    #[test]
    fn the_states_render_in_the_light_theme() {
        states(color::Theme::Light, (1920.0, 1080.0), "-light");
    }

    #[test]
    fn the_states_render_on_a_small_screen_in_the_dark_theme() {
        states(color::Theme::Dark, (1366.0, 768.0), "-1366x768");
    }

    #[test]
    fn the_states_render_on_a_small_screen_in_the_light_theme() {
        states(color::Theme::Light, (1366.0, 768.0), "-1366x768-light");
    }

    /// The two other reference screens: the rest, the form and the second screen.
    #[test]
    fn the_rest_and_the_form_render_on_large_screens() {
        let _one = THEME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        color::set_active(color::Theme::Dark);
        for (size, name) in [
            ((2560.0 / 1.5, 1600.0 / 1.5), "2560x1600-scale-150"),
            ((1920.0, 1080.0), "3840x2160-scale-200"),
        ] {
            let mut s = screen(size);
            snapshot(&s.lock, s.primary, size, &format!("rest-{name}"));
            show_form(&mut s);
            snapshot(&s.lock, s.primary, size, &format!("form-{name}"));
            snapshot(&s.lock, s.other, size, &format!("other-screen-{name}"));
        }
    }

    /// The boards of the lock and of the unlock, at 1920 × 1080 in the dark theme, composed as
    /// the compositor shows them (lot D-24d): the last frame of the desktop, frozen, the curtain
    /// coming down over it, then the lock screen on the same picture, its elements one after the
    /// other (8 frames); once unlocked, the elements leaving in reverse order, then the curtain
    /// going up off the live desktop (6 frames). The desktop is a wallpaper of the desktop.
    #[test]
    #[ignore = "boards for the review: cargo test -p lock --test render -- --ignored boards"]
    fn boards_of_the_lock_and_the_unlock() {
        use sherlock_ui::lock::{CURTAIN, curtain};
        let size = (1920.0, 1080.0);
        let pixels = (1920, 1080);
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let desktop = cover(&root.join("wallpapers/first-clue.jpg"), pixels);
        let lock_picture = cover(&root.join("lock").join(lock::background::DARK), pixels);
        let mut s = arriving(size);
        let shot = |s: &Screen, name: &str| {
            image::open(snapshot(&s.lock, s.primary, size, name))
                .unwrap()
                .to_rgba8()
        };
        let ms = Duration::from_millis;
        let mut lock_frames = Vec::new();
        // The curtain comes down; the lock screen is not shown before it is down.
        for t in [0, 130, 260] {
            lock_frames.push(curtained(&desktop, &lock_picture, curtain(ms(t), true)));
        }
        for t in [400, 480, 560, 680, 1100] {
            s.lock.set_elapsed(ms(t).max(CURTAIN));
            lock_frames.push(shot(&s, &format!("lock-{t}ms")));
        }
        assert_eq!(lock_frames.len(), 8);
        board(&lock_frames, 4, "board-lock");

        s.lock.set_elapsed(Duration::from_secs(3));
        let _ = s.lock.update(Message::Typed(Secret::new(FAKE.into())));
        let _ = s.lock.update(Message::Submit);
        checked(&mut s, Ok(()));
        let leaving = Duration::from_secs(3);
        let mut unlock_frames = Vec::new();
        for t in [0, 120, 260, 500] {
            s.lock.set_elapsed(leaving + ms(t));
            unlock_frames.push(shot(&s, &format!("unlock-{t}ms")));
        }
        // Unlocked: the curtain goes up off the live desktop.
        for t in [150, CURTAIN.as_millis() as u64] {
            unlock_frames.push(curtained(&desktop, &lock_picture, curtain(ms(t), false)));
        }
        board(&unlock_frames, 3, "board-unlock");
    }

    #[test]
    fn the_right_password_unlocks_and_the_wrong_one_empties_the_field() {
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        let _ = s.lock.update(Message::Typed(Secret::new("faux".into())));
        let _ = s.lock.update(Message::Submit);
        checked(&mut s, Err(AuthError::Refused));
        assert_eq!(s.lock.password_len(), 0);
        // Typing again leaves the refusal.
        let _ = s.lock.update(Message::Typed(Secret::new(FAKE.into())));
        assert_eq!(s.lock.phase(), Phase::Typing);
        s.pam.0.lock().unwrap().clear();
        let _ = s.lock.update(Message::Submit);
        checked(&mut s, Ok(()));
        assert!(matches!(s.lock.phase(), Phase::Leaving(_)));
        // An empty field sends nothing to PAM, nor a field hidden with the form.
        let mut s = screen((1920.0, 1080.0));
        let _ = s.lock.update(Message::Submit);
        show_form(&mut s);
        let _ = s.lock.update(Message::Submit);
        assert_eq!(s.lock.phase(), Phase::Typing);
        assert!(s.pam.0.lock().unwrap().is_empty());
    }

    #[test]
    fn the_password_never_shows_in_a_message() {
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        let mut ui =
            Simulator::with_size(lock::settings(), (1920.0, 1080.0), s.lock.view(s.primary));
        let _ = ui.click(sherlock_ui::lock::screen::PASSWORD.get());
        let _ = ui.typewrite(FAKE);
        let messages: Vec<String> = ui.into_messages().map(|m| format!("{m:?}")).collect();
        assert!(messages.iter().any(|m| m == "Typed(***)"), "{messages:?}");
        assert!(messages.iter().all(|m| !m.contains("vrai")), "{messages:?}");
    }

    #[test]
    fn the_field_follows_the_screen_of_the_pointer() {
        let mut s = screen((1920.0, 1080.0));
        assert_eq!(s.lock.primary(), Some(s.primary));
        let _ = s.lock.update(Message::Here(s.other));
        assert_eq!(s.lock.primary(), Some(s.other));
    }

    /// Lot Q-62: the form fades out of its screen and in, rising, on the pointer's; what is
    /// typed stays; with « Réduire les animations », it jumps.
    #[test]
    fn the_form_goes_to_the_other_screen_in_a_fade_and_keeps_what_is_typed() {
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        let _ = s.lock.update(Message::Typed(Secret::new(FAKE.into())));
        let typed = s.lock.password_len();
        let start = s.lock.elapsed();
        let _ = s.lock.update(Message::Here(s.other));
        assert_eq!(
            s.lock.form_moving(s.primary),
            Some(1.0),
            "still shown where it was"
        );
        assert_eq!(s.lock.form_moving(s.other), Some(0.0));
        s.lock
            .set_elapsed(start + sherlock_ui::lock::screen::FORM_MOVE / 2);
        let (left, came) = (
            s.lock.form_moving(s.primary).unwrap(),
            s.lock.form_moving(s.other).unwrap(),
        );
        assert!(left < 0.5 && came > 0.5, "{left} {came}");
        // Both screens draw it meanwhile.
        let _ = s.lock.view(s.primary);
        let _ = s.lock.view(s.other);
        s.lock
            .set_elapsed(start + sherlock_ui::lock::screen::FORM_MOVE);
        assert_eq!(s.lock.form_moving(s.other), None, "arrived");
        assert_eq!(s.lock.password_len(), typed, "what was typed stays");
        // Reduced motion: it jumps.
        sherlock_ui::motion::set_reduced(true);
        let _ = s.lock.update(Message::Here(s.primary));
        assert_eq!(s.lock.form_moving(s.other), None);
        assert_eq!(s.lock.primary(), Some(s.primary));
        sherlock_ui::motion::set_reduced(false);
    }

    #[test]
    fn a_machine_button_asks_for_a_second_click() {
        let mut s = screen((1920.0, 1080.0));
        // Drawn once: the clock of the animations runs from the frames.
        let _ = s.lock.update(Message::Frame(Instant::now()));
        let _ = s.lock.update(Message::Machine(Machine::PowerOff));
        assert_eq!(s.lock.armed(), Some(Machine::PowerOff));
        assert!(s.runner.0.lock().unwrap().is_empty());
        std::thread::sleep(sherlock_ui::launcher::CONFIRM_DELAY);
        let _ = s.lock.update(Message::Machine(Machine::PowerOff));
        // Sherlock waves first, the screen fades to black, then the command runs (D-25i).
        assert!(s.runner.0.lock().unwrap().is_empty());
        assert_eq!(s.lock.mood(), Mood::Wave);
        let _ = s.lock.update(Message::Machine(Machine::Reboot));
        assert_eq!(s.lock.armed(), None, "nothing else while it leaves");
        let black = Instant::now() + Duration::from_secs(5);
        let _ = s.lock.update(Message::Frame(black));
        let _ = s.lock.update(Message::Frame(black));
        let _ = s
            .lock
            .update(Message::Frame(black + Duration::from_secs(1)));
        assert_eq!(*s.runner.0.lock().unwrap(), [Machine::PowerOff], "once");
        // Still there long after: the screen comes back.
        s.lock.set_now(black + Duration::from_secs(30));
        let _ = s.lock.update(Message::GiveUp);
        assert!(s.lock.departure().is_none());
    }

    /// The discreet line of the bottom corner (D-25i): Wi-Fi, « FR » and the battery, with the
    /// form, at two sizes; then the fade to black of a power off, halfway. `lock-status-1920`,
    /// `lock-status-1280`, `lock-departing`.
    #[test]
    fn the_status_line_shows_and_the_screen_fades_out_to_power_off() {
        use lock::status::{Battery, Network, Status};
        for size in [(1920.0, 1080.0), (1280.0, 800.0)] {
            let mut s = screen(size);
            show_form(&mut s);
            let _ = s.lock.update(Message::Status(Status {
                network: Network::Wireless(80),
                layout: "FR".into(),
                battery: Some(Battery {
                    percent: 72,
                    charging: false,
                    plugged: false,
                }),
            }));
            let name = format!("lock-status-{}", size.0 as u32);
            let written = snapshot(&s.lock, s.primary, size, &name);
            // The lower half, at a quarter of its side: small enough for the review.
            let full = image::open(&written).unwrap();
            let (w, h) = (full.width(), full.height());
            let half = full.crop_imm(0, h / 2, w, h / 2);
            let small = half.resize(w / 4, h / 8, image::imageops::FilterType::Triangle);
            small
                .save(written.with_file_name(format!("{name}-review.png")))
                .unwrap();
            {
                let mut ui = Simulator::with_size(lock::settings(), size, s.lock.view(s.primary));
                assert!(ui.find("FR").is_ok() && ui.find("72\u{202F}%").is_ok());
            }
            if size.0 < 1900.0 {
                continue;
            }
            let _ = s.lock.update(Message::Machine(Machine::PowerOff));
            std::thread::sleep(sherlock_ui::launcher::CONFIRM_DELAY);
            let _ = s.lock.update(Message::Machine(Machine::PowerOff));
            let departure = s.lock.departure().expect("leaving");
            let half =
                sherlock_ui::lock::screen::DEPART_WAVE + sherlock_ui::lock::screen::DEPART_FADE / 2;
            s.lock.set_elapsed(s.lock.elapsed() + half);
            assert!(departure.black(s.lock.elapsed()) > 0.1);
            snapshot(&s.lock, s.primary, size, "lock-departing");
        }
    }

    /// The toolkit unlocks on every clean exit: only PAM's acceptance may lead to `UnLock` and
    /// `iced::exit()`. A refusal, too many tries or PAM unavailable never leave the screen, even
    /// long after; and the source holds a single exit, in the branch of the acceptance.
    #[test]
    fn only_the_acceptance_of_pam_leaves_the_lock() {
        for error in [
            AuthError::Refused,
            AuthError::TooManyTries,
            AuthError::Unavailable("no PAM".into()),
        ] {
            let mut s = screen((1920.0, 1080.0));
            let _ = s.lock.update(Message::Checked(Err(error)));
            let later = Instant::now() + Duration::from_secs(60);
            let _ = s.lock.update(Message::Frame(later));
            assert!(matches!(s.lock.phase(), Phase::Refused(..)));
        }
        let mut s = screen((1920.0, 1080.0));
        let _ = s.lock.update(Message::Checked(Ok(())));
        assert!(matches!(s.lock.phase(), Phase::Leaving(_)));

        let sources = [
            include_str!("../src/app.rs"),
            include_str!("../src/lib.rs"),
            include_str!("../src/main.rs"),
            include_str!("../src/machine.rs"),
            include_str!("../src/pam.rs"),
        ];
        let count = |what: &str| {
            sources
                .iter()
                .map(|s| s.matches(what).count())
                .sum::<usize>()
        };
        assert_eq!(count("(iced::exit())"), 1, "a single clean exit");
        assert_eq!(count("Message::UnLock"), 1, "a single unlock");
        let app = sources[0];
        let exit = app.find("(iced::exit())").unwrap();
        let leaving = app[..exit].rfind("Phase::Leaving(at)").unwrap();
        assert!(
            exit - leaving < 1200,
            "the exit is in the branch of the acceptance"
        );
    }

    /// `step` gives the keyboard to the field again.
    fn focuses(s: &mut Screen, what: &str, step: impl FnOnce(&mut Screen)) {
        let before = s.lock.focus_requests();
        step(s);
        assert!(
            s.lock.focus_requests() > before,
            "{what}: the field keeps the keyboard"
        );
    }

    /// The field has the keyboard as soon as the form shows: when its surface comes, at its
    /// first size and at its first frame, without a click.
    #[test]
    fn the_field_has_the_keyboard_as_soon_as_the_lock_shows() {
        let mut s = arriving((1920.0, 1080.0));
        assert!(
            s.lock.focus_requests() >= 2,
            "the surface and its first size"
        );
        focuses(&mut s, "the first frame", |s| {
            let _ = s.lock.update(Message::Frame(Instant::now()));
        });
        // The keys typed during the entrance go into the field: it takes them at once.
        s.lock.set_elapsed(sherlock_ui::lock::CURTAIN);
        let size = (1920.0, 1080.0);
        let mut ui = Simulator::with_size(lock::settings(), size, s.lock.view(s.primary));
        let _ = ui.click(sherlock_ui::lock::screen::PASSWORD.get());
        let _ = ui.typewrite("ab");
        let typed = ui
            .into_messages()
            .filter(|m| matches!(m, Message::Typed(_)))
            .count();
        assert_eq!(typed, 2, "both keys reach the field during the entrance");
    }

    /// The field keeps the keyboard: after a wrong password (emptied, shaking), after a click
    /// on the eye, on a machine button or anywhere on the screen.
    #[test]
    fn the_field_keeps_the_keyboard() {
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        focuses(&mut s, "a wrong password", |s| {
            let _ = s.lock.update(Message::Typed(Secret::new("faux".into())));
            let _ = s.lock.update(Message::Submit);
            checked(s, Err(AuthError::Refused));
        });
        assert_eq!(s.lock.password_len(), 0);
        assert!(matches!(s.lock.phase(), Phase::Refused(..)));
        focuses(&mut s, "the eye", |s| {
            let _ = s.lock.update(Message::ShowPassword);
        });
        focuses(&mut s, "a machine button", |s| {
            let _ = s.lock.update(Message::Machine(Machine::Reboot));
        });
        focuses(&mut s, "a click on the screen", |s| {
            let _ = s.lock.update(Message::Pressed(s.primary));
        });
        assert!(s.runner.0.lock().unwrap().is_empty(), "one click only arms");
    }

    /// The form back after its 20 s away: the field has the keyboard, the letter that brought
    /// it is in it.
    #[test]
    fn the_form_back_after_a_while_has_the_keyboard() {
        let mut s = screen((1920.0, 1080.0));
        assert!(!s.lock.form_shown());
        focuses(&mut s, "the form back", |s| key(s, Key::Other, "p"));
        assert!(s.lock.form_shown());
        assert_eq!(s.lock.password_len(), 1);
    }

    /// Escape empties the field and keeps the form and the keyboard; on an empty field, it
    /// sends the form away. Tab moves the focus without typing nor sending the form away.
    #[test]
    fn escape_empties_the_field_and_tab_moves_the_focus() {
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        let _ = s.lock.update(Message::Typed(Secret::new("abc".into())));
        focuses(&mut s, "Escape", |s| key(s, Key::Escape, "\u{1b}"));
        assert_eq!(s.lock.password_len(), 0);
        assert!(s.lock.form_shown());
        key(&mut s, Key::Tab { back: false }, "\t");
        key(&mut s, Key::Tab { back: true }, "\t");
        assert!(s.lock.form_shown());
        assert_eq!(s.lock.password_len(), 0);
        key(&mut s, Key::Escape, "\u{1b}");
        assert!(!s.lock.form_shown());
    }

    /// The form comes with the lock, its elements once the curtain of the compositor is down;
    /// Sherlock waves.
    #[test]
    fn the_form_comes_with_the_lock() {
        let s = arriving((1920.0, 1080.0));
        assert!(s.lock.form_shown());
        assert_eq!(s.lock.mood(), Mood::Wave);
    }

    /// While keys come in the field, Sherlock looks down at it, eyes closed or peeking; about
    /// 1.5 s after the last one, he looks ahead again.
    #[test]
    fn sherlock_looks_at_the_field_while_typing() {
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        assert!(!s.lock.looks_at_field());
        let _ = s.lock.update(Message::Typed(Secret::new("ab".into())));
        assert!(s.lock.looks_at_field());
        assert_eq!(s.lock.mood(), Mood::EyesClosed);
        let _ = s.lock.update(Message::ShowPassword);
        assert!(s.lock.looks_at_field());
        assert_eq!(s.lock.mood(), Mood::Peek);
        s.lock.set_now(
            Instant::now()
                + Duration::from_secs(4)
                + sherlock_ui::lock::screen::TYPING_GAZE
                + Duration::from_millis(50),
        );
        assert!(!s.lock.looks_at_field());
        assert_eq!(s.lock.mood(), Mood::Peek, "the mood stays");
    }

    #[test]
    fn a_letter_brings_the_form_and_starts_the_password() {
        let mut s = screen((1920.0, 1080.0));
        assert!(!s.lock.form_shown());
        key(&mut s, Key::Other, "p");
        assert!(s.lock.form_shown());
        assert_eq!(s.lock.password_len(), 1, "the letter is not lost");
        assert_eq!(s.lock.mood(), Mood::EyesClosed);
        // Once shown, the keys go to the field itself, not twice.
        key(&mut s, Key::Other, "a");
        assert_eq!(s.lock.password_len(), 1);
    }

    #[test]
    fn space_and_enter_only_bring_the_form() {
        for (k, text) in [(Key::Space, " "), (Key::Enter, "\r")] {
            let mut s = screen((1920.0, 1080.0));
            key(&mut s, k, text);
            assert!(s.lock.form_shown());
            assert_eq!(s.lock.password_len(), 0);
            assert_eq!(s.lock.phase(), Phase::Typing, "Enter sends nothing to PAM");
            assert_eq!(s.lock.mood(), Mood::Wave);
        }
    }

    #[test]
    fn without_input_the_form_leaves_and_the_field_empties() {
        let mut s = screen((1920.0, 1080.0));
        key(&mut s, Key::Other, "p");
        let _ = s.lock.update(Message::ShowPassword);
        let quiet = sherlock_ui::lock::screen::FORM_TIMEOUT + Duration::from_secs(3);
        let boot = Duration::from_secs(100);
        let _ = s.lock.update(Message::Tick(Instant::now() + quiet, boot));
        assert!(!s.lock.form_shown());
        assert_eq!(s.lock.password_len(), 0);
        // Escape sends it away too.
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        key(&mut s, Key::Escape, "\u{1b}");
        assert!(!s.lock.form_shown());
    }

    #[test]
    fn sherlock_follows_the_field() {
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        assert_eq!(s.lock.mood(), Mood::Wave);
        let _ = s.lock.update(Message::Typed(Secret::new("ab".into())));
        assert_eq!(s.lock.mood(), Mood::EyesClosed);
        let _ = s.lock.update(Message::ShowPassword);
        assert_eq!(s.lock.mood(), Mood::Peek);
        let _ = s.lock.update(Message::ShowPassword);
        let _ = s.lock.update(Message::Typed(Secret::default()));
        assert_eq!(s.lock.mood(), Mood::Idle, "eyes open again, on the field");
        let _ = s.lock.update(Message::Typed(Secret::new(FAKE.into())));
        let _ = s.lock.update(Message::Submit);
        assert_eq!(s.lock.mood(), Mood::Think);
        checked(&mut s, Ok(()));
        assert_eq!(s.lock.mood(), Mood::Success);
    }

    #[test]
    fn nothing_typed_survives_the_sleep() {
        // « Veille » confirmed with the field filled and the password shown.
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        let _ = s.lock.update(Message::Typed(Secret::new("presque".into())));
        let _ = s.lock.update(Message::ShowPassword);
        let _ = s.lock.update(Message::Machine(Machine::Sleep));
        std::thread::sleep(sherlock_ui::launcher::CONFIRM_DELAY);
        let _ = s.lock.update(Message::Machine(Machine::Sleep));
        assert_eq!(*s.runner.0.lock().unwrap(), [Machine::Sleep]);
        assert!(!s.lock.form_shown(), "the form leaves");
        assert_eq!(s.lock.password_len(), 0, "the field is empty at wake-up");
        assert_eq!(s.lock.mood(), Mood::Sleep);
        // Shown again, the eye is closed.
        show_form(&mut s);
        let _ = s.lock.update(Message::Typed(Secret::new("x".into())));
        assert_eq!(s.lock.mood(), Mood::EyesClosed, "not Peek: the eye closed");

        // The lid closed: the monotonic clock stops, the time since boot jumps.
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        let now = Instant::now() + Duration::from_secs(4);
        let boot = Duration::from_secs(1000);
        let _ = s.lock.update(Message::Tick(now, boot));
        let _ = s.lock.update(Message::Typed(Secret::new("presque".into())));
        let _ = s.lock.update(Message::Tick(
            now + Duration::from_secs(1),
            boot + Duration::from_secs(1),
        ));
        assert!(s.lock.form_shown(), "a regular tick changes nothing");
        assert_eq!(s.lock.password_len(), 7);
        let woken = boot + Duration::from_secs(3600);
        let _ = s
            .lock
            .update(Message::Tick(now + Duration::from_secs(2), woken));
        assert!(!s.lock.form_shown());
        assert_eq!(s.lock.password_len(), 0, "the field is empty at wake-up");
    }

    #[test]
    fn the_first_key_never_shows_in_a_message() {
        let input = Input::Key {
            key: Key::Other,
            text: Some(Secret::new("q".into())),
        };
        let shown = format!("{:?}", Message::Input(iced::window::Id::unique(), input));
        assert!(shown.contains("***") && !shown.contains('q'), "{shown}");
    }

    #[test]
    fn the_rescue_mode_unlocks_with_pam_and_keeps_its_field() {
        let (pam, runner) = (
            Arc::new(FakePam::default()),
            Arc::new(FakeRunner::default()),
        );
        let mut lock = Lock::new("sam".into(), pam.clone(), runner.clone()).rescue();
        let id = window::Id::unique();
        let _ = lock.update(Message::Surface(id));
        let _ = lock.update(Message::Resized(id, Size::new(1366.0, 768.0)));
        assert!(lock.form_shown(), "the field shows at once");
        lock.set_now(Instant::now() + Duration::from_secs(2));
        snapshot(&lock, id, (1366.0, 768.0), "rescue");
        // Escape and a long quiet do not send the field away.
        let escape = Input::Key {
            key: Key::Escape,
            text: None,
        };
        let _ = lock.update(Message::Input(id, escape));
        let quiet = Instant::now() + sherlock_ui::lock::screen::FORM_TIMEOUT * 2;
        let _ = lock.update(Message::Tick(quiet, Duration::from_secs(10)));
        assert!(lock.form_shown());
        let mut s = Screen {
            lock,
            primary: id,
            other: window::Id::unique(),
            pam,
            runner,
        };
        // A wrong password is refused, the right one unlocks: PAM as in the normal mode.
        let _ = s.lock.update(Message::Typed(Secret::new("faux".into())));
        let _ = s.lock.update(Message::Submit);
        checked(&mut s, Err(AuthError::Refused));
        assert_eq!(s.lock.password_len(), 0);
        s.pam.0.lock().unwrap().clear();
        let _ = s.lock.update(Message::Typed(Secret::new(FAKE.into())));
        let _ = s.lock.update(Message::Submit);
        checked(&mut s, Ok(()));
        assert!(matches!(s.lock.phase(), Phase::Leaving(_)));
    }

    thread_local! {
        /// The time of the world for `revealing_input_keeps_the_form`.
        static WALL: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
    }

    fn wall() -> Instant {
        WALL.with(|w| w.get()).unwrap()
    }

    /// The bug of Q-44: at rest, neither frames nor ticks come, so the clock of the lock stops.
    /// The input that brings the form, a minute later, must count from the time of the world:
    /// otherwise Sherlock shows at once, without his spring, and leaves at the next tick.
    #[test]
    fn revealing_input_keeps_the_form() {
        let inputs = [
            ("space", Some((Key::Space, " ")), 0),
            ("letter", Some((Key::Other, "p")), 1),
            ("enter", Some((Key::Enter, "\r")), 0),
            ("click", None, 0),
        ];
        for (name, input, typed) in inputs {
            let mut s = screen((1920.0, 1080.0));
            assert!(!s.lock.form_shown());
            // The first frame came with the lock, long before.
            let _ = s
                .lock
                .update(Message::Frame(Instant::now() + Duration::from_secs(3)));
            let at = Instant::now() + Duration::from_secs(60);
            WALL.with(|w| w.set(Some(at)));
            s.lock.set_wall(wall);
            match input {
                Some((k, text)) => key(&mut s, k, text),
                None => {
                    let _ = s.lock.update(Message::Input(s.primary, Input::Pointer));
                }
            }
            assert!(s.lock.form_shown(), "{name}");
            // The bubble grows with its spring from the input on.
            let _ = s
                .lock
                .update(Message::Frame(at + Duration::from_millis(30)));
            let bubble = s.lock.presence(1);
            assert!(
                bubble > 0.0 && bubble < 0.9,
                "{name}: the entrance plays ({bubble})"
            );
            // The ticks start again with the form: it stays.
            for (second, boot) in [(1, 100), (2, 101), (5, 104)] {
                let tick = at + Duration::from_secs(second);
                let _ = s
                    .lock
                    .update(Message::Tick(tick, Duration::from_secs(boot)));
                assert!(s.lock.form_shown(), "{name}: still shown after {second} s");
            }
            let _ = s.lock.update(Message::Frame(at + Duration::from_secs(5)));
            assert_eq!(s.lock.presence(1), 1.0, "{name}: the entrance ends");
            assert_eq!(s.lock.presence(3), 1.0, "{name}: the pill is up");
            assert_eq!(s.lock.password_len(), typed, "{name}: a letter is not lost");
        }
    }

    /// `text` is on the screen `id` of `lock`.
    fn shows(lock: &Lock, id: window::Id, text: &str) -> bool {
        let mut ui = Simulator::with_size(lock::settings(), (1920.0, 1080.0), lock.view(id));
        ui.find(text).is_ok()
    }

    /// « Changer d'utilisateur » (ADR 0056, lot D-24n): the button, first of the bottom row,
    /// asks for the switch, once at a time; a switch that could not happen says why under the
    /// pill until something is typed; once another console shows, the form leaves, empty.
    #[test]
    fn the_switch_user_button_asks_for_the_switch_and_says_why_it_could_not() {
        let size = (1920.0, 1080.0);
        let mut s = screen(size);
        show_form(&mut s);
        let mut ui = Simulator::with_size(lock::settings(), size, s.lock.view(s.primary));
        let _ = ui.click(lock::app::switch_user_button()).unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages.iter().any(|m| matches!(m, Message::SwitchUser)),
            "{messages:?}"
        );
        let _ = s.lock.update(Message::SwitchUser);
        assert!(s.lock.switching());
        let _ = s.lock.update(Message::Switched(Switched::NoRoom));
        assert!(!s.lock.switching());
        assert!(shows(
            &s.lock,
            s.primary,
            "Cinq autres sessions sont déjà ouvertes. Ferme-en une d'abord."
        ));
        snapshot(&s.lock, s.primary, size, "switch-no-room");
        // A key clears it.
        let _ = s.lock.update(Message::Typed(Secret::new("m".into())));
        assert!(!shows(
            &s.lock,
            s.primary,
            "Cinq autres sessions sont déjà ouvertes. Ferme-en une d'abord."
        ));
        // Refused by polkit: said too.
        let _ = s.lock.update(Message::SwitchUser);
        let _ = s.lock.update(Message::Switched(Switched::Failed));
        assert!(shows(
            &s.lock,
            s.primary,
            "Impossible de changer d'utilisateur. Réessaie."
        ));
        // Switched: the form leaves and the field empties, as for the sleep.
        let _ = s.lock.update(Message::SwitchUser);
        let _ = s.lock.update(Message::Switched(Switched::Done));
        assert!(!s.lock.form_shown());
        assert_eq!(s.lock.password_len(), 0);
        assert_eq!(s.lock.phase(), Phase::Typing);
    }

    /// No switch while the machine leaves, and none in the rescue mode, which has no button.
    #[test]
    fn no_switch_while_leaving_nor_in_the_rescue_mode() {
        let size = (1920.0, 1080.0);
        let mut s = screen(size);
        show_form(&mut s);
        let _ = s.lock.update(Message::Machine(Machine::PowerOff));
        std::thread::sleep(sherlock_ui::launcher::CONFIRM_DELAY);
        let _ = s.lock.update(Message::Machine(Machine::PowerOff));
        assert!(s.lock.departure().is_some());
        let _ = s.lock.update(Message::SwitchUser);
        assert!(!s.lock.switching());

        let pam = Arc::new(FakePam::default());
        let mut rescue = Lock::new("sam".into(), pam, Arc::new(FakeRunner::default()))
            .with_switcher(Arc::new(FakeSwitcher))
            .rescue();
        let id = window::Id::unique();
        let _ = rescue.update(Message::Surface(id));
        let _ = rescue.update(Message::SwitchUser);
        assert!(!rescue.switching());
        assert!(!shows(&rescue, id, "Changer d'utilisateur"));
    }

    /// The button in English, a language of the session (`LANGUAGE=en`).
    #[test]
    fn the_switch_user_button_speaks_english() {
        sherlock_ui::i18n::set_thread_language(Some(sherlock_ui::i18n::Language::English));
        let size = (1920.0, 1080.0);
        let mut s = screen(size);
        show_form(&mut s);
        assert!(shows(&s.lock, s.primary, "Switch user"));
        snapshot(&s.lock, s.primary, size, "switch-user-en");
        sherlock_ui::i18n::set_thread_language(None);
    }

    /// Powering off with other sessions open (ADR 0056 amended, lot D-24r): the warning and the
    /// administrator's password in place of the pill; a refusal says so; Escape goes back; the
    /// password accepted, the screen leaves without running the command again (logind stops the
    /// machine).
    #[test]
    fn powering_off_with_other_sessions_asks_an_administrator() {
        let size = (1920.0, 1080.0);
        let mut s = screen(size);
        show_form(&mut s);
        let _ = s.lock.update(Message::AdminNeeded(Machine::PowerOff, true));
        assert!(s.lock.admin().is_some());
        assert!(shows(
            &s.lock,
            s.primary,
            "D'autres sessions sont ouvertes. Éteindre l'ordinateur les fermera sans enregistrer leur travail."
        ));
        snapshot(&s.lock, s.primary, size, "admin-power-off");
        let admin = |m| Message::Admin(lock::admin::Message::Typed(Secret::new(m)));
        let _ = s.lock.update(admin("x".into()));
        let _ = s.lock.update(Message::Admin(lock::admin::Message::Submit));
        assert!(s.lock.admin().unwrap().checking());
        let refused = Err(lock::admin::Refused::Wrong);
        let _ = s
            .lock
            .update(Message::Admin(lock::admin::Message::Done(refused)));
        assert!(shows(
            &s.lock,
            s.primary,
            "Mot de passe refusé. Saisis celui d'un administrateur."
        ));
        snapshot(&s.lock, s.primary, size, "admin-refused");
        // Escape: back to the session's password, nothing left of the other one.
        key(&mut s, Key::Escape, "\u{1b}");
        assert!(s.lock.admin().is_none());
        assert!(s.lock.form_shown());
        // Accepted: Sherlock waves, the screen goes black, and the command does not run again.
        let _ = s.lock.update(Message::AdminNeeded(Machine::PowerOff, true));
        let _ = s.lock.update(admin("x".into()));
        let _ = s.lock.update(Message::Admin(lock::admin::Message::Submit));
        let _ = s
            .lock
            .update(Message::Admin(lock::admin::Message::Done(Ok(()))));
        assert!(s.lock.admin().is_none());
        assert_eq!(s.lock.mood(), Mood::Wave);
        s.lock.set_now(Instant::now() + Duration::from_secs(30));
        let _ = s
            .lock
            .update(Message::Frame(Instant::now() + Duration::from_secs(30)));
        assert!(
            s.runner.0.lock().unwrap().is_empty(),
            "logind already stops it"
        );
    }

    /// Without other sessions, logind needs nothing: the power off goes as before.
    #[test]
    fn powering_off_alone_needs_no_administrator() {
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        let _ = s.lock.update(Message::AdminNeeded(Machine::Reboot, false));
        assert!(s.lock.admin().is_none());
        assert_eq!(s.lock.departure().map(|d| d.machine), Some(Machine::Reboot));
    }

    /// The warning in English.
    #[test]
    fn the_administrators_form_speaks_english() {
        sherlock_ui::i18n::set_thread_language(Some(sherlock_ui::i18n::Language::English));
        let mut s = screen((1920.0, 1080.0));
        show_form(&mut s);
        let _ = s.lock.update(Message::AdminNeeded(Machine::Reboot, true));
        assert!(shows(
            &s.lock,
            s.primary,
            "Other sessions are open. Restarting the computer closes them without saving their work."
        ));
        assert!(shows(&s.lock, s.primary, "Cancel"));
        sherlock_ui::i18n::set_thread_language(None);
    }
}
