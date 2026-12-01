//! Every page at the keyboard, as iced runs it: Tab walks its controls in their visual order
//! (top to bottom, then left to right), Enter presses the focused one, the focus ring shows,
//! and the keys no control takes answer the page (Enter) or go back (Escape). The interface is
//! laid out and drawn without a screen, made-up disks; the pictures of the focus go to
//! `target/tmp/installer/`.

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use iced::advanced::widget::operation::{Focusable, Operation, Outcome};
    use iced::advanced::widget::{self, Id};
    use iced::keyboard::{self, Key, key::Named};
    use iced::{Event, Rectangle, Size, mouse};
    use iced_test::core::renderer::Headless;
    use iced_test::renderer::Renderer;
    use iced_test::runtime::UserInterface;
    use iced_test::runtime::user_interface::Cache;
    use install_engine::disks::{Disk, Kind, Partition};
    use installer::app::{Installer, Message};
    use installer::keys::Press;
    use installer::model::Page;
    use sherlock_ui::focus::Direction;
    use sherlock_ui::{i18n, theme};

    const GIB: u64 = 1 << 30;
    const SIZE: Size = Size::new(1920.0, 1080.0);

    fn installer() -> Installer {
        let windows = Partition {
            path: PathBuf::from("/dev/nvme0n1p3"),
            bytes: 400 * GIB,
            fstype: Some("ntfs".into()),
            label: None,
            kind: Kind::Windows,
        };
        let disks = vec![
            Disk {
                path: PathBuf::from("/dev/nvme0n1"),
                model: "SSD NVMe".into(),
                bytes: 1000 * GIB,
                removable: false,
                partitions: vec![windows],
            },
            Disk {
                path: PathBuf::from("/dev/sda"),
                model: "USB".into(),
                bytes: 64 * GIB,
                removable: true,
                partitions: Vec::new(),
            },
        ];
        let mut installer = Installer::new(disks, 10 * GIB, installer::model::Link::Offline);
        let _ = installer.update(Message::Disk(0));
        let _ = installer.update(Message::FullName("Alex Martin".into()));
        let _ = installer.update(Message::Password("motdepasse".into()));
        let _ = installer.update(Message::Confirm("motdepasse".into()));
        installer
    }

    fn renderer() -> Renderer {
        // The fonts of the interface, loaded once for the process as the Simulator does.
        let _ = iced_test::Simulator::<'_, Message, iced::Theme, Renderer>::with_size(
            lock::settings(),
            Size::new(10.0, 10.0),
            iced::widget::Space::new(),
        );
        iced::futures::executor::block_on(Renderer::new(
            sherlock_ui::typography::UI,
            iced::Pixels(sherlock_ui::typography::UI_SIZE),
            None,
        ))
        .unwrap()
    }

    /// Runs `operation` over the interface, and the ones it chains to.
    fn run(
        ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
        renderer: &Renderer,
        operation: impl Operation + 'static,
    ) {
        let mut current: Box<dyn Operation> = Box::new(operation);
        loop {
            ui.operate(renderer, current.as_mut());
            match current.finish() {
                Outcome::Chain(next) => current = next,
                _ => return,
            }
        }
    }

    /// The focusable controls, in the order Tab walks them, and the one focused.
    #[derive(Default)]
    struct Ring {
        controls: Vec<Rectangle>,
        focused: Option<usize>,
        /// The scrolled list's viewport: a control in it shows there.
        list: Option<Rectangle>,
        /// How far the list is scrolled.
        scrolled: f32,
        /// Which controls are in the list.
        in_list: Vec<bool>,
        depth: usize,
        /// The depth of the list while its controls are walked.
        list_depth: Option<usize>,
    }

    impl Operation for Ring {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            self.depth += 1;
            operate(self);
            self.depth -= 1;
            // The list's own walk ends where it began.
            if self.list_depth == Some(self.depth) {
                self.list_depth = None;
            }
        }

        fn scrollable(
            &mut self,
            id: Option<&Id>,
            bounds: Rectangle,
            _content: Rectangle,
            translation: iced::Vector,
            _state: &mut dyn iced::advanced::widget::operation::Scrollable,
        ) {
            if id == Some(&Id::new(installer::keys::LIST)) {
                self.list = Some(bounds);
                self.scrolled = translation.y;
                self.list_depth = Some(self.depth);
            }
        }

        fn focusable(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
            if state.is_focused() {
                self.focused = Some(self.controls.len());
            }
            self.controls.push(bounds);
            self.in_list.push(self.list_depth.is_some());
        }
    }

    fn ring(ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>, r: &Renderer) -> Ring {
        let mut ring = Ring::default();
        ui.operate(r, &mut ring);
        ring
    }

    /// `b` comes after `a` on the screen: below it, or on its line and to its right. Seen from
    /// outside the scrolled list, its controls are where its viewport is.
    fn follows(list: Option<Rectangle>, a: (Rectangle, bool), b: (Rectangle, bool)) -> bool {
        let seen = |(rect, inside): (Rectangle, bool)| match (inside, list) {
            (true, Some(viewport)) if !(a.1 && b.1) => viewport,
            _ => rect,
        };
        after(seen(a), seen(b))
    }

    fn after(a: Rectangle, b: Rectangle) -> bool {
        let below = b.y >= a.y + a.height - 1.0;
        let same_line = b.y < a.y + a.height && a.y < b.y + b.height;
        below || (same_line && b.x >= a.x + a.width - 1.0)
    }

    fn enter() -> Vec<Event> {
        let key = Key::Named(Named::Enter);
        vec![
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key.clone(),
                physical_key: keyboard::key::Physical::Unidentified(
                    keyboard::key::NativeCode::Unidentified,
                ),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::empty(),
                text: None,
                repeat: false,
            }),
            Event::Keyboard(keyboard::Event::KeyReleased {
                key: key.clone(),
                modified_key: key,
                physical_key: keyboard::key::Physical::Unidentified(
                    keyboard::key::NativeCode::Unidentified,
                ),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::empty(),
            }),
        ]
    }

    fn picture(
        ui: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
        r: &mut Renderer,
    ) -> Vec<u8> {
        let theme = theme::theme();
        let style = iced::advanced::renderer::Style {
            text_color: theme.palette().text,
        };
        ui.draw(r, &theme, &style, mouse::Cursor::Unavailable);
        r.screenshot(
            Size::new(SIZE.width as u32, SIZE.height as u32),
            1.0,
            iced::Color::BLACK,
        )
    }

    fn save(name: &str, rgba: Vec<u8>) {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("installer");
        std::fs::create_dir_all(&dir).unwrap();
        let picture = image::RgbaImage::from_raw(SIZE.width as u32, SIZE.height as u32, rgba);
        picture
            .unwrap()
            .save(dir.join(format!("{name}.png")))
            .unwrap();
    }

    /// Walks `page` with Tab: `count` controls, in their visual order, back to the first after
    /// the last; Shift + Tab goes back; the focused one is drawn with its ring; Enter on the
    /// control at `press` sends `expected`.
    fn walk(page: Page, count: usize, press: usize, expected: fn(&Message) -> bool) {
        let mut installer = installer();
        installer.show(page);
        let mut renderer = renderer();
        let mut ui = UserInterface::build(installer.view(), SIZE, Cache::default(), &mut renderer);
        let still = picture(&mut ui, &mut renderer);
        let mut walked = Vec::new();
        for _ in 0..count {
            run(
                &mut ui,
                &renderer,
                widget::operation::focusable::focus_next::<()>(),
            );
            let found = ring(&mut ui, &renderer);
            assert_eq!(
                found.controls.len(),
                count,
                "{page:?}: the controls Tab reaches"
            );
            walked.push(found.focused.unwrap());
        }
        assert_eq!(walked, (0..count).collect::<Vec<_>>(), "{page:?}");
        let Ring {
            controls,
            list,
            in_list,
            ..
        } = ring(&mut ui, &renderer);
        let placed: Vec<_> = controls.iter().copied().zip(in_list).collect();
        for pair in placed.windows(2) {
            assert!(
                follows(list, pair[0], pair[1]),
                "{page:?}: {:?} then {:?}",
                pair[0],
                pair[1]
            );
        }
        // As everywhere in iced: after the last, nothing; then the first again. Shift + Tab
        // walks back the same way.
        let mut tab = |direction: Direction| {
            let operation: Box<dyn Operation> = match direction {
                Direction::Next => Box::new(widget::operation::focusable::focus_next::<()>()),
                Direction::Previous => {
                    Box::new(widget::operation::focusable::focus_previous::<()>())
                }
            };
            run(&mut ui, &renderer, operation);
            ring(&mut ui, &renderer).focused
        };
        assert_eq!(tab(Direction::Next), None, "{page:?}");
        assert_eq!(tab(Direction::Next), Some(0), "{page:?}");
        assert_eq!(tab(Direction::Previous), None, "{page:?}");
        assert_eq!(tab(Direction::Previous), Some(count - 1), "{page:?}");
        // Enter presses the focused control.
        while ring(&mut ui, &renderer).focused != Some(press) {
            run(
                &mut ui,
                &renderer,
                widget::operation::focusable::focus_next::<()>(),
            );
        }
        // The focus shows.
        let focused = picture(&mut ui, &mut renderer);
        assert_ne!(still, focused, "{page:?}: no focus ring");
        save(&format!("focus-{page:?}").to_lowercase(), focused);
        let mut messages = Vec::new();
        let _ = ui.update(
            &enter(),
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut iced::advanced::clipboard::Null,
            &mut messages,
        );
        assert!(
            messages.iter().any(expected),
            "{page:?}: Enter on control {press} sent {messages:?}"
        );
    }

    #[test]
    fn welcome_at_the_keyboard() {
        i18n::set_thread_language(Some(i18n::Language::French));
        // French, English, « Suivant ».
        walk(Page::Welcome, 3, 1, |m| {
            matches!(m, Message::Language(install_engine::plan::Language::En))
        });
    }

    #[test]
    fn keyboard_at_the_keyboard() {
        i18n::set_thread_language(Some(i18n::Language::French));
        // Eight layouts, the field to try, « Retour », « Oui ».
        let layouts = install_engine::plan::KEYBOARDS.len();
        walk(Page::Keyboard, layouts + 3, layouts + 2, |m| {
            matches!(m, Message::Next)
        });
    }

    #[test]
    fn network_at_the_keyboard() {
        i18n::set_thread_language(Some(i18n::Language::French));
        // « Retour », « Continuer sans réseau ».
        walk(Page::Network, 2, 1, |m| matches!(m, Message::Next));
    }

    /// Lot S-30d: four cards and WPS Office's box, « Retour », « Suivant ».
    #[test]
    fn modules_at_the_keyboard() {
        i18n::set_thread_language(Some(i18n::Language::French));
        walk(Page::Modules, 7, 0, |m| {
            matches!(m, Message::Module(sherlock_ui::modules::Module::Office))
        });
    }

    #[test]
    fn disk_at_the_keyboard() {
        i18n::set_thread_language(Some(i18n::Language::French));
        // Two disks, « Tout effacer », « À côté de Windows », the encryption, « Retour »,
        // « Suivant ».
        walk(Page::Disk, 7, 1, |m| matches!(m, Message::Disk(1)));
    }

    #[test]
    fn account_at_the_keyboard() {
        i18n::set_thread_language(Some(i18n::Language::French));
        // Five fields (the computer's name last), « Retour », « Suivant ».
        walk(Page::Account, 7, 5, |m| matches!(m, Message::Back));
    }

    #[test]
    fn summary_at_the_keyboard() {
        i18n::set_thread_language(Some(i18n::Language::French));
        // « Retour », « Installer »: pressed on purpose, it installs.
        walk(Page::Summary, 2, 1, |m| matches!(m, Message::Install));
    }

    #[test]
    fn done_at_the_keyboard() {
        i18n::set_thread_language(Some(i18n::Language::French));
        walk(Page::Done, 1, 0, |m| matches!(m, Message::Restart));
    }

    /// A layout under the list's fold, reached by Tab, is scrolled into view.
    #[test]
    fn the_focused_layout_is_scrolled_into_view() {
        let mut installer = installer();
        installer.show(Page::Keyboard);
        let mut renderer = renderer();
        let mut ui = UserInterface::build(installer.view(), SIZE, Cache::default(), &mut renderer);
        let last = install_engine::plan::KEYBOARDS.len() - 1;
        for _ in 0..=last {
            run(
                &mut ui,
                &renderer,
                widget::operation::focusable::focus_next::<()>(),
            );
        }
        let before = ring(&mut ui, &renderer);
        let (card, list) = (before.controls[last], before.list.unwrap());
        assert!(
            card.y + card.height > list.y + list.height,
            "under the fold"
        );
        run(&mut ui, &renderer, installer::keys::reveal());
        let after = ring(&mut ui, &renderer);
        let shown = card.y + card.height - after.scrolled;
        assert!(
            after.scrolled > 0.0 && shown <= list.y + list.height,
            "{shown} {list:?}"
        );
    }

    /// The keys no control took: Enter answers the page, never « Installer »; Escape goes back
    /// where « Retour » is, never during the installation.
    #[test]
    fn enter_answers_and_escape_goes_back() {
        let mut installer = installer();
        let _ = installer.update(Message::Key(Press::Enter));
        assert_eq!(installer.page(), Page::Keyboard);
        let _ = installer.update(Message::Key(Press::Escape));
        assert_eq!(installer.page(), Page::Welcome);
        // Nothing before the first page.
        let _ = installer.update(Message::Key(Press::Escape));
        assert_eq!(installer.page(), Page::Welcome);
        installer.show(Page::Account);
        let _ = installer.update(Message::Key(Press::Enter));
        assert_eq!(installer.page(), Page::Summary);
        // The summary waits for « Installer » itself.
        let _ = installer.update(Message::Key(Press::Enter));
        assert_eq!(installer.page(), Page::Summary);
        let _ = installer.update(Message::Key(Press::Escape));
        assert_eq!(installer.page(), Page::Account);
        // A page that refuses to be left says why, as « Suivant » does.
        let _ = installer.update(Message::Password(String::new()));
        let _ = installer.update(Message::Key(Press::Enter));
        assert_eq!(installer.page(), Page::Account);
        installer.show(Page::Installing);
        let _ = installer.update(Message::Key(Press::Escape));
        let _ = installer.update(Message::Key(Press::Enter));
        assert_eq!(installer.page(), Page::Installing);
    }
}
