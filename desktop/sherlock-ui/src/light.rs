//! The light mode chosen by itself (lot D-26q): on a machine found slow when the session
//! starts, « Effets visuels » is set to « Réduits » unless the user chose, and a notification
//! says so. The thresholds are choices of the lot, from the minimum of the plan (4 GB, four
//! threads, a graphics chip).

use std::time::Duration;

/// Below this memory (`MemTotal`, in KiB), the machine is slow: a machine of 4 GB shows about
/// 3.7 GiB there.
pub const MIN_MEMORY_KIB: u64 = 4 * 1024 * 1024;
/// Below this many threads, the machine is slow.
pub const MIN_THREADS: usize = 4;
/// The first frames of the session that are measured, and the median time to draw one above
/// which the machine is slow: three quarters of a frame at 60 Hz.
pub const FRAMES: usize = 60;
pub const SLOW_FRAME: Duration = Duration::from_millis(12);

pub mod text {
    pub const APP: &str = "Réglages";
    pub const TITLE: &str = "Effets visuels réduits";
    pub const BODY: &str = "Cette machine semble lente : les animations et la transparence sont allégées. Tu peux les rétablir dans Réglages › Accessibilité.";
    pub const OPEN: &str = "Ouvrir l'Accessibilité";
}
