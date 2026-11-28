//! The light mode chosen by itself (lot D-26q), without a backend: the first frames of a slow
//! machine set « Effets visuels » to « Réduits » in `appearance.conf`, once, and never over a
//! choice of the user; a fast machine keeps every effect.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use compositor::State;
    use smithay::reexports::calloop::EventLoop;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("light-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The first frames, each taking `took`.
    fn frames(state: &mut State, took: Duration) {
        for _ in 0..sherlock_ui::light::FRAMES {
            state.light_frame(took);
        }
    }

    #[test]
    fn a_slow_start_reduces_the_effects_once_and_never_over_a_choice() {
        let dir = folder("slow");
        let file = dir.join("appearance.conf");
        std::fs::write(&file, "[Appearance]\nTheme=dark\n").unwrap();
        let event_loop = EventLoop::try_new().unwrap();
        let mut state = State::new(&event_loop).unwrap();
        // The renderer is the processor's: slow, whatever the frames.
        state.enable_light_probe(true, Some(file.clone()), false);
        frames(&mut state, Duration::from_millis(2));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            text.contains("Effects=reduced") && text.contains("Theme=dark"),
            "{text}"
        );
        // The user puts them back: the next session keeps the choice.
        std::fs::write(&file, "[Appearance]\nEffects=full\n").unwrap();
        state.enable_light_probe(true, Some(file.clone()), false);
        frames(&mut state, Duration::from_millis(40));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "[Appearance]\nEffects=full\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slow_frames_reduce_the_effects_fast_ones_keep_them() {
        let dir = folder("frames");
        let file = dir.join("appearance.conf");
        let event_loop = EventLoop::try_new().unwrap();
        let mut state = State::new(&event_loop).unwrap();
        // A chip, fast frames: every effect, nothing written (the machine running the test
        // has enough memory and threads, or else it is slow for them too).
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let roomy = threads >= sherlock_ui::light::MIN_THREADS
            && compositor::light::memory_kib(&meminfo)
                .is_some_and(|k| k >= sherlock_ui::light::MIN_MEMORY_KIB);
        state.enable_light_probe(false, Some(file.clone()), false);
        frames(&mut state, Duration::from_millis(2));
        assert_eq!(file.exists(), !roomy);
        // Frames of 20 ms: slow.
        let _ = std::fs::remove_file(&file);
        state.enable_light_probe(false, Some(file.clone()), false);
        frames(&mut state, Duration::from_millis(20));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("Effects=reduced"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
