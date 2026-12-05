//! The variables that send a game to the dedicated card (ADR 0062), read from `/sys/class/drm`
//! as ADR 0018 does (reading it never wakes a card): NVIDIA's PRIME render offload when the card
//! that does not drive the screen is bound to `nvidia`, Mesa's `DRI_PRIME` for another one,
//! nothing on a machine with one card.

use std::path::Path;

use sherlock_ui::gpu::Chip;

/// The variables for the cards under `drm`.
pub fn variables(drm: &Path) -> Vec<(String, String)> {
    sherlock_ui::gpu::offload_env_from(drm)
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
