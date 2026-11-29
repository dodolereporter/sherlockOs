//! Sherlock's companion (lot A-24d): what it shows of each state, shown and taken away with
//! `companion` of `sherlock.conf`, dragged, hidden by its button. Captures `companion-*` in
//! `target/tmp`.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use companion::{Companion, Files, Message, Place, mood};
    use iced::Point;
    use iced::window::Id;
    use iced_test::simulator::Simulator;
    use sherlock_3d::Mood;
    use sherlock_state::State;
    use sherlock_ui::theme;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("companion-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn companion(dir: &std::path::Path) -> Companion {
        Companion::new(Files {
            settings: Some(dir.join("sherlock.conf")),
            state: Some(dir.join("state")),
            place: Some(dir.join("companion")),
        })
    }

    #[test]
    fn each_state_has_its_mood() {
        assert_eq!(mood(State::Rest), Mood::Idle);
        assert_eq!(mood(State::Thinking), Mood::Think);
        assert_eq!(mood(State::WaitingConsent), Mood::Peek);
        assert_eq!(mood(State::Alert), Mood::Peek);
        assert_eq!(mood(State::Success), Mood::Success);
        assert_eq!(mood(State::Failure), Mood::Sorry);
    }

    #[test]
    fn it_comes_and_goes_with_its_setting_and_its_button_hides_it() {
        let dir = temp("show");
        std::fs::write(dir.join("sherlock.conf"), "# Mine\nbar = off\n").unwrap();
        let mut companion = companion(&dir);
        assert!(
            companion.surface.is_none(),
            "nothing before the setting is read"
        );
        let _ = companion.update(Message::Follow(State::Thinking, true));
        assert!(companion.shown && companion.surface.is_some());
        assert_eq!(companion.state, State::Thinking);
        let _ = companion.update(Message::Follow(State::Rest, false));
        assert!(!companion.shown && companion.surface.is_none());
        let _ = companion.update(Message::Follow(State::Rest, true));
        assert!(companion.surface.is_some());
        // Its button: gone, and `companion = off` written, the rest of the file kept.
        companion::hide(&dir.join("sherlock.conf")).unwrap();
        let text = std::fs::read_to_string(dir.join("sherlock.conf")).unwrap();
        assert!(
            text.contains("# Mine") && text.contains("bar = off"),
            "{text}"
        );
        assert!(text.contains("companion = off"), "{text}");
        let read = desktop_config::sherlock::Config::read(&dir.join("sherlock.conf")).unwrap();
        assert!(!read.companion && !read.bar && read.panel);
        let _ = companion.update(Message::Hide);
        assert!(!companion.shown && companion.surface.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_drag_moves_it_and_its_place_is_kept() {
        let dir = temp("drag");
        let mut companion = companion(&dir);
        let _ = companion.update(Message::Follow(State::Rest, true));
        let start = companion.place;
        // Pressed in the middle of the bubble, moved left and up: the surface follows.
        let _ = companion.update(Message::Moved(Point::new(60.0, 60.0)));
        let _ = companion.update(Message::Pressed);
        let _ = companion.update(Message::Moved(Point::new(10.0, 40.0)));
        assert_eq!(
            companion.place,
            Place {
                right: start.right + 50,
                bottom: start.bottom + 20
            }
        );
        let _ = companion.update(Message::Released);
        assert!(!companion.dragged);
        let file = dir.join("companion");
        for _ in 0..50 {
            if file.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(companion::place::read(&file), companion.place);
        // A press without a move keeps it where it is.
        let before = companion.place;
        let _ = companion.update(Message::Pressed);
        let _ = companion.update(Message::Released);
        assert_eq!(companion.place, before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The companion at rest, then the pointer over it with its button, then thinking:
    /// `companion-rest`, `companion-hovered`, `companion-thinking`.
    #[test]
    fn captures_of_the_companion() {
        let dir = temp("captures");
        let mut companion = companion(&dir);
        let _ = companion.update(Message::Follow(State::Rest, true));
        let side = companion::side() as f32;
        for (name, state, hovered) in [
            ("companion-rest", State::Rest, false),
            ("companion-hovered", State::Rest, true),
            ("companion-thinking", State::Thinking, false),
        ] {
            let _ = companion.update(Message::Follow(state, true));
            let _ = companion.update(Message::Hovered(hovered));
            let mut ui = Simulator::with_size(
                launcher::settings(),
                (side, side),
                companion.view(Id::unique()),
            );
            let snapshot = ui.snapshot(&theme::theme()).unwrap();
            let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
            assert!(snapshot.matches_image(&path).unwrap());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
