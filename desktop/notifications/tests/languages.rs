//! Lot I-10: the bubbles in French and in English, in both themes: a pile of one application
//! and its « 2 autres notifications » / "2 more notifications", opened, then « Afficher moins »
//! / "Show less". A test binary of its own: it changes the active theme. Captures
//! `notifications-i18n-<lang>-<theme>-*`.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use iced::widget::{container, stack};
    use iced::{Element, Event, Length, window};
    use iced_test::simulator::Simulator;
    use notifications::app::{Inbox, Message, Notifications};
    use notifications::core::{Core, Event as CoreEvent};
    use notifications::layout::SURFACE_WIDTH;
    use notifications::model::{Notification, Request};
    use sherlock_ui::color::{self, Theme};
    use sherlock_ui::i18n::{Language, set_thread_language};
    use sherlock_ui::notifications as ui;
    use sherlock_ui::theme;

    const HEIGHT: f32 = 420.0;

    fn from(id: u32, app: &str, summary: &str) -> Arc<Notification> {
        Arc::new(Notification::new(
            id,
            Request {
                app_name: app.to_owned(),
                summary: summary.to_owned(),
                ..Request::default()
            },
        ))
    }

    fn simulator(app: &Notifications) -> Simulator<'_, Message> {
        Simulator::with_size(
            notifications::settings(),
            (SURFACE_WIDTH, HEIGHT),
            app.view(window::Id::unique()),
        )
    }

    /// Lays the bubbles out as the daemon does, then lets the springs settle.
    fn settle(app: &mut Notifications) {
        for _ in 0..3 {
            let mut ui = simulator(app);
            let redraw = Event::Window(window::Event::RedrawRequested(Instant::now()));
            let _ = ui.simulate([redraw]);
            let messages: Vec<Message> = ui.into_messages().collect();
            for message in messages {
                let _ = app.update(message);
            }
            std::thread::sleep(Duration::from_millis(400));
            let _ = app.update(Message::Frame(Instant::now()));
        }
    }

    fn capture(app: &Notifications, name: &str) {
        let view: Element<'_, Message> = stack![
            container("")
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::desktop),
            app.view(window::Id::unique())
        ]
        .into();
        let mut ui = Simulator::with_size(notifications::settings(), (SURFACE_WIDTH, HEIGHT), view);
        let snapshot = ui.snapshot(&theme::theme()).expect("snapshot");
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
        let written = path.with_file_name(format!("{name}-tiny-skia.png"));
        let _ = std::fs::remove_file(&written);
        snapshot.matches_image(&path).expect("screenshot written");
        assert!(std::fs::metadata(&written).expect("screenshot").len() > 2_000);
    }

    #[test]
    fn the_bubbles_speak_french_and_english_in_both_themes() {
        for (language, more, less) in [
            (Language::French, "2 autres notifications", "Afficher moins"),
            (Language::English, "2 more notifications", "Show less"),
        ] {
            set_thread_language(Some(language));
            assert_eq!(ui::text::more(2), more);
            assert_eq!(ui::text::SHOW_LESS.get(), less);
            for (which, shade) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
                color::set_active(which);
                let name =
                    |part: &str| format!("notifications-i18n-{}-{shade}-{part}", language.code());
                let (sink, inbox) = Inbox::new();
                let mut app = Notifications::new(Core::new(sink, None), inbox);
                for note in [
                    from(1, "Mail", "Meeting at 3 pm"),
                    from(2, "Mail", "November invoice"),
                    from(3, "Mail", "Your parcel is on its way"),
                ] {
                    let _ = app.update(Message::Core(CoreEvent::Show(note)));
                }
                settle(&mut app);
                capture(&app, &name("pile"));
                let mut ui = simulator(&app);
                let _ = ui.click(more);
                let messages: Vec<Message> = ui.into_messages().collect();
                assert!(!messages.is_empty(), "{more}");
                for message in messages {
                    let _ = app.update(message);
                }
                settle(&mut app);
                assert!(simulator(&app).find(less).is_ok(), "{less}");
                capture(&app, &name("pile-open"));
            }
        }
        color::set_active(Theme::Dark);
        set_thread_language(None);
    }
}
