//! Lots UI-13 and UI-13d: SherlockOS's theme, made from its sources as `just icons` makes it
//! (the theme is not committed: it is made at the build and here). The sources' pixels are the
//! ones the manifest records, so that their lossless optimization changed nothing; some icons
//! made at some sizes have their sides, the same bytes twice; the session finds them first, and
//! an icon without a source falls back to the user's theme, then to hicolor.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use icon_theme::make::{self, Only};
    use icon_theme::sherlockos::{self, CONTEXTS};

    fn sources() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/source")
    }

    /// The names that have a source picture.
    fn drawn() -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(sources())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "png"))
            .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The icons the tests make: one of each family, at two sizes.
    const MADE: [&str; 5] = [
        "evidence",
        "folder",
        "application-pdf",
        "user-trash",
        "avatar-default",
    ];
    const MADE_SIZES: [u32; 2] = [16, 48];

    /// The theme made in `dir`, as `just icons` makes it, for `MADE` at `MADE_SIZES`.
    fn theme(dir: &str) -> PathBuf {
        let theme = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(dir);
        let _ = std::fs::remove_dir_all(&theme);
        let only = Only {
            names: Some(MADE.map(String::from).to_vec()),
            sizes: Some(MADE_SIZES.to_vec()),
        };
        let report = make::build(&sources(), &theme, &only).unwrap();
        assert_eq!(report.made.len(), MADE.len());
        theme
    }

    #[test]
    fn the_sources_have_the_pixels_of_the_manifest() {
        let recorded = std::fs::read_to_string(sources().join(make::MANIFEST)).unwrap();
        assert_eq!(
            make::pixel_manifest(&sources()).unwrap(),
            recorded,
            "just icons-manifest"
        );
        // The theme is complete: every name it expects has its picture.
        let pictures = drawn();
        for name in sherlockos::CONTEXTS.iter().flat_map(|c| c.icons.iter()) {
            assert!(pictures.iter().any(|p| p == name), "{name}: its picture");
        }
        for name in drawn() {
            assert!(
                sherlockos::context_of(&name).is_some(),
                "{name}: a name of the theme"
            );
        }
    }

    #[test]
    fn the_theme_is_made_at_each_size_and_the_same_twice() {
        let first = theme("theme-first");
        let second = theme("theme-second");
        let index = std::fs::read_to_string(first.join("index.theme")).unwrap();
        assert_eq!(index, sherlockos::index_theme());
        for name in MADE {
            let context = sherlockos::context_of(name).unwrap();
            for size in MADE_SIZES {
                for &scale in sherlockos::scales(size) {
                    let file = PathBuf::from(sherlockos::size_folder(size, scale))
                        .join(context.folder)
                        .join(format!("{name}.png"));
                    assert_eq!(
                        image_side(&first.join(&file)),
                        size * scale,
                        "{}",
                        file.display()
                    );
                    let same = std::fs::read(first.join(&file)).unwrap()
                        == std::fs::read(second.join(&file)).unwrap();
                    assert!(same, "{} differs between two builds", file.display());
                }
            }
        }
        assert!(first.join("scalable/apps/evidence.svg").is_file());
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
        std::os::unix::fs::symlink(theme(&format!("theme-{name}")), icons.join("SherlockOS"))
            .unwrap();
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
        let names: Vec<String> = MADE.map(String::from).to_vec();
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
