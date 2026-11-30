//! The entrance of the login screen, in the journal (lot D-24i). On the reference laptop the
//! screen showed for an instant, then nothing until the mouse moved: the entrance moves on only
//! with the frames the compositor gives (`window::frames`). So the log says when the first frame
//! came, the first frames of the entrance one by one, every frame that came after a long wait,
//! and how the entrance ended; every frame of it at the debug level.

use std::time::{Duration, Instant};

/// The first frames of the entrance said one by one.
pub const FIRST_FRAMES: u32 = 8;
/// A frame that comes later than this after the previous one is said.
pub const LONG_GAP: Duration = Duration::from_millis(100);
/// At most this many of them.
pub const MAX_GAPS: u32 = 20;

/// What a frame of the entrance has to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// The first frame, `after` the screen was created.
    First { after: Duration },
    /// One of the first frames, or one after a long gap (`long`), `at` from the start of the
    /// entrance.
    Frame {
        index: u32,
        at: Duration,
        gap: Duration,
        long: bool,
    },
    /// Any other frame of the entrance: for the debug level.
    Quiet {
        index: u32,
        at: Duration,
        gap: Duration,
    },
    /// The entrance is over, after `frames` frames over `length`, the longest wait between two
    /// of them `longest`; `by_key`: a key ended it.
    Over {
        frames: u32,
        length: Duration,
        longest: Duration,
        by_key: bool,
    },
}

/// The frames of the entrance.
#[derive(Debug)]
pub struct Entrance {
    created: Instant,
    frames: u32,
    last: Option<Instant>,
    longest: Duration,
    gaps: u32,
    over: bool,
}

impl Entrance {
    /// The screen was created at `created`.
    pub fn new(created: Instant) -> Self {
        Self {
            created,
            frames: 0,
            last: None,
            longest: Duration::ZERO,
            gaps: 0,
            over: false,
        }
    }

    /// A frame came `now`, `at` from the start of the entrance; `running`: the entrance goes on.
    pub fn frame(&mut self, now: Instant, at: Duration, running: bool) -> Option<Note> {
        if self.over {
            return None;
        }
        let Some(last) = self.last.replace(now) else {
            self.frames = 1;
            return Some(Note::First {
                after: now.saturating_duration_since(self.created),
            });
        };
        let gap = now.saturating_duration_since(last);
        self.longest = self.longest.max(gap);
        if !running {
            return self.end(at, false);
        }
        self.frames += 1;
        let index = self.frames;
        let long = gap > LONG_GAP && self.gaps < MAX_GAPS;
        if long {
            self.gaps += 1;
        }
        Some(match index <= FIRST_FRAMES || long {
            true => Note::Frame {
                index,
                at,
                gap,
                long,
            },
            false => Note::Quiet { index, at, gap },
        })
    }

    /// A key ended the entrance, `at` from its start.
    pub fn key(&mut self, at: Duration) -> Option<Note> {
        self.end(at, true)
    }

    fn end(&mut self, at: Duration, by_key: bool) -> Option<Note> {
        if std::mem::replace(&mut self.over, true) {
            return None;
        }
        Some(Note::Over {
            frames: self.frames,
            length: at,
            longest: self.longest,
            by_key,
        })
    }
}

/// Says `note` in the log.
pub fn say(note: Note) {
    let ms = |d: Duration| d.as_millis() as u64;
    match note {
        Note::First { after } => {
            tracing::info!(after_ms = ms(after), "first frame: the entrance starts");
        }
        Note::Frame {
            index,
            at,
            gap,
            long: false,
        } => tracing::info!(index, at_ms = ms(at), gap_ms = ms(gap), "entrance frame"),
        Note::Frame { index, at, gap, .. } => tracing::info!(
            index,
            at_ms = ms(at),
            gap_ms = ms(gap),
            "entrance frame after a long wait"
        ),
        Note::Quiet { index, at, gap } => {
            tracing::debug!(index, at_ms = ms(at), gap_ms = ms(gap), "entrance frame");
        }
        Note::Over {
            frames,
            length,
            longest,
            by_key,
        } => tracing::info!(
            frames,
            length_ms = ms(length),
            longest_gap_ms = ms(longest),
            by_key,
            "the entrance is over"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn the_first_frames_and_the_long_waits_are_said_then_the_end() {
        let created = Instant::now();
        let mut entrance = Entrance::new(created);
        let start = created + 300 * MS;
        assert_eq!(
            entrance.frame(start, Duration::ZERO, true),
            Some(Note::First { after: 300 * MS })
        );
        // Frames 2 to 8 one by one, at 7 ms.
        for index in 2..=FIRST_FRAMES {
            let at = 7 * MS * (index - 1);
            let note = entrance.frame(start + at, at, true);
            assert_eq!(
                note,
                Some(Note::Frame {
                    index,
                    at,
                    gap: 7 * MS,
                    long: false
                })
            );
        }
        // Then quiet.
        let at = 7 * MS * FIRST_FRAMES;
        assert!(matches!(
            entrance.frame(start + at, at, true),
            Some(Note::Quiet { index: 9, .. })
        ));
        // Frozen for 900 ms: said.
        let late = at + 900 * MS;
        assert_eq!(
            entrance.frame(start + late, late, true),
            Some(Note::Frame {
                index: 10,
                at: late,
                gap: 900 * MS,
                long: true
            })
        );
        // Over by time.
        let end = 1450 * MS;
        assert_eq!(
            entrance.frame(start + end, end, false),
            Some(Note::Over {
                frames: 10,
                length: end,
                longest: 900 * MS,
                by_key: false
            })
        );
        // Said once.
        assert_eq!(entrance.frame(start + end + MS, end + MS, false), None);
        assert_eq!(entrance.key(end), None);
    }

    #[test]
    fn a_key_ends_it_and_the_long_waits_said_are_bounded() {
        let created = Instant::now();
        let mut entrance = Entrance::new(created);
        entrance.frame(created, Duration::ZERO, true);
        let mut said = 0;
        for i in 1..=(MAX_GAPS + 5) {
            let at = 200 * MS * i;
            if let Some(Note::Frame { long: true, .. }) = entrance.frame(created + at, at, true) {
                said += 1;
            }
        }
        assert_eq!(said, MAX_GAPS);
        assert!(matches!(
            entrance.key(Duration::from_secs(6)),
            Some(Note::Over { by_key: true, .. })
        ));
    }
}
