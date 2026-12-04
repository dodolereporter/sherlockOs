//! The pages of Control Room, the settings each one holds, and the search over them. A query
//! finds a setting by its name, by its page or by the words people use for it; case and
//! accents do not count, and the part of the name that matched is returned to be highlighted.

use std::ops::Range;

use sherlock_ui::control_room::texts as t;
use sherlock_ui::dock::text as dock;
use sherlock_ui::icon::Icon;

use crate::apps::Kind;
use crate::modules::Module;
use crate::settings::File;

/// A section of the sidebar (lot D-26t), as the settings of macOS and Windows group theirs:
/// a title in small grey capitals over its pages. The last one has no title: « À propos », alone
/// at the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Connections,
    DisplaysAndSound,
    Personalization,
    Input,
    SecurityAndAccounts,
    System,
    Last,
}

impl Section {
    /// In the sidebar's order.
    pub const ALL: [Self; 7] = [
        Self::Connections,
        Self::DisplaysAndSound,
        Self::Personalization,
        Self::Input,
        Self::SecurityAndAccounts,
        Self::System,
        Self::Last,
    ];

    /// Its title, `None` for the last one.
    pub fn title(self) -> Option<&'static str> {
        match self {
            Self::Connections => Some(t::SECTION_CONNECTIONS.get()),
            Self::DisplaysAndSound => Some(t::SECTION_DISPLAYS_SOUND.get()),
            Self::Personalization => Some(t::SECTION_PERSONALIZATION.get()),
            Self::Input => Some(t::SECTION_INPUT.get()),
            Self::SecurityAndAccounts => Some(t::SECTION_SECURITY.get()),
            Self::System => Some(t::SECTION_SYSTEM.get()),
            Self::Last => None,
        }
    }
}

/// A page of the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Displays,
    Sound,
    Bluetooth,
    Network,
    Energy,
    Appearance,
    Dock,
    Bar,
    Keyboard,
    KeyLight,
    Language,
    Touchpad,
    Lock,
    Clipboard,
    Accessibility,
    DefaultApps,
    Containers,
    Graphics,
    Modules,
    Updates,
    Users,
    Security,
    Recommendations,
    Sherlock,
    About,
}

impl Page {
    /// Every page, in the sidebar's order: section by section (`Section::ALL`), and in each
    /// section the order its pages are shown in. A new page takes its place here and its
    /// section in `section`.
    pub const ALL: [Self; 25] = [
        Self::Network,
        Self::Bluetooth,
        Self::Displays,
        Self::Sound,
        Self::Appearance,
        Self::Dock,
        Self::Bar,
        Self::Keyboard,
        Self::KeyLight,
        Self::Touchpad,
        Self::Language,
        Self::Accessibility,
        Self::Users,
        Self::Lock,
        Self::Security,
        Self::Clipboard,
        Self::Recommendations,
        Self::Energy,
        Self::Updates,
        Self::Modules,
        Self::DefaultApps,
        Self::Graphics,
        Self::Containers,
        Self::Sherlock,
        Self::About,
    ];

    /// The section of the sidebar it is shown in (lot D-26t).
    pub fn section(self) -> Section {
        match self {
            Self::Network | Self::Bluetooth => Section::Connections,
            Self::Displays | Self::Sound => Section::DisplaysAndSound,
            Self::Appearance | Self::Dock | Self::Bar => Section::Personalization,
            Self::Keyboard
            | Self::KeyLight
            | Self::Touchpad
            | Self::Language
            | Self::Accessibility => Section::Input,
            Self::Users | Self::Lock | Self::Security | Self::Clipboard => {
                Section::SecurityAndAccounts
            }
            Self::Recommendations
            | Self::Energy
            | Self::Updates
            | Self::Modules
            | Self::DefaultApps
            | Self::Graphics
            | Self::Containers
            | Self::Sherlock => Section::System,
            Self::About => Section::Last,
        }
    }

    /// The sidebar: each section and its pages, in order; a section without a page is left
    /// out.
    pub fn sections() -> Vec<(Section, Vec<Self>)> {
        Section::ALL
            .into_iter()
            .map(|section| {
                let pages = Self::ALL.into_iter().filter(|p| p.section() == section);
                (section, pages.collect::<Vec<_>>())
            })
            .filter(|(_, pages)| !pages.is_empty())
            .collect()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Displays => t::DISPLAYS.get(),
            Self::Sound => t::SOUND.get(),
            Self::Bluetooth => t::BLUETOOTH.get(),
            Self::Network => t::NETWORK.get(),
            Self::Energy => t::ENERGY.get(),
            Self::Appearance => t::APPEARANCE.get(),
            Self::Dock => t::DOCK.get(),
            Self::Bar => t::BAR.get(),
            Self::Keyboard => t::KEYBOARD.get(),
            Self::KeyLight => t::KEYLIGHT.get(),
            Self::Language => t::LANGUAGE_PAGE.get(),
            Self::Touchpad => t::TOUCHPAD.get(),
            Self::Lock => t::LOCK.get(),
            Self::Clipboard => t::CLIPBOARD.get(),
            Self::Accessibility => t::ACCESSIBILITY.get(),
            Self::DefaultApps => t::DEFAULT_APPS.get(),
            Self::Containers => t::CONTAINERS.get(),
            Self::Graphics => t::GRAPHICS_PAGE.get(),
            Self::Modules => t::MODULES.get(),
            Self::Updates => t::UPDATES.get(),
            Self::Users => t::USERS.get(),
            Self::Security => t::SECURITY.get(),
            Self::Recommendations => t::RECOMMENDATIONS.get(),
            Self::Sherlock => t::SHERLOCK.get(),
            Self::About => t::ABOUT.get(),
        }
    }

    /// The sentence under its title.
    pub fn about(self) -> &'static str {
        match self {
            Self::Displays => t::DISPLAYS_ABOUT.get(),
            Self::Sound => t::SOUND_ABOUT.get(),
            Self::Bluetooth => t::BLUETOOTH_ABOUT.get(),
            Self::Network => t::NETWORK_ABOUT.get(),
            Self::Energy => t::ENERGY_ABOUT.get(),
            Self::Appearance => t::APPEARANCE_ABOUT.get(),
            Self::Dock => t::DOCK_ABOUT.get(),
            Self::Bar => t::BAR_ABOUT.get(),
            Self::Keyboard => t::KEYBOARD_ABOUT.get(),
            Self::KeyLight => t::KEYLIGHT_ABOUT.get(),
            Self::Language => t::LANGUAGE_PAGE_ABOUT.get(),
            Self::Touchpad => t::TOUCHPAD_ABOUT.get(),
            Self::Lock => t::LOCK_ABOUT.get(),
            Self::Clipboard => t::CLIPBOARD_ABOUT.get(),
            Self::Accessibility => t::ACCESSIBILITY_ABOUT.get(),
            Self::DefaultApps => t::DEFAULT_APPS_ABOUT.get(),
            Self::Containers => t::CONTAINERS_ABOUT.get(),
            Self::Graphics => t::GRAPHICS_PAGE_ABOUT.get(),
            Self::Modules => t::MODULES_ABOUT.get(),
            Self::Updates => t::UPDATES_ABOUT.get(),
            Self::Users => t::USERS_ABOUT.get(),
            Self::Security => t::SECURITY_ABOUT.get(),
            Self::Recommendations => t::RECOMMENDATIONS_ABOUT.get(),
            Self::Sherlock => t::SHERLOCK_ABOUT.get(),
            Self::About => t::ABOUT_ABOUT.get(),
        }
    }

    /// Its name on the command line (`control-room --page network`), and back.
    pub fn id(self) -> &'static str {
        match self {
            Self::Displays => "displays",
            Self::Sound => "sound",
            Self::Bluetooth => "bluetooth",
            Self::Network => "network",
            Self::Energy => "energy",
            Self::Appearance => "appearance",
            Self::Dock => "dock",
            Self::Bar => "bar",
            Self::Keyboard => "keyboard",
            Self::KeyLight => "keyboard-light",
            Self::Language => "language",
            Self::Touchpad => "touchpad",
            Self::Lock => "lock",
            Self::Clipboard => "clipboard",
            Self::Accessibility => "accessibility",
            Self::DefaultApps => "apps",
            Self::Containers => "containers",
            Self::Graphics => "graphics",
            Self::Modules => "modules",
            Self::Updates => "updates",
            Self::Users => "users",
            Self::Security => "security",
            Self::Recommendations => "recommendations",
            Self::Sherlock => "sherlock",
            Self::About => "about",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Displays => Icon::Desktop,
            Self::Sound => Icon::Sound,
            Self::Bluetooth => Icon::Bluetooth,
            Self::Network => Icon::Network,
            Self::Energy => Icon::Battery,
            Self::Appearance => Icon::Image,
            Self::Dock => Icon::Dock,
            // The author's sixth lot (lot E-20d): a screen with its bar, the circular arrow.
            Self::Bar => Icon::Bar,
            Self::Keyboard => Icon::Keyboard,
            Self::KeyLight => Icon::KeyboardBrightness,
            Self::Language => Icon::Globe,
            Self::Touchpad => Icon::Touchpad,
            Self::Lock => Icon::Lock,
            Self::Clipboard => Icon::Document,
            Self::Accessibility => Icon::Eye,
            Self::DefaultApps => Icon::Grid,
            // The Reglages board's.
            Self::Containers => Icon::Cube,
            Self::Graphics => Icon::Gamepad,
            // The author's parcel (lot E-20d).
            Self::Modules => Icon::Package,
            Self::Updates => Icon::Update,
            Self::Users => Icon::Person,
            Self::Security => Icon::Shield,
            // The author's checkmark: a shield is Security's, a stethoscope is missing.
            Self::Recommendations => Icon::Check,
            Self::Sherlock => Icon::Inspector,
            Self::About => Icon::Information,
        }
    }
}

/// A setting, as the search finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Arrangement,
    Resolution,
    Refresh,
    Scale,
    Rotation,
    MainDisplay,
    MainCard,
    DisplayOn,
    Wifi,
    Networks,
    OtherNetwork,
    BatteryLevel,
    BatteryHealth,
    ChargeLimit,
    Brightness,
    KeyLightColour,
    KeyLightEffect,
    KeyLightBrightness,
    ScreenOff,
    PowerProfile,
    Theme,
    LightFrom,
    DarkFrom,
    Wallpaper,
    FollowTheme,
    DockSize,
    Magnification,
    MagnificationFactor,
    AutoHide,
    Position,
    DockSherlock,
    StackShown,
    StackView,
    StackDisplay,
    StackSort,
    BarDate,
    BarSeconds,
    BarPercent,
    RightClick,
    TapToClick,
    NaturalScroll,
    Speed,
    Typing,
    ShowClicks,
    TapAndDrag,
    DragLock,
    SwipeDown,
    Layout,
    RepeatDelay,
    RepeatRate,
    Shortcuts,
    InterfaceLanguage,
    Region,
    Keyboards,
    TimeZone,
    OutputDevice,
    OutputVolume,
    InputDevice,
    InputVolume,
    LockAfter,
    LockWarning,
    Bluetooth,
    ClipboardHistory,
    ClipboardKeep,
    ReduceMotion,
    ReduceTransparency,
    IncreaseContrast,
    Effects,
    App(Kind),
    AlertDisk,
    AlertDiskPercent,
    AlertUnits,
    AlertBattery,
    AlertBatteryPercent,
    AlertUpdates,
    PresencePanel,
    PresenceCompanion,
    PresenceBar,
    PresenceSeasons,
    Version,
    Build,
    Kernel,
    ReleaseNotes,
    Machine,
    Processor,
    Memory,
    Graphics,
    Disk,
    UpdateStatus,
    SecurityFixes,
    OurPackages,
    ArchPackages,
    Firmware,
    Drivers,
    FlatpakApps,
    UpdateMode,
    UpdateTime,
    UpdateBattery,
    UpdateQuiet,
    Snapshot,
    History,
    AccountName,
    AccountPicture,
    AccountPassword,
    AccountType,
    OtherAccounts,
    AddAccount,
    DockerService,
    Containers,
    DockerDisk,
    DockerDocs,
    Gpus,
    NvidiaDriver,
    /// A module, added or removed on « Modules » (lot S-30e).
    Module(Module),
    SecureBoot,
    TpmUnlock,
    /// The checks of « Recommandations » (lot D-60).
    CheckUpdates,
    CheckBoot,
    CheckSnapshot,
    CheckDisk,
    CheckBattery,
    CheckDrivers,
    CheckServices,
    CheckFlathub,
}

impl Setting {
    pub const ALL: [Self; 135] = [
        Self::Arrangement,
        Self::Resolution,
        Self::Refresh,
        Self::Scale,
        Self::Rotation,
        Self::MainDisplay,
        Self::MainCard,
        Self::DisplayOn,
        Self::Wifi,
        Self::Networks,
        Self::OtherNetwork,
        Self::BatteryLevel,
        Self::BatteryHealth,
        Self::ChargeLimit,
        Self::Brightness,
        Self::KeyLightColour,
        Self::KeyLightEffect,
        Self::KeyLightBrightness,
        Self::ScreenOff,
        Self::PowerProfile,
        Self::Theme,
        Self::LightFrom,
        Self::DarkFrom,
        Self::Wallpaper,
        Self::FollowTheme,
        Self::DockSize,
        Self::Magnification,
        Self::MagnificationFactor,
        Self::AutoHide,
        Self::Position,
        Self::DockSherlock,
        Self::StackShown,
        Self::StackView,
        Self::StackDisplay,
        Self::StackSort,
        Self::BarDate,
        Self::BarSeconds,
        Self::BarPercent,
        Self::RightClick,
        Self::TapToClick,
        Self::NaturalScroll,
        Self::Speed,
        Self::Typing,
        Self::ShowClicks,
        Self::TapAndDrag,
        Self::DragLock,
        Self::SwipeDown,
        Self::Layout,
        Self::RepeatDelay,
        Self::RepeatRate,
        Self::Shortcuts,
        Self::InterfaceLanguage,
        Self::Region,
        Self::Keyboards,
        Self::TimeZone,
        Self::OutputDevice,
        Self::OutputVolume,
        Self::InputDevice,
        Self::InputVolume,
        Self::LockAfter,
        Self::LockWarning,
        Self::Bluetooth,
        Self::ClipboardHistory,
        Self::ClipboardKeep,
        Self::ReduceMotion,
        Self::ReduceTransparency,
        Self::IncreaseContrast,
        Self::Effects,
        Self::App(Kind::Browser),
        Self::App(Kind::Mail),
        Self::App(Kind::Editor),
        Self::App(Kind::Terminal),
        Self::App(Kind::Files),
        Self::App(Kind::Images),
        Self::App(Kind::Video),
        Self::App(Kind::Music),
        Self::AlertDisk,
        Self::AlertDiskPercent,
        Self::AlertUnits,
        Self::AlertBattery,
        Self::AlertBatteryPercent,
        Self::AlertUpdates,
        Self::PresencePanel,
        Self::PresenceCompanion,
        Self::PresenceBar,
        Self::PresenceSeasons,
        Self::Version,
        Self::Build,
        Self::Kernel,
        Self::ReleaseNotes,
        Self::Machine,
        Self::Processor,
        Self::Memory,
        Self::Graphics,
        Self::Disk,
        Self::UpdateStatus,
        Self::SecurityFixes,
        Self::OurPackages,
        Self::ArchPackages,
        Self::Firmware,
        Self::Drivers,
        Self::FlatpakApps,
        Self::UpdateMode,
        Self::UpdateTime,
        Self::UpdateBattery,
        Self::UpdateQuiet,
        Self::Snapshot,
        Self::History,
        Self::AccountName,
        Self::AccountPicture,
        Self::AccountPassword,
        Self::AccountType,
        Self::OtherAccounts,
        Self::AddAccount,
        Self::DockerService,
        Self::Containers,
        Self::DockerDisk,
        Self::DockerDocs,
        Self::Gpus,
        Self::NvidiaDriver,
        Self::Module(Module::Office),
        Self::Module(Module::OfficeWps),
        Self::Module(Module::Gaming),
        Self::Module(Module::Development),
        Self::Module(Module::Creation),
        Self::SecureBoot,
        Self::TpmUnlock,
        Self::CheckUpdates,
        Self::CheckBoot,
        Self::CheckSnapshot,
        Self::CheckDisk,
        Self::CheckBattery,
        Self::CheckDrivers,
        Self::CheckServices,
        Self::CheckFlathub,
    ];

    /// Its page, its name, and the other words it is found by.
    pub fn entry(self) -> (Page, &'static str, &'static str) {
        use Page::*;
        match self {
            Self::Arrangement => (Displays, t::ARRANGEMENT.get(), t::DISPLAY_WORDS.get()),
            Self::Resolution => (Displays, t::RESOLUTION.get(), t::DISPLAY_WORDS.get()),
            Self::Refresh => (Displays, t::REFRESH.get(), t::DISPLAY_WORDS.get()),
            Self::Scale => (Displays, t::SCALE.get(), t::DISPLAY_WORDS.get()),
            Self::Rotation => (Displays, t::ROTATION.get(), t::DISPLAY_WORDS.get()),
            Self::MainDisplay => (Displays, t::MAIN_DISPLAY.get(), t::DISPLAY_WORDS.get()),
            Self::MainCard => (Graphics, t::MAIN_CARD.get(), t::GRAPHICS_WORDS.get()),
            Self::DisplayOn => (Displays, t::DISPLAY_ON.get(), t::DISPLAY_WORDS.get()),
            Self::Wifi => (Network, t::WIFI.get(), t::NETWORK_WORDS.get()),
            Self::Networks => (Network, t::NETWORKS.get(), t::NETWORK_WORDS.get()),
            Self::OtherNetwork => (
                Network,
                t::OTHER_NETWORK_SEARCH.get(),
                t::NETWORK_WORDS.get(),
            ),
            Self::BatteryLevel => (Energy, t::BATTERY_LEVEL.get(), t::BATTERY_WORDS.get()),
            Self::BatteryHealth => (Energy, t::BATTERY_HEALTH.get(), t::BATTERY_WORDS.get()),
            Self::ChargeLimit => (Energy, t::CHARGE_LIMIT.get(), t::CHARGE_LIMIT_WORDS.get()),
            Self::Brightness => (Energy, t::BRIGHTNESS.get(), t::BRIGHTNESS_WORDS.get()),
            Self::KeyLightColour => (KeyLight, t::KEYLIGHT_COLOUR.get(), t::KEYLIGHT_WORDS.get()),
            Self::KeyLightEffect => (KeyLight, t::KEYLIGHT_EFFECT.get(), t::KEYLIGHT_WORDS.get()),
            Self::KeyLightBrightness => (
                KeyLight,
                t::KEYLIGHT_BRIGHTNESS.get(),
                t::KEYLIGHT_WORDS.get(),
            ),
            Self::ScreenOff => (Energy, t::SCREEN_OFF.get(), t::SCREEN_OFF_WORDS.get()),
            Self::PowerProfile => (Energy, t::POWER_PROFILE.get(), t::PROFILE_WORDS.get()),
            Self::Theme => (Appearance, t::THEME.get(), t::THEME_WORDS.get()),
            Self::LightFrom => (Appearance, t::LIGHT_FROM.get(), t::HOURS_WORDS.get()),
            Self::DarkFrom => (Appearance, t::DARK_FROM.get(), t::HOURS_WORDS.get()),
            Self::Wallpaper => (Appearance, t::WALLPAPER.get(), t::WALLPAPER_WORDS.get()),
            Self::FollowTheme => (Appearance, t::FOLLOW_THEME.get(), t::WALLPAPER_WORDS.get()),
            Self::DockSize => (Dock, t::DOCK_SIZE_SEARCH.get(), t::DOCK_WORDS.get()),
            Self::Magnification => (Dock, t::MAGNIFICATION.get(), t::DOCK_WORDS.get()),
            Self::MagnificationFactor => (Dock, t::MAGNIFICATION_SEARCH.get(), t::DOCK_WORDS.get()),
            Self::AutoHide => (Dock, t::AUTO_HIDE_SEARCH.get(), t::DOCK_WORDS.get()),
            Self::Position => (Dock, t::POSITION_SEARCH.get(), t::DOCK_WORDS.get()),
            Self::DockSherlock => (Dock, dock::SHOW_SHERLOCK.get(), t::DOCK_WORDS.get()),
            Self::StackShown => (Dock, dock::SHOW_DOWNLOADS.get(), t::STACK_WORDS.get()),
            Self::StackView => (Dock, dock::VIEW_AS.get(), t::STACK_WORDS.get()),
            Self::StackDisplay => (Dock, dock::DISPLAY_AS.get(), t::STACK_WORDS.get()),
            Self::StackSort => (Dock, dock::SORT_BY.get(), t::STACK_WORDS.get()),
            Self::BarDate => (Bar, t::BAR_DATE.get(), t::BAR_WORDS.get()),
            Self::BarSeconds => (Bar, t::BAR_SECONDS.get(), t::BAR_WORDS.get()),
            Self::BarPercent => (Bar, t::BAR_PERCENT.get(), t::BAR_WORDS.get()),
            Self::RightClick => (Touchpad, t::RIGHT_CLICK.get(), t::CLICK_WORDS.get()),
            Self::TapToClick => (Touchpad, t::TAP_TO_CLICK.get(), t::CLICK_WORDS.get()),
            Self::NaturalScroll => (Touchpad, t::NATURAL_SCROLL.get(), t::SCROLL_WORDS.get()),
            Self::Speed => (Touchpad, t::SPEED.get(), t::POINTER_WORDS.get()),
            Self::Typing => (Touchpad, t::TYPING.get(), t::TOUCHPAD_WORDS.get()),
            Self::ShowClicks => (Touchpad, t::SHOW_CLICKS.get(), t::POINTER_WORDS.get()),
            Self::TapAndDrag => (Touchpad, t::TAP_AND_DRAG.get(), t::GESTURE_WORDS.get()),
            Self::DragLock => (Touchpad, t::DRAG_LOCK.get(), t::GESTURE_WORDS.get()),
            Self::SwipeDown => (Touchpad, t::SWIPE_DOWN.get(), t::GESTURE_WORDS.get()),
            Self::Layout => (Keyboard, t::LAYOUT.get(), t::KEYBOARD_WORDS.get()),
            Self::RepeatDelay => (Keyboard, t::REPEAT_DELAY.get(), t::REPEAT_WORDS.get()),
            Self::RepeatRate => (Keyboard, t::REPEAT_RATE.get(), t::REPEAT_WORDS.get()),
            Self::Shortcuts => (Keyboard, t::SHORTCUTS.get(), t::SHORTCUT_WORDS.get()),
            Self::InterfaceLanguage => (
                Language,
                t::INTERFACE_LANGUAGE.get(),
                t::LANGUAGE_WORDS.get(),
            ),
            Self::Region => (Language, t::REGION.get(), t::REGION_WORDS.get()),
            Self::Keyboards => (Language, t::KEYBOARDS.get(), t::KEYBOARDS_WORDS.get()),
            Self::TimeZone => (Language, t::TIME_ZONE.get(), t::TIME_ZONE_WORDS.get()),
            Self::OutputDevice => (Sound, t::OUTPUT_DEVICE.get(), t::SOUND_WORDS.get()),
            Self::OutputVolume => (Sound, t::OUTPUT_VOLUME.get(), t::SOUND_WORDS.get()),
            Self::InputDevice => (Sound, t::INPUT_DEVICE.get(), t::MICROPHONE_WORDS.get()),
            Self::InputVolume => (Sound, t::INPUT_VOLUME.get(), t::MICROPHONE_WORDS.get()),
            Self::LockAfter => (Lock, t::LOCK_AFTER.get(), t::LOCK_WORDS.get()),
            Self::LockWarning => (Lock, t::LOCK_WARNING.get(), t::LOCK_WORDS.get()),
            Self::Bluetooth => (
                Bluetooth,
                t::BLUETOOTH_SWITCH.get(),
                t::BLUETOOTH_WORDS.get(),
            ),
            Self::ClipboardHistory => (
                Clipboard,
                t::CLIPBOARD_HISTORY.get(),
                t::CLIPBOARD_WORDS.get(),
            ),
            Self::ClipboardKeep => (Clipboard, t::CLIPBOARD_KEEP.get(), t::CLIPBOARD_WORDS.get()),
            Self::ReduceMotion => (Accessibility, t::REDUCE_MOTION.get(), t::MOTION_WORDS.get()),
            Self::ReduceTransparency => (
                Accessibility,
                t::REDUCE_TRANSPARENCY.get(),
                t::TRANSPARENCY_WORDS.get(),
            ),
            Self::IncreaseContrast => (
                Accessibility,
                t::INCREASE_CONTRAST.get(),
                t::CONTRAST_WORDS.get(),
            ),
            Self::Effects => (Accessibility, t::EFFECTS.get(), t::EFFECTS_WORDS.get()),
            Self::App(kind) => (DefaultApps, kind.texts().0, t::APPS_WORDS.get()),
            Self::AlertDisk => (Sherlock, t::ALERT_DISK.get(), t::ALERT_WORDS.get()),
            Self::AlertDiskPercent => (Sherlock, t::ALERT_DISK_PERCENT.get(), t::ALERT_WORDS.get()),
            Self::AlertUnits => (Sherlock, t::ALERT_UNITS.get(), t::ALERT_WORDS.get()),
            Self::AlertBattery => (Sherlock, t::ALERT_BATTERY.get(), t::ALERT_WORDS.get()),
            Self::AlertBatteryPercent => (
                Sherlock,
                t::ALERT_BATTERY_PERCENT.get(),
                t::ALERT_WORDS.get(),
            ),
            Self::AlertUpdates => (Sherlock, t::ALERT_UPDATES.get(), t::ALERT_WORDS.get()),
            Self::PresencePanel => (Sherlock, t::PRESENCE_PANEL.get(), t::PRESENCE_WORDS.get()),
            Self::PresenceCompanion => (
                Sherlock,
                t::PRESENCE_COMPANION.get(),
                t::PRESENCE_WORDS.get(),
            ),
            Self::PresenceBar => (Sherlock, t::PRESENCE_BAR.get(), t::PRESENCE_WORDS.get()),
            Self::PresenceSeasons => (
                Sherlock,
                t::PRESENCE_SEASONS.get(),
                t::PRESENCE_SEASONS_WORDS.get(),
            ),
            Self::Version => (About, t::VERSION.get(), t::VERSION_WORDS.get()),
            Self::Build => (About, t::BUILD.get(), t::VERSION_WORDS.get()),
            Self::Kernel => (About, t::KERNEL.get(), t::VERSION_WORDS.get()),
            Self::ReleaseNotes => (About, t::RELEASE_NOTES.get(), t::VERSION_WORDS.get()),
            Self::Machine => (About, t::MACHINE.get(), t::MACHINE_WORDS.get()),
            Self::Processor => (About, t::PROCESSOR.get(), t::MACHINE_WORDS.get()),
            Self::Memory => (About, t::MEMORY_SIZE.get(), t::MACHINE_WORDS.get()),
            Self::Graphics => (About, t::GRAPHICS.get(), t::MACHINE_WORDS.get()),
            Self::Disk => (About, t::DISK.get(), t::MACHINE_WORDS.get()),
            Self::UpdateStatus => (Updates, t::UPDATE_STATUS.get(), t::UPDATES_WORDS.get()),
            Self::SecurityFixes => (Updates, t::SECURITY_FIXES.get(), t::SECURITY_WORDS.get()),
            Self::OurPackages => (Updates, t::OUR_PACKAGES.get(), t::PACKAGES_WORDS.get()),
            Self::ArchPackages => (Updates, t::ARCH_PACKAGES.get(), t::PACKAGES_WORDS.get()),
            Self::Firmware => (Updates, t::FIRMWARE.get(), t::FIRMWARE_WORDS.get()),
            Self::Drivers => (Updates, t::DRIVERS.get(), t::DRIVERS_WORDS.get()),
            Self::FlatpakApps => (Updates, t::FLATPAK_APPS.get(), t::FLATPAK_WORDS.get()),
            Self::UpdateMode => (
                Updates,
                t::UPDATE_MODE.get(),
                t::UPDATE_SETTINGS_WORDS.get(),
            ),
            Self::UpdateTime => (
                Updates,
                t::UPDATE_TIME.get(),
                t::UPDATE_SETTINGS_WORDS.get(),
            ),
            Self::UpdateBattery => (
                Updates,
                t::UPDATE_BATTERY.get(),
                t::UPDATE_SETTINGS_WORDS.get(),
            ),
            Self::UpdateQuiet => (
                Updates,
                t::UPDATE_QUIET.get(),
                t::UPDATE_SETTINGS_WORDS.get(),
            ),
            Self::Snapshot => (Updates, t::SNAPSHOT.get(), t::SNAPSHOT_WORDS.get()),
            Self::History => (Updates, t::HISTORY.get(), t::HISTORY_WORDS.get()),
            Self::AccountName => (Users, t::FULL_NAME.get(), t::ACCOUNT_WORDS.get()),
            Self::AccountPicture => (Users, t::PICTURE.get(), t::PICTURE_WORDS.get()),
            Self::AccountPassword => (Users, t::PASSWORD.get(), t::PASSWORD_WORDS.get()),
            Self::AccountType => (Users, t::ACCOUNT_TYPE.get(), t::ACCOUNT_TYPE_WORDS.get()),
            Self::OtherAccounts => (Users, t::OTHER_ACCOUNTS.get(), t::USERS_WORDS.get()),
            Self::AddAccount => (Users, t::ADD_ACCOUNT.get(), t::USERS_WORDS.get()),
            Self::DockerService => (
                Containers,
                t::DOCKER_SERVICE.get(),
                t::CONTAINERS_WORDS.get(),
            ),
            Self::Containers => (
                Containers,
                t::CONTAINER_LIST.get(),
                t::CONTAINERS_WORDS.get(),
            ),
            Self::DockerDisk => (Containers, t::DOCKER_DISK.get(), t::DOCKER_DISK_WORDS.get()),
            Self::DockerDocs => (Containers, t::DOCKER_DOCS.get(), t::CONTAINERS_WORDS.get()),
            Self::Gpus => (Graphics, t::GPUS.get(), t::GPUS_WORDS.get()),
            Self::NvidiaDriver => (Graphics, t::NVIDIA_DRIVER.get(), t::NVIDIA_WORDS.get()),
            Self::Module(module) => {
                let words = match module {
                    Module::Office => t::MODULE_OFFICE_WORDS,
                    Module::OfficeWps => t::MODULE_WPS_WORDS,
                    Module::Gaming => t::MODULE_GAMING_WORDS,
                    Module::Development => t::MODULE_DEVELOPMENT_WORDS,
                    Module::Creation => t::MODULE_CREATION_WORDS,
                };
                (Modules, module.name().get(), words.get())
            }
            Self::SecureBoot => (Security, t::SECURE_BOOT.get(), t::SECURITY_WORDS_BOOT.get()),
            Self::TpmUnlock => (Security, t::TPM_UNLOCK.get(), t::TPM_WORDS.get()),
            Self::CheckUpdates => (
                Recommendations,
                t::CHECK_UPDATES.get(),
                t::CHECK_UPDATES_WORDS.get(),
            ),
            Self::CheckBoot => (
                Recommendations,
                t::CHECK_BOOT.get(),
                t::CHECK_BOOT_WORDS.get(),
            ),
            Self::CheckSnapshot => (
                Recommendations,
                t::CHECK_SNAPSHOT.get(),
                t::CHECK_SNAPSHOT_WORDS.get(),
            ),
            Self::CheckDisk => (
                Recommendations,
                t::CHECK_DISK.get(),
                t::CHECK_DISK_WORDS.get(),
            ),
            Self::CheckBattery => (
                Recommendations,
                t::CHECK_BATTERY.get(),
                t::CHECK_BATTERY_WORDS.get(),
            ),
            Self::CheckDrivers => (
                Recommendations,
                t::CHECK_DRIVERS.get(),
                t::CHECK_DRIVERS_WORDS.get(),
            ),
            Self::CheckServices => (
                Recommendations,
                t::CHECK_SERVICES.get(),
                t::CHECK_SERVICES_WORDS.get(),
            ),
            Self::CheckFlathub => (
                Recommendations,
                t::CHECK_FLATHUB.get(),
                t::CHECK_FLATHUB_WORDS.get(),
            ),
        }
    }

    pub fn page(self) -> Page {
        self.entry().0
    }

    /// The settings file that holds it; none for the screens, the sound and the default
    /// applications, which go through the compositor, `pactl` and `mime-apps`.
    pub fn file(self) -> Option<File> {
        let file = match self.page() {
            Page::Appearance => match self {
                Self::Theme | Self::LightFrom | Self::DarkFrom => File::Appearance,
                _ => File::Wallpaper,
            },
            Page::Dock => File::Dock,
            Page::Bar => File::Bar,
            Page::Graphics => match self {
                Self::MainCard => File::Graphics,
                _ => return None,
            },
            Page::Touchpad => match self {
                Self::ShowClicks => File::Pointer,
                _ => File::Touchpad,
            },
            Page::Keyboard => match self {
                Self::Shortcuts => return None,
                _ => File::Keyboard,
            },
            Page::Language => match self {
                Self::InterfaceLanguage | Self::Region => File::Locale,
                Self::Keyboards => File::Keyboard,
                _ => return None,
            },
            Page::Lock => File::Lock,
            Page::Energy => match self {
                Self::ScreenOff => File::Power,
                _ => return None,
            },
            Page::Clipboard => File::Clipboard,
            Page::Sherlock => match self {
                Self::PresencePanel
                | Self::PresenceCompanion
                | Self::PresenceBar
                | Self::PresenceSeasons => File::Sherlock,
                _ => File::Alerts,
            },
            Page::Accessibility => File::Appearance,
            Page::Displays
            | Page::Containers
            | Page::Modules
            | Page::Sound
            | Page::Bluetooth
            | Page::Network
            | Page::DefaultApps
            | Page::About
            | Page::Updates
            | Page::KeyLight
            | Page::Users
            | Page::Recommendations
            | Page::Security => {
                return None;
            }
        };
        Some(file)
    }
}

/// A setting found, and the byte ranges of its name that the query matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub setting: Setting,
    pub marks: Vec<Range<usize>>,
}

/// The settings that hold every word of `query`, in their name, their page's name or their
/// other words: those whose name starts with the query first, then those whose name holds
/// it, then the others, each group in the order of the pages. An empty query finds nothing.
pub fn search(query: &str) -> Vec<Hit> {
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let whole = fold(query.trim());
    let mut found: Vec<(u8, Hit)> = Setting::ALL
        .into_iter()
        .filter_map(|setting| {
            let (page, name, others) = setting.entry();
            let haystack = fold(&format!("{name} {} {others}", page.name()));
            if !words.iter().all(|word| haystack.contains(word.as_str())) {
                return None;
            }
            let marks: Vec<Range<usize>> = words.iter().filter_map(|w| find(name, w)).collect();
            // The name itself first: two pages may name a setting alike (« Disposition »).
            let rank = match fold(name) {
                n if n == whole => 0,
                n if n.starts_with(&whole) => 1,
                n if n.contains(&whole) || !marks.is_empty() => 2,
                _ => 3,
            };
            Some((rank, Hit { setting, marks }))
        })
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, hit)| hit).collect()
}

/// One character without its case nor its accent: each character gives exactly one, so that
/// a position in the folded text is a position in the text.
fn fold_char(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match lower {
        'à' | 'â' | 'ä' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ÿ' => 'y',
        '’' => '\'',
        other => other,
    }
}

pub fn fold(text: &str) -> String {
    text.chars().map(fold_char).collect()
}

/// Byte range in `text` of the first place where `word` (folded) matches it, folded.
fn find(text: &str, word: &str) -> Option<Range<usize>> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let wanted: Vec<char> = word.chars().collect();
    let start = (0..=chars.len().checked_sub(wanted.len())?).find(|&i| {
        chars[i..i + wanted.len()]
            .iter()
            .zip(&wanted)
            .all(|((_, c), w)| fold_char(*c) == *w)
    })?;
    let end = chars
        .get(start + wanted.len())
        .map_or(text.len(), |(at, _)| *at);
    Some(chars[start].0..end)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lot D-26t: the sidebar's sections, their pages in order, and `Page::ALL` in the same
    /// order, so that a page has one place.
    #[test]
    fn the_sidebar_groups_the_pages_in_sections() {
        use Page::*;
        let sections = Page::sections();
        let expected = [
            (Section::Connections, vec![Network, Bluetooth]),
            (Section::DisplaysAndSound, vec![Displays, Sound]),
            (Section::Personalization, vec![Appearance, Dock, Bar]),
            (
                Section::Input,
                vec![Keyboard, KeyLight, Touchpad, Language, Accessibility],
            ),
            (
                Section::SecurityAndAccounts,
                vec![Users, Lock, Security, Clipboard],
            ),
            (
                Section::System,
                vec![
                    Recommendations,
                    Energy,
                    Updates,
                    Modules,
                    DefaultApps,
                    Graphics,
                    Containers,
                    Sherlock,
                ],
            ),
            (Section::Last, vec![About]),
        ];
        assert_eq!(sections, expected);
        let flat: Vec<Page> = sections.into_iter().flat_map(|(_, p)| p).collect();
        assert_eq!(flat, Page::ALL, "Page::ALL is in the sidebar's order");
        // Every section but the last has a title; the last, « À propos » alone, none.
        for section in Section::ALL {
            let title = section.title();
            assert_eq!(title.is_none(), section == Section::Last, "{section:?}");
            assert!(title.is_none_or(|t| !t.is_empty()));
        }
    }

    fn names(query: &str) -> Vec<&'static str> {
        search(query)
            .into_iter()
            .map(|h| h.setting.entry().1)
            .collect()
    }

    #[test]
    fn a_setting_is_found_by_its_name_without_case_nor_accents() {
        assert_eq!(names("defilement"), [t::NATURAL_SCROLL]);
        assert_eq!(names("DÉFILEMENT"), [t::NATURAL_SCROLL]);
        let hit = &search("naturel")[0];
        assert_eq!(hit.setting, Setting::NaturalScroll);
        // The marks fall on the name as it is shown, accents included.
        let name = t::NATURAL_SCROLL.get();
        assert_eq!(&name[hit.marks[0].clone()], "naturel");
        let hit = &search("defil")[0];
        assert_eq!(&name[hit.marks[0].clone()], "Défil");
    }

    #[test]
    fn other_words_and_the_page_find_a_setting_too() {
        // « sombre » is in the name of a setting, and a word of the theme.
        let found = names("sombre");
        assert_eq!(found[0], t::DARK_FROM, "its name holds the query");
        assert!(found.contains(&t::THEME.get()));
        // A word that is not in any name: the setting is found, nothing is marked.
        let hit = search("trackpad");
        assert!(hit.iter().any(|h| h.setting == Setting::TapToClick));
        assert!(hit.iter().all(|h| h.marks.is_empty()));
        // Every word must be found.
        assert_eq!(names("dock position"), [t::POSITION_SEARCH]);
        assert!(names("dock pavé").is_empty());
        assert!(names("   ").is_empty());
        assert!(names("introuvable").is_empty());
    }

    #[test]
    fn names_that_start_with_the_query_come_first() {
        let found = names("clic");
        assert_eq!(found[0], t::RIGHT_CLICK);
        assert!(found.contains(&t::TAP_TO_CLICK.get()));
    }

    #[test]
    fn every_setting_is_on_a_page_with_a_name() {
        for setting in Setting::ALL {
            let (page, name, others) = setting.entry();
            assert!(Page::ALL.contains(&page));
            assert!(!name.is_empty() && !others.is_empty());
            assert_eq!(search(name)[0].setting, setting, "{name}");
        }
    }
}
