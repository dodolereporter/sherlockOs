//! Inquiry drawn without a screen (`iced_test`), its panes fed as a shell would write, and real
//! shells on pseudo-terminals. Captures in `target/tmp/terminal-*`; two of them are visual
//! references (`desktop/visual-check/references`).

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::index::{Column, Line, Point};
    use alacritty_terminal::term::cell::Flags;
    use iced::futures::channel::mpsc;
    use iced::{Event, mouse};
    use iced_test::Simulator;
    use serde_json::json;
    use sherlock_ui::color::{self, Theme};
    use sherlock_ui::terminal as look;
    use sherlock_ui::{theme, typography};
    use terminal::app::{App, Message};
    use terminal::grid::{GridEvent, cell_size};
    use terminal::input::Action;
    use terminal::pane::{GridSize, Launch, Note, Pane};

    /// What a session shows: a prompt, colored output, styles, 256 colors and true color, a
    /// frame, and an error.
    const SESSION: &str = concat!(
        "\x1b[32mlea@portable\x1b[0m:\x1b[34m~/projets/api\x1b[0m$ ls --color\r\n",
        "\x1b[1;34mdocs\x1b[0m  \x1b[1;34msrc\x1b[0m  Cargo.toml  \x1b[1;32mrun.sh\x1b[0m  README.md\r\n",
        "\x1b[32mlea@portable\x1b[0m:\x1b[34m~/projets/api\x1b[0m$ cargo build\r\n",
        "   \x1b[1;32mCompiling\x1b[0m api v0.1.0\r\n",
        "\x1b[1;31merror[E0425]\x1b[0m\x1b[1m: cannot find value `port` in this scope\x1b[0m\r\n",
        "  \x1b[1;34m-->\x1b[0m src/main.rs:12:5\r\n",
        "\x1b[2mdim\x1b[0m \x1b[3mitalic\x1b[0m \x1b[4munderline\x1b[0m \x1b[9mstrike\x1b[0m \x1b[7m inverse \x1b[0m \x1b[1mbold\x1b[0m\r\n",
        "\x1b[30m■\x1b[31m■\x1b[32m■\x1b[33m■\x1b[34m■\x1b[35m■\x1b[36m■\x1b[37m■ ",
        "\x1b[90m■\x1b[91m■\x1b[92m■\x1b[93m■\x1b[94m■\x1b[95m■\x1b[96m■\x1b[97m■\x1b[0m\r\n",
        "┌──────────┐ voir https://example.org/docs. \r\n",
        "│ Mémoire  │ \x1b[48;5;24m 256 \x1b[0m \x1b[48;2;133;197;149;38;2;11;18;32m vrai \x1b[0m\r\n",
        "└──────────┘\r\n",
        "\x1b[32mlea@portable\x1b[0m:\x1b[34m~/projets/api\x1b[0m$ ",
    );

    fn size() -> (f32, f32) {
        look::WINDOW
    }

    /// A pane without shell, fed `text`.
    fn fed(id: u64, text: &str) -> Pane {
        let cell = cell_size(look::FONT_SIZE);
        let pane = Pane::detached(
            id,
            GridSize {
                columns: 110,
                lines: 30,
            },
            cell,
        );
        pane.feed(text.as_bytes());
        pane
    }

    fn app_with(text: &str) -> App {
        let mut app = App::new(Launch::default(), None);
        app.add_tab(fed(1, text));
        app
    }

    /// Lays the window out once, so that the grids take their size, as the window would.
    fn settle(app: &mut App) {
        let mut ui = Simulator::with_size(terminal::settings(), size(), app.view());
        ui.point_at(iced::Point::new(1.0, 1.0));
        let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved {
            position: iced::Point::new(1.0, 1.0),
        })]);
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            let _ = app.update(message);
        }
    }

    /// Writes the window's capture to `target/tmp/<name>-tiny-skia.png`.
    fn capture(app: &App, name: &str) {
        let mut ui = Simulator::with_size(terminal::settings(), size(), app.view());
        let snapshot = ui.snapshot(&theme::theme()).unwrap();
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
        let _ = snapshot.matches_image(&path);
        assert!(
            path.with_file_name(format!("{name}-tiny-skia.png"))
                .exists()
        );
    }

    fn found(app: &App, what: &str) -> bool {
        let mut ui = Simulator::with_size(terminal::settings(), size(), app.view());
        ui.find(what).is_ok()
    }

    #[test]
    fn the_cell_is_the_advance_of_jetbrains_mono() {
        // The fonts of the window, loaded as the window loads them, then a run measured.
        let app = app_with("");
        let _ui = Simulator::with_size(terminal::settings(), size(), app.view());
        let sample = "M".repeat(64);
        let measured = sherlock_ui::ellipsis::width(&sample, typography::CODE, look::FONT_SIZE);
        let (width, height) = cell_size(look::FONT_SIZE);
        assert!((measured / 64.0 - width).abs() < 0.01, "{measured}");
        assert_eq!(height, look::cell_height(look::FONT_SIZE));
    }

    #[test]
    fn a_session_in_both_themes() {
        let mut app = app_with(SESSION);
        settle(&mut app);
        let pane = app.focused().unwrap();
        assert!(pane.size().columns > 100, "{:?}", pane.size());
        color::set_active(Theme::Dark);
        capture(&app, "terminal-dark");
        color::set_active(Theme::Light);
        capture(&app, "terminal-light");
        color::set_active(Theme::Dark);
    }

    #[test]
    fn wide_characters_and_emoji_take_two_cells_and_marks_join_their_letter() {
        let pane = fed(1, "a漢b🎉c e\u{301}");
        let term = pane.term.lock();
        let line = &term.grid()[Line(0)];
        assert_eq!(line[Column(1)].c, '漢');
        assert!(line[Column(1)].flags.contains(Flags::WIDE_CHAR));
        assert!(line[Column(2)].flags.contains(Flags::WIDE_CHAR_SPACER));
        assert_eq!(line[Column(3)].c, 'b');
        assert!(line[Column(4)].flags.contains(Flags::WIDE_CHAR));
        assert_eq!(line[Column(6)].c, 'c');
        assert_eq!(line[Column(8)].zerowidth(), Some(&['\u{301}'][..]));
        drop(term);
        let mut app = App::new(Launch::default(), None);
        app.add_tab(pane);
        capture(&app, "terminal-wide");
    }

    #[test]
    fn the_other_screen_and_the_modes_programs_ask_for() {
        let pane = fed(1, "avant\r\n");
        // vim: the other screen, the cursor keys in application mode, SGR mouse reports.
        pane.feed(b"\x1b[?1049h\x1b[?1h\x1b[?1000h\x1b[?1006h\x1b[2J\x1b[Hvim");
        let mode = pane.mode();
        use alacritty_terminal::term::TermMode;
        assert!(mode.contains(TermMode::ALT_SCREEN | TermMode::APP_CURSOR | TermMode::SGR_MOUSE));
        assert!(mode.intersects(TermMode::MOUSE_MODE));
        // Leaving it gives the screen back as it was.
        pane.feed(b"\x1b[?1049l\x1b[?1l\x1b[?1000l");
        let term = pane.term.lock();
        let text = term.bounds_to_string(
            Point::new(Line(0), Column(0)),
            Point::new(Line(0), Column(4)),
        );
        assert_eq!(text, "avant");
        assert!(!term.mode().contains(TermMode::ALT_SCREEN));
        assert_eq!(term.screen_lines(), 30);
    }

    #[test]
    fn a_drag_selects_and_the_selection_goes_to_the_primary_one() {
        let mut app = app_with(SESSION);
        settle(&mut app);
        let (width, height) = cell_size(look::FONT_SIZE);
        let top = sherlock_ui::metrics::TITLE_BAR_HEIGHT + look::PADDING;
        let at = |column: f32, line: f32| {
            iced::Point::new(
                look::PADDING + column * width + 1.0,
                top + line * height + 2.0,
            )
        };
        let mut ui = Simulator::with_size(terminal::settings(), size(), app.view());
        let moved = |position| Event::Mouse(mouse::Event::CursorMoved { position });
        ui.point_at(at(3.0, 3.0));
        let _ = ui.simulate([moved(at(3.0, 3.0))]);
        let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))]);
        ui.point_at(at(11.5, 3.0));
        let _ = ui.simulate([moved(at(11.5, 3.0))]);
        let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))]);
        let messages: Vec<Message> = ui.into_messages().collect();
        let selected = messages.iter().find_map(|m| match m {
            Message::Grid(_, GridEvent::Selected(text)) => Some(text.clone()),
            _ => None,
        });
        assert_eq!(selected.as_deref(), Some("Compiling"));
        for message in messages {
            let _ = app.update(message);
        }
        capture(&app, "terminal-selection");
    }

    #[test]
    fn the_search_finds_every_match_and_chooses_the_last() {
        let mut app = app_with(SESSION);
        settle(&mut app);
        let _ = app.update(Message::Action(Action::Search));
        let _ = app.update(Message::SearchInput("projets".into()));
        let search = app.search.as_ref().unwrap();
        assert_eq!(search.count, 3);
        let current = search.current.clone().unwrap();
        let highlights = app.highlights().unwrap();
        assert_eq!(highlights.matches.len(), 3);
        // From the bottom up: the last prompt first, then the one before.
        assert_eq!(current.start().line, highlights.matches[2].start().line);
        let _ = app.update(Message::SearchNext(false));
        let before = app.search.as_ref().unwrap().current.clone().unwrap();
        assert_eq!(before.start().line, highlights.matches[1].start().line);
        assert!(found(&app, "3 résultats"));
        capture(&app, "terminal-search");
        let _ = app.update(Message::SearchInput("PROJETS".into()));
        assert_eq!(
            app.search.as_ref().unwrap().count,
            0,
            "a capital matches its case"
        );
        assert!(found(&app, "Aucun résultat"));
    }

    #[test]
    fn tabs_split_panes_and_the_menu() {
        let mut app = app_with(SESSION);
        app.add_tab(fed(2, "$ htop\r\n"));
        app.add_split(
            fed(3, "$ less journal.txt\r\n"),
            iced::widget::pane_grid::Axis::Vertical,
        );
        settle(&mut app);
        assert!(found(&app, "Onglet 1") && found(&app, "Onglet 2"));
        assert_eq!(app.tabs[1].panes.len(), 2);
        // The new pane has the keyboard, and the shortcut moves it back.
        assert_eq!(app.focused().unwrap().id, 3);
        let _ = app.update(Message::Action(Action::Focus(
            terminal::input::Direction::Left,
        )));
        assert_eq!(app.focused().unwrap().id, 2);
        let link = Some("https://example.org/docs".to_owned());
        let _ = app.update(Message::Grid(
            2,
            GridEvent::Menu(iced::Point::new(260.0, 180.0), link),
        ));
        assert!(found(&app, "Ouvrir le lien") && found(&app, "Diviser à droite"));
        assert!(found(&app, "Ctrl+Maj+X"));
        capture(&app, "terminal-tabs-menu");
        let _ = app.update(Message::CloseMenu);
        let _ = app.update(Message::Action(Action::PreviousTab));
        assert_eq!(app.active, 0);
        let _ = app.update(Message::CloseTab(1));
        assert_eq!(app.tabs.len(), 1);
        assert!(!app.panes.contains_key(&2) && !app.panes.contains_key(&3));
    }

    #[test]
    fn the_link_under_the_pointer_without_its_full_stop() {
        let pane = fed(1, SESSION);
        let term = pane.term.lock();
        let mut links = terminal::urls::Links::default();
        let line = (0..30)
            .find(|l| {
                term.bounds_to_string(
                    Point::new(Line(*l), Column(0)),
                    Point::new(Line(*l), Column(40)),
                )
                .contains("https")
            })
            .unwrap();
        let link = links
            .at(&*term, Point::new(Line(line), Column(25)))
            .unwrap();
        assert_eq!(link.url, "https://example.org/docs");
        assert_eq!(links.at(&*term, Point::new(Line(line), Column(2))), None);
    }

    #[test]
    fn sherlock_s_panel_shows_his_answer_in_steps() {
        let mut app = app_with(SESSION);
        settle(&mut app);
        let _ = app.update(Message::Action(Action::Explain));
        assert!(app.panel.is_some());
        let id = sherlock_conversations::Id::new().unwrap();
        let _ = app.update(Message::Asked(Ok(id)));
        for event in [
            json!({"event": "request", "text": "Une commande a échoué"}),
            json!({"event": "plan", "steps": [
                {"title": "Lire l'erreur", "description": "E0425 : la variable port n'existe pas ici", "tool": "lecture"},
                {"title": "Proposer un correctif", "description": "Déclarer port avant la ligne 12", "tool": "aucun"}
            ]}),
            json!({"event": "answer", "text": "La variable `port` n'est pas déclarée. Ajoute :\n\n```\nlet port = 8080;\n```"}),
        ] {
            let _ = app.update(Message::Event(event));
        }
        assert!(found(&app, look::text::PANEL_LINE.get()));
        assert!(found(&app, "Lire l'erreur"));
        capture(&app, "terminal-sherlock");
        let _ = app.update(Message::ClosePanel);
        assert!(app.panel.is_none());
    }

    #[test]
    fn without_a_command_there_is_nothing_to_explain() {
        let mut app = app_with("$ ");
        let _ = app.update(Message::Action(Action::Explain));
        assert!(app.panel.is_none());
        assert_eq!(
            app.notice.as_deref(),
            Some("Rien à expliquer : lance d'abord une commande.")
        );
    }

    /// Notes of the panes until `done` says so, or a few seconds.
    fn wait_for(
        receiver: &mut mpsc::UnboundedReceiver<(u64, Note)>,
        mut done: impl FnMut(&Note) -> bool,
    ) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            match receiver.try_recv() {
                Ok((_, note)) if done(&note) => return true,
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
        false
    }

    #[test]
    fn a_real_shell_reads_what_is_typed_and_its_end_is_told() {
        let (sender, mut receiver) = mpsc::unbounded();
        let launch = Launch {
            command: [
                "sh",
                "-c",
                "printf 'pret\\n'; read ligne; printf 'lu:%s\\n' \"$ligne\"; exit 3",
            ]
            .map(String::from)
            .to_vec(),
            directory: Some(std::env::temp_dir()),
        };
        let size = GridSize {
            columns: 40,
            lines: 10,
        };
        let pane = Pane::spawn(7, &launch, size, (8.0, 18.0), sender).unwrap();
        assert!(wait_for(&mut receiver, |n| *n == Note::Wakeup));
        pane.woken();
        // The program asks the cursor's place: the reading thread answers by itself.
        pane.write(b"bonjour\r".to_vec());
        let exited = wait_for(&mut receiver, |n| matches!(n, Note::Exited(_)));
        assert!(exited);
        let term = pane.term.lock();
        let all = (0..10)
            .map(|l| {
                term.bounds_to_string(
                    Point::new(Line(l), Column(0)),
                    Point::new(Line(l), Column(39)),
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(all.contains("pret") && all.contains("lu:bonjour"), "{all}");
        drop(term);
    }

    #[test]
    fn a_shell_that_fails_keeps_its_pane_and_one_that_ends_well_closes_it() {
        let mut app = app_with("$ make\r\nmake: *** Pas de règle\r\n");
        app.add_split(fed(2, "$ "), iced::widget::pane_grid::Axis::Horizontal);
        let _ = app.update(Message::Note(1, Note::Exited(Some(2))));
        assert!(app.panes.contains_key(&1));
        assert_eq!(app.panes[&1].exited, Some(Some(2)));
        // The end of the reading, after the code, leaves it.
        let _ = app.update(Message::Note(1, Note::Exited(None)));
        assert!(app.panes.contains_key(&1));
        let _ = app.update(Message::Note(2, Note::Exited(Some(0))));
        assert!(!app.panes.contains_key(&2));
        assert_eq!(app.tabs[0].panes.len(), 1);
    }
}
