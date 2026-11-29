//! The system's time zone (lot I-07): `timedated` on the system bus sets it, polkit asking the
//! user when it must; the zones offered come from the time zone database's own list.

use std::path::Path;

use zbus::Connection;

use crate::Result;

pub const SERVICE: &str = "org.freedesktop.timedate1";
pub const PATH: &str = "/org/freedesktop/timedate1";
pub const INTERFACE: &str = "org.freedesktop.timedate1";
/// The list of the zones, and the link that names the current one.
pub const ZONES: &str = "/usr/share/zoneinfo/zone1970.tab";
pub const LOCALTIME: &str = "/etc/localtime";
/// Largest list read.
const MAX_LIST: u64 = 1 << 20;

/// Sets the time zone, such as `Europe/Paris`; polkit may ask for the user's password.
pub async fn set_zone(bus: &Connection, zone: &str) -> Result<()> {
    bus.call_method(
        Some(SERVICE),
        PATH,
        Some(INTERFACE),
        "SetTimezone",
        &(zone, true),
    )
    .await?;
    Ok(())
}

/// The zones of the list at `path` (`zone1970.tab`: country codes, coordinates, the zone),
/// sorted; `UTC` first.
pub fn zones(path: &Path) -> Vec<String> {
    let mut text = String::new();
    if let Ok(file) = std::fs::File::open(path) {
        use std::io::Read as _;
        let _ = file.take(MAX_LIST).read_to_string(&mut text);
    }
    let mut zones: Vec<String> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split('\t').nth(2))
        .filter(|zone| valid(zone))
        .map(str::to_owned)
        .collect();
    zones.sort();
    zones.dedup();
    zones.insert(0, String::from("UTC"));
    zones
}

/// The current zone: where `/etc/localtime` points under `zoneinfo/`.
pub fn current(localtime: &Path) -> Option<String> {
    let target = std::fs::read_link(localtime).ok()?;
    let text = target.to_string_lossy();
    let zone = text.split("zoneinfo/").nth(1)?;
    valid(zone).then(|| zone.to_owned())
}

/// A zone name: `Area/Place`, letters, digits, `_`, `-`, `+`, `/`; never `..`.
pub fn valid(zone: &str) -> bool {
    !zone.is_empty()
        && zone.len() <= 64
        && !zone.contains("..")
        && !zone.starts_with('/')
        && zone
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zones_come_from_the_list_and_the_link() {
        let dir = std::env::temp_dir().join(format!("zones-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let list = dir.join("zone1970.tab");
        std::fs::write(
            &list,
            "# comment\nFR,MC\t+4852+00220\tEurope/Paris\nCA\t+4531-07334\tAmerica/Toronto\t\n\
             XX\t+0\t../etc/passwd\n",
        )
        .unwrap();
        assert_eq!(zones(&list), ["UTC", "America/Toronto", "Europe/Paris"]);
        let link = dir.join("localtime");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink("../usr/share/zoneinfo/Europe/Paris", &link).unwrap();
        assert_eq!(current(&link).as_deref(), Some("Europe/Paris"));
        assert!(!valid("Europe/../x") && valid("Etc/GMT+1"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
