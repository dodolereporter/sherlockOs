//! Default pinned applications, when the configuration does not list them. The configuration
//! file itself is read and written by the `dock-config` crate.

use std::path::Path;

use crate::entry::{Catalog, DesktopEntry, KeyFile};

/// A role filled by default, when the application is installed.
struct Role {
    /// Our own application for the role: it wins whenever it is installed.
    ours: Option<&'static str>,
    /// Default application of this type in `mimeapps.list`, if any.
    mime: Option<&'static str>,
    /// Applications preferred for the role, in order.
    preferred: &'static [&'static str],
    /// Category that any application of the role declares.
    category: Option<&'static str>,
}

/// Desktop file id of Evidence, our file manager: `desktop/evidence/evidence.desktop`.
pub const EVIDENCE: &str = "evidence";

/// Desktop file id of Inquiry, our terminal: `desktop/terminal/inquiry.desktop` (lot T-01).
pub const INQUIRY: &str = "inquiry";

/// Files (Evidence, ours), terminal (Inquiry, ours), editor, browser: the left part of the Dock
/// board, with what is installed. No games slot: the games belong to the game mode (ADR 0062).
const ROLES: [Role; 4] = [
    Role {
        ours: Some(EVIDENCE),
        mime: Some("inode/directory"),
        preferred: &[],
        category: Some("FileManager"),
    },
    Role {
        ours: Some(INQUIRY),
        mime: None,
        preferred: &["org.kde.konsole", "org.gnome.Console", "org.gnome.Terminal"],
        category: Some("TerminalEmulator"),
    },
    Role {
        ours: None,
        mime: Some("text/plain"),
        preferred: &[],
        category: Some("TextEditor"),
    },
    Role {
        ours: None,
        mime: Some("x-scheme-handler/https"),
        preferred: &[],
        category: Some("WebBrowser"),
    },
];

/// Pinned applications without configuration: for each role, our own application, else the
/// default application of its type (`mimeapps`), else a preferred one, else the first one of
/// its category. Only what is installed and shown in menus; an application fills one role at
/// most. Evidence comes before the file manager `mimeapps` names: on a desktop installed
/// beside another one, `inode/directory` often goes to Nautilus or Dolphin.
pub fn defaults(catalog: &Catalog, mimeapps: &KeyFile) -> Vec<String> {
    let usable = |id: &str| {
        catalog
            .get(id)
            .filter(|e| !e.no_display && !e.is_game_related())
    };
    let mut pinned: Vec<String> = Vec::new();
    for role in &ROLES {
        let own = role.ours.and_then(usable);
        let from_mime = || {
            role.mime
                .into_iter()
                .flat_map(|mime| mimeapps.list("Default Applications", mime))
                .find_map(|id| usable(&id))
        };
        let preferred = || role.preferred.iter().find_map(|id| usable(id));
        let by_category = || {
            role.category.and_then(|category| {
                catalog.entries.iter().find(|e| {
                    !e.no_display
                        && !e.is_game_related()
                        && e.categories.iter().any(|c| c == category)
                })
            })
        };
        let chosen: Option<&DesktopEntry> = own
            .or_else(from_mime)
            .or_else(preferred)
            .or_else(by_category);
        if let Some(entry) = chosen
            && !pinned.contains(&entry.id)
        {
            pinned.push(entry.id.clone());
        }
    }
    pinned
}

/// The user's `mimeapps.list` (`$XDG_CONFIG_HOME/mimeapps.list`), empty if absent.
pub fn mimeapps(config_home: &Path) -> KeyFile {
    let path = config_home.join("mimeapps.list");
    mime_apps::file::read_bounded(&path, mime_apps::file::MAX_SETTINGS_SIZE)
        .map(|text| KeyFile::parse(&text))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
    }

    #[test]
    fn the_defaults_take_what_is_installed() {
        let catalog = Catalog::load(&[fixtures().join("data")]);
        // Without mimeapps: the first of each category; no editor in the fixtures but the
        // pixmaps one, which declares TextEditor; no games.
        let pinned = defaults(&catalog, &KeyFile::default());
        assert_eq!(
            pinned,
            [
                "org.example.Files",
                "org.example.Terminal",
                "example-editor",
                "example-browser"
            ]
        );
        // The default browser of mimeapps comes first, when it is installed.
        let mime = mimeapps(&fixtures().join("config"));
        let pinned = defaults(&catalog, &mime);
        assert_eq!(pinned[3], "org.example.OtherBrowser");
        // A hidden application is never picked.
        assert!(!pinned.iter().any(|id| id == "example-hidden"));
    }

    #[test]
    fn the_defaults_have_no_games_slot_and_never_pick_a_game() {
        let data = std::env::temp_dir().join(format!("dock-no-games-{}", std::process::id()));
        let applications = data.join("applications");
        std::fs::create_dir_all(&applications).unwrap();
        for (file, categories) in [
            ("steam.desktop", "Network;FileTransfer;Game;"),
            ("com.valvesoftware.Steam.desktop", "Network;"),
            ("odd-terminal.desktop", "System;TerminalEmulator;Game;"),
        ] {
            let text = format!(
                "[Desktop Entry]\nType=Application\nName=X\nExec=x\nCategories={categories}\n"
            );
            std::fs::write(applications.join(file), text).unwrap();
        }
        let catalog = Catalog::load(std::slice::from_ref(&data));
        assert!(defaults(&catalog, &KeyFile::default()).is_empty());
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn evidence_is_pinned_before_the_default_file_manager() {
        // The real desktop file of Evidence, installed beside the fixtures, whose mimeapps
        // gives folders to another file manager.
        let data = std::env::temp_dir().join(format!("dock-evidence-{}", std::process::id()));
        let applications = data.join("applications");
        std::fs::create_dir_all(&applications).unwrap();
        let ours = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../evidence/evidence.desktop");
        std::fs::copy(ours, applications.join("evidence.desktop")).unwrap();
        let catalog = Catalog::load(&[fixtures().join("data"), data.clone()]);
        let evidence = catalog
            .get(EVIDENCE)
            .expect("evidence.desktop found by its id");
        assert!(evidence.categories.iter().any(|c| c == "FileManager"));
        let mime =
            KeyFile::parse("[Default Applications]\ninode/directory=org.example.Files.desktop\n");
        let pinned = defaults(&catalog, &mime);
        assert_eq!(pinned[0], EVIDENCE);
        // The other file manager is not pinned in a second role.
        assert!(!pinned.iter().any(|id| id == "org.example.Files"));
        let _ = std::fs::remove_dir_all(&data);
    }
}
