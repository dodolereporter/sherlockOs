//! Choice of the graphics card the real session drives, read from `/sys` only.
//!
//! Like the shell's choice of renderer (`sherlock_ui::gpu`, ADR 0018), it reads attributes the
//! kernel keeps (vendor, driver, `boot_vga`, connector status, runtime power state), which never
//! wakes a card. The chosen card renders and drives its screens; another card (the NVIDIA card
//! whose HDMI port a hybrid laptop wires to it) is opened only while a screen is plugged into
//! it, and closed as soon as there is none, so that it sleeps again (lot D-16, ADR 0037).
//!
//! The NVIDIA card renders instead when the setting asks for it, or by itself when the session
//! opens with the laptop's screen out of use and a screen plugged into the NVIDIA card; only
//! with NVIDIA's own driver, and the integrated chip renders if it fails (`plan`, lot D-40,
//! ADR 0038).

use std::path::{Path, PathBuf};

use desktop_config::{
    displays,
    graphics::{self, MainCard},
};
use sherlock_ui::gpu::{self, Chip};

use crate::edid;

/// PCI vendor of NVIDIA.
const NVIDIA: u16 = 0x10de;

/// A card of `/sys/class/drm`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// Name in `/sys/class/drm` and in `/dev/dri`: `card0`, `card1`…
    pub name: String,
    pub chip: Chip,
    /// At least one of its connectors has a screen plugged in.
    pub screen: bool,
}

/// The cards under `drm` (`/sys/class/drm`), by name.
pub fn cards(drm: &Path) -> Vec<Card> {
    let Ok(entries) = std::fs::read_dir(drm) else {
        return Vec::new();
    };
    let names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let mut cards: Vec<Card> = names
        .iter()
        .filter(|name| {
            name.strip_prefix("card")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .filter_map(|name| {
            let chip = gpu::chip(&drm.join(name).join("device"))?;
            let screen = has_screen(drm, name);
            Some(Card {
                name: name.clone(),
                chip,
                screen,
            })
        })
        .collect();
    cards.sort_by(|a, b| a.name.cmp(&b.name));
    cards
}

/// The card to drive: the one the firmware showed its boot screen on (`boot_vga`) with a
/// screen plugged in, or else the `boot_vga` one, or else any card with a screen. Never an
/// NVIDIA card: this is the integrated chip, which renders unless `plan` says otherwise.
pub fn choose(cards: &[Card]) -> Option<&Card> {
    let allowed = || cards.iter().filter(|c| c.chip.vendor != NVIDIA);
    allowed()
        .find(|c| c.chip.boot_vga && c.screen)
        .or_else(|| allowed().find(|c| c.chip.boot_vga))
        .or_else(|| allowed().find(|c| c.screen))
}

/// Whether a screen is plugged into the card `name` (`card1`) under `drm`: the status of its
/// connectors (`card1-HDMI-A-1/status`). The kernel gives the status it keeps, updated by the
/// card's hotplug interrupt: reading it never probes the connector, nor wakes the card.
pub fn has_screen(drm: &Path, name: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(drm) else {
        return false;
    };
    // Connectors are named `card0-eDP-1`, `card0-HDMI-A-1`…
    let prefix = format!("{name}-");
    entries.flatten().any(|entry| {
        entry.file_name().to_string_lossy().starts_with(&prefix)
            && std::fs::read_to_string(entry.path().join("status"))
                .is_ok_and(|s| s.trim() == "connected")
    })
}

/// The runtime power state of the card `name` under `drm` (`active`, `suspended`…), as the
/// kernel keeps it: for the log, to see the NVIDIA card sleep again (lot D-16).
pub fn runtime_status(drm: &Path, name: &str) -> Option<String> {
    let path = drm.join(name).join("device/power/runtime_status");
    Some(std::fs::read_to_string(path).ok()?.trim().to_owned())
}

/// The name of the card at `node` (`/dev/dri/card1`): `card1`.
pub fn name_of(node: &Path) -> Option<String> {
    let name = node.file_name()?.to_str()?;
    name.starts_with("card").then(|| name.to_owned())
}

/// Whether the cards besides the one driven may be opened when a screen is plugged into them:
/// not with `SHERLOCKOS_SECONDARY_CARDS=0`, nor when the file `no-secondary-cards` is in the
/// settings folder (`~/.config/sherlockos`), the way back if one misbehaves (lot D-16).
pub fn secondary_allowed(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> bool {
    let off = var("SHERLOCKOS_SECONDARY_CARDS").is_some_and(|v| v == "0");
    let file = desktop_config::config_dir(&var).map(|dir| dir.join("no-secondary-cards"));
    !off && !file.is_some_and(|f| f.exists())
}

/// Whether `nvidia-drm` drives its card's screens (`modeset=Y`): without it, NVIDIA's driver
/// has no display, and its card cannot render the session (lot D-40).
pub const NVIDIA_MODESET: &str = "/sys/module/nvidia_drm/parameters/modeset";
/// The lids of the machine, as ACPI tells them (`state:      closed`).
pub const LIDS: &str = "/proc/acpi/button/lid";
/// The variable that overrides `graphics.conf` for one session: `auto`, `integrated` or
/// `nvidia` (lot D-40).
pub const MAIN_CARD_VAR: &str = "SHERLOCKOS_MAIN_CARD";

/// What the machine tells when the session opens, to choose the card that renders (lot D-40).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Machine {
    pub cards: Vec<Card>,
    /// `nvidia-drm` drives the screens (`modeset=Y`).
    pub nvidia_modeset: bool,
    /// The laptop's lid is closed.
    pub lid_closed: bool,
    /// The saved screens' setting leaves the laptop's screen out of use: switched off, or a
    /// screen of the NVIDIA card projected on alone (Super + P, « Écran secondaire seul »).
    pub internal_off: bool,
}

/// The card that renders the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub main: Card,
    /// The NVIDIA card renders, through its own EGL: Mesa's alone would not do.
    pub nvidia: bool,
    /// The card to render on if the NVIDIA card cannot: the integrated chip.
    pub fallback: Option<Card>,
    /// Why, for the log.
    pub why: &'static str,
}

impl Plan {
    /// The device node of the card that renders (`/dev/dri/card1`).
    pub fn node(card: &Card) -> PathBuf {
        Path::new("/dev/dri").join(&card.name)
    }
}

/// The card that renders, with the setting `setting` (lot D-40, ADR 0038):
///
/// - the NVIDIA card when asked (`nvidia`), or by itself (`auto`) when the laptop's screen is
///   out of use (lid closed, or switched off) and a screen is plugged into the NVIDIA card, or
///   when there is no other card;
/// - only with NVIDIA's own driver, `nvidia-drm.modeset=1`: never with nouveau, nor without a
///   driver;
/// - the integrated chip otherwise (`choose`), as before.
pub fn plan_for(machine: &Machine, setting: MainCard) -> Option<Plan> {
    let integrated = choose(&machine.cards).cloned();
    let nvidia = machine.cards.iter().find(|c| c.chip.vendor == NVIDIA);
    let wanted = match setting {
        _ if integrated.is_none() => Some("no other card renders"),
        MainCard::Integrated => None,
        MainCard::Nvidia => Some("the setting asks for it"),
        MainCard::Auto if !nvidia.is_some_and(|c| c.screen) => None,
        MainCard::Auto if machine.lid_closed => {
            Some("the lid is closed, a screen is plugged into the NVIDIA card")
        }
        MainCard::Auto if machine.internal_off => {
            Some("the laptop's screen is off, a screen is plugged into the NVIDIA card")
        }
        MainCard::Auto => None,
    };
    let refused = match nvidia {
        None => Some("no NVIDIA card"),
        Some(card) if card.chip.driver != "nvidia" => {
            Some("not NVIDIA's own driver (nouveau, or none)")
        }
        Some(_) if !machine.nvidia_modeset => Some("nvidia-drm.modeset=1 is not set"),
        Some(_) => None,
    };
    match (wanted, refused, nvidia) {
        (Some(why), None, Some(card)) => Some(Plan {
            main: card.clone(),
            nvidia: true,
            fallback: integrated,
            why,
        }),
        (Some(_), Some(refused), _) => integrated.map(|main| Plan {
            main,
            nvidia: false,
            fallback: None,
            why: refused,
        }),
        _ => integrated.map(|main| Plan {
            main,
            nvidia: false,
            fallback: None,
            why: "the integrated chip renders, the NVIDIA card only shows its screens",
        }),
    }
}

/// Whether one of `lids` (`/proc/acpi/button/lid`) is closed.
pub fn lid_closed(lids: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(lids) else {
        return false;
    };
    entries.flatten().any(|entry| {
        std::fs::read_to_string(entry.path().join("state"))
            .is_ok_and(|s| s.split_whitespace().last() == Some("closed"))
    })
}

/// Whether the saved screens' setting `saved` leaves the laptop's screen out of use: a
/// screen of the integrated card's own connector (`eDP`, `LVDS`, `DSI`) saved switched off, or
/// a screen plugged into the NVIDIA card last projected on alone. The screens are named by
/// their EDID, which the kernel keeps under `drm` (`card1-eDP-1/edid`): reading it never probes
/// the connector.
pub fn internal_off(drm: &Path, cards: &[Card], saved: &displays::Config) -> bool {
    let Ok(entries) = std::fs::read_dir(drm) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((card, connector)) = name.split_once('-') else {
            return false;
        };
        let Some(card) = cards.iter().find(|c| c.name == card) else {
            return false;
        };
        let connected = std::fs::read_to_string(entry.path().join("status"))
            .is_ok_and(|s| s.trim() == "connected");
        // The EDID is at most a few blocks of 128 bytes.
        let edid = std::fs::read(entry.path().join("edid"))
            .ok()
            .filter(|e| e.len() <= 4096);
        let Some(identity) = edid
            .as_deref()
            .filter(|_| connected)
            .and_then(edid::identity)
        else {
            return false;
        };
        let Some(screen) = saved.get(&identity) else {
            return false;
        };
        let internal = ["eDP", "LVDS", "DSI"]
            .iter()
            .any(|p| connector.starts_with(p));
        match card.chip.vendor == NVIDIA {
            false => internal && !screen.enabled,
            true => screen.projection == Some(displays::Projection::Second),
        }
    })
}

/// The card that renders this session: `SHERLOCKOS_MAIN_CARD`, or else `graphics.conf`, read
/// with the machine (lot D-40). Read once, before the first thread: whether the NVIDIA card
/// renders decides which EGL libraries may load (`mesa.rs`).
pub fn plan(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<(Plan, MainCard), String> {
    let setting = var(MAIN_CARD_VAR)
        .and_then(|v| v.to_str().and_then(MainCard::parse))
        .or_else(|| {
            let path = graphics::config_file(&var)?;
            graphics::Config::read(&path).ok().map(|(c, _)| c.main_card)
        })
        .unwrap_or_default();
    let drm = Path::new("/sys/class/drm");
    let cards = cards(drm);
    let auto = setting == MainCard::Auto;
    let nvidia_screen = cards.iter().any(|c| c.chip.vendor == NVIDIA && c.screen);
    // Read only when it can change the choice.
    let saved = || {
        let path = displays::config_file(&var)?;
        displays::Config::read(&path).ok().map(|(c, _)| c)
    };
    let machine = Machine {
        nvidia_modeset: std::fs::read_to_string(NVIDIA_MODESET)
            .is_ok_and(|s| matches!(s.trim(), "Y" | "1")),
        lid_closed: auto && nvidia_screen && lid_closed(Path::new(LIDS)),
        internal_off: auto
            && nvidia_screen
            && saved().is_some_and(|saved| internal_off(drm, &cards, &saved)),
        cards,
    };
    plan_for(&machine, setting)
        .map(|plan| (plan, setting))
        .ok_or_else(|| format!("no card to render among {:?}", machine.cards))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AMD: u16 = 0x1002;
    const INTEL: u16 = 0x8086;

    /// A fake `/sys/class/drm`: each card with its connectors and their status.
    struct FakeSys(PathBuf);

    /// Name, vendor, driver, `boot_vga`, connectors with their status.
    type FakeCard<'a> = (&'a str, u16, &'a str, bool, &'a [(&'a str, &'a str)]);

    impl FakeSys {
        fn new(test: &str, cards: &[FakeCard]) -> Self {
            let root =
                std::env::temp_dir().join(format!("compositor-card-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for (card, vendor, driver, boot_vga, connectors) in cards {
                let device = root.join(card).join("device");
                std::fs::create_dir_all(&device).unwrap();
                std::fs::write(device.join("vendor"), format!("{vendor:#06x}\n")).unwrap();
                std::fs::write(
                    device.join("boot_vga"),
                    if *boot_vga { "1\n" } else { "0\n" },
                )
                .unwrap();
                let bound = root.join("drivers").join(driver);
                std::fs::create_dir_all(&bound).unwrap();
                std::os::unix::fs::symlink(&bound, device.join("driver")).unwrap();
                for (connector, status) in *connectors {
                    let dir = root.join(format!("{card}-{connector}"));
                    std::fs::create_dir_all(&dir).unwrap();
                    std::fs::write(dir.join("status"), format!("{status}\n")).unwrap();
                }
            }
            Self(root)
        }

        fn chosen(&self) -> Option<String> {
            choose(&cards(&self.0)).map(|c| c.name.clone())
        }
    }

    impl Drop for FakeSys {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_amd_chip_alone_is_chosen() {
        let sys = FakeSys::new(
            "amd",
            &[("card0", AMD, "amdgpu", true, &[("eDP-1", "connected")])],
        );
        assert_eq!(sys.chosen().as_deref(), Some("card0"));
        let cards = cards(&sys.0);
        assert!(cards[0].screen);
    }

    #[test]
    fn the_nvidia_card_of_the_reference_laptop_is_never_chosen() {
        // The laptop: NVIDIA first in the PCI order, with the HDMI port; the AMD chip drives
        // the internal screen.
        let sys = FakeSys::new(
            "amd-nvidia",
            &[
                (
                    "card0",
                    NVIDIA,
                    "nvidia",
                    false,
                    &[("HDMI-A-1", "connected")],
                ),
                (
                    "card1",
                    AMD,
                    "amdgpu",
                    true,
                    &[("eDP-1", "connected"), ("DP-1", "disconnected")],
                ),
            ],
        );
        assert_eq!(sys.chosen().as_deref(), Some("card1"));
        // Its HDMI screen is seen from `/sys`, without opening it (lot D-16).
        assert!(has_screen(&sys.0, "card0"));
        assert!(!has_screen(&sys.0, "card9"));
        assert_eq!(
            name_of(Path::new("/dev/dri/card0")).as_deref(),
            Some("card0")
        );
        assert_eq!(name_of(Path::new("/dev/dri/renderD128")), None);
        let power = sys.0.join("card0/device/power");
        std::fs::create_dir_all(&power).unwrap();
        std::fs::write(power.join("runtime_status"), "suspended\n").unwrap();
        assert_eq!(
            runtime_status(&sys.0, "card0").as_deref(),
            Some("suspended")
        );
        let off = |key: &str| (key == "SHERLOCKOS_SECONDARY_CARDS").then(|| "0".into());
        assert!(!secondary_allowed(off));
        let config = sys.0.join("config");
        let home = |key: &str| (key == "XDG_CONFIG_HOME").then(|| config.clone().into());
        assert!(secondary_allowed(home));
        std::fs::create_dir_all(config.join("sherlockos")).unwrap();
        std::fs::write(config.join("sherlockos/no-secondary-cards"), "").unwrap();
        assert!(!secondary_allowed(home), "the file is the way back");
        // Even if the NVIDIA card were the only one with a screen, or `boot_vga`.
        let only_nvidia = FakeSys::new(
            "nvidia-only",
            &[(
                "card0",
                NVIDIA,
                "nvidia",
                true,
                &[("HDMI-A-1", "connected")],
            )],
        );
        assert_eq!(only_nvidia.chosen(), None);
    }

    #[test]
    fn an_intel_chip_with_a_dedicated_amd_card_drives_the_screen() {
        let sys = FakeSys::new(
            "intel-amd",
            &[
                ("card0", AMD, "amdgpu", false, &[("DP-1", "disconnected")]),
                ("card1", INTEL, "i915", true, &[("eDP-1", "connected")]),
            ],
        );
        assert_eq!(sys.chosen().as_deref(), Some("card1"));
    }

    #[test]
    fn without_a_screen_the_boot_card_is_kept() {
        let sys = FakeSys::new(
            "no-screen",
            &[
                ("card0", AMD, "amdgpu", false, &[("DP-1", "disconnected")]),
                ("card1", INTEL, "i915", true, &[("eDP-1", "disconnected")]),
            ],
        );
        assert_eq!(sys.chosen().as_deref(), Some("card1"));
        // No `boot_vga` at all (some virtual machines): the card with a screen.
        let vm = FakeSys::new(
            "vm",
            &[(
                "card0",
                0x1234,
                "bochs-drm",
                false,
                &[("Virtual-1", "connected")],
            )],
        );
        assert_eq!(vm.chosen().as_deref(), Some("card0"));
    }

    /// The reference laptop: NVIDIA (`card0`) with the HDMI port, the AMD chip (`card1`) with
    /// the internal screen; both screens plugged in.
    fn laptop(test: &str, nvidia_driver: &str) -> FakeSys {
        FakeSys::new(
            test,
            &[
                (
                    "card0",
                    NVIDIA,
                    nvidia_driver,
                    false,
                    &[("HDMI-A-1", "connected")],
                ),
                ("card1", AMD, "amdgpu", true, &[("eDP-1", "connected")]),
            ],
        )
    }

    fn main_card(machine: &Machine, setting: MainCard) -> (String, bool, Option<String>) {
        let plan = plan_for(machine, setting).unwrap();
        (
            plan.main.name,
            plan.nvidia,
            plan.fallback.map(|card| card.name),
        )
    }

    #[test]
    fn the_nvidia_card_renders_when_the_laptop_screen_is_out_of_use_or_when_asked() {
        let sys = laptop("main-auto", "nvidia");
        let open = Machine {
            cards: cards(&sys.0),
            nvidia_modeset: true,
            ..Machine::default()
        };
        let amd = ("card1".to_owned(), false, None);
        let nvidia = ("card0".to_owned(), true, Some("card1".to_owned()));
        // The lid open, the laptop's screen on: the AMD chip renders, as before (ADR 0037).
        assert_eq!(main_card(&open, MainCard::Auto), amd);
        assert_eq!(main_card(&open, MainCard::Integrated), amd);
        assert_eq!(main_card(&open, MainCard::Nvidia), nvidia);
        let closed = Machine {
            lid_closed: true,
            ..open.clone()
        };
        assert_eq!(main_card(&closed, MainCard::Auto), nvidia);
        assert_eq!(main_card(&closed, MainCard::Integrated), amd);
        let off = Machine {
            internal_off: true,
            ..open.clone()
        };
        assert_eq!(main_card(&off, MainCard::Auto), nvidia);
        // The lid closed, but nothing plugged into the NVIDIA card: nothing to render on it.
        let alone = Machine {
            cards: cards(&sys.0)
                .into_iter()
                .map(|c| Card {
                    screen: c.chip.vendor != NVIDIA,
                    ..c
                })
                .collect(),
            ..closed.clone()
        };
        assert_eq!(main_card(&alone, MainCard::Auto), amd);
        // Without `nvidia-drm.modeset=1`, NVIDIA's driver shows nothing: the AMD chip.
        let no_modeset = Machine {
            nvidia_modeset: false,
            ..closed.clone()
        };
        assert_eq!(main_card(&no_modeset, MainCard::Auto), amd);
        assert_eq!(main_card(&no_modeset, MainCard::Nvidia), amd);
        let why = plan_for(&no_modeset, MainCard::Nvidia).unwrap().why;
        assert!(why.contains("modeset"), "{why}");
    }

    #[test]
    fn without_nvidia_s_own_driver_the_integrated_chip_renders() {
        for driver in ["nouveau", "vfio-pci"] {
            let sys = laptop(&format!("main-{driver}"), driver);
            let machine = Machine {
                cards: cards(&sys.0),
                nvidia_modeset: true,
                lid_closed: true,
                internal_off: true,
            };
            for setting in MainCard::ALL {
                assert_eq!(
                    main_card(&machine, setting),
                    ("card1".to_owned(), false, None),
                    "{driver} {setting:?}"
                );
            }
        }
        // A machine with an NVIDIA card alone renders on it, whatever the setting.
        let only = FakeSys::new(
            "main-only",
            &[("card0", NVIDIA, "nvidia", true, &[("DP-1", "connected")])],
        );
        let machine = Machine {
            cards: cards(&only.0),
            nvidia_modeset: true,
            ..Machine::default()
        };
        assert_eq!(
            main_card(&machine, MainCard::Integrated),
            ("card0".to_owned(), true, None)
        );
        assert_eq!(
            plan_for(
                &Machine {
                    nvidia_modeset: false,
                    ..machine
                },
                MainCard::Auto
            ),
            None
        );
    }

    #[test]
    fn the_lid_and_the_saved_screens_say_whether_the_laptop_screen_is_in_use() {
        let sys = laptop("main-signals", "nvidia");
        let lids = sys.0.join("lid");
        assert!(!lid_closed(&lids), "no lid: a desktop machine");
        std::fs::create_dir_all(lids.join("LID0")).unwrap();
        std::fs::write(lids.join("LID0/state"), "state:      open\n").unwrap();
        assert!(!lid_closed(&lids));
        std::fs::write(lids.join("LID0/state"), "state:      closed\n").unwrap();
        assert!(lid_closed(&lids));

        let internal = crate::edid::tests::edid(Some("Laptop"), Some("1"));
        let external = crate::edid::tests::edid(Some("Projector"), Some("2"));
        std::fs::write(sys.0.join("card1-eDP-1/edid"), &internal).unwrap();
        std::fs::write(sys.0.join("card0-HDMI-A-1/edid"), &external).unwrap();
        let cards = cards(&sys.0);
        let identity = |edid: &[u8]| crate::edid::identity(edid).unwrap();
        let mut saved = displays::Config::default();
        assert!(!internal_off(&sys.0, &cards, &saved), "nothing saved");
        let mut laptop_screen = displays::Screen::new(identity(&internal));
        saved.put(laptop_screen.clone());
        assert!(!internal_off(&sys.0, &cards, &saved), "saved on");
        laptop_screen.enabled = false;
        saved.put(laptop_screen.clone());
        assert!(internal_off(&sys.0, &cards, &saved), "saved off");
        laptop_screen.enabled = true;
        saved.put(laptop_screen);
        let mut projector = displays::Screen::new(identity(&external));
        projector.projection = Some(displays::Projection::Duplicate);
        saved.put(projector.clone());
        assert!(!internal_off(&sys.0, &cards, &saved));
        projector.projection = Some(displays::Projection::Second);
        saved.put(projector);
        assert!(
            internal_off(&sys.0, &cards, &saved),
            "the second screen alone"
        );
        // Unplugged, its saved setting no longer counts.
        std::fs::write(sys.0.join("card0-HDMI-A-1/status"), "disconnected\n").unwrap();
        assert!(!internal_off(&sys.0, &cards, &saved));
    }
}
