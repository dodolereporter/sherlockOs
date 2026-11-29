//! Where the companion stands (lot A-24d): its distance to the right and bottom edges of the
//! screen, kept in `$XDG_STATE_HOME/sherlockos/companion` (« right bottom ») once it is dropped
//! somewhere else, read again at the next start.

use std::path::{Path, PathBuf};

use iced_exwlshell::reexport::Margin;
use sherlock_ui::presence::COMPANION_MARGIN;

/// Farthest from the edges a place goes: past any screen, a file changed by hand stays sane.
const FARTHEST: i32 = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub right: i32,
    pub bottom: i32,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            right: COMPANION_MARGIN,
            bottom: COMPANION_MARGIN,
        }
    }
}

impl Place {
    /// Moved by `dx`, `dy` (the pointer's move, right and down): away from the edges it is
    /// measured from, never past them.
    pub fn moved(self, dx: f32, dy: f32) -> Self {
        let step = |from: i32, by: f32| (from - by.round() as i32).clamp(0, FARTHEST);
        Self {
            right: step(self.right, dx),
            bottom: step(self.bottom, dy),
        }
    }

    pub fn margin(self) -> Margin {
        Margin {
            top: 0,
            right: self.right,
            bottom: self.bottom,
            left: 0,
        }
    }

    /// « right bottom »: `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace().map(str::parse::<i32>);
        let (Some(Ok(right)), Some(Ok(bottom)), None) = (words.next(), words.next(), words.next())
        else {
            return None;
        };
        Some(Self {
            right: right.clamp(0, FARTHEST),
            bottom: bottom.clamp(0, FARTHEST),
        })
    }
}

/// The session's file.
pub fn path() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let state = var("XDG_STATE_HOME")
        .filter(|p| p.is_absolute())
        .or_else(|| var("HOME").map(|home| home.join(".local/state")))?;
    Some(state.join("sherlockos").join("companion"))
}

/// The place kept at `path`, or the default one.
pub fn read(path: &Path) -> Place {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| Place::parse(&text))
        .unwrap_or_default()
}

/// Keeps `place` at `path`, off the interface thread.
pub fn save(path: PathBuf, place: Place) {
    let spawned = std::thread::Builder::new()
        .name(String::from("companion-place"))
        .spawn(move || {
            let written = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| {
                    std::fs::write(&path, format!("{} {}\n", place.right, place.bottom))
                });
            if let Err(error) = written {
                tracing::warn!(%error, "the companion's place not kept");
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "cannot keep the companion's place");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_moves_it_away_from_its_edges_never_past_them() {
        let place = Place::default();
        let moved = place.moved(-100.0, -40.0);
        assert_eq!(
            (moved.right, moved.bottom),
            (132, 72),
            "dragged left and up"
        );
        let back = moved.moved(500.0, 500.0);
        assert_eq!((back.right, back.bottom), (0, 0), "never past the edges");
        assert_eq!(
            Place::parse("120 48\n"),
            Some(Place {
                right: 120,
                bottom: 48
            })
        );
        assert_eq!(
            Place::parse("-5 99999999"),
            Some(Place {
                right: 0,
                bottom: FARTHEST
            })
        );
        assert_eq!(Place::parse("120"), None);
        assert_eq!(Place::parse("a b"), None);
    }
}
