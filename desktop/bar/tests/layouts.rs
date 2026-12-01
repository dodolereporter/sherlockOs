//! The keyboard layout menu of the bar (lot I-02e), as macOS's Input menu: shown only with
//! several layouts, the one in use among the indicators, its menu under it with the one in use
//! checked; a pick goes to the compositor. `layouts-<language>.png` in `target/tmp`: the right
//! half of the bar on the desktop, the menu open under its button.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use bar::app::{Bar, Message};
    use bar::dbusmenu::Toggle;
    use bar::source::clock::LocalTime;
    use bar::source::workspaces::{Desktop, Layouts};
    use iced::window::Id;
    use iced_test::simulator::Simulator;
    use sherlock_ui::i18n::{Language, set_thread_language};
    use sherlock_ui::{color, metrics, theme};

    const SCREEN: (u32, u32) = (1920, 1080);

    fn bar_size() -> (u32, u32) {
        let width = SCREEN.0 - 2 * metrics::TOP_BAR_MARGIN_SIDE as u32;
        (width, metrics::TOP_BAR_HEIGHT as u32)
    }

    /// A bar of a session with `layouts`, the first one in use.
    fn bar_with(layouts: &str) -> Bar {
        let mut state = Bar::default();
        let surface = Id::unique();
        let (width, height) = (SCREEN.0 as f32, SCREEN.1 as f32);
        let mut desktop = Desktop::placeholder(Some("Code,Web,Jeu"), Some("Inquiry"));
        desktop.keyboard = Layouts::parse(layouts, "", 0);
        let messages = [
            Message::Surface(surface),
            Message::Output(surface, None, Some((width, height))),
            Message::Resized(surface, width - 2.0 * metrics::TOP_BAR_MARGIN_SIDE),
            Message::Clock(LocalTime {
                year: 2026,
                weekday: 6,
                day: 28,
                month: 11,
                hour: 18,
                minute: 5,
                second: 0,
            }),
            Message::Desktop(desktop),
        ];
        for message in messages {
            let _ = state.update(message);
        }
        state
    }

    fn render(view: iced::Element<'_, Message>, size: (u32, u32), name: &str) -> image::RgbaImage {
        let mut ui = Simulator::with_size(bar::settings(), (size.0 as f32, size.1 as f32), view);
        let snapshot = ui.snapshot(&theme::theme()).unwrap();
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
        let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
        let written = path.with_file_name(format!("{name}-{renderer}.png"));
        let _ = std::fs::remove_file(&written);
        let _ = snapshot.matches_image(&path).unwrap();
        image::open(&written).unwrap().to_rgba8()
    }

    /// Where the button of the layout is drawn: what the bar learns at its first redraw.
    fn locate_button(state: &mut Bar) -> iced::Rectangle {
        let size = (bar_size().0 as f32, bar_size().1 as f32);
        let mut ui = Simulator::with_size(bar::settings(), size, state.view_bar());
        let redraw = iced::Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        ));
        let _ = ui.simulate([redraw]);
        let bounds = ui
            .into_messages()
            .find_map(|m| match m {
                Message::KeyboardButton(bounds) => Some(bounds),
                _ => None,
            })
            .expect("the button says where it is");
        let _ = state.update(Message::KeyboardButton(bounds));
        bounds
    }

    /// The right half of the bar on the desktop, the open menu under the button.
    fn screen(state: &Bar, name: &str) -> PathBuf {
        let bar = render(state.view_bar(), bar_size(), &format!("{name}-bar"));
        let scale = i64::from(bar.width() / bar_size().0);
        let desktop = color::palette().desktop;
        let height = 260;
        let mut out = image::RgbaImage::from_pixel(
            SCREEN.0 * scale as u32,
            height * scale as u32,
            image::Rgba([desktop.r, desktop.g, desktop.b, 255]),
        );
        let (bar_x, bar_y) = (
            metrics::TOP_BAR_MARGIN_SIDE as i64,
            metrics::TOP_BAR_MARGIN_TOP as i64,
        );
        image::imageops::overlay(&mut out, &bar, bar_x * scale, bar_y * scale);
        let level = state.global.levels.first().expect("the menu is open");
        let menu = render(state.view(level.popup), level.size, &format!("{name}-menu"));
        let margins = bar::global_menu::margins(false, false);
        let anchor = state.global.item.as_ref().map(|m| m.anchor);
        let Some(bar::global_menu::Anchor::Bar(at)) = anchor else {
            panic!("the menu hangs from the bar");
        };
        let x = bar_x + (at - margins.left) as i64;
        let y = bar_y + metrics::TOP_BAR_HEIGHT as i64;
        image::imageops::overlay(&mut out, &menu, x * scale, y * scale);
        let left = (i64::from(SCREEN.0) / 2) * scale;
        let out = image::imageops::crop_imm(
            &out,
            left as u32,
            0,
            out.width() - left as u32,
            out.height(),
        )
        .to_image();
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
        out.save(&path).unwrap();
        path
    }

    /// The bar shows `text`.
    fn shows(state: &Bar, text: &str) -> bool {
        let size = (bar_size().0 as f32, bar_size().1 as f32);
        let mut ui = Simulator::with_size(bar::settings(), size, state.view_bar());
        ui.find(text).is_ok()
    }

    #[test]
    fn a_single_layout_shows_no_menu() {
        let mut state = bar_with("fr");
        assert!(!shows(&state, "FR"), "no layout among the indicators");
        let _ = state.update(Message::ToggleKeyboardMenu);
        assert!(!state.keyboard_menu_open());
    }

    #[test]
    fn several_layouts_show_the_one_in_use_and_its_menu_in_both_languages() {
        for (language, name, labels) in [
            (
                Language::French,
                "layouts-fr",
                ["Français", "Anglais (États-Unis)"],
            ),
            (Language::English, "layouts-en", ["French", "English (US)"]),
        ] {
            set_thread_language(Some(language));
            let mut state = bar_with("fr,us");
            assert!(
                shows(&state, "FR"),
                "the layout in use among the indicators"
            );
            let button = locate_button(&mut state);
            let _ = state.update(Message::ToggleKeyboardMenu);
            assert!(state.keyboard_menu_open());
            let root = state
                .global
                .item
                .as_ref()
                .and_then(|m| m.root.clone())
                .unwrap();
            let shown: Vec<_> = root.shown().map(|i| (i.label.clone(), i.toggle)).collect();
            assert_eq!(
                shown,
                [
                    (labels[0].to_owned(), Toggle::Radio(true)),
                    (labels[1].to_owned(), Toggle::Radio(false)),
                ]
            );
            let later = std::time::Instant::now() + std::time::Duration::from_secs(10);
            let _ = state.update(Message::Frame(later));
            // Under the button, never past the bar's right end.
            let at = match state.global.item.as_ref().map(|m| m.anchor) {
                Some(bar::global_menu::Anchor::Bar(at)) => at,
                _ => panic!("the menu hangs from the bar"),
            };
            let menu = state.global.levels.first().map(|l| l.width).unwrap();
            assert!(at <= button.x && at + menu <= bar_size().0 as f32);
            let path = screen(&state, name);
            assert!(std::fs::metadata(&path).unwrap().len() > 10_000);
            // The second one picked: the menu closes, the compositor is asked (not connected
            // here), and its answer moves the check.
            let _ = state.update(Message::PickEntry(0, 1));
            let later = std::time::Instant::now() + std::time::Duration::from_secs(10);
            let _ = state.update(Message::Frame(later));
            assert!(!state.keyboard_menu_open());
            let mut desktop = state.desktop.clone().unwrap();
            desktop.keyboard = Layouts::parse("fr,us", "", 1);
            let _ = state.update(Message::Desktop(desktop));
            assert!(shows(&state, "US"));
            // A second click closes the menu it opened.
            let _ = state.update(Message::ToggleKeyboardMenu);
            assert!(state.keyboard_menu_open());
            let _ = state.update(Message::ToggleKeyboardMenu);
            let _ = state.update(Message::Frame(later + std::time::Duration::from_secs(10)));
            assert!(!state.keyboard_menu_open());
        }
        set_thread_language(None);
    }
}
