//! The controllers, read from their event devices (`/dev/input/event*` that udev marks
//! `ID_INPUT_JOYSTICK`, which logind opens to the session's user): the cross, the left stick,
//! the four face buttons by their place (south, east, west, north, as the Linux gamepad
//! specification names them), Start, the shoulders and the guide button. Neither iced nor the
//! compositor reads controllers; the game reads them itself.
//!
//! Each controller is told by its maker (lot J-28): Xbox and those that copy it, PlayStation,
//! Nintendo and 8BitDo, so that the hints draw its own buttons (A, ✕, B…). A controller that
//! can vibrate does, briefly, when a held action is done (`rumble`).

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use iced::futures::Stream;
use iced::futures::channel::mpsc;

use crate::focus::Direction;

/// The family of a controller, by its maker: which glyphs its buttons carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// Xbox, and the controllers that copy its layout (Logitech, PowerA, Steam's own).
    #[default]
    Xbox,
    PlayStation,
    /// Nintendo's, and 8BitDo's that print Nintendo's letters.
    Nintendo,
}

impl Kind {
    /// The kind of a controller from its USB or Bluetooth vendor and its name.
    pub fn of(vendor: u16, name: &str) -> Self {
        let name = name.to_lowercase();
        match vendor {
            0x054c => Self::PlayStation,
            0x057e | 0x2dc8 => Self::Nintendo,
            0x045e | 0x046d | 0x0e6f | 0x24c6 | 0x28de => Self::Xbox,
            _ if name.contains("dualsense")
                || name.contains("dualshock")
                || name.contains("playstation") =>
            {
                Self::PlayStation
            }
            _ if name.contains("nintendo") || name.contains("pro controller") => Self::Nintendo,
            _ => Self::Xbox,
        }
    }
}

/// A controller plugged in or paired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controller {
    /// Its event device: `event7`.
    pub device: String,
    pub name: String,
    pub kind: Kind,
    /// Its charge in percent, when its driver says it.
    pub battery: Option<u8>,
    /// It can vibrate.
    pub rumble: bool,
}

/// What the controllers tell the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Press(Press, Kind),
    Release(Press),
    Connected(Controller),
    Gone(String),
}

/// What a controller asks the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Move(Direction),
    /// A: the focused part.
    Select,
    /// B: back, or close the sheet.
    Back,
    /// The left face button (X, □): the options of the focused game; on the keyboard, erase.
    Options,
    /// The top face button (Y, △): Sherlock on the focused game (the board's « Appeler
    /// Sherlock »); on the keyboard, erase too.
    Sherlock,
    /// Start: as X and Y; on the keyboard, done.
    Menu,
    /// The keyboard's Backspace: erase a character, back otherwise.
    Erase,
    /// The shoulders: the previous or next section.
    Previous,
    Next,
    /// The guide button: the Quick Access menu.
    Home,
}

const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const EV_FF: u16 = 0x15;
const FF_RUMBLE: u16 = 0x50;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;
/// How often new controllers are looked for.
const RESCAN: Duration = Duration::from_secs(2);

/// What a button of a controller of `kind` asks. The top and left face buttons depend on the
/// driver: Xbox's (`xpad`) report them by their letters, `BTN_Y` (0x134) on top and `BTN_X`
/// (0x133) on the left; PlayStation's and Nintendo's by their place, `BTN_NORTH` (0x133) on top
/// and `BTN_WEST` (0x134) on the left.
pub fn key_of(code: u16, kind: Kind) -> Option<Press> {
    let top = match kind {
        Kind::Xbox => 0x134,
        Kind::PlayStation | Kind::Nintendo => 0x133,
    };
    match code {
        0x133 | 0x134 if code == top => Some(Press::Sherlock),
        0x133 | 0x134 => Some(Press::Options),
        _ => key(code),
    }
}

/// What a button pressed or released asks.
pub fn key(code: u16) -> Option<Press> {
    Some(match code {
        0x130 => Press::Select,          // BTN_SOUTH, A
        0x131 => Press::Back,            // BTN_EAST, B
        0x133 | 0x134 => Press::Options, // X, Y (as drivers name them)
        0x13b => Press::Menu,            // START
        0x136 => Press::Previous,        // BTN_TL
        0x137 => Press::Next,            // BTN_TR
        0x13c => Press::Home,            // BTN_MODE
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
fn read(path: &Path, kind: Kind, sender: &mpsc::UnboundedSender<Event>) {
    // Writable when it can be, to make it vibrate.
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .or_else(|_| std::fs::File::open(path));
    let Ok(mut file) = file else {
        return;
    };
    if let (Ok(copy), Some(name)) = (file.try_clone(), path.file_name())
        && let Ok(mut devices) = rumblers().lock()
    {
        devices.insert(name.to_string_lossy().into_owned(), (copy, None));
    }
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
        let type_ = u16::from_ne_bytes([event[16], event[17]]);
        let code = u16::from_ne_bytes([event[18], event[19]]);
        let value = i32::from_ne_bytes([event[20], event[21], event[22], event[23]]);
        let event = match type_ {
            EV_KEY if value == 1 => key_of(code, kind).map(|p| Event::Press(p, kind)),
            EV_KEY if value == 0 => key_of(code, kind).map(Event::Release),
            EV_ABS => axes
                .iter_mut()
                .find(|(c, _)| *c == code)
                .and_then(|(_, axis)| axis.as_mut())
                .and_then(|axis| axis.feed(value))
                .and_then(|at| direction(code, at))
                .map(|d| Event::Press(Press::Move(d), kind)),
            _ => None,
        };
        if let Some(event) = event
            && sender.unbounded_send(event).is_err()
        {
            return;
        }
    }
}

/// What a controller of `/sys/class/input/<name>` is: its name, maker, charge, vibration.
pub fn describe(sys_input: &Path, name: &str) -> Controller {
    let device = sys_input.join(name).join("device");
    let text = |file: &str| {
        std::fs::read_to_string(device.join(file))
            .map(|t| t.trim().to_owned())
            .unwrap_or_default()
    };
    let label = text("name");
    let vendor = u16::from_str_radix(&text("id/vendor"), 16).unwrap_or(0);
    // The charge, under the HID device's power supply.
    let battery = std::fs::read_dir(device.join("device/power_supply"))
        .ok()
        .and_then(|mut entries| entries.next())
        .and_then(|e| e.ok())
        .and_then(|e| std::fs::read_to_string(e.path().join("capacity")).ok())
        .and_then(|c| c.trim().parse::<u8>().ok())
        .filter(|c| *c <= 100);
    // EV_FF in the device's event types.
    let rumble =
        u64::from_str_radix(&text("capabilities/ev"), 16).is_ok_and(|ev| ev & (1 << EV_FF) != 0);
    Controller {
        device: name.to_owned(),
        kind: Kind::of(vendor, &label),
        name: if label.is_empty() {
            name.to_owned()
        } else {
            label
        },
        battery,
        rumble,
    }
}

/// Each controller's event device opened, the rumble effect uploaded to it, by its name.
type Rumblers = HashMap<String, (std::fs::File, Option<i16>)>;

/// The controllers that can vibrate, by their event device, with the effect uploaded to each.
fn rumblers() -> &'static Mutex<Rumblers> {
    static RUMBLERS: OnceLock<Mutex<Rumblers>> = OnceLock::new();
    RUMBLERS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Makes `device` vibrate (every controller when `None`) for `ms` milliseconds, its two motors at
/// `strong` and `weak` out of 65535. A controller that cannot is left alone.
pub fn rumble(device: Option<&str>, ms: u16, strong: u16, weak: u16) {
    let Ok(mut devices) = rumblers().lock() else {
        return;
    };
    for (name, (file, effect)) in devices.iter_mut() {
        if device.is_some_and(|d| d != name) {
            continue;
        }
        if let Some(id) = upload(file, *effect, ms, strong, weak) {
            *effect = Some(id);
            play(file, id);
        }
    }
}

/// `struct ff_effect` of the kernel's `input.h`, a rumble: type, id, direction, trigger,
/// replay, then the union whose rumble part is two magnitudes, the union 8-byte aligned.
#[repr(C)]
struct FfEffect {
    kind: u16,
    id: i16,
    direction: u16,
    trigger_button: u16,
    trigger_interval: u16,
    replay_length: u16,
    replay_delay: u16,
    _pad: u16,
    strong: u16,
    weak: u16,
    _rest: [u8; 28],
}

/// Uploads a rumble effect (`EVIOCSFF`), replacing `effect` when there is one.
fn upload(
    file: &std::fs::File,
    effect: Option<i16>,
    ms: u16,
    strong: u16,
    weak: u16,
) -> Option<i16> {
    use std::os::fd::AsRawFd;
    let mut ff = FfEffect {
        kind: FF_RUMBLE,
        id: effect.unwrap_or(-1),
        direction: 0,
        trigger_button: 0,
        trigger_interval: 0,
        replay_length: ms,
        replay_delay: 0,
        _pad: 0,
        strong,
        weak,
        _rest: [0; 28],
    };
    let size = std::mem::size_of::<FfEffect>() as libc::c_ulong;
    // _IOW('E', 0x80, struct ff_effect)
    let request: libc::c_ulong = (1 << 30) | (size << 16) | (0x45 << 8) | 0x80;
    // SAFETY: `file` is an open event device, and `ff` a `struct ff_effect` of the size the
    // request names (48 bytes on 64-bit Linux), which the kernel reads and whose id it writes.
    let done = unsafe { libc::ioctl(file.as_raw_fd(), request as _, &mut ff as *mut FfEffect) };
    (done >= 0).then_some(ff.id)
}

/// Plays the effect `id` once: an `EV_FF` event written to the device.
fn play(mut file: &std::fs::File, id: i16) {
    use std::io::Write;
    let mut event = [0u8; 24];
    event[16..18].copy_from_slice(&EV_FF.to_ne_bytes());
    event[18..20].copy_from_slice(&(id as u16).to_ne_bytes());
    event[20..24].copy_from_slice(&1i32.to_ne_bytes());
    if let Err(error) = file.write_all(&event) {
        tracing::debug!(%error, "no vibration");
    }
}

/// What every controller plugged in, now or later, does.
pub fn events() -> impl Stream<Item = Event> + use<> {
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
                    let controller = describe(&sys, &name);
                    tracing::info!(device = %name, ?controller.kind, "controller found");
                    let kind = controller.kind;
                    if sender.unbounded_send(Event::Connected(controller)).is_err() {
                        return;
                    }
                    reading.insert(name.clone());
                    if let Ok(mut live) = live.lock() {
                        live.insert(name.clone());
                    }
                    let sender = sender.clone();
                    let live = live.clone();
                    let _ = std::thread::Builder::new()
                        .name(format!("controller-{name}"))
                        .spawn(move || {
                            read(&Path::new("/dev/input").join(&name), kind, &sender);
                            if let Ok(mut live) = live.lock() {
                                live.remove(&name);
                            }
                            if let Ok(mut devices) = rumblers().lock() {
                                devices.remove(&name);
                            }
                            let _ = sender.unbounded_send(Event::Gone(name));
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
        assert_eq!(key(0x13b), Some(Press::Menu));
        assert_eq!(key(0x134), Some(Press::Options));
        // The top button is Sherlock, whatever the driver calls it.
        assert_eq!(key_of(0x134, Kind::Xbox), Some(Press::Sherlock));
        assert_eq!(key_of(0x133, Kind::Xbox), Some(Press::Options));
        assert_eq!(key_of(0x133, Kind::PlayStation), Some(Press::Sherlock));
        assert_eq!(key_of(0x134, Kind::Nintendo), Some(Press::Options));
        assert_eq!(key_of(0x130, Kind::Nintendo), Some(Press::Select));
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
    fn tells_the_controllers_by_their_maker() {
        assert_eq!(Kind::of(0x045e, "Xbox Wireless Controller"), Kind::Xbox);
        assert_eq!(
            Kind::of(0x054c, "Sony Interactive Entertainment DualSense"),
            Kind::PlayStation
        );
        assert_eq!(
            Kind::of(0x057e, "Nintendo Switch Pro Controller"),
            Kind::Nintendo
        );
        assert_eq!(Kind::of(0x2dc8, "8BitDo Pro 2"), Kind::Nintendo);
        assert_eq!(Kind::of(0x1234, "Wireless DualShock 4"), Kind::PlayStation);
        assert_eq!(Kind::of(0x1234, "Generic USB Gamepad"), Kind::Xbox);
        assert_eq!(
            std::mem::size_of::<FfEffect>(),
            48,
            "struct ff_effect on 64-bit Linux"
        );
    }

    #[test]
    fn describes_a_controller_from_sys() {
        let root = std::env::temp_dir().join(format!("games-pad-sys-{}", std::process::id()));
        let device = root.join("event7/device");
        std::fs::create_dir_all(device.join("id")).unwrap();
        std::fs::create_dir_all(device.join("capabilities")).unwrap();
        std::fs::create_dir_all(device.join("device/power_supply/ps-controller-battery")).unwrap();
        std::fs::write(device.join("name"), "DualSense Wireless Controller\n").unwrap();
        std::fs::write(device.join("id/vendor"), "054c\n").unwrap();
        std::fs::write(device.join("capabilities/ev"), "20001b\n").unwrap();
        std::fs::write(
            device.join("device/power_supply/ps-controller-battery/capacity"),
            "75\n",
        )
        .unwrap();
        let pad = describe(&root, "event7");
        assert_eq!(pad.kind, Kind::PlayStation);
        assert_eq!(pad.battery, Some(75));
        assert!(pad.rumble, "EV_FF is bit 21");
        assert_eq!(describe(&root, "event9").name, "event9");
        std::fs::remove_dir_all(&root).unwrap();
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
