//! Q-65: the popup of the notification area always opens under the chevron, also right after a
//! panel (the control centre, the calendar), and the other way round. Each surface of the bar
//! is drawn at each frame as the runtime draws it, the popup dropped but not closed yet
//! included: none of them may report another place for the chevron.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use bar::app::{Bar, Message};
    use bar::panel::Panel;
    use bar::tray::{self, Event};
    use iced::window::Id;
    use iced_test::simulator::Simulator;
    use sherlock_ui::metrics;

    const SCREEN: (f32, f32) = (1440.0, 900.0);

    fn bar_size() -> (f32, f32) {
        (
            SCREEN.0 - 2.0 * metrics::TOP_BAR_MARGIN_SIDE,
            metrics::TOP_BAR_HEIGHT,
        )
    }

    /// The bar of the screen, three icons in its notification area, without animations.
    fn bar() -> (Bar, Id) {
        let mut state = Bar::default();
        state.panel_motion = Some(false);
        let surface = Id::unique();
        for message in [
            Message::Surface(surface),
            Message::Output(surface, None, Some(SCREEN)),
            Message::Resized(surface, bar_size().0),
        ] {
            let _ = state.update(message);
        }
        for n in 1..=3 {
            let item = tray::Item {
                key: format!(":1.{n}/StatusNotifierItem"),
                service: format!(":1.{n}"),
                path: String::from(tray::ITEM_PATH),
                properties: tray::Properties {
                    id: format!("app{n}"),
                    title: format!("App {n}"),
                    status: tray::Status::Active,
                    ..tray::Properties::default()
                },
                icon: None,
                attention: None,
                overlay: None,
            };
            let _ = state.update(Message::Tray(Event::Changed(Box::new(item))));
        }
        (state, surface)
    }

    /// A frame: each of `surfaces` drawn from the bar as it is now, its messages handed back.
    fn frame(state: &mut Bar, surfaces: &[(Id, (f32, f32))]) {
        let redraw = iced::Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        ));
        for (id, size) in surfaces {
            let messages: Vec<Message> = {
                let mut ui = Simulator::with_size(bar::settings(), *size, state.view(*id));
                let _ = ui.simulate([redraw.clone()]);
                ui.into_messages().collect()
            };
            for message in messages {
                let _ = state.update(message);
            }
        }
    }

    /// The tray's popup is where it was at first, frame after frame, while `surfaces` draw.
    fn stays_under_the_chevron(state: &mut Bar, surfaces: &[(Id, (f32, f32))], left: f32) {
        for n in 0..5 {
            frame(state, surfaces);
            assert_eq!(state.tray_left(), left, "frame {n}: the popup moved");
        }
    }

    #[test]
    fn the_popup_opens_under_the_chevron_after_a_panel_and_back() {
        let (mut state, surface) = bar();
        let bar = (surface, bar_size());
        frame(&mut state, &[bar]);
        let chevron = state.tray.chevron.expect("the chevron says where it is");
        let left = state.tray_left();
        let width = sherlock_ui::tray::width(3);
        // Centred under the chevron, within the end of the bar.
        let expected = (chevron.center_x() - width / 2.0).min(bar_size().0 - width);
        assert!(
            (left - expected).abs() < 1.0,
            "{left} instead of {expected}"
        );
        assert!(
            left > bar_size().0 / 2.0,
            "on the right, where the chevron is"
        );
        let panel_size = (420.0, 700.0);

        // The control centre, then the chevron: the panel's popup goes, the tray's comes.
        let _ = state.update(Message::TogglePanel(Panel::Control));
        let panel = state.panel_surface().expect("the panel opens");
        frame(&mut state, &[bar, (panel, panel_size)]);
        let _ = state.update(Message::ToggleTray);
        assert_eq!(state.panel_surface(), None);
        let popup = state.tray.popup.expect("the popup opens");
        let tray_size = (state.tray.size.0 as f32, state.tray.size.1 as f32);
        // The panel's surface is not closed yet: it still draws, as it was.
        let surfaces = [bar, (panel, panel_size), (popup, tray_size)];
        stays_under_the_chevron(&mut state, &surfaces, left);
        let _ = state.update(Message::Closed(panel));
        stays_under_the_chevron(&mut state, &[bar, (popup, tray_size)], left);

        // The other way: the calendar while the popup is open, then the chevron again.
        let _ = state.update(Message::TogglePanel(Panel::Calendar));
        assert_eq!(state.tray.popup, None);
        let calendar = state.panel_surface().expect("the calendar opens");
        let surfaces = [bar, (popup, tray_size), (calendar, panel_size)];
        stays_under_the_chevron(&mut state, &surfaces, left);
        let _ = state.update(Message::Closed(popup));
        let _ = state.update(Message::ToggleTray);
        let again = state.tray.popup.expect("the popup opens again");
        let surfaces = [bar, (calendar, panel_size), (again, tray_size)];
        stays_under_the_chevron(&mut state, &surfaces, left);
        assert_eq!(
            state.tray.chevron,
            Some(chevron),
            "the chevron stays where it is"
        );
    }
}
