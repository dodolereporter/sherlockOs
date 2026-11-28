//! Lot UI-13: SherlockOS's theme as `assets/icons/sherlockos/` holds it. Each icon with a source
//! in `assets/icons/source/` is in the theme at every size and scale, and the session finds it
//! there first; an icon without one falls back to the user's theme, then to hicolor.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use icon_theme::sherlockos::{self, CONTEXTS, SIZES};

    fn assets() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons")
    }

    /// The names that have a source picture.
    fn drawn() -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(assets().join("source"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "png"))
            .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_theme_holds_every_source_at_every_size_and_its_index_is_current() {
        let theme = assets().join("sherlockos");
        let index = std::fs::read_to_string(theme.join("index.theme")).unwrap();
        assert_eq!(index, sherlockos::index_theme(), "just icons");
        let names = drawn();
        assert!(names.len() >= 7, "the applications' icons are there");
        for name in &names {
            let context = sherlockos::context_of(name).expect("a name of the theme");
            for size in SIZES {
                for &scale in sherlockos::scales(size) {
                    let file = theme
                        .join(sherlockos::size_folder(size, scale))
                        .join(context.folder)
                        .join(format!("{name}.png"));
                    let picture = image_side(&file);
                    assert_eq!(picture, size * scale, "{}", file.display());
                }
            }
        }
    }

    /// The side a PNG's header declares.
    fn image_side(file: &Path) -> u32 {
        let bytes = std::fs::read(file).unwrap();
        u32::from_be_bytes(bytes[16..20].try_into().unwrap())
    }

    /// A data folder: SherlockOS's theme as installed, a theme « Autre » of the user's with a
    /// trash, and hicolor with a terminal.
    fn data(name: &str) -> PathBuf {
        let data = std::env::temp_dir().join(format!("icon-theme-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let icons = data.join("icons");
        std::fs::create_dir_all(&icons).unwrap();
        std::os::unix::fs::symlink(assets().join("sherlockos"), icons.join("SherlockOS")).unwrap();
        let write = |path: &str, text: &str| {
            let path = icons.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
        write(
            "Autre/index.theme",
            "[Icon Theme]\nName=Autre\nInherits=hicolor\nDirectories=scalable/places\n\n\
             [scalable/places]\nSize=64\nContext=Places\nType=Scalable\n",
        );
        write("Autre/scalable/places/user-trash.svg", svg);
        write(
            "hicolor/index.theme",
            "[Icon Theme]\nName=Hicolor\nDirectories=scalable/apps\n\n\
             [scalable/apps]\nSize=128\nMinSize=8\nMaxSize=512\nContext=Applications\n\
             Type=Scalable\n",
        );
        write("hicolor/scalable/apps/terminal.svg", svg);
        write("hicolor/scalable/apps/evidence.svg", svg);
        data
    }

    /// The theme folder a found file is in, under `icons/`.
    fn theme_of(found: &Path) -> String {
        let parts: Vec<_> = found.iter().map(|p| p.to_string_lossy()).collect();
        let at = parts.iter().position(|p| p == "icons").unwrap();
        parts[at + 1].to_string()
    }

    #[test]
    fn each_name_resolves_in_the_theme_and_a_missing_one_falls_back() {
        let data = data("session");
        let dirs = [data.clone()];
        let names = drawn();
        for user in [Some("Autre"), None] {
            let lookup = icon_theme::session_lookup(&dirs, None, user);
            assert_eq!(lookup.themes()[0], sherlockos::THEME, "first, {user:?}");
            for context in &CONTEXTS {
                for name in context.icons {
                    let found = lookup.find(name, 48, 2);
                    if names.iter().any(|n| n == name) {
                        let found = found.expect("in the theme");
                        assert_eq!(theme_of(&found), sherlockos::THEME, "{name}");
                        assert!(found.ends_with(format!("48x48@2/{}/{name}.png", context.folder)));
                    } else if *name == "user-trash" && user.is_some() {
                        assert_eq!(theme_of(&found.expect("the user's")), "Autre");
                    } else if *name == "terminal" {
                        assert_eq!(theme_of(&found.expect("hicolor's")), "hicolor");
                    }
                }
            }
            // Its Evidence wins over hicolor's; at a size it does not have, the closest.
            let evidence = lookup.find("evidence", 40, 1).unwrap();
            assert_eq!(theme_of(&evidence), sherlockos::THEME);
            // The scalable picture at a size past the fixed ones.
            let big = lookup.find("evidence", 900, 1).unwrap();
            assert!(
                big.ends_with("scalable/apps/evidence.svg"),
                "{}",
                big.display()
            );
        }
        // The user's theme follows SherlockOS's, before what SherlockOS inherits.
        let lookup = icon_theme::session_lookup(&dirs, None, Some("Autre"));
        assert_eq!(lookup.themes(), ["SherlockOS", "Autre", "hicolor"]);
        let _ = std::fs::remove_dir_all(&data);
    }
}
