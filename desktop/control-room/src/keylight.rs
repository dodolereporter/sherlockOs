//! The « Éclairage du clavier » page's view of the lit keyboards (lot H-10, ADR 0063). The page
//! is shown only when one is found, and found through the tool that drives it: `asusctl` on an
//! ASUS laptop (its daemon `asusd` answers on D-Bus; the keyboard of the machine itself), and
//! `openrgb` where it is installed and lists a keyboard, a mouse or another peripheral it
//! drives. Nothing is installed here: the packages are proposed by `sherlockos-hardware-offer`.
//! Every read and every change runs in a task, off the interface thread.

use std::ffi::OsString;
use std::io::Read as _;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use iced::Task;
use sherlock_ui::control_room::{self as cr, KEYLIGHT_SWATCHES, hex_colour, hue_colour};

/// The programs that drive the lights; the tests give stand-ins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Programs {
    pub asusctl: OsString,
    pub openrgb: OsString,
}

impl Default for Programs {
    fn default() -> Self {
        Self {
            asusctl: OsString::from("asusctl"),
            openrgb: OsString::from("openrgb"),
        }
    }
}

/// How long a program may take to answer: `openrgb --list-devices` scans the USB and the I2C
/// buses, a few seconds.
const WAIT: Duration = Duration::from_secs(20);
/// Most devices read: a machine has a few.
const MOST_DEVICES: usize = 8;
/// The speed the effects of `asusctl` that have one are played at.
const ASUS_SPEED: &str = "med";

/// What drives a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// The laptop's own keyboard, through `asusctl`.
    Asus,
    /// The device `N` of `openrgb --list-devices`.
    OpenRgb(u32),
}

/// An effect: the word the program takes, and the name shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effect {
    pub word: String,
    pub label: String,
}

/// How a device's strength is set: four steps (the keyboards of `asusctl`: off, low, medium,
/// high) or a percentage (OpenRGB).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    Steps(u8),
    Percent(u8),
}

/// A lit device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub backend: Backend,
    pub name: String,
    pub effects: Vec<Effect>,
    /// The index in `effects` of the one playing, when known.
    pub effect: Option<usize>,
    pub strength: Strength,
}

/// The effects `asusctl` plays whatever the model; asusd refuses one the keyboard lacks.
fn asus_effects() -> Vec<Effect> {
    use cr::texts as t;
    [
        ("static", t::KEYLIGHT_STATIC),
        ("breathe", t::KEYLIGHT_BREATHE),
        ("rainbow-cycle", t::KEYLIGHT_RAINBOW_CYCLE),
        ("rainbow-wave", t::KEYLIGHT_RAINBOW_WAVE),
        ("pulse", t::KEYLIGHT_PULSE),
    ]
    .map(|(word, label)| Effect {
        word: word.to_owned(),
        label: label.get().to_owned(),
    })
    .to_vec()
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// Look for the devices: at the start of the program.
    Detect,
    Detected(Vec<Device>),
    /// A colour chosen among the dots, or by the hue slider.
    Colour([u8; 3]),
    Hue(u8),
    /// The effect `.1` of the device `.0`.
    Effect(usize, usize),
    /// The strength of the device `.0`: a step (0 to 3) or a percentage, as it takes.
    Strength(usize, u8),
    /// A change was taken by the program, or refused.
    Applied(bool),
}

/// The page's state.
#[derive(Debug)]
pub struct KeyLight {
    pub programs: Programs,
    /// Not looked for yet: the page is hidden until a device is found.
    pub devices: Vec<Device>,
    pub colour: [u8; 3],
    /// The hue slider's position, 0 to 100.
    pub hue: u8,
    /// The last change was refused: the page says so until the next one.
    pub refused: bool,
}

impl Default for KeyLight {
    fn default() -> Self {
        Self {
            programs: Programs::default(),
            devices: Vec::new(),
            colour: KEYLIGHT_SWATCHES[0],
            hue: 0,
            refused: false,
        }
    }
}

impl KeyLight {
    /// A device was found: the page is shown in the sidebar.
    pub fn found(&self) -> bool {
        !self.devices.is_empty()
    }

    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Detect => {
                let programs = self.programs.clone();
                return Task::perform(async move { detect(&programs) }, Msg::Detected);
            }
            Msg::Detected(devices) => self.devices = devices,
            Msg::Colour(colour) => {
                self.refused = false;
                self.colour = colour;
                return self.apply_all();
            }
            Msg::Hue(hue) => {
                self.refused = false;
                self.hue = hue;
                self.colour = hue_colour(hue);
                return self.apply_all();
            }
            Msg::Effect(device, effect) => {
                let Some(shown) = self.devices.get_mut(device) else {
                    return Task::none();
                };
                if effect >= shown.effects.len() {
                    return Task::none();
                }
                shown.effect = Some(effect);
                self.refused = false;
                return self.apply(device);
            }
            Msg::Strength(device, value) => {
                let Some(shown) = self.devices.get_mut(device) else {
                    return Task::none();
                };
                self.refused = false;
                shown.strength = match shown.strength {
                    Strength::Steps(_) => Strength::Steps(value.min(3)),
                    Strength::Percent(_) => Strength::Percent(value.min(100)),
                };
                let programs = self.programs.clone();
                let (backend, strength) = (shown.backend, shown.strength);
                return Task::perform(
                    async move { set_strength(&programs, backend, strength) },
                    Msg::Applied,
                );
            }
            // One refusal among the devices asked is said, whatever the others answered.
            Msg::Applied(done) => self.refused |= !done,
        }
        Task::none()
    }

    /// The colour and the effect of every device, played again.
    fn apply_all(&self) -> Task<Msg> {
        Task::batch((0..self.devices.len()).map(|device| self.apply(device)))
    }

    fn apply(&self, device: usize) -> Task<Msg> {
        let Some(shown) = self.devices.get(device) else {
            return Task::none();
        };
        let programs = self.programs.clone();
        let (backend, colour) = (shown.backend, self.colour);
        let effect = shown
            .effect
            .or(Some(0))
            .and_then(|at| shown.effects.get(at))
            .map(|effect| effect.word.clone());
        let Some(effect) = effect else {
            return Task::none();
        };
        Task::perform(
            async move { play(&programs, backend, &effect, colour) },
            Msg::Applied,
        )
    }
}

/// Looks for the lit devices, off the interface thread: the laptop's keyboard when `asusd`
/// answers, then those `openrgb` lists.
pub fn detect(programs: &Programs) -> Vec<Device> {
    let mut found = Vec::new();
    let asus = output(&programs.asusctl, &["leds", "get"]).and_then(|said| asus_strength(&said));
    if let Some(steps) = asus {
        found.push(Device {
            backend: Backend::Asus,
            name: cr::texts::KEYLIGHT_LAPTOP.get().to_owned(),
            effects: asus_effects(),
            effect: None,
            strength: Strength::Steps(steps),
        });
    }
    if let Some(said) = output(&programs.openrgb, &["--list-devices"]) {
        for device in parse_openrgb(&said) {
            // The keyboard of an ASUS laptop is asusd's: OpenRGB lists it too (its « Aura »),
            // and two cards for one keyboard would fight over it.
            let aura = device.device.name.to_lowercase().contains("asus") && device.keyboard;
            if asus.is_some() && aura {
                continue;
            }
            found.push(device.device);
        }
    }
    found.truncate(MOST_DEVICES);
    found
}

/// What `asusctl leds get` says (« Current keyboard led brightness: Med »): the step, 0 to 3.
/// None when it said nothing of the kind, which is how a missing `asusd` answers.
pub fn asus_strength(said: &str) -> Option<u8> {
    let level = said.lines().find_map(|line| {
        let after = line.rsplit(':').next()?.trim().to_lowercase();
        ["off", "low", "med", "high"]
            .iter()
            .position(|word| after.starts_with(word))
    })?;
    u8::try_from(level).ok()
}

/// A device read from `openrgb --list-devices`, and whether it is a keyboard.
#[derive(Debug, PartialEq, Eq)]
pub struct Listed {
    pub device: Device,
    pub keyboard: bool,
}

/// The kinds of device the page shows: what a hand rests on or wears. Motherboards, memory, cards
/// and strips have no place under « Éclairage du clavier ».
const KINDS: [&str; 7] = [
    "keyboard",
    "keypad",
    "mouse",
    "mousemat",
    "headset",
    "headset stand",
    "gamepad",
];

/// A device as listed: its number, name, kind, and modes with whether each plays.
type Raw = (u32, String, String, Vec<(String, bool)>);

/// The devices of `openrgb --list-devices`: a line `N: Name`, then `Type:` and `Modes:` under it
/// (the mode playing between brackets, a name with spaces between quotes).
pub fn parse_openrgb(said: &str) -> Vec<Listed> {
    let mut listed: Vec<Raw> = Vec::new();
    for line in said.lines() {
        let trimmed = line.trim();
        if !line.starts_with(char::is_whitespace)
            && let Some((index, name)) = trimmed.split_once(": ")
            && let Ok(index) = index.parse::<u32>()
        {
            listed.push((index, name.trim().to_owned(), String::new(), Vec::new()));
        } else if let Some(last) = listed.last_mut() {
            if let Some(kind) = trimmed.strip_prefix("Type:") {
                last.2 = kind.trim().to_lowercase();
            } else if let Some(modes) = trimmed.strip_prefix("Modes:") {
                last.3 = words(modes);
            }
        }
    }
    listed
        .into_iter()
        .filter(|(_, _, kind, modes)| KINDS.contains(&kind.as_str()) && !modes.is_empty())
        .map(|(index, name, kind, modes)| Listed {
            keyboard: kind == "keyboard",
            device: Device {
                backend: Backend::OpenRgb(index),
                name,
                effect: modes.iter().position(|(_, active)| *active),
                effects: modes
                    .iter()
                    .map(|(mode, _)| Effect {
                        word: mode.clone(),
                        label: openrgb_label(mode),
                    })
                    .collect(),
                strength: Strength::Percent(100),
            },
        })
        .collect()
}

/// The name shown for an OpenRGB mode: the translated label of the effects the keyboard of the
/// laptop has under the same name, else the mode's own name with a capital on each word.
fn openrgb_label(mode: &str) -> String {
    use cr::texts as t;
    let key: String = mode
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    let known = match key.as_str() {
        "static" => t::KEYLIGHT_STATIC,
        "direct" => t::KEYLIGHT_DIRECT,
        "breathing" | "breathe" => t::KEYLIGHT_BREATHE,
        "rainbow" | "spectrumcycle" | "colorcycle" | "rainbowcycle" => t::KEYLIGHT_RAINBOW_CYCLE,
        "rainbowwave" => t::KEYLIGHT_RAINBOW_WAVE,
        "wave" | "colorwave" => t::KEYLIGHT_WAVE,
        "pulse" => t::KEYLIGHT_PULSE,
        "flashing" | "flash" => t::KEYLIGHT_FLASHING,
        "reactive" => t::KEYLIGHT_REACTIVE,
        "random" => t::KEYLIGHT_RANDOM,
        "custom" => t::KEYLIGHT_CUSTOM,
        "off" => t::KEYLIGHT_OFF,
        _ => return title_case(mode),
    };
    known.get().to_owned()
}

/// `mode` with a capital letter on each word and the rest in lower case.
fn title_case(mode: &str) -> String {
    mode.split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first
                    .to_uppercase()
                    .chain(chars.flat_map(char::to_lowercase))
                    .collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The modes of a `Modes:` line, each with whether it plays (it is between brackets).
fn words(line: &str) -> Vec<(String, bool)> {
    let mut modes = Vec::new();
    let (mut current, mut quoted, mut active) = (String::new(), false, false);
    for c in line.chars().chain(std::iter::once(' ')) {
        match c {
            '\'' => quoted = !quoted,
            '[' if !quoted => active = true,
            ']' if !quoted => {}
            c if c.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    modes.push((std::mem::take(&mut current), active));
                    active = false;
                }
            }
            c => current.push(c),
        }
    }
    modes
}

/// Plays `effect` in `colour`: through `asusctl aura effect`, or `openrgb --mode`.
fn play(programs: &Programs, backend: Backend, effect: &str, colour: [u8; 3]) -> bool {
    let hex = hex_colour(colour);
    match backend {
        Backend::Asus => {
            let mut args = vec!["aura", "effect", effect];
            match effect {
                "static" | "pulse" => args.extend(["-c", &hex]),
                "breathe" => args.extend(["--colour", &hex, "--colour2", "000000", "--speed"]),
                "rainbow-wave" => args.extend(["--direction", "right", "--speed"]),
                _ => args.push("--speed"),
            }
            if matches!(effect, "breathe" | "rainbow-wave" | "rainbow-cycle") {
                args.push(ASUS_SPEED);
            }
            succeeds(&programs.asusctl, &args)
        }
        Backend::OpenRgb(index) => {
            let index = index.to_string();
            succeeds(
                &programs.openrgb,
                &["--device", &index, "--mode", effect, "--color", &hex],
            )
        }
    }
}

/// Sets the strength: `asusctl leds set`, `openrgb --brightness`.
fn set_strength(programs: &Programs, backend: Backend, strength: Strength) -> bool {
    match (backend, strength) {
        (Backend::Asus, Strength::Steps(step)) => {
            let word = ["off", "low", "med", "high"][usize::from(step.min(3))];
            succeeds(&programs.asusctl, &["leds", "set", word])
        }
        (Backend::OpenRgb(index), Strength::Percent(percent)) => {
            let (index, percent) = (index.to_string(), percent.to_string());
            succeeds(
                &programs.openrgb,
                &["--device", &index, "--brightness", &percent],
            )
        }
        _ => false,
    }
}

fn succeeds(program: &OsString, args: &[&str]) -> bool {
    output(program, args).is_some()
}

/// What `program` prints when it ends well within `WAIT`; none when it is not there, fails or
/// takes too long (it is then killed).
fn output(program: &OsString, args: &[&str]) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < WAIT => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let text = reader.join().ok()?;
    status.success().then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "\
0: ASUS ROG Strix X570-E
  Type:           Motherboard
  Modes:          [Direct] Static
1: Wooting One
  Type:           Keyboard
  Description:    Wooting One Device
  Modes:          Direct [Static] Breathing 'Rainbow Wave'
  Zones:          Keyboard
2: Razer Basilisk
  Type:           Mouse
  Modes:          [Static] Spectrum
3: ASUS Aura Core
  Type:           Keyboard
  Modes:          [Static]
4: Corsair DRAM
  Type:           DRAM
  Modes:          [Static]
";

    #[test]
    fn asusctl_says_the_step_of_the_keyboard_light() {
        assert_eq!(
            asus_strength("Current keyboard led brightness: Med\n"),
            Some(2)
        );
        assert_eq!(
            asus_strength("Current keyboard led brightness: Off"),
            Some(0)
        );
        assert_eq!(asus_strength("current: HIGH"), Some(3));
        assert_eq!(asus_strength("Error: no daemon on D-Bus"), None);
        assert_eq!(asus_strength(""), None);
    }

    #[test]
    fn openrgb_lists_what_a_hand_rests_on() {
        let listed = parse_openrgb(LISTING);
        let names: Vec<_> = listed.iter().map(|l| l.device.name.as_str()).collect();
        assert_eq!(names, ["Wooting One", "Razer Basilisk", "ASUS Aura Core"]);
        let wooting = &listed[0];
        assert!(wooting.keyboard);
        assert_eq!(wooting.device.backend, Backend::OpenRgb(1));
        let modes: Vec<_> = wooting
            .device
            .effects
            .iter()
            .map(|e| e.word.as_str())
            .collect();
        assert_eq!(modes, ["Direct", "Static", "Breathing", "Rainbow Wave"]);
        assert_eq!(wooting.device.effect, Some(1), "the mode playing");
        sherlock_ui::i18n::set_thread_language(Some(sherlock_ui::i18n::Language::French));
        let labels: Vec<_> = wooting
            .device
            .effects
            .iter()
            .map(|e| e.label.as_str())
            .collect();
        assert_eq!(
            labels,
            ["Direct", "Fixe", "Respiration", "Vague arc-en-ciel"]
        );
        assert_eq!(openrgb_label("neon GLOW"), "Neon Glow");
        assert!(!listed[1].keyboard);
        assert_eq!(parse_openrgb(""), vec![]);
        assert_eq!(parse_openrgb("no devices"), vec![]);
    }

    #[test]
    fn a_colour_and_an_effect_are_given_to_asusctl_as_it_takes_them() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = std::env::temp_dir().join(format!("keylight-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let log = folder.join("log");
        let tool = folder.join("asusctl");
        let script = format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >>{}\n", log.display());
        std::fs::write(&tool, script).unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        let programs = Programs {
            asusctl: tool.into_os_string(),
            openrgb: OsString::from("/nonexistent/openrgb"),
        };
        let red = [255, 0, 0];
        assert!(play(&programs, Backend::Asus, "static", red));
        assert!(play(&programs, Backend::Asus, "breathe", red));
        assert!(play(&programs, Backend::Asus, "rainbow-wave", red));
        assert!(play(&programs, Backend::Asus, "rainbow-cycle", red));
        assert!(set_strength(&programs, Backend::Asus, Strength::Steps(3)));
        assert!(!set_strength(
            &programs,
            Backend::OpenRgb(0),
            Strength::Steps(1)
        ));
        assert!(
            !play(&programs, Backend::OpenRgb(0), "Static", red),
            "not installed"
        );
        let said = std::fs::read_to_string(&log).unwrap();
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(
            said,
            "aura effect static -c FF0000\n\
             aura effect breathe --colour FF0000 --colour2 000000 --speed med\n\
             aura effect rainbow-wave --direction right --speed med\n\
             aura effect rainbow-cycle --speed med\n\
             leds set high\n"
        );
    }
}
