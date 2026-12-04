//! The games of the session, for the games server (lot A-18, ADR 0044): the sources of games
//! of the `games` crate (Steam, Lutris, Heroic, natively or as Flatpak, lot J-26), which read
//! the launchers' files within bounds, and the cards of `/sys/class/drm`. Nothing here starts a
//! game.

use serde_json::Value;

pub use games::source::{Id, Install, Places, environment};

use crate::own_server::plain;

/// Cards looked at, at most.
const MAX_CARDS: usize = 8;

/// Minutes as people say them: `45 min`, `12 h 05`.
pub fn minutes(minutes: u64) -> String {
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {:02}", minutes / 60, minutes % 60)
    }
}

/// The cards of `/sys/class/drm`: vendor, driver, power state, the one that started the screen.
pub fn cards(places: &Places) -> Vec<Value> {
    let Ok(entries) = std::fs::read_dir(places.sys.join("class/drm")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| {
            n.strip_prefix("card")
                .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
        })
        .collect();
    names.sort();
    names
        .into_iter()
        .take(MAX_CARDS)
        .map(|name| {
            let device = places.sys.join("class/drm").join(&name).join("device");
            let text = |file: &str| {
                std::fs::read_to_string(device.join(file))
                    .ok()
                    .map(|t| plain(t.trim(), 40))
            };
            let vendor = match text("vendor").as_deref() {
                Some("0x10de") => "NVIDIA",
                Some("0x1002") => "AMD",
                Some("0x8086") => "Intel",
                Some(_) => "autre",
                None => "?",
            };
            let driver = std::fs::read_link(device.join("driver"))
                .ok()
                .and_then(|l| l.file_name().map(|n| plain(&n.to_string_lossy(), 40)));
            serde_json::json!({
                "carte": name,
                "fabricant": vendor,
                "pilote": driver,
                // `active`, or `suspended`: the card sleeps (lot J-18).
                "alimentation": text("power/runtime_status"),
                "ecran_de_demarrage": text("boot_vga").map(|b| b == "1"),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minutes_as_people_say_them() {
        assert_eq!(minutes(45), "45 min");
        assert_eq!(minutes(725), "12 h 05");
    }
}
