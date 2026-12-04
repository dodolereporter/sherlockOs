//! Headless end-to-end scenarios: each test drives the application with the keyboard on a
//! temporary folder, runs the tasks it starts as iced would, and checks the disk. The trash
//! lives in the temporary folder, never in the author's own.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures::StreamExt;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::{Event, Pixels, Settings, Task};
use iced_runtime::Action;
use iced_test::simulator;
use sherlock_ui::color::{self, Palette, Theme};
use sherlock_ui::{metrics, theme, typography};

use crate::app::{App, Config, Location, Message};
use crate::places;
use crate::testing::TempDir;
use crate::trash::Trash;

/// A temporary home folder: `projet/` with `src/`, `a.txt` and `.cache`.
struct Bench {
    tmp: TempDir,
    app: App,
}

impl Bench {
    fn new(name: &str) -> Self {
        let tmp = TempDir::new(name);
        let project = tmp.path().join("projet");
        fs::create_dir_all(project.join("src")).expect("folders");
        fs::write(project.join("a.txt"), "contenu de a").expect("write");
        fs::write(project.join(".cache"), "").expect("write");
        let config = Config {
            home: tmp.path().to_path_buf(),
            start: project,
            start_trash: false,
            favorites: places::favorites(tmp.path(), None),
            faces: places::faces(tmp.path(), None),
            trash: Some(Trash::at(&tmp.path().join("donnees/Trash"))),
            measure: None,
            maximized: false,
            devices: None,
            watch_devices: false,
            xdg: None,
            desktops: Vec::new(),
            locales: Vec::new(),
            thumbnails: None,
        };
        let (mut app, task) = App::new(config);
        drain(&mut app, task);
        Self { tmp, app }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.tmp.path().join(relative)
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            text,
            repeat,
            ..
        }) = simulator::press_key(key, None)
        else {
            unreachable!("press_key returns a key press");
        };
        let event = keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            modifiers,
            text,
            repeat,
        };
        self.send(Message::Key(event));
    }

    fn press(&mut self, key: Named) {
        self.key(Key::Named(key), Modifiers::empty());
    }

    fn ctrl(&mut self, letter: &str) {
        self.key(Key::Character(letter.into()), Modifiers::CTRL);
    }

    fn send(&mut self, message: Message) {
        let task = self.app.update(message);
        drain(&mut self.app, task);
    }

    fn names(&self) -> Vec<&str> {
        self.app.entries.iter().map(|e| e.name.as_str()).collect()
    }

    fn selected(&self) -> Vec<&str> {
        self.app
            .selection
            .iter()
            .map(|i| self.app.entries[i].name.as_str())
            .collect()
    }

    /// Clicks the named item, the pointer kept still: pressed, then released.
    fn click(&mut self, name: &str) {
        let index = self.names().iter().position(|n| *n == name);
        let index = index.unwrap_or_else(|| panic!("{name} not found"));
        self.send(Message::Click(index));
        self.send(Message::Released);
    }

    /// Puts the cursor on the named item, with the keyboard.
    fn select(&mut self, name: &str) {
        self.press(Named::Home);
        while self.selected() != [name] {
            let before = self.app.selection.cursor();
            self.press(Named::ArrowDown);
            assert_ne!(before, self.app.selection.cursor(), "{name} not found");
        }
    }
}

/// Runs the tasks as iced would, until none is left. Widget operations (focus, scrolling),
/// the clipboard and the window have no screen here.
pub(crate) fn drain(app: &mut App, task: Task<Message>) {
    let mut queue = vec![task];
    while let Some(task) = queue.pop() {
        let Some(stream) = iced_runtime::task::into_stream(task) else {
            continue;
        };
        // Every other action is dropped as it comes: a widget operation (the places of the
        // sidebar, lot E-19) only ends its stream once its sender is gone.
        let mut messages = Vec::new();
        futures::executor::block_on(stream.for_each(|action| {
            if let Action::Output(message) = action {
                messages.push(message);
            }
            futures::future::ready(())
        }));
        for message in messages {
            queue.push(app.update(message));
        }
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("read")
}

/// Two quick clicks open an item, selected or not; the first one selects it (lot Q-13).
#[test]
fn double_click_opens_an_item_selected_or_not() {
    let mut bench = Bench::new("double-click");
    let project = Location::Folder(bench.path("projet"));
    let src = Location::Folder(bench.path("projet/src"));
    assert!(bench.selected().is_empty());
    bench.click("src");
    assert_eq!(bench.selected(), ["src"]);
    assert_eq!(bench.app.location, project);
    bench.click("src");
    assert_eq!(bench.app.location, src);

    // Already selected.
    bench.press(Named::Backspace);
    assert_eq!(bench.selected(), ["src"]);
    bench.click("src");
    bench.click("src");
    assert_eq!(bench.app.location, src);
}

/// Slow clicks, or quick clicks on two items, open nothing.
#[test]
fn slow_clicks_or_two_items_open_nothing() {
    let mut bench = Bench::new("two-clicks");
    let project = Location::Folder(bench.path("projet"));
    bench.click("a.txt");
    bench.click("src");
    assert_eq!(bench.selected(), ["src"]);
    assert_eq!(bench.app.location, project);
    std::thread::sleep(sherlock_ui::decorations::DOUBLE_CLICK + Duration::from_millis(50));
    bench.click("src");
    assert_eq!(bench.app.location, project);
}

#[test]
fn keyboard_navigates_folders() {
    let mut bench = Bench::new("navigation");
    assert_eq!(bench.names(), ["src", "a.txt"]);
    bench.press(Named::ArrowDown);
    assert_eq!(bench.selected(), ["src"]);
    bench.press(Named::Enter);
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/src"))
    );
    // Backspace goes up and keeps the folder we came from selected.
    bench.press(Named::Backspace);
    assert_eq!(bench.app.location, Location::Folder(bench.path("projet")));
    assert_eq!(bench.selected(), ["src"]);
    // Alt+Left goes back in history, Alt+Right goes forward again.
    bench.key(Key::Named(Named::ArrowLeft), Modifiers::ALT);
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/src"))
    );
    bench.key(Key::Named(Named::ArrowRight), Modifiers::ALT);
    assert_eq!(bench.app.location, Location::Folder(bench.path("projet")));
    // Ctrl+H shows hidden files, then hides them.
    bench.ctrl("h");
    assert_eq!(bench.names(), ["src", ".cache", "a.txt"]);
    bench.ctrl("h");
    assert_eq!(bench.names(), ["src", "a.txt"]);
    // Search filters, Escape clears it.
    bench.send(Message::Search("A.T".into()));
    assert_eq!(bench.names(), ["a.txt"]);
    bench.press(Named::Escape);
    assert_eq!(bench.names(), ["src", "a.txt"]);
}

#[test]
fn copy_paste_then_cut_paste_with_the_keyboard() {
    let mut bench = Bench::new("clipboard");
    bench.select("a.txt");
    bench.ctrl("c");
    bench.select("src");
    bench.press(Named::Enter);
    bench.ctrl("v");
    assert_eq!(read(&bench.path("projet/src/a.txt")), "contenu de a");
    assert_eq!(read(&bench.path("projet/a.txt")), "contenu de a");
    // The pasted copy is selected.
    assert_eq!(bench.selected(), ["a.txt"]);
    // Pasting a second time in the same place asks (lot E-11); keeping both does not touch
    // the first file.
    bench.ctrl("v");
    assert!(bench.app.pending_paste.is_some());
    bench.send(Message::TakenChoice(Some(
        crate::transfer_job::Taken::KeepBoth,
    )));
    assert_eq!(bench.names(), ["a (copie).txt", "a.txt"]);

    // Cutting into a folder that already has this name, skipped: nothing is overwritten.
    bench.select("a.txt");
    fs::write(bench.path("projet/src/a.txt"), "modifié").expect("write");
    bench.ctrl("x");
    bench.press(Named::Backspace);
    bench.ctrl("v");
    bench.send(Message::TakenChoice(Some(crate::transfer_job::Taken::Skip)));
    assert_eq!(read(&bench.path("projet/src/a.txt")), "modifié");
    assert_eq!(read(&bench.path("projet/a.txt")), "contenu de a");

    // Cutting then pasting elsewhere moves.
    bench.select("src");
    bench.press(Named::Enter);
    bench.select("a (copie).txt");
    bench.ctrl("x");
    bench.press(Named::Backspace);
    bench.ctrl("v");
    assert!(!bench.path("projet/src/a (copie).txt").exists());
    assert!(bench.path("projet/a (copie).txt").exists());
    // A cut item is pasted only once.
    bench.ctrl("v");
    assert_eq!(bench.names(), ["src", "a (copie).txt", "a.txt"]);

    // Ctrl+D duplicates alongside.
    bench.select("a.txt");
    bench.ctrl("d");
    assert!(bench.path("projet/a (copie 2).txt").exists());
}

#[test]
fn rename_and_create_a_folder_with_the_keyboard() {
    let mut bench = Bench::new("rename");
    bench.select("a.txt");
    bench.press(Named::F2);
    assert_eq!(
        bench.app.renaming.as_ref().map(|(_, n)| n.as_str()),
        Some("a.txt")
    );
    bench.send(Message::RenameInput("notes.txt".into()));
    bench.send(Message::RenameSubmit);
    assert!(bench.app.renaming.is_none());
    assert_eq!(read(&bench.path("projet/notes.txt")), "contenu de a");
    assert_eq!(bench.selected(), ["notes.txt"]);

    // A taken name is refused with a message.
    bench.press(Named::F2);
    bench.send(Message::RenameInput("src".into()));
    bench.send(Message::RenameSubmit);
    assert!(bench.app.notice.as_ref().is_some_and(|n| n.error));
    assert!(bench.path("projet/notes.txt").exists());

    // Ctrl+Shift+N creates a folder and immediately offers to name it.
    bench.key(
        Key::Character("N".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    assert!(bench.path("projet/Nouveau dossier").is_dir());
    assert_eq!(bench.selected(), ["Nouveau dossier"]);
    assert!(bench.app.renaming.is_some());
    bench.press(Named::Escape);
    assert!(bench.app.renaming.is_none());
}

#[test]
fn trash_discards_restores_and_empties_with_confirmation() {
    let mut bench = Bench::new("trash");
    let trash = Trash::at(&bench.path("donnees/Trash"));
    bench.select("a.txt");
    bench.press(Named::Delete);
    assert!(!bench.path("projet/a.txt").exists());
    assert_eq!(trash.list().expect("trash").len(), 1);
    assert_eq!(bench.names(), ["src"]);

    // In the trash, the right-click menu restores, with the keyboard.
    bench.send(Message::Go(Location::Trash));
    assert_eq!(bench.names(), ["a.txt"]);
    bench.select("a.txt");
    bench.key(Key::Named(Named::F10), Modifiers::SHIFT);
    assert!(bench.app.menu.is_some());
    bench.press(Named::ArrowDown);
    bench.press(Named::Enter);
    assert!(bench.app.menu.is_none());
    assert_eq!(read(&bench.path("projet/a.txt")), "contenu de a");
    assert!(bench.names().is_empty());

    // Emptying asks for confirmation: Escape cancels, nothing is deleted.
    bench.send(Message::Go(Location::Folder(bench.path("projet"))));
    bench.select("a.txt");
    bench.press(Named::Delete);
    bench.send(Message::Go(Location::Trash));
    bench.send(Message::Run(crate::app::Command::EmptyTrash));
    assert!(bench.app.confirm_empty);
    bench.press(Named::Escape);
    assert!(!bench.app.confirm_empty);
    assert_eq!(trash.list().expect("trash").len(), 1);
    bench.send(Message::Run(crate::app::Command::EmptyTrash));
    bench.send(Message::ConfirmEmpty);
    assert!(trash.list().expect("trash").is_empty());
    assert!(bench.names().is_empty());
}

#[test]
fn right_click_menu_is_driven_by_the_keyboard() {
    let mut bench = Bench::new("menu");
    bench.select("a.txt");
    bench.key(Key::Named(Named::ContextMenu), Modifiers::empty());
    let menu = bench.app.menu.clone().expect("menu open");
    assert!(menu.on_selection);
    // Open, then Open with: the right arrow opens the submenu.
    bench.press(Named::ArrowDown);
    bench.press(Named::ArrowDown);
    bench.press(Named::ArrowRight);
    assert!(bench.app.menu.as_ref().is_some_and(|m| m.submenu.is_some()));
    bench.press(Named::ArrowLeft);
    assert!(bench.app.menu.as_ref().is_some_and(|m| m.submenu.is_none()));
    bench.press(Named::Escape);
    assert!(bench.app.menu.is_none());
    // The menu stays inside the window.
    bench.send(Message::Cursor(iced::Point::new(10_000.0, 10_000.0)));
    bench.send(Message::RightClick(None));
    let menu = bench.app.menu.clone().expect("menu open");
    assert!(!menu.on_selection);
    assert!(menu.at.x + metrics::CONTEXT_MENU_WIDTH <= bench.app.size.width);
}

/// A folder like the mock-up's: a git repository with a modified file, a new one and an
/// ignored folder.
fn mockup_folder() -> (TempDir, PathBuf) {
    let tmp = TempDir::new("mockup");
    let dir = tmp.path().join("Projets/compositeur");
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args([
                "-c",
                "user.name=Essai",
                "-c",
                "user.email=essai@example.invalid",
            ])
            .args(args)
            .output()
            .expect("git is installed")
            .status
            .success();
        assert!(ok, "git {args:?}");
    };
    for sub in ["src", "docs", "essais", "target"] {
        fs::create_dir_all(dir.join(sub)).expect("folder");
    }
    for (name, content) in [
        (".gitignore", "target/\n"),
        ("Cargo.toml", "[package]\nname = \"compositeur\"\n"),
        ("Cargo.lock", "# Cargo.lock\n"),
        ("justfile", "verifier:\n    cargo test\n"),
        ("README.md", "# Compositeur\n"),
        ("rust-toolchain.toml", "[toolchain]\n"),
        ("src/main.rs", "fn main() {}\n"),
        ("docs/index.md", "# Docs\n"),
        ("essais/a.rs", "\n"),
    ] {
        fs::write(dir.join(name), content).expect("write");
    }
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "initial"]);
    fs::write(dir.join("src/main.rs"), "fn main() { todo!() }\n").expect("write");
    fs::write(dir.join("target/sortie"), "").expect("write");
    let docker = "FROM rust:1 AS build\nWORKDIR /src\nCOPY . .\nRUN cargo build --release\n";
    fs::write(dir.join("Dockerfile"), docker).expect("write");
    (tmp, dir)
}

/// Capture of the window, git status read, Dockerfile selected, menu and submenu open, in
/// `target/tmp/evidence-tiny-skia.png`. Compare it by eye with the mock-up: see
/// docs/evidence.md.
#[test]
fn window_renders_headless() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let (tmp, dir) = mockup_folder();
    let config = Config {
        home: tmp.path().to_path_buf(),
        start: dir.clone(),
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: Some(Trash::at(&tmp.path().join("donnees/Trash"))),
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: None,
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    };
    let (mut app, task) = App::new(config);
    drain(&mut app, task);
    let docker = app
        .entries
        .iter()
        .position(|e| e.name == "Dockerfile")
        .expect("Dockerfile listed");
    let (width, height) = metrics::REFERENCE_WINDOW;
    for message in [
        Message::Click(docker),
        Message::Cursor(iced::Point::new(450.0, 406.0)),
        Message::RightClick(Some(docker)),
        Message::Submenu(Some(crate::app::Sub::OpenWith)),
    ] {
        let task = app.update(message);
        drain(&mut app, task);
    }
    app.settle();

    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let mut ui = simulator::Simulator::with_size(settings.clone(), (width, height), app.view());
    let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
    // Like `CARGO_TARGET_TMPDIR`, which Cargo only gives to integration tests.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    fs::create_dir_all(&dir).expect("captures folder");
    let path = dir.join("evidence.png");
    // Named after the renderer: `tiny-skia`, or `wgpu` with `ICED_TEST_BACKEND=wgpu`.
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    let written = path.with_file_name(format!("evidence-{renderer}.png"));
    let _ = fs::remove_file(&written);
    assert!(snapshot.matches_image(&path).expect("writing the capture"));
    println!("capture: {}", written.display());

    // The open menu and its submenu are drawn whole: every entry row of both shows the menu
    // glass, never the black block a misdrawn shadow left (review 3), and the submenu stands
    // beside the menu without covering it.
    let picture = ::image::open(&written).expect("capture").to_rgb8();
    let scale = picture.width() as f32 / width;
    let menu = app.menu.clone().expect("menu open");
    let main_items = app.menu_items(menu.on_selection);
    let sub_items = app.submenu_items(crate::app::Sub::OpenWith);
    let check = |left: f32, top: f32, items: &[crate::app::MenuItem], what: &str| {
        let mut y = top + metrics::MENU_PADDING + metrics::BORDER_WIDTH;
        for item in items {
            let row = match item {
                crate::app::MenuItem::Separator => {
                    2.0 * metrics::MENU_SEPARATOR_MARGIN.0 + metrics::BORDER_WIDTH
                }
                _ => metrics::MENU_ITEM_HEIGHT,
            };
            if !matches!(item, crate::app::MenuItem::Separator) {
                // Near the right edge of the row, where no text is drawn.
                let x = ((left + 8.0) * scale) as u32;
                let pixel = picture.get_pixel(x, ((y + row / 2.0) * scale) as u32);
                assert!(
                    pixel[2] > 40,
                    "{what}: row at {y} is too dark, {pixel:?}: the menu is not drawn whole"
                );
            }
            y += row;
        }
    };
    check(menu.at.x, menu.at.y, &main_items, "menu");
    let sub_at = crate::menu::submenu_at(&menu, &main_items, &sub_items, app.size);
    assert!(
        sub_at.x >= menu.at.x + metrics::CONTEXT_MENU_WIDTH,
        "submenu overlaps the menu"
    );
    check(sub_at.x, sub_at.y, &sub_items, "submenu");

    // The same window in the light theme, `evidence-light-<renderer>.png`, to compare with
    // FichiersClair.
    color::set_active(Theme::Light);
    let mut ui = simulator::Simulator::with_size(settings.clone(), (width, height), app.view());
    let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
    let light = written.with_file_name(format!("evidence-light-{renderer}.png"));
    let _ = fs::remove_file(&light);
    assert!(
        snapshot
            .matches_image(dir.join("evidence-light.png"))
            .expect("writing")
    );
    let picture = ::image::open(&light).expect("capture").to_rgb8();
    assert!(
        picture.get_pixel(4, picture.height() / 2)[0] > 200,
        "a light window"
    );
    color::set_active(Theme::Dark);

    // A click on a menu entry runs its command.
    let messages: Vec<_> = {
        let mut ui = simulator::Simulator::with_size(settings, (width, height), app.view());
        ui.click("Dupliquer").expect("entry found");
        ui.into_messages().collect()
    };
    assert!(
        matches!(
            messages.as_slice(),
            [Message::Run(crate::app::Command::Duplicate)]
        ),
        "{messages:?}"
    );
}

#[test]
fn a_new_theme_fades_the_window() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let mut bench = Bench::new("theme");
    let _ = bench.app.update(Message::Theme(Theme::Dark));
    let start = std::time::Instant::now();
    let _ = bench.app.update(Message::Theme(Theme::Light));
    assert!(
        bench.app.animating(bench.app.now()),
        "frames are asked for the fade"
    );
    let fade = sherlock_ui::motion::THEME_FADE;
    let _ = bench.app.update(Message::Frame(start + fade / 3));
    assert_ne!(color::palette(), &Palette::DARK);
    assert_ne!(color::palette(), &Palette::LIGHT);
    let _ = bench.app.update(Message::Frame(start + fade * 2));
    assert_eq!(color::palette(), &Palette::LIGHT);
    assert_eq!(theme::palette(&theme::window_theme()), &Palette::LIGHT);
    color::set_active(Theme::Dark);
}

/// Captures of the title bar, dark and light, in `target/tmp/evidence-header-<theme>.png`:
/// the badge on the left is the icon of Evidence, not a plain tile (lot Q-13).
#[test]
fn header_shows_the_app_icon() {
    for (which, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = crate::testing::in_theme(which);
        let mut bench = Bench::new("header");
        bench.app.settle();
        let settings = Settings {
            fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
            default_font: typography::UI,
            default_text_size: Pixels(typography::UI_SIZE),
            ..Settings::default()
        };
        let (width, height) = metrics::REFERENCE_WINDOW;
        let mut ui = simulator::Simulator::with_size(settings, (width, height), bench.app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let full = bench.tmp.path().join("window.png");
        let _ = fs::remove_file(&full);
        assert!(snapshot.matches_image(&full).expect("writing the capture"));
        let written = fs::read_dir(bench.tmp.path())
            .expect("captures")
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "png"))
            .expect("capture written");
        let picture = ::image::open(&written).expect("capture").to_rgb8();
        let scale = picture.width() as f32 / width;
        let bar = (metrics::TITLE_BAR_HEIGHT * scale) as u32;
        let header = ::image::imageops::crop_imm(&picture, 0, 0, picture.width(), bar).to_image();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        fs::create_dir_all(&dir).expect("captures folder");
        header
            .save(dir.join(format!("evidence-header-{name}.png")))
            .expect("header capture");

        // The middle of the badge holds the light strokes of the icon on its blue tile.
        let left = metrics::TITLE_BAR_PADDING.0;
        let middle = metrics::TITLE_BAR_HEIGHT / 2.0;
        let quarter = metrics::APP_BADGE / 4.0;
        let (x0, x1) = ((left + quarter) * scale, (left + 3.0 * quarter) * scale);
        let (y0, y1) = ((middle - quarter) * scale, (middle + quarter) * scale);
        let (mut light, mut tile) = (0, 0);
        for y in y0 as u32..y1 as u32 {
            for x in x0 as u32..x1 as u32 {
                let [r, g, b] = picture.get_pixel(x, y).0.map(u16::from);
                light += usize::from(r > 200 && g > 200 && b > 180);
                tile += usize::from(b > r + 40 && b < 160);
            }
        }
        assert!(
            light > 0 && tile > 0,
            "{name}: {light} light, {tile} tile pixels"
        );
    }
}

/// Cost of one frame with 5,000 entries: view, layout, then software rendering. Run with
/// `cargo test --release -p evidence frame_cost -- --ignored --nocapture`.
#[test]
#[ignore = "measurement, not a test"]
fn frame_cost() {
    use std::time::Instant;
    let tmp = TempDir::new("cost");
    let dir = tmp.path().join("grand");
    fs::create_dir_all(&dir).expect("folder");
    for i in 0..5000 {
        fs::write(dir.join(format!("fichier-{i:05}.txt")), "x").expect("write");
    }
    let config = Config {
        home: tmp.path().to_path_buf(),
        start: dir.clone(),
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: None,
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    };
    let (mut app, task) = App::new(config);
    drain(&mut app, task);
    app.settle();
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let (width, height) = metrics::REFERENCE_WINDOW;
    {
        let mut warm =
            simulator::Simulator::with_size(settings.clone(), (width, height), app.view());
        let _ = warm.snapshot(&theme::window_theme());
    }
    let mut report = String::new();
    for offset in [0.0, 24.0, 48.0, 4000.0] {
        app.scroll.0 = offset;
        let t0 = Instant::now();
        let view = app.view();
        let t1 = Instant::now();
        let mut ui = simulator::Simulator::with_size(settings.clone(), (width, height), view);
        let t2 = Instant::now();
        let _ = ui.snapshot(&theme::window_theme()).expect("capture");
        let t3 = Instant::now();
        drop(ui);
        let line = format!(
            "offset {offset}: view {:?}, layout {:?}, render {:?}\n",
            t1 - t0,
            t2 - t1,
            t3 - t2
        );
        print!("{line}");
        report.push_str(&line);
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    fs::create_dir_all(&dir).expect("folder");
    fs::write(dir.join("frame_cost.txt"), report).expect("write");
    if false {}
}

#[test]
fn devices_mount_open_unmount_and_eject_through_their_source() {
    use crate::devices::tests::FakeSource;
    use crate::devices::{DeviceKind, Volume};
    use std::sync::{Arc, Mutex};
    let tmp = TempDir::new("devices");
    let volume = |id: &str, name: &str, ejectable| Volume {
        id: id.into(),
        name: name.into(),
        kind: if ejectable {
            DeviceKind::UsbKey
        } else {
            DeviceKind::Internal
        },
        mount_point: None,
        size: 16_000_000_000,
        free: None,
        locked: false,
        ejectable,
    };
    let source = Arc::new(FakeSource {
        volumes: Mutex::new(vec![
            volume("/sda1", "CLE", true),
            volume("/sdb1", "disque occupé", false),
            Volume {
                locked: true,
                ..volume("/sdc1", "Coffre", true)
            },
        ]),
        root: tmp.path().join("media"),
    });
    let config = Config {
        home: tmp.path().to_path_buf(),
        start: tmp.path().to_path_buf(),
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: Some(source.clone()),
        watch_devices: false,
        xdg: None,
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    };
    let (app, task) = App::new(config);
    let mut bench = Bench { tmp, app };
    drain(&mut bench.app, task);
    assert_eq!(bench.app.volumes.len(), 3);

    // A click on an unmounted key mounts it, then opens it.
    bench.send(Message::OpenDevice("/sda1".into()));
    let point = bench.path("media/CLE");
    assert_eq!(bench.app.location, Location::Folder(point.clone()));
    assert!(bench.app.volumes[0].mount_point.is_some());

    // Its menu offers to open, unmount and eject it.
    bench.send(Message::DeviceMenu("/sda1".into()));
    let labels: Vec<_> = bench
        .app
        .menu_items(false)
        .into_iter()
        .filter_map(|item| match item {
            crate::app::MenuItem::Action { label, .. } => Some(label),
            _ => None,
        })
        .collect();
    assert_eq!(labels, ["Ouvrir", "Démonter", "Éjecter"]);
    bench.press(Named::Escape);

    // Ejecting leaves the volume first, then it disappears.
    bench.send(Message::EjectDevice("/sda1".into()));
    assert_eq!(bench.app.location, Location::Folder(bench.path("")));
    assert!(bench.app.volumes.iter().all(|v| v.id != "/sda1"));
    assert_eq!(bench.app.notice.as_ref().map(|n| n.error), Some(false));

    // A locked volume and a busy one each give a short message.
    bench.send(Message::OpenDevice("/sdc1".into()));
    assert!(bench.app.notice.as_ref().is_some_and(|n| n.error));
    bench.send(Message::OpenDevice("/sdb1".into()));
    bench.send(Message::DeviceMenu("/sdb1".into()));
    bench.send(Message::Run(crate::app::Command::DeviceUnmount));
    let notice = bench.app.notice.clone().expect("message");
    assert!(notice.error);
    assert_eq!(notice.text, sherlock_ui::texts::evidence::DEVICE_BUSY);
}

#[test]
fn open_with_lists_installed_applications_and_remembers_a_default() {
    let tmp = TempDir::new("open-with");
    let xdg = mime_apps::Dirs {
        config_home: tmp.path().join("xdg/config"),
        config_dirs: Vec::new(),
        data_home: tmp.path().join("xdg/data"),
        data_dirs: vec![tmp.path().join("xdg/share")],
    };
    let write = |relative: &str, content: &str| {
        let path = tmp.path().join("xdg").join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        fs::write(path, content).expect("write");
    };
    write(
        "share/mime/globs2",
        "50:text/plain:*.txt\n50:text/markdown:*.md\n",
    );
    // `true` stands in for the editors: opening runs it and nothing happens.
    for (id, name) in [("kate", "Kate"), ("code", "Visual Studio Code")] {
        write(
            &format!("share/applications/{id}.desktop"),
            &format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec=true %F\nMimeType=text/plain;\n"
            ),
        );
    }
    write(
        "share/applications/viewer.desktop",
        "[Desktop Entry]\nType=Application\nName=Images\nExec=true %U\nMimeType=image/png;\n",
    );
    let project = tmp.path().join("projet");
    fs::create_dir_all(&project).expect("folder");
    fs::write(project.join("notes.txt"), "notes").expect("write");
    fs::write(project.join("readme.md"), "# readme").expect("write");
    let config = Config {
        home: tmp.path().to_path_buf(),
        start: project,
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: Some(xdg.clone()),
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    };
    let (app, task) = App::new(config);
    let mut bench = Bench { tmp, app };
    drain(&mut bench.app, task);
    bench.select("notes.txt");
    bench.key(Key::Named(Named::F10), Modifiers::SHIFT);
    bench.send(Message::Submenu(Some(crate::app::Sub::OpenWith)));
    let names: Vec<&str> = bench
        .app
        .open_with
        .iter()
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(names, ["Visual Studio Code", "Kate"]);

    // The "always" switch keeps the menu open; choosing an application then writes it as the
    // default for the type, and the next open uses it.
    bench.send(Message::Run(crate::app::Command::ToggleAlways));
    assert!(bench.app.always && bench.app.menu.is_some());
    bench.send(Message::OpenWithApp("code.desktop".into()));
    let list = fs::read_to_string(xdg.config_home.join("mimeapps.list")).expect("mimeapps.list");
    assert!(
        list.contains("[Default Applications]\ntext/plain=code.desktop;"),
        "{list}"
    );
    let catalog = bench.app.catalog.clone().expect("catalog");
    assert_eq!(
        catalog.default_for("text/plain").map(|a| a.id.as_str()),
        Some("code.desktop")
    );

    // The switch went back off with that choice: opening another type once writes nothing.
    assert!(!bench.app.always);
    bench.select("readme.md");
    bench.key(Key::Named(Named::F10), Modifiers::SHIFT);
    bench.send(Message::Submenu(Some(crate::app::Sub::OpenWith)));
    assert!(!bench.app.always);
    bench.send(Message::OpenWithApp("kate.desktop".into()));
    let after = fs::read_to_string(xdg.config_home.join("mimeapps.list")).expect("mimeapps.list");
    assert_eq!(
        after, list,
        "a choice without the switch must not touch mimeapps.list"
    );
    // Turning the switch on, then closing the menu, turns it off again.
    bench.key(Key::Named(Named::F10), Modifiers::SHIFT);
    bench.send(Message::Submenu(Some(crate::app::Sub::OpenWith)));
    bench.send(Message::Run(crate::app::Command::ToggleAlways));
    assert!(bench.app.always);
    bench.press(Named::Escape);
    assert!(!bench.app.always);

    // « Autre application… » opens the chooser of every application; Escape closes it.
    bench.select("notes.txt");
    bench.key(Key::Named(Named::F10), Modifiers::SHIFT);
    bench.send(Message::Run(crate::app::Command::ChooseApp));
    assert!(bench.app.chooser.is_some());
    bench.press(Named::Escape);
    assert!(bench.app.chooser.is_none());
}

/// A bench whose `projet` folder also holds `n` text files, `f00.txt` onwards.
fn bench_with_files(name: &str, n: usize) -> Bench {
    let mut bench = Bench::new(name);
    for i in 0..n {
        fs::write(bench.path(&format!("projet/f{i:02}.txt")), "x").expect("write");
    }
    bench.press(Named::F5);
    bench
}

/// Clicks the named item with these modifiers held.
fn click_with(bench: &mut Bench, name: &str, modifiers: Modifiers) {
    bench.send(Message::Modifiers(modifiers));
    bench.click(name);
    bench.send(Message::Modifiers(Modifiers::empty()));
    // Far enough apart in time: never a double click.
    bench.app.clicks = Default::default();
}

#[test]
fn shift_and_ctrl_clicks_select_ranges_from_the_anchor() {
    let mut bench = bench_with_files("ranges", 6);
    click_with(&mut bench, "f01.txt", Modifiers::empty());
    click_with(&mut bench, "f04.txt", Modifiers::SHIFT);
    assert_eq!(
        bench.selected(),
        ["f01.txt", "f02.txt", "f03.txt", "f04.txt"]
    );
    // A second Shift+click starts from the same anchor.
    click_with(&mut bench, "a.txt", Modifiers::SHIFT);
    assert_eq!(bench.selected(), ["a.txt", "f00.txt", "f01.txt"]);
    // Ctrl+click adds an item and moves the anchor; Ctrl+Shift+click adds a range.
    click_with(&mut bench, "f03.txt", Modifiers::CTRL);
    click_with(&mut bench, "f05.txt", Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(
        bench.selected(),
        [
            "a.txt", "f00.txt", "f01.txt", "f03.txt", "f04.txt", "f05.txt"
        ]
    );
    // Ctrl+click removes; a plain click selects one item again.
    click_with(&mut bench, "f00.txt", Modifiers::CTRL);
    assert!(!bench.selected().contains(&"f00.txt"));
    click_with(&mut bench, "src", Modifiers::empty());
    assert_eq!(bench.selected(), ["src"]);
    // A double click still opens, after ranges.
    bench.click("src");
    bench.click("src");
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/src"))
    );
}

#[test]
fn shift_and_arrows_extend_the_selection_and_escape_clears_it() {
    let mut bench = bench_with_files("arrows", 4);
    bench.select("f00.txt");
    bench.key(Key::Named(Named::ArrowDown), Modifiers::SHIFT);
    bench.key(Key::Named(Named::ArrowDown), Modifiers::SHIFT);
    assert_eq!(bench.selected(), ["f00.txt", "f01.txt", "f02.txt"]);
    bench.key(Key::Named(Named::ArrowUp), Modifiers::SHIFT);
    assert_eq!(bench.selected(), ["f00.txt", "f01.txt"]);
    bench.key(Key::Named(Named::Home), Modifiers::SHIFT);
    assert_eq!(bench.selected(), ["src", "a.txt", "f00.txt"]);
    // The preview shows nothing for several items; Delete trashes them all.
    assert!(bench.app.single().is_none());
    bench.ctrl("a");
    assert_eq!(bench.selected().len(), 6);
    bench.press(Named::Escape);
    assert!(bench.selected().is_empty());
    bench.select("f02.txt");
    bench.key(Key::Named(Named::End), Modifiers::SHIFT);
    bench.press(Named::Delete);
    assert_eq!(bench.names(), ["src", "a.txt", "f00.txt", "f01.txt"]);
    // F2 on several items renames the one under the cursor, alone.
    bench.select("f00.txt");
    bench.key(Key::Named(Named::ArrowDown), Modifiers::SHIFT);
    bench.press(Named::F2);
    assert_eq!(bench.selected(), ["f01.txt"]);
    assert_eq!(
        bench.app.renaming.as_ref().map(|(_, n)| n.as_str()),
        Some("f01.txt")
    );
}

#[test]
fn a_lasso_on_the_background_selects_rows_and_scrolls_at_the_edge() {
    let mut bench = bench_with_files("lasso", 40);
    bench.app.settle();
    let origin = |x: f32, y: f32| {
        iced::Point::new(
            metrics::SIDEBAR_WIDTH + metrics::LIST_PADDING + x,
            metrics::TITLE_BAR_HEIGHT
                + metrics::TOOLBAR_HEIGHT
                + metrics::LIST_HEADER_HEIGHT
                + 3.0 * metrics::BORDER_WIDTH
                + y,
        )
    };
    let row = metrics::LIST_ROW_HEIGHT;
    // Pressed beside row 1, dragged down to row 3: rows 1 to 3.
    bench.send(Message::Cursor(origin(600.0, row * 1.5)));
    bench.send(Message::Blank);
    bench.send(Message::Cursor(origin(601.0, row * 1.5 + 2.0)));
    assert!(bench.selected().is_empty(), "a slip is not a lasso yet");
    bench.send(Message::Cursor(origin(400.0, row * 3.5)));
    assert_eq!(bench.selected(), ["a.txt", "f00.txt", "f01.txt"]);
    // Back up: the selection follows the rectangle.
    bench.send(Message::Cursor(origin(400.0, row * 2.2)));
    assert_eq!(bench.selected(), ["a.txt", "f00.txt"]);
    // Held near the bottom edge, the listing scrolls at each frame, and the lasso goes on
    // with it.
    let bottom = bench.app.size.height - metrics::STATUS_BAR_HEIGHT - 12.0;
    bench.send(Message::Cursor(iced::Point::new(500.0, bottom)));
    assert!(
        bench.app.animating(bench.app.now()),
        "frames for the scroll"
    );
    let before = bench.selected().len();
    bench.send(Message::Scrolled(row * 3.0, bench.app.scroll.1));
    assert!(bench.selected().len() > before);
    bench.send(Message::Released);
    assert!(bench.app.lasso.is_none());
    assert!(
        !bench.app.animating(bench.app.now()),
        "no frame once released"
    );
    // With Ctrl held, a new lasso adds to the selection.
    let kept = bench.selected().len();
    bench.send(Message::Scrolled(0.0, bench.app.scroll.1));
    bench.send(Message::Modifiers(Modifiers::CTRL));
    bench.send(Message::Cursor(origin(600.0, row * 0.5)));
    bench.send(Message::Blank);
    bench.send(Message::Cursor(origin(600.0, row * 0.6 + 10.0)));
    bench.send(Message::Released);
    assert_eq!(bench.selected().len(), kept + 1);
    // Without, a press on the background clears it.
    bench.send(Message::Modifiers(Modifiers::empty()));
    bench.send(Message::Blank);
    bench.send(Message::Released);
    assert!(bench.selected().is_empty());
    // A press on a row, on its name or past it, starts none (lot E-21).
    for x in [40.0, 600.0] {
        bench.app.clicks = Default::default();
        bench.send(Message::Cursor(origin(x, row * 1.5)));
        bench.send(Message::Click(1));
        bench.send(Message::Cursor(origin(x, row * 3.5)));
        assert!(bench.app.lasso.is_none(), "no lasso from a row, at {x}");
        bench.send(Message::Released);
        assert_eq!(bench.selected(), ["a.txt"]);
    }
}

/// The names of the files of the last drag sent to the thread, if any.
fn dragged(sent: &std::sync::mpsc::Receiver<crate::dnd::Command>) -> Option<Vec<String>> {
    sent.try_iter()
        .filter_map(|command| match command {
            crate::dnd::Command::Drag(paths, _) => Some(paths),
            _ => None,
        })
        .last()
        .map(|paths| {
            paths
                .iter()
                .filter_map(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .collect()
        })
}

/// Presses the item `index` at `from`, with `modifiers` held, and moves to `to`, without
/// letting go.
fn press_and_move(
    bench: &mut Bench,
    index: usize,
    modifiers: Modifiers,
    from: iced::Point,
    to: iced::Point,
) {
    bench.app.clicks = Default::default();
    bench.send(Message::Modifiers(modifiers));
    bench.send(Message::Cursor(from));
    bench.send(Message::Click(index));
    bench.send(Message::Cursor(to));
}

/// Lets go after a drag: the thread says it ended.
fn let_go(bench: &mut Bench) {
    bench.send(Message::Released);
    bench.send(Message::Dnd(crate::dnd::Event::DragEnded(false)));
    bench.send(Message::Modifiers(Modifiers::empty()));
}

/// Lot E-21, the author's report: a press on an item, anywhere on its row or tile, then a move
/// past the threshold takes it (its selection whole if it is part of one, it alone if not),
/// never a lasso, which starts on the background only, as in the Finder and the Explorer; Ctrl
/// and Shift keep their meaning. Before, a press past the end of the name (estimated from its
/// number of letters) started a lasso, which selected the rows instead of taking them.
#[test]
fn a_press_on_an_item_takes_it_and_the_background_lassoes() {
    use crate::app::ViewMode;
    let mut bench = bench_with_files("take", 8);
    bench.send(Message::Resized(iced::Size::new(1366.0, 768.0)));
    bench.app.settle();
    let sent = bench.app.dnd_for_tests();
    let (x0, y0) = row_point(0);
    let at =
        |x: f32, index: f32| iced::Point::new(x0 - 40.0 + x, y0 + metrics::LIST_ROW_HEIGHT * index);
    let none = Modifiers::empty();
    // ["src", "a.txt", "f00.txt", "f01.txt", "f02.txt", "f03.txt", …]
    // Past the name, in the date's column: the row is taken, not lassoed.
    press_and_move(&mut bench, 1, none, at(600.0, 1.0), at(600.0, 3.0));
    assert!(bench.app.lasso.is_none());
    assert_eq!(dragged(&sent), Some(vec!["a.txt".to_owned()]));
    assert_eq!(bench.selected(), ["a.txt"]);
    let_go(&mut bench);
    // On the name, the same.
    press_and_move(&mut bench, 1, none, at(60.0, 1.0), at(60.0, 4.0));
    assert_eq!(dragged(&sent), Some(vec!["a.txt".to_owned()]));
    let_go(&mut bench);
    // A slip under the threshold is a click: nothing dragged.
    press_and_move(&mut bench, 1, none, at(60.0, 1.0), at(62.0, 1.05));
    assert_eq!(dragged(&sent), None);
    bench.send(Message::Released);

    // Three selected: a press on one of them carries the three.
    click_with(&mut bench, "f00.txt", none);
    click_with(&mut bench, "f02.txt", Modifiers::SHIFT);
    press_and_move(&mut bench, 3, none, at(500.0, 3.0), at(500.0, 6.0));
    assert_eq!(
        dragged(&sent),
        Some(vec!["f00.txt".into(), "f01.txt".into(), "f02.txt".into()])
    );
    assert_eq!(bench.selected(), ["f00.txt", "f01.txt", "f02.txt"]);
    let_go(&mut bench);
    // Pressed on one of them and let go without a move: it alone, on the release.
    press_and_move(&mut bench, 3, none, at(500.0, 3.0), at(500.0, 3.0));
    assert_eq!(bench.selected().len(), 3, "kept until the release");
    let_go(&mut bench);
    assert_eq!(bench.selected(), ["f01.txt"]);
    // An item outside the selection is taken alone.
    click_with(&mut bench, "f00.txt", Modifiers::SHIFT);
    press_and_move(&mut bench, 5, none, at(500.0, 5.0), at(500.0, 2.0));
    assert_eq!(dragged(&sent), Some(vec!["f03.txt".to_owned()]));
    assert_eq!(bench.selected(), ["f03.txt"]);
    let_go(&mut bench);

    // Ctrl: on a selected item, the selection is dragged whole, or the item taken out on the
    // release; on another, it joins the selection, which is dragged.
    click_with(&mut bench, "f00.txt", none);
    click_with(&mut bench, "f02.txt", Modifiers::SHIFT);
    press_and_move(
        &mut bench,
        3,
        Modifiers::CTRL,
        at(300.0, 3.0),
        at(300.0, 8.0),
    );
    assert_eq!(dragged(&sent).map(|d| d.len()), Some(3));
    let_go(&mut bench);
    press_and_move(
        &mut bench,
        3,
        Modifiers::CTRL,
        at(300.0, 3.0),
        at(300.0, 3.0),
    );
    let_go(&mut bench);
    assert_eq!(bench.selected(), ["f00.txt", "f02.txt"]);
    press_and_move(
        &mut bench,
        6,
        Modifiers::CTRL,
        at(300.0, 6.0),
        at(300.0, 1.0),
    );
    assert_eq!(
        dragged(&sent),
        Some(vec!["f00.txt".into(), "f02.txt".into(), "f04.txt".into()])
    );
    let_go(&mut bench);
    // Shift: the range from the anchor, dragged.
    click_with(&mut bench, "a.txt", none);
    press_and_move(
        &mut bench,
        3,
        Modifiers::SHIFT,
        at(300.0, 3.0),
        at(300.0, 7.0),
    );
    assert_eq!(
        dragged(&sent),
        Some(vec!["a.txt".into(), "f00.txt".into(), "f01.txt".into()])
    );
    let_go(&mut bench);

    // The background under the rows: a lasso, no drag.
    bench.send(Message::Cursor(at(300.0, 12.0)));
    bench.send(Message::Blank);
    bench.send(Message::Cursor(at(320.0, 8.0)));
    assert!(bench.app.lasso.is_some());
    assert_eq!(bench.selected(), ["f06.txt", "f07.txt"]);
    bench.send(Message::Released);
    assert_eq!(dragged(&sent), None);

    // The grid: a tile is taken, the gap between two tiles lassoes.
    bench.ctrl("1");
    assert_eq!(bench.app.view_mode, ViewMode::Icons);
    bench.app.settle();
    press_and_move(&mut bench, 2, none, at(20.0, 0.0), at(20.0, 4.0));
    assert!(bench.app.lasso.is_none());
    assert_eq!(dragged(&sent), Some(vec!["f00.txt".to_owned()]));
    let_go(&mut bench);
    bench.send(Message::Blank);
    bench.send(Message::Cursor(at(400.0, 0.0)));
    assert!(
        bench.app.lasso.is_some(),
        "the background of the grid lassoes"
    );
    bench.send(Message::Released);
    assert_eq!(dragged(&sent), None);

    // The columns: a line of the folder shown is taken.
    bench.ctrl("3");
    assert_eq!(bench.app.view_mode, ViewMode::Columns);
    bench.app.settle();
    press_and_move(&mut bench, 4, none, at(900.0, 4.0), at(900.0, 7.0));
    assert!(bench.app.lasso.is_none());
    assert_eq!(dragged(&sent), Some(vec!["f02.txt".to_owned()]));
    let_go(&mut bench);
}

/// Lot E-21: without a drag and drop thread (under X11), a press on an item and a move select
/// it and nothing else; before, past the name, it lassoed the rows.
#[test]
fn without_drag_and_drop_a_press_on_an_item_never_lassoes() {
    let mut bench = bench_with_files("take-x11", 4);
    bench.app.settle();
    let (x0, y0) = row_point(1);
    let from = iced::Point::new(x0 + 560.0, y0);
    let to = iced::Point::new(x0 + 560.0, y0 + 3.0 * metrics::LIST_ROW_HEIGHT);
    press_and_move(&mut bench, 1, Modifiers::empty(), from, to);
    assert!(bench.app.lasso.is_none());
    bench.send(Message::Released);
    assert_eq!(bench.selected(), ["a.txt"]);
}

/// Captures of a selection of two runs, dark and light, in
/// `target/tmp/evidence-selection-<theme>.png`: each run is one block, rounded at its two
/// ends only, with no seam between its rows.
#[test]
fn following_selected_rows_form_one_block() {
    for (which, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = crate::testing::in_theme(which);
        let mut bench = bench_with_files("runs", 6);
        click_with(&mut bench, "a.txt", Modifiers::empty());
        click_with(&mut bench, "f01.txt", Modifiers::SHIFT);
        click_with(&mut bench, "f03.txt", Modifiers::CTRL);
        click_with(&mut bench, "f04.txt", Modifiers::CTRL);
        assert_eq!(bench.app.selection.runs().len(), 2);
        bench.app.settle();
        let settings = Settings {
            fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
            default_font: typography::UI,
            default_text_size: Pixels(typography::UI_SIZE),
            ..Settings::default()
        };
        let (width, height) = metrics::REFERENCE_WINDOW;
        let mut ui = simulator::Simulator::with_size(settings, (width, height), bench.app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        fs::create_dir_all(&dir).expect("captures folder");
        let base = dir.join(format!("evidence-selection-{name}.png"));
        let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
        let written = base.with_file_name(format!("evidence-selection-{name}-{renderer}.png"));
        let _ = fs::remove_file(&written);
        assert!(snapshot.matches_image(&base).expect("writing the capture"));
        println!("capture: {}", written.display());

        let picture = ::image::open(&written).expect("capture").to_rgb8();
        let scale = picture.width() as f32 / width;
        let top = metrics::TITLE_BAR_HEIGHT
            + metrics::TOOLBAR_HEIGHT
            + metrics::LIST_HEADER_HEIGHT
            + 3.0 * metrics::BORDER_WIDTH
            + metrics::LIST_TOP_GAP;
        let left = metrics::SIDEBAR_WIDTH + metrics::BORDER_WIDTH + metrics::LIST_PADDING;
        let row = metrics::LIST_ROW_HEIGHT;
        let pixel = |x: f32, y: f32| *picture.get_pixel((x * scale) as u32, (y * scale) as u32);
        // Blank, away from any text: between the names and the dates.
        let x = left + 200.0;
        let background = pixel(x, top + 0.5 * row);
        let selected = pixel(x, top + 1.5 * row);
        assert_ne!(background, selected, "{name}: the selection shows");
        // Rows 1 and 2 (a.txt, f00.txt) are one block: the boundary between them is selected.
        assert_eq!(
            pixel(x, top + 2.0 * row),
            selected,
            "{name}: a seam in the run"
        );
        // The block's corners are rounded at its ends only: the very corner of its first row
        // is background, the corner where two of its rows meet is filled.
        let corner = left + 0.5;
        assert_eq!(
            pixel(corner, top + row + 0.5),
            background,
            "{name}: top corner"
        );
        assert_eq!(
            pixel(corner, top + 2.0 * row),
            selected,
            "{name}: middle corner"
        );
        // Row 4 (f02.txt) is not selected: two blocks, not one.
        assert_eq!(pixel(x, top + 4.5 * row), background, "{name}: rows apart");
        assert_eq!(pixel(x, top + 5.5 * row), selected, "{name}: second block");
    }
}

/// The labels of menu entries, `-` before a greyed one; submenus by their label.
fn menu_labels(items: &[crate::app::MenuItem]) -> Vec<String> {
    use crate::app::{MenuItem, Sub};
    use sherlock_ui::evidence as more;
    use sherlock_ui::texts::evidence as t;
    items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action { label, .. } => Some((*label).to_owned()),
            MenuItem::Disabled(label) => Some(format!("-{label}")),
            MenuItem::Submenu(Sub::OpenWith) => Some(t::OPEN_WITH.get().to_owned()),
            MenuItem::Submenu(Sub::AskSherlock) => Some(t::ASK_SHERLOCK.get().to_owned()),
            MenuItem::Submenu(Sub::SortBy) => Some(more::SORT_BY.get().to_owned()),
            MenuItem::Submenu(Sub::View) => Some(more::VIEW.get().to_owned()),
            MenuItem::Submenu(Sub::GroupBy) => Some(t::GROUP_BY.get().to_owned()),
            MenuItem::Tags(_) => Some(t::TAGS.get().to_owned()),
            MenuItem::App(_) | MenuItem::Separator => None,
        })
        .collect()
}

/// The entries of the open menu, or of its open submenu.
fn open_menu(bench: &Bench) -> Vec<String> {
    let menu = bench.app.menu.clone().expect("menu open");
    match menu.submenu {
        Some(sub) => menu_labels(&bench.app.submenu_items(sub)),
        None => menu_labels(&bench.app.menu_items(menu.on_selection)),
    }
}

#[test]
fn the_menu_offers_what_fits_its_target() {
    let mut bench = bench_with_files("menu-target", 2);
    bench.select("a.txt");
    bench.key(Key::Named(Named::ContextMenu), Modifiers::empty());
    let on_item = [
        "Ouvrir",
        "Ouvrir avec",
        "Demander à Sherlock",
        "Copier",
        "Couper",
        "-Coller",
        "Renommer",
        "Dupliquer",
        "-Compresser",
        "Copier le chemin",
        "-Propriétés",
        "Étiquettes",
        "Mettre à la corbeille",
    ];
    assert_eq!(open_menu(&bench), on_item);
    // The keyboard passes over greyed entries.
    let items = bench.app.menu_items(true);
    for _ in 0..items.len() * 2 {
        bench.press(Named::ArrowDown);
        let lit = bench.app.menu.as_ref().and_then(|m| m.highlight);
        let lit = lit.and_then(|i| items.get(i)).expect("an entry is lit");
        assert!(!matches!(lit, crate::app::MenuItem::Disabled(_)), "{lit:?}");
    }
    bench.press(Named::Escape);
    // Something copied: « Coller » answers. Several items: the same menu.
    bench.ctrl("c");
    bench.ctrl("a");
    bench.send(Message::RightClick(Some(1)));
    assert!(bench.app.menu.as_ref().is_some_and(|m| m.on_selection));
    assert_eq!(
        bench.selected().len(),
        4,
        "a right click inside keeps the selection"
    );
    assert!(open_menu(&bench).contains(&"Coller".to_owned()));
    bench.press(Named::Escape);
    // On the background.
    bench.send(Message::RightClick(None));
    assert_eq!(
        open_menu(&bench),
        [
            "Nouveau dossier",
            "Coller",
            "Fichiers cachés",
            "Trier par",
            "Vue"
        ]
    );
}

/// Lot A-32: « Demander à Sherlock » offers what fits the selection, and an entry writes a
/// request naming the paths in the field of his panel (the launcher's service), nothing more.
#[test]
fn ask_sherlock_names_the_selection_in_his_panel() {
    use crate::app::{Command, Sub};
    use std::io::{BufRead as _, BufReader, Write as _};
    let mut bench = Bench::new("ask-sherlock");
    fs::write(bench.path("projet/rapport.pdf"), "x").expect("write");
    fs::write(bench.path("projet/photo.jpg"), "x").expect("write");
    bench.press(Named::F5);
    bench.select("rapport.pdf");
    bench.key(Key::Named(Named::ContextMenu), Modifiers::empty());
    bench.send(Message::Submenu(Some(Sub::AskSherlock)));
    assert_eq!(
        open_menu(&bench),
        [
            "Expliquer ce fichier",
            "Résumer",
            "Renommer la sélection",
            "Convertir…",
            "Trouver les doublons"
        ]
    );
    bench.press(Named::Escape);
    bench.select("photo.jpg");
    bench.key(Key::Named(Named::ContextMenu), Modifiers::empty());
    bench.send(Message::Submenu(Some(Sub::AskSherlock)));
    assert!(
        !open_menu(&bench).contains(&"Résumer".to_owned()),
        "not a document"
    );
    // The entry writes the request in the panel, through the launcher's service.
    let dir = bench.path("service");
    fs::create_dir_all(&dir).expect("folder");
    let socket = dir.join("launcher.sock");
    let listener = std::os::unix::net::UnixListener::bind(&socket).expect("socket");
    bench.app.sherlock_socket = Some(socket);
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a client");
        let mut line = String::new();
        BufReader::new(&stream)
            .read_line(&mut line)
            .expect("a line");
        (&stream).write_all(b"ok\n").expect("reply");
        line
    });
    bench.send(Message::Run(Command::AskSherlock(
        sherlock_ui::ask::About::Convert,
    )));
    assert!(bench.app.menu.is_none(), "the menu closes");
    let line = server.join().expect("server");
    let photo = bench.path("projet/photo.jpg");
    assert!(line.starts_with("ask "), "{line}");
    assert!(line.contains(&format!("« {} »", photo.display())), "{line}");
    assert!(line.ends_with('\n') && line.matches('\n').count() == 1);
}

#[test]
fn the_background_menu_sorts_and_shows_the_views() {
    use crate::app::{MenuItem, Sub};
    let mut bench = bench_with_files("menu-sort", 2);
    fs::write(bench.path("projet/f00.txt"), "a longer content").expect("write");
    bench.press(Named::F5);
    bench.send(Message::RightClick(None));
    // Down to « Trier par », then Right opens it, its first entry lit.
    while bench.app.menu.as_ref().and_then(|m| m.highlight)
        != bench
            .app
            .menu_items(false)
            .iter()
            .position(|i| *i == MenuItem::Submenu(Sub::SortBy))
    {
        bench.press(Named::ArrowDown);
    }
    bench.press(Named::ArrowRight);
    assert_eq!(
        open_menu(&bench),
        ["Nom", "Modifié", "Taille", "Type", "Git"]
    );
    let checked = |bench: &Bench| {
        bench
            .app
            .submenu_items(Sub::SortBy)
            .iter()
            .position(|i| matches!(i, MenuItem::Action { checked: true, .. }))
    };
    assert_eq!(checked(&bench), Some(0), "by name");
    bench.press(Named::ArrowDown);
    bench.press(Named::ArrowDown);
    bench.press(Named::Enter);
    assert!(bench.app.menu.is_none());
    assert_eq!(bench.app.sort.column, crate::listing::Column::Size);
    assert_eq!(checked(&bench), Some(2));
    // Folders first, then the smallest file first.
    assert_eq!(bench.names(), ["src", "f01.txt", "a.txt", "f00.txt"]);
    // The views (lot E-13), as the toolbar's buttons.
    bench.send(Message::RightClick(None));
    bench.send(Message::Submenu(Some(Sub::View)));
    assert_eq!(
        open_menu(&bench),
        ["Icônes", "Liste", "Colonnes", "Galerie"]
    );
}

#[test]
fn a_right_click_with_the_menu_open_opens_it_on_the_new_target() {
    let mut bench = Bench::new("menu-reopen");
    bench.select("a.txt");
    bench.key(Key::Named(Named::ContextMenu), Modifiers::empty());
    // Over the first row, src.
    let row = |i: f32| {
        iced::Point::new(
            metrics::SIDEBAR_WIDTH + 100.0,
            metrics::TITLE_BAR_HEIGHT
                + metrics::TOOLBAR_HEIGHT
                + metrics::LIST_HEADER_HEIGHT
                + 3.0 * metrics::BORDER_WIDTH
                + metrics::LIST_TOP_GAP
                + (i + 0.5) * metrics::LIST_ROW_HEIGHT,
        )
    };
    bench.send(Message::Cursor(row(0.0)));
    bench.send(Message::Reopen);
    let menu = bench.app.menu.clone().expect("open again");
    assert!(menu.on_selection);
    assert_eq!(bench.selected(), ["src"]);
    assert!((menu.at.y - row(0.0).y).abs() < 1.0, "where the pointer is");
    // Below the rows: the menu of the background.
    bench.send(Message::Cursor(row(5.0)));
    bench.send(Message::Reopen);
    assert!(bench.app.menu.as_ref().is_some_and(|m| !m.on_selection));
    // Over the sidebar: it only closes.
    bench.send(Message::Cursor(iced::Point::new(40.0, 200.0)));
    bench.send(Message::Reopen);
    assert!(bench.app.menu.is_none());
}

#[test]
fn the_menu_unfolds_and_folds_back() {
    let mut bench = Bench::new("menu-motion");
    bench.app.settle();
    bench.select("a.txt");
    bench.key(Key::Named(Named::ContextMenu), Modifiers::empty());
    let now = bench.app.now();
    assert!(bench.app.animating(now), "frames while it unfolds");
    assert!(bench.app.menu_motion.opacity(now) < 1.0);
    bench.press(Named::Escape);
    assert!(bench.app.menu.is_none());
    assert!(bench.app.closing.is_some(), "drawn while it folds back");
    std::thread::sleep(sherlock_ui::panels::OPEN_FADE + Duration::from_millis(30));
    bench.send(Message::Frame(std::time::Instant::now()));
    assert!(bench.app.closing.is_none());
    let now = bench.app.now();
    assert!(!bench.app.menu_motion.running(now), "no frame at rest");
}

/// Renders the window, writes `target/tmp/<name>-<renderer>.png`, returns the picture and its
/// scale.
fn capture(app: &App, name: &str) -> (::image::RgbImage, f32) {
    capture_at(app, name, metrics::REFERENCE_WINDOW)
}

/// `capture` in a window of `size`.
fn capture_at(app: &App, name: &str, size: (f32, f32)) -> (::image::RgbImage, f32) {
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let (width, height) = size;
    let mut ui = simulator::Simulator::with_size(settings, (width, height), app.view());
    let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    fs::create_dir_all(&dir).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    let written = dir.join(format!("{name}-{renderer}.png"));
    let _ = fs::remove_file(&written);
    assert!(
        snapshot
            .matches_image(dir.join(format!("{name}.png")))
            .expect("writing the capture")
    );
    println!("capture: {}", written.display());
    let picture = ::image::open(&written).expect("capture").to_rgb8();
    let scale = picture.width() as f32 / width;
    (picture, scale)
}

/// Captures of the menu on several items and on the background with « Trier par » open, dark
/// and light, in `target/tmp/evidence-menu-*.png`, and of the menu while it unfolds.
#[test]
fn menu_captures() {
    use crate::app::Sub;
    for (which, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = crate::testing::in_theme(which);
        let mut bench = bench_with_files("menu-capture", 4);
        click_with(&mut bench, "a.txt", Modifiers::empty());
        click_with(&mut bench, "f01.txt", Modifiers::SHIFT);
        bench.ctrl("c");
        bench.send(Message::Cursor(iced::Point::new(520.0, 230.0)));
        bench.send(Message::RightClick(Some(2)));
        bench.app.settle();
        let (picture, scale) = capture(&bench.app, &format!("evidence-menu-selection-{name}"));
        let menu = bench.app.menu.clone().expect("menu open");
        // The menu is drawn where it was opened, on its glass.
        let inside = picture.get_pixel(
            ((menu.at.x + 20.0) * scale) as u32,
            ((menu.at.y + 15.0) * scale) as u32,
        );
        let outside = picture.get_pixel(
            ((menu.at.x - 30.0) * scale) as u32,
            ((menu.at.y + 300.0) * scale) as u32,
        );
        assert_ne!(inside, outside, "{name}: the menu shows");

        bench.press(Named::Escape);
        bench.send(Message::Cursor(iced::Point::new(700.0, 480.0)));
        bench.send(Message::RightClick(None));
        bench.send(Message::Submenu(Some(Sub::SortBy)));
        bench.app.settle();
        capture(&bench.app, &format!("evidence-menu-background-{name}"));
    }
    // Halfway through unfolding, in the software renderer: drawn whole, faded, never the black
    // block a misdrawn shadow once left (see Animations).
    let _theme = crate::testing::in_theme(Theme::Dark);
    let mut bench = bench_with_files("menu-opening", 4);
    bench.send(Message::Cursor(iced::Point::new(520.0, 230.0)));
    bench.send(Message::RightClick(Some(2)));
    bench.app.settle();
    let now = bench.app.now();
    let start = now.saturating_sub(sherlock_ui::panels::OPEN_FADE / 3);
    bench.app.menu_motion = crate::menu::MenuMotion::opening(start);
    let (picture, scale) = capture(&bench.app, "evidence-menu-opening");
    let menu = bench.app.menu.clone().expect("menu open");
    let items = bench.app.menu_items(true);
    let height = App::menu_height(&items) * bench.app.menu_motion.scale(now);
    let mut dark = 0;
    for step in 1..10 {
        let y = menu.at.y + height * step as f32 / 10.0;
        let pixel = picture.get_pixel(((menu.at.x + 8.0) * scale) as u32, (y * scale) as u32);
        dark += usize::from(pixel.0.iter().all(|&c| c < 12));
    }
    assert_eq!(dark, 0, "no black block in the unfolding menu");
}

/// The item a rename or an open acts on is always selected: Ctrl+click can leave the cursor
/// on the item it just removed (review of E-01a).
#[test]
fn rename_and_open_act_on_a_selected_item_only() {
    let mut bench = bench_with_files("focus", 2);
    let index = |bench: &Bench, name: &str| bench.names().iter().position(|n| *n == name);
    click_with(&mut bench, "a.txt", Modifiers::empty());
    click_with(&mut bench, "f00.txt", Modifiers::CTRL);
    click_with(&mut bench, "f00.txt", Modifiers::CTRL);
    assert_eq!(bench.selected(), ["a.txt"]);
    // A right click on the selected item, then « Renommer »: that item, not f00.txt.
    bench.send(Message::RightClick(index(&bench, "a.txt")));
    bench.send(Message::Run(crate::app::Command::Rename));
    let renaming = bench.app.renaming.clone().expect("rename open");
    assert_eq!(renaming.0, bench.path("projet/a.txt"));
    bench.press(Named::Escape);
    // F2 the same.
    bench.press(Named::F2);
    let renaming = bench.app.renaming.clone().expect("rename open");
    assert_eq!(renaming.0, bench.path("projet/a.txt"));
    bench.press(Named::Escape);
    // Several selected: a right click on one of them puts the rename on it.
    click_with(&mut bench, "f01.txt", Modifiers::CTRL);
    bench.send(Message::RightClick(index(&bench, "a.txt")));
    bench.send(Message::Run(crate::app::Command::Rename));
    assert_eq!(bench.selected(), ["a.txt"]);
    bench.press(Named::Escape);
    // Enter opens the selected folder, never the item the cursor was left on.
    click_with(&mut bench, "src", Modifiers::empty());
    click_with(&mut bench, "a.txt", Modifiers::CTRL);
    click_with(&mut bench, "a.txt", Modifiers::CTRL);
    bench.press(Named::Enter);
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/src"))
    );
}

/// A sort during a rename moves the rows, not the target: the item is kept by its path.
#[test]
fn a_sort_during_a_rename_renames_the_same_item() {
    let mut bench = bench_with_files("rename-sort", 3);
    bench.select("f00.txt");
    bench.press(Named::F2);
    bench.send(Message::Sort(crate::listing::Column::Name));
    assert_eq!(
        bench.names(),
        ["src", "f02.txt", "f01.txt", "f00.txt", "a.txt"]
    );
    bench.send(Message::RenameInput("nouveau.txt".into()));
    bench.send(Message::RenameSubmit);
    assert!(bench.path("projet/nouveau.txt").exists());
    assert!(!bench.path("projet/f00.txt").exists());
    for kept in ["a.txt", "f01.txt", "f02.txt"] {
        assert!(bench.path(&format!("projet/{kept}")).exists(), "{kept}");
    }
}

/// A bus that never answers (a socket that takes connections and says nothing, not even the
/// greeting) delays neither the application nor its first view; its devices are left out
/// after the delay (lot E-01: Evidence once took more than 10 s to open).
///
/// The proof does not depend on the machine's speed (lot Q-75): the bus gives up only after
/// `delay`, so a first view that comes before it was not waiting for the bus, however long
/// the machine took to draw it; and the devices are still unknown at that moment.
#[test]
fn a_silent_bus_never_delays_the_first_view() {
    use std::os::unix::net::UnixListener;
    use std::sync::Arc;
    use std::time::Instant;
    let tmp = TempDir::new("silent-bus");
    let socket = tmp.path().join("bus");
    let _silent = UnixListener::bind(&socket).expect("socket");
    let project = tmp.path().join("projet");
    fs::create_dir_all(&project).expect("folder");
    fs::write(project.join("a.txt"), "a").expect("write");
    let delay = Duration::from_secs(5);
    let udisks = crate::udisks::UDisks::at(&format!("unix:path={}", socket.display()), delay);
    let config = Config {
        home: tmp.path().to_path_buf(),
        start: project,
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: Some(Arc::new(udisks)),
        watch_devices: false,
        xdg: None,
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    };
    let start = Instant::now();
    let (mut app, task) = App::new(config);
    drop(app.view());
    let ready = start.elapsed();
    assert!(
        ready < delay,
        "first view after {ready:?}: it waited for the bus"
    );
    assert!(app.volumes.is_empty(), "the devices come later");
    // The devices read gives up after its delay, and the folder is listed meanwhile.
    drain(&mut app, task);
    let done = start.elapsed();
    assert!(done >= delay, "the bus was not waited for: {done:?}");
    assert!(
        done < delay * 4,
        "tasks done after {done:?}: the bus is not given up"
    );
    assert!(app.volumes.is_empty());
    assert_eq!(app.entries.len(), 1);
}

/// A bench whose catalog has `names.len()` applications for text files, some with an icon of
/// 16 px, some of 128, some with none, and a `notes.txt` selected.
fn bench_with_apps(name: &str, names: &[String]) -> Bench {
    let tmp = TempDir::new(name);
    let share = tmp.path().join("xdg/share");
    fs::create_dir_all(share.join("mime")).expect("folder");
    fs::create_dir_all(share.join("applications")).expect("folder");
    fs::write(share.join("mime/globs2"), "50:text/plain:*.txt\n").expect("write");
    for (side, file) in [(16, "small.png"), (128, "large.png")] {
        ::image::RgbaImage::from_pixel(side, side, ::image::Rgba([91, 163, 208, 255]))
            .save(tmp.path().join(file))
            .expect("icon");
    }
    for (i, app) in names.iter().enumerate() {
        let icon = match i % 3 {
            0 => format!("Icon={}\n", tmp.path().join("small.png").display()),
            1 => format!("Icon={}\n", tmp.path().join("large.png").display()),
            _ => String::new(),
        };
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName={app}\n{icon}Exec=true %F\nMimeType=text/plain;\n"
        );
        fs::write(share.join(format!("applications/app{i:02}.desktop")), entry).expect("write");
    }
    let project = tmp.path().join("projet");
    fs::create_dir_all(&project).expect("folder");
    fs::write(project.join("notes.txt"), "notes").expect("write");
    let config = Config {
        home: tmp.path().to_path_buf(),
        start: project,
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: Some(mime_apps::Dirs {
            config_home: tmp.path().join("xdg/config"),
            config_dirs: Vec::new(),
            data_home: tmp.path().join("xdg/data"),
            data_dirs: vec![share],
        }),
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    };
    let (app, task) = App::new(config);
    let mut bench = Bench { tmp, app };
    drain(&mut bench.app, task);
    bench.select("notes.txt");
    bench
}

/// The other applications of « Ouvrir avec »: 30 of them, very long names, a small window
/// (review of the author: « toute écrasée dans certains cas »). Rows keep their height and one
/// line each; the list scrolls; the chooser and the submenu stay inside the window.
#[test]
fn many_applications_and_long_names_stay_readable() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let long = "Un éditeur de texte au nom vraiment très long, qui ne tient pas sur une ligne";
    let mut names: Vec<String> = (1..=27).map(|i| format!("Application {i:02}")).collect();
    names.insert(1, long.to_owned());
    names.insert(5, format!("{long}, deuxième"));
    names.push("Éditeur".to_owned());
    let mut bench = bench_with_apps("many-apps", &names);
    assert_eq!(bench.app.icons.len(), 20, "two in three have an icon");

    // The chooser, in the reference window: the list is as on the design and scrolls.
    bench.send(Message::Run(crate::app::Command::ChooseApp));
    assert_eq!(
        bench.app.chooser_list_height(),
        metrics::CHOOSER_LIST_HEIGHT
    );
    capture(&bench.app, "evidence-chooser-many");

    // The same in the smallest window: a shorter list, still several whole rows.
    let (width, height) = sherlock_ui::evidence::MIN_WINDOW;
    bench.send(Message::Resized(iced::Size::new(width, height)));
    let list = bench.app.chooser_list_height();
    assert!(list < metrics::CHOOSER_LIST_HEIGHT);
    assert!(list >= sherlock_ui::evidence::CHOOSER_MIN_ROWS * metrics::MENU_ITEM_HEIGHT);
    let (picture, scale) = capture_at(&bench.app, "evidence-chooser-small", (width, height));
    // The panel fits: above and below it, its middle column shows the scrimmed window, as
    // its side does.
    let pixel = |x: f32, y: f32| *picture.get_pixel((x * scale) as u32, (y * scale) as u32);
    for y in [4.0, height - 4.0] {
        let (middle, side) = (pixel(width / 2.0, y), pixel(8.0, y));
        let near = middle.0.iter().zip(side.0).all(|(a, b)| a.abs_diff(b) <= 3);
        assert!(near, "the panel stays inside, at {y}: {middle:?}, {side:?}");
    }
    bench.press(Named::Escape);

    // « Ouvrir avec » opened near the bottom right corner of the small window: it lists the
    // applications it holds, on the left of the menu, inside the window.
    bench.send(Message::Cursor(iced::Point::new(
        width - 40.0,
        height - 40.0,
    )));
    let index = bench.names().iter().position(|n| *n == "notes.txt");
    bench.send(Message::RightClick(index));
    bench.send(Message::Submenu(Some(crate::app::Sub::OpenWith)));
    bench.app.settle();
    let menu = bench.app.menu.clone().expect("menu open");
    let items = bench.app.menu_items(true);
    let sub = bench.app.submenu_items(crate::app::Sub::OpenWith);
    let at = crate::menu::submenu_at(&menu, &items, &sub, bench.app.size);
    assert!(at.x + metrics::OPEN_WITH_WIDTH <= width && at.x < menu.at.x);
    assert!(at.y >= 0.0 && at.y + App::menu_height(&sub) <= height);
    assert!(menu.at.y + App::menu_height(&items) <= height);
    capture_at(&bench.app, "evidence-open-with-small", (width, height));

    // Light theme, long names.
    color::set_active(Theme::Light);
    bench.press(Named::Escape);
    bench.send(Message::Resized(iced::Size::new(
        metrics::REFERENCE_WINDOW.0,
        metrics::REFERENCE_WINDOW.1,
    )));
    bench.send(Message::Run(crate::app::Command::ChooseApp));
    bench.send(Message::ChooserSearch("éditeur".into()));
    bench.app.settle();
    capture(&bench.app, "evidence-chooser-long-light");
    color::set_active(Theme::Dark);
}

/// The middle of the row `index` of the listing, in window coordinates.
fn row_point(index: usize) -> (f32, f32) {
    let x = metrics::SIDEBAR_WIDTH + metrics::BORDER_WIDTH + metrics::LIST_PADDING + 40.0;
    let y = metrics::TITLE_BAR_HEIGHT
        + metrics::TOOLBAR_HEIGHT
        + metrics::LIST_HEADER_HEIGHT
        + 3.0 * metrics::BORDER_WIDTH
        + metrics::LIST_TOP_GAP
        + metrics::LIST_ROW_HEIGHT * (index as f32 + 0.5);
    (x, y)
}

#[test]
fn files_dropped_go_into_the_folder_under_the_pointer_or_the_one_shown() {
    use crate::dnd::{Action, Event};
    let mut bench = Bench::new("drop");
    let (one, two) = (bench.path("one.txt"), bench.path("two.txt"));
    fs::write(&one, "1").expect("write");
    fs::write(&two, "2").expect("write");
    assert_eq!(bench.names(), ["src", "a.txt"]);

    // Over the folder `src`: it lights up; dropped with Ctrl, the file is copied into it.
    let (x, y) = row_point(0);
    bench.send(Message::Dnd(Event::Over(x, y)));
    assert_eq!(bench.app.drop_light().map(|l| l.0), Some(Some(0)));
    bench.send(Message::Dnd(Event::Dropped(
        x,
        y,
        Action::Copy,
        vec![one.clone()],
    )));
    assert_eq!(read(&bench.path("projet/src/one.txt")), "1");
    assert!(one.exists());
    assert!(bench.app.drop_light().is_none());

    // Over a file: the folder shown lights up, and takes the drop, moved.
    let (x, y) = row_point(1);
    bench.send(Message::Dnd(Event::Over(x, y)));
    assert_eq!(bench.app.drop_light().map(|l| l.0), Some(None));
    bench.send(Message::Dnd(Event::Dropped(
        x,
        y,
        Action::Move,
        vec![two.clone()],
    )));
    assert_eq!(read(&bench.path("projet/two.txt")), "2");
    assert!(!two.exists());

    // Left: nothing lights up any more.
    bench.send(Message::Dnd(Event::Over(x, y)));
    bench.send(Message::Dnd(Event::Left));
    assert!(bench.app.drop_light().is_none());

    // Files cut in another application, pasted: moved here.
    fs::write(&one, "1 again").expect("write");
    let cut = Some((crate::transfer::Mode::Cut, vec![one.clone()]));
    bench.send(Message::Dnd(Event::Pasted(cut)));
    assert!(!one.exists());
    assert_eq!(read(&bench.path("projet/one.txt")), "1 again");
}

#[test]
fn a_folder_under_a_drop_opens_after_a_rest() {
    use crate::dnd::Event;
    let mut bench = Bench::new("spring");
    let (x, y) = row_point(0);
    bench.send(Message::Dnd(Event::Over(x, y)));
    assert!(
        bench.app.animating(Duration::ZERO),
        "the frames tick for the spring"
    );
    std::thread::sleep(sherlock_ui::drag::SPRING_DELAY + Duration::from_millis(20));
    bench.send(Message::Frame(std::time::Instant::now()));
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/src"))
    );
}

fn path_text(bench: &Bench) -> Option<String> {
    bench.app.path_edit.as_ref().map(|e| e.text.clone())
}

/// The path bar as a field (lot E-04): Ctrl+L shows the folder, Tab completes the folders,
/// Enter opens, a path that leads nowhere keeps the field open and shakes it, Escape and a
/// click elsewhere give the breadcrumb back.
#[test]
fn the_path_field_completes_opens_and_says_no() {
    let mut bench = Bench::new("path-field");
    fs::create_dir_all(bench.path("projet/src/deep")).expect("folders");
    fs::create_dir_all(bench.path("projet/srv")).expect("folders");
    bench.ctrl("l");
    let shown = format!("{}/", bench.path("projet").display());
    assert_eq!(path_text(&bench), Some(shown));

    bench.send(Message::PathInput("~/pro".into()));
    let edit = bench.app.path_edit.clone().expect("field open");
    assert_eq!(edit.suggestions, ["projet"]);
    bench.press(Named::Tab);
    assert_eq!(path_text(&bench).as_deref(), Some("~/projet/"));
    // Two folders start with « sr »: Tab goes as far as they agree, then the arrows pick.
    bench.send(Message::PathInput("~/projet/s".into()));
    bench.press(Named::Tab);
    assert_eq!(path_text(&bench).as_deref(), Some("~/projet/sr"));
    bench.press(Named::Tab);
    bench.press(Named::ArrowDown);
    let edit = bench.app.path_edit.clone().expect("field open");
    assert_eq!(
        (edit.suggestions.as_slice(), edit.highlight),
        (&["src".to_owned(), "srv".to_owned()][..], Some(1))
    );
    bench.press(Named::ArrowUp);
    bench.send(Message::PathSubmit);
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/src"))
    );
    assert!(bench.app.path_edit.is_none(), "the breadcrumb is back");

    // A relative path, typed from the listing.
    bench.key(Key::Character("~".into()), Modifiers::empty());
    assert_eq!(path_text(&bench).as_deref(), Some("~"));
    bench.send(Message::PathInput("deep".into()));
    bench.send(Message::PathSubmit);
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/src/deep"))
    );

    // Nowhere: the field stays, shakes, and says so.
    bench.key(Key::Character("/".into()), Modifiers::empty());
    bench.send(Message::PathInput("/nulle/part/ici".into()));
    bench.send(Message::PathSubmit);
    let edit = bench.app.path_edit.clone().expect("still open");
    assert!(edit.shake.is_some());
    assert!(bench.app.notice.as_ref().is_some_and(|n| n.error));
    bench.send(Message::Escaped);
    assert!(bench.app.path_edit.is_none() && bench.app.path_leaving.is_some());

    // A click on the listing closes it too; Maj+Ctrl+G opens the sheet.
    bench.ctrl("l");
    bench.send(Message::Blank);
    assert!(bench.app.path_edit.is_none());
    bench.key(
        Key::Character("G".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    assert!(bench.app.path_edit.as_ref().is_some_and(|e| e.sheet));
    bench.send(Message::PathInput("~".into()));
    bench.send(Message::PathSubmit);
    assert_eq!(bench.app.location, Location::Folder(bench.path("")));

    // The history and the parent folder.
    bench.key(Key::Named(Named::ArrowLeft), Modifiers::ALT);
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/src/deep"))
    );
    bench.key(Key::Named(Named::ArrowUp), Modifiers::ALT);
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/src"))
    );
    bench.send(Message::Back);
    bench.send(Message::Forward);
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/src"))
    );
}

/// Captures of the path bar in a deep folder with a long name, at 1920 × 1080 and in the
/// smallest window: the breadcrumb, the field with its completion, the sheet.
#[test]
fn path_bar_captures() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let mut bench = Bench::new("path-capture");
    let deep = "projet/rapports-annuels-de-la-societe-version-definitive/2026/novembre/semaine-48";
    fs::create_dir_all(bench.path(deep)).expect("folders");
    for name in ["notes", "photos", "plans", "presentations"] {
        fs::create_dir_all(bench.path(&format!("projet/{name}"))).expect("folders");
    }
    bench.send(Message::Go(Location::Folder(bench.path(deep))));
    for (size, tag) in [
        ((1920.0, 1080.0), "1080p"),
        (sherlock_ui::evidence::MIN_WINDOW, "small"),
    ] {
        bench.send(Message::Resized(iced::Size::new(size.0, size.1)));
        bench.app.settle();
        capture_at(&bench.app, &format!("evidence-path-crumbs-{tag}"), size);
        bench.ctrl("l");
        bench.send(Message::PathInput("~/projet/p".into()));
        bench.app.settle();
        capture_at(&bench.app, &format!("evidence-path-field-{tag}"), size);
        bench.send(Message::Escaped);
        bench.key(
            Key::Character("g".into()),
            Modifiers::CTRL | Modifiers::SHIFT,
        );
        bench.send(Message::PathInput("~/projet/".into()));
        bench.app.settle();
        capture_at(&bench.app, &format!("evidence-path-sheet-{tag}"), size);
        bench.send(Message::PathCancel);
    }
}

/// Tabs (lot D-27b): Ctrl+T opens one on this folder, each keeps its folder, Ctrl+Tab goes
/// from one to the other, the middle button opens a folder in a tab behind, Enter on several
/// folders opens each in a tab, a tab dragged moves, Ctrl+W closes.
#[test]
fn tabs_keep_their_folders() {
    let mut bench = Bench::new("tabs");
    fs::create_dir_all(bench.path("projet/docs")).expect("folder");
    bench.press(Named::F5);
    let projet = Location::Folder(bench.path("projet"));
    bench.ctrl("t");
    assert_eq!(bench.app.tab_list().len(), 2);
    assert!(bench.app.tab_bar_level() > 0.0);
    bench.select("src");
    bench.press(Named::Enter);
    let src = Location::Folder(bench.path("projet/src"));
    assert_eq!(bench.app.tab_list(), [projet.clone(), src.clone()]);
    bench.key(Key::Named(Named::Tab), Modifiers::CTRL);
    assert_eq!(bench.app.location, projet);
    // The middle button on a folder: a tab behind, the folder shown stays.
    let docs = bench
        .names()
        .iter()
        .position(|n| *n == "docs")
        .expect("docs");
    bench.send(Message::MiddleClick(docs));
    assert_eq!(bench.app.tab_list().len(), 3);
    assert_eq!(bench.app.location, projet);
    // Enter on two folders: each in a tab, the first shown.
    bench.click("docs");
    click_with(&mut bench, "src", Modifiers::CTRL);
    bench.press(Named::Enter);
    assert_eq!(bench.app.tab_list().len(), 5);
    // A tab dragged over another takes its place.
    let before = bench.app.tab_list();
    bench.send(Message::PressTab(0));
    bench.send(Message::OverTab(1));
    bench.send(Message::Released);
    let after = bench.app.tab_list();
    assert_eq!(
        (after[0].clone(), after[1].clone()),
        (before[1].clone(), before[0].clone())
    );
    // Ctrl+W closes the active one.
    bench.ctrl("w");
    assert_eq!(bench.app.tab_list().len(), 4);
    let _ = bench.app.view();
}

/// Ctrl+Z undoes a rename, a move to the trash and a new folder, Ctrl+Maj+Z redoes them
/// (lot E-10).
#[test]
fn undo_and_redo_with_the_keyboard() {
    let mut bench = Bench::new("undo");
    bench.select("a.txt");
    bench.press(Named::F2);
    bench.send(Message::RenameInput("notes.txt".into()));
    bench.send(Message::RenameSubmit);
    assert!(bench.path("projet/notes.txt").exists());
    bench.ctrl("z");
    assert!(bench.path("projet/a.txt").exists() && !bench.path("projet/notes.txt").exists());
    assert_eq!(bench.selected(), ["a.txt"]);
    bench.key(
        Key::Character("Z".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    assert!(bench.path("projet/notes.txt").exists());

    // To the trash, and back to its place.
    bench.select("notes.txt");
    bench.press(Named::Delete);
    assert!(!bench.path("projet/notes.txt").exists());
    bench.ctrl("z");
    assert_eq!(read(&bench.path("projet/notes.txt")), "contenu de a");

    // A new folder undone goes to the trash, never deleted for good.
    bench.key(
        Key::Character("N".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    bench.press(Named::Escape);
    assert!(bench.path("projet/Nouveau dossier").is_dir());
    bench.ctrl("z");
    assert!(!bench.path("projet/Nouveau dossier").exists());
    // A new step forgets what was undone.
    bench.select("notes.txt");
    bench.ctrl("d");
    assert!(bench.app.steps.redo.is_empty());
    // Nothing left to undo says so.
    let mut left = bench.app.steps.undo.len();
    while left > 0 {
        bench.ctrl("z");
        left -= 1;
    }
    bench.ctrl("z");
    assert!(bench.app.notice.as_ref().is_some_and(|n| !n.error));
}

/// A change made by another program shows without F5 (lot E-09): the listing is read again,
/// the selection kept, but not while a menu is open.
#[test]
fn a_change_made_elsewhere_shows_without_f5() {
    let mut bench = Bench::new("watched");
    bench.select("a.txt");
    fs::write(bench.path("projet/b.txt"), "b").expect("write");
    bench.send(Message::RightClick(None));
    bench.send(Message::FolderChanged(bench.path("projet")));
    assert!(
        !bench.names().contains(&"b.txt"),
        "not while the menu is open"
    );
    bench.press(Named::Escape);
    assert!(bench.names().contains(&"b.txt"));
    // A change of another folder is not this one's.
    fs::write(bench.path("projet/c.txt"), "c").expect("write");
    bench.send(Message::FolderChanged(bench.path("ailleurs")));
    assert!(!bench.names().contains(&"c.txt"));
}

/// A server that wants a name and a password opens the sheet that asks for them (lot E-07b);
/// Escape or « Annuler » close it.
#[test]
fn a_server_that_wants_a_password_asks_for_it() {
    use crate::app::Field;
    use crate::network::Server;
    let mut bench = Bench::new("login");
    let host = String::from("nas.local");
    bench.send(Message::Servers(vec![Server {
        name: "NAS du salon".into(),
        host: host.clone(),
    }]));
    bench.send(Message::ServerMounted(
        host.clone(),
        Err(crate::smb::Error::Credentials),
    ));
    let login = bench.app.login.clone().expect("sheet open");
    assert_eq!(
        (login.server.as_str(), login.remember),
        ("NAS du salon", true)
    );
    bench.send(Message::LoginInput(Field::User, "ada".into()));
    bench.send(Message::LoginInput(Field::Password, "secret".into()));
    let login = bench.app.login.clone().expect("sheet open");
    assert_eq!(
        (login.user.as_str(), login.password.as_str()),
        ("ada", "secret")
    );
    bench.send(Message::Escaped);
    assert!(bench.app.login.is_none());
    // A refused try opens it again; the window draws it.
    bench.send(Message::ServerMounted(
        host,
        Err(crate::smb::Error::Credentials),
    ));
    assert!(bench.app.login.is_some());
    let _ = bench.app.view();
    bench.send(Message::LoginCancel);
    assert!(bench.app.login.is_none());
    // Other failures only say so.
    bench.send(Message::ServerMounted(
        "nas.local".into(),
        Err(crate::smb::Error::NoGio),
    ));
    assert!(bench.app.login.is_none());
    assert!(bench.app.notice.as_ref().is_some_and(|n| n.error));
}

/// Ctrl+Alt+P, like the toolbar's button, hides the preview and shows it again, sliding
/// (lot E-08).
#[test]
fn the_preview_hides_and_comes_back_sliding() {
    let mut bench = Bench::new("preview-toggle");
    assert!(bench.app.show_preview);
    // Read at the instant of the key: on a busy machine the slide may be over by the time the
    // key is handled.
    let pressed = bench.app.now();
    bench.key(Key::Character("p".into()), Modifiers::CTRL | Modifiers::ALT);
    assert!(!bench.app.show_preview);
    let slide = bench.app.preview_slide.expect("it slides");
    let level = slide.value(pressed);
    assert!(level > 0.0, "still sliding out: {level}");
    assert_eq!(slide.target(), 0.0);
    assert!(bench.app.animating(pressed));
    bench.app.settle();
    assert_eq!(bench.app.preview_level(), 0.0);
    bench.send(Message::Run(crate::app::Command::TogglePreview));
    assert!(bench.app.show_preview);
    bench.app.settle();
    assert_eq!(bench.app.preview_level(), 1.0);
}

/// Space opens the large preview of the item, the arrows go to the next one, Space or Escape
/// close it (lot E-12); the panel of the preview stays where it was.
#[test]
fn space_opens_the_large_preview() {
    let mut bench = Bench::new("quick-look");
    let shown = bench.app.show_preview;
    bench.press(Named::Space);
    assert!(!bench.app.looking, "nothing selected: nothing to look at");
    bench.select("src");
    bench.press(Named::Space);
    assert!(bench.app.looking);
    assert_eq!(bench.app.show_preview, shown);
    bench.press(Named::ArrowDown);
    assert!(bench.app.looking);
    assert_eq!(bench.selected(), ["a.txt"]);
    bench.app.settle();
    capture(&bench.app, "evidence-quick-look");
    // Read at the instant of the key: on a busy machine the zoom may be over once it is handled.
    let pressed = bench.app.now();
    bench.press(Named::Escape);
    assert!(!bench.app.looking);
    let zoom = bench.app.look_fade.expect("it zooms");
    assert!(zoom.value(pressed) > 0.0, "it zooms out");
    assert_eq!(zoom.target(), 0.0);
    bench.press(Named::Space);
    bench.press(Named::Space);
    assert!(!bench.app.looking);
}

/// A paste onto names already taken asks first: replace (the old one to the trash), keep both,
/// skip, or call it off (lot E-11).
#[test]
fn a_paste_onto_taken_names_asks_first() {
    use crate::transfer_job::Taken;
    let mut bench = Bench::new("taken");
    fs::create_dir_all(bench.path("autre")).expect("folder");
    fs::write(bench.path("autre/a.txt"), "autre").expect("write");
    bench.select("a.txt");
    bench.ctrl("c");
    bench.send(Message::Go(Location::Folder(bench.path("autre"))));
    bench.ctrl("v");
    assert!(bench.app.pending_paste.is_some(), "the choice is asked");
    bench.send(Message::TakenChoice(None));
    assert!(bench.app.pending_paste.is_none());
    assert_eq!(read(&bench.path("autre/a.txt")), "autre");
    bench.ctrl("v");
    bench.send(Message::TakenChoice(Some(Taken::Replace)));
    assert_eq!(read(&bench.path("autre/a.txt")), "contenu de a");
    assert!(bench.app.progress.is_none(), "done: the bar goes");
    bench.ctrl("v");
    bench.send(Message::TakenChoice(Some(Taken::KeepBoth)));
    assert_eq!(bench.names().len(), 2);
}

/// The window at the widths of a small laptop, half a 1080p screen, a 1366 laptop and a 1080p
/// screen (lot E-05, audit B-1): the names stay readable, the columns, the preview and the
/// sidebar fold around them. Captures in `target/tmp/evidence-width-*.png`.
#[test]
fn the_names_stay_at_every_width() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let mut bench = bench_with_files("widths", 3);
    fs::write(
        bench.path("projet/compte-rendu-de-la-reunion-du-conseil-d-administration.txt"),
        "x",
    )
    .expect("write");
    bench.press(Named::F5);
    bench.select("a.txt");
    for (width, height) in [
        (720.0, 460.0),
        (944.0, 1048.0),
        (1366.0, 768.0),
        (1920.0, 1080.0),
    ] {
        bench.send(Message::Resized(iced::Size::new(width, height)));
        bench.app.settle();
        let panes = bench.app.panes();
        assert!(
            panes.name_width(width) >= sherlock_ui::evidence::NAME_MIN_WIDTH,
            "{width}: {panes:?}"
        );
        assert_eq!(panes.preview, width >= 1366.0, "{width}");
        capture_at(
            &bench.app,
            &format!("evidence-width-{width}"),
            (width, height),
        );
    }
    // « Aperçu » brings back a preview the width had folded; again, it goes. (Space opens the
    // large preview since E-12.)
    bench.send(Message::Resized(iced::Size::new(944.0, 1048.0)));
    bench.send(Message::Run(crate::app::Command::TogglePreview));
    assert!(bench.app.panes().preview);
    bench.send(Message::Run(crate::app::Command::TogglePreview));
    assert!(!bench.app.panes().preview);
}

/// The rest of the path bar (lot E-04c): « … » lists the folded folders, the sheet remembers
/// the last folders typed, the search folds to its icon in a narrow window.
#[test]
fn folded_folders_recent_folders_and_a_folded_search() {
    let mut bench = Bench::new("path-rest");
    let deep = "projet/un-dossier-au-nom-assez-long/deuxieme-niveau/troisieme/quatrieme/fin";
    fs::create_dir_all(bench.path(deep)).expect("folders");
    bench.send(Message::Resized(iced::Size::new(720.0, 460.0)));
    bench.send(Message::Go(Location::Folder(bench.path(deep))));
    bench.send(Message::Folded(true));
    let items: Vec<String> = bench
        .app
        .folded
        .items
        .iter()
        .map(|(l, _)| l.clone())
        .collect();
    assert!(items.contains(&"projet".to_owned()), "{items:?}");
    let target = bench.app.folded.items[0].1.clone();
    bench.send(Message::Go(target.clone()));
    assert_eq!(bench.app.location, target);
    assert!(!bench.app.folded.open);

    // A folder reached by the field is remembered, the last first, and the sheet opens it.
    bench.ctrl("l");
    bench.send(Message::PathInput("~/projet".into()));
    bench.send(Message::PathSubmit);
    bench.ctrl("l");
    bench.send(Message::PathInput(format!("~/{deep}")));
    bench.send(Message::PathSubmit);
    let labels: Vec<&str> = bench.app.recent.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(labels, [format!("~/{deep}").as_str(), "~/projet"]);
    bench.key(
        Key::Character("g".into()),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    bench.send(Message::PathRecent(1));
    assert_eq!(bench.app.location, Location::Folder(bench.path("projet")));
    assert!(bench.app.path_edit.is_none());

    // At 720, the search is its icon until it is used; Escape folds it back.
    assert!(bench.app.search_folded());
    bench.send(Message::OpenSearch);
    assert!(!bench.app.search_folded());
    bench.press(Named::Escape);
    assert!(bench.app.search_folded());
    bench.send(Message::Resized(iced::Size::new(1366.0, 768.0)));
    assert!(!bench.app.search_folded());
}

/// On Wayland the menu and its submenu are popups of their own (lot E-02b): they open with
/// the menu, follow its submenu, and go once it has folded back; a click outside, which the
/// compositor reports by closing the popup, closes the menu.
#[test]
fn the_menu_and_its_submenu_are_popups_on_wayland() {
    use crate::app::Sub;
    let mut bench = bench_with_files("popups", 2);
    let main = bench.app.pretend_wayland();
    bench.send(Message::Cursor(iced::Point::new(1250.0, 650.0)));
    bench.send(Message::RightClick(None));
    let menu = bench.app.menu.clone().expect("menu open");
    // A popup is not kept inside the window: it opens where the pointer is.
    assert_eq!(menu.at, iced::Point::new(1250.0, 650.0));
    let (popup, _) = bench.app.popups.menu.expect("menu popup");
    assert!(bench.app.popups.submenu.is_none());
    bench.send(Message::Submenu(Some(Sub::SortBy)));
    let (sub, which) = bench.app.popups.submenu.expect("submenu popup");
    assert_eq!(which, Sub::SortBy);
    // Each popup draws its own menu; the window no longer does.
    assert_ne!(popup, sub);
    assert!(bench.app.popup_view(popup).is_some() && bench.app.popup_view(main).is_none());
    // A click outside: the compositor closes the popup, the menu closes with it.
    bench.send(Message::WindowClosed(popup));
    assert!(bench.app.menu.is_none() && bench.app.popups.menu.is_none());
    // Escape: the popups stay while the menu folds back, then go.
    bench.send(Message::RightClick(None));
    assert!(bench.app.popups.menu.is_some());
    bench.press(Named::Escape);
    assert!(bench.app.menu.is_none() && bench.app.popups.menu.is_some());
    bench.app.settle();
    bench.send(Message::Inert);
    assert!(bench.app.popups.menu.is_none(), "gone once folded back");
}

/// On Wayland the menu of « … » is a popup of its own, under « … » (lot E-04d): it opens with
/// the menu, goes once it has faded out, and a click outside closes it at once.
#[test]
fn the_folded_folders_are_a_popup_on_wayland() {
    let mut bench = Bench::new("folded-popup");
    let deep = "projet/un-dossier-au-nom-assez-long/deuxieme-niveau/troisieme/quatrieme/fin";
    fs::create_dir_all(bench.path(deep)).expect("folders");
    bench.app.pretend_wayland();
    bench.send(Message::Resized(iced::Size::new(720.0, 460.0)));
    bench.send(Message::Go(Location::Folder(bench.path(deep))));
    bench.send(Message::Folded(true));
    let popup = bench.app.popups.folded.expect("a popup");
    assert!(bench.app.popup_view(popup).is_some());
    // The compositor closes it on a click outside: the menu goes at once.
    bench.send(Message::WindowClosed(popup));
    assert!(!bench.app.folded.open && bench.app.popups.folded.is_none());
    // Closed from the keyboard: the popup stays while it fades, then goes.
    bench.send(Message::Folded(true));
    assert!(bench.app.popups.folded.is_some());
    bench.press(Named::Escape);
    assert!(bench.app.popups.folded.is_some(), "fading out");
    bench.app.settle();
    bench.send(Message::Inert);
    assert!(bench.app.popups.folded.is_none());
}

/// Lot Q-57: the menu's popup is clear around the menu, where its shadow falls; only the menu
/// is painted. Its surface starts transparent (`shell::surface_style`), so the capture is
/// made on a transparent background, and its corner must stay so, not black.
#[test]
fn the_menu_popup_is_clear_around_the_menu() {
    use sherlock_ui::surface::Elevation;
    let mut bench = bench_with_files("popup-clear", 2);
    bench.app.pretend_wayland();
    bench.send(Message::Cursor(iced::Point::new(400.0, 300.0)));
    bench.send(Message::RightClick(None));
    bench.app.settle();
    bench.send(Message::Inert);
    let (popup, _) = bench.app.popups.menu.expect("menu popup");
    let menu = bench.app.menu.clone().expect("menu open");
    let margins = Elevation::Menu.margins();
    let height = App::menu_height(&bench.app.menu_items(menu.on_selection));
    let size = (
        (metrics::CONTEXT_MENU_WIDTH + margins.left + margins.right).ceil(),
        (height + margins.top + margins.bottom).ceil(),
    );
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let view = bench.app.popup_view(popup).expect("the popup's view");
    let mut ui = simulator::Simulator::with_size(settings, size, view);
    let shown = theme::window_theme();
    let clear = iced::Theme::custom(
        "transparent",
        iced::theme::Palette {
            background: iced::Color::TRANSPARENT,
            ..shown.palette()
        },
    );
    let snapshot = ui.snapshot(&clear).expect("capture");
    // Outside the worktree: the system's temporary folder.
    let dir = std::env::temp_dir().join("evidence-captures");
    fs::create_dir_all(&dir).expect("captures folder");
    let path = dir.join("menu-popup.png");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    let written = path.with_file_name(format!("menu-popup-{renderer}.png"));
    let _ = fs::remove_file(&written);
    assert!(snapshot.matches_image(&path).expect("writing the capture"));
    println!("capture: {}", written.display());
    let picture = ::image::open(&written).expect("capture").to_rgba8();
    let corner = picture.get_pixel(0, 0);
    assert_eq!(
        corner.0[3], 0,
        "the corner is clear, not painted: {corner:?}"
    );
    let scale = picture.width() as f32 / size.0;
    let middle = picture.get_pixel(
        ((margins.left + 20.0) * scale) as u32,
        ((margins.top + height / 2.0) * scale) as u32,
    );
    assert!(middle.0[3] > 200, "the menu itself is painted: {middle:?}");
}

/// On Wayland the completion list and the toolbar's tooltips are popups that take no grab
/// (lot E-02c): the field keeps the keyboard while the list follows what is typed, and a
/// tooltip shows after a rest on its button, then goes when the pointer leaves.
#[test]
fn the_completion_list_and_tooltips_are_popups_without_a_grab() {
    use crate::app::HintTarget;
    let mut bench = Bench::new("unfocused-popups");
    fs::create_dir_all(bench.path("projet/src")).expect("folders");
    fs::create_dir_all(bench.path("projet/srv")).expect("folders");
    fs::create_dir_all(bench.path("projet/sql")).expect("folders");
    let main = bench.app.pretend_wayland();
    bench.ctrl("l");
    bench.send(Message::PathInput("~/projet/s".into()));
    let (list, rows, _) = bench.app.unfocused.suggestions.expect("a popup");
    assert_eq!(rows, 3);
    let planned = bench.app.suggestions_popup(main, rows).expect("settings");
    assert!(!planned.settings.grab, "the field keeps the keyboard");
    // The popup draws the list; the window no longer does.
    assert!(bench.app.unfocused_view(list).is_some());
    assert!(bench.app.unfocused_view(main).is_none());
    // Typing on: the same rows keep the popup, fewer make it again at their size.
    bench.send(Message::PathInput("~/projet/".into()));
    assert_eq!(
        bench.app.unfocused.suggestions.map(|(id, ..)| id),
        Some(list)
    );
    bench.send(Message::PathInput("~/projet/sr".into()));
    let (again, rows, _) = bench.app.unfocused.suggestions.expect("a popup");
    assert!(again != list && rows == 2);
    bench.press(Named::Escape);
    bench.app.settle();
    bench.send(Message::Inert);
    assert!(
        bench.app.unfocused.suggestions.is_none(),
        "gone with the field"
    );

    // A tooltip waits under the pointer, then shows without a grab.
    bench.send(Message::Hover(Some(HintTarget::Back)));
    assert!(bench.app.unfocused.tooltip.is_none(), "not at once");
    bench.app.settle();
    bench.send(Message::Inert);
    let (tip, target) = bench.app.unfocused.tooltip.expect("a tooltip");
    assert_eq!(target, HintTarget::Back);
    assert!(bench.app.unfocused_view(tip).is_some());
    let planned = bench.app.tooltip_popup(main, target).expect("settings");
    assert!(!planned.settings.grab);
    bench.send(Message::Hover(None));
    assert!(bench.app.unfocused.tooltip.is_none());
}

/// A bench on a folder of `count` files, with its configuration folder, to remember views.
fn views_bench(name: &str, count: usize) -> Bench {
    let tmp = TempDir::new(name);
    let project = tmp.path().join("projet");
    fs::create_dir_all(project.join("dossier")).expect("folder");
    for i in 0..count {
        fs::write(project.join(format!("fichier-{i:02}.txt")), "x").expect("write");
    }
    let config = Config {
        home: tmp.path().to_path_buf(),
        start: project,
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: Some(mime_apps::Dirs {
            config_home: tmp.path().join("xdg/config"),
            config_dirs: Vec::new(),
            data_home: tmp.path().join("xdg/data"),
            data_dirs: Vec::new(),
        }),
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    };
    let (app, task) = App::new(config);
    let mut bench = Bench { tmp, app };
    drain(&mut bench.app, task);
    bench
}

/// Lot E-13: Ctrl+1 shows the grid of icons, remembered for this folder only, and again at
/// the next start; the arrows go from tile to tile and a line down; the « Vue » submenu
/// offers the views.
#[test]
fn the_view_is_chosen_and_remembered_for_each_folder() {
    use crate::app::{Command, MenuItem, Sub, ViewMode};
    let mut bench = views_bench("views", 20);
    bench.send(Message::Resized(iced::Size::new(1366.0, 768.0)));
    assert_eq!(bench.app.view_mode, ViewMode::List);
    bench.ctrl("1");
    assert_eq!(bench.app.view_mode, ViewMode::Icons);
    assert!(bench.app.content_fade.is_some(), "the new view fades in");
    let _ = bench.app.view();
    // Into a subfolder: the list, its own view; back: the grid again.
    bench.send(Message::Go(Location::Folder(bench.path("projet/dossier"))));
    assert_eq!(bench.app.view_mode, ViewMode::List);
    bench.send(Message::Back);
    assert_eq!(bench.app.view_mode, ViewMode::Icons);
    // The arrows in the grid.
    let columns = bench.app.grid_columns();
    assert!(columns > 2, "several tiles on a line: {columns}");
    bench.press(Named::ArrowRight);
    bench.press(Named::ArrowRight);
    assert_eq!(bench.app.selection.cursor(), Some(1));
    bench.press(Named::ArrowDown);
    assert_eq!(bench.app.selection.cursor(), Some(1 + columns));
    bench.press(Named::ArrowLeft);
    assert_eq!(bench.app.selection.cursor(), Some(columns));
    // A point of the second tile is that tile; the gap between two tiles is none.
    let (width, height) = bench.app.tile_size();
    let top = metrics::LIST_TOP_GAP;
    let gap = sherlock_ui::evidence::GRID_GAP;
    assert_eq!(bench.app.item_at(width + gap + 5.0, top + 5.0), Some(1));
    assert_eq!(bench.app.item_at(width + gap / 2.0, top + 5.0), None);
    assert_eq!(
        bench
            .app
            .tiles_in((0.0, top + height / 2.0, width + gap + 1.0, 1.0)),
        vec![0, 1]
    );
    // The submenu: the views there are, the one shown checked; the others greyed for now.
    let items = bench.app.submenu_items(Sub::View);
    assert!(items.iter().any(|i| matches!(
        i,
        MenuItem::Action {
            command: Command::View(ViewMode::Icons),
            checked: true,
            ..
        }
    )));
    // The size of the icons follows the slider, and is kept with the views.
    bench.send(Message::IconSize(100));
    bench.send(Message::IconSizeDone);
    assert_eq!(
        bench.app.view_memory.icon_size,
        sherlock_ui::evidence::GRID_ICON_MAX
    );
    assert!(
        bench.app.grid_columns() < columns,
        "larger tiles, fewer on a line"
    );
    // The next start reads them.
    let file = crate::views::path(&bench.path("xdg/config"));
    let kept = crate::views::read(&file);
    assert_eq!(kept.get(&bench.path("projet")), Some(ViewMode::Icons));
    assert_eq!(kept.icon_size, sherlock_ui::evidence::GRID_ICON_MAX);
    bench.ctrl("2");
    assert_eq!(bench.app.view_mode, ViewMode::List);
}

/// Lot E-13: captures of the grid of icons at two sizes of window, in the system's temporary
/// folder (`evidence-captures/grid-*.png`).
#[test]
fn the_grid_renders_headless() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let (tmp, dir) = mockup_folder();
    let (app, task) = App::new(Config {
        home: tmp.path().to_path_buf(),
        start: dir,
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: None,
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    });
    let mut bench = Bench { tmp, app };
    drain(&mut bench.app, task);
    bench.ctrl("1");
    bench.send(Message::Click(1));
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let dir = std::env::temp_dir().join("evidence-captures");
    fs::create_dir_all(&dir).expect("captures folder");
    for (width, height) in [(1366.0, 768.0), (720.0, 460.0)] {
        bench.send(Message::Resized(iced::Size::new(width, height)));
        bench.app.settle();
        let mut ui =
            simulator::Simulator::with_size(settings.clone(), (width, height), bench.app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let path = dir.join(format!("grid-{width}.png"));
        let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
        let _ = fs::remove_file(dir.join(format!("grid-{width}-{renderer}.png")));
        assert!(snapshot.matches_image(&path).expect("writing the capture"));
    }
}

/// Lot E-13b: the columns view shows the folders above, lit on the way down, and the content
/// of the folder selected on the right; a click in a column above opens there; left goes up,
/// right opens the folder selected.
#[test]
fn the_columns_show_the_way_down_and_what_is_selected() {
    use crate::app::ViewMode;
    let mut bench = views_bench("columns", 3);
    fs::create_dir_all(bench.path("projet/dossier/sous/fond")).expect("folders");
    fs::write(bench.path("projet/dossier/sous/note.txt"), "x").expect("write");
    bench.send(Message::Resized(iced::Size::new(1920.0, 1080.0)));
    bench.send(Message::Go(Location::Folder(bench.path("projet/dossier"))));
    bench.ctrl("3");
    assert_eq!(bench.app.view_mode, ViewMode::Columns);
    let above: Vec<PathBuf> = bench
        .app
        .column_dirs
        .iter()
        .map(|c| c.dir.clone())
        .collect();
    assert_eq!(above.last(), Some(&bench.path("projet")));
    assert!(above.len() <= bench.app.ancestor_room());
    // The folder selected: its content on the right.
    bench.press(Named::ArrowDown);
    assert_eq!(bench.selected(), ["sous"]);
    let peek = bench.app.peek.clone().expect("the column on the right");
    let names: Vec<&str> = peek.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["fond", "note.txt"]);
    let _ = bench.app.view();
    // Only the column of the folder shown holds its items.
    let left = bench.app.shown_column_left();
    let y = metrics::LIST_TOP_GAP + 1.0;
    assert_eq!(bench.app.item_at(left + 10.0, y), Some(0));
    assert_eq!(bench.app.item_at(left - 10.0, y), None);
    // Right opens it, left goes back up with it selected.
    bench.press(Named::ArrowRight);
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/dossier/sous"))
    );
    bench.press(Named::ArrowLeft);
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/dossier"))
    );
    assert_eq!(bench.selected(), ["sous"]);
    // A click on a file in the column on the right shows it in its folder.
    bench.send(Message::PeekClick(1));
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/dossier/sous"))
    );
    assert_eq!(bench.selected(), ["note.txt"]);
    // A click on a folder of a column above opens it.
    let projet = bench.path("projet");
    let depth = bench
        .app
        .column_dirs
        .iter()
        .position(|c| c.dir == projet)
        .expect("projet above");
    let index = bench.app.column_dirs[depth]
        .entries
        .iter()
        .position(|e| e.name == "dossier")
        .expect("dossier listed");
    bench.send(Message::ColumnClick(depth, index));
    assert_eq!(
        bench.app.location,
        Location::Folder(bench.path("projet/dossier"))
    );
}

/// Lot E-13b: captures of the columns at two sizes of window (`evidence-captures/columns-*`).
#[test]
fn the_columns_render_headless() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let (tmp, dir) = mockup_folder();
    let (app, task) = App::new(Config {
        home: tmp.path().to_path_buf(),
        start: dir.join("src"),
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: None,
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    });
    let mut bench = Bench { tmp, app };
    drain(&mut bench.app, task);
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let dir = std::env::temp_dir().join("evidence-captures");
    fs::create_dir_all(&dir).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    for (width, height) in [(1366.0, 768.0), (720.0, 460.0)] {
        bench.send(Message::Resized(iced::Size::new(width, height)));
        // From the list each time: the folders above are read for this width.
        bench.ctrl("2");
        bench.ctrl("3");
        if bench.app.selection.is_empty() {
            bench.send(Message::Click(0));
        }
        bench.app.settle();
        let mut ui =
            simulator::Simulator::with_size(settings.clone(), (width, height), bench.app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let path = dir.join(format!("columns-{width}.png"));
        let _ = fs::remove_file(dir.join(format!("columns-{width}-{renderer}.png")));
        assert!(snapshot.matches_image(&path).expect("writing the capture"));
    }
}

/// Lot E-13c: the gallery shows an item large, the first when none is selected, over a strip
/// that follows the arrows; a click on a tile of the strip shows it.
#[test]
fn the_gallery_shows_an_item_large_over_its_strip() {
    use crate::app::ViewMode;
    let mut bench = views_bench("gallery", 40);
    bench.send(Message::Resized(iced::Size::new(1366.0, 768.0)));
    bench.ctrl("4");
    assert_eq!(bench.app.view_mode, ViewMode::Gallery);
    assert_eq!(bench.selected(), ["dossier"], "the first item, large");
    assert!(
        !bench.app.panes().preview,
        "no pane beside: the gallery shows it"
    );
    bench.press(Named::ArrowRight);
    bench.press(Named::ArrowRight);
    assert_eq!(bench.selected(), ["fichier-01.txt"]);
    bench.press(Named::ArrowLeft);
    assert_eq!(bench.selected(), ["fichier-00.txt"]);
    // Far along the strip: only the tiles in sight are built, and it scrolled there.
    bench.press(Named::End);
    let (first, last) = bench.app.strip_range();
    assert!(first > 0 && last == 41, "{first}..{last}");
    let _ = bench.app.view();
    // A tile of the strip, under the pointer, is that item.
    bench.press(Named::Home);
    let step = sherlock_ui::evidence::GALLERY_TILE + sherlock_ui::evidence::GRID_GAP;
    let y = bench.app.list_height() - sherlock_ui::evidence::GALLERY_STRIP
        + sherlock_ui::evidence::GALLERY_STRIP_PADDING
        + 5.0;
    let x = sherlock_ui::evidence::GRID_GAP + 2.0 * step + 5.0;
    assert_eq!(bench.app.item_at(x, y), Some(2));
    assert_eq!(
        bench.app.item_at(x, 10.0),
        None,
        "the item shown large is no tile"
    );
    // Through the list and back: the selection is kept.
    bench.press(Named::ArrowRight);
    bench.ctrl("2");
    bench.ctrl("4");
    assert_eq!(
        bench.selected(),
        ["fichier-00.txt"],
        "the selection is kept"
    );
}

/// Lot E-13c: captures of the gallery at two sizes of window (`evidence-captures/gallery-*`).
#[test]
fn the_gallery_renders_headless() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let (tmp, dir) = mockup_folder();
    let (app, task) = App::new(Config {
        home: tmp.path().to_path_buf(),
        start: dir,
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: None,
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    });
    let mut bench = Bench { tmp, app };
    drain(&mut bench.app, task);
    bench.ctrl("4");
    let docker = bench
        .app
        .entries
        .iter()
        .position(|e| e.name == "Dockerfile")
        .expect("Dockerfile listed");
    bench.send(Message::Click(docker));
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let dir = std::env::temp_dir().join("evidence-captures");
    fs::create_dir_all(&dir).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    for (width, height) in [(1366.0, 768.0), (720.0, 460.0)] {
        bench.send(Message::Resized(iced::Size::new(width, height)));
        bench.app.settle();
        let mut ui =
            simulator::Simulator::with_size(settings.clone(), (width, height), bench.app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let path = dir.join(format!("gallery-{width}.png"));
        let _ = fs::remove_file(dir.join(format!("gallery-{width}-{renderer}.png")));
        assert!(snapshot.matches_image(&path).expect("writing the capture"));
    }
}

/// Lot E-13d: a folder of the list unfolds under its triangle, its items a step to the right;
/// Right and Left unfold and fold from the keyboard, a subfolder folds with its parent; the
/// other views and a search show the folder alone.
#[test]
fn the_list_unfolds_its_folders() {
    let mut bench = views_bench("unfold", 2);
    fs::create_dir_all(bench.path("projet/dossier/sous")).expect("folders");
    fs::write(bench.path("projet/dossier/dedans.txt"), "x").expect("write");
    let dossier = bench.path("projet/dossier");
    bench.send(Message::Disclose(dossier.clone()));
    assert!(bench.app.is_unfolded(&dossier));
    let depths: Vec<(&str, u8)> = bench
        .app
        .entries
        .iter()
        .map(|e| (e.name.as_str(), e.depth))
        .collect();
    assert_eq!(
        depths,
        [
            ("dossier", 0),
            ("sous", 1),
            ("dedans.txt", 1),
            ("fichier-00.txt", 0),
            ("fichier-01.txt", 0)
        ]
    );
    let _ = bench.app.view();
    // The keyboard: down to « sous », Right unfolds it, Left folds it, Left again goes up to
    // its folder, Left once more folds that one, and « sous » with it.
    bench.select("sous");
    bench.press(Named::ArrowRight);
    assert!(bench.app.is_unfolded(&bench.path("projet/dossier/sous")));
    bench.press(Named::ArrowLeft);
    assert!(!bench.app.is_unfolded(&bench.path("projet/dossier/sous")));
    bench.press(Named::ArrowRight);
    bench.press(Named::ArrowLeft);
    bench.press(Named::ArrowLeft);
    assert_eq!(bench.selected(), ["dossier"]);
    bench.press(Named::ArrowRight);
    bench.select("sous");
    bench.press(Named::ArrowRight);
    bench.select("dossier");
    bench.press(Named::ArrowLeft);
    assert!(!bench.app.is_unfolded(&dossier));
    assert!(!bench.app.is_unfolded(&bench.path("projet/dossier/sous")));
    assert_eq!(bench.app.entries.len(), 3);
    // Unfolded again: the grid shows the folder alone, the list its items again.
    bench.send(Message::Disclose(dossier.clone()));
    bench.ctrl("1");
    assert_eq!(bench.app.entries.len(), 3);
    bench.ctrl("2");
    assert_eq!(bench.app.entries.len(), 5);
    // Elsewhere and back: folded.
    bench.send(Message::Go(Location::Folder(dossier.clone())));
    bench.send(Message::Back);
    assert!(!bench.app.is_unfolded(&dossier));
}

/// Lot E-13d: captures of the list with a folder unfolded, at two sizes of window
/// (`evidence-captures/unfolded-*`).
#[test]
fn the_unfolded_list_renders_headless() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let (tmp, dir) = mockup_folder();
    let (app, task) = App::new(Config {
        home: tmp.path().to_path_buf(),
        start: dir.clone(),
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: None,
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    });
    let mut bench = Bench { tmp, app };
    drain(&mut bench.app, task);
    bench.send(Message::Disclose(dir.join("src")));
    bench.select("main.rs");
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let out = std::env::temp_dir().join("evidence-captures");
    fs::create_dir_all(&out).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    for (width, height) in [(1366.0, 768.0), (720.0, 460.0)] {
        bench.send(Message::Resized(iced::Size::new(width, height)));
        bench.app.settle();
        let mut ui =
            simulator::Simulator::with_size(settings.clone(), (width, height), bench.app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let path = out.join(format!("unfolded-{width}.png"));
        let _ = fs::remove_file(out.join(format!("unfolded-{width}-{renderer}.png")));
        assert!(snapshot.matches_image(&path).expect("writing the capture"));
    }
}

/// Lot E-14: the grid shows the thumbnails of the pictures in sight, made off the interface
/// thread and kept in the freedesktop cache; those out of sight are not made.
#[test]
fn the_grid_shows_the_thumbnails_of_what_is_in_sight() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let tmp = TempDir::new("thumbnails");
    let photos = tmp.path().join("Photos");
    fs::create_dir_all(&photos).expect("folder");
    for i in 0..60u8 {
        let color = image::Rgba([i.wrapping_mul(40), 120, 255 - i.wrapping_mul(4), 255]);
        image::RgbaImage::from_pixel(320, 200, color)
            .save(photos.join(format!("photo-{i:02}.png")))
            .expect("write");
    }
    let cache = tmp.path().join("cache/thumbnails");
    let (app, task) = App::new(Config {
        home: tmp.path().to_path_buf(),
        start: photos.clone(),
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: None,
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: Some(cache.clone()),
    });
    let mut bench = Bench { tmp, app };
    drain(&mut bench.app, task);
    bench.send(Message::Resized(iced::Size::new(1366.0, 768.0)));
    bench.ctrl("1");
    let ready = |b: &Bench| {
        b.app
            .entries
            .iter()
            .filter(|e| b.app.thumbnails.get(e).is_some())
            .count()
    };
    let shown = ready(&bench);
    assert!(shown > 0, "the pictures in sight have their thumbnails");
    assert!(shown < 60, "not those out of sight: {shown}");
    assert!(bench.app.thumbnails.get(&bench.app.entries[0]).is_some());
    // Kept in the cache, under the MD5 of their URI.
    let first = photos.join("photo-00.png");
    let kept = crate::thumbs::cached_path(&cache, &crate::thumbs::uri(&first));
    assert!(kept.exists());
    // Captures at two sizes (`evidence-captures/thumbnails-*`).
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let out = std::env::temp_dir().join("evidence-captures");
    fs::create_dir_all(&out).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    for (width, height) in [(1366.0, 768.0), (720.0, 460.0)] {
        bench.send(Message::Resized(iced::Size::new(width, height)));
        bench.app.settle();
        let mut ui =
            simulator::Simulator::with_size(settings.clone(), (width, height), bench.app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let path = out.join(format!("thumbnails-{width}.png"));
        let _ = fs::remove_file(out.join(format!("thumbnails-{width}-{renderer}.png")));
        assert!(snapshot.matches_image(&path).expect("writing the capture"));
    }
}

/// Lot E-15: the search's tokens keep a kind, a date, a size; the search reaches the
/// subfolders when asked; Escape forgets it all. Captures at two sizes
/// (`evidence-captures/tokens-*`).
#[test]
fn the_search_tokens_narrow_and_reach_the_subfolders() {
    use crate::app::{Command, Token};
    use crate::filter::{DateFilter, KindFilter, Scope, SizeFilter};
    let _theme = crate::testing::in_theme(Theme::Dark);
    let mut bench = views_bench("tokens", 0);
    let project = bench.path("projet");
    fs::write(project.join("vacances.jpg"), "x").expect("write");
    fs::write(project.join("film.mkv"), "x").expect("write");
    fs::write(project.join("rapport.pdf"), "x").expect("write");
    fs::create_dir_all(project.join("dossier/archives")).expect("folders");
    fs::write(project.join("dossier/archives/rapport-2025.pdf"), "x").expect("write");
    bench.send(Message::Go(Location::Folder(project.join("dossier"))));
    bench.send(Message::Back);
    assert!(!bench.app.filter_bar_shown());
    bench.ctrl("f");
    assert!(bench.app.filter_bar_shown());
    // The « Type » token: its menu stays open while kinds are checked.
    bench.send(Message::TokenMenu(Token::Kind));
    assert!(bench.app.menu.is_some());
    bench.send(Message::Run(Command::FilterKind(KindFilter::Image)));
    bench.send(Message::Run(Command::FilterKind(KindFilter::Video)));
    assert!(bench.app.menu.is_some(), "a check box keeps the menu");
    let mut names = bench.names();
    names.sort_unstable();
    assert_eq!(names, ["film.mkv", "vacances.jpg"]);
    assert_eq!(bench.app.token_label(Token::Kind), "Type : Images, Vidéos");
    bench.press(Named::Escape);
    // Today, and small: both still there; large: none.
    bench.send(Message::Run(Command::FilterDate(Some(DateFilter::Today))));
    bench.send(Message::Run(Command::FilterSize(Some(SizeFilter::Small))));
    assert_eq!(bench.names().len(), 2);
    bench.send(Message::Run(Command::FilterSize(Some(SizeFilter::Large))));
    assert!(bench.names().is_empty());
    bench.send(Message::ClearFilters);
    // « rapport », in the folder, then in the subfolders too.
    bench.send(Message::Search("rapport".into()));
    assert_eq!(bench.names(), ["rapport.pdf"]);
    bench.send(Message::SetScope(Scope::Subfolders));
    let mut names = bench.names();
    names.sort_unstable();
    assert_eq!(names, ["rapport-2025.pdf", "rapport.pdf"]);
    bench.send(Message::Run(Command::FilterKind(KindFilter::Document)));
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let out = std::env::temp_dir().join("evidence-captures");
    fs::create_dir_all(&out).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    for (width, height) in [(1366.0, 768.0), (720.0, 460.0)] {
        bench.send(Message::Resized(iced::Size::new(width, height)));
        bench.app.settle();
        let mut ui =
            simulator::Simulator::with_size(settings.clone(), (width, height), bench.app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let path = out.join(format!("tokens-{width}.png"));
        let _ = fs::remove_file(out.join(format!("tokens-{width}-{renderer}.png")));
        assert!(snapshot.matches_image(&path).expect("writing the capture"));
    }
    // Escape forgets the search and its tokens.
    bench.press(Named::Escape);
    assert!(!bench.app.filter_bar_shown());
    assert_eq!(bench.app.filters, crate::filter::Filters::default());
    assert_eq!(bench.names().len(), 4);
}

/// Lot E-15b: the « Présentation » menu sorts and groups the list; each group shows under a
/// header row, which no click selects, and the rows below it are where they are drawn.
/// Captures at two sizes (`evidence-captures/groups-*`).
#[test]
fn the_list_groups_its_items_under_headers() {
    use crate::app::{Command, GroupBy, MenuItem, Sub};
    let _theme = crate::testing::in_theme(Theme::Dark);
    let mut bench = views_bench("groups", 2);
    let project = bench.path("projet");
    fs::write(project.join("photo.png"), "x").expect("write");
    fs::write(project.join("film.mkv"), "x").expect("write");
    bench.send(Message::Go(Location::Folder(project.join("dossier"))));
    bench.send(Message::Back);
    bench.send(Message::PresentationMenu);
    assert_eq!(
        bench.app.menu_items(false),
        [
            MenuItem::Submenu(Sub::SortBy),
            MenuItem::Submenu(Sub::GroupBy),
            MenuItem::Submenu(Sub::View)
        ]
    );
    bench.send(Message::Run(Command::GroupBy(GroupBy::Kind)));
    assert!(bench.app.menu.is_none());
    assert_eq!(
        bench.names(),
        [
            "dossier",
            "photo.png",
            "fichier-00.txt",
            "fichier-01.txt",
            "film.mkv"
        ]
    );
    let headers: Vec<&str> = bench.app.groups.iter().map(|(_, h)| *h).collect();
    assert_eq!(headers, ["Dossiers", "Images", "Documents", "Vidéos"]);
    // Row 0 is a header, row 1 the folder, row 2 the next header, row 3 the picture.
    let row = |r: usize| metrics::LIST_TOP_GAP + (r as f32 + 0.5) * metrics::LIST_ROW_HEIGHT;
    assert_eq!(bench.app.item_at(10.0, row(0)), None);
    assert_eq!(bench.app.item_at(10.0, row(1)), Some(0));
    assert_eq!(bench.app.item_at(10.0, row(2)), None);
    assert_eq!(bench.app.item_at(10.0, row(3)), Some(1));
    assert_eq!(bench.app.row_of(4), 8, "under four headers");
    bench.press(Named::ArrowDown);
    bench.press(Named::ArrowDown);
    assert_eq!(bench.selected(), ["photo.png"]);
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let out = std::env::temp_dir().join("evidence-captures");
    fs::create_dir_all(&out).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    for (width, height) in [(1366.0, 768.0), (720.0, 460.0)] {
        bench.send(Message::Resized(iced::Size::new(width, height)));
        bench.app.settle();
        let mut ui =
            simulator::Simulator::with_size(settings.clone(), (width, height), bench.app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let path = out.join(format!("groups-{width}.png"));
        let _ = fs::remove_file(out.join(format!("groups-{width}-{renderer}.png")));
        assert!(snapshot.matches_image(&path).expect("writing the capture"));
    }
    // The grid shows the folder without groups; « Aucun » takes them away.
    bench.ctrl("1");
    assert!(!bench.app.grouped());
    bench.ctrl("2");
    bench.send(Message::Run(Command::GroupBy(GroupBy::None)));
    assert!(bench.app.groups.is_empty());
}

/// Lot Q-56: « Se connecter en tant que… », from the server's right-click menu or from its
/// button, opens the sheet even when the guest got in; a share the guest may not read opens it
/// too.
#[test]
fn a_server_offers_to_connect_as_someone() {
    use crate::app::{Command, MenuItem};
    use crate::network::Server;
    use sherlock_ui::texts::evidence as t;
    let mut bench = Bench::new("login-as");
    let host = String::from("nas.local");
    bench.send(Message::Servers(vec![Server {
        name: "NAS du salon".into(),
        host: host.clone(),
    }]));
    // The guest got in: the server's folder is shown.
    fs::create_dir_all(bench.path("nas")).expect("folder");
    bench.send(Message::ServerMounted(host.clone(), Ok(bench.path("nas"))));
    assert!(bench.app.login.is_none());
    bench.send(Message::ServerMenu(host.clone()));
    let items = bench.app.menu_items(false);
    let has = |label: &str| {
        items
            .iter()
            .any(|i| matches!(i, MenuItem::Action { label: l, .. } if *l == label))
    };
    assert!(has(t::LOGIN_AS.get()) && has(t::EJECT.get()));
    bench.send(Message::Run(Command::ServerLoginAs));
    let login = bench.app.login.clone().expect("sheet open");
    assert_eq!(login.server, "NAS du salon");
    bench.send(Message::LoginCancel);
    // The button beside the server does the same.
    bench.send(Message::LoginAs(host.clone()));
    assert!(bench.app.login.is_some());
    bench.send(Message::LoginCancel);
    // A share the guest may not read: the listing fails, the sheet asks.
    bench.send(Message::Go(Location::Folder(bench.path("nas/private"))));
    assert!(bench.app.login.as_ref().is_some_and(|l| l.host == host));
}

/// The bounds of the first glass of a view that asks for the blur behind it (lot UI-12).
struct BlurredGlass;

impl iced_test::selector::Selector for BlurredGlass {
    type Output = iced::Rectangle;

    fn select(&mut self, candidate: iced_test::selector::Candidate<'_>) -> Option<Self::Output> {
        match candidate {
            iced_test::selector::Candidate::Custom { state, bounds, .. }
                if state
                    .downcast_ref::<iced_exwlshell::BlurRegions>()
                    .is_some() =>
            {
                Some(bounds)
            }
            _ => None,
        }
    }

    fn description(&self) -> String {
        String::from("glass asking for the blur")
    }
}

/// Lot UI-12: the sidebar is glass that asks the compositor for the blur behind the window,
/// as the Finder's; the right-click menu's popup asks for it behind its menu. Captures of the
/// window at two sizes (`evidence-captures/glass-*`).
#[test]
fn the_sidebar_and_the_popups_ask_for_the_blur() {
    let _theme = crate::testing::in_theme(Theme::Dark);
    let mut bench = bench_with_files("glass", 3);
    bench.send(Message::Resized(iced::Size::new(1366.0, 768.0)));
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let mut ui =
        simulator::Simulator::with_size(settings.clone(), (1366.0, 768.0), bench.app.view());
    let sidebar = ui.find(BlurredGlass).expect("the sidebar's glass");
    assert_eq!((sidebar.x, sidebar.width), (0.0, metrics::SIDEBAR_WIDTH));
    drop(ui);
    // The menu's popup.
    bench.app.pretend_wayland();
    bench.send(Message::Cursor(iced::Point::new(400.0, 300.0)));
    bench.send(Message::RightClick(None));
    bench.app.settle();
    let (popup, _) = bench.app.popups.menu.expect("menu popup");
    let view = bench.app.popup_view(popup).expect("its view");
    let mut ui = simulator::Simulator::with_size(settings.clone(), (400.0, 400.0), view);
    let menu = ui.find(BlurredGlass).expect("the menu's glass");
    assert!(menu.width >= metrics::CONTEXT_MENU_WIDTH);
    drop(ui);
    bench.press(Named::Escape);
    bench.app.settle();
    bench.send(Message::Inert);
    let out = std::env::temp_dir().join("evidence-captures");
    fs::create_dir_all(&out).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    for (width, height) in [(1366.0, 768.0), (720.0, 460.0)] {
        bench.send(Message::Resized(iced::Size::new(width, height)));
        bench.app.settle();
        let mut ui =
            simulator::Simulator::with_size(settings.clone(), (width, height), bench.app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let path = out.join(format!("glass-{width}.png"));
        let _ = fs::remove_file(out.join(format!("glass-{width}-{renderer}.png")));
        assert!(snapshot.matches_image(&path).expect("writing the capture"));
    }
}

/// Lot UI-12b: on Wayland the sheets are a popup as large as the window, over it, their glass
/// asking for the window blurred behind; the window no longer draws them; the popup follows
/// the window's size, and goes with the sheet, or closes it when the compositor dismisses it.
#[test]
fn the_sheets_are_a_popup_over_the_window() {
    use crate::network::Server;
    let mut bench = bench_with_files("sheets", 2);
    let main = bench.app.pretend_wayland();
    bench.send(Message::Resized(iced::Size::new(1366.0, 768.0)));
    let host = String::from("nas.local");
    bench.send(Message::Servers(vec![Server {
        name: "NAS".into(),
        host: host.clone(),
    }]));
    bench.send(Message::LoginAs(host.clone()));
    let (sheet, size) = bench.app.popups.sheet.expect("the sheets' popup");
    assert_eq!(size, (1366, 768));
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let view = bench.app.popup_view(sheet).expect("the sheet's view");
    let mut ui = simulator::Simulator::with_size(settings.clone(), (1366.0, 768.0), view);
    let glass = ui.find(BlurredGlass).expect("the sheet's glass");
    assert!(
        glass.x > metrics::SIDEBAR_WIDTH,
        "the sheet, not the sidebar"
    );
    drop(ui);
    assert!(bench.app.popup_view(main).is_none());
    // The window's size changes: a popup of the new size.
    bench.send(Message::Resized(iced::Size::new(1000.0, 700.0)));
    let (again, size) = bench.app.popups.sheet.expect("still a popup");
    assert!(again != sheet && size == (1000, 700));
    // Captures of the sheet's popup at two sizes (`evidence-captures/sheet-*`).
    let out = std::env::temp_dir().join("evidence-captures");
    fs::create_dir_all(&out).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    for (width, height) in [(1366.0, 768.0), (720.0, 460.0)] {
        bench.send(Message::Resized(iced::Size::new(width, height)));
        bench.app.settle();
        let (sheet, _) = bench.app.popups.sheet.expect("the sheets' popup");
        let view = bench.app.popup_view(sheet).expect("the sheet's view");
        let mut ui = simulator::Simulator::with_size(settings.clone(), (width, height), view);
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let path = out.join(format!("sheet-{width}.png"));
        let _ = fs::remove_file(out.join(format!("sheet-{width}-{renderer}.png")));
        assert!(snapshot.matches_image(&path).expect("writing the capture"));
    }
    // « Annuler »: the popup goes.
    bench.send(Message::LoginCancel);
    assert!(bench.app.popups.sheet.is_none());
    // A click in another application: the compositor closes the popup, the sheet closes.
    bench.send(Message::LoginAs(host));
    let (sheet, _) = bench.app.popups.sheet.expect("the sheets' popup");
    bench.send(Message::WindowClosed(sheet));
    assert!(bench.app.login.is_none() && bench.app.popups.sheet.is_none());
}

/// Lot E-16: the folders are filled, the folders of the user with their pictogram, in the grid,
/// the list, the sidebar; captures in `target/tmp/folders-*`, grid and list, at
/// 1366 × 768 and 720 × 460.
#[test]
fn the_folders_are_filled_with_their_face() {
    use crate::app::ViewMode;
    use sherlock_ui::folder::{BODY, Folder};
    let _theme = crate::testing::in_theme(Theme::Dark);
    let mut bench = views_bench("faces", 2);
    let names = [
        sherlock_ui::texts::evidence::DESKTOP,
        sherlock_ui::texts::evidence::DOCUMENTS,
        sherlock_ui::texts::evidence::DOWNLOADS,
        sherlock_ui::texts::evidence::PICTURES,
        sherlock_ui::texts::evidence::MUSIC,
        sherlock_ui::texts::evidence::VIDEOS,
    ];
    for name in names {
        fs::create_dir_all(bench.path(name.get())).expect("folder");
    }
    fs::write(bench.path("note.txt"), "x").expect("write");
    let faces = &bench.app.config.faces;
    assert_eq!(places::face(faces, &bench.path("Musique")), Folder::Music);
    assert_eq!(places::face(faces, &bench.path("projet")), Folder::Plain);
    bench.send(Message::Go(Location::Folder(
        bench.tmp.path().to_path_buf(),
    )));
    for (key, mode, name) in [
        ("1", ViewMode::Icons, "grid"),
        ("2", ViewMode::List, "list"),
    ] {
        bench.ctrl(key);
        assert_eq!(bench.app.view_mode, mode);
        for size in [(1366.0, 768.0), (720.0, 460.0)] {
            bench.send(Message::Resized(iced::Size::new(size.0, size.1)));
            bench.app.settle();
            let (picture, _) = capture_at(&bench.app, &format!("folders-{name}-{}", size.0), size);
            let body = picture
                .pixels()
                .filter(|p| p.0 == [BODY.r, BODY.g, BODY.b])
                .count();
            assert!(
                body > 200,
                "{name} {size:?}: the folders are filled ({body})"
            );
        }
    }
}

/// Lot E-16: a file shows the icon of its type in the icon theme, the closest type first, down
/// to its generic family; a `.desktop` file its application's; a type without one the glyph of
/// its family. Captures in `target/tmp/types-*`, grid and list, at 1366 × 768 and 720 × 460.
#[test]
fn the_files_show_the_icon_of_their_type() {
    use crate::app::ViewMode;
    let _theme = crate::testing::in_theme(Theme::Dark);
    let svg = |rgb: &str| {
        format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'>\
             <rect x='2' y='1' width='12' height='14' fill='{rgb}'/></svg>"
        )
    };
    // The data of the bench: a MIME database and a hicolor theme of three icons.
    let mut bench = views_bench("types", 0);
    let data = bench.path("xdg/data");
    fs::create_dir_all(data.join("mime")).expect("mime");
    fs::write(
        data.join("mime/globs2"),
        "50:application/pdf:*.pdf\n50:text/plain:*.txt\n50:text/x-csrc:*.c\n\
         50:application/x-desktop:*.desktop\n50:audio/mpeg:*.mp3\n",
    )
    .expect("globs");
    fs::write(data.join("mime/subclasses"), "text/x-csrc text/plain\n").expect("subclasses");
    let hicolor = data.join("icons/hicolor");
    for folder in ["scalable/mimetypes", "scalable/apps", "scalable/places"] {
        fs::create_dir_all(hicolor.join(folder)).expect("theme");
    }
    fs::write(
        hicolor.join("index.theme"),
        "[Icon Theme]\nName=Hicolor\nDirectories=scalable/mimetypes,scalable/apps,scalable/places\n\n\
         [scalable/mimetypes]\nSize=64\nMinSize=8\nMaxSize=512\nType=Scalable\nContext=MimeTypes\n\n\
         [scalable/apps]\nSize=64\nMinSize=8\nMaxSize=512\nType=Scalable\nContext=Applications\n\n\
         [scalable/places]\nSize=64\nMinSize=8\nMaxSize=512\nType=Scalable\nContext=Places\n",
    )
    .expect("index");
    // hicolor's PDF in orange, SherlockOS's `unknown` in red: the captures show the latter.
    let pdf_orange = "#ff8000";
    fs::write(
        hicolor.join("scalable/mimetypes/application-pdf.svg"),
        svg(pdf_orange),
    )
    .expect("pdf");
    fs::write(
        hicolor.join("scalable/mimetypes/text-x-generic.svg"),
        svg("#00ff00"),
    )
    .expect("txt");
    fs::write(hicolor.join("scalable/apps/kate.svg"), svg("#ff00ff")).expect("app");
    // SherlockOS's theme (lot UI-13) alone draws the types (lot E-20): its text icon, its
    // `unknown` for the others, and its music folder; another theme's folder or type does not
    // replace the drawing or SherlockOS's icon.
    let ours = data.join("icons").join(icon_theme::sherlockos::THEME);
    for folder in ["scalable/mimetypes", "scalable/places"] {
        fs::create_dir_all(ours.join(folder)).expect("theme");
    }
    fs::write(
        ours.join("index.theme"),
        icon_theme::sherlockos::index_theme(),
    )
    .expect("index");
    fs::write(
        ours.join("scalable/mimetypes/text-x-generic.svg"),
        svg("#ffff00"),
    )
    .expect("txt");
    fs::write(ours.join("scalable/mimetypes/unknown.svg"), svg("#ff0000")).expect("unknown");
    fs::write(
        ours.join("scalable/places/folder-music.svg"),
        svg("#00ffff"),
    )
    .expect("music");
    fs::write(hicolor.join("scalable/places/folder.svg"), svg("#0000ff")).expect("other");

    for (name, content) in [
        ("rapport.pdf", ""),
        ("note.txt", ""),
        ("main.c", ""),
        (
            "editeur.desktop",
            "[Desktop Entry]\nType=Application\nName=Editeur\nIcon=kate\n",
        ),
        ("chanson.mp3", ""),
    ] {
        fs::write(bench.path(&format!("projet/{name}")), content).expect("write");
    }
    // The catalog read again with the data in place, then the folder.
    bench.send(Message::DefaultSet(true));
    bench.send(Message::Go(Location::Folder(
        bench.tmp.path().to_path_buf(),
    )));
    bench.send(Message::Go(Location::Folder(bench.path("projet"))));
    let entry = |bench: &Bench, name: &str| {
        bench
            .app
            .entries
            .iter()
            .find(|e| e.name == name)
            .cloned()
            .expect("entry")
    };
    for name in ["rapport.pdf", "note.txt", "main.c", "editeur.desktop"] {
        let e = entry(&bench, name);
        assert!(
            bench.app.type_icon(&e).is_some(),
            "{name}: the icon of the theme"
        );
    }
    let from_ours = |path: &Path| {
        path.components()
            .any(|c| c.as_os_str() == icon_theme::sherlockos::THEME)
    };
    let note = entry(&bench, "note.txt");
    let (note_icon, _) = bench.app.type_icons.found(&note).expect("note");
    assert!(
        from_ours(note_icon),
        "SherlockOS's text icon first: {note_icon:?}"
    );
    let pdf = entry(&bench, "rapport.pdf");
    let (pdf_icon, _) = bench.app.type_icons.found(&pdf).expect("pdf");
    assert!(
        pdf_icon.ends_with("SherlockOS/scalable/mimetypes/unknown.svg"),
        "SherlockOS's unknown, not hicolor's PDF: {pdf_icon:?}"
    );
    use sherlock_ui::folder::Folder;
    let (music, _) = bench
        .app
        .folder_icon(Folder::Music)
        .expect("SherlockOS's music folder");
    assert!(from_ours(music));
    assert!(
        bench.app.folder_icon(Folder::Plain).is_none(),
        "drawn: not SherlockOS's"
    );
    assert!(
        bench.app.folder_icon(Folder::Documents).is_none(),
        "drawn: none in the theme"
    );
    // Without `audio-x-generic` in the theme, the song too takes its `unknown`; the glyph of
    // its family shows only until then.
    let song = entry(&bench, "chanson.mp3");
    let (song_icon, _) = bench.app.type_icons.found(&song).expect("song");
    assert!(song_icon.ends_with("SherlockOS/scalable/mimetypes/unknown.svg"));
    assert_eq!(bench.app.type_glyph(&song), sherlock_ui::icon::Icon::Music);
    for (key, mode, name) in [
        ("1", ViewMode::Icons, "grid"),
        ("2", ViewMode::List, "list"),
    ] {
        bench.ctrl(key);
        assert_eq!(bench.app.view_mode, mode);
        for size in [(1366.0, 768.0), (720.0, 460.0)] {
            bench.send(Message::Resized(iced::Size::new(size.0, size.1)));
            bench.app.settle();
            let (picture, _) = capture_at(&bench.app, &format!("types-{name}-{}", size.0), size);
            let red = picture
                .pixels()
                .filter(|p| p.0[0] > 240 && p.0[1] < 20 && p.0[2] < 20)
                .count();
            assert!(
                red > 30,
                "{name} {size:?}: SherlockOS's unknown drawn ({red})"
            );
        }
    }
}

/// Lot E-18: a colour tag given to the selection from the menu's row of dots, kept on the
/// file (its `user.xdg.tags`, or Evidence's file of tags), shown as a dot by the name in every
/// view, and taken away again; captures in `target/tmp/tags-{dark,light}-{grid,list}-*`.
#[test]
fn a_colour_tag_is_given_shown_and_taken_away() {
    use crate::app::{Command, ViewMode};
    use sherlock_ui::evidence::TAG_COLORS;
    let mut bench = views_bench("tags", 3);
    let red = bench.app.tag_names.0[0].clone();
    bench.click("fichier-01.txt");
    bench.send(Message::Run(Command::ToggleTag(0)));
    bench.send(Message::Run(Command::ToggleTag(4)));
    let file = bench.path("projet/fichier-01.txt");
    assert_eq!(
        crate::tags::read(&file),
        [red.clone(), bench.app.tag_names.0[4].clone()]
    );
    assert!(bench.app.selection_tagged(0) && !bench.app.selection_tagged(1));
    // Read again with the folder: the tags come with the file.
    bench.send(Message::Go(Location::Folder(bench.path("projet/dossier"))));
    bench.send(Message::Go(Location::Folder(bench.path("projet"))));
    let entry = bench
        .app
        .entries
        .iter()
        .find(|e| e.name == "fichier-01.txt")
        .expect("entry");
    assert_eq!(entry.tags.len(), 2);
    for (which, theme) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = crate::testing::in_theme(which);
        for (key, mode, view) in [
            ("1", ViewMode::Icons, "grid"),
            ("2", ViewMode::List, "list"),
        ] {
            bench.ctrl(key);
            assert_eq!(bench.app.view_mode, mode);
            for size in [(1366.0, 768.0), (720.0, 460.0)] {
                bench.send(Message::Resized(iced::Size::new(size.0, size.1)));
                bench.app.settle();
                let name = format!("tags-{theme}-{view}-{}", size.0);
                let (picture, _) = capture_at(&bench.app, &name, size);
                let red_dot = TAG_COLORS[0];
                let dots = picture
                    .pixels()
                    .filter(|p| p.0 == [red_dot.r, red_dot.g, red_dot.b])
                    .count();
                assert!(dots > 10, "{name}: the red dot drawn ({dots})");
            }
        }
    }
    // Every selected item has it: the dot takes it away.
    bench.click("fichier-01.txt");
    bench.send(Message::Run(Command::ToggleTag(0)));
    assert_eq!(crate::tags::read(&file), [bench.app.tag_names.0[4].clone()]);
    bench.send(Message::Run(Command::ToggleTag(4)));
    assert!(crate::tags::read(&file).is_empty());
}

/// Lot E-18b: the sidebar's « Étiquettes » search a tag through the home folder and its
/// subfolders; the search's « Étiquette » token keeps the tagged items of a folder; a colour
/// renamed keeps its files. Captures of the sidebar and of the menu's dots, dark and light, in
/// `target/tmp/tags-sidebar-*`.
#[test]
fn the_tags_are_searched_filtered_and_renamed() {
    use crate::app::{Command, ViewMode};
    let mut bench = views_bench("tags-search", 3);
    fs::create_dir_all(bench.path("projet/dossier/loin")).expect("folder");
    fs::write(bench.path("projet/dossier/loin/note.md"), "x").expect("write");
    let red = bench.app.tag_names.0[0].clone();
    crate::tags::write(
        &bench.path("projet/dossier/loin/note.md"),
        std::slice::from_ref(&red),
    )
    .expect("tag");
    crate::tags::write(
        &bench.path("projet/fichier-02.txt"),
        std::slice::from_ref(&red),
    )
    .expect("tag");
    // The sidebar's red: everything red under the home folder, however deep.
    bench.send(Message::ShowTag(0));
    let mut found: Vec<&str> = bench.names();
    found.sort_unstable();
    assert_eq!(found, ["fichier-02.txt", "note.md"]);
    // The token, in a folder: only its red items.
    bench.send(Message::Go(Location::Folder(bench.path("projet"))));
    assert_eq!(bench.names().len(), 4);
    bench.send(Message::Run(Command::FilterTag(0)));
    assert_eq!(bench.names(), ["fichier-02.txt"]);
    for (which, theme) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = crate::testing::in_theme(which);
        bench.ctrl("2");
        assert_eq!(bench.app.view_mode, ViewMode::List);
        for size in [(1366.0, 768.0), (720.0, 460.0)] {
            bench.send(Message::Resized(iced::Size::new(size.0, size.1)));
            bench.app.settle();
            let _ = capture_at(
                &bench.app,
                &format!("tags-sidebar-{theme}-{}", size.0),
                size,
            );
        }
    }
    // Red renamed « Urgent »: the name is kept, and so is the file's tag, under its new name.
    bench.send(Message::RenameTag(0));
    bench.send(Message::RenameTagInput(String::from("Urgent")));
    bench.send(Message::RenameTagSubmit);
    assert_eq!(bench.app.tag_names.0[0], "Urgent");
    assert_eq!(
        crate::tags::read(&bench.path("projet/dossier/loin/note.md")),
        ["Urgent"]
    );
    let file = bench.app.tag_names_file.clone().expect("names file");
    assert_eq!(crate::tags::Names::read(&file).0[0], "Urgent");
    // A name with a comma, or another colour's, is refused.
    bench.send(Message::RenameTag(1));
    bench.send(Message::RenameTagInput(String::from("Urgent")));
    bench.send(Message::RenameTagSubmit);
    assert_eq!(
        bench.app.tag_names.0[1],
        sherlock_ui::texts::evidence::TAG_NAMES[1]
    );
}

/// Lot I-01b: Evidence speaks French and English (ADR 0047), the same window in each: the
/// list, the grid and the menu of a selection; captures in `target/tmp/i18n-{fr,en}-*`.
#[test]
fn evidence_speaks_french_and_english() {
    use crate::app::ViewMode;
    use sherlock_ui::i18n::{Language, set_thread_language};
    for (language, code, status) in [
        (Language::French, "fr", "5 éléments, 1 sélectionné"),
        (Language::English, "en", "5 items, 1 selected"),
    ] {
        set_thread_language(Some(language));
        let mut bench = views_bench(&format!("i18n-{code}"), 4);
        crate::tags::write(
            &bench.path("projet/fichier-01.txt"),
            &[sherlock_ui::texts::evidence::TAG_NAMES[0].get().to_owned()],
        )
        .expect("tag");
        bench.send(Message::Go(Location::Folder(bench.path("projet/dossier"))));
        bench.send(Message::Go(Location::Folder(bench.path("projet"))));
        bench.click("fichier-01.txt");
        assert_eq!(sherlock_ui::texts::evidence::status(5, 1), status);
        let kind = bench
            .app
            .entries
            .iter()
            .find(|e| e.name == "fichier-01.txt");
        let kind = kind.map(|e| e.labels.kind.clone()).unwrap_or_default();
        assert_eq!(kind, if code == "fr" { "Texte" } else { "Text" });
        for (key, mode, view) in [
            ("2", ViewMode::List, "list"),
            ("1", ViewMode::Icons, "grid"),
        ] {
            bench.ctrl(key);
            assert_eq!(bench.app.view_mode, mode);
            for size in [(1366.0, 768.0), (720.0, 460.0)] {
                bench.send(Message::Resized(iced::Size::new(size.0, size.1)));
                bench.app.settle();
                let _ = capture_at(&bench.app, &format!("i18n-{code}-{view}-{}", size.0), size);
            }
        }
        bench.send(Message::Resized(iced::Size::new(1366.0, 768.0)));
        bench.ctrl("2");
        bench.send(Message::Cursor(iced::Point::new(520.0, 260.0)));
        bench.send(Message::RightClick(Some(2)));
        bench.app.settle();
        let _ = capture(&bench.app, &format!("i18n-{code}-menu"));
        set_thread_language(None);
    }
}

/// Sends `events` to the real widgets under the pointer at `at`, as the window would, and gives
/// their messages to the application.
fn through_widgets(bench: &mut Bench, at: (f32, f32), events: Vec<Event>) {
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let mut ui = simulator::Simulator::with_size(settings, (1366.0, 768.0), bench.app.view());
    ui.point_at(at);
    let mut all = vec![Event::Mouse(iced::mouse::Event::CursorMoved {
        position: iced::Point::new(at.0, at.1),
    })];
    all.extend(events);
    ui.simulate(all);
    let messages: Vec<Message> = ui.into_messages().collect();
    for message in messages {
        bench.send(message);
    }
}

#[test]
fn dragging_still_works_after_a_click_and_a_shift_click_through_the_widgets() {
    let mut bench = bench_with_files("repro", 12);
    bench.send(Message::Resized(iced::Size::new(1366.0, 768.0)));
    bench.app.settle();
    let sent = bench.app.dnd_for_tests();
    let down = || Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left));
    let at = |i: usize| row_point(i);
    // Drag works at first.
    through_widgets(&mut bench, at(3), vec![down()]);
    through_widgets(&mut bench, (at(3).0, at(3).1 + 40.0), vec![]);
    assert_eq!(dragged(&sent), Some(vec!["f01.txt".to_owned()]));
    let_go(&mut bench);
    bench.app.clicks = Default::default();
    // Click on the top, Shift+click on the bottom.
    through_widgets(&mut bench, at(1), vec![down()]);
    bench.send(Message::Released);
    bench.app.clicks = Default::default();
    bench.send(Message::Modifiers(Modifiers::SHIFT));
    through_widgets(&mut bench, at(9), vec![down()]);
    bench.send(Message::Released);
    bench.send(Message::Modifiers(Modifiers::empty()));
    assert_eq!(bench.selected().len(), 9);
    through_widgets(&mut bench, at(5), vec![down()]);
    through_widgets(&mut bench, (at(5).0, at(5).1 + 40.0), vec![]);
    assert_eq!(dragged(&sent).map(|d| d.len()), Some(9));
}
