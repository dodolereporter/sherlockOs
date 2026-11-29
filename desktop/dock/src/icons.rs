//! Application icons, found by the shared `icon-theme` crate as the Icon Theme specification
//! describes it: SherlockOS's theme, then `hicolor`, then the chosen theme and the themes it
//! inherits, then `pixmaps` (`session_lookup`). Only the `Applications` folders are searched.
//! The places (the trash, the downloads folder) come from SherlockOS's theme alone (lot E-20).

use std::path::{Path, PathBuf};

use icon_theme::Lookup;
use sherlock_ui::dock;

/// Where icons are looked for: the applications', and the places' (the trash, the downloads
/// folder, lot Q-69), which SherlockOS's theme files under `Places` or `Status`.
#[derive(Debug, Clone)]
pub struct IconLookup(Lookup, Lookup);

impl IconLookup {
    /// Looks in `data_dirs`: SherlockOS's theme first (lot UI-13), then `hicolor`, then theme
    /// `theme` (with what it inherits) for the applications; SherlockOS's theme alone for the
    /// places (lot E-20).
    pub fn new(data_dirs: &[PathBuf], home: Option<&Path>, theme: Option<&str>) -> Self {
        let apps = icon_theme::session_lookup(data_dirs, home, theme).context("Applications");
        Self(apps, icon_theme::sherlockos::lookup(data_dirs, home))
    }

    /// The themes searched, in order.
    pub fn themes(&self) -> Vec<&str> {
        self.0.themes()
    }

    /// File of the place icon `name` (`user-trash`, `folder-download`) for an icon of `size`
    /// logical pixels, in any folder of SherlockOS's theme, as `find` looks.
    pub fn find_place(&self, name: &str, size: u32) -> Option<PathBuf> {
        self.1.find(name, size, dock::ICON_SCALE)
    }

    /// File of icon `name` for an icon of `size` logical pixels. It is looked up for a screen
    /// at scale `dock::ICON_SCALE`: a scalable icon wins whenever the theme has one, and is
    /// drawn at the size and scale of the screen; a fixed one is sharp on a scale 2 screen and
    /// scaled down on the others. An absolute path is taken as it is.
    pub fn find(&self, name: &str, size: u32) -> Option<PathBuf> {
        self.0.find(name, size, dock::ICON_SCALE)
    }
}

/// The icon theme the user chose: GTK's, which Plasma writes too, else Plasma's own. `None`
/// when none is set.
pub fn user_theme(config_home: &Path) -> Option<String> {
    icon_theme::user_theme(config_home)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/data")
    }

    fn file_of(found: Option<PathBuf>) -> String {
        let found = found.expect("icon found");
        let parts: Vec<_> = found.iter().rev().take(3).collect();
        parts
            .into_iter()
            .rev()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    }

    #[test]
    fn hicolor_then_the_theme_then_pixmaps() {
        let lookup = IconLookup::new(&[data()], None, Some("Exemple"));
        // An application's own icon (hicolor) before the theme's drawing of it (lot E-20).
        assert_eq!(lookup.themes(), ["hicolor", "Exemple"]);
        // In the theme, the scalable icon covers 88.
        assert_eq!(
            file_of(lookup.find("example-terminal", 88)),
            "scalable/apps/example-terminal.svg"
        );
        // Only in hicolor: the closest fixed size at scale 2, 96 rather than 48.
        assert_eq!(
            file_of(lookup.find("example-browser", 44)),
            "96x96/apps/example-browser.png"
        );
        assert_eq!(
            file_of(lookup.find("example-browser", 24)),
            "48x48/apps/example-browser.png"
        );
        // Only in pixmaps.
        assert_eq!(
            file_of(lookup.find("example-editor", 88)),
            "data/pixmaps/example-editor.png"
        );
        assert_eq!(lookup.find("missing", 88), None);
    }

    #[test]
    fn our_icons_are_found_in_hicolor() {
        // The theme of sherlock-ui installed beside the fixtures, whose hicolor index describes
        // the folders, as the system's does.
        let ours = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sherlock-ui");
        let lookup = IconLookup::new(&[ours, data()], None, Some("Exemple"));
        for icon in sherlock_ui::app_icon::AppIcon::ALL {
            let found = lookup.find(icon.id(), 88);
            assert_eq!(
                file_of(found),
                format!("scalable/apps/{}.svg", icon.id()),
                "{icon:?}"
            );
        }
    }

    #[test]
    fn an_absolute_icon_is_taken_as_it_is() {
        let lookup = IconLookup::new(&[data()], None, None);
        let path = data().join("pixmaps/example-editor.png");
        assert_eq!(lookup.find(&path.to_string_lossy(), 88), Some(path));
        assert_eq!(lookup.find("/nonexistent/icon.png", 88), None);
        assert_eq!(lookup.themes(), ["hicolor"]);
    }

    /// Lot Q-69: the trash and the downloads folder are found in the theme's `Places` and
    /// `Status` folders, which the applications' lookup never reads.
    #[test]
    fn the_places_are_found_outside_the_applications() {
        let dir = std::env::temp_dir().join(format!("dock-places-{}", std::process::id()));
        let theme = dir.join("icons/SherlockOS");
        let write = |path: &str, text: &str| {
            let path = theme.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "index.theme",
            "[Icon Theme]\nName=SherlockOS\nDirectories=scalable/places,scalable/status\n\n\
             [scalable/places]\nSize=64\nContext=Places\nType=Scalable\n\n\
             [scalable/status]\nSize=64\nContext=Status\nType=Scalable\n",
        );
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
        write("scalable/places/user-trash.svg", svg);
        write("scalable/places/folder-download.svg", svg);
        write("scalable/status/user-trash-full.svg", svg);
        // In SherlockOS's theme, whatever theme is chosen (lot E-20).
        let lookup = IconLookup::new(std::slice::from_ref(&dir), None, Some("Exemple"));
        assert_eq!(lookup.find("user-trash", 64), None, "not an application");
        for (name, file) in [
            ("user-trash", "scalable/places/user-trash.svg"),
            ("user-trash-full", "scalable/status/user-trash-full.svg"),
            ("folder-download", "scalable/places/folder-download.svg"),
        ] {
            assert_eq!(file_of(lookup.find_place(name, 64)), file);
        }
        assert!(
            sherlock_ui::dock::place_icon("user-trash").is_none(),
            "none drawn yet"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_user_theme_is_read() {
        let config = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/config");
        assert_eq!(user_theme(&config).as_deref(), Some("Exemple"));
        assert_eq!(user_theme(&data()), None);
    }
}
