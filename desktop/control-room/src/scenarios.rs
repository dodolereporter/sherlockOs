//! Headless scenarios: each test drives the application in a temporary configuration folder,
//! never the author's, checks the files written, and renders the window without a screen.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use appearance_config::Mode;
use desktop_config::touchpad::{Click, SwipeDown};
use dock_config::{AutoHide, Position};
use iced::{Pixels, Settings as IcedSettings};
use iced_test::simulator::Simulator;
use sherlock_ui::color::{self, Theme};
use sherlock_ui::control_room::{self as cr, texts as t};
use sherlock_ui::{theme, typography};

use crate::app::{App, Change, Config, Delay, Hour, LayoutChoice, Message, Sound};
use crate::apps::{self, Kind};
use crate::search::{Page, Setting};
use crate::settings::{File, Paths, Settings};
use crate::sound;
use crate::thumbnails;

/// A temporary folder, removed at the end.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("control-room-{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temporary folder");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The application on a temporary `XDG_CONFIG_HOME`, with the wallpapers of `wallpapers`.
fn bench(name: &str, wallpapers: Vec<PathBuf>) -> (TempDir, App) {
    let tmp = TempDir::new(name);
    let mut paths = Paths::under(&tmp.0.join("config"), wallpapers);
    paths.apps = apps_dirs(&tmp.0);
    // Never the real one: a fake `pactl` (`fake_pactl`), or none at all.
    paths.pactl = tmp.0.join("no-pactl").into_os_string();
    let (app, _) = App::new(Config {
        paths,
        page: Page::Appearance,
    });
    (tmp, app)
}

#[test]
fn the_files_are_found_where_the_programs_read_them() {
    let paths = Paths::under(Path::new("/cfg"), Vec::new());
    assert_eq!(
        paths.appearance,
        Path::new("/cfg/appearance/appearance.conf")
    );
    assert_eq!(paths.dock, Path::new("/cfg/dock/dock.conf"));
    assert_eq!(paths.wallpaper, Path::new("/cfg/sherlockos/wallpaper.conf"));
    assert_eq!(paths.touchpad, Path::new("/cfg/sherlockos/touchpad.conf"));
    assert_eq!(paths.pointer, Path::new("/cfg/sherlockos/pointer.conf"));
    assert_eq!(paths.keyboard, Path::new("/cfg/sherlockos/keyboard.conf"));
}

#[test]
fn every_setting_is_written_and_read_back() {
    let (tmp, mut app) = bench("write", Vec::new());
    // Nothing is written before a change: the defaults stay the programs' own.
    assert!(!tmp.0.join("config").exists());
    for change in [
        Change::Mode(Mode::Auto),
        Change::LightFrom(Hour(6 * 60 + 30)),
        Change::DarkFrom(Hour(20 * 60)),
        Change::Wallpaper("aurora"),
        Change::FollowTheme(false),
        Change::DockSize(0),
        Change::Magnification(false),
        Change::MagnificationFactor(100),
        Change::AutoHide(AutoHide::Always),
        Change::Position(Position::Left),
        Change::Click(Click::Areas),
        Change::TapToClick(false),
        Change::NaturalScroll(false),
        Change::Speed(75),
        Change::Typing(false),
        Change::ShowClicks(true),
        Change::TapAndDrag(false),
        Change::DragLock(true),
        Change::SwipeDown(SwipeDown::Minimize),
        Change::Layout(LayoutChoice::Known(2)),
        Change::RepeatDelay(100),
        Change::RepeatRate(0),
        Change::ReduceMotion(true),
        Change::ReduceTransparency(true),
        Change::IncreaseContrast(true),
        Change::Effects(appearance_config::Effects::Reduced),
    ] {
        let _ = app.update(Message::Set(change));
    }
    // A slider waits for its rest; closing the window writes what waits.
    let _ = app.update(Message::Set(Change::LockAfter(Delay(15))));
    let _ = app.flush();
    app.finish_writes();
    let (read, locked) = Settings::load(&app.paths);
    assert!(locked.is_empty());
    let s = &read;
    let written = &app.settings;
    assert_eq!(s.appearance, written.appearance);
    assert_eq!(s.wallpaper, written.wallpaper);
    assert_eq!(s.touchpad, written.touchpad);
    assert_eq!(s.pointer, written.pointer);
    assert_eq!(s.keyboard, written.keyboard);
    assert_eq!(s.keyboard.layout.as_deref(), Some("fr"));
    assert_eq!(s.keyboard.variant, "bepo");
    assert_eq!((s.keyboard.repeat_delay, s.keyboard.repeat_rate), (1000, 2));
    assert!(!s.touchpad.tap_and_drag && s.touchpad.drag_lock);
    assert_eq!(s.touchpad.swipe_down, SwipeDown::Minimize);
    assert_eq!(s.appearance.mode, Mode::Auto);
    assert_eq!(s.appearance.light_from.minutes(), 6 * 60 + 30);
    assert_eq!(s.wallpaper.wallpaper.as_deref(), Some("aurora"));
    assert!(!s.wallpaper.follow_theme);
    assert_eq!(s.dock.icon_size, sherlock_ui::dock::ICON_SIZE_MIN);
    let factor = s.dock.magnification_factor;
    assert_eq!(factor, sherlock_ui::dock::MAGNIFICATION_MAX);
    let dock = (s.dock.auto_hide, s.dock.position);
    assert_eq!(dock, (AutoHide::Always, Position::Left));
    assert_eq!(s.touchpad.click, Click::Areas);
    assert_eq!(s.touchpad.speed, 0.5);
    assert!(!s.touchpad.tap_to_click && !s.touchpad.natural_scroll);
    assert!(!s.touchpad.disable_while_typing && s.pointer.show_clicks);
    // In the words each program reads.
    let text = |path: &Path| fs::read_to_string(path).expect("written");
    assert!(text(&app.paths.touchpad).contains("click = areas"));
    assert!(text(&app.paths.appearance).contains("AutoLightFrom=06:30"));
    // The Accessibility page (lot D-26p), in the appearance file every program follows.
    for line in [
        "ReduceMotion=true",
        "ReduceTransparency=true",
        "IncreaseContrast=true",
        "Effects=reduced",
    ] {
        assert!(text(&app.paths.appearance).contains(line), "{line}");
    }
    assert!(text(&app.paths.dock).contains("Position=left"));
    assert!(text(&app.paths.pointer).contains("show-clicks = true"));
    assert!(text(&app.paths.touchpad).contains("swipe-down = minimize"));
    assert!(text(&app.paths.keyboard).contains("variant = bepo"));
    assert!(text(&app.paths.wallpaper).contains("wallpaper = aurora"));
    assert_eq!(text(&app.paths.lock), "idle-minutes = 15\n");
    assert_eq!(read.lock.idle_minutes, 15);
}

#[test]
fn a_file_keeps_what_control_room_does_not_show() {
    let tmp = TempDir::new("keep");
    let paths = Paths::under(&tmp.0, Vec::new());
    fs::create_dir_all(paths.dock.parent().expect("folder")).expect("folder");
    fs::write(&paths.dock, "[Dock]\nPinned=evidence;\nIconTheme=breeze\n").expect("dock");
    let (mut app, _) = App::new(Config {
        paths: paths.clone(),
        page: Page::Appearance,
    });
    let _ = app.update(Message::Set(Change::Position(Position::Right)));
    app.finish_writes();
    let text = fs::read_to_string(&paths.dock).expect("dock");
    assert!(text.contains("Pinned=evidence;") && text.contains("IconTheme=breeze"));
    assert!(text.contains("Position=right"));
}

/// The application on files already there, in a temporary `XDG_CONFIG_HOME`.
fn bench_with(name: &str, files: &[(&str, &str)]) -> (TempDir, App) {
    let tmp = TempDir::new(name);
    let paths = Paths::under(&tmp.0.join("config"), Vec::new());
    for (relative, text) in files {
        let path = tmp.0.join("config").join(relative);
        fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        fs::write(path, text).expect("settings file");
    }
    let (app, _) = App::new(Config {
        paths,
        page: Page::Appearance,
    });
    (tmp, app)
}

#[test]
fn an_unknown_key_and_the_comments_stay() {
    let touchpad = "# my touchpad\nspeed = 0.4\nfuture-key = 3\nclick = middle\n";
    let appearance = "# mine\n[Appearance]\nTheme=dark\nFuture=x\n\n[Other]\nA=1\n";
    let (_tmp, mut app) = bench_with(
        "unknown",
        &[
            ("sherlockos/touchpad.conf", touchpad),
            ("appearance/appearance.conf", appearance),
        ],
    );
    // Read as far as it goes: the speed counts, the rest is left aside, nothing is locked.
    assert_eq!(app.settings.touchpad.speed, 0.4);
    assert!(app.locked.is_empty());
    let _ = app.update(Message::Set(Change::TapToClick(false)));
    let _ = app.update(Message::Set(Change::Mode(Mode::Light)));
    app.finish_writes();
    let text = |path: &Path| fs::read_to_string(path).expect("file");
    assert_eq!(
        text(&app.paths.touchpad),
        "# my touchpad\nspeed = 0.4\nfuture-key = 3\nclick = middle\ntap-to-click = false\n"
    );
    assert_eq!(
        text(&app.paths.appearance),
        "# mine\n[Appearance]\nTheme=light\nFuture=x\n\n[Other]\nA=1\n"
    );
}

#[test]
fn a_file_that_cannot_be_read_is_never_written() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new("unreadable");
    let paths = Paths::under(&tmp.0.join("config"), Vec::new());
    fs::create_dir_all(paths.touchpad.parent().expect("folder")).expect("folder");
    fs::write(&paths.touchpad, "speed = 0.4\n").expect("file");
    fs::set_permissions(&paths.touchpad, fs::Permissions::from_mode(0o000)).expect("chmod");
    // Not text: a NUL byte.
    fs::write(&paths.pointer, "show-clicks = true\0\n").expect("file");
    let (mut app, _) = App::new(Config {
        paths: paths.clone(),
        page: Page::Touchpad,
    });
    if fs::read(&paths.touchpad).is_ok() {
        // Run as root: permissions do not stop it, nothing to check for that file.
        return;
    }
    assert!(app.locked.contains(&File::Touchpad) && app.locked.contains(&File::Pointer));
    let _ = app.update(Message::Set(Change::TapToClick(false)));
    let _ = app.update(Message::Set(Change::ShowClicks(false)));
    let _ = app.flush();
    app.finish_writes();
    fs::set_permissions(&paths.touchpad, fs::Permissions::from_mode(0o644)).expect("chmod");
    assert_eq!(
        fs::read_to_string(&paths.touchpad).expect("file"),
        "speed = 0.4\n"
    );
    assert_eq!(
        fs::read(&paths.pointer).expect("file"),
        b"show-clicks = true\0\n"
    );
    // On screen: the setting says why, and its control does nothing.
    assert!(app.message(Change::TapToClick(false)).is_none());
    let mut ui = simulator(&app, cr::WINDOW);
    assert!(ui.find(t::LOCKED_FILE.get()).is_ok());
}

#[test]
fn permissions_and_a_dangling_link_are_kept() {
    use std::os::unix::fs::PermissionsExt;
    let (tmp, mut app) = bench_with("modes", &[("sherlockos/touchpad.conf", "speed = 0.4\n")]);
    fs::set_permissions(&app.paths.touchpad, fs::Permissions::from_mode(0o600)).expect("chmod");
    // The wallpaper file is a link into dotfiles not written yet.
    let dotfiles = tmp.0.join("dotfiles/wallpaper.conf");
    std::os::unix::fs::symlink(&dotfiles, &app.paths.wallpaper).expect("link");
    let _ = app.update(Message::Set(Change::TapToClick(false)));
    let _ = app.update(Message::Set(Change::Wallpaper("ring")));
    app.finish_writes();
    let mode = fs::metadata(&app.paths.touchpad)
        .expect("file")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
    let link = fs::symlink_metadata(&app.paths.wallpaper).expect("link");
    assert!(link.file_type().is_symlink(), "the link stays a link");
    assert!(
        fs::read_to_string(dotfiles)
            .expect("target")
            .contains("wallpaper = ring")
    );
}

#[test]
fn an_application_pinned_in_the_dock_meanwhile_stays_pinned() {
    let (_tmp, mut app) = bench_with("dock", &[("dock/dock.conf", "[Dock]\nPinned=evidence;\n")]);
    // While Control Room is open, the dock pins an application.
    let pinned = "[Dock]\n# pinned in the dock\nPinned=evidence;firefox;\n";
    fs::write(&app.paths.dock, pinned).expect("dock pins");
    let _ = app.update(Message::Set(Change::DockSize(100)));
    let _ = app.flush();
    app.finish_writes();
    let text = fs::read_to_string(&app.paths.dock).expect("dock");
    assert!(
        text.contains("# pinned in the dock\nPinned=evidence;firefox;"),
        "{text}"
    );
    assert!(text.contains("IconSize=96"), "{text}");
    // And Control Room now knows it.
    let pins = app.settings.dock.pinned.clone().expect("pinned");
    assert_eq!(pins, ["evidence", "firefox"]);
}

#[test]
fn a_slider_writes_once_it_rests() {
    let (_tmp, mut app) = bench("slider", Vec::new());
    let _ = app.update(Message::Set(Change::Speed(10)));
    let _ = app.update(Message::Set(Change::Speed(20)));
    assert!(!app.paths.touchpad.exists(), "not while it moves");
    std::thread::sleep(cr::SAVE_DELAY);
    let _ = app.update(Message::Frame(std::time::Instant::now()));
    app.finish_writes();
    assert_eq!(Settings::load(&app.paths).0.touchpad.speed, -0.6);
}

#[test]
fn the_keyboard_page_survives_a_restart_and_keeps_an_unknown_layout() {
    let (_tmp, mut app) = bench_with(
        "keyboard",
        &[("sherlockos/keyboard.conf", "# mine\nlayout = sv\n")],
    );
    // A layout the menu does not offer is shown as such, and kept.
    assert_eq!(
        LayoutChoice::of(&app.settings.keyboard),
        LayoutChoice::Other
    );
    let _ = app.update(Message::Set(Change::RepeatRate(50)));
    let _ = app.update(Message::Set(Change::RepeatDelay(0)));
    assert_eq!(
        fs::read_to_string(&app.paths.keyboard).expect("file"),
        "# mine\nlayout = sv\n",
        "a slider writes once it rests"
    );
    let _ = app.flush();
    app.finish_writes();
    // Opened again, as after a restart: everything is there.
    let (again, _) = App::new(Config {
        paths: app.paths.clone(),
        page: Page::Keyboard,
    });
    let kb = &again.settings.keyboard;
    assert_eq!(kb.layout.as_deref(), Some("sv"));
    assert_eq!((kb.repeat_delay, kb.repeat_rate), (150, 26));
    // The system's layout empties the key: the compositor goes back to the system's.
    let _ = app.update(Message::Set(Change::Layout(LayoutChoice::System)));
    app.finish_writes();
    let text = fs::read_to_string(&app.paths.keyboard).expect("file");
    assert!(text.starts_with("# mine\nlayout = \n"), "{text}");
    assert_eq!(Settings::load(&app.paths).0.keyboard.layout, None);
    // Every layout offered has its name, and the field to try keeps a bounded text.
    assert_eq!(
        LayoutChoice::offered().len(),
        cr::KEYBOARD_LAYOUTS.len() + 1
    );
    let _ = app.update(Message::TryKeys("a".repeat(cr::TRIAL_MAX + 50)));
    assert_eq!(app.trial.chars().count(), cr::TRIAL_MAX);
}

#[test]
fn the_right_click_offers_two_fingers_first_and_the_corner() {
    let (_tmp, mut app) = bench("right-click", Vec::new());
    assert_eq!(app.settings.touchpad.click, Click::Fingers);
    let _ = app.update(Message::Go(Page::Touchpad));
    app.settle();
    let messages: Vec<Message> = {
        let mut ui = simulator(&app, cr::WINDOW);
        assert!(ui.find(t::TWO_FINGERS.get()).is_ok());
        ui.click(t::CORNER.get()).expect("the corner is offered");
        ui.into_messages().collect()
    };
    assert!(matches!(
        messages.as_slice(),
        [Message::Set(Change::Click(Click::Areas))]
    ));
    // Drag lock waits for tap and drag, which waits for tap to click.
    let _ = app.update(Message::Set(Change::TapToClick(false)));
    let mut ui = simulator(&app, cr::WINDOW);
    assert!(ui.find(t::DRAG_LOCK.get()).is_ok() && ui.find(t::SWIPE_MINIMIZE.get()).is_ok());
}

#[test]
fn the_hours_of_the_two_themes_never_meet() {
    let (_tmp, mut app) = bench("hours", Vec::new());
    let dark = app.settings.appearance.dark_from.minutes();
    let _ = app.update(Message::Set(Change::LightFrom(Hour(dark))));
    let appearance = app.settings.appearance;
    assert_ne!(appearance.light_from.minutes(), dark);
    let offered = crate::app::hours(appearance.light_from, appearance.dark_from);
    assert!(!offered.contains(&Hour(dark)));
    assert_eq!(offered.len(), 24 * 60 / cr::HOUR_STEP as usize - 1);
}

#[test]
fn the_search_opens_the_page_of_the_setting_and_lights_it() {
    let (_tmp, mut app) = bench("search", Vec::new());
    let _ = app.update(Message::Search("défil".into()));
    assert_eq!(app.hits[0].setting, Setting::NaturalScroll);
    let _ = app.update(Message::OpenFirst);
    assert_eq!(app.page, Page::Touchpad);
    assert!(matches!(app.spotlight, Some((Setting::NaturalScroll, _))));
    // Escape empties the search, and the pages come back.
    let _ = app.update(Message::Escape);
    assert!(app.query.is_empty() && app.hits.is_empty());
}

#[test]
fn the_sidebar_goes_from_page_to_page() {
    let (_tmp, mut app) = bench("navigation", Vec::new());
    let messages: Vec<Message> = {
        let mut ui = simulator(&app, cr::WINDOW);
        ui.click(t::TOUCHPAD.get())
            .expect("the touchpad page is in the sidebar");
        ui.into_messages().collect()
    };
    assert!(matches!(messages.as_slice(), [Message::Go(Page::Touchpad)]));
    for message in messages {
        let _ = app.update(message);
    }
    assert_eq!(app.page, Page::Touchpad);
    assert!(app.page_slide.running(app.now()), "the page comes in");
    // In a narrow window the sidebar is folded: the button of the title bar brings it over
    // the page, and choosing a page folds it again.
    app.settle();
    let messages: Vec<Message> = {
        let mut ui = simulator(&app, SIZES[1].0);
        assert!(ui.find(t::APPEARANCE.get()).is_err(), "folded");
        // The icon button, first in the title bar: its label is a tooltip, not a text.
        let (left, _) = sherlock_ui::metrics::TITLE_BAR_PADDING;
        let middle = sherlock_ui::metrics::ICON_BUTTON / 2.0;
        let height = sherlock_ui::metrics::TITLE_BAR_HEIGHT;
        ui.point_at(iced::Point::new(left + middle, height / 2.0));
        let _ = ui.simulate(iced_test::simulator::click());
        ui.into_messages().collect()
    };
    assert!(matches!(messages.as_slice(), [Message::ToggleSidebar]));
    let _ = app.update(Message::ToggleSidebar);
    assert!(app.sidebar.shown());
    let _ = app.update(Message::Go(Page::Appearance));
    assert!(!app.sidebar.shown());
}

/// Every focusable's bounds and every scrollable's (bounds, content), in the order of the
/// widget tree: depth first, the order the focus goes through them with Tab.
#[derive(Default)]
struct Reachable {
    focusables: Vec<iced::Rectangle>,
    scrollables: Vec<(iced::Rectangle, iced::Rectangle)>,
}

struct Collect(Arc<Mutex<Reachable>>);

impl iced_test::selector::Selector for Collect {
    type Output = ();

    fn select(&mut self, candidate: iced_test::selector::Candidate<'_>) -> Option<()> {
        use iced_test::selector::Candidate;
        let mut found = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match candidate {
            Candidate::Focusable { bounds, .. } => found.focusables.push(bounds),
            Candidate::Scrollable {
                bounds,
                content_bounds,
                ..
            } => found.scrollables.push((bounds, content_bounds)),
            _ => {}
        }
        // Never found: the whole tree is gone through.
        None
    }

    fn description(&self) -> String {
        String::from("every focusable and scrollable")
    }
}

fn reachable(ui: &mut Simulator<'_, Message>) -> Reachable {
    let found = Arc::new(Mutex::new(Reachable::default()));
    let _ = ui.find(Collect(found.clone()));
    std::mem::take(&mut *found.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Lot D-26t: the sidebar shows its sections under their titles, in both languages; its
/// entries take the focus in the order shown (Tab goes from one to the next, the titles take
/// none) and each opens its page; in the default window, the sidebar scrolls. Captures of the
/// whole sidebar: `sections-{fr,en}`.
#[test]
fn the_sidebar_shows_its_sections_and_tab_follows_them() {
    use sherlock_ui::i18n::{Language, set_thread_language};
    let _theme = in_theme(Theme::Dark);
    // Tall enough for the whole sidebar.
    let tall = (cr::WINDOW.0, 1160.0);
    for (language, code, connections, system) in [
        (Language::French, "fr", "CONNEXIONS", "SYSTÈME"),
        (Language::English, "en", "CONNECTIONS", "SYSTEM"),
    ] {
        set_thread_language(Some(language));
        let (_tmp, mut app) = bench("sections", Vec::new());
        let _ = app.update(Message::Go(Page::Network));
        app.settle();
        let messages: Vec<Message> = {
            let mut ui = simulator(&app, tall);
            for title in [connections, system] {
                ui.find(title).expect("a section's title in capitals");
            }
            for (section, _) in Page::sections() {
                if let Some(title) = section.title() {
                    ui.find(title.to_uppercase())
                        .expect("every section's title");
                }
            }
            // The sidebar's entries, below the title bar, in the order of the focus: the search
            // field first, then the pages.
            let entries: Vec<_> = reachable(&mut ui)
                .focusables
                .into_iter()
                .filter(|b| b.x + b.width <= cr::SIDEBAR_WIDTH)
                .filter(|b| b.y > sherlock_ui::metrics::TITLE_BAR_HEIGHT)
                .skip(1)
                .collect();
            // « Éclairage du clavier » waits for a lit device (lot H-10): scenarios/keylight.rs.
            let shown: Vec<Page> = Page::ALL
                .into_iter()
                .filter(|page| *page != Page::KeyLight)
                .collect();
            assert_eq!(entries.len(), shown.len(), "one entry per page shown");
            assert!(
                entries.windows(2).all(|w| w[0].y < w[1].y),
                "the focus goes down the sidebar"
            );
            for entry in entries {
                ui.point_at(entry.center());
                let _ = ui.simulate(iced_test::simulator::click());
            }
            ui.into_messages().collect()
        };
        let opened: Vec<Page> = messages
            .into_iter()
            .filter_map(|m| match m {
                Message::Go(page) => Some(page),
                _ => None,
            })
            .collect();
        assert_eq!(opened, shown_pages(), "each entry opens its page, in order");
        capture(&app, &format!("sections-{code}"), tall);
        // The default window is shorter than the sidebar: it scrolls.
        let mut ui = simulator(&app, cr::WINDOW);
        let sidebar = reachable(&mut ui)
            .scrollables
            .into_iter()
            .find(|(b, _)| b.x + b.width <= cr::SIDEBAR_WIDTH)
            .expect("the sidebar scrolls");
        assert!(sidebar.1.height > sidebar.0.height, "{sidebar:?}");
        // A fade at its foot says there is more below (lot Q-193).
        capture(&app, &format!("sections-scrolls-{code}"), cr::WINDOW);
        set_thread_language(None);
    }
}

/// Thumbnails for the captures: the originals of `assets/wallpapers`, reduced once into a
/// temporary folder of variants.
fn wallpapers() -> &'static (TempDir, Vec<PathBuf>) {
    static WALLPAPERS: OnceLock<(TempDir, Vec<PathBuf>)> = OnceLock::new();
    WALLPAPERS.get_or_init(|| {
        let tmp = TempDir::new("wallpapers");
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/wallpapers");
        let (width, height) = thumbnails::size();
        for w in sherlock_ui::wallpapers::ALL {
            let original = image::open(assets.join(format!("{}.jpg", w.id))).expect("original");
            let folder = tmp.0.join(w.id);
            fs::create_dir_all(&folder).expect("folder");
            let variant = folder.join(format!("{width}x{height}.png"));
            original
                .thumbnail_exact(width, height)
                .save(variant)
                .expect("variant");
        }
        let dirs = vec![tmp.0.clone()];
        (tmp, dirs)
    })
}

/// A test that sets the active theme holds it: captures run one at a time.
fn in_theme(which: Theme) -> MutexGuard<'static, ()> {
    static THEME: Mutex<()> = Mutex::new(());
    let guard = THEME.lock().unwrap_or_else(PoisonError::into_inner);
    color::set_active(which);
    guard
}

/// Every page but « Éclairage du clavier », which is shown only with a lit device.
fn shown_pages() -> Vec<Page> {
    Page::ALL
        .into_iter()
        .filter(|page| *page != Page::KeyLight)
        .collect()
}

fn simulator(app: &App, (width, height): (f32, f32)) -> Simulator<'_, Message> {
    let settings = IcedSettings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..IcedSettings::default()
    };
    Simulator::with_size(settings, (width, height), app.view())
}

/// Renders the window and writes `target/tmp/control-room-<name>-<renderer>.png`.
fn capture(app: &App, name: &str, size: (f32, f32)) -> PathBuf {
    let mut ui = simulator(app, size);
    let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    fs::create_dir_all(&dir).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    let name = format!("control-room-{name}");
    let written = dir.join(format!("{name}-{renderer}.png"));
    let _ = fs::remove_file(&written);
    let expected = dir.join(format!("{name}.png"));
    assert!(snapshot.matches_image(expected).expect("writing"));
    written
}

/// The two sizes of every capture: a window maximized on a 1920 by 1080 screen, under the
/// bar, and a narrow one, where the sidebar folds.
const SIZES: [((f32, f32), &str); 2] = [((1920.0, 1032.0), "wide"), ((520.0, 760.0), "narrow")];

/// The Bluetooth page (lot D-26o) with what BlueZ would give: a headset connected at 80 %, a
/// mouse paired, a speaker around while the scan runs; then the question of a pairing. Both
/// sizes, both themes: `bluetooth-<size>-<theme>`, `bluetooth-pairing-wide-dark`.
#[test]
fn captures_of_the_bluetooth_page() {
    use crate::bluetooth::Msg;
    use system_services::bluetooth::{Asked, Bluetooth, Device, Kind, Reply};
    let device = |path: &str, name: &str, kind, paired, connected, battery| Device {
        path: path.to_owned(),
        name: name.to_owned(),
        kind,
        paired,
        connected,
        battery,
    };
    let read = Bluetooth {
        adapter: String::from("/org/bluez/hci0"),
        powered: true,
        connected: 1,
        devices: vec![
            device(
                "/dev/1",
                "Casque WH-1000XM4",
                Kind::Audio,
                true,
                true,
                Some(80),
            ),
            device(
                "/dev/2",
                "Souris MX Master 3 de Camille, au bureau",
                Kind::Mouse,
                true,
                false,
                None,
            ),
            device(
                "/dev/3",
                "Enceinte du salon",
                Kind::Audio,
                false,
                false,
                None,
            ),
        ],
    };
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        let (_tmp, mut app) = bench("bluetooth", Vec::new());
        let _ = app.update(Message::Go(Page::Bluetooth));
        let _ = app.update(Message::Bluetooth(Msg::Read(Ok(read.clone()))));
        app.settle();
        for &(size, size_name) in &SIZES {
            let path = capture(&app, &format!("bluetooth-{size_name}-{theme_name}"), size);
            assert!(path.exists(), "{}", path.display());
        }
        if which == Theme::Dark {
            let messages: Vec<Message> = {
                let mut ui = simulator(&app, SIZES[0].0);
                ui.click(t::CONNECT.get()).expect("the mouse connects");
                ui.click(t::PAIR.get()).expect("the speaker pairs");
                ui.into_messages().collect()
            };
            assert!(
                matches!(
                    messages.as_slice(),
                    [
                        Message::Bluetooth(Msg::Device(mouse)),
                        Message::Bluetooth(Msg::Device(speaker)),
                    ] if mouse == "/dev/2" && speaker == "/dev/3"
                ),
                "{messages:?}"
            );
            // A pairing asks to confirm a code.
            app.bluetooth.busy = Some(String::from("/dev/3"));
            let (sender, _answer) = iced::futures::channel::oneshot::channel();
            let asked = Asked::Confirm(String::from("123456"));
            app.bluetooth.asked = Some((asked, Reply::new(sender)));
            let path = capture(&app, "bluetooth-pairing-wide-dark", SIZES[0].0);
            assert!(path.exists());
        }
        // Leaving the page stops the scan and what was under way.
        let _ = app.update(Message::Go(Page::Sound));
        assert!(app.bluetooth.asked.is_none() && app.bluetooth.busy.is_none());
    }
}

#[test]
fn captures_of_the_pages_in_both_themes() {
    let (_, dirs) = wallpapers();
    let found = Arc::new(thumbnails::load(dirs));
    assert_eq!(found.installed.len(), sherlock_ui::wallpapers::ALL.len());
    assert_eq!(found.thumbnails.len(), sherlock_ui::wallpapers::ALL.len());
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        for (page, page_name) in [
            (Page::Sound, "sound"),
            (Page::Appearance, "appearance"),
            (Page::Dock, "dock"),
            (Page::Keyboard, "keyboard"),
            (Page::Touchpad, "touchpad"),
            (Page::Lock, "lock"),
            (Page::Clipboard, "clipboard"),
            (Page::Accessibility, "accessibility"),
            (Page::DefaultApps, "default-apps"),
            (Page::Sherlock, "sherlock"),
        ] {
            let (tmp, mut app) = bench("capture", dirs.clone());
            let _ = app.update(Message::Thumbnails(found.clone()));
            let pactl = fake_pactl(&tmp.0);
            let _ = app.update(Message::Audio(sound::read(&pactl)));
            install_apps(&tmp.0);
            let _ = app.update(Message::Catalog(catalog(&app)));
            let _ = app.update(Message::Go(page));
            let _ = app.update(Message::Set(Change::Mode(Mode::Auto)));
            app.settle();
            // Sound and lock, short pages, in the wide window only: the captures take time.
            let sizes = match page {
                Page::Sound | Page::Lock | Page::Clipboard => &SIZES[..1],
                _ => &SIZES[..],
            };
            for &(size, size_name) in sizes {
                let path = capture(&app, &format!("{page_name}-{size_name}-{theme_name}"), size);
                assert!(path.exists(), "{}", path.display());
            }
        }
    }
}

#[test]
fn captures_of_the_search_and_the_folded_sidebar() {
    let _theme = in_theme(Theme::Dark);
    let (_tmp, mut app) = bench("capture-search", Vec::new());
    let _ = app.update(Message::Search("clic".into()));
    app.settle();
    capture(&app, "search", cr::WINDOW);
    let _ = app.update(Message::ToggleSidebar);
    app.settle();
    capture(&app, "sidebar-narrow", SIZES[1].0);
}

/// Fake XDG folders of applications under `root`, `mimeapps.list` in its `config`.
fn apps_dirs(root: &Path) -> mime_apps::Dirs {
    mime_apps::Dirs {
        config_home: root.join("config"),
        config_dirs: Vec::new(),
        data_home: root.join("data"),
        data_dirs: Vec::new(),
    }
}

/// A few applications, as a laptop has them.
fn install_apps(root: &Path) {
    let folder = root.join("data/applications");
    fs::create_dir_all(&folder).expect("applications");
    for (id, name, types, categories) in [
        (
            "firefox",
            "Firefox",
            "text/html;x-scheme-handler/http;x-scheme-handler/https;",
            "Network;",
        ),
        (
            "app.zen_browser.zen",
            "Zen Browser",
            "text/html;x-scheme-handler/http;x-scheme-handler/https;",
            "Network;",
        ),
        (
            "thunderbird",
            "Thunderbird",
            "x-scheme-handler/mailto;",
            "Network;",
        ),
        ("org.kde.kate", "Kate", "text/plain;", "Utility;TextEditor;"),
        (
            "code",
            "Visual Studio Code",
            "text/plain;inode/directory;",
            "Development;",
        ),
        ("org.kde.konsole", "Konsole", "", "System;TerminalEmulator;"),
        ("foot", "Foot", "", "System;TerminalEmulator;"),
        (
            "evidence",
            "Evidence",
            "inode/directory;",
            "System;FileManager;",
        ),
        (
            "org.kde.gwenview",
            "Gwenview",
            "image/png;image/jpeg;",
            "Graphics;",
        ),
        (
            "mpv",
            "mpv",
            "video/mp4;video/webm;audio/mpeg;",
            "AudioVideo;",
        ),
        (
            "org.kde.elisa",
            "Elisa",
            "audio/mpeg;audio/flac;",
            "AudioVideo;",
        ),
    ] {
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec={id}\nMimeType={types}\nCategories={categories}\n"
        );
        fs::write(folder.join(format!("{id}.desktop")), entry).expect("entry");
    }
}

fn catalog(app: &App) -> Arc<mime_apps::Catalog> {
    let dirs = app.paths.apps.clone();
    Arc::new(mime_apps::Catalog::load_with_terminal(dirs, &[], &[], None))
}

/// A fake `pactl` in `root`: it writes each command it gets to `pactl.log` and answers as
/// PipeWire's server does on a laptop with an HDMI output and a headset.
fn fake_pactl(root: &Path) -> system_services::audio::Pactl {
    let script = root.join("pactl");
    let log = root.join("pactl.log");
    let text = format!(
        r#"#!/bin/sh
echo "$@" >> '{log}'
case "$1 $2" in
  "list sinks") printf 'Sink #1\n\tName: speakers\n\tDescription: Haut-parleurs intégrés\nSink #2\n\tName: hdmi\n\tDescription: Sortie HDMI\n' ;;
  "list sources") printf 'Source #3\n\tName: speakers.monitor\n\tMonitor of Sink: speakers\nSource #4\n\tName: mic\n\tDescription: Microphone intégré\n\tMonitor of Sink: n/a\nSource #5\n\tName: headset\n\tDescription: Casque\n\tMonitor of Sink: n/a\n' ;;
esac
case "$1" in
  get-default-sink) echo speakers ;;
  get-default-source) echo mic ;;
  get-sink-volume) echo 'Volume: front-left: 40632 /  62% / -12.46 dB' ;;
  get-source-volume) echo 'Volume: front-left: 29491 /  45% / -20.81 dB' ;;
  get-sink-mute|get-source-mute) echo 'Mute: no' ;;
esac
"#,
        log = log.display()
    );
    fs::write(&script, text).expect("fake pactl");
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("executable");
    system_services::audio::Pactl {
        program: script.into_os_string(),
    }
}

#[test]
fn the_sound_page_reads_and_sets_through_pactl() {
    let (tmp, mut app) = bench("sound", Vec::new());
    let pactl = fake_pactl(&tmp.0);
    let audio = sound::read(&pactl).expect("devices");
    let names: Vec<&str> = audio
        .output
        .devices
        .iter()
        .map(|d| d.description.as_str())
        .collect();
    assert_eq!(names, ["Haut-parleurs intégrés", "Sortie HDMI"]);
    assert_eq!(audio.input.devices.len(), 2, "the monitor is no microphone");
    assert_eq!(
        (audio.output.default.as_str(), audio.output.volume),
        ("speakers", 62)
    );
    assert_eq!(
        (audio.input.default.as_str(), audio.input.volume),
        ("mic", 45)
    );
    let _ = app.update(Message::Audio(Ok(audio)));
    // Chosen in the page: shown at once, then asked of pactl.
    use system_services::audio::Device;
    let choose = sound::Change::Default(Device::Output, "hdmi".into());
    let _ = app.update(Message::SetSound(choose.clone()));
    let Sound::Ready(shown) = &app.sound else {
        panic!("devices shown");
    };
    assert_eq!(shown.output.default, "hdmi");
    sound::apply(&pactl, &choose).expect("set");
    sound::apply(&pactl, &sound::Change::Volume(Device::Microphone, 30)).expect("volume");
    let log = fs::read_to_string(tmp.0.join("pactl.log")).expect("log");
    assert!(log.contains("set-default-sink hdmi\n"), "{log}");
    assert!(
        log.contains("set-source-volume @DEFAULT_SOURCE@ 30%\n"),
        "{log}"
    );
    // No pactl at all: the page says so.
    let missing = system_services::audio::Pactl {
        program: tmp.0.join("no-pactl").into_os_string(),
    };
    let _ = app.update(Message::Audio(sound::read(&missing)));
    assert_eq!(app.sound, Sound::Unavailable);
}

#[test]
fn default_applications_are_written_to_mimeapps_list() {
    let (tmp, mut app) = bench("apps", Vec::new());
    install_apps(&tmp.0);
    let _ = app.update(Message::Catalog(catalog(&app)));
    let catalog = catalog(&app);
    let (offered, _) = apps::choices(&catalog, Kind::Browser);
    let names: Vec<&str> = offered.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Firefox", "Zen Browser"]);
    let zen = offered[1].clone();
    let dirs = &app.paths.apps;
    apps::set(dirs, &[], Kind::Browser, &zen.id).expect("written");
    apps::set(dirs, &[], Kind::Terminal, "foot.desktop").expect("written");
    let list = fs::read_to_string(dirs.config_home.join("mimeapps.list")).expect("list");
    for mime in Kind::Browser.types() {
        assert!(
            list.contains(&format!("{mime}=app.zen_browser.zen.desktop;")),
            "{list}"
        );
    }
    // Read back as every program reads it.
    let catalog = mime_apps::Catalog::load_with_terminal(dirs.clone(), &[], &[], None);
    assert_eq!(apps::choices(&catalog, Kind::Browser).1, Some(zen));
    let terminal = apps::choices(&catalog, Kind::Terminal).1.map(|c| c.name);
    assert_eq!(terminal.as_deref(), Some("Foot"));
    // Nothing else of the author's: everything stays in the temporary folder.
    assert!(dirs.config_home.starts_with(&tmp.0));
}

#[test]
fn pactl_gets_the_changes_one_at_a_time_in_order() {
    use system_services::audio::Device;
    let (tmp, mut app) = bench("sound-order", Vec::new());
    let pactl = fake_pactl(&tmp.0);
    let _ = app.update(Message::Audio(sound::read(&pactl)));
    // Two steps of a slider, then a device chosen: the device goes at once.
    let volume = |v| Message::SetSound(sound::Change::Volume(Device::Output, v));
    let _ = app.update(volume(10));
    let _ = app.update(volume(20));
    let choose = sound::Change::Default(Device::Output, "hdmi".into());
    let _ = app.update(Message::SetSound(choose));
    assert!(app.sound_busy && app.sound_queue.is_empty());
    // The slider rests: its last value waits for pactl to be free.
    let _ = app.flush();
    assert_eq!(app.sound_queue, [sound::Change::Volume(Device::Output, 20)]);
    let _ = app.update(volume(30));
    let _ = app.flush();
    assert_eq!(app.sound_queue, [sound::Change::Volume(Device::Output, 30)]);
    // pactl answers: the next one goes.
    let _ = app.update(Message::SoundSet(sound::read(&pactl)));
    assert!(app.sound_busy && app.sound_queue.is_empty());
    let _ = app.update(Message::SoundSet(sound::read(&pactl)));
    assert!(!app.sound_busy);
}

#[test]
fn settings_are_written_off_the_interface_thread_in_their_order() {
    let (_tmp, mut app) = bench("off-thread", Vec::new());
    let _ = app.update(Message::Set(Change::TapToClick(false)));
    // `update` hands the batch to a task: it writes nothing itself.
    assert!(!app.paths.touchpad.exists());
    assert!(!app.settings.touchpad.tap_to_click, "shown at once");
    // Changed again while the first batch is written: they wait, and go after it.
    let _ = app.update(Message::Set(Change::TapToClick(true)));
    let _ = app.update(Message::Set(Change::NaturalScroll(false)));
    assert!(app.settings.touchpad.tap_to_click);
    app.finish_writes();
    let read = Settings::load(&app.paths).0.touchpad;
    assert!(read.tap_to_click && !read.natural_scroll);
    assert_eq!(app.settings.touchpad, read);
}

#[test]
fn a_default_application_not_written_says_so() {
    let (tmp, mut app) = bench("apps-failed", Vec::new());
    install_apps(&tmp.0);
    let _ = app.update(Message::Catalog(catalog(&app)));
    let _ = app.update(Message::Go(Page::DefaultApps));
    app.settle();
    let _ = app.update(Message::AppWritten(Kind::Browser, false));
    let mut ui = simulator(&app, cr::WINDOW);
    assert!(ui.find(t::LOCKED_FILE.get()).is_ok());
    drop(ui);
    // Written the next time: the sentence goes.
    let _ = app.update(Message::AppWritten(Kind::Browser, true));
    let mut ui = simulator(&app, cr::WINDOW);
    assert!(ui.find(t::LOCKED_FILE.get()).is_err());
}

#[test]
fn the_page_left_fades_out_under_the_new_one() {
    let (_tmp, mut app) = bench("leaving", Vec::new());
    let _ = app.update(Message::Go(Page::Lock));
    assert!(matches!(app.leaving, Some((Page::Appearance, _))));
    std::thread::sleep(cr::PAGE_FADE);
    let _ = app.update(Message::Frame(std::time::Instant::now()));
    assert!(app.leaving.is_none());
}

/// Two screens as a laptop with a monitor on its right gives them.
fn two_screens() -> Vec<crate::displays::Screen> {
    use crate::displays::{Lit, Mode, Screen};
    let mode = |width, height, refresh| Mode {
        width,
        height,
        refresh,
    };
    let laptop = vec![
        mode(2560, 1600, 60_000),
        mode(1920, 1200, 60_000),
        mode(1280, 800, 60_000),
    ];
    let monitor = vec![
        mode(2560, 1440, 143_981),
        mode(2560, 1440, 59_951),
        mode(1920, 1080, 60_000),
    ];
    vec![
        Screen {
            name: "eDP-1".into(),
            make: "BOE".into(),
            model: "Écran intégré".into(),
            on: Some(Lit {
                mode: laptop[0],
                position: (0, 0),
                transform: 0,
                scale: 2.0,
            }),
            modes: laptop,
        },
        Screen {
            name: "DP-1".into(),
            make: "DEL".into(),
            model: "Moniteur 27 pouces".into(),
            on: Some(Lit {
                mode: monitor[0],
                position: (1280, 0),
                transform: 0,
                scale: 1.25,
            }),
            modes: monitor,
        },
    ]
}

#[test]
fn a_screen_change_waits_for_keep_and_comes_back_without_it() {
    use crate::displays::{Answer, Event};
    use crate::pages::displays::Change as Screens;
    let (_tmp, mut app) = bench("displays", Vec::new());
    let _ = app.update(Message::Go(Page::Displays));
    let (sender, requests) = std::sync::mpsc::channel();
    let event = |e| Message::Displays(Screens::Event(e));
    let _ = app.update(event(Event::Ready(sender)));
    let _ = app.update(event(Event::Screens(two_screens())));
    // The main screen is chosen first.
    assert_eq!(app.displays.selected.as_deref(), Some("eDP-1"));

    // A scale: sent whole, the other screen as it is.
    let _ = app.update(Message::Displays(Screens::Scale(1.5)));
    let sent = requests.try_recv().expect("a configuration");
    let laptop = sent
        .0
        .iter()
        .find(|(n, _)| n == "eDP-1")
        .unwrap()
        .1
        .unwrap();
    assert_eq!(laptop.scale, 1.5);
    let monitor = sent.0.iter().find(|(n, _)| n == "DP-1").unwrap().1.unwrap();
    assert_eq!(monitor.scale, 1.25);
    assert!(app.displays.confirm.is_none());
    let _ = app.update(event(Event::Answer(Answer::Applied)));
    let (previous, until) = app.displays.confirm.clone().expect("a confirmation");
    // Before the delay nothing comes back; after it, the previous configuration does.
    app.tick_displays(until - std::time::Duration::from_secs(1));
    assert!(requests.try_recv().is_err());
    app.tick_displays(until);
    assert_eq!(requests.try_recv().unwrap(), previous);
    assert!(app.displays.confirm.is_none());

    // « Garder » keeps it.
    let _ = app.update(Message::Displays(Screens::Rotation(1)));
    let _ = requests.try_recv().unwrap();
    let _ = app.update(event(Event::Answer(Answer::Applied)));
    let _ = app.update(Message::Displays(Screens::Keep));
    assert!(app.displays.confirm.is_none());

    // A refusal says so, and waits for nothing.
    let _ = app.update(Message::Displays(Screens::Resolution(1280, 800)));
    let _ = requests.try_recv().unwrap();
    let _ = app.update(event(Event::Answer(Answer::Refused)));
    assert!(app.displays.refused && app.displays.confirm.is_none());

    // The monitor becomes the main screen: it goes to the origin, the laptop to its left.
    let _ = app.update(Message::Displays(Screens::Select("DP-1".into())));
    let _ = app.update(Message::Displays(Screens::Main));
    let sent = requests.try_recv().unwrap();
    let at = |n: &str| {
        sent.0
            .iter()
            .find(|(m, _)| m == n)
            .unwrap()
            .1
            .unwrap()
            .position
    };
    assert_eq!((at("DP-1"), at("eDP-1")), ((0, 0), (-1280, 0)));
}

#[test]
fn captures_of_the_screens() {
    use crate::displays::Event;
    use crate::pages::displays::Change as Screens;
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        let (_tmp, mut app) = bench("capture-displays", Vec::new());
        let _ = app.update(Message::Go(Page::Displays));
        let (sender, _requests) = std::sync::mpsc::channel();
        let event = |e| Message::Displays(Screens::Event(e));
        let _ = app.update(event(Event::Ready(sender)));
        let _ = app.update(event(Event::Screens(two_screens())));
        app.settle();
        for &(size, size_name) in &SIZES {
            capture(&app, &format!("displays-{size_name}-{theme_name}"), size);
        }
        // Waiting for « Garder ».
        let _ = app.update(Message::Displays(Screens::Scale(1.5)));
        let _ = app.update(event(Event::Answer(crate::displays::Answer::Applied)));
        capture(&app, &format!("displays-confirm-{theme_name}"), SIZES[0].0);
    }
}

#[test]
fn a_file_changed_elsewhere_shows_unless_a_change_of_ours_waits() {
    let (_tmp, mut app) = bench_with("follow", &[("sherlockos/touchpad.conf", "speed = 0.4\n")]);
    // Changed by hand while Control Room is open.
    fs::write(&app.paths.touchpad, "speed = 0.4\ntap-to-click = false\n").expect("file");
    let _ = app.update(Message::FilesChanged);
    let _ = app.update(Message::Reloaded(Arc::new(Settings::load(&app.paths))));
    assert!(!app.settings.touchpad.tap_to_click);
    // A change of ours waits: what was read before it does not replace it.
    let stale = Arc::new(Settings::load(&app.paths));
    let _ = app.update(Message::Set(Change::NaturalScroll(false)));
    let _ = app.update(Message::Reloaded(stale));
    assert!(!app.settings.touchpad.natural_scroll);
    app.finish_writes();
    assert!(!Settings::load(&app.paths).0.touchpad.natural_scroll);
}

/// Lot CR-01b: on Wayland a dropdown's list is a popup of its own, under its field: a press on
/// the field opens it, a choice in it sets the value and closes it, a click elsewhere (the
/// compositor closing the popup) closes it too. Captures of the list's popup at two sizes.
#[test]
fn a_dropdown_opens_its_list_in_a_popup() {
    let _theme = in_theme(Theme::Dark);
    let (_tmp, mut app) = bench("list-popup", Vec::new());
    app.main = Some(iced::window::Id::unique());
    let _ = app.update(Message::Go(Page::Lock));
    app.settle();
    let minutes = app.settings.lock.idle_minutes;
    let mut ui = simulator(&app, cr::WINDOW);
    ui.click(Delay(minutes).to_string().as_str())
        .expect("the field of the delay");
    let messages: Vec<Message> = ui.into_messages().collect();
    let open = messages
        .into_iter()
        .find(|m| matches!(m, Message::OpenList(_)))
        .expect("the list opens");
    let _ = app.update(open);
    let (popup, list) = app.list.clone().expect("the list's popup");
    assert_eq!(
        list.chosen.map(|i| list.labels[i].clone()),
        Some(Delay(minutes).to_string())
    );
    assert!(list.field.y > 0.0, "under its field");
    assert!(app.list_view(popup).is_some());
    // A choice: the setting changes, the list closes.
    let other = list
        .labels
        .iter()
        .position(|l| *l != Delay(minutes).to_string())
        .expect("another delay");
    let _ = app.update(list.picks[other].clone());
    assert!(app.list.is_none());
    assert_ne!(app.settings.lock.idle_minutes, minutes);
    // Opened again, then closed by the compositor.
    let _ = app.update(Message::OpenList(Box::new(list.clone())));
    let (popup, _) = app.list.clone().expect("open again");
    let _ = app.update(Message::WindowClosed(popup));
    assert!(app.list.is_none());
    // Captures of the list's popup, at the widths of two dropdowns.
    for (width, name) in [
        (cr::DELAY_WIDTH, "list-delay"),
        (cr::APP_MENU_WIDTH, "list-app"),
    ] {
        let list = sherlock_ui::list_button::List {
            width,
            ..list.clone()
        };
        let _ = app.update(Message::OpenList(Box::new(list)));
        let (popup, list) = app.list.clone().expect("open");
        let margins = sherlock_ui::surface::Elevation::Menu.margins();
        let size = (
            width + margins.left + margins.right,
            sherlock_ui::list_button::list_height(list.labels.len(), crate::lists::ROWS)
                + margins.top
                + margins.bottom,
        );
        let settings = IcedSettings {
            fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
            default_font: typography::UI,
            default_text_size: Pixels(typography::UI_SIZE),
            ..IcedSettings::default()
        };
        let view = app.list_view(popup).expect("its view");
        let mut ui = Simulator::with_size(settings, size, view);
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let dir = std::env::temp_dir().join("control-room-captures");
        fs::create_dir_all(&dir).expect("captures folder");
        let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
        let _ = fs::remove_file(dir.join(format!("{name}-{renderer}.png")));
        assert!(
            snapshot
                .matches_image(dir.join(format!("{name}.png")))
                .expect("writing")
        );
    }
}

/// The bounds of the first glass of a view that asks for the blur behind it (lot CR-01c).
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

/// Lot CR-01c: the wide window's sidebar is glass asking for the blur behind the window, as
/// the Finder's; folded over the page (narrow), it stays opaque; the list's popup asks for the
/// blur behind its menu. Captures of the window at two sizes (`control-room-captures/glass-*`).
#[test]
fn the_sidebar_and_the_lists_ask_for_the_blur() {
    let _theme = in_theme(Theme::Dark);
    let (_tmp, mut app) = bench("glass", Vec::new());
    app.main = Some(iced::window::Id::unique());
    let _ = app.update(Message::Go(Page::Lock));
    app.settle();
    let mut ui = simulator(&app, SIZES[0].0);
    let sidebar = ui.find(BlurredGlass).expect("the sidebar's glass");
    assert_eq!((sidebar.x, sidebar.width), (0.0, cr::SIDEBAR_WIDTH));
    drop(ui);
    let mut ui = simulator(&app, SIZES[1].0);
    assert!(
        ui.find(BlurredGlass).is_err(),
        "folded, the sidebar is opaque"
    );
    drop(ui);
    // A list's popup.
    let minutes = app.settings.lock.idle_minutes;
    let mut ui = simulator(&app, cr::WINDOW);
    ui.click(Delay(minutes).to_string().as_str())
        .expect("the field of the delay");
    let open = ui
        .into_messages()
        .find(|m| matches!(m, Message::OpenList(_)))
        .expect("the list opens");
    let _ = app.update(open);
    let (popup, _) = app.list.clone().expect("the list's popup");
    let view = app.list_view(popup).expect("its view");
    let settings = IcedSettings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..IcedSettings::default()
    };
    let mut ui = Simulator::with_size(settings.clone(), (400.0, 600.0), view);
    assert!(ui.find(BlurredGlass).is_ok(), "the list's glass");
    drop(ui);
    let _ = app.update(Message::Escape);
    let dir = std::env::temp_dir().join("control-room-captures");
    fs::create_dir_all(&dir).expect("captures folder");
    let renderer = std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    for (size, name) in SIZES {
        let mut ui = Simulator::with_size(settings.clone(), size, app.view());
        let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
        let _ = fs::remove_file(dir.join(format!("glass-{name}-{renderer}.png")));
        assert!(
            snapshot
                .matches_image(dir.join(format!("glass-{name}.png")))
                .expect("writing")
        );
    }
}

/// Lot I-06: Control Room speaks French and English (ADR 0047): pages with sliders, choices
/// and menus, and the search, in each language, both sizes; `control-room-i18n-<lang>-*`.
#[test]
fn control_room_speaks_french_and_english() {
    use sherlock_ui::i18n::{Language, set_thread_language};
    let _theme = in_theme(Theme::Dark);
    for (language, code, search, found) in [
        (Language::French, "fr", "clic", "Clic droit"),
        (Language::English, "en", "click", "Right-click"),
    ] {
        set_thread_language(Some(language));
        assert_eq!(cr::texts::RIGHT_CLICK.get(), found);
        for (page, page_name) in [
            (Page::Appearance, "appearance"),
            (Page::Keyboard, "keyboard"),
            (Page::Touchpad, "touchpad"),
            (Page::Accessibility, "accessibility"),
        ] {
            let (_tmp, mut app) = bench("capture-i18n", Vec::new());
            let _ = app.update(Message::Go(page));
            app.settle();
            for &(size, size_name) in &SIZES {
                let name = format!("i18n-{code}-{page_name}-{size_name}");
                assert!(capture(&app, &name, size).exists());
            }
        }
        let (_tmp, mut app) = bench("capture-i18n-search", Vec::new());
        let _ = app.update(Message::Search(search.into()));
        app.settle();
        capture(&app, &format!("i18n-{code}-search"), cr::WINDOW);
        set_thread_language(None);
    }
}

/// Lot A-24c: Sherlock's three presences, each on its switch of the Sherlock page, written in
/// `sherlock.conf`, where the launcher, the companion and the bar read them.
#[test]
fn sherlock_s_presences_are_written_where_they_are_read() {
    use crate::app::Presence;
    let (_tmp, mut app) = bench("presences", Vec::new());
    let _ = app.update(Message::Go(Page::Sherlock));
    let shown = app.settings.sherlock;
    assert!(
        shown.panel && !shown.companion && shown.bar,
        "the panel and the bar on by default, the companion off until it is tried (lot A-25)"
    );
    for change in [
        Presence::Panel(false),
        Presence::Companion(true),
        Presence::Bar(false),
        Presence::Bar(true),
        Presence::Seasons(false),
    ] {
        let _ = app.update(Message::Set(Change::Presence(change)));
    }
    let _ = app.flush();
    app.finish_writes();
    let text = fs::read_to_string(&app.paths.sherlock).expect("written");
    // The default left as it is: only what differs is written.
    for line in ["panel = off", "companion = on", "seasons = off"] {
        assert!(text.contains(line), "{line} in {text}");
    }
    let read = desktop_config::sherlock::Config::read(&app.paths.sherlock).expect("read");
    assert_eq!((read.panel, read.companion, read.bar), (false, true, true));
    assert!(
        shown.seasons && !read.seasons,
        "dressed for the date unless turned off (lot M-02)"
    );
}

/// Lot A-23b: Sherlock's memory on its page, its facts, then one being changed, in both
/// themes and both widths: `control-room-sherlock-memory-<size>-<theme>`,
/// `control-room-sherlock-memory-edit-<size>`.
#[test]
fn captures_of_sherlock_s_memory() {
    use crate::memory::Change as Memory;
    let facts = [
        "Préfère le thème sombre et les animations réduites",
        "Projet principal : front-next, dans ~/Projets",
        "Garde les captures d'écran dans Images/Captures",
    ];
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        let (_tmp, mut app) = bench("capture-memory", Vec::new());
        let _ = app.update(Message::Go(Page::Sherlock));
        let _ = app.update(Message::Memory(Memory::Read(
            facts.map(String::from).to_vec(),
        )));
        let _ = app.update(Message::Set(Change::Mode(Mode::Auto)));
        app.settle();
        for &(size, size_name) in &SIZES[..] {
            let path = capture(
                &app,
                &format!("sherlock-memory-{size_name}-{theme_name}"),
                size,
            );
            assert!(path.exists(), "{}", path.display());
        }
        if which == Theme::Dark {
            let _ = app.update(Message::Memory(Memory::Edit(1)));
            let _ = app.update(Message::Memory(Memory::Text("- en liste".into())));
            let _ = app.update(Message::Memory(Memory::Save));
            app.settle();
            let path = capture(&app, "sherlock-memory-edit-wide", SIZES[0].0);
            assert!(path.exists(), "{}", path.display());
        }
    }
}

/// Lot I-07: the « Langue et région » page. The language and the region are written apart, in
/// `locale.conf`; keyboards are added, moved and removed, in order, never more than
/// `MAX_KEYBOARDS` nor twice the same, the first being the one the keyboard page shows; the
/// time zones show their city, country and offset, and are found by a city or a country.
/// Both sizes, both themes, `language-<size>-<theme>`, and the page in English,
/// `language-en-wide-light`.
#[test]
fn the_language_page_writes_the_language_the_region_and_the_keyboards() {
    use crate::app::{Pick, keyboards};
    let (_tmp, mut app) = bench("language", Vec::new());
    let _ = app.update(Message::Go(Page::Language));
    let _ = app.update(Message::Set(Change::InterfaceLanguage(Pick::Known(1))));
    let _ = app.update(Message::Set(Change::Region(Pick::Known(0))));
    assert_eq!(app.settings.locale.language.as_deref(), Some("en_US.UTF-8"));
    assert_eq!(app.settings.locale.region.as_deref(), Some("fr_FR.UTF-8"));

    let us = cr::KEYBOARD_LAYOUTS
        .iter()
        .position(|(l, v, _)| *l == "us" && v.is_empty());
    let bepo = cr::KEYBOARD_LAYOUTS
        .iter()
        .position(|(_, v, _)| *v == "bepo");
    let (us, bepo) = (us.expect("us"), bepo.expect("bépo"));
    let _ = app.update(Message::Set(Change::Layout(LayoutChoice::Known(0))));
    let _ = app.update(Message::Set(Change::AddKeyboard(us)));
    let _ = app.update(Message::Set(Change::AddKeyboard(bepo)));
    let _ = app.update(Message::Set(Change::AddKeyboard(us)));
    let list = |app: &App| keyboards(&app.settings.keyboard);
    let pair = |l: &str, v: &str| (l.to_owned(), v.to_owned());
    assert_eq!(
        list(&app),
        [pair("fr", ""), pair("us", ""), pair("fr", "bepo")]
    );
    assert_eq!(app.settings.keyboard.layout.as_deref(), Some("fr,us,fr"));
    assert_eq!(app.settings.keyboard.variant, ",,bepo");
    for i in 0..cr::KEYBOARD_LAYOUTS.len() {
        let _ = app.update(Message::Set(Change::AddKeyboard(i)));
    }
    assert_eq!(list(&app).len(), cr::MAX_KEYBOARDS);
    while list(&app).len() > 3 {
        let _ = app.update(Message::Set(Change::RemoveKeyboard(3)));
    }
    let _ = app.update(Message::Set(Change::MoveKeyboard(2, true)));
    assert_eq!(
        list(&app),
        [pair("fr", ""), pair("fr", "bepo"), pair("us", "")]
    );
    let _ = app.update(Message::Set(Change::MoveKeyboard(0, true)));
    let _ = app.update(Message::Set(Change::MoveKeyboard(2, false)));
    assert_eq!(list(&app)[0], pair("fr", ""), "nothing moves past an end");
    let _ = app.update(Message::Set(Change::RemoveKeyboard(1)));
    assert_eq!(list(&app), [pair("fr", ""), pair("us", "")]);

    use crate::app::ZoneChoice;
    let zones = |app: &mut App| {
        let code = |c: &str| String::from(c);
        app.zones = vec![
            ZoneChoice::new("UTC", &[], Some(0)),
            ZoneChoice::new("America/St_Johns", &[code("CA")], Some(-12_600)),
            ZoneChoice::new("Asia/Kolkata", &[code("IN")], Some(19_800)),
            ZoneChoice::new(
                "Europe/Berlin",
                &[code("DE"), code("DK"), code("SE")],
                Some(3600),
            ),
            ZoneChoice::new("Europe/London", &[code("GB"), code("GG")], Some(0)),
            ZoneChoice::new("Europe/Paris", &[code("FR"), code("MC")], Some(3600)),
        ];
        app.zone = Some(String::from("Europe/Paris"));
    };
    zones(&mut app);
    let labels: Vec<&str> = app.zones.iter().map(|z| z.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "UTC",
            "Saint-Jean de Terre-Neuve · Canada (UTC\u{2212}3:30)",
            "Calcutta · Inde (UTC+5:30)",
            "Berlin · Allemagne (UTC+1)",
            "Londres · Royaume-Uni (UTC)",
            "Paris · France (UTC+1)",
        ]
    );
    let found = |app: &App, text: &str| -> Vec<String> {
        app.zones
            .iter()
            .filter(|z| z.matches(text))
            .map(|z| z.zone.clone())
            .collect()
    };
    assert_eq!(
        found(&app, "danemark"),
        ["Europe/Berlin"],
        "by a country it shares"
    );
    assert_eq!(found(&app, "LONDRES"), ["Europe/London"]);
    assert_eq!(
        found(&app, "london"),
        ["Europe/London"],
        "by the zone's own name"
    );
    assert_eq!(found(&app, "terre neuve"), ["America/St_Johns"]);
    assert_eq!(
        found(&app, "allemagne"),
        ["Europe/Berlin"],
        "accents left out"
    );
    assert_eq!(found(&app, "").len(), 6);
    let _ = app.update(Message::ZoneFilter(String::from("inde")));
    assert_eq!(app.zone_filter, "inde");

    let _ = app.flush();
    app.finish_writes();
    let (read, _) = Settings::load(&app.paths);
    assert_eq!(read.locale, app.settings.locale);
    assert_eq!(read.keyboard, app.settings.keyboard);

    // The captures: the page in French, its language « Français ».
    let _ = app.update(Message::ZoneFilter(String::new()));
    let _ = app.update(Message::Set(Change::InterfaceLanguage(Pick::Known(0))));
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        app.settle();
        for &(size, size_name) in &SIZES[..] {
            let path = capture(&app, &format!("language-{size_name}-{theme_name}"), size);
            assert!(path.exists(), "{}", path.display());
        }
    }
    // And in English, its language « English »: the whole page switches.
    use sherlock_ui::i18n::{Language, set_thread_language};
    set_thread_language(Some(Language::English));
    let _ = app.update(Message::Set(Change::InterfaceLanguage(Pick::Known(1))));
    zones(&mut app);
    assert_eq!(app.zones[2].label, "Kolkata · India (UTC+5:30)");
    {
        let _theme = in_theme(Theme::Light);
        app.settle();
        let path = capture(&app, "language-en-wide-light", SIZES[0].0);
        assert!(path.exists(), "{}", path.display());
    }
    set_thread_language(None);
}

/// A folder laid out as sysfs: a battery charging at 82 %, worn to 82 % of its design after 312
/// cycles; a backlight at half; the mains.
fn fake_sysfs(root: &Path) -> crate::energy::Roots {
    let write = |dir: &Path, files: &[(&str, &str)]| {
        fs::create_dir_all(dir).expect("folder");
        for (file, text) in files {
            fs::write(dir.join(file), format!("{text}\n")).expect("attribute");
        }
    };
    let supply = root.join("sys/power_supply");
    write(&supply.join("AC"), &[("type", "Mains"), ("online", "1")]);
    write(
        &supply.join("BAT0"),
        &[
            ("type", "Battery"),
            ("status", "Charging"),
            ("capacity", "82"),
            ("energy_full", "41000000"),
            ("energy_full_design", "50000000"),
            ("cycle_count", "312"),
            ("charge_control_end_threshold", "100"),
        ],
    );
    let backlight = root.join("sys/backlight");
    write(
        &backlight.join("amdgpu_bl1"),
        &[
            ("type", "raw"),
            ("brightness", "128"),
            ("max_brightness", "255"),
        ],
    );
    crate::energy::Roots {
        power_supply: supply,
        backlight,
        ..crate::energy::Roots::default()
    }
}

/// What the page's task reads, read here: the tests do not run the tasks.
fn energy_read(
    roots: &crate::energy::Roots,
    profiles: Result<system_services::power::Power, system_services::Problem>,
) -> Message {
    let read = crate::energy::Read {
        battery: system_services::battery::read(&roots.power_supply),
        backlight: system_services::backlight::find(&roots.backlight).ok(),
        charge_limit: crate::energy::charge_limit(&roots.power_supply),
        profiles,
    };
    Message::Energy(crate::energy::Msg::Read(Box::new(read)))
}

/// Lot D-32: the « Énergie » page shows the battery and the backlight of the machine, offers the
/// profiles the daemon has, sends the brightness to logind one step at a time, and writes the
/// screens' delay in `power.conf`, where the compositor reads it. Captures: both themes and
/// sizes (`energy-<size>-<theme>`), in English, and a desktop without battery, backlight nor
/// daemon (`energy-desktop-wide-dark`).
#[test]
fn the_energy_page_reads_the_machine_and_writes_the_screen_off_delay() {
    use crate::energy::Msg;
    use system_services::power::{Power, Profile};
    let profiles = || {
        let available = vec![Profile::Saver, Profile::Balanced];
        Ok(Power::new(Some(Profile::Balanced), available))
    };
    let (tmp, mut app) = bench("energy", Vec::new());
    app.energy.roots = fake_sysfs(&tmp.0);
    let _ = app.update(Message::Go(Page::Energy));
    let _ = app.update(energy_read(&app.energy.roots.clone(), profiles()));
    let read = app.energy.read.as_ref().expect("read");
    let battery = read.battery.as_ref().expect("battery");
    assert_eq!((battery.percent, battery.health), (82, Some(82)));
    assert_eq!(app.energy.brightness, 50);

    // The brightness goes to logind one step at a time, the last one asked meanwhile next.
    let _ = app.update(Message::Energy(Msg::Brightness(70)));
    let _ = app.update(Message::Energy(Msg::Brightness(80)));
    let _ = app.update(energy_read(&app.energy.roots.clone(), profiles()));
    assert_eq!(
        app.energy.brightness, 80,
        "a read never moves the slider held"
    );
    let _ = app.update(Message::Energy(Msg::BrightnessSet(true)));
    let _ = app.update(Message::Energy(Msg::BrightnessSet(false)));
    assert!(app.energy.brightness_refused);

    // Only the profiles the machine has can be chosen.
    let messages: Vec<Message> = {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.click(t::PROFILE_SAVER.get()).expect("Économie");
        let _ = ui.click(t::PROFILE_PERFORMANCE.get());
        ui.into_messages().collect()
    };
    assert!(
        matches!(
            messages.as_slice(),
            [Message::Energy(Msg::Profile(Profile::Saver))]
        ),
        "{messages:?}"
    );

    // Lot H-10: the charge limit of the firmware (100 here), offered in three steps; the choice
    // goes to asusctl where asusd answers, else to the helper through pkexec.
    assert_eq!(
        app.energy.read.as_ref().expect("read").charge_limit,
        Some(100)
    );
    let messages: Vec<Message> = {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.click(t::CHARGE_LIMIT_80.get()).expect("80 %");
        ui.into_messages().collect()
    };
    assert!(
        matches!(messages.as_slice(), [Message::Energy(Msg::ChargeLimit(80))]),
        "{messages:?}"
    );
    let bin = tmp.0.join("bin");
    fs::create_dir_all(&bin).expect("bin");
    let (asusctl, pkexec) = (bin.join("asusctl"), bin.join("pkexec"));
    fake_program(&pkexec);
    app.energy.roots.asusctl = bin.join("none").into_os_string();
    app.energy.roots.pkexec = pkexec.clone().into_os_string();
    let task = app.update(Message::Energy(Msg::ChargeLimit(80)));
    users::drain(&mut app, task);
    assert!(!app.energy.charge_limit_refused);
    let asked = fs::read_to_string(bin.join("pkexec.log")).expect("pkexec ran");
    assert_eq!(asked, format!("{}\n80\n", crate::energy::CHARGE_HELPER));
    // asusd answers: it takes the limit, polkit is not asked.
    fake_program(&asusctl);
    app.energy.roots.asusctl = asusctl.clone().into_os_string();
    let _ = fs::remove_file(bin.join("pkexec.log"));
    let task = app.update(Message::Energy(Msg::ChargeLimit(60)));
    users::drain(&mut app, task);
    let asked = fs::read_to_string(bin.join("asusctl.log")).expect("asusctl ran");
    assert_eq!(asked, "battery\ninfo\nbattery\nlimit\n60\n");
    assert!(!bin.join("pkexec.log").exists(), "asusd took it");
    // A refusal is said under the control.
    fs::write(bin.join("asusctl.code"), "1").expect("code");
    fs::write(bin.join("pkexec.code"), "126").expect("code");
    let task = app.update(Message::Energy(Msg::ChargeLimit(60)));
    users::drain(&mut app, task);
    assert!(app.energy.charge_limit_refused);
    assert_eq!(
        crate::search::search("limite de charge")[0].setting,
        Setting::ChargeLimit
    );
    let _ = app.update(Message::Energy(Msg::ChargeLimitSet(true)));
    // Another tool set 75: said, no step chosen.
    fs::write(
        app.energy
            .roots
            .power_supply
            .join("BAT0/charge_control_end_threshold"),
        "75\n",
    )
    .expect("threshold");
    let _ = app.update(energy_read(&app.energy.roots.clone(), profiles()));
    assert_eq!(
        app.energy.read.as_ref().expect("read").charge_limit,
        Some(75)
    );
    app.settle();
    {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.find(t::charge_limit_other(75))
            .expect("the other limit said");
    }
    fs::write(
        app.energy
            .roots
            .power_supply
            .join("BAT0/charge_control_end_threshold"),
        "80\n",
    )
    .expect("threshold");
    let _ = app.update(energy_read(&app.energy.roots.clone(), profiles()));

    // The screens' delay, where the compositor reads it.
    let _ = app.update(Message::Set(Change::ScreenOff(Delay(30))));
    app.finish_writes();
    let written = fs::read_to_string(&app.paths.power).expect("power.conf");
    assert_eq!(written, "screen-off-minutes = 30\n");
    let read = desktop_config::power::Config::read(&app.paths.power).expect("read back");
    assert_eq!(read.screen_off_minutes, 30);
    assert_eq!(
        crate::search::search("luminosite")[0].setting,
        Setting::Brightness
    );

    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        let _ = app.update(Message::Energy(Msg::BrightnessSet(true)));
        app.settle();
        for &(size, size_name) in &SIZES {
            let path = capture(&app, &format!("energy-{size_name}-{theme_name}"), size);
            assert!(path.exists(), "{}", path.display());
        }
    }
    {
        use sherlock_ui::i18n::{Language, set_thread_language};
        let _theme = in_theme(Theme::Light);
        set_thread_language(Some(Language::English));
        capture(&app, "energy-en-wide-light", SIZES[0].0);
        set_thread_language(None);
    }
    // A desktop: no battery, no backlight, no daemon.
    let _theme = in_theme(Theme::Dark);
    let (_desk, mut app) = bench("energy-desktop", Vec::new());
    app.energy.roots = crate::energy::Roots {
        power_supply: tmp.0.join("none"),
        backlight: tmp.0.join("none"),
        ..crate::energy::Roots::default()
    };
    let _ = app.update(Message::Go(Page::Energy));
    let absent = Err(system_services::Problem::Absent(
        "power-profiles-daemon".into(),
    ));
    let _ = app.update(energy_read(&app.energy.roots.clone(), absent));
    app.settle();
    capture(&app, "energy-desktop-wide-dark", SIZES[0].0);
}

/// Lot D-26l: the « Dock » page writes Sherlock and the downloads stack in `dock.conf`, with the
/// keys of the stack's own menu, read back by `dock-config` as the dock reads them; the stack's
/// options wait while it is out of the dock; the dock's settings left « Apparence ».
#[test]
fn the_dock_page_writes_sherlock_and_the_stack_where_the_dock_reads_them() {
    use dock_config::stack::{Display, Sort, View};
    let (_tmp, mut app) = bench("dock", Vec::new());
    for change in [
        Change::DockSherlock(false),
        Change::StackView(View::Grid),
        Change::StackDisplay(Display::Folder),
        Change::StackSort(Sort::Name),
    ] {
        let _ = app.update(Message::Set(change));
    }
    app.finish_writes();
    let text = fs::read_to_string(&app.paths.dock).expect("dock.conf");
    let read = dock_config::DockConfig::parse(&text).0;
    assert!(!read.sherlock);
    assert_eq!(
        (read.stack.view, read.stack.display, read.stack.sort),
        (View::Grid, Display::Folder, Sort::Name)
    );
    assert!(text.contains("ShowSherlock=false"), "{text}");
    // Out of the dock, its options are disabled.
    let _ = app.update(Message::Set(Change::StackShown(false)));
    app.finish_writes();
    let _ = app.update(Message::Go(Page::Dock));
    app.settle();
    let messages: Vec<Message> = {
        let mut ui = simulator(&app, SIZES[0].0);
        let _ = ui.click(sherlock_ui::dock::text::DISPLAY_STACK.get());
        ui.into_messages().collect()
    };
    assert!(messages.is_empty(), "{messages:?}");
    assert!(
        !dock_config::DockConfig::parse(&fs::read_to_string(&app.paths.dock).expect("dock"))
            .0
            .stack
            .shown
    );
    for setting in [Setting::DockSize, Setting::Position, Setting::StackSort] {
        assert_eq!(setting.page(), Page::Dock);
        assert_eq!(setting.file(), Some(File::Dock));
    }
    assert_eq!(Setting::Wallpaper.file(), Some(File::Wallpaper));
    let _theme = in_theme(Theme::Dark);
    capture(&app, "dock-stack-out-wide-dark", SIZES[0].0);
}

/// A machine laid out as `/etc`, `/proc` and `/sys` are, for « À propos »: SherlockOS 2027.0.0
/// « Lisbon », a laptop with an AMD processor, its graphics and a second AMD card, 16 GiB.
fn fake_machine(root: &Path) -> crate::about::Roots {
    let write = |relative: &str, text: &str| {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        fs::write(path, text).expect("file");
    };
    write(
        "etc/os-release",
        "NAME=\"SherlockOS\"\nVERSION=\"2027.0.0 (Lisbon)\"\nVERSION_ID=2027.0\n\
         BUILD_ID=2027.0.0beta2\nHOME_URL=\"https://github.com/sherlock-kernel/SherlockOS\"\n",
    );
    write("dmi/sys_vendor", "Framework\n");
    write("dmi/product_name", "Laptop 16 (AMD Ryzen 7040 Series)\n");
    write("dmi/product_version", "A7\n");
    let mut cpuinfo = String::new();
    for n in 0..16 {
        cpuinfo.push_str(&format!(
            "processor\t: {n}\nmodel name\t: AMD Ryzen 9 7940HS w/ Radeon 780M Graphics\n\n"
        ));
    }
    write("proc/cpuinfo", &cpuinfo);
    write(
        "proc/meminfo",
        "MemTotal:       16039500 kB\nMemFree: 1 kB\n",
    );
    write("proc/osrelease", "6.12.8-arch1-1\n");
    write("drm/card0/device/vendor", "0x1002\n");
    write("drm/card0/device/device", "0x15bf\n");
    write("drm/card0-eDP-1/status", "connected\n");
    write("drm/card1/device/vendor", "0x1002\n");
    write("drm/card1/device/device", "0x7480\n");
    write(
        "pci.ids",
        "1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\t15bf  Phoenix1\n\
         \t7480  Navi 33 [Radeon RX 7600/7600 XT/7600M XT/7600S/7700S / PRO W7600]\n\
         10de  NVIDIA Corporation\n",
    );
    crate::about::Roots {
        os_release: root.join("etc/os-release"),
        dmi: root.join("dmi"),
        cpuinfo: root.join("proc/cpuinfo"),
        meminfo: root.join("proc/meminfo"),
        drm: root.join("drm"),
        pci_ids: root.join("pci.ids"),
        kernel: root.join("proc/osrelease"),
        // No disk there: the captures set one, the same on every machine.
        disk: root.join("no-disk"),
    }
}

/// Lot D-26e: « À propos » reads the system and the machine where they are, names the cards by
/// `pci.ids`, and opens the release notes with the default browser. Captures:
/// `about-<size>-<theme>`, `about-en-wide-light`.
#[test]
fn the_about_page_shows_the_system_and_the_machine() {
    let (tmp, mut app) = bench("about", Vec::new());
    app.about_roots = fake_machine(&tmp.0);
    let read = crate::about::read(&app.about_roots);
    assert_eq!(read.name, "SherlockOS");
    assert_eq!(
        (read.version.as_deref(), read.codename.as_deref()),
        (Some("2027.0.0"), Some("Lisbon"))
    );
    assert_eq!(read.build.as_deref(), Some("2027.0.0beta2"));
    assert_eq!(
        read.machine.as_deref(),
        Some("Framework Laptop 16 (AMD Ryzen 7040 Series)")
    );
    let processor = read.processor.clone().expect("processor");
    assert_eq!(processor.1, 16);
    assert_eq!(read.memory_gib, Some(16));
    assert_eq!(
        read.graphics,
        [
            "AMD/ATI Phoenix1",
            "AMD/ATI Radeon RX 7600/7600 XT/7600M XT/7600S/7700S / PRO W7600",
        ]
    );
    assert_eq!(read.kernel.as_deref(), Some("6.12.8-arch1-1"));
    assert_eq!(read.disk, None);
    let real = crate::about::read(&crate::about::Roots {
        disk: tmp.0.clone(),
        ..app.about_roots.clone()
    });
    assert!(real.disk.is_some_and(|(total, free)| total >= free));

    let _ = app.update(Message::Go(Page::About));
    let _ = app.update(Message::About(Box::new(read)));
    if let Some(about) = &mut app.about {
        about.disk = Some((512_000_000_000, 230_400_000_000));
    }
    // The release notes, with the default browser.
    install_apps(&tmp.0);
    let _ = app.update(Message::Catalog(catalog(&app)));
    let home = app.about.as_ref().and_then(|a| a.home.clone());
    let (program, _) = app.browser_for(home.as_deref()).expect("a browser");
    // The first browser of the catalog: no default was chosen.
    assert!(["firefox", "app.zen_browser.zen"].contains(&program.to_str().unwrap_or_default()));
    assert!(app.browser_for(None).is_none());
    let messages: Vec<Message> = {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.click(t::OPEN.get()).expect("Ouvrir");
        ui.into_messages().collect()
    };
    assert!(matches!(messages.as_slice(), [Message::OpenReleaseNotes]));
    assert_eq!(
        crate::search::search("processeur")[0].setting,
        Setting::Processor
    );

    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        app.settle();
        for &(size, size_name) in &SIZES {
            let path = capture(&app, &format!("about-{size_name}-{theme_name}"), size);
            assert!(path.exists(), "{}", path.display());
        }
    }
    use sherlock_ui::i18n::{Language, set_thread_language};
    let _theme = in_theme(Theme::Light);
    set_thread_language(Some(Language::English));
    capture(&app, "about-en-wide-light", SIZES[0].0);
    set_thread_language(None);
}

/// A program of the tests at `path`: it logs its arguments, one per line, in `<path>.log`, and
/// exits with the number in `<path>.code`, 0 without it.
fn fake_program(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" >>'{0}.log'\nexit \"$(cat '{0}.code' 2>/dev/null || echo 0)\"\n",
        path.display()
    );
    fs::write(path, script).expect("fake program");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable");
}

/// Lot D-26k: « Mises à jour » reads `update.conf` and the state of `sherlockos-update`; says
/// what it found and when; asks `systemctl` (a fake that logs) for the check, the installation
/// and the restart, the polkit rule of the units letting the active user; changes a setting
/// through `pkexec sherlockos-update-settings key=value` (a fake too) and says a refusal under its
/// row; shows the step of a run under way. Captures: `updates-<size>-<theme>`,
/// `updates-en-wide-light`, `updates-restart-wide-dark`, `updates-progress-wide-dark`.
#[test]
fn the_updates_page_says_the_state_and_asks_the_service() {
    use crate::updates::{self, Action, Mode, Msg, Pair, Refusal};
    let (tmp, mut app) = bench("updates", Vec::new());
    let conf = tmp.0.join("update.conf");
    let shipped = include_str!("../../../distro/update/update.conf");
    fs::write(&conf, shipped.replace("mode=auto", "mode=notify")).expect("update.conf");
    let state = tmp.0.join("state");
    let checked = "checked=2026-11-30T03:00:12Z\n";
    fs::write(
        &state,
        format!("result=ready\navailable=12\nsnapshot=42\nrestart=no\n{checked}"),
    )
    .expect("state");
    let (pkexec, systemctl) = (tmp.0.join("pkexec"), tmp.0.join("systemctl"));
    fake_program(&pkexec);
    fake_program(&systemctl);
    let log =
        |program: &Path| fs::read_to_string(program.with_extension("log")).unwrap_or_default();
    app.updates.paths = updates::Paths {
        conf,
        state: state.clone(),
        progress: tmp.0.join("progress"),
        proc: PathBuf::from("/proc"),
        boot_id: tmp.0.join("boot_id"),
        pacman_log: tmp.0.join("pacman.log"),
        pkexec: pkexec.clone().into_os_string(),
        helper: "/usr/lib/sherlockos/sherlockos-update-settings".into(),
        systemctl: systemctl.clone().into_os_string(),
        hardware_packages: tmp.0.join("hardware-packages").into_os_string(),
        hardware_install: "/usr/lib/sherlockos/sherlockos-hardware-install".into(),
        fwupdmgr: tmp.0.join("fwupdmgr").into_os_string(),
        secure_boot: tmp.0.join("secure-boot").into_os_string(),
        flatpak: tmp.0.join("flatpak").into_os_string(),
    };
    let read = |app: &App| Message::Updates(Msg::Read(Box::new(updates::read(&app.updates.paths))));
    let _ = app.update(Message::Go(Page::Updates));
    let _ = app.update(read(&app));
    let (settings, status) = app.updates.read.clone().expect("read");
    assert_eq!(settings.mode, Mode::Notify);
    assert_eq!(status.and_then(|s| s.snapshot), Some(42));

    // « Installer maintenant » starts the unit, once; the head says it until the state ends.
    app.settle();
    let clicked = |app: &App, label: &str| -> Vec<Message> {
        let mut ui = simulator(app, SIZES[0].0);
        ui.click(label).expect(label);
        ui.into_messages().collect()
    };
    let messages = clicked(&app, t::INSTALL_NOW.get());
    assert!(
        matches!(
            messages.as_slice(),
            [Message::Updates(Msg::Start(Action::Install))]
        ),
        "{messages:?}"
    );
    let _ = app.update(Message::Updates(Msg::Start(Action::Install)));
    let _ = app.update(Message::Updates(Msg::Start(Action::Check)));
    let started = updates::start(&app.updates.paths, Action::Install);
    let _ = app.update(Message::Updates(Msg::Started(Action::Install, started)));
    assert_eq!(
        log(&systemctl),
        "start\n--no-block\nsherlockos-update-now.service\n"
    );
    let _ = app.update(read(&app));
    assert!(app.updates.started.is_some(), "the state has not moved");
    fs::write(
        &state,
        "result=installed\ninstalled=12\nrestart=yes\nsnapshot=42\nboot=1234\n\
         checked=2026-11-30T03:09:00Z\n",
    )
    .expect("state");
    fs::write(tmp.0.join("boot_id"), "1234\n").expect("boot");
    let _ = app.update(read(&app));
    assert!(app.updates.started.is_none(), "installed");
    app.settle();
    let messages = clicked(&app, t::RESTART_NOW.get());
    assert!(
        matches!(messages.as_slice(), [Message::Updates(Msg::Restart)]),
        "{messages:?}"
    );
    assert!(updates::restart(&app.updates.paths));
    assert!(log(&systemctl).ends_with("reboot\n"));
    {
        let _theme = in_theme(Theme::Dark);
        capture(&app, "updates-restart-wide-dark", SIZES[0].0);
    }
    // Refused by polkit: said in the head.
    fs::write(systemctl.with_extension("code"), "1").expect("code");
    let _ = app.update(Message::Updates(Msg::Started(
        Action::Check,
        updates::start(&app.updates.paths, Action::Check),
    )));
    assert!(app.updates.start_refused && app.updates.started.is_none());
    assert!(log(&systemctl).ends_with("sherlockos-update-check.service\n"));

    // A change goes to pkexec, one at a time; the tests run the task's call themselves.
    let pair = Pair::Mode(Mode::Auto);
    let _ = app.update(Message::Updates(Msg::Set(pair)));
    let _ = app.update(Message::Updates(Msg::Set(Pair::MinBattery(20))));
    assert_eq!(app.updates.writing, Some(pair), "the second waits for none");
    let done = updates::write(&app.updates.paths, pair);
    let _ = app.update(Message::Updates(Msg::Written(pair, done)));
    assert_eq!(
        log(&pkexec),
        "/usr/lib/sherlockos/sherlockos-update-settings\nmode=auto\n"
    );
    assert!(app.updates.refused.is_none());
    // polkit refused: said under its row, the file read again.
    fs::write(pkexec.with_extension("code"), "126").expect("code");
    let pair = Pair::Time(4 * 60 + 30);
    let _ = app.update(Message::Updates(Msg::Set(pair)));
    let done = updates::write(&app.updates.paths, pair);
    assert_eq!(done, Err(Refusal::Refused));
    let _ = app.update(Message::Updates(Msg::Written(pair, done)));
    let _ = app.update(read(&app));
    assert!(log(&pkexec).ends_with("time=04:30\n"));
    assert_eq!(app.updates.read.as_ref().map(|r| r.0.time), Some(3 * 60));
    assert_eq!(
        crate::search::search("instantane")[0].setting,
        Setting::Snapshot
    );
    assert_eq!(Page::from_id("updates"), Some(Page::Updates));

    // A run under way, by a process that runs (this one): its step, buttons gone.
    let running = format!("pid={}\nstep=install\n", std::process::id());
    fs::write(tmp.0.join("progress"), running).expect("progress");
    app.updates.start_refused = false;
    app.updates.refused = None;
    let _ = app.update(read(&app));
    assert!(
        app.updates
            .read
            .as_ref()
            .and_then(|r| r.1.as_ref()?.step)
            .is_some()
    );
    app.settle();
    {
        let _theme = in_theme(Theme::Dark);
        capture(&app, "updates-progress-wide-dark", SIZES[0].0);
        let mut ui = simulator(&app, SIZES[0].0);
        assert!(
            ui.click(t::CHECK_NOW.get()).is_err(),
            "no check while it runs"
        );
    }
    fs::remove_file(tmp.0.join("progress")).expect("progress");

    // The captures: 3 updates found, mode « Me prévenir » (the fake pkexec writes nothing).
    fs::write(
        &state,
        format!("result=available\navailable=3\nsnapshot=42\nrestart=no\n{checked}"),
    )
    .expect("state");
    // What it brings: ours, Arch's, the advisories they fix, a firmware fwupd offers.
    for (file, text) in [
        (
            "plan",
            "sherlockos-desktop 2027.0.0-1 2027.0.1-1\nopenssl 3.4.0-1 3.4.1-1\n\
             mesa 1:25.2.1-1 1:25.2.3-1\n",
        ),
        ("ours", "sherlockos-desktop\nsherlockos-update\n"),
        (
            "security",
            "openssl AVG-2847 High arbitrary code execution\n",
        ),
        ("firmware", "System Firmware: 1.20 -> 1.22\n"),
        (
            "pacman.log",
            "[2026-11-28T03:04:00+0100] [ALPM] transaction started\n\
             [2026-11-28T03:04:01+0100] [ALPM] upgraded sherlockos-desktop (2026.11.0-1 -> 2027.0.0-1)\n\
             [2026-11-28T03:04:02+0100] [ALPM] upgraded mesa (1:25.2.0-1 -> 1:25.2.1-1)\n\
             [2026-11-28T03:04:03+0100] [ALPM] installed sherlockos-hw-asus (2027.0.0-1)\n\
             [2026-11-28T03:04:09+0100] [ALPM] transaction completed\n",
        ),
    ] {
        fs::write(tmp.0.join(file), text).expect(file);
    }
    app.updates.start_refused = false;
    app.updates.refused = None;
    let _ = app.update(read(&app));
    let status = app
        .updates
        .read
        .as_ref()
        .and_then(|r| r.1.clone())
        .expect("state");
    assert_eq!(status.plan.iter().filter(|p| p.ours).count(), 1);
    assert_eq!(status.advisories[0].id, "AVG-2847");
    assert_eq!(status.history[0].upgraded.len(), 2);

    // The drivers this machine lacks and Flatpak's applications, from their own programs.
    for (program, out) in [
        ("hardware-packages", "nvidia-open\nnvidia-open-lts\n"),
        ("flatpak", "Firefox\t135.0\nGIMP\t3.0.2\n"),
    ] {
        use std::os::unix::fs::PermissionsExt;
        let path = tmp.0.join(program);
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" >>'{}.log'\nprintf '{out}'\n",
            path.display()
        );
        fs::write(&path, script).expect(program);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("executable");
    }
    fake_program(&tmp.0.join("fwupdmgr"));
    let extras = updates::read_extras(&app.updates.paths);
    assert_eq!(extras.drivers, ["nvidia-open", "nvidia-open-lts"]);
    assert_eq!(extras.applications, ["Firefox 135.0", "GIMP 3.0.2"]);
    assert_eq!(log(&tmp.0.join("hardware-packages")), "--missing\n");
    let _ = app.update(Message::Updates(Msg::Extras(Box::new(extras))));
    // The drivers through pkexec: a kernel would come with them, the update first.
    fs::write(pkexec.with_extension("code"), "3").expect("code");
    let how = updates::install_drivers(&app.updates.paths);
    assert_eq!(how, updates::Install::UpdateFirst);
    assert!(log(&pkexec).ends_with("/usr/lib/sherlockos/sherlockos-hardware-install\n"));
    fs::remove_file(pkexec.with_extension("code")).expect("code");
    // The firmware: a first press only arms, the second installs.
    app.settle();
    let messages = clicked(&app, t::INSTALL_ELLIPSIS.get());
    assert!(
        matches!(
            messages.as_slice(),
            [Message::Updates(Msg::InstallFirmware)]
        ),
        "{messages:?}"
    );
    let _ = app.update(Message::Updates(Msg::InstallFirmware));
    assert!(app.updates.firmware_armed);
    assert!(
        log(&tmp.0.join("fwupdmgr")).is_empty(),
        "nothing installed yet"
    );
    app.settle();
    {
        let _theme = in_theme(Theme::Dark);
        capture(&app, "updates-firmware-wide-dark", SIZES[0].0);
    }
    let _ = app.update(Message::Updates(Msg::InstallFirmware));
    assert_eq!(app.updates.firmware, updates::Install::Running);
    let how = updates::install_firmware(&app.updates.paths);
    assert_eq!(
        log(&tmp.0.join("fwupdmgr")),
        "update\n--assume-yes\n--no-reboot-check\n"
    );
    let _ = app.update(Message::Updates(Msg::FirmwareInstalled(how)));
    assert_eq!(app.updates.firmware, updates::Install::Done);
    app.updates.firmware = updates::Install::Idle;
    // A disk that opens with the TPM2: pkexec runs the tool's firmware-update (the bridge, then
    // fwupd as root), fwupd is not called from here.
    {
        use std::os::unix::fs::PermissionsExt;
        let tool = tmp.0.join("secure-boot");
        fs::write(
            &tool,
            "#!/bin/sh\nprintf 'encrypted=yes\\ntpm2_token=yes\\n'\n",
        )
        .expect("tool");
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).expect("executable");
    }
    let before = log(&tmp.0.join("fwupdmgr"));
    assert_eq!(
        updates::install_firmware(&app.updates.paths),
        updates::Install::Done
    );
    assert_eq!(
        log(&tmp.0.join("fwupdmgr")),
        before,
        "fwupd is the tool's job"
    );
    assert!(log(&pkexec).ends_with(&format!(
        "{}\nfirmware-update\n",
        tmp.0.join("secure-boot").display()
    )));
    assert_eq!(
        crate::search::search("faille")[0].setting,
        Setting::SecurityFixes
    );
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        app.settle();
        for &(size, size_name) in &SIZES {
            let path = capture(&app, &format!("updates-{size_name}-{theme_name}"), size);
            assert!(path.exists(), "{}", path.display());
        }
    }
    use sherlock_ui::i18n::{Language, set_thread_language};
    let _theme = in_theme(Theme::Light);
    set_thread_language(Some(Language::English));
    capture(&app, "updates-en-wide-light", SIZES[0].0);
    set_thread_language(None);
}

mod ask;
mod bar;
mod containers;
mod graphics;
mod keylight;
mod modules;
mod recommendations;
mod users;
