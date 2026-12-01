//! Lots UI-13 and UI-13d: SherlockOS's theme, made from its sources as `just icons` makes it
//! (the theme is not committed: it is made at the build and here). The sources' pixels are the
//! ones the manifest records, so that their lossless optimization changed nothing; some icons
//! made at some sizes have their sides, the same bytes twice; the session finds them first, a
//! place without a source takes SherlockOS's generic one, never another theme's (lot E-20), and an
//! application without one hicolor's.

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

    /// Lot UI-13e: each alias names an icon of the theme, never one of its own, and the theme
    /// links it to that icon's picture.
    #[test]
    fn the_aliases_link_to_their_icons() {
        let names: Vec<&str> = CONTEXTS
            .iter()
            .flat_map(|c| c.icons.iter().copied())
            .collect();
        for (alias, icon) in sherlockos::ALIASES {
            assert!(
                names.contains(&icon),
                "{alias}: {icon} is an icon of the theme"
            );
            assert!(!names.contains(&alias), "{alias}: not an icon of its own");
        }
        let theme = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("aliases");
        let _ = std::fs::remove_dir_all(&theme);
        let only = Only {
            names: Some(vec![String::from("application-x-yaml")]),
            sizes: Some(vec![16]),
        };
        make::build(&sources(), &theme, &only).unwrap();
        let folder = theme.join("16x16/mimetypes");
        for alias in ["application-yaml", "text-yaml", "text-x-yaml"] {
            let link = folder.join(format!("{alias}.png"));
            assert_eq!(
                std::fs::read_link(&link).unwrap(),
                Path::new("application-x-yaml.png")
            );
            assert!(link.is_file(), "{alias} resolves");
        }
        assert!(
            !folder.join("text-x-python3.png").exists(),
            "its icon not made"
        );
    }

    /// Lot UI-13e: the developer's files take their icons, through shared-mime-info's types
    /// (when the machine has the database) and SherlockOS's own patterns: a type names an icon
    /// of the theme, or an alias of one.
    #[test]
    fn the_developer_files_find_their_icons() {
        let names: Vec<&str> = CONTEXTS
            .iter()
            .flat_map(|c| c.icons.iter().copied())
            .collect();
        let empty = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("no-data");
        let system = Path::new("/usr/share");
        let dirs = mime_apps::Dirs {
            config_home: empty.clone(),
            config_dirs: Vec::new(),
            data_home: empty,
            data_dirs: vec![system.to_path_buf()],
        };
        let db = mime_apps::MimeDb::load(&dirs);
        let own = [
            "app.ts",
            "App.tsx",
            "Button.jsx",
            "Page.vue",
            "Card.svelte",
            ".gitignore",
            ".env",
            "Cargo.lock",
            "server.key",
        ];
        let standard = [
            "main.py",
            "Main.java",
            "Main.class",
            "app.jar",
            "main.rs",
            "main.go",
            "ci.yml",
            "Cargo.toml",
            "pom.xml",
            "Makefile",
            "CMakeLists.txt",
            "build.gradle",
            "cert.pem",
        ];
        let with_database = system.join("mime/globs2").is_file();
        let files = own.iter().chain(standard.iter().filter(|_| with_database));
        for file in files {
            let mime = db.type_of(Path::new(file), false);
            let icon = mime.replace('/', "-");
            let known = names.contains(&icon.as_str())
                || sherlockos::ALIASES.iter().any(|(alias, _)| *alias == icon);
            assert!(known, "{file}: {mime} has no icon in the theme");
        }
    }

    /// The icon of the theme a file of type `mime` shows: the first of its names (its own, the
    /// types it derives from, its generic family) the theme holds, an alias taken to its icon.
    fn theme_icon(db: &mime_apps::MimeDb, mime: &str) -> Option<&'static str> {
        db.icon_names(mime).iter().find_map(|name| {
            CONTEXTS
                .iter()
                .flat_map(|c| c.icons.iter().copied())
                .find(|icon| icon == name)
                .or_else(|| {
                    sherlockos::ALIASES
                        .iter()
                        .find(|(alias, _)| alias == name)
                        .map(|(_, icon)| *icon)
                })
        })
    }

    /// Lot E-20b: the author's fifth lot. Each type takes its own icon rather than `unknown` or
    /// the blank sheet of `text/plain`, by its type and, when the machine has shared-mime-info,
    /// by its file's name.
    #[test]
    fn the_fifth_lot_types_find_their_icons() {
        let system = Path::new("/usr/share");
        let empty = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("no-data");
        let dirs = mime_apps::Dirs {
            config_home: empty.clone(),
            config_dirs: Vec::new(),
            data_home: empty,
            data_dirs: vec![system.to_path_buf()],
        };
        let db = mime_apps::MimeDb::load(&dirs);
        let disk = "application-x-qemu-disk";
        let pgp = "application-pgp-encrypted";
        let contact = "x-office-address-book";
        let types = [
            ("application/x-qemu-disk", disk),
            ("application/x-virtualbox-vmdk", disk),
            ("application/x-vmdk-disk", disk),
            ("application/x-virtualbox-vdi", disk),
            ("application/x-virtualbox-vhdx", disk),
            ("application/x-apple-diskimage", disk),
            ("application/x-bittorrent", "application-x-bittorrent"),
            ("application/pgp-encrypted", pgp),
            ("application/pgp", pgp),
            ("text/vcard", contact),
            ("text/x-vcard", contact),
            ("message/rfc822", "message-rfc822"),
            ("application/epub+zip", "application-epub+zip"),
        ];
        for (mime, icon) in types {
            assert_eq!(theme_icon(&db, mime), Some(icon), "{mime}");
        }
        // `.gpg` and `.pgp` are also keys and signatures for shared-mime-info: by type only.
        let files = [
            ("debian.qcow2", disk),
            ("windows.vmdk", disk),
            ("windows.vdi", disk),
            ("outil.dmg", disk),
            ("archlinux.torrent", "application-x-bittorrent"),
            ("contact.vcf", contact),
            ("message.eml", "message-rfc822"),
            ("livre.epub", "application-epub+zip"),
        ];
        if system.join("mime/globs2").is_file() {
            for (file, icon) in files {
                let mime = db.type_of(Path::new(file), false);
                assert_eq!(theme_icon(&db, &mime), Some(icon), "{file}: {mime}");
            }
        }
    }

    /// Lot E-20b: the reductions of sherlock-ui's picture icons, built into it, are the ones the
    /// pipeline makes from their sources today.
    #[test]
    fn the_picture_icons_are_reduced_from_their_sources() {
        let folder =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sherlock-ui/icons/interface");
        let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("interface");
        let _ = std::fs::remove_dir_all(&out);
        let made = make::interface_icons(&folder, &out).unwrap();
        assert_eq!(
            made,
            [
                "warning",
                "information",
                "dock",
                "update",
                "shield",
                "chip",
                "package",
                "history",
                "bar"
            ]
        );
        for name in made {
            for side in sherlock_ui::icon::PICTURE_SIDES {
                let file = format!("{side}/{name}.png");
                let same = std::fs::read(folder.join(&file)).unwrap()
                    == std::fs::read(out.join(&file)).unwrap();
                assert!(same, "{file}: just icons-interface");
            }
        }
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
    /// music folder, and hicolor with a terminal.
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
        write("Autre/scalable/places/folder-music.svg", svg);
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
        let ours = sherlockos::lookup(&dirs, None);
        let apps = icon_theme::session_lookup(&dirs, None, Some("Autre"));
        // For what the desktop draws, neither « Autre » nor what an index inherits; for the
        // applications, SherlockOS's, hicolor, then « Autre ».
        assert_eq!(ours.themes(), [sherlockos::THEME]);
        assert_eq!(apps.themes(), [sherlockos::THEME, "hicolor", "Autre"]);
        for context in &CONTEXTS {
            for name in context.icons {
                let found = ours.find(name, 48, 2);
                if names.iter().any(|n| n == name) {
                    let found = found.expect("in the theme");
                    assert_eq!(theme_of(&found), sherlockos::THEME, "{name}");
                    assert!(found.ends_with(format!("48x48@2/{}/{name}.png", context.folder)));
                } else {
                    assert_eq!(found, None, "{name}: not made");
                }
            }
        }
        // « Autre » has the music folder: SherlockOS's generic folder shows instead.
        let music = sherlockos::find_first(&ours, ["folder-music", "folder"], 48, 2).unwrap();
        assert!(music.ends_with("SherlockOS/48x48@2/places/folder.png"));
        assert_eq!(
            theme_of(&apps.find("terminal", 48, 2).expect("hicolor's")),
            "hicolor"
        );
        // Its Evidence wins over hicolor's; at a size it does not have, the closest.
        let evidence = apps.find("evidence", 40, 1).unwrap();
        assert_eq!(theme_of(&evidence), sherlockos::THEME);
        // The scalable picture at a size past the fixed ones.
        let big = apps.find("evidence", 900, 1).unwrap();
        assert!(
            big.ends_with("scalable/apps/evidence.svg"),
            "{}",
            big.display()
        );
        let _ = std::fs::remove_dir_all(&data);
    }
}
