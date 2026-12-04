//! The pointer starts at the centre of the primary screen, not at the top left corner of the
//! space (lot Q-162): the login screen and the session are this compositor, whose pointer had
//! no position until the first motion.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use compositor::State;
    use smithay::{
        output::{Mode, Output, PhysicalProperties, Subpixel},
        reexports::calloop::EventLoop,
        utils::{Logical, Point},
    };

    fn state() -> State {
        let event_loop: EventLoop<'static, State> = EventLoop::try_new().unwrap();
        State::new(&event_loop).unwrap()
    }

    fn pointer(state: &State) -> Point<f64, Logical> {
        state.seat.get_pointer().unwrap().current_location()
    }

    /// A screen named like a connector, of `w` by `h` pixels.
    fn screen(name: &str, w: i32, h: i32) -> Output {
        let properties = PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "test".into(),
            model: "test".into(),
        };
        let output = Output::new(name.into(), properties);
        let mode = Mode {
            size: (w, h).into(),
            refresh: 60_000,
        };
        output.change_current_state(Some(mode), None, None, None);
        output
    }

    #[test]
    fn the_pointer_starts_at_the_centre_of_the_first_screen() {
        let mut state = state();
        state.add_output((1920, 1080).into(), 1.0);
        assert_eq!(pointer(&state), (960.0, 540.0).into());
        // A second screen does not take it.
        state.add_output((1280, 720).into(), 1.0);
        assert_eq!(pointer(&state), (960.0, 540.0).into());
    }

    #[test]
    fn the_internal_screen_comes_after_an_external_one() {
        let mut state = state();
        state.add_screen(screen("HDMI-A-1", 3840, 2160), (3840, 2160).into(), 2.0);
        assert_eq!(pointer(&state), (960.0, 540.0).into());
        state.add_screen(screen("eDP-1", 1920, 1080), (1920, 1080).into(), 1.0);
        let at = pointer(&state);
        // The internal screen is to the right of the first: the pointer is on it.
        assert_eq!(at, (1920.0 + 960.0, 540.0).into());
    }

    #[test]
    fn a_pointer_the_user_moved_stays_where_it_is() {
        let mut state = state();
        state.add_output((1920, 1080).into(), 1.0);
        state.pointer_motion((100.0, 200.0).into(), 1);
        state.add_screen(screen("eDP-1", 1920, 1080), (1920, 1080).into(), 1.0);
        assert_eq!(pointer(&state), (100.0, 200.0).into());
    }
}
