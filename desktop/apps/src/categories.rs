//! The view's categories (lot UI-15), after the Apps of macOS Tahoe: each application belongs
//! to one, read from the freedesktop `Categories` of its desktop entry through a table of
//! correspondence; the view shows a chip for each category that holds an application.

use sherlock_ui::apps::text;

/// A category of the view, in the order of its chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Category {
    /// Every application: not a category of its own, the first chip.
    #[default]
    All,
    Productivity,
    Creativity,
    Development,
    Internet,
    Games,
    Multimedia,
    Utilities,
    System,
    /// What no rule claims, and the entries without `Categories`.
    Other,
}

impl Category {
    /// The chips, in their order.
    pub const ALL: [Self; 10] = [
        Self::All,
        Self::Productivity,
        Self::Creativity,
        Self::Development,
        Self::Internet,
        Self::Games,
        Self::Multimedia,
        Self::Utilities,
        Self::System,
        Self::Other,
    ];

    /// The label of its chip, in French.
    pub fn label(self) -> &'static str {
        match self {
            Self::All => text::ALL.get(),
            Self::Productivity => text::PRODUCTIVITY.get(),
            Self::Creativity => text::CREATIVITY.get(),
            Self::Development => text::DEVELOPMENT.get(),
            Self::Internet => text::INTERNET.get(),
            Self::Games => text::GAMES.get(),
            Self::Multimedia => text::MULTIMEDIA.get(),
            Self::Utilities => text::UTILITIES.get(),
            Self::System => text::SYSTEM.get(),
            Self::Other => text::OTHER.get(),
        }
    }

    /// Whether an application of category `of` shows under this chip.
    pub fn holds(self, of: Self) -> bool {
        self == Self::All || self == of
    }

    /// The generic icon of the freedesktop naming specification for this category: the last
    /// resort before the initial (`catalog::Catalog::icon`).
    pub fn generic_icon(self) -> Option<&'static str> {
        Some(match self {
            Self::All => return None,
            Self::Productivity => "applications-office",
            Self::Creativity => "applications-graphics",
            Self::Development => "applications-development",
            Self::Internet => "applications-internet",
            Self::Games => "applications-games",
            Self::Multimedia => "applications-multimedia",
            Self::Utilities => "applications-utilities",
            Self::System => "applications-system",
            Self::Other => "applications-other",
        })
    }
}

/// The table of correspondence, from the freedesktop main and additional categories (Desktop
/// Menu Specification, appendices A and B) to the view's. The rules are tried in this order and
/// the first one that names a category of the entry wins: a game that also says `Network`
/// (Steam) stays a game, an audio editor (`AudioVideo;AudioVideoEditing`) is a creation tool,
/// a file manager that says `System;Utility` is a system tool.
const RULES: [(Category, &[&str]); 8] = [
    (
        Category::Games,
        &[
            "Game",
            "ActionGame",
            "AdventureGame",
            "ArcadeGame",
            "BoardGame",
            "BlocksGame",
            "CardGame",
            "KidsGame",
            "LogicGame",
            "RolePlaying",
            "Shooter",
            "Simulation",
            "SportsGame",
            "StrategyGame",
            "Emulator",
        ],
    ),
    (
        Category::Development,
        &[
            "Development",
            "Building",
            "Debugger",
            "IDE",
            "GUIDesigner",
            "Profiling",
            "RevisionControl",
            "Translation",
            "WebDevelopment",
        ],
    ),
    (
        Category::Creativity,
        &[
            "Graphics",
            "2DGraphics",
            "VectorGraphics",
            "RasterGraphics",
            "3DGraphics",
            "Photography",
            "Publishing",
            "Art",
            "AudioVideoEditing",
            "Midi",
            "Mixer",
            "Sequencer",
        ],
    ),
    (
        Category::Productivity,
        &[
            "Office",
            "WordProcessor",
            "Spreadsheet",
            "Presentation",
            "Calendar",
            "ContactManagement",
            "Database",
            "Dictionary",
            "Chart",
            "Finance",
            "FlowChart",
            "PDA",
            "ProjectManagement",
        ],
    ),
    (
        Category::Internet,
        &[
            "Network",
            "WebBrowser",
            "Email",
            "Chat",
            "InstantMessaging",
            "IRCClient",
            "Feed",
            "FileTransfer",
            "News",
            "P2P",
            "RemoteAccess",
            "Telephony",
            "VideoConference",
        ],
    ),
    (
        Category::Multimedia,
        &[
            "AudioVideo",
            "Audio",
            "Video",
            "Player",
            "Recorder",
            "Music",
            "TV",
            "DiscBurning",
        ],
    ),
    (
        Category::System,
        &[
            "System",
            "Settings",
            "DesktopSettings",
            "HardwareSettings",
            "Monitor",
            "PackageManager",
            "Security",
            "Filesystem",
            "TerminalEmulator",
        ],
    ),
    (
        Category::Utilities,
        &[
            "Utility",
            "Accessibility",
            "Calculator",
            "Clock",
            "TextEditor",
            "TextTools",
            "Archiving",
            "Compression",
            "FileTools",
            "FileManager",
        ],
    ),
];

/// The category of an entry whose `Categories` are `categories`. Names are compared exactly,
/// as the specification writes them; unknown ones (`X-…`, `Qt`, `GTK`) are ignored.
pub fn of(categories: &[String]) -> Category {
    RULES
        .iter()
        .find(|(_, names)| categories.iter().any(|c| names.contains(&c.as_str())))
        .map_or(Category::Other, |(category, _)| *category)
}

/// The names of more precise generic icons for an entry's `Categories`, before its category's
/// own (`Category::generic_icon`): a terminal shows a terminal, a browser a browser.
pub fn specific_icons(categories: &[String]) -> impl Iterator<Item = &'static str> + '_ {
    const ICONS: [(&str, &[&str]); 6] = [
        ("TerminalEmulator", &["terminal", "utilities-terminal"]),
        ("WebBrowser", &["web-browser", "internet-web-browser"]),
        ("TextEditor", &["accessories-text-editor"]),
        ("Calculator", &["accessories-calculator"]),
        ("FileManager", &["system-file-manager"]),
        ("Email", &["internet-mail"]),
    ];
    ICONS
        .iter()
        .filter(|(name, _)| categories.iter().any(|c| c == name))
        .flat_map(|(_, icons)| icons.iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(text: &str) -> Vec<String> {
        text.split(';')
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect()
    }

    #[test]
    fn each_entry_lands_in_one_category() {
        let cases = [
            ("Network;WebBrowser;", Category::Internet),
            ("Network;Email;", Category::Internet),
            ("Network;FileTransfer;Game;", Category::Games),
            ("Game;StrategyGame;", Category::Games),
            ("Development;IDE;Qt;", Category::Development),
            (
                "Graphics;2DGraphics;RasterGraphics;GTK;",
                Category::Creativity,
            ),
            ("AudioVideo;Audio;AudioVideoEditing;", Category::Creativity),
            ("AudioVideo;Player;Recorder;", Category::Multimedia),
            ("Office;WordProcessor;", Category::Productivity),
            ("Office;Calendar;", Category::Productivity),
            ("Settings;DesktopSettings;", Category::System),
            ("System;TerminalEmulator;", Category::System),
            ("System;FileManager;Utility;", Category::System),
            ("Utility;TextEditor;", Category::Utilities),
            ("Utility;Calculator;", Category::Utilities),
            ("Education;Science;Math;", Category::Other),
            ("X-Custom;Qt;", Category::Other),
            ("", Category::Other),
            // Exact names: the specification's case.
            ("network;game;", Category::Other),
        ];
        for (text, expected) in cases {
            assert_eq!(of(&list(text)), expected, "{text}");
        }
    }

    #[test]
    fn every_chip_has_a_label_and_all_holds_everything() {
        for category in Category::ALL {
            assert!(!category.label().is_empty());
            assert!(Category::All.holds(category));
            assert_eq!(category.generic_icon().is_none(), category == Category::All);
        }
        assert!(Category::Games.holds(Category::Games));
        assert!(!Category::Games.holds(Category::Internet));
        assert_eq!(Category::default(), Category::All);
    }

    #[test]
    fn precise_icons_come_from_the_precise_categories() {
        let terminal: Vec<_> = specific_icons(&list("System;TerminalEmulator;")).collect();
        assert_eq!(terminal, ["terminal", "utilities-terminal"]);
        assert_eq!(specific_icons(&list("Game;")).count(), 0);
    }
}
