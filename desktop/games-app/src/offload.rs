//! The variables that send a game to the dedicated card (ADR 0062), read from `/sys/class/drm`
//! as ADR 0018 does (reading it never wakes a card): NVIDIA's PRIME render offload when the card
//! that does not drive the screen is bound to `nvidia`, Mesa's `DRI_PRIME` for another one,
//! nothing on a machine with one card.

use std::path::Path;

use sherlock_ui::gpu::Chip;

/// The variables for the cards under `drm`.
pub fn variables(drm: &Path) -> Vec<(String, String)> {
    of_chips(&sherlock_ui::gpu::chips(drm))
}

/// The vendors of the card that drives the screen and of the dedicated one, if any.
pub fn vendors(drm: &Path) -> (Option<&'static str>, Option<&'static str>) {
    let chips = sherlock_ui::gpu::chips(drm);
    let name = |chip: &Chip| match chip.vendor {
        0x10de => Some("NVIDIA"),
        0x1002 => Some("AMD"),
        0x8086 => Some("Intel"),
        _ => None,
    };
    let integrated = chips.iter().find(|c| c.boot_vga).and_then(name);
    let dedicated = (chips.len() > 1)
        .then(|| chips.iter().find(|c| !c.boot_vga))
        .flatten()
        .and_then(name);
    (integrated, dedicated)
}

fn of_chips(chips: &[Chip]) -> Vec<(String, String)> {
    let pair = |k: &str, v: &str| (k.to_owned(), v.to_owned());
    if chips.len() < 2 {
        return Vec::new();
    }
    match chips.iter().find(|c| !c.boot_vga) {
        Some(chip) if chip.driver == "nvidia" => vec![
            pair("__NV_PRIME_RENDER_OFFLOAD", "1"),
            pair("__VK_LAYER_NV_optimus", "NVIDIA_only"),
            pair("__GLX_VENDOR_LIBRARY_NAME", "nvidia"),
        ],
        Some(_) => vec![pair("DRI_PRIME", "1")],
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chip(driver: &str, boot_vga: bool) -> Chip {
        Chip {
            vendor: 0,
            driver: driver.into(),
            boot_vga,
        }
    }

    #[test]
    fn sends_games_to_the_dedicated_card() {
        let nvidia = of_chips(&[chip("amdgpu", true), chip("nvidia", false)]);
        assert_eq!(nvidia.len(), 3);
        assert_eq!(nvidia[0], ("__NV_PRIME_RENDER_OFFLOAD".into(), "1".into()));
        assert_eq!(
            of_chips(&[chip("i915", true), chip("amdgpu", false)]),
            [("DRI_PRIME".to_owned(), "1".to_owned())]
        );
        assert!(of_chips(&[chip("amdgpu", true)]).is_empty());
        assert!(of_chips(&[]).is_empty());
    }
}
