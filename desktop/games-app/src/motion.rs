//! The interface's movements (lot J-27): the focused cover growing, a screen coming in, the
//! background crossing from one game's picture to the next and sliding a little with the focus
//! (parallax), a shelf sliding to keep the focus in view, the placeholders breathing while the
//! library loads. All eased tweens of `sherlock_ui::games` durations, read at `now`, so that a
//! capture taken later than they last is still.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use sherlock_ui::games as look;
use sherlock_ui::motion::Ease;

/// A value going from `from` to `to` from `start`, over `length`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tween {
    from: f32,
    to: f32,
    start: Instant,
    length: Duration,
}

impl Tween {
    pub fn still(value: f32, now: Instant) -> Self {
        Self {
            from: value,
            to: value,
            start: now,
            length: Duration::ZERO,
        }
    }

    pub fn value(&self, now: Instant) -> f32 {
        let t = progress(self.start, self.length, now);
        self.from + (self.to - self.from) * Ease::OutCubic.apply(t)
    }

    /// Goes towards `to` from where it is now.
    pub fn retarget(&mut self, to: f32, now: Instant, length: Duration) {
        if (to - self.to).abs() < f32::EPSILON {
            return;
        }
        *self = Self {
            from: self.value(now),
            to,
            start: now,
            length,
        };
    }

    pub fn moving(&self, now: Instant) -> bool {
        now < self.start + self.length
    }
}

/// How far `length` has run at `now`, from 0 to 1.
pub fn progress(start: Instant, length: Duration, now: Instant) -> f32 {
    if length.is_zero() {
        return 1.0;
    }
    (now.saturating_duration_since(start).as_secs_f32() / length.as_secs_f32()).clamp(0.0, 1.0)
}

/// Every movement of the interface.
#[derive(Debug, Clone)]
pub struct Motion {
    pub now: Instant,
    /// When the focus last moved: the focused cover grows from then.
    focus_at: Instant,
    /// When the screen last changed: it comes in from then.
    screen_at: Instant,
    /// The background's game, the one it leaves, since when.
    pub backdrop: Option<String>,
    pub previous: Option<String>,
    backdrop_at: Instant,
    parallax: Tween,
    /// Each shelf's slide, in pixels, by its row.
    slides: HashMap<usize, Tween>,
    /// When the interface started: the placeholders breathe from then.
    started: Instant,
}

impl Motion {
    pub fn new(now: Instant) -> Self {
        Self {
            now,
            focus_at: now,
            screen_at: now,
            backdrop: None,
            previous: None,
            backdrop_at: now,
            parallax: Tween::still(0.0, now),
            slides: HashMap::new(),
            started: now,
        }
    }

    pub fn focus_moved(&mut self) {
        self.focus_at = self.now;
    }

    pub fn screen_changed(&mut self) {
        self.screen_at = self.now;
        self.slides.clear();
    }

    /// The focused cover's scale: grows to `look::FOCUS_SCALE`.
    pub fn focus_scale(&self) -> f32 {
        let t = progress(self.focus_at, look::FOCUS_GROW, self.now);
        1.0 + (look::FOCUS_SCALE - 1.0) * Ease::OutCubic.apply(t)
    }

    /// How far the screen came in, from 0 to 1.
    pub fn entered(&self) -> f32 {
        Ease::OutCubic.apply(progress(self.screen_at, look::SCREEN_ENTER, self.now))
    }

    /// Shows `game`'s picture behind everything; the one before fades out.
    pub fn show_backdrop(&mut self, game: Option<String>) {
        if game != self.backdrop {
            self.previous = self.backdrop.take();
            self.backdrop = game;
            self.backdrop_at = self.now;
        }
    }

    /// The opacity of the background's picture, from 0 to 1, the previous one's being its
    /// complement.
    pub fn backdrop_shown(&self) -> f32 {
        Ease::OutCubic.apply(progress(self.backdrop_at, look::BACKDROP_FADE, self.now))
    }

    /// The background follows the focus' column a little.
    pub fn parallax_to(&mut self, column: usize) {
        let to = -(column.min(look::PARALLAX_COLUMNS) as f32) * look::PARALLAX_STEP;
        self.parallax.retarget(to, self.now, look::PARALLAX_MOVE);
    }

    pub fn parallax(&self) -> f32 {
        self.parallax.value(self.now)
    }

    /// Slides the shelf of `row` so that its first shown cover is `first`, of width `step`.
    pub fn slide_to(&mut self, row: usize, first: usize, step: f32) {
        let to = first as f32 * step;
        let now = self.now;
        self.slides
            .entry(row)
            .or_insert_with(|| Tween::still(to, now))
            .retarget(to, now, look::SHELF_SLIDE);
    }

    /// Whether the slide of `row` still moves.
    pub fn sliding(&self, row: usize) -> bool {
        self.slides.get(&row).is_some_and(|s| s.moving(self.now))
    }

    pub fn slide(&self, row: usize) -> f32 {
        self.slides.get(&row).map_or(0.0, |t| t.value(self.now))
    }

    /// The placeholders' opacity while the library loads, between two bounds.
    pub fn breath(&self) -> f32 {
        let period = look::SKELETON_PERIOD.as_secs_f32();
        let t = self
            .now
            .saturating_duration_since(self.started)
            .as_secs_f32()
            / period;
        let wave = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
        look::SKELETON_ALPHA.0 + (look::SKELETON_ALPHA.1 - look::SKELETON_ALPHA.0) * wave
    }

    /// Whether something still moves: frames are asked for only then.
    pub fn moving(&self, loading: bool) -> bool {
        loading
            || self.now < self.focus_at + look::FOCUS_GROW
            || self.now < self.screen_at + look::SCREEN_ENTER
            || self.now < self.backdrop_at + look::BACKDROP_FADE
            || self.parallax.moving(self.now)
            || self.slides.values().any(|s| s.moving(self.now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tweens_end_where_asked_and_turn_from_where_they_are() {
        let t0 = Instant::now();
        let mut tween = Tween::still(0.0, t0);
        tween.retarget(100.0, t0, Duration::from_millis(200));
        assert!(tween.moving(t0 + Duration::from_millis(100)));
        let middle = tween.value(t0 + Duration::from_millis(100));
        assert!(middle > 50.0 && middle < 100.0, "eased out: {middle}");
        assert_eq!(tween.value(t0 + Duration::from_secs(1)), 100.0);
        tween.retarget(
            0.0,
            t0 + Duration::from_millis(100),
            Duration::from_millis(200),
        );
        assert_eq!(tween.value(t0 + Duration::from_millis(100)), middle);
        assert_eq!(tween.value(t0 + Duration::from_secs(1)), 0.0);
    }

    #[test]
    fn everything_settles() {
        let t0 = Instant::now();
        let mut motion = Motion::new(t0);
        motion.focus_moved();
        motion.screen_changed();
        motion.show_backdrop(Some("steam:1".into()));
        motion.parallax_to(3);
        motion.slide_to(2, 4, 100.0);
        assert!(motion.moving(false));
        assert!(motion.focus_scale() < 1.01 && motion.entered() < 0.01);
        motion.now = t0 + Duration::from_secs(2);
        assert!(!motion.moving(false));
        assert!(
            motion.moving(true),
            "the placeholders breathe while loading"
        );
        assert!((motion.focus_scale() - look::FOCUS_SCALE).abs() < 1e-4);
        assert_eq!(motion.entered(), 1.0);
        assert_eq!(motion.backdrop_shown(), 1.0);
        assert_eq!(motion.parallax(), -3.0 * look::PARALLAX_STEP);
        assert_eq!(
            motion.slide(2),
            400.0,
            "a new shelf starts where it is asked"
        );
        let b = motion.breath();
        assert!(b >= look::SKELETON_ALPHA.0 && b <= look::SKELETON_ALPHA.1);
    }
}
