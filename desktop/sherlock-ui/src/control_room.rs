//! Control Room, the settings application (lot D-26a): its sizes, motions and texts. The window
//! follows the « Réglages » board (`docs/design/planches/Reglages.dc.html`): a sidebar of 240
//! with the search on top, the page on the right in cards. Pages without a board follow its
//! rules. See `docs/control-room.md`.

use std::time::Duration;

use crate::i18n::Tr;
use crate::{metrics, motion};

/// Width of the sidebar (board).
pub const SIDEBAR_WIDTH: f32 = 240.0;
/// Padding of the sidebar: top and bottom, sides (board: 12 and 10).
pub const SIDEBAR_PADDING: (f32, f32) = (12.0, 10.0);
/// Gap between two entries of the sidebar (board), and below the search field.
pub const NAV_GAP: f32 = metrics::GAP_TIGHT;
pub const SEARCH_GAP: f32 = 8.0;
/// Gap above the last section of the sidebar, which has no title (lot D-26t): a section
/// title's own gap above it, and the one below it.
pub const SECTION_GAP: f32 = metrics::NAV_SECTION_PADDING.0 + metrics::NAV_SECTION_PADDING.2;
/// Gap between the cards of a page (board), and between the title and its subtitle.
pub const CARD_GAP: f32 = metrics::GAP_SECTION;
pub const TITLE_GAP: f32 = metrics::GAP_TIGHT;
/// Size of the subtitle under the title of a page (board).
pub const SUBTITLE_SIZE: f32 = 14.0;
/// Widest the content of a page grows: on a wide window, its cards stay readable.
pub const CONTENT_MAX_WIDTH: f32 = 760.0;
/// Below this window width the sidebar folds away and a button in the title bar brings it
/// back over the page: 240 of sidebar leave a page too narrow for its controls.
pub const COMPACT_WIDTH: f32 = 720.0;
/// Smallest window: one column of settings with their controls whole.
pub const MIN_WINDOW: (f32, f32) = (420.0, 360.0);
/// Default size of the window: the board's, 1140 by 676.
pub const WINDOW: (f32, f32) = (1140.0, 676.0);
/// Width of a control on the right of a setting (segmented control, menu, slider). In a
/// compact window, it goes under its label, full width.
pub const CONTROL_WIDTH: f32 = 300.0;
pub const SLIDER_WIDTH: f32 = 220.0;
/// Width of the dropdown menus of hours.
pub const HOUR_WIDTH: f32 = 110.0;
/// Below this width of the page, a control goes under its label.
pub const STACK_WIDTH: f32 = 560.0;

/// A wallpaper in the picker: its smallest thumbnail (16:9), the widest it grows to fill a
/// line of the card, its corner radius, the gap between two, the ring of the chosen one and
/// the gap between the ring and the picture.
pub const WALLPAPER_TILE: (f32, f32) = (128.0, 72.0);
pub const WALLPAPER_TILE_MAX: f32 = 176.0;
pub const WALLPAPER_RADIUS: f32 = 10.0;
pub const WALLPAPER_GAP: f32 = 12.0;
pub const WALLPAPER_RING: f32 = 2.0;
pub const WALLPAPER_RING_GAP: f32 = 2.0;
/// Pixels of a thumbnail per logical pixel: sharp on a screen at scale 2.
pub const THUMBNAIL_SCALE: f32 = 2.0;

/// A page that replaces another: it comes up from this far below while it fades in, on the
/// spring of an opening.
pub const PAGE_RISE: f32 = 12.0;
pub const PAGE_SPRING: motion::Spring = motion::OPEN_SPRING;
pub const PAGE_FADE: Duration = motion::FADE;
/// The results of the search come in one after the other, this far apart, each fading in over
/// `PAGE_FADE`; `HITS_ENTRANCE` is how long the whole list takes at most.
pub const HIT_STAGGER: Duration = Duration::from_millis(30);
pub const HITS_ENTRANCE: Duration = Duration::from_millis(30 * 12 + 200);
/// The results come up from this far below.
pub const HIT_RISE: f32 = 6.0;
/// The folded sidebar slides in from the left edge on the same spring; the page darkens.
pub const SIDEBAR_SPRING: motion::Spring = motion::OPEN_SPRING;
pub const SIDEBAR_FADE: Duration = motion::FADE;

/// A setting opened from the search is lit with the selection's blue, which fades out over
/// this long: the eye finds it on its page.
pub const SPOTLIGHT: Duration = Duration::from_millis(1400);

/// A changed setting is written this long after the last change: a slider dragged writes once
/// it rests, not at every step.
pub const SAVE_DELAY: Duration = Duration::from_millis(metrics::EVENT_COALESCE_MS);
/// The delays before the lock the menu offers, in minutes; 0, never, last.
pub const LOCK_DELAYS: [u32; 8] = [1, 2, 5, 10, 15, 30, 60, 0];
/// The seconds the screens darken before the lock, offered (lot D-25o); 0: no warning.
pub const LOCK_WARNINGS: [u32; 5] = [0, 5, 10, 15, 30];
/// The thresholds the Sherlock page offers (lot A-22): free room of a disk, capacity left of a
/// battery, in percent.
pub const ALERT_DISK_PERCENTS: [u8; 5] = [5, 10, 15, 20, 25];
pub const ALERT_BATTERY_PERCENTS: [u8; 4] = [50, 60, 70, 80];
/// The lines of each kind of update listed on « Mises à jour », the others counted.
pub const COMING_LINES: usize = 5;
/// Above and below each of those rows, taller than a setting's.
pub const LIST_ROW_PADDING: f32 = 6.0;
/// The picture before a row's name or a card's title (lot E-20d): down by this much, level with
/// the first line of text.
pub const LEADING_ICON_TOP: f32 = 1.0;
/// The least battery the updates install on, offered (lot D-26k, `update.conf`).
pub const UPDATE_BATTERY_PERCENTS: [u8; 7] = [20, 30, 40, 50, 60, 70, 80];
/// Width of the menus of the time and the battery of the updates.
pub const UPDATE_MENU_WIDTH: f32 = 160.0;
/// Width of the menus of the lock delay and of the default applications.
pub const DELAY_WIDTH: f32 = 160.0;
pub const APP_MENU_WIDTH: f32 = CONTROL_WIDTH;

/// Step of the hours of the automatic theme, in minutes.
pub const HOUR_STEP: u32 = 30;

/// The « Écrans » page (lot D-26b): the arrangement's area, the margin around the screens in
/// it, the corner radius of a screen, its thickness of the main screen's bar, and the
/// smallest a screen is drawn.
pub const ARRANGEMENT_HEIGHT: f32 = 200.0;
pub const ARRANGEMENT_MARGIN: f32 = 24.0;
pub const SCREEN_RADIUS: f32 = 6.0;
pub const MAIN_BAR: f32 = 5.0;
/// A change of mode, scale, rotation or of a screen on or off is undone after this long
/// without « Garder », as on macOS and Windows: a screen left black comes back by itself.
pub const CONFIRM_DELAY: Duration = Duration::from_secs(15);
/// The scales offered.
pub const SCALES: [f64; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];
/// Width of the menus of resolution, refresh and rotation.
pub const DISPLAY_MENU_WIDTH: f32 = 220.0;
/// Width of the value written on the right of a repeat slider (« 1000 ms », « 50 par seconde »).
pub const VALUE_WIDTH: f32 = 104.0;
/// Width of the menu of the keyboard layouts.
pub const LAYOUT_WIDTH: f32 = CONTROL_WIDTH;
/// Steps of the repeat sliders: 10 ms for the delay, one repeat per second for the rate.
pub const REPEAT_DELAY_STEP: u32 = 10;
/// Most characters kept in the field where the keyboard is tried.
pub const TRIAL_MAX: usize = 200;

/// The keyboard layouts the menu offers: xkb layout, xkb variant, name shown. Any other layout
/// written in `keyboard.conf` still works, and shows as « Autre disposition ».
pub const KEYBOARD_LAYOUTS: [(&str, &str, Tr); 15] = [
    ("fr", "", Tr("cr-layout-fr")),
    ("fr", "afnor", Tr("cr-layout-fr-afnor")),
    ("fr", "bepo", Tr("cr-layout-fr-bepo")),
    ("fr", "mac", Tr("cr-layout-fr-mac")),
    ("be", "", Tr("cr-layout-be")),
    ("ch", "fr", Tr("cr-layout-ch-fr")),
    ("ca", "", Tr("cr-layout-ca")),
    ("us", "", Tr("cr-layout-us")),
    ("us", "intl", Tr("cr-layout-us-intl")),
    ("gb", "", Tr("cr-layout-gb")),
    ("de", "", Tr("cr-layout-de")),
    ("es", "", Tr("cr-layout-es")),
    ("it", "", Tr("cr-layout-it")),
    ("pt", "", Tr("cr-layout-pt")),
    ("nl", "", Tr("cr-layout-nl")),
];

/// The languages of the interface (ADR 0047, lot I-07): the locale written as `LANG`, the
/// language's own name.
pub const LANGUAGES: [(&str, Tr); 2] = [
    ("fr_FR.UTF-8", Tr("cr-language-fr")),
    ("en_US.UTF-8", Tr("cr-language-en")),
];

/// The regions of the formats: the locale written as `LC_TIME` and the other formats, its name.
pub const REGIONS: [(&str, Tr); 10] = [
    ("fr_FR.UTF-8", Tr("cr-region-france")),
    ("fr_BE.UTF-8", Tr("cr-region-belgium")),
    ("fr_CH.UTF-8", Tr("cr-region-switzerland")),
    ("fr_CA.UTF-8", Tr("cr-region-canada")),
    ("en_US.UTF-8", Tr("cr-region-united-states")),
    ("en_GB.UTF-8", Tr("cr-region-united-kingdom")),
    ("de_DE.UTF-8", Tr("cr-region-germany")),
    ("es_ES.UTF-8", Tr("cr-region-spain")),
    ("it_IT.UTF-8", Tr("cr-region-italy")),
    ("pt_PT.UTF-8", Tr("cr-region-portugal")),
];
/// Most keyboard layouts kept: the bar's menu lists them all.
pub const MAX_KEYBOARDS: usize = 4;

/// « Utilisateurs » (lot D-26r): the side of an account's picture, its own at the head of the
/// page and the others' in their list.
pub const AVATAR_SIZE: f32 = 56.0;
pub const AVATAR_SMALL: f32 = 36.0;
/// The share of a picture's side the person's glyph takes when the account has none.
pub const AVATAR_GLYPH: f32 = 0.5;
/// Most characters kept in a full name, and in a username (useradd's own limit).
pub const FULL_NAME_MAX: usize = 128;
pub const LOGIN_MAX: usize = 32;

/// The colours offered as dots on the « Éclairage du clavier » page (lot H-10): the light's own
/// colours, not the interface's, so they are not in the palette.
pub const KEYLIGHT_SWATCHES: [[u8; 3]; 8] = [
    [0xFF, 0xFF, 0xFF],
    [0xFF, 0x30, 0x30],
    [0xFF, 0x8C, 0x00],
    [0xFF, 0xE0, 0x30],
    [0x30, 0xE0, 0x60],
    [0x20, 0xD0, 0xE8],
    [0x30, 0x60, 0xFF],
    [0xB0, 0x40, 0xFF],
];
/// Size of a dot of colour, and the ring round the chosen one.
pub const SWATCH_SIZE: f32 = 24.0;
pub const SWATCH_RING: f32 = 2.0;
/// Gap between two dots, and between the dots and the hue slider.
pub const SWATCH_GAP: f32 = 4.0;

/// The colour of a hue slider's position, 0 to 100 around the wheel, at full strength.
pub fn hue_colour(percent: u8) -> [u8; 3] {
    let hue = f32::from(percent.min(100)) * 3.6;
    let x = 1.0 - ((hue / 60.0) % 2.0 - 1.0).abs();
    let (r, g, b) = match (hue / 60.0) as u8 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    [r, g, b].map(|c: f32| (c * 255.0).round() as u8)
}

/// A colour as `RRGGBB`, the way `asusctl` and `openrgb` take it.
pub fn hex_colour(rgb: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// The interface texts of Control Room, in French.
pub mod texts {
    use crate::i18n::Tr;

    pub const MINIMIZE: Tr = Tr("cr-minimize");
    pub const MAXIMIZE: Tr = Tr("cr-maximize");
    pub const CLOSE: Tr = Tr("cr-close");

    pub const APP_NAME: Tr = Tr("cr-app-name");
    pub const SEARCH: Tr = Tr("cr-search");
    pub const NO_RESULT: Tr = Tr("cr-no-result");
    pub const SHOW_SIDEBAR: Tr = Tr("cr-show-sidebar");
    // The sections of the sidebar (lot D-26t).
    pub const SECTION_CONNECTIONS: Tr = Tr("cr-section-connections");
    pub const SECTION_DISPLAYS_SOUND: Tr = Tr("cr-section-displays-sound");
    pub const SECTION_PERSONALIZATION: Tr = Tr("cr-section-personalization");
    pub const SECTION_INPUT: Tr = Tr("cr-section-input");
    pub const SECTION_SECURITY: Tr = Tr("cr-section-security");
    pub const SECTION_SYSTEM: Tr = Tr("cr-section-system");
    /// Under a setting whose file cannot be read or written: it is left alone.
    pub const LOCKED_FILE: Tr = Tr("cr-locked-file");

    // Pages: their name in the sidebar, the subtitle under their title.
    pub const APPEARANCE: Tr = Tr("cr-appearance");
    pub const APPEARANCE_ABOUT: Tr = Tr("cr-appearance-about");
    pub const TOUCHPAD: Tr = Tr("cr-touchpad");
    pub const TOUCHPAD_ABOUT: Tr = Tr("cr-touchpad-about");
    pub const BLUETOOTH: Tr = Tr("cr-bluetooth");
    pub const BLUETOOTH_ABOUT: Tr = Tr("cr-bluetooth-about");
    // The Bluetooth page (D-26o).
    pub const BLUETOOTH_SWITCH: Tr = Tr("cr-bluetooth-switch");
    pub const BLUETOOTH_SWITCH_HELP: Tr = Tr("cr-bluetooth-switch-help");
    pub const BLUETOOTH_WORDS: Tr = Tr("cr-bluetooth-words");
    pub const MY_DEVICES: Tr = Tr("cr-my-devices");
    pub const NEARBY: Tr = Tr("cr-nearby");
    pub const NEARBY_SEARCH: Tr = Tr("cr-nearby-search");
    pub const SEARCHING: Tr = Tr("cr-searching");
    pub const NO_PAIRED: Tr = Tr("cr-no-paired");
    pub const NOTHING_NEARBY: Tr = Tr("cr-nothing-nearby");
    pub const BLUETOOTH_OFF_NOTE: Tr = Tr("cr-bluetooth-off-note");
    pub const BLUETOOTH_LOADING: Tr = Tr("cr-bluetooth-loading");
    pub const BLUETOOTH_UNAVAILABLE: Tr = Tr("cr-bluetooth-unavailable");
    pub const CONNECT: Tr = Tr("cr-connect");
    pub const DISCONNECT: Tr = Tr("cr-disconnect");
    pub const PAIR: Tr = Tr("cr-pair");
    pub const RENAME: Tr = Tr("cr-rename");
    pub const CONFIRM: Tr = Tr("cr-confirm");
    pub const OK: Tr = Tr("cr-ok");
    pub const DEVICE_NAME: Tr = Tr("cr-device-name");
    pub const BLUETOOTH_REFUSED: Tr = Tr("cr-bluetooth-refused");
    pub const BLUETOOTH_FAILED: Tr = Tr("cr-bluetooth-failed");
    pub const SOUND: Tr = Tr("cr-sound");
    pub const SOUND_ABOUT: Tr = Tr("cr-sound-about");
    pub const LOCK: Tr = Tr("cr-lock");
    pub const LOCK_ABOUT: Tr = Tr("cr-lock-about");
    pub const KEYBOARD: Tr = Tr("cr-keyboard");
    pub const KEYBOARD_ABOUT: Tr = Tr("cr-keyboard-about");
    pub const CLIPBOARD: Tr = Tr("cr-clipboard");
    pub const CLIPBOARD_ABOUT: Tr = Tr("cr-clipboard-about");
    pub const ACCESSIBILITY: Tr = Tr("cr-accessibility");
    pub const ACCESSIBILITY_ABOUT: Tr = Tr("cr-accessibility-about");
    pub const DEFAULT_APPS: Tr = Tr("cr-default-apps");
    pub const DEFAULT_APPS_ABOUT: Tr = Tr("cr-default-apps-about");
    pub const SHERLOCK: Tr = Tr("cr-sherlock");
    /// The button in the header of every page (lot A-32): Sherlock's panel, « Aide-moi avec :
    /// <page> » written in it.
    pub const ASK_SHERLOCK: Tr = Tr("cr-ask-sherlock");
    pub const SHERLOCK_ABOUT: Tr = Tr("cr-sherlock-about");

    // « Sherlock » (lot A-24c): where it shows itself, each presence on or off.
    pub const PRESENCES: Tr = Tr("cr-presences");
    pub const PRESENCE_PANEL: Tr = Tr("cr-presence-panel");
    pub const PRESENCE_PANEL_HELP: Tr = Tr("cr-presence-panel-help");
    pub const PRESENCE_COMPANION: Tr = Tr("cr-presence-companion");
    pub const PRESENCE_COMPANION_HELP: Tr = Tr("cr-presence-companion-help");
    pub const PRESENCE_BAR: Tr = Tr("cr-presence-bar");
    pub const PRESENCE_BAR_HELP: Tr = Tr("cr-presence-bar-help");
    pub const PRESENCE_WORDS: Tr = Tr("cr-presence-words");
    // « Sherlock » (lot M-02): his outfit by the date.
    pub const PRESENCE_SEASONS: Tr = Tr("cr-presence-seasons");
    pub const PRESENCE_SEASONS_HELP: Tr = Tr("cr-presence-seasons-help");
    pub const PRESENCE_SEASONS_WORDS: Tr = Tr("cr-presence-seasons-words");

    // « Sherlock » (lot A-22): its alerts, each a notification it can take care of.
    pub const ALERTS: Tr = Tr("cr-alerts");

    // « Sherlock » (lot A-23b): its memory, which the user reads, changes and erases.
    pub const MEMORY: Tr = Tr("cr-memory");
    pub const MEMORY_ABOUT: Tr = Tr("cr-memory-about");
    pub const MEMORY_EMPTY: Tr = Tr("cr-memory-empty");
    pub const MEMORY_LOADING: Tr = Tr("cr-memory-loading");
    pub const MEMORY_EDIT: Tr = Tr("cr-memory-edit");
    pub const MEMORY_FORGET: Tr = Tr("cr-memory-forget");
    pub const MEMORY_SAVE: Tr = Tr("cr-memory-save");
    pub const MEMORY_FORGET_ALL: Tr = Tr("cr-memory-forget-all");
    pub const MEMORY_FORGET_ALL_SURE: Tr = Tr("cr-memory-forget-all-sure");
    pub const MEMORY_LENGTH: Tr = Tr("cr-memory-length");
    pub const MEMORY_HIDDEN: Tr = Tr("cr-memory-hidden");
    pub const MEMORY_MARK: Tr = Tr("cr-memory-mark");
    pub const MEMORY_NOT_WRITTEN: Tr = Tr("cr-memory-not-written");
    pub const ALERT_DISK: Tr = Tr("cr-alert-disk");
    pub const ALERT_DISK_HELP: Tr = Tr("cr-alert-disk-help");
    pub const ALERT_DISK_PERCENT: Tr = Tr("cr-alert-disk-percent");
    pub const ALERT_DISK_PERCENT_HELP: Tr = Tr("cr-alert-disk-percent-help");
    pub const ALERT_UNITS: Tr = Tr("cr-alert-units");
    pub const ALERT_UNITS_HELP: Tr = Tr("cr-alert-units-help");
    pub const ALERT_BATTERY: Tr = Tr("cr-alert-battery");
    pub const ALERT_BATTERY_HELP: Tr = Tr("cr-alert-battery-help");
    pub const ALERT_BATTERY_PERCENT: Tr = Tr("cr-alert-battery-percent");
    pub const ALERT_BATTERY_PERCENT_HELP: Tr = Tr("cr-alert-battery-percent-help");
    pub const ALERT_UPDATES: Tr = Tr("cr-alert-updates");
    pub const ALERT_UPDATES_HELP: Tr = Tr("cr-alert-updates-help");
    pub const ALERT_WORDS: Tr = Tr("cr-alert-words");

    /// A threshold of the alerts: « 10 % ».
    pub fn threshold(n: u8) -> String {
        crate::t!("cr-percent", value = n)
    }

    pub const DISPLAYS: Tr = Tr("cr-displays");
    pub const DISPLAYS_ABOUT: Tr = Tr("cr-displays-about");

    // « Écrans ».
    pub const ARRANGEMENT: Tr = Tr("cr-arrangement");
    pub const ARRANGEMENT_HELP: Tr = Tr("cr-arrangement-help");
    pub const RESOLUTION: Tr = Tr("cr-resolution");
    pub const RESOLUTION_HELP: Tr = Tr("cr-resolution-help");
    pub const REFRESH: Tr = Tr("cr-refresh");
    pub const REFRESH_HELP: Tr = Tr("cr-refresh-help");
    pub const SCALE: Tr = Tr("cr-scale");
    pub const SCALE_HELP: Tr = Tr("cr-scale-help");
    pub const ROTATION: Tr = Tr("cr-rotation");
    pub const ROTATION_HELP: Tr = Tr("cr-rotation-help");
    pub const ROTATIONS: [Tr; 4] = [
        Tr("cr-rotations-0"),
        Tr("cr-rotations-1"),
        Tr("cr-rotations-2"),
        Tr("cr-rotations-3"),
    ];
    pub const MAIN_DISPLAY: Tr = Tr("cr-main-display");
    pub const MAIN_DISPLAY_HELP: Tr = Tr("cr-main-display-help");
    pub const MAKE_MAIN: Tr = Tr("cr-make-main");
    pub const IS_MAIN: Tr = Tr("cr-is-main");
    pub const DISPLAY_ON: Tr = Tr("cr-display-on");
    pub const DISPLAY_ON_HELP: Tr = Tr("cr-display-on-help");
    pub const GRAPHICS_CARD: Tr = Tr("cr-graphics-card");
    pub const MAIN_CARD: Tr = Tr("cr-main-card");
    pub const MAIN_CARD_HELP: Tr = Tr("cr-main-card-help");
    pub const MAIN_CARDS: [Tr; 3] = [
        Tr("cr-main-cards-0"),
        Tr("cr-main-cards-1"),
        Tr("cr-main-cards-2"),
    ];
    pub const KEEP_DISPLAYS: Tr = Tr("cr-keep-displays");
    pub const KEEP: Tr = Tr("cr-keep");
    pub const REVERT: Tr = Tr("cr-revert");
    pub const DISPLAYS_LOADING: Tr = Tr("cr-displays-loading");
    pub const DISPLAYS_UNAVAILABLE: Tr = Tr("cr-displays-unavailable");
    pub const DISPLAY_REFUSED: Tr = Tr("cr-display-refused");
    pub const DISPLAY_OFF: Tr = Tr("cr-display-off");

    /// What the confirmation says while it waits: « Retour aux réglages précédents dans 12 s. »
    pub fn reverting_in(seconds: u64) -> String {
        crate::t!("cr-reverting-in", seconds = seconds)
    }

    /// A resolution in a menu: « 1920 × 1080 », « 2560 × 1600 (recommandée) ».
    pub fn resolution(width: i32, height: i32, preferred: bool) -> String {
        if preferred {
            crate::t!("cr-resolution-preferred", width = width, height = height)
        } else {
            crate::t!("cr-resolution", width = width, height = height)
        }
    }

    /// A refresh rate in millihertz, as a menu shows it: « 60 Hz », « 143,98 Hz ».
    pub fn hertz(millihertz: i32) -> String {
        let hundredths = (f64::from(millihertz) / 10.0).round() as i64;
        let digits = if hundredths % 100 == 0 { 0 } else { 2 };
        let value = crate::i18n::Region::current().number(hundredths as f64 / 100.0, digits);
        crate::t!("cr-hertz", value = value)
    }

    /// The scales of `SCALES`, as the segmented control shows them.
    pub const SCALE_LABELS: [Tr; 5] = [
        Tr("cr-scale-labels-0"),
        Tr("cr-scale-labels-1"),
        Tr("cr-scale-labels-2"),
        Tr("cr-scale-labels-3"),
        Tr("cr-scale-labels-4"),
    ];

    /// A scale as a percentage: « 125 % ».
    pub fn percent(scale: f64) -> String {
        crate::t!("cr-percent", value = (scale * 100.0).round())
    }

    pub const NETWORK: Tr = Tr("cr-network");
    pub const NETWORK_ABOUT: Tr = Tr("cr-network-about");

    // « Réseau ».
    pub const WIFI: Tr = Tr("cr-wifi");
    pub const WIFI_HELP: Tr = Tr("cr-wifi-help");
    pub const WIFI_HARDWARE_OFF: Tr = Tr("cr-wifi-hardware-off");
    pub const NETWORKS: Tr = Tr("cr-networks");
    pub const NETWORK_LOADING: Tr = Tr("cr-network-loading");
    pub const NETWORK_UNAVAILABLE: Tr = Tr("cr-network-unavailable");
    pub const NO_WIFI: Tr = Tr("cr-no-wifi");
    pub const NO_NETWORK: Tr = Tr("cr-no-network");
    pub const CONNECTED: Tr = Tr("cr-connected");
    pub const OPEN_NETWORK: Tr = Tr("cr-open-network");
    pub const PROTECTED_NETWORK: Tr = Tr("cr-protected-network");
    pub const ENTERPRISE_NETWORK: Tr = Tr("cr-enterprise-network");
    pub const FORGET: Tr = Tr("cr-forget");
    pub const SCAN: Tr = Tr("cr-scan");
    pub const OTHER_NETWORK: Tr = Tr("cr-other-network");
    pub const OTHER_NETWORK_SEARCH: Tr = Tr("cr-other-network-search");
    pub const NETWORK_NAME: Tr = Tr("cr-network-name");
    pub const SECURITY_NONE: Tr = Tr("cr-security-none");
    pub const SECURITY_PASSWORD: Tr = Tr("cr-security-password");
    pub const SECURITY_WEP: Tr = Tr("cr-security-wep");
    pub const SECURITY_ENTERPRISE: Tr = Tr("cr-security-enterprise");
    pub const PEAP: Tr = Tr("cr-peap");
    pub const TTLS: Tr = Tr("cr-ttls");
    pub const IDENTITY: Tr = Tr("cr-identity");
    pub const PASSWORD: Tr = Tr("cr-password");
    pub const WEP_KEY: Tr = Tr("cr-wep-key");
    pub const DOMAIN: Tr = Tr("cr-domain");
    pub const DOMAIN_HELP: Tr = Tr("cr-domain-help");
    pub const CANCEL: Tr = Tr("cr-cancel");
    pub const JOIN: Tr = Tr("cr-join");
    pub const NETWORK_REFUSED: Tr = Tr("cr-network-refused");
    pub const NETWORK_FAILED: Tr = Tr("cr-network-failed");
    pub const WORKING: Tr = Tr("cr-working");
    pub const NETWORK_WRONG_PASSWORD: Tr = Tr("cr-network-wrong-password");

    // « Apparence ».
    pub const THEME: Tr = Tr("cr-theme");
    pub const THEME_HELP: Tr = Tr("cr-theme-help");
    pub const DARK: Tr = Tr("cr-dark");
    pub const LIGHT: Tr = Tr("cr-light");
    pub const AUTO: Tr = Tr("cr-auto");
    pub const LIGHT_FROM: Tr = Tr("cr-light-from");
    pub const LIGHT_FROM_HELP: Tr = Tr("cr-light-from-help");
    pub const DARK_FROM: Tr = Tr("cr-dark-from");
    pub const DARK_FROM_HELP: Tr = Tr("cr-dark-from-help");
    pub const WALLPAPER: Tr = Tr("cr-wallpaper");
    pub const FOLLOW_THEME: Tr = Tr("cr-follow-theme");
    pub const FOLLOW_THEME_HELP: Tr = Tr("cr-follow-theme-help");
    pub const OWN_IMAGE: Tr = Tr("cr-own-image");
    pub const OWN_IMAGE_HELP: Tr = Tr("cr-own-image-help");
    pub const NO_WALLPAPER: Tr = Tr("cr-no-wallpaper");
    pub const DOCK: Tr = Tr("cr-dock");
    pub const DOCK_SIZE: Tr = Tr("cr-dock-size");
    pub const DOCK_SIZE_HELP: Tr = Tr("cr-dock-size-help");
    pub const MAGNIFICATION: Tr = Tr("cr-magnification");
    pub const MAGNIFICATION_HELP: Tr = Tr("cr-magnification-help");
    pub const MAGNIFICATION_FACTOR: Tr = Tr("cr-magnification-factor");
    pub const MAGNIFICATION_FACTOR_HELP: Tr = Tr("cr-magnification-factor-help");
    pub const AUTO_HIDE: Tr = Tr("cr-auto-hide");
    pub const AUTO_HIDE_HELP: Tr = Tr("cr-auto-hide-help");
    pub const HIDE_NEVER: Tr = Tr("cr-hide-never");
    pub const HIDE_SMART: Tr = Tr("cr-hide-smart");
    pub const HIDE_ALWAYS: Tr = Tr("cr-hide-always");
    pub const POSITION: Tr = Tr("cr-position");
    pub const POSITION_HELP: Tr = Tr("cr-position-help");
    pub const BOTTOM: Tr = Tr("cr-bottom");
    pub const LEFT: Tr = Tr("cr-left");
    pub const RIGHT: Tr = Tr("cr-right");
    pub const TOP: Tr = Tr("cr-top");

    // « Pavé tactile et souris ».
    pub const CLICKS: Tr = Tr("cr-clicks");
    pub const RIGHT_CLICK: Tr = Tr("cr-right-click");
    pub const RIGHT_CLICK_HELP: Tr = Tr("cr-right-click-help");
    pub const TWO_FINGERS: Tr = Tr("cr-two-fingers");
    pub const CORNER: Tr = Tr("cr-corner");
    pub const TAP_TO_CLICK: Tr = Tr("cr-tap-to-click");
    pub const TAP_TO_CLICK_HELP: Tr = Tr("cr-tap-to-click-help");
    pub const SCROLL_AND_SPEED: Tr = Tr("cr-scroll-and-speed");
    pub const NATURAL_SCROLL: Tr = Tr("cr-natural-scroll");
    pub const NATURAL_SCROLL_HELP: Tr = Tr("cr-natural-scroll-help");
    pub const SPEED: Tr = Tr("cr-speed");
    pub const SPEED_HELP: Tr = Tr("cr-speed-help");
    pub const TYPING: Tr = Tr("cr-typing");
    pub const TYPING_HELP: Tr = Tr("cr-typing-help");
    pub const POINTER: Tr = Tr("cr-pointer");
    pub const SHOW_CLICKS: Tr = Tr("cr-show-clicks");
    pub const SHOW_CLICKS_HELP: Tr = Tr("cr-show-clicks-help");
    pub const GESTURES: Tr = Tr("cr-gestures");
    pub const TAP_AND_DRAG: Tr = Tr("cr-tap-and-drag");
    pub const TAP_AND_DRAG_HELP: Tr = Tr("cr-tap-and-drag-help");
    pub const DRAG_LOCK: Tr = Tr("cr-drag-lock");
    pub const DRAG_LOCK_HELP: Tr = Tr("cr-drag-lock-help");
    pub const SWIPE_DOWN: Tr = Tr("cr-swipe-down");
    pub const SWIPE_DOWN_HELP: Tr = Tr("cr-swipe-down-help");
    pub const SWIPE_NOTHING: Tr = Tr("cr-swipe-nothing");
    pub const SWIPE_MINIMIZE: Tr = Tr("cr-swipe-minimize");
    /// The gestures that do not change: the fingers, what they do.
    pub const FIXED_GESTURES: [(Tr, Tr); 3] = [
        (
            Tr("cr-fixed-gestures-0-keys"),
            Tr("cr-fixed-gestures-0-action"),
        ),
        (
            Tr("cr-fixed-gestures-1-keys"),
            Tr("cr-fixed-gestures-1-action"),
        ),
        (
            Tr("cr-fixed-gestures-2-keys"),
            Tr("cr-fixed-gestures-2-action"),
        ),
    ];

    // « Clavier ».
    pub const TYPING_CARD: Tr = Tr("cr-typing-card");
    pub const LAYOUT: Tr = Tr("cr-layout");
    pub const LAYOUT_HELP: Tr = Tr("cr-layout-help");
    pub const SYSTEM_LAYOUT: Tr = Tr("cr-system-layout");
    pub const OTHER_LAYOUT: Tr = Tr("cr-other-layout");
    pub const REPEAT_DELAY: Tr = Tr("cr-repeat-delay");
    pub const REPEAT_DELAY_HELP: Tr = Tr("cr-repeat-delay-help");
    pub const REPEAT_RATE: Tr = Tr("cr-repeat-rate");
    pub const REPEAT_RATE_HELP: Tr = Tr("cr-repeat-rate-help");
    pub const TRY_KEYS: Tr = Tr("cr-try-keys");
    pub const TRY_KEYS_HELP: Tr = Tr("cr-try-keys-help");
    pub const TRY_KEYS_PLACEHOLDER: Tr = Tr("cr-try-keys-placeholder");
    pub const SHORTCUTS: Tr = Tr("cr-shortcuts");
    pub const SHORTCUTS_HELP: Tr = Tr("cr-shortcuts-help");

    /// The shortcuts of the desktop, as the compositor takes them: the keys, what they do.
    pub const SHORTCUT_LIST: [(Tr, Tr); 16] = [
        (
            Tr("cr-shortcut-list-0-keys"),
            Tr("cr-shortcut-list-0-action"),
        ),
        (
            Tr("cr-shortcut-list-1-keys"),
            Tr("cr-shortcut-list-1-action"),
        ),
        (
            Tr("cr-shortcut-list-2-keys"),
            Tr("cr-shortcut-list-2-action"),
        ),
        (
            Tr("cr-shortcut-list-3-keys"),
            Tr("cr-shortcut-list-3-action"),
        ),
        (
            Tr("cr-shortcut-list-4-keys"),
            Tr("cr-shortcut-list-4-action"),
        ),
        (
            Tr("cr-shortcut-list-5-keys"),
            Tr("cr-shortcut-list-5-action"),
        ),
        (
            Tr("cr-shortcut-list-6-keys"),
            Tr("cr-shortcut-list-6-action"),
        ),
        (
            Tr("cr-shortcut-list-7-keys"),
            Tr("cr-shortcut-list-7-action"),
        ),
        (
            Tr("cr-shortcut-list-8-keys"),
            Tr("cr-shortcut-list-8-action"),
        ),
        (
            Tr("cr-shortcut-list-9-keys"),
            Tr("cr-shortcut-list-9-action"),
        ),
        (
            Tr("cr-shortcut-list-10-keys"),
            Tr("cr-shortcut-list-10-action"),
        ),
        (
            Tr("cr-shortcut-list-11-keys"),
            Tr("cr-shortcut-list-11-action"),
        ),
        (
            Tr("cr-shortcut-list-12-keys"),
            Tr("cr-shortcut-list-12-action"),
        ),
        (
            Tr("cr-shortcut-list-13-keys"),
            Tr("cr-shortcut-list-13-action"),
        ),
        (
            Tr("cr-shortcut-list-14-keys"),
            Tr("cr-shortcut-list-14-action"),
        ),
        (
            Tr("cr-shortcut-list-15-keys"),
            Tr("cr-shortcut-list-15-action"),
        ),
    ];

    /// A delay in milliseconds, a rate in repeats per second, as the sliders say them.
    pub fn milliseconds(count: u32) -> String {
        crate::t!("cr-milliseconds", count = count)
    }

    pub fn per_second(count: u32) -> String {
        crate::t!("cr-per-second", count = count)
    }

    // « Son ».
    pub const OUTPUT: Tr = Tr("cr-output");
    pub const OUTPUT_DEVICE: Tr = Tr("cr-output-device");
    pub const OUTPUT_DEVICE_HELP: Tr = Tr("cr-output-device-help");
    pub const OUTPUT_VOLUME: Tr = Tr("cr-output-volume");
    pub const INPUT: Tr = Tr("cr-input");
    pub const INPUT_DEVICE: Tr = Tr("cr-input-device");
    pub const INPUT_DEVICE_HELP: Tr = Tr("cr-input-device-help");
    pub const INPUT_VOLUME: Tr = Tr("cr-input-volume");
    pub const VOLUME_HELP: Tr = Tr("cr-volume-help");
    pub const NO_DEVICE: Tr = Tr("cr-no-device");
    pub const SOUND_UNAVAILABLE: Tr = Tr("cr-sound-unavailable");
    pub const SOUND_LOADING: Tr = Tr("cr-sound-loading");

    // « Verrouillage ».
    pub const AUTO_LOCK: Tr = Tr("cr-auto-lock");
    pub const LOCK_AFTER: Tr = Tr("cr-lock-after");
    pub const LOCK_AFTER_HELP: Tr = Tr("cr-lock-after-help");
    pub const NEVER: Tr = Tr("cr-never");
    pub const ONE_HOUR: Tr = Tr("cr-one-hour");
    pub const LOCK_WARNING: Tr = Tr("cr-lock-warning");
    pub const LOCK_WARNING_HELP: Tr = Tr("cr-lock-warning-help");
    pub const NO_WARNING: Tr = Tr("cr-no-warning");

    // « Dock » (lot D-26l): its settings were on « Apparence »; those of the stack take the
    // names of its own menu (`dock::text`).
    pub const DOCK_ABOUT: Tr = Tr("cr-dock-about");
    pub const IN_THE_DOCK: Tr = Tr("cr-in-the-dock");
    pub const DOCK_SHERLOCK_HELP: Tr = Tr("cr-dock-sherlock-help");
    pub const STACK_SHOWN_HELP: Tr = Tr("cr-stack-shown-help");
    pub const DOWNLOADS_STACK: Tr = Tr("cr-downloads-stack");
    pub const STACK_VIEW_HELP: Tr = Tr("cr-stack-view-help");
    pub const STACK_DISPLAY_HELP: Tr = Tr("cr-stack-display-help");
    pub const STACK_SORT_HELP: Tr = Tr("cr-stack-sort-help");
    pub const STACK_WORDS: Tr = Tr("cr-stack-words");
    // « Énergie » (lot D-32).
    pub const ENERGY: Tr = Tr("cr-energy");
    pub const ENERGY_ABOUT: Tr = Tr("cr-energy-about");
    pub const ENERGY_LOADING: Tr = Tr("cr-energy-loading");
    pub const BATTERY_CARD: Tr = Tr("cr-battery-card");
    pub const BATTERY_LEVEL: Tr = Tr("cr-battery-level");
    pub const BATTERY_CHARGING: Tr = Tr("cr-battery-charging");
    pub const BATTERY_DISCHARGING: Tr = Tr("cr-battery-discharging");
    pub const BATTERY_FULL: Tr = Tr("cr-battery-full");
    pub const BATTERY_IDLE: Tr = Tr("cr-battery-idle");
    pub const BATTERY_HEALTH: Tr = Tr("cr-battery-health");
    pub const BATTERY_HEALTH_HELP: Tr = Tr("cr-battery-health-help");
    pub const CHARGE_LIMIT: Tr = Tr("cr-charge-limit");
    pub const CHARGE_LIMIT_HELP: Tr = Tr("cr-charge-limit-help");
    pub const CHARGE_LIMIT_REFUSED: Tr = Tr("cr-charge-limit-refused");
    pub const CHARGE_LIMIT_60: Tr = Tr("cr-charge-limit-60");
    pub const CHARGE_LIMIT_80: Tr = Tr("cr-charge-limit-80");
    pub const CHARGE_LIMIT_100: Tr = Tr("cr-charge-limit-100");
    pub const CHARGE_LIMIT_WORDS: Tr = Tr("cr-charge-limit-words");
    pub const SCREEN_CARD: Tr = Tr("cr-screen-card");
    pub const BRIGHTNESS: Tr = Tr("cr-brightness");
    pub const BRIGHTNESS_HELP: Tr = Tr("cr-brightness-help");
    pub const BRIGHTNESS_REFUSED: Tr = Tr("cr-brightness-refused");
    pub const SCREEN_OFF: Tr = Tr("cr-screen-off");
    pub const SCREEN_OFF_HELP: Tr = Tr("cr-screen-off-help");
    pub const PROFILE_CARD: Tr = Tr("cr-profile-card");
    pub const POWER_PROFILE: Tr = Tr("cr-power-profile");
    pub const POWER_PROFILE_HELP: Tr = Tr("cr-power-profile-help");
    pub const PROFILE_SAVER: Tr = Tr("cr-profile-saver");
    pub const PROFILE_BALANCED: Tr = Tr("cr-profile-balanced");
    pub const PROFILE_PERFORMANCE: Tr = Tr("cr-profile-performance");
    pub const PROFILE_ABSENT: Tr = Tr("cr-profile-absent");
    pub const PROFILE_REFUSED: Tr = Tr("cr-profile-refused");
    pub const BATTERY_WORDS: Tr = Tr("cr-battery-words");
    pub const BRIGHTNESS_WORDS: Tr = Tr("cr-brightness-words");
    pub const SCREEN_OFF_WORDS: Tr = Tr("cr-screen-off-words");
    pub const PROFILE_WORDS: Tr = Tr("cr-profile-words");

    /// The help under a charge limit another tool set, between the ones offered.
    pub fn charge_limit_other(limit: u8) -> String {
        crate::t!("cr-charge-limit-other", limit = limit)
    }

    // « Éclairage du clavier » (lot H-10).
    pub const KEYLIGHT: Tr = Tr("cr-keylight");
    pub const KEYLIGHT_ABOUT: Tr = Tr("cr-keylight-about");
    pub const KEYLIGHT_NONE: Tr = Tr("cr-keylight-none");
    pub const KEYLIGHT_COLOUR_CARD: Tr = Tr("cr-keylight-colour-card");
    pub const KEYLIGHT_COLOUR: Tr = Tr("cr-keylight-colour");
    pub const KEYLIGHT_COLOUR_HELP: Tr = Tr("cr-keylight-colour-help");
    pub const KEYLIGHT_HUE: Tr = Tr("cr-keylight-hue");
    pub const KEYLIGHT_EFFECT: Tr = Tr("cr-keylight-effect");
    pub const KEYLIGHT_EFFECT_HELP: Tr = Tr("cr-keylight-effect-help");
    pub const KEYLIGHT_BRIGHTNESS: Tr = Tr("cr-keylight-brightness");
    pub const KEYLIGHT_BRIGHTNESS_HELP: Tr = Tr("cr-keylight-brightness-help");
    pub const KEYLIGHT_REFUSED: Tr = Tr("cr-keylight-refused");
    pub const KEYLIGHT_LAPTOP: Tr = Tr("cr-keylight-laptop");
    pub const KEYLIGHT_OFF: Tr = Tr("cr-keylight-off");
    pub const KEYLIGHT_LOW: Tr = Tr("cr-keylight-low");
    pub const KEYLIGHT_MEDIUM: Tr = Tr("cr-keylight-medium");
    pub const KEYLIGHT_HIGH: Tr = Tr("cr-keylight-high");
    pub const KEYLIGHT_STATIC: Tr = Tr("cr-keylight-static");
    pub const KEYLIGHT_BREATHE: Tr = Tr("cr-keylight-breathe");
    pub const KEYLIGHT_RAINBOW_CYCLE: Tr = Tr("cr-keylight-rainbow-cycle");
    pub const KEYLIGHT_RAINBOW_WAVE: Tr = Tr("cr-keylight-rainbow-wave");
    pub const KEYLIGHT_PULSE: Tr = Tr("cr-keylight-pulse");
    pub const KEYLIGHT_DIRECT: Tr = Tr("cr-keylight-direct");
    pub const KEYLIGHT_FLASHING: Tr = Tr("cr-keylight-flashing");
    pub const KEYLIGHT_WAVE: Tr = Tr("cr-keylight-wave");
    pub const KEYLIGHT_REACTIVE: Tr = Tr("cr-keylight-reactive");
    pub const KEYLIGHT_RANDOM: Tr = Tr("cr-keylight-random");
    pub const KEYLIGHT_CUSTOM: Tr = Tr("cr-keylight-custom");
    pub const KEYLIGHT_WORDS: Tr = Tr("cr-keylight-words");

    /// The health of the battery, with its charge cycles.
    pub fn battery_cycles(count: u32) -> String {
        crate::t!("cr-battery-cycles", count = count)
    }

    // « À propos » (lot D-26e).
    pub const ABOUT: Tr = Tr("cr-about");
    pub const ABOUT_ABOUT: Tr = Tr("cr-about-about");
    pub const ABOUT_LOADING: Tr = Tr("cr-about-loading");
    pub const VERSION: Tr = Tr("cr-version");
    pub const VERSION_HELP: Tr = Tr("cr-version-help");
    pub const BUILD: Tr = Tr("cr-build");
    pub const BUILD_HELP: Tr = Tr("cr-build-help");
    pub const KERNEL: Tr = Tr("cr-kernel");
    pub const KERNEL_HELP: Tr = Tr("cr-kernel-help");
    pub const RELEASE_NOTES: Tr = Tr("cr-release-notes");
    pub const RELEASE_NOTES_HELP: Tr = Tr("cr-release-notes-help");
    pub const OPEN: Tr = Tr("cr-open");
    pub const THIS_COMPUTER: Tr = Tr("cr-this-computer");
    pub const MACHINE: Tr = Tr("cr-machine");
    pub const MACHINE_HELP: Tr = Tr("cr-machine-help");
    pub const PROCESSOR: Tr = Tr("cr-processor");
    pub const MEMORY_SIZE: Tr = Tr("cr-memory-size");
    pub const MEMORY_SIZE_HELP: Tr = Tr("cr-memory-size-help");
    pub const GRAPHICS: Tr = Tr("cr-graphics");
    pub const GRAPHICS_HELP: Tr = Tr("cr-graphics-help");
    pub const DISK: Tr = Tr("cr-disk");
    pub const VERSION_WORDS: Tr = Tr("cr-version-words");
    pub const MACHINE_WORDS: Tr = Tr("cr-machine-words");

    /// « Nom de code : Lisbon. »
    pub fn codename(name: &str) -> String {
        crate::t!("cr-codename", name = name)
    }

    /// « 16 cœurs logiques. »
    pub fn cores(count: usize) -> String {
        crate::t!("cr-cores", count = count)
    }

    /// « 16 Go »: memory, in GiB.
    pub fn gigabytes(count: u64) -> String {
        crate::t!("cr-gigabytes", count = count)
    }

    /// « 230 Go libres. »
    pub fn free_room(size: &str) -> String {
        crate::t!("cr-free-room", size = size)
    }

    /// « 15 s ».
    pub fn seconds(n: u32) -> String {
        crate::t!("cr-seconds", count = n)
    }

    // « Presse-papiers ».
    pub const CLIPBOARD_HISTORY_CARD: Tr = Tr("cr-clipboard-history-card");
    pub const CLIPBOARD_HISTORY: Tr = Tr("cr-clipboard-history");
    pub const CLIPBOARD_HISTORY_HELP: Tr = Tr("cr-clipboard-history-help");
    pub const CLIPBOARD_KEEP: Tr = Tr("cr-clipboard-keep");
    pub const CLIPBOARD_KEEP_HELP: Tr = Tr("cr-clipboard-keep-help");
    // Accessibility (lot D-26p).
    pub const DISPLAY_CARD: Tr = Tr("cr-display-card");
    pub const REDUCE_MOTION: Tr = Tr("cr-reduce-motion");
    pub const REDUCE_MOTION_HELP: Tr = Tr("cr-reduce-motion-help");
    pub const REDUCE_TRANSPARENCY: Tr = Tr("cr-reduce-transparency");
    pub const REDUCE_TRANSPARENCY_HELP: Tr = Tr("cr-reduce-transparency-help");
    pub const INCREASE_CONTRAST: Tr = Tr("cr-increase-contrast");
    pub const INCREASE_CONTRAST_HELP: Tr = Tr("cr-increase-contrast-help");
    pub const EFFECTS: Tr = Tr("cr-effects");
    pub const EFFECTS_HELP: Tr = Tr("cr-effects-help");
    pub const EFFECTS_FULL: Tr = Tr("cr-effects-full");
    pub const EFFECTS_REDUCED: Tr = Tr("cr-effects-reduced");
    pub const EFFECTS_NONE: Tr = Tr("cr-effects-none");

    /// A delay before the lock: « 1 minute », « 5 minutes ».
    pub fn minutes(count: u32) -> String {
        crate::t!("cr-minutes", count = count)
    }

    // « Applications par défaut ».
    pub const APPS_FOR_LINKS: Tr = Tr("cr-apps-for-links");
    pub const APPS_FOR_WORK: Tr = Tr("cr-apps-for-work");
    pub const APPS_FOR_MEDIA: Tr = Tr("cr-apps-for-media");
    pub const BROWSER: Tr = Tr("cr-browser");
    pub const BROWSER_HELP: Tr = Tr("cr-browser-help");
    pub const MAIL: Tr = Tr("cr-mail");
    pub const MAIL_HELP: Tr = Tr("cr-mail-help");
    pub const EDITOR: Tr = Tr("cr-editor");
    pub const EDITOR_HELP: Tr = Tr("cr-editor-help");
    pub const TERMINAL: Tr = Tr("cr-terminal");
    pub const TERMINAL_HELP: Tr = Tr("cr-terminal-help");
    pub const FILES: Tr = Tr("cr-files");
    pub const FILES_HELP: Tr = Tr("cr-files-help");
    pub const IMAGES: Tr = Tr("cr-images");
    pub const IMAGES_HELP: Tr = Tr("cr-images-help");
    pub const VIDEO: Tr = Tr("cr-video");
    pub const VIDEO_HELP: Tr = Tr("cr-video-help");
    pub const MUSIC: Tr = Tr("cr-music");
    pub const MUSIC_HELP: Tr = Tr("cr-music-help");
    pub const NO_APP: Tr = Tr("cr-no-app");
    pub const APPS_LOADING: Tr = Tr("cr-apps-loading");

    // « Langue et région » (lot I-07).
    pub const LANGUAGE_PAGE: Tr = Tr("cr-language-page");
    pub const LANGUAGE_PAGE_ABOUT: Tr = Tr("cr-language-page-about");
    pub const LANGUAGE_CARD: Tr = Tr("cr-language-card");
    pub const INTERFACE_LANGUAGE: Tr = Tr("cr-interface-language");
    pub const INTERFACE_LANGUAGE_HELP: Tr = Tr("cr-interface-language-help");
    pub const SYSTEM_DEFAULT: Tr = Tr("cr-system-default");
    pub const FORMATS_CARD: Tr = Tr("cr-formats-card");
    pub const REGION: Tr = Tr("cr-region");
    pub const REGION_HELP: Tr = Tr("cr-region-help");
    pub const KEYBOARDS_CARD: Tr = Tr("cr-keyboards-card");
    pub const KEYBOARDS: Tr = Tr("cr-keyboards");
    pub const KEYBOARDS_HELP: Tr = Tr("cr-keyboards-help");
    pub const ADD_KEYBOARD: Tr = Tr("cr-add-keyboard");
    pub const MOVE_UP: Tr = Tr("cr-move-up");
    pub const MOVE_DOWN: Tr = Tr("cr-move-down");
    pub const REMOVE: Tr = Tr("cr-remove");
    pub const TIME_ZONE_CARD: Tr = Tr("cr-time-zone-card");
    pub const TIME_ZONE: Tr = Tr("cr-time-zone");
    pub const TIME_ZONE_HELP: Tr = Tr("cr-time-zone-help");
    pub const TIME_ZONE_REFUSED: Tr = Tr("cr-time-zone-refused");
    pub const LANGUAGE_WORDS: Tr = Tr("cr-language-words");
    pub const REGION_WORDS: Tr = Tr("cr-region-words");
    pub const KEYBOARDS_WORDS: Tr = Tr("cr-keyboards-words");
    pub const TIME_ZONE_WORDS: Tr = Tr("cr-time-zone-words");

    pub const ZONE_SEARCH: Tr = Tr("cr-zone-search");

    /// A time zone as the page shows it: « Paris · France (UTC+1) », the city and the country
    /// in the interface's language, the offset of now; `UTC` alone.
    pub fn zone_label(zone: &str, country: Option<&str>, offset: Option<i32>) -> String {
        let city = crate::i18n::city_name(zone);
        let offset = offset.map(utc_offset);
        match (country, offset) {
            (Some(code), Some(offset)) => crate::t!(
                "cr-zone-label",
                city = city,
                country = crate::i18n::country_name(code),
                offset = offset
            ),
            (Some(code), None) => crate::t!(
                "cr-zone-label-no-offset",
                city = city,
                country = crate::i18n::country_name(code)
            ),
            (None, _) => city,
        }
    }

    /// An offset from UTC in seconds, as « UTC+1 », « UTC+5:30 », « UTC−3 », « UTC ».
    pub fn utc_offset(seconds: i32) -> String {
        if seconds == 0 {
            return crate::t!("cr-utc");
        }
        let sign = if seconds < 0 { "\u{2212}" } else { "+" };
        let minutes = seconds.unsigned_abs() / 60;
        let hours = (minutes / 60).to_string();
        match minutes % 60 {
            0 => crate::t!("cr-utc-offset", sign = sign, hours = hours),
            m => crate::t!(
                "cr-utc-offset-minutes",
                sign = sign,
                hours = hours,
                minutes = format!("{m:02}")
            ),
        }
    }

    /// What the region's formats look like: « 18:02 · 1 234,5 ».
    pub fn region_example(time: &str, number: &str) -> String {
        crate::t!("cr-region-example", time = time, number = number)
    }

    // The search: names of the dock settings out of their card, and the other words each
    // setting is found by.
    pub const DOCK_SIZE_SEARCH: Tr = Tr("cr-dock-size-search");
    pub const MAGNIFICATION_SEARCH: Tr = Tr("cr-magnification-search");
    pub const AUTO_HIDE_SEARCH: Tr = Tr("cr-auto-hide-search");
    pub const POSITION_SEARCH: Tr = Tr("cr-position-search");
    pub const DISPLAY_WORDS: Tr = Tr("cr-display-words");
    pub const GRAPHICS_WORDS: Tr = Tr("cr-graphics-words");
    pub const NETWORK_WORDS: Tr = Tr("cr-network-words");
    pub const THEME_WORDS: Tr = Tr("cr-theme-words");
    pub const HOURS_WORDS: Tr = Tr("cr-hours-words");
    pub const WALLPAPER_WORDS: Tr = Tr("cr-wallpaper-words");
    pub const DOCK_WORDS: Tr = Tr("cr-dock-words");
    pub const CLICK_WORDS: Tr = Tr("cr-click-words");
    pub const SCROLL_WORDS: Tr = Tr("cr-scroll-words");
    pub const POINTER_WORDS: Tr = Tr("cr-pointer-words");
    pub const TOUCHPAD_WORDS: Tr = Tr("cr-touchpad-words");
    pub const SOUND_WORDS: Tr = Tr("cr-sound-words");
    pub const MICROPHONE_WORDS: Tr = Tr("cr-microphone-words");
    pub const LOCK_WORDS: Tr = Tr("cr-lock-words");
    pub const KEYBOARD_WORDS: Tr = Tr("cr-keyboard-words");
    pub const REPEAT_WORDS: Tr = Tr("cr-repeat-words");
    pub const SHORTCUT_WORDS: Tr = Tr("cr-shortcut-words");
    pub const GESTURE_WORDS: Tr = Tr("cr-gesture-words");
    pub const CLIPBOARD_WORDS: Tr = Tr("cr-clipboard-words");
    pub const MOTION_WORDS: Tr = Tr("cr-motion-words");
    pub const TRANSPARENCY_WORDS: Tr = Tr("cr-transparency-words");
    pub const CONTRAST_WORDS: Tr = Tr("cr-contrast-words");
    pub const EFFECTS_WORDS: Tr = Tr("cr-effects-words");
    pub const APPS_WORDS: Tr = Tr("cr-apps-words");

    // « Sécurité » (ADR 0059).
    pub const SECURITY: Tr = Tr("cr-security");
    pub const SECURITY_ABOUT: Tr = Tr("cr-security-about");
    pub const SECURITY_LOADING: Tr = Tr("cr-security-loading");
    pub const SECURE_BOOT_CARD: Tr = Tr("cr-secure-boot-card");
    pub const SECURE_BOOT: Tr = Tr("cr-secure-boot");
    pub const SECURE_BOOT_OURS: Tr = Tr("cr-secure-boot-ours");
    pub const SECURE_BOOT_OURS_HELP: Tr = Tr("cr-secure-boot-ours-help");
    pub const SECURE_BOOT_OTHERS: Tr = Tr("cr-secure-boot-others");
    pub const SECURE_BOOT_OFF: Tr = Tr("cr-secure-boot-off");
    pub const SECURE_BOOT_SETUP_MODE_HELP: Tr = Tr("cr-secure-boot-setup-mode-help");
    pub const SECURE_BOOT_READY_HELP: Tr = Tr("cr-secure-boot-ready-help");
    pub const SECURE_BOOT_CONFIRM_HELP: Tr = Tr("cr-secure-boot-confirm-help");
    pub const SECURE_BOOT_TURN_ON_HELP: Tr = Tr("cr-secure-boot-turn-on-help");
    pub const SECURE_BOOT_UNSUPPORTED: Tr = Tr("cr-secure-boot-unsupported");
    pub const SECURE_BOOT_UNSUPPORTED_HELP: Tr = Tr("cr-secure-boot-unsupported-help");
    pub const OPEN_FIRMWARE: Tr = Tr("cr-open-firmware");
    pub const TURN_ON: Tr = Tr("cr-turn-on");
    pub const CONFIRM_SECURE_BOOT: Tr = Tr("cr-confirm-secure-boot");
    pub const TPM_CARD: Tr = Tr("cr-tpm-card");
    pub const TPM_UNLOCK: Tr = Tr("cr-tpm-unlock");
    pub const TPM_SEALED: Tr = Tr("cr-tpm-sealed");
    pub const TPM_SEALED_HELP: Tr = Tr("cr-tpm-sealed-help");
    pub const TPM_PASSWORD_ASKED: Tr = Tr("cr-tpm-password-asked");
    pub const TPM_READY_HELP: Tr = Tr("cr-tpm-ready-help");
    pub const TPM_NEEDS_SECURE_BOOT_HELP: Tr = Tr("cr-tpm-needs-secure-boot-help");
    pub const TPM_NO_CHIP_HELP: Tr = Tr("cr-tpm-no-chip-help");
    pub const DISK_PASSWORD: Tr = Tr("cr-disk-password");
    pub const UNLOCK_WITH_TPM: Tr = Tr("cr-unlock-with-tpm");
    pub const RECOVERY_KEY_HELP: Tr = Tr("cr-recovery-key-help");
    pub const SECURITY_RUNNING: Tr = Tr("cr-security-running");
    pub const SECURE_BOOT_DONE: Tr = Tr("cr-secure-boot-done");
    pub const TPM_DONE: Tr = Tr("cr-tpm-done");
    pub const TPM_REMOVED: Tr = Tr("cr-tpm-removed");
    pub const SECURITY_REFUSED: Tr = Tr("cr-security-refused");
    pub const SECURITY_FAILED: Tr = Tr("cr-security-failed");
    pub const TPM_FAILED: Tr = Tr("cr-tpm-failed");
    pub const SECURITY_WORDS_BOOT: Tr = Tr("cr-secure-boot-words");
    pub const TPM_WORDS: Tr = Tr("cr-tpm-words");

    // « Recommandations » (lot D-60).
    pub const RECOMMENDATIONS: Tr = Tr("cr-recommendations");
    pub const RECOMMENDATIONS_ABOUT: Tr = Tr("cr-recommendations-about");
    pub const RECO_REFRESH: Tr = Tr("cr-reco-refresh");
    pub const RECO_CHECKING: Tr = Tr("cr-reco-checking");
    pub const RECO_ALL_GOOD: Tr = Tr("cr-reco-all-good");
    pub const RECO_OK: Tr = Tr("cr-reco-status-ok");
    pub const RECO_TODO: Tr = Tr("cr-reco-status-todo");
    pub const RECO_ATTENTION: Tr = Tr("cr-reco-status-attention");
    pub const RECO_WORKING: Tr = Tr("cr-reco-working");
    pub const RECO_FAILED: Tr = Tr("cr-reco-failed");
    pub const RECO_NOTHING: Tr = Tr("cr-reco-nothing");
    pub const CHECK_UPDATES: Tr = Tr("cr-check-updates");
    pub const CHECK_BOOT: Tr = Tr("cr-check-boot");
    pub const CHECK_SNAPSHOT: Tr = Tr("cr-check-snapshot");
    pub const CHECK_DISK: Tr = Tr("cr-check-disk");
    pub const CHECK_BATTERY: Tr = Tr("cr-check-battery");
    pub const CHECK_DRIVERS: Tr = Tr("cr-check-drivers");
    pub const CHECK_SERVICES: Tr = Tr("cr-check-services");
    pub const CHECK_FLATHUB: Tr = Tr("cr-check-flathub");
    pub const CHECK_UPDATES_WORDS: Tr = Tr("cr-check-updates-words");
    pub const CHECK_BOOT_WORDS: Tr = Tr("cr-check-boot-words");
    pub const CHECK_SNAPSHOT_WORDS: Tr = Tr("cr-check-snapshot-words");
    pub const CHECK_DISK_WORDS: Tr = Tr("cr-check-disk-words");
    pub const CHECK_BATTERY_WORDS: Tr = Tr("cr-check-battery-words");
    pub const CHECK_DRIVERS_WORDS: Tr = Tr("cr-check-drivers-words");
    pub const CHECK_SERVICES_WORDS: Tr = Tr("cr-check-services-words");
    pub const CHECK_FLATHUB_WORDS: Tr = Tr("cr-check-flathub-words");
    pub const RECO_UPDATES_NEVER: Tr = Tr("cr-reco-updates-never");
    pub const RECO_UPDATES_FAILED: Tr = Tr("cr-reco-updates-failed");
    pub const RECO_UPDATES_OK: Tr = Tr("cr-reco-updates-ok");
    pub const RECO_UPDATES_RESTART: Tr = Tr("cr-reco-updates-restart");
    pub const RECO_BOOT_OFF: Tr = Tr("cr-reco-boot-off");
    pub const RECO_BOOT_TPM: Tr = Tr("cr-reco-boot-tpm");
    pub const RECO_BOOT_OK: Tr = Tr("cr-reco-boot-ok");
    pub const RECO_SNAPSHOT_NONE: Tr = Tr("cr-reco-snapshot-none");
    pub const RECO_BATTERY_GOOD: Tr = Tr("cr-reco-battery-good");
    pub const RECO_DRIVERS_OK: Tr = Tr("cr-reco-drivers-ok");
    pub const RECO_SERVICES_OK: Tr = Tr("cr-reco-services-ok");
    pub const RECO_FLATHUB_MISSING: Tr = Tr("cr-reco-flathub-missing");
    pub const RECO_FLATHUB_OK: Tr = Tr("cr-reco-flathub-ok");
    pub const RECO_OPEN_UPDATES: Tr = Tr("cr-reco-open-updates");
    pub const RECO_OPEN_SECURITY: Tr = Tr("cr-reco-open-security");
    pub const RECO_OPEN_DISK: Tr = Tr("cr-reco-open-disk");
    pub const RECO_OPEN_ENERGY: Tr = Tr("cr-reco-open-energy");
    pub const RECO_OPEN_DRIVERS: Tr = Tr("cr-reco-open-drivers");
    pub const RECO_SNAPSHOT_NOW: Tr = Tr("cr-reco-snapshot-now");
    pub const RECO_RESTART_SERVICES: Tr = Tr("cr-reco-restart-services");
    pub const RECO_ADD_FLATHUB: Tr = Tr("cr-reco-add-flathub");
    pub const RECO_LESS_THAN_GB: Tr = Tr("cr-reco-less-than-gb");

    /// « 3 points méritent ton attention. »
    pub fn reco_pending(count: usize) -> String {
        crate::t!("cr-reco-pending", count = count)
    }

    /// « 3 mises à jour attendent d'être installées. »
    pub fn reco_updates_available(count: u32) -> String {
        crate::t!("cr-reco-updates-available", count = count)
    }

    /// « 2 firmwares peuvent être mis à jour. »
    pub fn reco_updates_firmware(count: u32) -> String {
        crate::t!("cr-reco-updates-firmware", count = count)
    }

    /// « Le dernier point de retour date de 3 jours. »
    pub fn reco_snapshot_days(count: u32) -> String {
        crate::t!("cr-reco-snapshot-days", count = count)
    }

    /// « Il reste 230 Go sur le disque du système, soit 48 %. », in its three tones.
    pub fn reco_disk(tone: u8, free: &str, percent: u64) -> String {
        match tone {
            0 => crate::t!("cr-reco-disk", free = free, percent = percent),
            1 => crate::t!("cr-reco-disk-low", free = free, percent = percent),
            _ => crate::t!("cr-reco-disk-critical", free = free, percent = percent),
        }
    }

    /// « La batterie tient 92 % de sa capacité d'origine. », in its three tones.
    pub fn reco_battery(tone: u8, health: u8) -> String {
        match tone {
            0 => crate::t!("cr-reco-battery", health = health),
            1 => crate::t!("cr-reco-battery-worn", health = health),
            _ => crate::t!("cr-reco-battery-very-worn", health = health),
        }
    }

    /// « La charge s'arrête à 80 %. »
    pub fn reco_battery_limit(limit: u8) -> String {
        crate::t!("cr-reco-battery-limit", limit = limit)
    }

    /// « 2 pilotes conviennent à cet ordinateur : nvidia-open, … »
    pub fn reco_drivers(count: usize, names: &str) -> String {
        crate::t!("cr-reco-drivers", count = count, names = names)
    }

    /// « 2 services ont échoué : cups.service, … »
    pub fn reco_services(count: usize, names: &str) -> String {
        crate::t!("cr-reco-services", count = count, names = names)
    }

    // « Mises à jour » (lot D-26k).
    pub const UPDATES: Tr = Tr("cr-updates");
    pub const UPDATES_ABOUT: Tr = Tr("cr-updates-about");
    pub const UPDATES_LOADING: Tr = Tr("cr-updates-loading");
    pub const UPDATE_STATUS: Tr = Tr("cr-update-status");
    pub const UPDATE_NEVER_CHECKED: Tr = Tr("cr-update-never-checked");
    pub const UPDATE_NEVER_CHECKED_HELP: Tr = Tr("cr-update-never-checked-help");
    pub const UPDATE_NO_RELEASE: Tr = Tr("cr-update-no-release");
    pub const UPDATE_NO_RELEASE_HELP: Tr = Tr("cr-update-no-release-help");
    pub const UPDATE_UP_TO_DATE: Tr = Tr("cr-update-up-to-date");
    pub const UPDATE_UP_TO_DATE_HELP: Tr = Tr("cr-update-up-to-date-help");
    pub const UPDATE_MANUAL_HELP: Tr = Tr("cr-update-manual-help");
    pub const UPDATE_READY_HELP: Tr = Tr("cr-update-ready-help");
    pub const UPDATE_WAITING_BATTERY: Tr = Tr("cr-update-waiting-battery");
    pub const UPDATE_WAITING_GAME: Tr = Tr("cr-update-waiting-game");
    pub const UPDATE_WAITING_SCREEN: Tr = Tr("cr-update-waiting-screen");
    pub const UPDATE_HELD: Tr = Tr("cr-update-held");
    pub const UPDATE_HELD_HELP: Tr = Tr("cr-update-held-help");
    pub const UPDATE_RESTART: Tr = Tr("cr-update-restart");
    pub const UPDATE_RESTART_HELP: Tr = Tr("cr-update-restart-help");
    pub const UPDATE_PROBLEMS: Tr = Tr("cr-update-problems");
    pub const UPDATE_PROBLEMS_HELP: Tr = Tr("cr-update-problems-help");
    pub const UPDATE_ROLLED_BACK: Tr = Tr("cr-update-rolled-back");
    pub const UPDATE_ROLLED_BACK_HELP: Tr = Tr("cr-update-rolled-back-help");
    pub const UPDATE_ERROR: Tr = Tr("cr-update-error");
    pub const UPDATE_ERROR_HELP: Tr = Tr("cr-update-error-help");
    pub const UPDATE_CHECKING: Tr = Tr("cr-update-checking");
    pub const UPDATE_INSTALLING: Tr = Tr("cr-update-installing");
    pub const UPDATE_INSTALLING_HELP: Tr = Tr("cr-update-installing-help");
    pub const UPDATE_START_REFUSED: Tr = Tr("cr-update-start-refused");
    pub const HISTORY: Tr = Tr("cr-history");
    pub const HISTORY_EMPTY: Tr = Tr("cr-history-empty");
    pub const HISTORY_WORDS: Tr = Tr("cr-history-words");
    pub const COMING_CARD: Tr = Tr("cr-coming-card");
    pub const SECURITY_FIXES: Tr = Tr("cr-security-fixes");
    pub const SECURITY_BADGE: Tr = Tr("cr-security-badge");
    pub const SECURITY_WORDS: Tr = Tr("cr-security-words");
    pub const OUR_PACKAGES: Tr = Tr("cr-our-packages");
    pub const ARCH_PACKAGES: Tr = Tr("cr-arch-packages");
    pub const PACKAGES_WORDS: Tr = Tr("cr-packages-words");
    pub const FIRMWARE: Tr = Tr("cr-firmware");
    pub const COMING_FIRMWARE_HELP: Tr = Tr("cr-coming-firmware-help");
    pub const FIRMWARE_WORDS: Tr = Tr("cr-firmware-words");
    pub const DRIVERS: Tr = Tr("cr-drivers");
    pub const DRIVERS_HELP: Tr = Tr("cr-drivers-help");
    pub const DRIVERS_DONE: Tr = Tr("cr-drivers-done");
    pub const DRIVERS_UPDATE_FIRST: Tr = Tr("cr-drivers-update-first");
    pub const DRIVERS_WORDS: Tr = Tr("cr-drivers-words");
    pub const INSTALL: Tr = Tr("cr-install");
    pub const INSTALL_ELLIPSIS: Tr = Tr("cr-install-ellipsis");
    pub const CONFIRM_INSTALL: Tr = Tr("cr-confirm-install");
    pub const INSTALL_REFUSED: Tr = Tr("cr-install-refused");
    pub const INSTALL_FAILED: Tr = Tr("cr-install-failed");
    pub const FIRMWARE_CONFIRM_HELP: Tr = Tr("cr-firmware-confirm-help");
    pub const FIRMWARE_DONE: Tr = Tr("cr-firmware-done");
    pub const FLATPAK_APPS: Tr = Tr("cr-flatpak-apps");
    pub const FLATPAK_WORDS: Tr = Tr("cr-flatpak-words");
    pub const SEVERITY_CRITICAL: Tr = Tr("cr-severity-critical");
    pub const SEVERITY_HIGH: Tr = Tr("cr-severity-high");
    pub const SEVERITY_MEDIUM: Tr = Tr("cr-severity-medium");
    pub const SEVERITY_LOW: Tr = Tr("cr-severity-low");
    pub const SEVERITY_UNKNOWN: Tr = Tr("cr-severity-unknown");
    pub const STEP_CHECK: Tr = Tr("cr-step-check");
    pub const STEP_DOWNLOAD: Tr = Tr("cr-step-download");
    pub const STEP_SNAPSHOT: Tr = Tr("cr-step-snapshot");
    pub const STEP_INSTALL: Tr = Tr("cr-step-install");
    pub const STEP_MIGRATIONS: Tr = Tr("cr-step-migrations");
    pub const STEP_CHECKS: Tr = Tr("cr-step-checks");
    pub const STEP_APPLICATIONS: Tr = Tr("cr-step-applications");
    pub const CHECK_NOW: Tr = Tr("cr-check-now");
    pub const INSTALL_NOW: Tr = Tr("cr-install-now");
    pub const RESTART_NOW: Tr = Tr("cr-restart-now");
    pub const UPDATE_SETTINGS_CARD: Tr = Tr("cr-update-settings-card");
    pub const UPDATE_MODE: Tr = Tr("cr-update-mode");
    pub const UPDATE_MODE_AUTO: Tr = Tr("cr-update-mode-auto");
    pub const UPDATE_MODE_NOTIFY: Tr = Tr("cr-update-mode-notify");
    pub const UPDATE_MODE_NEVER: Tr = Tr("cr-update-mode-never");
    pub const UPDATE_MODE_AUTO_HELP: Tr = Tr("cr-update-mode-auto-help");
    pub const UPDATE_MODE_NOTIFY_HELP: Tr = Tr("cr-update-mode-notify-help");
    pub const UPDATE_MODE_NEVER_HELP: Tr = Tr("cr-update-mode-never-help");
    pub const UPDATE_TIME: Tr = Tr("cr-update-time");
    pub const UPDATE_TIME_HELP: Tr = Tr("cr-update-time-help");
    pub const UPDATE_BATTERY: Tr = Tr("cr-update-battery");
    pub const UPDATE_BATTERY_HELP: Tr = Tr("cr-update-battery-help");
    pub const UPDATE_QUIET: Tr = Tr("cr-update-quiet");
    pub const UPDATE_REFUSED: Tr = Tr("cr-update-refused");
    pub const UPDATE_FAILED: Tr = Tr("cr-update-failed");
    pub const BACK_CARD: Tr = Tr("cr-back-card");
    pub const SNAPSHOT: Tr = Tr("cr-snapshot");
    pub const SNAPSHOT_HELP: Tr = Tr("cr-snapshot-help");
    pub const UPDATES_WORDS: Tr = Tr("cr-updates-words");
    pub const UPDATE_SETTINGS_WORDS: Tr = Tr("cr-update-settings-words");
    pub const SNAPSHOT_WORDS: Tr = Tr("cr-snapshot-words");

    // « Utilisateurs » (lot D-26r).
    pub const USERS: Tr = Tr("cr-users");
    pub const USERS_ABOUT: Tr = Tr("cr-users-about");
    pub const USERS_LOADING: Tr = Tr("cr-users-loading");
    pub const USERS_UNAVAILABLE: Tr = Tr("cr-users-unavailable");
    pub const YOUR_ACCOUNT: Tr = Tr("cr-your-account");
    pub const ADMINISTRATOR: Tr = Tr("cr-administrator");
    pub const STANDARD: Tr = Tr("cr-standard");
    pub const FULL_NAME: Tr = Tr("cr-full-name");
    pub const FULL_NAME_HELP: Tr = Tr("cr-full-name-help");
    pub const FULL_NAME_INVALID: Tr = Tr("cr-full-name-invalid");
    pub const EDIT: Tr = Tr("cr-edit");
    pub const SAVE: Tr = Tr("cr-save");
    pub const PICTURE: Tr = Tr("cr-picture");
    pub const PICTURE_HELP: Tr = Tr("cr-picture-help");
    pub const CHOOSE_PICTURE: Tr = Tr("cr-choose-picture");
    pub const REMOVE_PICTURE: Tr = Tr("cr-remove-picture");
    pub const PICTURE_TITLE: Tr = Tr("cr-picture-title");
    pub const PICTURE_FAILED: Tr = Tr("cr-picture-failed");
    pub const PASSWORD_HELP: Tr = Tr("cr-password-help");
    pub const CHANGE_PASSWORD: Tr = Tr("cr-change-password");
    pub const CURRENT_PASSWORD: Tr = Tr("cr-current-password");
    pub const NEW_PASSWORD: Tr = Tr("cr-new-password");
    pub const PASSWORD_AGAIN: Tr = Tr("cr-password-again");
    pub const PASSWORDS_DIFFER: Tr = Tr("cr-passwords-differ");
    pub const WRONG_PASSWORD: Tr = Tr("cr-wrong-password");
    pub const PASSWORD_REJECTED: Tr = Tr("cr-password-rejected");
    pub const PASSWORD_CHANGED: Tr = Tr("cr-password-changed");
    pub const OTHER_ACCOUNTS: Tr = Tr("cr-other-accounts");
    pub const OTHER_ACCOUNTS_HELP: Tr = Tr("cr-other-accounts-help");
    pub const NO_OTHER_ACCOUNT: Tr = Tr("cr-no-other-account");
    pub const ADD_ACCOUNT: Tr = Tr("cr-add-account");
    pub const ADD_ACCOUNT_HELP: Tr = Tr("cr-add-account-help");
    pub const ADD_ELLIPSIS: Tr = Tr("cr-add-ellipsis");
    pub const ADD: Tr = Tr("cr-add");
    pub const LOGIN: Tr = Tr("cr-login");
    pub const LOGIN_HELP: Tr = Tr("cr-login-help");
    pub const LOGIN_INVALID: Tr = Tr("cr-login-invalid");
    pub const LOGIN_TAKEN: Tr = Tr("cr-login-taken");
    pub const MAKE_ADMIN: Tr = Tr("cr-make-admin");
    pub const MAKE_ADMIN_HELP: Tr = Tr("cr-make-admin-help");
    pub const SET_PASSWORD: Tr = Tr("cr-set-password");
    pub const REMOVE_ACCOUNT: Tr = Tr("cr-remove-account");
    pub const KEEP_HOME: Tr = Tr("cr-keep-home");
    pub const DELETE_HOME: Tr = Tr("cr-delete-home");
    pub const REMOVE_HELP: Tr = Tr("cr-remove-help");
    pub const CANNOT_REMOVE_SELF: Tr = Tr("cr-cannot-remove-self");
    pub const CANNOT_REMOVE_LAST_ADMIN: Tr = Tr("cr-cannot-remove-last-admin");
    pub const USERS_REFUSED: Tr = Tr("cr-users-refused");
    pub const USERS_FAILED: Tr = Tr("cr-users-failed");
    pub const USERS_WORDS: Tr = Tr("cr-users-words");
    pub const ACCOUNT_WORDS: Tr = Tr("cr-account-words");
    pub const PASSWORD_WORDS: Tr = Tr("cr-password-words");
    pub const PICTURE_WORDS: Tr = Tr("cr-picture-words");
    // An account's type (lot D-26u).
    pub const ACCOUNT_TYPE: Tr = Tr("cr-account-type");
    pub const ACCOUNT_TYPE_WORDS: Tr = Tr("cr-account-type-words");
    pub const LAST_ADMIN_SELF: Tr = Tr("cr-last-admin-self");
    pub const MAKE_STANDARD: Tr = Tr("cr-make-standard");
    pub const MAKE_ADMINISTRATOR: Tr = Tr("cr-make-administrator");
    pub const DEMOTE_QUESTION: Tr = Tr("cr-demote-question");
    pub const DEMOTE_HELP: Tr = Tr("cr-demote-help");
    pub const DEMOTE: Tr = Tr("cr-demote");

    /// « camille · Administrateur ».
    pub fn account_line(login: &str, admin: bool) -> String {
        let kind = match admin {
            true => ADMINISTRATOR.get(),
            false => STANDARD.get(),
        };
        crate::t!("cr-account-line", login = login, kind = kind)
    }

    /// « Retirer le compte de Camille Martin ? »
    pub fn remove_question(name: &str) -> String {
        crate::t!("cr-remove-question", name = name)
    }

    /// « Nouveau mot de passe de Camille Martin ».
    pub fn password_for(name: &str) -> String {
        crate::t!("cr-password-for", name = name)
    }

    /// « 3 mises à jour disponibles ».
    pub fn updates_available(count: u32) -> String {
        crate::t!("cr-update-available", count = count)
    }

    /// « Elles s'installent toutes seules à 03:00, ou maintenant si tu veux. »
    pub fn update_auto_help(minutes: u32) -> String {
        crate::t!("cr-update-auto-help", time = hour(minutes))
    }

    /// « 2 failles connues corrigées … ».
    pub fn coming_security_help(count: usize) -> String {
        crate::t!("cr-coming-security-help", count = count)
    }

    /// « 3 paquets de SherlockOS … ».
    pub fn coming_ours_help(count: usize) -> String {
        crate::t!("cr-coming-ours-help", count = count)
    }

    /// « 120 paquets d'Arch Linux … ».
    pub fn coming_arch_help(count: usize) -> String {
        crate::t!("cr-coming-arch-help", count = count)
    }

    /// « openssl : gravité critique (AVG-2847) ».
    pub fn advisory_line(package: &str, severity: &str, id: &str) -> String {
        crate::t!(
            "cr-advisory-line",
            package = package,
            severity = severity,
            id = id
        )
    }

    /// « openssl 3.4.0-1 → 3.4.1-1 ».
    pub fn package_line(name: &str, old: &str, new: &str) -> String {
        crate::t!("cr-package-line", name = name, old = old, new = new)
    }

    /// « 12 paquets mis à jour », « un ajouté », « 2 retirés ».
    pub fn history_upgraded(count: usize) -> String {
        crate::t!("cr-history-upgraded", count = count)
    }

    pub fn history_installed(count: usize) -> String {
        crate::t!("cr-history-installed", count = count)
    }

    pub fn history_removed(count: usize) -> String {
        crate::t!("cr-history-removed", count = count)
    }

    /// « 3 applications ont une nouvelle version … ».
    pub fn apps_help(count: usize) -> String {
        crate::t!("cr-flatpak-apps-help", count = count)
    }

    /// « et 12 autres ».
    pub fn more(count: usize) -> String {
        crate::t!("cr-more", count = count)
    }

    /// « Étape 3 sur 7 : point de retour ».
    pub fn update_step(number: usize, total: usize, step: &str) -> String {
        crate::t!(
            "cr-update-step",
            number = number,
            total = total,
            step = step
        )
    }

    /// « Dernière vérification : aujourd'hui, 03:00 ».
    pub fn last_check(when: &str) -> String {
        crate::t!("cr-update-last-check", when = when)
    }

    /// « Jamais pendant un jeu, … ni sur batterie sous 40 % … ».
    pub fn update_quiet_help(percent: u8) -> String {
        crate::t!("cr-update-quiet-help", percent = percent)
    }

    /// The number of a snapshot: « n° 42 ».
    pub fn snapshot_number(number: u32) -> String {
        crate::t!("cr-snapshot-number", number = number)
    }

    // « Barre » (lot D-26s): what the bar shows beside its icons, in `bar.conf`.
    pub const BAR: Tr = Tr("cr-bar");
    pub const BAR_ABOUT: Tr = Tr("cr-bar-about");
    pub const CLOCK_CARD: Tr = Tr("cr-clock-card");
    pub const BAR_DATE: Tr = Tr("cr-bar-date");
    pub const BAR_DATE_HELP: Tr = Tr("cr-bar-date-help");
    pub const BAR_SECONDS: Tr = Tr("cr-bar-seconds");
    pub const BAR_SECONDS_HELP: Tr = Tr("cr-bar-seconds-help");
    pub const BAR_PERCENT: Tr = Tr("cr-bar-percent");
    pub const BAR_PERCENT_HELP: Tr = Tr("cr-bar-percent-help");
    pub const BAR_NOTE: Tr = Tr("cr-bar-note");
    pub const BAR_WORDS: Tr = Tr("cr-bar-words");

    // « Conteneurs » (lot D-26s): Docker through its socket.
    pub const CONTAINERS: Tr = Tr("cr-containers");
    pub const CONTAINERS_ABOUT: Tr = Tr("cr-containers-about");
    pub const DOCKER_LOADING: Tr = Tr("cr-docker-loading");
    pub const DOCKER_SERVICE: Tr = Tr("cr-docker-service");
    pub const DOCKER_ABSENT: Tr = Tr("cr-docker-absent");
    pub const DOCKER_STOPPED: Tr = Tr("cr-docker-stopped");
    pub const DOCKER_DENIED: Tr = Tr("cr-docker-denied");
    pub const DOCKER_START_REFUSED: Tr = Tr("cr-docker-start-refused");
    pub const DOCKER_STATE_RUNNING: Tr = Tr("cr-docker-state-running");
    pub const DOCKER_STATE_ABSENT: Tr = Tr("cr-docker-state-absent");
    pub const DOCKER_STATE_STOPPED: Tr = Tr("cr-docker-state-stopped");
    pub const DOCKER_STATE_DENIED: Tr = Tr("cr-docker-state-denied");
    pub const START: Tr = Tr("cr-start");
    pub const STOP: Tr = Tr("cr-stop");
    pub const CONTAINER_LIST: Tr = Tr("cr-container-list");
    pub const CONTAINER_LIST_HELP: Tr = Tr("cr-container-list-help");
    pub const NO_CONTAINER: Tr = Tr("cr-no-container");
    pub const CONTAINER_RUNNING: Tr = Tr("cr-container-running");
    pub const CONTAINER_PAUSED: Tr = Tr("cr-container-paused");
    pub const CONTAINER_RESTARTING: Tr = Tr("cr-container-restarting");
    pub const CONTAINER_EXITED: Tr = Tr("cr-container-exited");
    pub const CONTAINER_CREATED: Tr = Tr("cr-container-created");
    pub const CONTAINER_OTHER: Tr = Tr("cr-container-other");
    pub const CONTAINER_FAILED: Tr = Tr("cr-container-failed");
    pub const DOCKER_DISK: Tr = Tr("cr-docker-disk");
    pub const DOCKER_DISK_LOADING: Tr = Tr("cr-docker-disk-loading");
    pub const DOCKER_DOCS: Tr = Tr("cr-docker-docs");
    pub const DOCKER_DOCS_HELP: Tr = Tr("cr-docker-docs-help");
    pub const CONTAINERS_WORDS: Tr = Tr("cr-containers-words");
    pub const DOCKER_DISK_WORDS: Tr = Tr("cr-docker-disk-words");

    // « Jeu et carte graphique » (lot D-26s): the cards, their drivers, NVIDIA's modules.
    pub const GRAPHICS_PAGE: Tr = Tr("cr-graphics-page");
    pub const GRAPHICS_PAGE_ABOUT: Tr = Tr("cr-graphics-page-about");
    pub const GPUS: Tr = Tr("cr-gpus");
    pub const GPUS_HELP: Tr = Tr("cr-gpus-help");
    pub const GPU_NO_DRIVER: Tr = Tr("cr-gpu-no-driver");
    pub const GPU_ASLEEP: Tr = Tr("cr-gpu-asleep");
    pub const GPU_AWAKE: Tr = Tr("cr-gpu-awake");
    pub const GPU_BUILTIN_SCREEN: Tr = Tr("cr-gpu-builtin-screen");
    pub const GPU_NO_SCREEN: Tr = Tr("cr-gpu-no-screen");
    pub const NVIDIA_DRIVER: Tr = Tr("cr-nvidia-driver");
    pub const NVIDIA_INSTALLED_HELP: Tr = Tr("cr-nvidia-installed-help");
    pub const NVIDIA_OFFERED_HELP: Tr = Tr("cr-nvidia-offered-help");
    pub const NVIDIA_OLD_HELP: Tr = Tr("cr-nvidia-old-help");
    pub const NVIDIA_FIRMWARE_HELP: Tr = Tr("cr-nvidia-firmware-help");
    pub const NVIDIA_UNKNOWN_HELP: Tr = Tr("cr-nvidia-unknown-help");
    pub const NVIDIA_NOT_INSTALLED: Tr = Tr("cr-nvidia-not-installed");
    pub const GPUS_WORDS: Tr = Tr("cr-gpus-words");
    pub const NVIDIA_WORDS: Tr = Tr("cr-nvidia-words");

    /// « Docker 29.1.0 est en marche. »
    pub fn docker_running(version: &str) -> String {
        crate::t!("cr-docker-running", version = version)
    }

    /// « 4,2 Go d'images, 120 Mo de conteneurs… » (lot D-26s).
    pub fn docker_disk_help(images: &str, containers: &str, volumes: &str, cache: &str) -> String {
        crate::t!(
            "cr-docker-disk-help",
            images = images,
            containers = containers,
            volumes = volumes,
            cache = cache
        )
    }

    /// « Pilote amdgpu ».
    pub fn gpu_driver(driver: &str) -> String {
        crate::t!("cr-gpu-driver", driver = driver)
    }

    // « Modules » (lot S-30e, ADR 0060): the modules added and removed through
    // `sherlockos-update module`; their names and what they bring are `crate::modules`'.
    pub const MODULES: Tr = Tr("cr-modules");
    pub const MODULES_ABOUT: Tr = Tr("cr-modules-about");
    pub const MODULES_LOADING: Tr = Tr("cr-modules-loading");
    pub const MODULES_UNAVAILABLE: Tr = Tr("cr-modules-unavailable");
    pub const MODULES_INTRO: Tr = Tr("cr-modules-intro");
    pub const MODULE_INSTALLED: Tr = Tr("cr-module-installed");
    pub const MODULE_SIZE_UNKNOWN: Tr = Tr("cr-module-size-unknown");
    pub const MODULE_ADD: Tr = Tr("cr-module-add");
    pub const MODULE_REMOVE: Tr = Tr("cr-module-remove");
    pub const MODULE_CONFIRM_ADD: Tr = Tr("cr-module-confirm-add");
    pub const MODULE_CONFIRM_REMOVE: Tr = Tr("cr-module-confirm-remove");
    pub const MODULE_PLANNING: Tr = Tr("cr-module-planning");
    pub const MODULE_PLAN_PASSWORD: Tr = Tr("cr-module-plan-password");
    pub const MODULE_PLAN_NOTHING: Tr = Tr("cr-module-plan-nothing");
    pub const MODULE_NO_CHECK: Tr = Tr("cr-module-no-check");
    pub const MODULE_REFUSED: Tr = Tr("cr-module-refused");
    pub const MODULE_REMOVING: Tr = Tr("cr-module-removing");
    pub const MODULE_STEP_CHECK: Tr = Tr("cr-module-step-check");
    pub const MODULE_STEP_DOWNLOAD: Tr = Tr("cr-module-step-download");
    pub const MODULE_STEP_INSTALL: Tr = Tr("cr-module-step-install");
    pub const MODULE_STEP_FLATHUB: Tr = Tr("cr-module-step-flathub");
    pub const MODULE_ADDED: Tr = Tr("cr-module-added");
    pub const MODULE_REMOVED: Tr = Tr("cr-module-removed");
    pub const MODULE_RELOGIN: Tr = Tr("cr-module-relogin");
    pub const MODULE_RESTART: Tr = Tr("cr-module-restart");
    pub const MODULE_FAILED_HELD: Tr = Tr("cr-module-failed-held");
    pub const MODULE_FAILED_NO_RELEASE: Tr = Tr("cr-module-failed-no-release");
    pub const MODULE_FAILED_DOWNLOAD: Tr = Tr("cr-module-failed-download");
    pub const MODULE_FAILED_SNAPSHOT: Tr = Tr("cr-module-failed-snapshot");
    pub const MODULE_FAILED_FLATHUB: Tr = Tr("cr-module-failed-flathub");
    pub const MODULE_OFFICE_WORDS: Tr = Tr("cr-module-office-words");
    pub const MODULE_WPS_WORDS: Tr = Tr("cr-module-wps-words");
    pub const MODULE_GAMING_WORDS: Tr = Tr("cr-module-gaming-words");
    pub const MODULE_DEVELOPMENT_WORDS: Tr = Tr("cr-module-development-words");
    pub const MODULE_CREATION_WORDS: Tr = Tr("cr-module-creation-words");

    /// « Environ 233 Mo à télécharger. »
    pub fn module_download(size: &str) -> String {
        crate::t!("cr-module-download", size = size)
    }

    /// « Installé, environ 847 Mo sur le disque. »
    pub fn module_on_disk(size: &str) -> String {
        crate::t!("cr-module-on-disk", size = size)
    }

    /// « 81 paquets ajoutés, 233 Mo à télécharger. »
    pub fn module_plan_add(count: usize, size: &str) -> String {
        crate::t!("cr-module-plan-add", count = count, size = size)
    }

    /// « Le système se met à jour en même temps : 12 paquets. »
    pub fn module_plan_updates(count: usize) -> String {
        crate::t!("cr-module-plan-updates", count = count)
    }

    /// « Le module Bureautique est ajouté d'abord. »
    pub fn module_plan_parent(module: &str) -> String {
        crate::t!("cr-module-plan-parent", module = module)
    }

    /// « Impossible de lister les changements du module Jeux. Réessaie dans un instant. »
    pub fn module_plan_failed(module: &str) -> String {
        crate::t!("cr-module-plan-failed", module = module)
    }

    /// « Impossible de préparer l'ajout de Jeux. La liste des paquets est obsolète. … »
    pub fn module_plan_stale(module: &str) -> String {
        crate::t!("cr-module-plan-stale", module = module)
    }

    pub fn module_plan_flathub(app: &str) -> String {
        crate::t!("cr-module-plan-flathub", app = app)
    }

    /// « 35 paquets retirés, 781 Mo libérés. »
    pub fn module_plan_remove(count: usize, size: &str) -> String {
        crate::t!("cr-module-plan-remove", count = count, size = size)
    }

    pub fn module_plan_start(units: &str) -> String {
        crate::t!("cr-module-plan-start", units = units)
    }

    pub fn module_plan_stop(units: &str) -> String {
        crate::t!("cr-module-plan-stop", units = units)
    }

    pub fn module_plan_kept(kept: &str) -> String {
        crate::t!("cr-module-plan-kept", kept = kept)
    }

    /// « Retrait impossible : sherlockos-module-office est requis par sherlockos-desktop. »
    pub fn module_required(package: &str, by: &str) -> String {
        crate::t!("cr-module-required", package = package, by = by)
    }

    /// « Ajout en cours. Étape 2 sur 3 : téléchargement. »
    pub fn module_adding(number: usize, total: usize, step: &str) -> String {
        crate::t!(
            "cr-module-adding",
            number = number,
            total = total,
            step = step
        )
    }

    pub fn module_failed_pacman(number: u32) -> String {
        crate::t!("cr-module-failed-pacman", number = number)
    }

    /// The failure without a sentence of its own: where its journal is.
    pub fn module_failed(unit: &str) -> String {
        crate::t!("cr-module-failed", unit = unit)
    }

    /// Hour of the day as the menus show it: « 07:30 ».
    pub fn hour(minutes: u32) -> String {
        crate::i18n::Region::current().clock((minutes / 60 % 24) as u8, (minutes % 60) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_read_as_a_clock() {
        assert_eq!(texts::hour(7 * 60 + 30), "07:30");
        assert_eq!(texts::hour(0), "00:00");
        assert_eq!(texts::hour(23 * 60 + 59), "23:59");
    }

    #[test]
    fn display_values_read_as_in_the_menus() {
        assert_eq!(texts::hertz(60_000), "60 Hz");
        assert_eq!(texts::hertz(59_951), "59,95 Hz");
        assert_eq!(texts::hertz(143_981), "143,98 Hz");
        assert_eq!(texts::percent(1.25), "125 %");
        for (scale, label) in SCALES.iter().zip(texts::SCALE_LABELS) {
            assert_eq!(texts::percent(*scale), label);
        }
        assert_eq!(
            texts::resolution(1920, 1080, true),
            "1920 × 1080 (recommandée)"
        );
        assert_eq!(
            texts::reverting_in(15),
            "Retour aux réglages précédents dans 15 s."
        );
    }

    /// Lot H-10: the hue slider goes round the wheel, and colours are written for the tools.
    #[test]
    fn the_hue_slider_goes_round_the_wheel() {
        assert_eq!(hue_colour(0), [255, 0, 0]);
        assert_eq!(hue_colour(50), [0, 255, 255]);
        assert_eq!(hue_colour(100), [255, 0, 0]);
        assert_eq!(hex_colour([255, 0, 160]), "FF00A0");
        assert!(KEYLIGHT_SWATCHES.iter().all(|c| c.iter().any(|v| *v > 0)));
    }

    #[test]
    fn the_compact_window_holds_a_page() {
        const {
            assert!(MIN_WINDOW.0 < COMPACT_WIDTH);
            assert!(CONTROL_WIDTH < STACK_WIDTH);
            assert!(CONTROL_WIDTH + 2.0 * metrics::CARD_PADDING.1 < MIN_WINDOW.0);
            assert!(WINDOW.0 >= COMPACT_WIDTH);
        }
    }
}
