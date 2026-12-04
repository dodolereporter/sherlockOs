//! What people type to find an application that is not what it is called (lot D-73): « navigateur »
//! for a browser, « musique » for a music player, « console » for a terminal, « store » for the
//! store. A small dictionary of groups, in French and in English whatever the language of the
//! session. An installed application belongs to a group when one of its `Categories` is one of
//! the group's, or when one of the words of its name, generic name, keywords or desktop id is
//! one of the group's; it then answers to every term of the group.
//!
//! The terms count a little less than the keywords of the desktop file (`search::Haystack`), and
//! a name that is the query always comes first.

use crate::search::fold;

/// A kind of application and the words that find it.
struct Group {
    /// `Categories` of the desktop file, compared without case.
    categories: &'static [&'static str],
    /// Words of the name, the generic name, the keywords or the desktop id, folded.
    words: &'static [&'static str],
    /// What a person types for this kind of application, in both languages.
    terms: &'static [&'static str],
}

const GROUPS: &[Group] = &[
    Group {
        categories: &["WebBrowser"],
        words: &[
            "browser",
            "navigateur",
            "firefox",
            "chromium",
            "chrome",
            "brave",
            "vivaldi",
            "epiphany",
            "falkon",
            "librewolf",
            "opera",
        ],
        terms: &[
            "navigateur",
            "browser",
            "web",
            "internet",
            "site web",
            "naviguer",
            "surfer",
        ],
    },
    Group {
        categories: &["Music", "Audio"],
        words: &[
            "music",
            "musique",
            "spotify",
            "rhythmbox",
            "amberol",
            "lollypop",
            "audacious",
            "strawberry",
        ],
        terms: &[
            "musique",
            "music",
            "audio",
            "lecteur de musique",
            "music player",
            "chansons",
            "songs",
            "playlist",
            "ecouter",
        ],
    },
    Group {
        categories: &["Video"],
        words: &[
            "video",
            "videos",
            "vlc",
            "mpv",
            "totem",
            "celluloid",
            "haruna",
            "film",
        ],
        terms: &[
            "video",
            "videos",
            "film",
            "films",
            "movies",
            "lecteur video",
            "video player",
        ],
    },
    Group {
        categories: &["Photography"],
        words: &[
            "photo",
            "photos",
            "gwenview",
            "eog",
            "loupe",
            "shotwell",
            "digikam",
            "darktable",
        ],
        terms: &[
            "photos",
            "photo",
            "images",
            "pictures",
            "galerie",
            "gallery",
            "visionneuse",
            "image viewer",
            "album",
        ],
    },
    Group {
        categories: &["Email"],
        words: &[
            "mail",
            "email",
            "courriel",
            "thunderbird",
            "evolution",
            "geary",
            "kmail",
        ],
        terms: &[
            "mail",
            "e-mail",
            "email",
            "courriel",
            "courrier",
            "messagerie",
            "inbox",
            "boite de reception",
        ],
    },
    Group {
        categories: &["FileManager"],
        words: &[
            "files", "fichiers", "evidence", "dolphin", "nautilus", "thunar", "nemo", "pcmanfm",
        ],
        terms: &[
            "fichiers",
            "files",
            "explorateur",
            "explorateur de fichiers",
            "explorer",
            "file manager",
            "gestionnaire de fichiers",
            "finder",
            "dossiers",
            "folders",
        ],
    },
    Group {
        categories: &["TerminalEmulator"],
        words: &[
            "terminal",
            "console",
            "konsole",
            "kitty",
            "alacritty",
            "foot",
            "wezterm",
            "xterm",
            "ptyxis",
        ],
        terms: &[
            "terminal",
            "console",
            "shell",
            "invite de commandes",
            "command prompt",
            "ligne de commande",
            "command line",
            "cmd",
            "bash",
        ],
    },
    Group {
        categories: &["Settings", "DesktopSettings", "HardwareSettings"],
        words: &["settings", "reglages", "parametres", "preferences"],
        terms: &[
            "reglages",
            "parametres",
            "settings",
            "preferences",
            "configuration",
            "options",
            "system settings",
            "control room",
        ],
    },
    Group {
        categories: &["TextEditor"],
        words: &["editor", "editeur", "notepad"],
        terms: &[
            "editeur de texte",
            "text editor",
            "editeur",
            "editor",
            "notes",
            "bloc-notes",
            "notepad",
        ],
    },
    Group {
        categories: &["Calculator"],
        words: &["calculator", "calculatrice"],
        terms: &["calculatrice", "calculator", "calcul", "calc"],
    },
    Group {
        categories: &[],
        words: &["supplies", "store", "boutique", "magasin", "discover"],
        terms: &[
            "store",
            "app store",
            "boutique",
            "boutique d'applications",
            "magasin",
            "magasin d'applications",
            "installer une appli",
            "installer une application",
            "installer un logiciel",
            "logiciels",
            "software",
            "supplies",
        ],
    },
    Group {
        categories: &["Office", "WordProcessor", "Spreadsheet", "Presentation"],
        words: &["office", "writer", "calc", "impress", "libreoffice"],
        terms: &[
            "bureautique",
            "office",
            "documents",
            "traitement de texte",
            "word processor",
            "tableur",
            "spreadsheet",
            "presentation",
        ],
    },
    Group {
        categories: &["Archiving", "Compression"],
        words: &["archive", "archives", "zip"],
        terms: &["archives", "zip", "compresser", "decompresser", "extraire"],
    },
    Group {
        categories: &["InstantMessaging", "Chat", "IRCClient"],
        words: &["chat", "discord", "signal", "telegram", "element"],
        terms: &[
            "messagerie instantanee",
            "chat",
            "discuter",
            "messages",
            "messenger",
        ],
    },
    Group {
        categories: &["Calendar"],
        words: &["calendar", "calendrier", "agenda"],
        terms: &["calendrier", "calendar", "agenda", "rendez-vous"],
    },
    Group {
        categories: &["Game"],
        words: &["steam", "jeu", "jeux", "game", "games"],
        terms: &["jeux", "jeu", "games", "game", "gaming"],
    },
    Group {
        categories: &["Monitor"],
        words: &["monitor", "moniteur"],
        terms: &[
            "moniteur systeme",
            "system monitor",
            "gestionnaire de taches",
            "task manager",
            "processus",
            "activity monitor",
        ],
    },
    Group {
        categories: &["IDE", "Development"],
        words: &["code", "studio", "ide"],
        terms: &[
            "developpement",
            "development",
            "programmation",
            "ide",
            "code",
        ],
    },
    Group {
        categories: &[],
        words: &["sherlock"],
        terms: &["assistant", "ia", "ai", "agent", "chat"],
    },
];

/// The terms every group the application belongs to adds, folded. `id` is its desktop file id;
/// `generic` and `keywords` as the entry gives them.
pub fn of(
    id: &str,
    name: &str,
    generic: Option<&str>,
    keywords: &[String],
    categories: &[String],
) -> Vec<&'static str> {
    let categories: Vec<String> = categories.iter().map(|c| fold(c)).collect();
    let words: Vec<String> = [id, name]
        .into_iter()
        .chain(generic)
        .chain(keywords.iter().map(String::as_str))
        .flat_map(|text| {
            let text = fold(text);
            text.split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    let mut terms: Vec<&'static str> = Vec::new();
    for group in GROUPS {
        let by_category = group
            .categories
            .iter()
            .any(|c| categories.iter().any(|own| *own == fold(c)));
        let by_word = group.words.iter().any(|w| words.iter().any(|own| own == w));
        if by_category || by_word {
            terms.extend(group.terms);
        }
    }
    terms
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(id: &str, name: &str, categories: &[&str]) -> Vec<&'static str> {
        let categories: Vec<String> = categories.iter().map(|c| String::from(*c)).collect();
        of(id, name, None, &[], &categories)
    }

    #[test]
    fn a_category_or_a_word_of_the_name_joins_a_group() {
        assert!(terms("a.desktop", "Zed", &["WebBrowser"]).contains(&"navigateur"));
        assert!(terms("firefox.desktop", "Firefox", &[]).contains(&"navigateur"));
        assert!(terms("kitty.desktop", "Kitty", &["TerminalEmulator"]).contains(&"console"));
        assert!(terms("x.desktop", "Supplies", &[]).contains(&"installer une appli"));
        assert!(terms("x.desktop", "Zed", &[]).is_empty());
    }

    #[test]
    fn the_groups_are_folded_and_come_in_both_languages() {
        for group in GROUPS {
            for text in group.words.iter().chain(group.terms) {
                assert_eq!(fold(text), *text, "{text} is not folded");
            }
        }
    }
}
