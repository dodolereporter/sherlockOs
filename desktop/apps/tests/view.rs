//! The applications view on neutral fixtures: what it lists, the search, the pages, the
//! keyboard, starting an application, the frames it asks for, and its rendering without a
//! screen in both themes.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use apps::app::{Entry, Key, Message, View};
use apps::catalog::Catalog;
use iced::{Element, Length, Point, Size};
use iced_test::simulator::Simulator;
use launcher::apps::Apps;
use launcher::source::Command;
use mime_apps::{DesktopEntry, Dirs};
use sherlock_ui::apps::{self as look, text as texts};
use sherlock_ui::color::{self, Theme};
use sherlock_ui::theme;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

/// The user's folder first, then the system's: the same desktop id is read once, from the
/// user's folder.
fn dirs() -> Dirs {
    Dirs {
        config_home: fixtures().join("config"),
        config_dirs: Vec::new(),
        data_home: fixtures().join("home"),
        data_dirs: vec![fixtures().join("system")],
    }
}

fn terminal() -> Option<Vec<OsString>> {
    Some(vec!["test-terminal".into(), "-e".into()])
}

/// SherlockOS's icon theme as the session installs it (`icons/SherlockOS`), made from its
/// sources as `just icons` makes it (lot UI-13d) for the applications of the fixtures, at the
/// size of the view, and looked up as the session does: in it first (lot UI-13). Made once per
/// test process.
fn icons() -> icon_theme::Lookup {
    static MADE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let data = MADE.get_or_init(|| {
        let data = std::env::temp_dir().join(format!("apps-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let sources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/source");
        let names = [
            "evidence",
            "control-room",
            "games",
            "inquiry",
            "installer",
            "lab",
        ];
        let only = icon_theme::make::Only {
            names: Some(names.map(String::from).to_vec()),
            sizes: Some(vec![64]),
        };
        if let Err(error) = icon_theme::make::build(&sources, &data.join("icons/SherlockOS"), &only)
        {
            panic!("cannot make the icon theme: {error}");
        }
        data
    });
    icon_theme::session_lookup(std::slice::from_ref(data), None, None)
}

fn catalog() -> Catalog {
    let apps = Apps::load(&dirs(), &["fr_FR".into(), "fr".into()], terminal())
        .with_icons(icons().context("Applications"))
        .with_icon_size(look::ICON_LOOKUP, look::ICON_SCALE);
    Catalog::new(apps).with_fallback(icons())
}

/// `count` applications named « Application 001 » and on.
fn many(count: usize) -> Catalog {
    let entries: Vec<DesktopEntry> = (0..count)
        .filter_map(|i| {
            let text = format!(
                "[Desktop Entry]\nType=Application\nName=Application {i:03}\nExec=app{i}\n"
            );
            let path = PathBuf::from(format!("/apps/app{i}.desktop"));
            mime_apps::entry::parse(&format!("app{i}.desktop"), &path, &text, &[])
        })
        .collect();
    assert_eq!(entries.len(), count);
    Catalog::new(Apps::new(entries, None))
}

type Started = Arc<Mutex<Vec<Command>>>;

/// A view whose starts are recorded instead of run.
fn recorded(catalog: Catalog) -> (View, Started) {
    let started: Started = Arc::default();
    let record = Arc::clone(&started);
    let spawn: launcher::app::Spawn = Arc::new(move |command: &Command, _: Option<&str>| {
        if let Ok(mut record) = record.lock() {
            record.push(command.clone());
        }
        Ok(1)
    });
    (
        View::new(catalog, spawn).with_dock_file(dock_file()),
        started,
    )
}

/// A dock file of its own for each view, never the user's, pinning Evidence only.
fn dock_file() -> PathBuf {
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("apps-dock-{}-{n}", std::process::id()));
    let path = dir.join("dock/dock.conf");
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(error) = std::fs::create_dir_all(dir.join("dock"))
        .and_then(|()| std::fs::write(&path, "[Dock]\nPinned=evidence;\n"))
    {
        panic!("cannot write the dock file: {error}");
    }
    path
}

fn names(view: &View) -> Vec<&str> {
    view.tiles().map(|t| t.name()).collect()
}

fn later(seconds: u64) -> Message {
    Message::Frame(Instant::now() + Duration::from_secs(seconds))
}

#[test]
fn every_application_once_by_name_in_its_language() {
    let catalog = catalog();
    let all: Vec<&str> = catalog.tiles().iter().map(|t| t.name()).collect();
    assert_eq!(
        all,
        [
            "Calculatrice",
            "Control Room",
            "Éditeur de texte",
            "Evidence",
            "Firefox",
            "Gestionnaire de paquets et de mises à jour",
            "Inquiry",
            "Installeur",
            "Kitty",
            "Konsole",
            "Labo",
            "Top",
        ]
    );
    // The user's entry hides the system's one of the same id, even when it is `Hidden`.
    let editor = catalog
        .tiles()
        .iter()
        .find(|t| t.id() == "org.example.Editor")
        .expect("editor");
    assert_eq!(editor.command.program, OsString::from("example-editor"));
    assert!(!all.contains(&"Old editor") && !all.contains(&"Removed app"));
    // In a subfolder, its id takes the folder.
    assert!(
        catalog
            .tiles()
            .iter()
            .any(|t| t.id() == "kde-org.kde.konsole")
    );
    // English without a French name; a terminal application without a terminal is left out.
    let english = Catalog::load(&dirs(), &[], None);
    let names: Vec<&str> = english.tiles().iter().map(|t| t.name()).collect();
    assert!(names.contains(&"Calculator") && names.contains(&"Editor"));
    assert!(!names.contains(&"Top"));
    // A terminal application runs in the terminal; the icons come from their theme.
    let top = catalog
        .tiles()
        .iter()
        .find(|t| t.name() == "Top")
        .expect("top");
    assert_eq!(top.command.program, OsString::from("test-terminal"));
    let evidence = &catalog.tiles()[3];
    let icon = catalog.icon(evidence).expect("evidence's icon");
    assert!(icon.ends_with("64x64@2/apps/evidence.png"), "{icon:?}");
    assert_eq!(catalog.icon(&catalog.tiles()[4]), None, "Firefox has none");
}

/// Lot UI-15: an application without an icon of its own shows the one of its desktop id, then
/// a generic one of its categories; its initial only when no theme has any.
#[test]
fn the_icon_falls_back_to_the_id_then_to_generic_names() {
    let data = std::env::temp_dir().join(format!("apps-fallback-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let theme = data.join("icons/hicolor");
    for (folder, names) in [
        ("apps", &["kitty", "utilities-terminal"][..]),
        ("categories", &["applications-system"][..]),
    ] {
        std::fs::create_dir_all(theme.join(folder)).unwrap();
        for name in names {
            std::fs::write(theme.join(folder).join(format!("{name}.svg")), "<svg/>").unwrap();
        }
    }
    std::fs::write(
        theme.join("index.theme"),
        "[Icon Theme]\nName=Hicolor\nDirectories=apps,categories\n\n\
         [apps]\nSize=128\nContext=Applications\nType=Scalable\nMinSize=1\nMaxSize=512\n\n\
         [categories]\nSize=128\nContext=Categories\nType=Scalable\nMinSize=1\nMaxSize=512\n",
    )
    .unwrap();
    let lookup = icon_theme::Lookup::new(std::slice::from_ref(&data), None, None);
    let apps = Apps::load(&dirs(), &["fr_FR".into(), "fr".into()], terminal())
        .with_icons(lookup.clone().context("Applications"));
    let catalog = Catalog::new(apps).with_fallback(lookup);
    let icon = |name: &str| {
        let tile = catalog.tiles().iter().find(|t| t.name() == name).unwrap();
        catalog
            .icon(tile)
            .and_then(|p| Some(p.file_stem()?.to_string_lossy().into_owned()))
    };
    // Its desktop id; a terminal's generic icon; its category's; nothing at all.
    assert_eq!(icon("Kitty").as_deref(), Some("kitty"));
    assert_eq!(icon("Konsole").as_deref(), Some("utilities-terminal"));
    assert_eq!(icon("Top").as_deref(), Some("applications-system"));
    assert_eq!(icon("Calculatrice"), None);
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn the_categories_come_from_the_entries() {
    use apps::categories::Category;
    let catalog = catalog();
    assert_eq!(
        catalog.categories(),
        [
            Category::All,
            Category::Development,
            Category::Internet,
            Category::Utilities,
            Category::System,
        ]
    );
    let names = |query: &str, category| -> Vec<&str> {
        catalog
            .filter(query, category)
            .into_iter()
            .map(|i| catalog.tiles()[i].name())
            .collect()
    };
    assert_eq!(
        names("", Category::Utilities),
        ["Calculatrice", "Éditeur de texte"]
    );
    assert_eq!(names("", Category::All).len(), 12);
    assert_eq!(names("kon", Category::System), ["Konsole"]);
    assert!(names("kon", Category::Utilities).is_empty());
    let recent = catalog.places(&["kitty".into(), "gone".into(), "evidence".into()]);
    let recent: Vec<&str> = recent.iter().map(|i| catalog.tiles()[*i].name()).collect();
    assert_eq!(recent, ["Kitty", "Evidence"]);
}

/// Lot D-73: what an application does finds it, in French and in English, as in the launcher.
#[test]
fn the_search_finds_applications_by_synonyms() {
    use apps::categories::Category;
    let catalog = catalog();
    let first = |query: &str| {
        let found = catalog.filter(query, Category::All);
        found.first().map(|i| catalog.tiles()[*i].name().to_owned())
    };
    // Evidence (FileManager), Control Room (Settings), Firefox (WebBrowser).
    for (query, name) in [
        ("fichiers", "Evidence"),
        ("explorateur", "Evidence"),
        ("finder", "Evidence"),
        ("settings", "Control Room"),
        ("parametres", "Control Room"),
        ("navigateur", "Firefox"),
        ("browser", "Firefox"),
    ] {
        assert_eq!(first(query).as_deref(), Some(name), "{query}");
    }
    // The name of an application comes before the synonyms of the others.
    assert_eq!(first("evidence").as_deref(), Some("Evidence"));
}

#[test]
fn the_search_filters_as_the_launcher_does() {
    let (mut view, _) = recorded(catalog());
    assert_eq!(view.shown.len(), 12);
    assert_eq!(view.selected, None, "nothing selected before a key");
    let _ = view.update(Message::Query("calc".into()));
    assert_eq!(names(&view), ["Calculatrice"]);
    assert_eq!(view.selected, Some(0), "the first one is selected");
    // Accents, generic names, scattered letters.
    let _ = view.update(Message::Query("EDIT".into()));
    assert_eq!(names(&view)[0], "Éditeur de texte");
    let _ = view.update(Message::Query("navigateur".into()));
    assert_eq!(names(&view), ["Firefox"]);
    let _ = view.update(Message::Query("ffx".into()));
    assert_eq!(names(&view), ["Firefox"]);
    let _ = view.update(Message::Query("zzz".into()));
    assert!(view.shown.is_empty());
    assert_eq!(view.selected, None);
    // Escape empties the search, then closes.
    let _ = view.update(Message::Key(Key::Escape));
    assert_eq!((view.query.as_str(), view.shown.len()), ("", 12));
    assert!(!view.closing);
    let _ = view.update(Message::Key(Key::Escape));
    assert!(view.closing);
}

/// Lot UI-15: the arrows go along the lines, the recent ones first; Tab goes round the chips.
#[test]
fn the_keyboard_moves_on_the_lines_and_the_chips() {
    use apps::app::Mode;
    use apps::categories::Category;
    let (view, _) = recorded(many(30));
    let mut view = view.with_recents(vec!["app5".into(), "gone".into(), "app2".into()]);
    let _ = view.update(Message::Resized(Size::new(1920.0, 1080.0)));
    assert_eq!(view.layout().columns, 7);
    assert_eq!(view.recent.len(), 2, "the recent ones still installed");
    assert_eq!(names(&view)[..2], ["Application 005", "Application 002"]);
    // The first arrow selects the first recent one; Down goes to the grid, same column.
    let _ = view.update(Message::Key(Key::Down));
    assert_eq!(view.selected, Some(0));
    let _ = view.update(Message::Key(Key::Right));
    let _ = view.update(Message::Key(Key::Down));
    assert_eq!(view.selected, Some(2 + 1));
    let _ = view.update(Message::Key(Key::Down));
    assert_eq!(view.selected, Some(2 + 7 + 1));
    // Up from the grid's first line to the recent ones; to their last when it is shorter.
    for _ in 0..5 {
        let _ = view.update(Message::Key(Key::Right));
    }
    assert_eq!(view.selected, Some(2 + 7 + 6));
    let _ = view.update(Message::Key(Key::Up));
    let _ = view.update(Message::Key(Key::Up));
    assert_eq!(view.selected, Some(1));
    // Left and Right go from a line to the next; nothing past the ends.
    let _ = view.update(Message::Key(Key::Right));
    assert_eq!(view.selected, Some(2));
    let _ = view.update(Message::Key(Key::Left));
    let _ = view.update(Message::Key(Key::Left));
    let _ = view.update(Message::Key(Key::Left));
    assert_eq!(view.selected, Some(0));
    let _ = view.update(Message::Key(Key::Up));
    assert_eq!(view.selected, Some(0));
    // The last line is shorter: Down lands on its last tile.
    let _ = view.update(Message::Key(Key::Right));
    let _ = view.update(Message::Key(Key::Down));
    for _ in 0..5 {
        let _ = view.update(Message::Key(Key::Right));
    }
    assert_eq!(view.selected, Some(2 + 6));
    for _ in 0..4 {
        let _ = view.update(Message::Key(Key::Down));
    }
    assert_eq!(view.selected, Some(2 + 29));
    // The list: one per line, no recent row.
    let _ = view.update(Message::Mode(Mode::List));
    assert!(view.recent.is_empty() && view.selected.is_none());
    let _ = view.update(Message::Key(Key::Down));
    let _ = view.update(Message::Key(Key::Down));
    assert_eq!(view.selected, Some(1));
    // Tab and Shift+Tab go round the chips: « Toutes », then « Autres » here.
    assert_eq!(view.categories, [Category::All, Category::Other]);
    let _ = view.update(Message::Key(Key::Tab));
    assert_eq!(view.category, Category::Other);
    let _ = view.update(Message::Key(Key::Tab));
    assert_eq!(view.category, Category::All);
    let _ = view.update(Message::Key(Key::BackTab));
    assert_eq!(view.category, Category::Other);
    assert_eq!(view.shown.len(), 30);
    // A smaller screen: fewer columns.
    let _ = view.update(Message::Resized(Size::new(800.0, 600.0)));
    assert!(view.layout().columns < 7);
}
#[test]
fn enter_starts_the_first_result_once() {
    let (mut view, started) = recorded(catalog());
    // Enter before any key starts nothing.
    let _ = view.update(Message::Key(Key::Enter));
    assert!(started.lock().expect("record").is_empty());
    let _ = view.update(Message::Query("kit".into()));
    let _ = view.update(Message::Key(Key::Enter));
    let _ = view.update(Message::Key(Key::Enter));
    let _ = view.update(Message::Launch(0));
    let started = started.lock().expect("record").clone();
    assert_eq!(started.len(), 1, "{started:?}");
    assert_eq!(started[0].program, OsString::from("kitty"));
    assert!(view.closing);
    assert_eq!(view.launched, Some(0));
}

/// Where the cell at `column` of the first line of the grid is, without recent ones and with
/// one row of chips.
fn cell_at(view: &View, column: usize) -> Point {
    let layout = view.layout();
    let inside = look::PADDING + sherlock_ui::metrics::BORDER_WIDTH;
    let left = (view.size.width - layout.width) / 2.0 + inside + look::GRID_PADDING;
    let chips = 2.0 * look::CHIPS_PADDING + look::CHIP_HEIGHT;
    let top = layout.top + inside + look::SEARCH_HEIGHT + sherlock_ui::metrics::BORDER_WIDTH;
    Point::new(
        left + look::CELL_WIDTH * (column as f32 + 0.5),
        top + chips + look::cell_height() / 2.0,
    )
}

#[test]
fn a_click_starts_a_tile_and_a_click_beside_closes() {
    for (width, height) in SCREENS {
        let (mut view, _) = recorded(catalog());
        let _ = view.update(Message::Resized(Size::new(width, height)));
        let view = view.opened();
        let mut ui =
            Simulator::with_size(launcher::settings(), (width, height), view.view_screen());
        ui.point_at(cell_at(&view, 1));
        let _ = ui.simulate(iced_test::simulator::click());
        // Beside the glass, in a corner of the screen.
        ui.point_at(Point::new(10.0, height - 10.0));
        let _ = ui.simulate(iced_test::simulator::click());
        // The tile under the pointer is followed for a drag to the dock (D-41d).
        let messages: Vec<Message> = ui
            .into_messages()
            .filter(|m| !matches!(m, Message::Hover(..)))
            .collect();
        assert!(
            matches!(messages.as_slice(), [Message::Launch(1), Message::Dismiss]),
            "{width} × {height}: {messages:?}"
        );
    }
}
/// Lot D-41d: a press on a tile that moves away drags the application to the dock, through
/// the Wayland thread of the surface. Without Wayland (here), nothing starts: the view stays,
/// and the tile still starts on a click.
#[test]
fn a_tile_dragged_without_wayland_leaves_the_view_open() {
    let (mut view, _) = recorded(catalog());
    let _ = view.update(Message::Resized(Size::new(1920.0, 1080.0)));
    let mut view = view.opened();
    let _ = view.update(Message::Pointer(Point::new(500.0, 300.0)));
    let _ = view.update(Message::Hover(1, true));
    let _ = view.update(Message::Button(true));
    let _ = view.update(Message::Pointer(Point::new(700.0, 900.0)));
    assert!(!view.closing, "no drag without the Wayland thread");
    let _ = view.update(Message::Button(false));
    let _ = view.update(Message::Hover(1, false));
    let _ = view.update(Message::Launch(1));
    assert_eq!(view.launched, Some(1));
}

/// Fading out, the view takes no more input: a right click opens no menu (lot UI-06).
#[test]
fn a_view_fading_out_opens_no_menu() {
    let (mut view, started) = recorded(catalog());
    let _ = view.update(Message::Resized(Size::new(1920.0, 1080.0)));
    let mut view = view.opened();
    let _ = view.update(Message::Menu(1));
    assert!(view.menu.is_some(), "a menu opens while the view is shown");
    let _ = view.update(Message::CloseMenu);
    let _ = view.update(Message::Dismiss);
    let _ = view.update(Message::Menu(1));
    assert!(view.menu.is_none(), "no menu while it fades out");
    assert!(started.lock().unwrap().is_empty());
}

/// « Réduire les animations » is global to the process: the tests of the motion, one at a time.
static MOTION: Mutex<()> = Mutex::new(());

#[test]
fn nothing_is_drawn_at_rest() {
    let _motion = MOTION.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut view, _) = recorded(many(80));
    assert!(view.animating(), "it opens");
    let _ = view.update(later(2));
    assert!(!view.animating(), "open: no frame asked for");
    assert!((view.presence() - 1.0).abs() < look::OPEN_PRECISION);
    // Typing, arrows, chips and resizes draw once, and ask for no frame.
    let _ = view.update(Message::Query("app".into()));
    let _ = view.update(Message::Key(Key::Right));
    let _ = view.update(Message::Key(Key::Tab));
    assert!(!view.animating());
    // Closing springs out, and the last frame ends the program.
    let _ = view.update(Message::Dismiss);
    assert!(view.animating());
    assert!(view.update(later(6)).units() > 0, "exit");
}

/// The glass springs in and out, past its size and back; with « Réduire les animations », it
/// is there and gone at once.
#[test]
fn the_glass_springs_unless_motion_is_reduced() {
    use launcher::service::Request;
    let _motion = MOTION.lock().unwrap_or_else(PoisonError::into_inner);
    let mut view = resident(many(5));
    let _ = view.update(Message::Service(Request::Toggle));
    assert!(view.animating() && view.presence() < 0.5, "it springs in");
    let peak = (1..40)
        .map(|ms| {
            let _ = view.update(Message::Frame(
                Instant::now() + Duration::from_millis(ms * 10),
            ));
            view.presence()
        })
        .fold(0.0, f64::max);
    assert!(peak > 1.0, "past its size: {peak}");
    let _ = view.update(later(2));
    let _ = view.update(Message::Service(Request::Toggle));
    assert!(view.animating(), "it springs out");
    let _ = view.update(later(4));
    sherlock_ui::motion::set_reduced(true);
    let _ = view.update(Message::Service(Request::Toggle));
    let shown = (view.presence(), view.animating());
    let _ = view.update(Message::Service(Request::Toggle));
    let gone = (view.presence(), view.animating());
    sherlock_ui::motion::set_reduced(false);
    assert_eq!(shown, (1.0, false), "at once");
    assert_eq!(gone.0, 0.0);
}

/// A capture sets the active theme: one at a time.
static THEME: Mutex<()> = Mutex::new(());

fn in_theme(which: Theme) -> MutexGuard<'static, ()> {
    let guard = THEME.lock().unwrap_or_else(PoisonError::into_inner);
    color::set_active(which);
    guard
}

/// The view over the desktop background, as the launcher's captures: the glass is dense
/// enough that the wallpaper and the compositor's blur behind it change little, and the
/// captures stay small.
fn on_desktop(element: Element<'_, Message>) -> Element<'_, Message> {
    iced::widget::container(element)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::desktop)
        .into()
}

/// Writes the screenshot to `target/tmp/<name>-tiny-skia.png`, returns its size in bytes.
fn capture(view: &View, name: &str) -> Result<u64, Box<dyn std::error::Error>> {
    let size = (view.size.width, view.size.height);
    let mut ui = Simulator::with_size(launcher::settings(), size, on_desktop(view.view_screen()));
    let snapshot = ui.snapshot(&theme::theme())?;
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
    let written = path.with_file_name(format!("{name}-tiny-skia.png"));
    let _ = std::fs::remove_file(&written);
    snapshot.matches_image(&path)?;
    Ok(std::fs::metadata(&written)?.len())
}

fn shows(view: &View, text: &str) -> bool {
    let size = (view.size.width, view.size.height);
    let mut ui = Simulator::with_size(launcher::settings(), size, view.view_screen());
    ui.find(text).is_ok()
}

/// The screens of the captures, in logical pixels: 1366 × 768 and 1920 × 1080 at scale 1,
/// 2560 × 1600 at scale 1.5 (1707 × 1067), 3840 × 2160 at scale 2 (1920 × 1080). The simulator
/// draws at scale 2: the 1920 × 1080 capture is the 4K screen, pixel for pixel.
const SCREENS: [(f32, f32); 3] = [
    (1366.0, 768.0),
    (1920.0, 1080.0),
    (2560.0 / 1.5, 1600.0 / 1.5),
];

/// The wallpaper of the active theme, from the collection.
fn wallpaper() -> PathBuf {
    let name = match color::active() {
        Theme::Dark => "first-clue.jpg",
        Theme::Light => "first-clue-light.jpg",
    };
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/wallpapers")
        .join(name)
}

/// Applications started lately, in the captures.
const RECENT: [&str; 4] = ["inquiry", "evidence", "org.example.Calculator", "firefox"];

/// The opened view of the fixtures on a screen of `width` by `height`, with recent ones.
fn opened(width: f32, height: f32) -> View {
    let (mut view, _) = recorded(catalog());
    let _ = view.update(Message::Surface(iced::window::Id::unique()));
    let _ = view.update(Message::Resized(Size::new(width, height)));
    view.with_recents(RECENT.map(String::from).to_vec())
        .opened()
}

#[test]
fn the_view_renders_on_every_screen_in_both_themes() {
    use apps::app::Mode;
    use apps::categories::Category;
    for (which, suffix) in [(Theme::Dark, ""), (Theme::Light, "-light")] {
        let _theme = in_theme(which);
        for ((width, height), name) in
            SCREENS
                .into_iter()
                .zip(["1366x768", "1920x1080", "2560x1600"])
        {
            let view = opened(width, height);
            assert!(shows(&view, "Calculatrice"));
            assert!(shows(&view, &texts::RECENT.get().to_uppercase()));
            let name = format!("apps-{name}{suffix}");
            assert!(capture(&view, &name).expect("screenshot written") > 10_000);
        }
        // A search, an arrow pressed: the recent ones go.
        let mut view = opened(1920.0, 1080.0);
        let _ = view.update(Message::Query("e".into()));
        let _ = view.update(Message::Key(Key::Right));
        assert!(view.recent.is_empty());
        let name = format!("apps-search{suffix}");
        assert!(capture(&view, &name).expect("screenshot written") > 10_000);
        let _ = view.update(Message::Query("zzz".into()));
        assert!(shows(&view, texts::NOTHING.get()));
        // The list, a chip chosen.
        let mut view = opened(1366.0, 768.0);
        let _ = view.update(Message::Mode(Mode::List));
        let _ = view.update(Message::Category(Category::System));
        let _ = view.update(Message::Key(Key::Down));
        let name = format!("apps-list{suffix}");
        assert!(capture(&view, &name).expect("screenshot written") > 10_000);
    }
    color::set_active(Theme::Dark);
    let _theme = in_theme(Theme::Dark);
    // A small screen, and many applications with their icons, scrolled by the arrows.
    let view = opened(800.0, 600.0);
    assert!(capture(&view, "apps-800x600").expect("screenshot written") > 10_000);
    let (mut view, _) = recorded(full_page());
    let _ = view.update(Message::Resized(Size::new(1920.0, 1080.0)));
    let view = view.opened();
    assert!(capture(&view, "apps-many").expect("screenshot written") > 10_000);
}

/// The place of the tile named `name` among those shown.
fn place(view: &View, name: &str) -> usize {
    view.tiles()
        .position(|t| t.name() == name)
        .unwrap_or(usize::MAX)
}

#[test]
fn the_menu_pins_to_the_dock_and_shows_in_evidence() {
    let (mut view, started) = recorded(catalog());
    let file = view.dock_file().expect("dock file").to_path_buf();
    let kitty = place(&view, "Kitty");
    let _ = view.update(Message::Pointer(Point::new(300.0, 200.0)));
    let _ = view.update(Message::Menu(kitty));
    let menu = view.menu.clone().expect("menu");
    assert_eq!(menu.entries, [(Entry::Keep, true), (Entry::Show, true)]);
    assert_eq!(menu.at, Point::new(300.0, 200.0));
    // « Garder dans le Dock » writes the dock's file, after what was pinned.
    let _ = view.update(Message::MenuPick(Entry::Keep));
    assert!(view.menu.is_none());
    let text = std::fs::read_to_string(&file).expect("dock file");
    assert_eq!(text, "[Dock]\nPinned=evidence;kitty;\n");
    assert!(!view.closing, "the view stays");
    // Pinned now: « Retirer du Dock ».
    let _ = view.update(Message::Menu(kitty));
    assert_eq!(
        view.menu.as_ref().map(|m| m.entries[0].0),
        Some(Entry::Unpin)
    );
    let _ = view.update(Message::MenuPick(Entry::Unpin));
    let text = std::fs::read_to_string(&file).expect("dock file");
    assert_eq!(text, "[Dock]\nPinned=evidence;\n");
    // A click beside or Escape closes the menu, not the view.
    let _ = view.update(Message::Menu(kitty));
    let _ = view.update(Message::Dismiss);
    assert!(view.menu.is_none() && !view.closing);
    let _ = view.update(Message::Menu(kitty));
    let _ = view.update(Message::Key(Key::Escape));
    assert!(view.menu.is_none() && !view.closing);
    // « Afficher dans Evidence »: Evidence on the folder of the desktop file.
    let _ = view.update(Message::Menu(kitty));
    let _ = view.update(Message::MenuPick(Entry::Show));
    let started = started.lock().expect("record").clone();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].program, std::ffi::OsString::from("evidence"));
    let folder = fixtures().join("system/applications");
    assert_eq!(started[0].args, [folder.into_os_string()]);
    assert!(view.closing);
}

#[test]
fn the_menu_offers_the_dedicated_card_only_on_a_machine_that_has_one() {
    let runner = PathBuf::from("/usr/lib/sherlockos/sherlockos-gpu-run");
    let (view, started) = recorded(many(3));
    let mut view = view.with_gpu_run(Some(runner.clone()));
    let _ = view.update(Message::Menu(0));
    let menu = view.menu.clone().expect("menu");
    assert_eq!(
        menu.entries,
        [
            (Entry::Keep, true),
            (Entry::DedicatedGpu, true),
            (Entry::Show, false)
        ]
    );
    assert_eq!(
        Entry::DedicatedGpu.label(),
        "Lancer avec la carte graphique dédiée"
    );
    let _ = view.update(Message::MenuPick(Entry::DedicatedGpu));
    let started = started.lock().expect("record").clone();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].program, runner.as_os_str());
    assert_eq!(started[0].args, ["app0"]);
    assert!(view.closing);
}

#[test]
fn games_and_launchers_are_not_in_the_view() {
    let entries: Vec<DesktopEntry> = [
        (
            "steam.desktop",
            "Steam",
            "steam %U",
            "Categories=Network;Game;\n",
        ),
        ("fun.desktop", "Fun", "fun", "Categories=Game;ActionGame;\n"),
        ("link.desktop", "Link", "lutris lutris:rungame/x", ""),
        ("notes.desktop", "Notes", "notes", "Categories=Utility;\n"),
    ]
    .iter()
    .filter_map(|(id, name, exec, extra)| {
        let text = format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\n{extra}");
        mime_apps::entry::parse(id, &PathBuf::from(format!("/apps/{id}")), &text, &[])
    })
    .collect();
    let catalog = Catalog::new(Apps::new(entries, None));
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog.tiles()[0].name(), "Notes");
    // No chip of games: the only category left is the one of « Notes ».
    use apps::categories::Category;
    assert_eq!(catalog.categories(), [Category::All, Category::Utilities]);
}

#[test]
fn without_evidence_the_menu_cannot_show() {
    let (mut view, _) = recorded(many(3));
    let _ = view.update(Message::Menu(0));
    let menu = view.menu.clone().expect("menu");
    assert_eq!(menu.entries, [(Entry::Keep, true), (Entry::Show, false)]);
}

#[test]
fn a_right_click_opens_the_menu() {
    let (mut view, _) = recorded(catalog());
    let _ = view.update(Message::Resized(Size::new(1920.0, 1080.0)));
    let view = view.opened();
    let mut ui = Simulator::with_size(launcher::settings(), (1920.0, 1080.0), view.view_screen());
    ui.point_at(cell_at(&view, 2));
    let _ = ui.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
        iced::mouse::Button::Right,
    ))]);
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        messages.iter().any(|m| matches!(m, Message::Menu(2))),
        "{messages:?}"
    );
}

#[test]
fn the_menu_renders_in_both_themes() {
    for (which, suffix) in [(Theme::Dark, ""), (Theme::Light, "-light")] {
        let _theme = in_theme(which);
        let mut view = opened(1920.0, 1080.0);
        // On Firefox, the fourth of the recent ones, under their label.
        let at = cell_at(&view, 3);
        let label = sherlock_ui::launcher::label_height();
        let _ = view.update(Message::Pointer(Point::new(
            at.x + 20.0,
            at.y + label + 10.0,
        )));
        let firefox = place(&view, "Firefox");
        assert_eq!(firefox, 3);
        let _ = view.update(Message::Menu(firefox));
        assert!(shows(&view, sherlock_ui::dock::text::KEEP.get()));
        let name = format!("apps-menu{suffix}");
        assert!(capture(&view, &name).expect("screenshot written") > 10_000);
    }
    color::set_active(Theme::Dark);
}

/// Lot I-03: the view in English, as a session in English shows it, names of the applications
/// included, in both themes; the French captures are those above. `apps-en-*`.
#[test]
fn the_view_speaks_english_when_the_session_does() {
    use apps::app::Mode;
    use apps::categories::Category;
    use sherlock_ui::i18n::{Language, set_thread_language};
    for (which, suffix) in [(Theme::Dark, ""), (Theme::Light, "-light")] {
        let _theme = in_theme(which);
        set_thread_language(Some(Language::English));
        let apps = Apps::load(&dirs(), &["en_US".into(), "en".into()], terminal())
            .with_icons(icons().context("Applications"))
            .with_icon_size(look::ICON_LOOKUP, look::ICON_SCALE);
        let (view, _) = recorded(Catalog::new(apps).with_fallback(icons()));
        let mut view = view;
        let _ = view.update(Message::Surface(iced::window::Id::unique()));
        let _ = view.update(Message::Resized(Size::new(1366.0, 768.0)));
        let mut view = view
            .with_recents(RECENT.map(String::from).to_vec())
            .opened();
        for text in ["Calculator", "RECENT", "APPLICATIONS", "All", "Utilities"] {
            assert!(shows(&view, text), "{text}");
        }
        let name = format!("apps-en-1366x768{suffix}");
        assert!(capture(&view, &name).expect("screenshot written") > 10_000);
        let _ = view.update(Message::Mode(Mode::List));
        let _ = view.update(Message::Category(Category::System));
        assert!(shows(&view, "System"));
        let name = format!("apps-en-list{suffix}");
        assert!(capture(&view, &name).expect("screenshot written") > 10_000);
        let _ = view.update(Message::Query("zzz".into()));
        assert!(shows(&view, "No applications"));
        set_thread_language(None);
    }
    color::set_active(Theme::Dark);
}

/// A resident view of `catalog` (lot P-02), hidden.
fn resident(catalog: Catalog) -> View {
    let (view, _) = recorded(catalog);
    let (_, receiver) = iced::futures::channel::mpsc::unbounded();
    let reload: apps::app::Reload = Arc::new(Catalog::default);
    view.resident(launcher::service::Inbox::from_receiver(receiver), reload)
}

#[test]
fn a_resident_view_toggles_and_opens_afresh_on_all() {
    use launcher::service::Request;
    let _motion = MOTION.lock().unwrap_or_else(PoisonError::into_inner);
    let mut view = resident(many(80));
    assert!(!view.shown() && !view.animating(), "hidden, nothing drawn");
    let _ = view.update(Message::Service(Request::Toggle));
    assert!(view.shown());
    let _ = view.update(Message::Resized(Size::new(1366.0, 768.0)));
    let _ = view.update(Message::Query("application 0".into()));
    let _ = view.update(Message::Key(Key::Right));
    let _ = view.update(Message::Key(Key::Tab));
    // The second press hides it: it fades out, then its surface goes, the program stays.
    // Pressed again at once, the glass barely showed: it may go at the press already.
    let pressed = view.update(Message::Service(Request::Toggle)).units();
    assert!(!view.shown() && view.closing);
    assert!(
        pressed + view.update(later(3)).units() > 0,
        "the surface removed"
    );
    assert!(!view.animating(), "hidden: nothing drawn");
    // Shown again: the search is empty, « Toutes », nothing selected.
    let _ = view.update(Message::Service(Request::Toggle));
    assert!(view.shown());
    assert_eq!(view.query, "");
    assert_eq!((view.category, view.selected), (Default::default(), None));
    assert_eq!(view.tiles().count(), 80);
    // The launcher opening hides it.
    let _ = view.update(Message::Service(Request::Hide));
    assert!(!view.shown());
}

#[test]
fn the_icons_are_drawn_once_at_their_size_on_the_screen() {
    let catalog = catalog();
    let with_icon = catalog
        .tiles()
        .iter()
        .filter(|t| catalog.icon(t).is_some())
        .count();
    assert!(with_icon > 0);
    // 96 logical pixels on a 1920 × 1080 screen, at scale 1.5: 144 pixels.
    let side = apps::icons::side(96.0, 1.5);
    let drawn = apps::icons::draw(&catalog, side, &apps::icons::Rasters::default());
    assert_eq!(drawn.side, 144);
    // Once per file: the terminals share the theme's.
    let mut files: Vec<_> = catalog
        .tiles()
        .iter()
        .filter_map(|t| catalog.icon(t))
        .collect();
    files.sort();
    files.dedup();
    assert_eq!(drawn.icons.len(), files.len());
    // Drawn already: nothing more to draw.
    let again = apps::icons::draw(&catalog, side, &drawn);
    assert!(again.icons.is_empty());
}

/// A full page of applications with the desktop's own icons, for the board.
fn full_page() -> Catalog {
    const NAMES: [&str; 35] = [
        "Archives",
        "Bluetooth",
        "Calendrier",
        "Capture d'écran",
        "Cartes",
        "Contacts",
        "Courrier",
        "Dessin",
        "Dictionnaire",
        "Disques",
        "Éditeur de texte",
        "Enregistreur",
        "Horloge",
        "Imprimantes",
        "Lecteur vidéo",
        "Messagerie",
        "Météo",
        "Moniteur système",
        "Musique",
        "Navigateur",
        "Notes",
        "Paramètres réseau",
        "Photos",
        "Polices",
        "Présentation",
        "Scanner",
        "Tableur",
        "Terminal",
        "Traitement de texte",
        "Une application au nom vraiment très long",
        "Visioconférence",
        "Visionneuse",
        "Jeux de société",
        "Lecteur de livres",
        "Sauvegardes",
    ];
    const ICONS: [&str; 7] = [
        "control-room",
        "evidence",
        "games",
        "inquiry",
        "installer",
        "lab",
        "sherlock",
    ];
    // One of each chip.
    const KINDS: [&str; 9] = [
        "Office;",
        "Graphics;",
        "Development;",
        "Network;",
        "Settings;",
        "AudioVideo;",
        "Utility;",
        "System;",
        "Education;",
    ];
    let entries: Vec<DesktopEntry> = NAMES
        .iter()
        .enumerate()
        .filter_map(|(i, name)| {
            let icon = ICONS[i % ICONS.len()];
            let kind = KINDS[i % KINDS.len()];
            let text = format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec=app{i}\nIcon={icon}\n\
                 Categories={kind}\n"
            );
            let path = PathBuf::from(format!("/apps/app{i}.desktop"));
            mime_apps::entry::parse(&format!("app{i}.desktop"), &path, &text, &[])
        })
        .collect();
    let apps = Apps::new(entries, None)
        .with_icons(icons().context("Applications"))
        .with_icon_size(look::ICON_LOOKUP, look::ICON_SCALE);
    Catalog::new(apps).with_fallback(icons())
}

/// The board of the opening (lot P-02c): for each theme and screen, a row of six frames of the
/// opening and the view open, over the sharp wallpaper, in
/// `target/tmp/apps-opening-board.png`.
#[test]
#[ignore = "slow: cargo test -p apps --test view -- --ignored board"]
fn the_opening_board() {
    use image::{GenericImage as _, RgbaImage, imageops};
    const TIMES: [u64; 6] = [0, 25, 50, 80, 120, 180];
    const SIDE: (u32, u32) = (480, 270);
    const GAP: u32 = 12;
    let screens = [(1920.0, 1080.0), (1366.0, 768.0)];
    let columns = TIMES.len() as u32 + 1;
    let rows = 2 * screens.len() as u32;
    let mut board = RgbaImage::from_pixel(
        columns * (SIDE.0 + GAP) + GAP,
        rows * (SIDE.1 + GAP) + GAP,
        image::Rgba([40, 44, 52, 255]),
    );
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let mut line = 0;
    for (which, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        let sharp = image::open(wallpaper()).unwrap().to_rgba8();
        let sharp =
            iced::widget::image::Handle::from_rgba(sharp.width(), sharp.height(), sharp.into_raw());
        for (width, height) in screens {
            let (mut view, _) = recorded(full_page());
            let _ = view.update(Message::Surface(iced::window::Id::unique()));
            let _ = view.update(Message::Resized(Size::new(width, height)));
            let base = Instant::now();
            let moments = TIMES.iter().map(|ms| Duration::from_millis(*ms));
            for (column, at) in moments.chain([Duration::from_secs(3)]).enumerate() {
                let _ = view.update(Message::Frame(base + at));
                let behind = iced::widget::image(sharp.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(iced::ContentFit::Cover);
                let screen = iced::widget::stack![behind, view.view_screen()];
                let mut ui = Simulator::with_size(launcher::settings(), (width, height), screen);
                let snapshot = ui.snapshot(&theme::theme()).unwrap();
                let frame = format!("apps-opening-{name}-{}-{column}", width as u32);
                let path = tmp.join(format!("{frame}.png"));
                let written = tmp.join(format!("{frame}-tiny-skia.png"));
                // Written only when absent: a former capture would be compared instead.
                let _ = std::fs::remove_file(&written);
                let _ = snapshot.matches_image(&path);
                let shot = image::open(&written).unwrap().to_rgba8();
                let small = imageops::resize(&shot, SIDE.0, SIDE.1, imageops::FilterType::Triangle);
                let x = GAP + column as u32 * (SIDE.0 + GAP);
                let y = GAP + line * (SIDE.1 + GAP);
                board.copy_from(&small, x, y).unwrap();
            }
            line += 1;
        }
    }
    board.save(tmp.join("apps-opening-board.png")).unwrap();
}
