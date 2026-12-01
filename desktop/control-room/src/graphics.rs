//! The « Jeu et carte graphique » page's view of the graphics cards (lot D-26s): each card of
//! `/sys/class/drm`, named by hwdata's `pci.ids` as « À propos » names it, its kernel driver
//! (`amdgpu`, `i915`, `xe`, `nvidia`, `nouveau`…), the screens plugged into it, and whether a
//! dedicated card sleeps (runtime power management); nothing read there wakes a card. NVIDIA's
//! modules as `sherlockos-hardware-packages` names them for the machine (S-23, `docs/hardware.md`),
//! their version from pacman, and their installation through `sherlockos-hardware-install`, the
//! helper the session's offer and the « Mises à jour » page run (`updates::install_drivers`).
//! Every read runs in a task, off the interface thread.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use iced::Task;

use crate::updates::{self, Install};

/// PCI vendor of NVIDIA.
pub const NVIDIA: u16 = 0x10de;
/// The packages of NVIDIA's cards `sherlockos-hardware-packages` may name: its open modules
/// for both kernels (Turing and later), nouveau's firmware for an older card.
const NVIDIA_MODULES: [&str; 2] = ["nvidia-open", "nvidia-open-lts"];
const NOUVEAU_FIRMWARE: &str = "linux-firmware-nvidia";
/// The kernel's free driver of NVIDIA's cards: its name.
pub const NOUVEAU: &str = "nouveau";
/// NVIDIA's libraries, which come with its modules: their version is the driver's.
const NVIDIA_UTILS: &str = "nvidia-utils";
/// Most cards and screens read: a machine has a few.
const MAX_CARDS: usize = 8;
const MAX_SCREENS: usize = 8;

/// Where the cards and the packages are read, and what installs them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roots {
    pub drm: PathBuf,
    pub pci_ids: PathBuf,
    pub pacman: OsString,
    /// `sherlockos-hardware-packages`, `pkexec` and `sherlockos-hardware-install`.
    pub updates: updates::Paths,
}

impl Default for Roots {
    fn default() -> Self {
        Self {
            drm: PathBuf::from("/sys/class/drm"),
            pci_ids: PathBuf::from("/usr/share/hwdata/pci.ids"),
            pacman: OsString::from("pacman"),
            updates: updates::Paths::default(),
        }
    }
}

/// A graphics card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gpu {
    /// `card0`.
    pub card: String,
    pub vendor: u16,
    /// Its name in `pci.ids`, else its ids.
    pub name: String,
    /// The kernel driver bound to it; none when no driver took it.
    pub driver: Option<String>,
    /// The firmware showed its boot screen on it: the integrated chip of a laptop.
    pub boot_vga: bool,
    /// The connectors with a screen plugged in: `eDP-1`, `HDMI-A-1`.
    pub screens: Vec<String>,
    /// Runtime power management: asleep (`suspended`) or awake; `None` without it.
    pub asleep: Option<bool>,
}

impl Gpu {
    /// A connector of a laptop's own screen.
    pub fn builtin(connector: &str) -> bool {
        ["eDP", "LVDS", "DSI"]
            .iter()
            .any(|kind| connector.starts_with(kind))
    }
}

/// NVIDIA's driver on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nvidia {
    /// No NVIDIA card.
    NoCard,
    /// Its modules are installed: the version of NVIDIA's libraries.
    Installed(String),
    /// A card from Turing on, without its modules: these packages would bring them.
    Offered(Vec<String>),
    /// An older card, on nouveau: whether its firmware is installed.
    Nouveau { firmware: bool },
    /// `sherlockos-hardware-packages` did not answer.
    Unknown,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// The page opens: the cards and the packages read.
    Open,
    /// Read the cards again (whether one sleeps): `READ_EVERY` passed.
    Tick,
    Cards(Vec<Gpu>),
    Driver(Nvidia),
    /// « Installer »: the helper ran, and how it ended.
    Install,
    Installed(Install),
}

/// The page's state.
#[derive(Debug, Default)]
pub struct Graphics {
    pub roots: Roots,
    /// Nothing read yet.
    pub cards: Option<Vec<Gpu>>,
    pub nvidia: Option<Nvidia>,
    /// An installation under way, or how the last one ended.
    pub install: Install,
}

impl Graphics {
    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Open => {
                if self.install != Install::Running {
                    self.install = Install::Idle;
                }
                return Task::batch([self.read_cards(), self.read_driver()]);
            }
            Msg::Tick => return self.read_cards(),
            Msg::Cards(cards) => self.cards = Some(cards),
            Msg::Driver(nvidia) => self.nvidia = Some(nvidia),
            Msg::Install => {
                if self.install == Install::Running {
                    return Task::none();
                }
                self.install = Install::Running;
                let paths = self.roots.updates.clone();
                return Task::perform(
                    async move { updates::install_drivers(&paths) },
                    Msg::Installed,
                );
            }
            Msg::Installed(how) => {
                self.install = how;
                return self.read_driver();
            }
        }
        Task::none()
    }

    fn read_cards(&self) -> Task<Msg> {
        let roots = self.roots.clone();
        Task::perform(async move { cards(&roots.drm, &roots.pci_ids) }, Msg::Cards)
    }

    fn read_driver(&self) -> Task<Msg> {
        let roots = self.roots.clone();
        Task::perform(
            async move {
                let any = cards(&roots.drm, Path::new(""))
                    .iter()
                    .any(|g| g.vendor == NVIDIA);
                driver(&roots, any)
            },
            Msg::Driver,
        )
    }
}

/// The text of a small file of sysfs, trimmed.
fn line(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(text.trim().to_owned())
}

/// The graphics cards under `drm` (`card0`, not its connectors `card0-eDP-1`), the integrated
/// one first, each named by `pci_ids` (its ids when the file or the line is missing).
pub fn cards(drm: &Path, pci_ids: &Path) -> Vec<Gpu> {
    let Ok(entries) = std::fs::read_dir(drm) else {
        return Vec::new();
    };
    let names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let ids = std::fs::read_to_string(pci_ids).unwrap_or_default();
    let mut gpus: Vec<Gpu> = names
        .iter()
        .filter(|name| {
            name.strip_prefix("card")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .filter_map(|card| {
            let device = drm.join(card).join("device");
            let id = |file: &str| {
                let text = line(&device.join(file))?;
                u16::from_str_radix(text.trim_start_matches("0x"), 16).ok()
            };
            let (vendor, model) = (id("vendor")?, id("device")?);
            let driver = std::fs::read_link(device.join("driver"))
                .ok()
                .and_then(|l| l.file_name().map(|n| n.to_string_lossy().into_owned()));
            let prefix = format!("{card}-");
            let mut screens: Vec<String> = names
                .iter()
                .filter_map(|n| n.strip_prefix(&prefix))
                .filter(|connector| {
                    line(&drm.join(format!("{prefix}{connector}")).join("status")).as_deref()
                        == Some("connected")
                })
                .map(str::to_owned)
                .take(MAX_SCREENS)
                .collect();
            screens.sort();
            let asleep = match line(&device.join("power/runtime_status")).as_deref() {
                Some("suspended") => Some(true),
                Some("active") => Some(false),
                _ => None,
            };
            Some(Gpu {
                card: card.clone(),
                vendor,
                name: crate::about::pci_name(&ids, vendor, model)
                    .unwrap_or_else(|| format!("{vendor:04x}:{model:04x}")),
                driver,
                boot_vga: line(&device.join("boot_vga")).as_deref() == Some("1"),
                screens,
                asleep,
            })
        })
        .collect();
    gpus.sort_by(|a, b| (!a.boot_vga, &a.card).cmp(&(!b.boot_vga, &b.card)));
    gpus.truncate(MAX_CARDS);
    gpus
}

/// The output of `program args`, `None` when it does not run or fails.
fn output(program: &OsString, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The version pacman has installed of `package`: « 620.12-1 ».
fn installed(pacman: &OsString, package: &str) -> Option<String> {
    let text = output(pacman, &["-Q", package])?;
    let mut words = text.split_whitespace();
    (words.next()? == package).then(|| words.next().map(str::to_owned))?
}

/// NVIDIA's driver on a machine with an NVIDIA card (`any`): what the hardware's list names
/// for it, installed or not.
pub fn driver(roots: &Roots, any: bool) -> Nvidia {
    if !any {
        return Nvidia::NoCard;
    }
    if let Some(version) = installed(&roots.pacman, NVIDIA_UTILS) {
        return Nvidia::Installed(version);
    }
    let Some(needed) = output(&roots.updates.hardware_packages, &[]) else {
        return Nvidia::Unknown;
    };
    let needed: Vec<&str> = needed.lines().map(str::trim).collect();
    let modules: Vec<String> = NVIDIA_MODULES
        .iter()
        .filter(|m| needed.contains(m))
        .map(|m| (*m).to_owned())
        .collect();
    if !modules.is_empty() {
        return Nvidia::Offered(modules);
    }
    if needed.contains(&NOUVEAU_FIRMWARE) {
        let firmware = installed(&roots.pacman, NOUVEAU_FIRMWARE).is_some();
        return Nvidia::Nouveau { firmware };
    }
    Nvidia::Unknown
}
