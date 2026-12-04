//! What a frame of the panel « Demande à Sherlock » costs (lot P-03), measured without a
//! screen: building its view and laying it out again, as the runtime does on every message
//! (its widget tree kept from one frame to the next), and drawing it. Ignored by default, since
//! it times the machine: `cargo test --release -p launcher --test sherlock_frames -- --ignored
//! --nocapture`. The figures go in `docs/launcher.md`.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use iced_test::core::renderer::Headless as _;
    use iced_test::core::{Size, mouse, renderer};
    use iced_test::runtime::user_interface::{Cache, UserInterface};
    use launcher::app::{self, Launcher, Message};
    use launcher::apps::Apps;
    use launcher::sherlock::Exchange;
    use mime_apps::Dirs;
    use serde_json::json;
    use sherlock_ui::launcher as look;
    use sherlock_ui::sherlock::steps::Steps;
    use sherlock_ui::{theme, typography};

    fn launcher() -> Launcher {
        let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/data");
        let dirs = Dirs {
            config_home: data.join("config"),
            config_dirs: Vec::new(),
            data_home: data,
            data_dirs: Vec::new(),
        };
        let apps = Apps::load(&dirs, &["fr_FR".into()], None);
        let spawn: app::Spawn = Arc::new(|_, _| Ok(1));
        Launcher::new(vec![Box::new(apps)], spawn)
            .with_screen((1920.0, 1080.0))
            .with_conversations(None)
    }

    /// A conversation of `count` ended exchanges, each as long as a real one: a request, three
    /// texts, a plan of four steps and their calls, an answer of a few paragraphs.
    fn exchanges(count: usize) -> Vec<Exchange> {
        let text = "Je regarde l'état du conteneur front-next et de ses volumes avant de \
                    le relancer, pour ne rien perdre de ce qui tourne déjà. ";
        (0..count)
            .map(|n| Exchange {
                request: format!("Relance front-next et vérifie la base, essai {n}"),
                texts: vec![text.repeat(2); 3],
                texts_at: vec![Duration::ZERO; 3],
                steps: {
                    let mut steps = Steps::default();
                    let plan: Vec<_> = (0..4)
                        .map(
                            |i| json!({"title": format!("Étape {i}"), "tool": "lister_conteneurs"}),
                        )
                        .collect();
                    steps.apply(&json!({"event": "plan", "steps": plan}), None);
                    for i in 0..4 {
                        steps.apply(
                            &json!({"event": "step", "id": format!("{n}-{i}"), "plan": i,
                                    "tool": "redemarrer_conteneur", "state": "waiting",
                                    "summary": "{\"conteneur\":\"front-next\"}"}),
                            None,
                        );
                        steps.apply(
                            &json!({"event": "state", "id": format!("{n}-{i}"), "state": "done"}),
                            None,
                        );
                    }
                    steps
                },
                answer: Some(text.repeat(6)),
                ended: Some(Duration::ZERO),
                ..Exchange::default()
            })
            .collect()
    }

    /// The median of `runs` timings of `each`.
    fn median(runs: usize, mut each: impl FnMut() -> Duration) -> Duration {
        let mut times: Vec<Duration> = (0..runs).map(|_| each()).collect();
        times.sort();
        times[runs / 2]
    }

    #[test]
    #[ignore = "times the machine: run by hand for docs/launcher.md"]
    fn what_a_frame_of_the_panel_costs() {
        sherlock_ui::i18n::set_thread_language(Some(sherlock_ui::i18n::Language::French));
        let mut renderer =
            iced_test::futures::futures::executor::block_on(iced_test::renderer::Renderer::new(
                typography::UI,
                typography::UI_SIZE.into(),
                std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
            ))
            .unwrap();
        for font in typography::FONTS {
            iced_test::renderer::graphics::text::font_system()
                .write()
                .unwrap()
                .load_font(std::borrow::Cow::Borrowed(font));
        }
        for count in [1, 5, 20] {
            let mut launcher = launcher();
            let _ = launcher.update(Message::Query("Relance front-next".into()));
            let _ = launcher.update(Message::Key(app::Key::Tab));
            launcher.conversation.exchanges = exchanges(count);
            let _ = launcher.update(Message::Frame(Instant::now() + Duration::from_secs(5)));
            let size = Size::new(look::WIDTH, launcher.height());
            assert!(launcher.sherlock, "the panel is open");
            let mut shown = iced_test::simulator::Simulator::with_size(
                launcher::settings(),
                size,
                launcher.view_panel(),
            );
            assert!(shown.find("Étape 3").is_ok(), "the conversation shows");
            drop(shown);
            let mut cache = Cache::default();
            // A rebuild: the view, then its layout with the tree of the frame before.
            let rebuild = median(31, || {
                let start = Instant::now();
                let ui = UserInterface::build(
                    launcher.view_panel(),
                    size,
                    cache_take(&mut cache),
                    &mut renderer,
                );
                let took = start.elapsed();
                cache = ui.into_cache();
                took
            });
            // A draw of the same, as each of the mascot's frames does, without rebuilding.
            let mut ui = UserInterface::build(
                launcher.view_panel(),
                size,
                cache_take(&mut cache),
                &mut renderer,
            );
            let style = renderer::Style {
                text_color: sherlock_ui::color::palette().text_primary.into(),
            };
            let draw = median(31, || {
                let start = Instant::now();
                ui.draw(
                    &mut renderer,
                    &theme::theme(),
                    &style,
                    mouse::Cursor::Unavailable,
                );
                let _ = renderer.screenshot(
                    iced_test::core::Size::new(size.width as u32, size.height as u32),
                    1.0,
                    iced_test::core::Color::TRANSPARENT,
                );
                start.elapsed()
            });
            cache = ui.into_cache();
            // A message of sherlockd: the update, then a rebuild.
            let event = json!({"event": "text", "text": "Encore un instant."});
            let message = median(31, || {
                let start = Instant::now();
                launcher.conversation.exchanges.last_mut().unwrap().ended = None;
                let _ = launcher.update(Message::Sherlock(event.clone()));
                let ui = UserInterface::build(
                    launcher.view_panel(),
                    size,
                    cache_take(&mut cache),
                    &mut renderer,
                );
                let took = start.elapsed();
                cache = ui.into_cache();
                took
            });
            println!(
                "exchanges={count} rebuild_ms={:.2} draw_ms={:.2} event_ms={:.2}",
                rebuild.as_secs_f64() * 1000.0,
                draw.as_secs_f64() * 1000.0,
                message.as_secs_f64() * 1000.0,
            );
        }
    }

    /// How long Sherlock in his bubble waits before his next frame, at rest then while a
    /// request runs: each of his frames draws the whole panel. Needs the GPU renderer
    /// (`ICED_TEST_BACKEND=wgpu`) and the model (`just mascot`).
    #[test]
    #[ignore = "needs the GPU renderer and the mascot's model"]
    fn how_often_sherlock_draws_the_panel() {
        use iced_test::core::{Event, window};
        use iced_test::runtime::user_interface::State;
        let Some(model) =
            sherlock_3d::locate::find().and_then(|p| sherlock_3d::Model::open(&p).ok())
        else {
            panic!("no model: just mascot");
        };
        let mut renderer =
            iced_test::futures::futures::executor::block_on(iced_test::renderer::Renderer::new(
                typography::UI,
                typography::UI_SIZE.into(),
                Some("wgpu"),
            ))
            .unwrap();
        let mut launcher = launcher();
        let _ = launcher.update(Message::Query("Bonjour".into()));
        let _ = launcher.update(Message::Key(app::Key::Tab));
        launcher.conversation.exchanges = exchanges(5);
        let _ = launcher.update(Message::Mascot(app::Mascot(Some(Arc::new(model)))));
        let _ = launcher.update(Message::Frame(Instant::now() + Duration::from_secs(5)));
        let size = Size::new(look::WIDTH, launcher.height());
        let style = renderer::Style {
            text_color: sherlock_ui::color::palette().text_primary.into(),
        };
        for running in [false, true] {
            if running {
                launcher.conversation.exchanges.last_mut().unwrap().ended = None;
            }
            let mut ui =
                UserInterface::build(launcher.view_panel(), size, Cache::default(), &mut renderer);
            let mut messages = Vec::new();
            let mut intervals = Vec::new();
            let mut draws = Vec::new();
            let mut now = std::time::Instant::now();
            for _ in 0..12 {
                let (state, _) = ui.update(
                    &[Event::Window(window::Event::RedrawRequested(now))],
                    mouse::Cursor::Unavailable,
                    &mut renderer,
                    &mut iced_test::core::clipboard::Null,
                    &mut messages,
                );
                let start = Instant::now();
                ui.draw(
                    &mut renderer,
                    &theme::theme(),
                    &style,
                    mouse::Cursor::Unavailable,
                );
                let _ = renderer.screenshot(
                    Size::new(size.width as u32, size.height as u32),
                    1.0,
                    iced_test::core::Color::TRANSPARENT,
                );
                draws.push(start.elapsed());
                if let State::Updated {
                    redraw_request: window::RedrawRequest::At(at),
                    ..
                } = state
                {
                    intervals.push(at.saturating_duration_since(now));
                    now = at;
                }
            }
            draws.sort();
            println!(
                "running={running} next_frame_ms={:?} draw_ms={:.2}",
                intervals.last().map(|d| d.as_millis()),
                draws[draws.len() / 2].as_secs_f64() * 1000.0
            );
        }
    }

    fn cache_take(cache: &mut Cache) -> Cache {
        std::mem::take(cache)
    }
}
