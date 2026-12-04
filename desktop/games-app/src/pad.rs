//! The controllers, read from their event devices (`/dev/input/event*` that udev marks
//! `ID_INPUT_JOYSTICK`, which logind opens to the session's user): the cross, the left stick,
//! A, B, X/Y, Start, the shoulders and the guide button, as the Linux gamepad specification
//! names them. Neither iced nor the compositor reads controllers; the game reads them itself.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use iced::futures::Stream;
use iced::futures::channel::mpsc;

use crate::focus::Direction;

/// What a controller asks the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Move(Direction),
    /// A: the focused part.
    Select,
    /// B: back, or close the sheet.
    Back,
    /// X, Y or Start: the options of the focused game.
    Options,
    /// The shoulders: the previous or next section.
    Previous,
    Next,
    /// The guide button: back to the library.
    Home,
}

const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;
/// How often new controllers are looked for.
const RESCAN: Duration = Duration::from_secs(2);

/// What a button pressed asks.
pub fn key(code: u16) -> Option<Press> {
    Some(match code {
        0x130 => Press::Select,                  // BTN_SOUTH, A
        0x131 => Press::Back,                    // BTN_EAST, B
        0x133 | 0x134 | 0x13b => Press::Options, // X, Y (as drivers name them), START
        0x136 => Press::Previous,                // BTN_TL
        0x137 => Press::Next,                    // BTN_TR
        0x13c => Press::Home,                    // BTN_MODE
        0x220 => Press::Move(Direction::Up),
        0x221 => Press::Move(Direction::Down),
        0x222 => Press::Move(Direction::Left),
        0x223 => Press::Move(Direction::Right),
        _ => return None,
    })
}

/// A stick's axis read as -1, 0 or 1, with a band between so that a stick at rest near the
/// threshold does not flicker.
#[derive(Debug, Clone, Copy)]
pub struct Axis {
    pub min: i32,
    pub max: i32,
    pub at: i8,
}

impl Axis {
    /// The new position for `value`, and whether it just left the middle.
    pub fn feed(&mut self, value: i32) -> Option<i8> {
        let middle = (i64::from(self.min) + i64::from(self.max)) / 2;
        let half = (i64::from(self.max) - i64::from(self.min)) / 2;
        if half <= 0 {
            return None;
        }
        let offset = (i64::from(value) - middle) * 100 / half;
        let at = match (self.at, offset) {
            (_, o) if o >= 60 => 1,
            (_, o) if o <= -60 => -1,
            (1, o) if o > 30 => 1,
            (-1, o) if o < -30 => -1,
            _ => 0,
        };
        let changed = at != self.at;
        self.at = at;
        (changed && at != 0).then_some(at)
    }
}

/// The direction of an axis' position.
fn direction(code: u16, at: i8) -> Option<Direction> {
    match (code, at) {
        (ABS_X | ABS_HAT0X, -1) => Some(Direction::Left),
        (ABS_X | ABS_HAT0X, 1) => Some(Direction::Right),
        (ABS_Y | ABS_HAT0Y, -1) => Some(Direction::Up),
        (ABS_Y | ABS_HAT0Y, 1) => Some(Direction::Down),
        _ => None,
    }
}

/// Whether udev marked the event device `name` (`event7`) a joystick.
pub fn joystick(sys_input: &Path, udev_data: &Path, name: &str) -> bool {
    let Ok(dev) = std::fs::read_to_string(sys_input.join(name).join("dev")) else {
        return false;
    };
    let Some((major, minor)) = dev.trim().split_once(':') else {
        return false;
    };
    std::fs::read_to_string(udev_data.join(format!("c{major}:{minor}")))
        .is_ok_and(|data| data.lines().any(|l| l == "E:ID_INPUT_JOYSTICK=1"))
}

/// The range of an absolute axis, by `EVIOCGABS`.
fn range(file: &std::fs::File, code: u16) -> Option<(i32, i32)> {
    use std::os::fd::AsRawFd;
    // struct input_absinfo: value, minimum, maximum, fuzz, flat, resolution.
    let mut info = [0i32; 6];
    let size = std::mem::size_of_val(&info) as libc::c_ulong;
    // _IOR('E', 0x40 + abs, struct input_absinfo)
    let request: libc::c_ulong =
        (2 << 30) | (size << 16) | (0x45 << 8) | (0x40 + code as libc::c_ulong);
    // SAFETY: `file` is an open event device for the call's length, and `info` is a buffer of
    // exactly the size the request names, which the kernel fills.
    let done = unsafe { libc::ioctl(file.as_raw_fd(), request as _, info.as_mut_ptr()) };
    (done == 0 && info[2] > info[1]).then_some((info[1], info[2]))
}

/// Reads one controller until it goes or the interface stops listening.
fn read(path: &Path, sender: &mpsc::UnboundedSender<Press>) {
    let Ok(mut file) = std::fs::File::open(path) else {
        return;
    };
    let axis = |code| range(&file, code).map(|(min, max)| Axis { min, max, at: 0 });
    let mut axes = [
        (ABS_X, axis(ABS_X)),
        (ABS_Y, axis(ABS_Y)),
        (
            ABS_HAT0X,
            Some(Axis {
                min: -1,
                max: 1,
                at: 0,
            }),
        ),
        (
            ABS_HAT0Y,
            Some(Axis {
                min: -1,
                max: 1,
                at: 0,
            }),
        ),
    ];
    // struct input_event on 64-bit Linux: a timeval (16 bytes), type, code, value.
    let mut event = [0u8; 24];
    while file.read_exact(&mut event).is_ok() {
        let kind = u16::from_ne_bytes([event[16], event[17]]);
        let code = u16::from_ne_bytes([event[18], event[19]]);
        let value = i32::from_ne_bytes([event[20], event[21], event[22], event[23]]);
        let press = match kind {
            EV_KEY if value == 1 => key(code),
            EV_ABS => axes
                .iter_mut()
                .find(|(c, _)| *c == code)
                .and_then(|(_, axis)| axis.as_mut())
                .and_then(|axis| axis.feed(value))
                .and_then(|at| direction(code, at))
                .map(Press::Move),
            _ => None,
        };
        if let Some(press) = press
            && sender.unbounded_send(press).is_err()
        {
            return;
        }
    }
}

/// The presses of every controller plugged in, now or later.
pub fn presses() -> impl Stream<Item = Press> + use<> {
    let (sender, receiver) = mpsc::unbounded();
    let spawned = std::thread::Builder::new()
        .name("controllers".into())
        .spawn(move || {
            let sys = PathBuf::from("/sys/class/input");
            let udev = PathBuf::from("/run/udev/data");
            let mut reading: HashSet<String> = HashSet::new();
            let live = std::sync::Arc::new(std::sync::Mutex::new(HashSet::<String>::new()));
            while !sender.is_closed() {
                let names: Vec<String> = std::fs::read_dir(&sys)
                    .map(|entries| {
                        entries
                            .flatten()
                            .map(|e| e.file_name().to_string_lossy().into_owned())
                            .filter(|n| n.starts_with("event"))
                            .collect()
                    })
                    .unwrap_or_default();
                // A controller unplugged leaves the set when its thread ends.
                if let Ok(live) = live.lock() {
                    reading.retain(|n| live.contains(n));
                }
                for name in names {
                    if reading.contains(&name) || !joystick(&sys, &udev, &name) {
                        continue;
                    }
                    tracing::info!(device = %name, "controller found");
                    reading.insert(name.clone());
                    if let Ok(mut live) = live.lock() {
                        live.insert(name.clone());
                    }
                    let sender = sender.clone();
                    let live = live.clone();
                    let _ = std::thread::Builder::new()
                        .name(format!("controller-{name}"))
                        .spawn(move || {
                            read(&Path::new("/dev/input").join(&name), &sender);
                            if let Ok(mut live) = live.lock() {
                                live.remove(&name);
                            }
                        });
                }
                std::thread::sleep(RESCAN);
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "the controllers are not read");
    }
    receiver
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_the_buttons() {
        assert_eq!(key(0x130), Some(Press::Select));
        assert_eq!(key(0x131), Some(Press::Back));
        assert_eq!(key(0x13b), Some(Press::Options));
        assert_eq!(key(0x221), Some(Press::Move(Direction::Down)));
        assert_eq!(key(0x110), None);
    }

    #[test]
    fn a_stick_moves_once_per_push() {
        let mut x = Axis {
            min: -32768,
            max: 32767,
            at: 0,
        };
        assert_eq!(x.feed(1000), None);
        assert_eq!(x.feed(25000), Some(1));
        // Held, then wobbling above the release threshold: no new move.
        assert_eq!(x.feed(30000), None);
        assert_eq!(x.feed(12000), None);
        assert_eq!(x.feed(0), None);
        assert_eq!(x.feed(-30000), Some(-1));
        assert_eq!(direction(ABS_X, -1), Some(Direction::Left));
        let mut hat = Axis {
            min: -1,
            max: 1,
            at: 0,
        };
        assert_eq!(hat.feed(1), Some(1));
        assert_eq!(hat.feed(0), None);
        assert_eq!(hat.feed(1), Some(1));
    }

    #[test]
    fn knows_a_joystick_by_udev() {
        let root = std::env::temp_dir().join(format!("games-pad-{}", std::process::id()));
        let sys = root.join("sys");
        let udev = root.join("udev");
        std::fs::create_dir_all(sys.join("event7")).unwrap();
        std::fs::create_dir_all(sys.join("event3")).unwrap();
        std::fs::create_dir_all(&udev).unwrap();
        std::fs::write(sys.join("event7/dev"), "13:71\n").unwrap();
        std::fs::write(sys.join("event3/dev"), "13:67\n").unwrap();
        std::fs::write(udev.join("c13:71"), "E:ID_INPUT=1\nE:ID_INPUT_JOYSTICK=1\n").unwrap();
        std::fs::write(udev.join("c13:67"), "E:ID_INPUT_KEYBOARD=1\n").unwrap();
        assert!(joystick(&sys, &udev, "event7"));
        assert!(!joystick(&sys, &udev, "event3"));
        assert!(!joystick(&sys, &udev, "event9"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
