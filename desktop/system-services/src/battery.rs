//! The laptop's battery, read from `/sys/class/power_supply` (lot D-32): its charge, what it is
//! doing, and its health, the share of its design capacity it still holds, from
//! `energy_full` and `energy_full_design` (or `charge_full` and `charge_full_design`), as
//! `sherlockd --watch` reads it for its alert of a worn battery. Read only: nothing is written.

use std::path::Path;

/// Where the kernel lists the power supplies.
pub const SYSFS: &str = "/sys/class/power_supply";

/// What the battery is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Charging,
    Discharging,
    Full,
    /// Plugged in without charging (a charge limit, a battery kept at rest), or unknown.
    Idle,
}

/// The battery of the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub state: State,
    /// The share of its design capacity it still holds, in percent, when the kernel gives both.
    pub health: Option<u8>,
    /// Its charge cycles, when the kernel counts them.
    pub cycles: Option<u32>,
}

/// The battery of the machine under `root`: the first of type `Battery` by name (`BAT0`), not
/// one of a device (a mouse, a gamepad: scope `Device`). `None` without one: a desktop.
pub fn read(root: &Path) -> Option<Battery> {
    let mut found: Vec<_> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| text(path, "type").as_deref() == Some("Battery"))
        .filter(|path| text(path, "scope").as_deref() != Some("Device"))
        .filter(|path| text(path, "present").as_deref() != Some("0"))
        .collect();
    found.sort();
    let dir = found.first()?;
    let number = |file: &str| text(dir, file).and_then(|t| t.parse::<u64>().ok());
    let percent = number("capacity")?.min(100);
    let state = match text(dir, "status").as_deref() {
        Some("Charging") => State::Charging,
        Some("Discharging") => State::Discharging,
        Some("Full") => State::Full,
        _ => State::Idle,
    };
    let (full, design) = number("energy_full")
        .zip(number("energy_full_design"))
        .or_else(|| number("charge_full").zip(number("charge_full_design")))
        .unzip();
    let health = full
        .zip(design)
        .filter(|(_, design)| *design > 0)
        .map(|(full, design)| (full.saturating_mul(100) + design / 2) / design)
        .map(|share| u8::try_from(share.min(100)).unwrap_or(100));
    let cycles = number("cycle_count")
        .filter(|c| *c > 0)
        .and_then(|c| u32::try_from(c).ok());
    Some(Battery {
        percent: u8::try_from(percent).unwrap_or(100),
        state,
        health,
        cycles,
    })
}

/// The trimmed text of `file` in `dir`, bounded: a sysfs attribute is short.
fn text(dir: &Path, file: &str) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(file)).ok()?;
    Some(text.trim().chars().take(64).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply(root: &Path, name: &str, files: &[(&str, &str)]) {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        for (file, text) in files {
            std::fs::write(dir.join(file), format!("{text}\n")).unwrap();
        }
    }

    #[test]
    fn the_battery_its_state_and_its_health_are_read() {
        let root = std::env::temp_dir().join(format!("battery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(read(&root), None);
        supply(&root, "AC", &[("type", "Mains"), ("online", "1")]);
        // A mouse's battery is not the machine's.
        supply(
            &root,
            "hidpp_battery_0",
            &[("type", "Battery"), ("scope", "Device"), ("capacity", "40")],
        );
        assert_eq!(read(&root), None);
        supply(
            &root,
            "BAT0",
            &[
                ("type", "Battery"),
                ("status", "Charging"),
                ("capacity", "82"),
                ("energy_full", "41000000"),
                ("energy_full_design", "50000000"),
                ("cycle_count", "312"),
            ],
        );
        let battery = read(&root).unwrap();
        assert_eq!(
            battery,
            Battery {
                percent: 82,
                state: State::Charging,
                health: Some(82),
                cycles: Some(312),
            }
        );
        // In charge rather than energy, a battery stronger than its design, no cycles counted.
        supply(
            &root,
            "BAT0",
            &[
                ("status", "Not charging"),
                ("energy_full", ""),
                ("charge_full", "5200"),
                ("charge_full_design", "5000"),
                ("cycle_count", "0"),
            ],
        );
        let battery = read(&root).unwrap();
        assert_eq!(
            (battery.state, battery.health, battery.cycles),
            (State::Idle, Some(100), None)
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
