//! Files dropped on the dock (lot D-21n): what each icon does with them, the copies into the
//! stack, the trash, and the icon under dragged files, ringed or dimmed (`dock-drop-*`).

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use dock::app::{Dock, Message, Sources};
    use dock::dnd::{Dragged, Event};
    use dock::drop::{self, Action};
    use dock::entry::{Catalog, DesktopEntry};
    use dock::icons::IconLookup;
    use dock::items::Kind;
    use dock::windows::{Placeholder, Recorder};
    use dock_config::DockConfig;
    use iced::widget::container;
    use iced::window::Id;
    use iced::{Element, Length, Point};
    use iced_test::simulator::Simulator;
    use sherlock_ui::theme;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dock-drop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn editor(mime: &str) -> DesktopEntry {
        let text = format!(
            "[Desktop Entry]\nType=Application\nName=Éditeur\nExec=editor %F\nMimeType={mime}\n"
        );
        DesktopEntry::parse("editor", Path::new("/x/editor.desktop"), &text).unwrap()
    }

    fn file(path: &str, types: &[&str]) -> Dragged {
        Dragged {
            path: PathBuf::from(path),
            types: types.iter().map(|t| (*t).to_owned()).collect(),
        }
    }

    #[test]
    fn each_icon_says_what_it_does_with_files() {
        let notes = file("/home/me/notes.rs", &["text/rust", "text/plain"]);
        let photo = file("/home/me/photo.png", &["image/png"]);
        let text_editor = Kind::App(Box::new(editor("text/plain;")));
        // An application opens what it declares, or what derives from it; all of them or none.
        assert!(matches!(
            drop::action(&text_editor, std::slice::from_ref(&notes)),
            Some(Action::OpenWith(_))
        ));
        assert_eq!(
            drop::action(&text_editor, std::slice::from_ref(&photo)),
            None
        );
        assert_eq!(
            drop::action(&text_editor, &[notes.clone(), photo.clone()]),
            None
        );
        // The trash takes anything; the stack what is not in its folder already.
        assert_eq!(
            drop::action(&Kind::Trash(false), std::slice::from_ref(&photo)),
            Some(Action::Trash)
        );
        let downloads = PathBuf::from("/home/me/Downloads");
        let stack = Kind::Stack(downloads.clone());
        assert_eq!(
            drop::action(&stack, &[photo]),
            Some(Action::CopyInto(downloads))
        );
        let inside = file("/home/me/Downloads/a.zip", &["application/zip"]);
        assert_eq!(drop::action(&stack, &[inside]), None);
        // Sherlock, the Applications button, nothing read yet: refused.
        assert_eq!(
            drop::action(&Kind::Sherlock, std::slice::from_ref(&notes)),
            None
        );
        assert_eq!(drop::action(&Kind::Applications, &[notes]), None);
        assert_eq!(drop::action(&text_editor, &[]), None);
    }

    #[test]
    fn copies_into_the_stack_never_replace_a_file() {
        let from = temp("from");
        let into = temp("into");
        std::fs::write(from.join("rapport.pdf"), "a").unwrap();
        std::fs::write(from.join("LISEZMOI"), "b").unwrap();
        std::fs::create_dir(from.join("dossier")).unwrap();
        let paths = [
            from.join("rapport.pdf"),
            from.join("LISEZMOI"),
            from.join("dossier"),
        ];
        assert_eq!(
            drop::copy_into(&paths, &into),
            2,
            "a folder is left to Evidence"
        );
        assert_eq!(drop::copy_into(&paths[..2], &into), 2);
        for name in ["rapport.pdf", "rapport (2).pdf", "LISEZMOI", "LISEZMOI (2)"] {
            assert!(into.join(name).is_file(), "{name}");
        }
        assert!(from.join("rapport.pdf").is_file(), "copied, not moved");
        let _ = std::fs::remove_dir_all(&from);
        let _ = std::fs::remove_dir_all(&into);
    }

    #[test]
    fn files_dropped_on_the_trash_go_to_the_trash() {
        let home = temp("trash");
        let file = home.join("brouillon.txt");
        std::fs::write(&file, "x").unwrap();
        let bin = evidence::trash::Trash::at(&home.join("Trash"));
        assert_eq!(drop::trash(std::slice::from_ref(&file), &bin), 1);
        assert!(!file.exists());
        assert!(home.join("Trash/files/brouillon.txt").exists());
        assert!(home.join("Trash/info/brouillon.txt.trashinfo").exists());
        let _ = std::fs::remove_dir_all(&home);
    }

    fn sources() -> Sources {
        let data = fixtures().join("data");
        Sources {
            catalog: Catalog::load(std::slice::from_ref(&data)),
            lookup: IconLookup::new(std::slice::from_ref(&data), None, Some("Exemple")),
            config: DockConfig::default(),
            config_path: None,
            pinned: ["org.example.Files", "example-editor"]
                .map(String::from)
                .to_vec(),
            data_dirs: vec![data],
            home: None,
            gtk_theme: None,
            control: std::sync::Arc::new(Recorder::default()),
            applications: false,
        }
    }

    fn capture(dock: &Dock, name: &str) {
        let size = (dock.surface_size.width, dock.surface_size.height);
        let view: Element<'_, Message> = container(dock.view_dock())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::desktop)
            .into();
        let mut ui = Simulator::with_size(dock::settings(), size, view);
        let snapshot = ui.snapshot(&theme::theme()).unwrap();
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
        assert!(snapshot.matches_image(&path).unwrap());
    }

    /// Files dragged over the editor, which opens text, then over the files manager, which
    /// does not say it does, then over the trash: ringed, dimmed, ringed; the source told each
    /// time it changes. `dock-drop-takes`, `dock-drop-refuses`, `dock-drop-trash`.
    #[test]
    fn the_icon_under_dragged_files_says_whether_it_takes_them() {
        let mut dock = Dock::new(sources());
        let Placeholder(windows) = Placeholder::new("", None);
        let _ = dock.update(Message::Windows(windows));
        let _ = dock.update(Message::Surface(Id::unique()));
        let _ = dock.update(Message::Trash(true));
        let _ = dock.tick(Duration::from_secs(5));
        let index = |dock: &Dock, f: &dyn Fn(&Kind) -> bool| {
            dock.items.iter().position(|i| f(&i.kind)).unwrap()
        };
        let editor = index(
            &dock,
            &|k| matches!(k, Kind::App(a) if a.id == "example-editor"),
        );
        let files = index(
            &dock,
            &|k| matches!(k, Kind::App(a) if a.id == "org.example.Files"),
        );
        let trash = index(&dock, &|k| matches!(k, Kind::Trash(_)));
        let center = |dock: &Dock, i: usize| -> Point { dock.layout(dock.now()).icons[i].center() };
        let notes = file("/home/me/notes.txt", &["text/plain"]);
        let _ = dock.update(Message::Dnd(Event::FilesKnown(vec![notes])));
        for (at, takes, name) in [
            (editor, true, "dock-drop-takes"),
            (files, false, "dock-drop-refuses"),
            (trash, true, "dock-drop-trash"),
        ] {
            let point = center(&dock, at);
            let _ = dock.update(Message::Dnd(Event::FilesOver(point.x, point.y)));
            let target = dock.file_drop.as_ref().and_then(|d| d.target.clone());
            let (i, action) = target.unwrap();
            assert_eq!((i, action.is_some()), (at, takes), "{name}");
            let _ = dock.tick(dock.now() + Duration::from_secs(1));
            capture(&dock, name);
        }
        // Dropped on the trash: taken there (the files do not exist here: nothing moves).
        let _ = dock.update(Message::Dnd(Event::FilesDropped(vec![PathBuf::from(
            "/nonexistent/notes.txt",
        )])));
        assert!(dock.file_drop.is_none());
        // Gone elsewhere: nothing left.
        let _ = dock.update(Message::Dnd(Event::FilesLeft));
        assert!(dock.file_drop.is_none());
    }
}
