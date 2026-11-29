//! Where Sherlock looks when nothing tells him (lot M-01): the pointer while it moves, then,
//! once it rests or leaves, back ahead, glancing around now and then. A point given to the
//! widget (the password field while it is typed) comes first.
//!
//! Points are relative to the top left corner of the widget, in logical pixels, as
//! `Sherlock3d::look_at`'s. Pure: time comes from `advance`, the glances from a small
//! deterministic generator, so that the tests know where he looks.

/// After this long without moving, the pointer is no longer followed, in seconds.
pub const IDLE: f32 = 5.0;
/// Shortest and longest wait at rest before a glance around, in seconds.
pub const GLANCE_WAIT: (f32, f32) = (4.0, 9.0);
/// How long a glance lasts, in seconds.
pub const GLANCE: f32 = 1.2;
/// How far a glance goes from the middle of the widget, in widths and heights.
pub const GLANCE_REACH: (f32, f32) = (0.9, 0.35);

/// What the gaze follows.
#[derive(Debug, Clone)]
pub struct Follow {
    /// The pointer, and how long ago it last moved.
    pointer: Option<([f32; 2], f32)>,
    /// The size of the widget, for the glances.
    size: [f32; 2],
    /// At rest: time until the next glance, or the glance shown and how long it has left.
    until_glance: f32,
    glance: Option<([f32; 2], f32)>,
    seed: u32,
}

impl Default for Follow {
    fn default() -> Self {
        Self::new(0x5eed)
    }
}

impl Follow {
    /// A follower whose glances come from `seed`.
    pub fn new(seed: u32) -> Self {
        let mut follow = Self {
            pointer: None,
            size: [1.0, 1.0],
            until_glance: 0.0,
            glance: None,
            seed: seed.max(1),
        };
        follow.until_glance = follow.wait();
        follow
    }

    /// The pointer moved to `at`, relative to the widget; `None`: it left the surface.
    pub fn pointer(&mut self, at: Option<[f32; 2]>) {
        self.pointer = at
            .filter(|p| p.iter().all(|v| v.is_finite()))
            .map(|p| (p, 0.0));
        if self.pointer.is_some() {
            self.glance = None;
        }
    }

    /// The widget's size, for the glances around it.
    pub fn resize(&mut self, size: [f32; 2]) {
        self.size = [size[0].max(1.0), size[1].max(1.0)];
    }

    /// Moves time on by `dt` seconds.
    pub fn advance(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.25);
        if let Some((_, still)) = &mut self.pointer {
            *still += dt;
            if *still < IDLE {
                return;
            }
        }
        match &mut self.glance {
            Some((_, left)) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.glance = None;
                    self.until_glance = self.wait();
                }
            }
            None => {
                self.until_glance -= dt;
                if self.until_glance <= 0.0 {
                    let (x, y) = (self.unit() * 2.0 - 1.0, self.unit() * 2.0 - 1.0);
                    let [w, h] = self.size;
                    let at = [
                        w / 2.0 + x * GLANCE_REACH.0 * w,
                        h / 2.0 + y * GLANCE_REACH.1 * h,
                    ];
                    self.glance = Some((at, GLANCE));
                }
            }
        }
    }

    /// Where to look: the pointer while it moves, a glance, or `None`: ahead.
    pub fn target(&self) -> Option<[f32; 2]> {
        match self.pointer {
            Some((at, still)) if still < IDLE => Some(at),
            _ => self.glance.map(|(at, _)| at),
        }
    }

    /// A number in [0, 1), from a xorshift generator.
    fn unit(&mut self) -> f32 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    fn wait(&mut self) -> f32 {
        GLANCE_WAIT.0 + self.unit() * (GLANCE_WAIT.1 - GLANCE_WAIT.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_is_followed_until_it_rests_then_glances_come_and_go() {
        // Time moves on by steps, as frames do (`advance` takes a quarter second at most).
        let run = |follow: &mut Follow, seconds: f32| {
            for _ in 0..(seconds * 10.0).round() as usize {
                follow.advance(0.1);
            }
        };
        let mut follow = Follow::new(7);
        follow.resize([200.0, 200.0]);
        assert_eq!(follow.target(), None, "ahead at first");
        follow.pointer(Some([900.0, -40.0]));
        run(&mut follow, IDLE - 0.2);
        assert_eq!(follow.target(), Some([900.0, -40.0]));
        run(&mut follow, 0.3);
        assert_eq!(follow.target(), None, "the pointer rests: ahead again");
        // At rest, a glance within its reach comes, lasts, and goes.
        let mut glanced = None;
        for _ in 0..(GLANCE_WAIT.1 * 10.0) as usize + 1 {
            follow.advance(0.1);
            if let Some(at) = follow.target() {
                glanced = Some(at);
                break;
            }
        }
        let at = glanced.expect("a glance within the longest wait");
        assert!((at[0] - 100.0).abs() <= GLANCE_REACH.0 * 200.0 + 0.01);
        assert!((at[1] - 100.0).abs() <= GLANCE_REACH.1 * 200.0 + 0.01);
        run(&mut follow, GLANCE + 0.1);
        assert_eq!(follow.target(), None);
        // The pointer moves again: followed at once; it leaves: ahead.
        follow.pointer(Some([10.0, 10.0]));
        assert_eq!(follow.target(), Some([10.0, 10.0]));
        follow.pointer(None);
        assert_eq!(follow.target(), None);
        follow.pointer(Some([f32::NAN, 1.0]));
        assert_eq!(follow.target(), None, "a point that is not one is ignored");
    }
}
