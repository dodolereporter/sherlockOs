//! The captures of the Games interface (lot J-27), rendered without a screen by iced's
//! simulator on the software renderer: the home screen and its shelves, a game's page, the
//! library, the downloads, a sheet, the placeholders while loading, in both themes and on a
//! small screen. Written to `target/tmp/games-<name>-tiny-skia.png`; the references are in
//! `desktop/visual-check/references`. The pictures are drawn here (discs on a color, as the
//! board draws its games): no game's real art.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use games::source::{Id, Install, LastPlayed, Listed, Played, Progress, Status};
use iced::{Pixels, Settings};
use iced_test::simulator::Simulator;
use image::{Rgba, RgbaImage};
use sherlock_ui::color::{self, Theme};
use sherlock_ui::{theme, typography};

use crate::app::tests::Fake;
use crate::app::{App, Full, Message, Picture, Quick, Screen, Sheet, Tab, Target};
use crate::focus::{Direction, Focus};
use crate::pad::{Controller, Event as PadEvent, Kind, Press};

/// The fictional games of the captures.
const NAMES: [&str; 14] = [
    "Les Rives d'Ambre",
    "Nébuleuse",
    "Forge du Nord",
    "Cartographe",
    "Héliotrope",
    "Marées Hautes",
    "Le Dernier Phare",
    "Sentinelles",
    "Jardins Suspendus",
    "Orbite Basse",
    "Brume",
    "Petits Engrenages",
    "Archipel",
    "Ville Lanterne",
];

/// The colors of each game's picture: its ground, its two discs.
const HUES: [[[u8; 3]; 3]; 7] = [
    [[0x32, 0x6D, 0x93], [0xF0, 0xC4, 0x8A], [0x0E, 0x1A, 0x2E]],
    [[0x85, 0xC5, 0x95], [0x16, 0x31, 0x4F], [0xF4, 0xEB, 0xE3]],
    [[0xF4, 0xEB, 0xE3], [0x32, 0x6D, 0x93], [0xF6, 0xB5, 0xA6]],
    [[0x1B, 0x3F, 0x63], [0x5B, 0xA3, 0xD0], [0x85, 0xC5, 0x95]],
    [[0xF6, 0xB5, 0xA6], [0x2B, 0x5F, 0x86], [0xF4, 0xEB, 0xE3]],
    [[0x14, 0x23, 0x3B], [0xF0, 0xC4, 0x8A], [0x8F, 0xC1, 0xE8]],
    [[0x5B, 0xA3, 0xD0], [0x0B, 0x12, 0x20], [0xF0, 0xC4, 0x8A]],
];

/// A picture of `width` by `height`: a ground and two discs, with a soft light from the top.
fn art(n: usize, width: u32, height: u32) -> RgbaImage {
    let [ground, a, b] = HUES[n % HUES.len()];
    let (w, h) = (width as f32, height as f32);
    let discs = [
        (w * 0.72, h * 0.30, w.min(h) * 0.42, a),
        (w * 0.30, h * 0.85, w.min(h) * 0.55, b),
    ];
    RgbaImage::from_fn(width, height, |x, y| {
        let (x, y) = (x as f32, y as f32);
        let mut c = ground;
        for (cx, cy, r, color) in discs {
            let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
            if d < r {
                c = color;
            }
        }
        let light = 1.0 - 0.25 * (y / h);
        let shade = |v: u8| (f32::from(v) * light) as u8;
        Rgba([shade(c[0]), shade(c[1]), shade(c[2]), 255])
    })
}

fn handle(picture: RgbaImage) -> crate::picture::Pic {
    crate::picture::Pic::new(picture.width(), picture.height(), picture.into_raw())
}

fn id(n: u32) -> Id {
    games::source::steam::id(n)
}

/// The library of the captures: five games played, one downloading, one queued, the rest to
/// install.
fn library() -> App {
    let now = appearance_config::epoch_now() as u64;
    let games: Vec<Listed> = NAMES
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let n = i as u32 + 1;
            let played = (n <= 5).then(|| now - 86_400 * u64::from(n - 1) - 3_600);
            Listed {
                id: id(n),
                name: (*name).into(),
                installed: n <= 6,
                size: Some(8_000_000_000 + u64::from(n) * 2_350_000_000),
                last_played: played.map(LastPlayed::Seconds),
                playtime: played.map(|_| Played::Minutes(4_300 / u64::from(n))),
                install: Install::Native,
            }
        })
        .collect();
    let downloading = (
        id(7),
        Progress {
            status: Status::Downloading,
            done: 6_100_000_000,
            total: 24_450_000_000,
        },
    );
    let fake = Fake {
        games: games.clone(),
        downloads: vec![downloading.clone()],
    };
    let mut app = App::with_sources(Arc::new(vec![Box::new(fake)]), false);
    app.clock = Some("21:46".into());
    app.dedicated = true;
    app.cards = (Some("AMD"), Some("NVIDIA"));
    app.favorites = vec![id(2), id(4)];
    app.controller = true;
    let mut full = Full {
        games: games.clone(),
        signed_in: true,
        libraries: vec![games::source::Library {
            path: PathBuf::from("/games"),
            label: None,
            space: Some(games::source::Space {
                free: 412_000_000_000,
                total: 1_000_000_000_000,
            }),
        }],
        ..Full::default()
    };
    use games::source::{Details, Runtime, Source};
    for game in games.iter().filter(|g| g.installed) {
        let native = game.id == id(3);
        full.details.insert(
            game.id.clone(),
            Details {
                runtime: if native {
                    Runtime::Native
                } else {
                    Runtime::Compat
                },
                documents_linked: (!native).then_some(true),
            },
        );
    }
    full.capabilities
        .insert("steam".into(), Fake::default().capabilities());
    for (i, game) in games.iter().enumerate() {
        app.pictures
            .insert((game.id.clone(), Picture::Cover), handle(art(i, 300, 450)));
        app.pictures
            .insert((game.id.clone(), Picture::Hero), handle(art(i, 960, 310)));
    }
    let _ = app.update(Message::Loaded(Box::new(full)));
    let _ = app.update(Message::Refreshed(Box::new(Quick {
        downloads: vec![downloading],
        running: None,
        signed_in: true,
    })));
    app.queue.push_back((id(8), PathBuf::from("/games")));
    app.rates.insert(
        id(7),
        crate::app::Rate {
            seen: (std::time::Instant::now(), 6_100_000_000),
            speed: 31_000_000.0,
        },
    );
    backdrops(&mut app);
    app
}

/// The blurred backgrounds, made as the interface makes them: from a picture file.
fn backdrops(app: &mut App) {
    // One folder per call: the captures' tests run side by side.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("games-captures-{}-{call}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    for i in 0..NAMES.len() {
        let path = dir.join(format!("{i}.png"));
        art(i, 960, 310).save(&path).expect("picture");
        if let Some(blurred) = crate::picture::backdrop(&path) {
            app.pictures
                .insert((id(i as u32 + 1), Picture::Backdrop), blurred);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Everything still: the movements over.
fn settle(app: &mut App) {
    app.motion.now += Duration::from_secs(5);
}

fn press(app: &mut App, press: Press) {
    let _ = app.update(Message::Press(press));
}

/// Renders the window at `size` and writes `target/tmp/games-<name>-tiny-skia.png`.
fn capture(app: &App, name: &str, size: (f32, f32)) -> PathBuf {
    write(app.view(), &format!("games-{name}"), size)
}

fn write(view: iced::Element<'_, Message>, name: &str, size: (f32, f32)) -> PathBuf {
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let mut ui = Simulator::with_size(settings, size, view);
    let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&dir).expect("captures folder");
    let written = dir.join(format!("{name}-tiny-skia.png"));
    let _ = std::fs::remove_file(&written);
    assert!(
        snapshot
            .matches_image(dir.join(format!("{name}.png")))
            .expect("writing")
    );
    written
}

const BOARD: (f32, f32) = (1440.0, 900.0);

/// What the Quick Access menu reads, made up.
fn quick_status() -> crate::quick::Status {
    use system_services::network::{Network, Security, Wifi};
    use system_services::power::{Power, Profile};
    let network = |ssid: &str, strength, active, saved| Network {
        ssid: ssid.into(),
        strength,
        security: Security::Psk,
        active,
        saved,
        path: format!("/ap/{ssid}"),
    };
    crate::quick::Status {
        sound: Some(system_services::audio::Sound {
            volume: 65,
            muted: false,
        }),
        brightness: Some(80),
        wifi: Some(Wifi {
            enabled: true,
            hardware_off: false,
            device: Some("/wlan0".into()),
            networks: vec![
                network("Maison", 82, true, true),
                network("Bibliothèque", 51, false, false),
                network("Café du coin", 33, false, false),
            ],
        }),
        bluetooth: Some(true),
        battery: Some(system_services::battery::Battery {
            percent: 72,
            state: system_services::battery::State::Discharging,
            health: None,
            cycles: None,
        }),
        power: Some(Power::new(
            Some(Profile::Performance),
            vec![Profile::Saver, Profile::Balanced, Profile::Performance],
        )),
        limiter: true,
        fps: 60,
        discord: crate::quick::Discord::Absent,
    }
}

/// The Quick Access menu's surface over a game in full screen (a picture drawn here).
fn capture_over_game(app: &App, name: &str, size: (f32, f32)) {
    use iced::widget::{image, stack};
    let game = art(4, 1440, 900);
    let view: iced::Element<'_, Message> = stack![
        image(iced::widget::image::Handle::from_rgba(
            game.width(),
            game.height(),
            game.into_raw()
        ))
        .width(iced::Length::Fill)
        .height(iced::Length::Fill)
        .content_fit(iced::ContentFit::Fill),
        app.quick_view(),
    ]
    .into();
    write(view, &format!("games-{name}"), size);
}

/// Every main screen, dark then light, and the home screen on a small laptop.
#[test]
fn captures_of_the_screens() {
    sherlock_ui::i18n::set_thread_language(Some(sherlock_ui::i18n::Language::French));
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        color::set_active(which);
        let mut app = library();
        app.focus = Focus::at(1, 0);
        press(&mut app, Press::Move(Direction::Left));
        settle(&mut app);
        capture(&app, &format!("home-{theme_name}"), BOARD);

        // Down to the grid's second line: the hero leaves room.
        for _ in 0..2 {
            press(&mut app, Press::Move(Direction::Down));
        }
        press(&mut app, Press::Move(Direction::Right));
        press(&mut app, Press::Move(Direction::Right));
        settle(&mut app);
        assert_eq!(app.focused(), Some(Target::Open(id(9))));
        capture(&app, &format!("grid-{theme_name}"), BOARD);

        let _ = app.update(Message::Activate(Target::Open(id(2))));
        settle(&mut app);
        capture(&app, &format!("page-{theme_name}"), BOARD);
    }
    color::set_active(Theme::Dark);
    let mut app = library();
    let _ = app.update(Message::Activate(Target::Tab(Tab::Recent)));
    press(&mut app, Press::Move(Direction::Down));
    press(&mut app, Press::Move(Direction::Right));
    settle(&mut app);
    capture(&app, "recent-dark", BOARD);

    let _ = app.update(Message::Activate(Target::Tab(Tab::Downloads)));
    press(&mut app, Press::Move(Direction::Down));
    settle(&mut app);
    capture(&app, "downloads-dark", BOARD);

    let _ = app.update(Message::Activate(Target::Open(id(9))));
    settle(&mut app);
    capture(&app, "page-to-install-dark", BOARD);

    let _ = app.update(Message::Activate(Target::Open(id(3))));
    let _ = app.update(Message::Activate(Target::Sheet(Sheet::Uninstall)));
    settle(&mut app);
    assert_eq!(app.screen, Screen::Game(id(3)));
    capture(&app, "uninstall-dark", BOARD);

    // The on-screen keyboard over the library, a search typed.
    let mut app = library();
    let _ = app.update(Message::Activate(Target::Search));
    let _ = app.update(Message::Typed("Ar".into()));
    let _ = app.update(Message::Press(Press::Move(Direction::Right)));
    settle(&mut app);
    capture(&app, "keyboard-dark", BOARD);
    let _ = app.update(Message::Press(Press::Menu));
    settle(&mut app);
    capture(&app, "search-dark", BOARD);

    // « Manettes », a PlayStation controller used last: its marks in the hints.
    let mut app = library();
    for (device, name, kind, battery) in [
        (
            "event7",
            "DualSense Wireless Controller",
            Kind::PlayStation,
            Some(80),
        ),
        ("event9", "Xbox Wireless Controller", Kind::Xbox, None),
        (
            "event11",
            "Nintendo Switch Pro Controller",
            Kind::Nintendo,
            Some(35),
        ),
    ] {
        let pad = Controller {
            device: device.into(),
            name: name.into(),
            kind,
            battery,
            rumble: true,
        };
        let _ = app.update(Message::Pad(PadEvent::Connected(pad)));
    }
    let _ = app.update(Message::Activate(Target::Tab(Tab::Controllers)));
    let _ = app.update(Message::Pad(PadEvent::Press(
        Press::Move(Direction::Down),
        Kind::PlayStation,
    )));
    settle(&mut app);
    capture(&app, "controllers-playstation", BOARD);
    let _ = app.update(Message::Pad(PadEvent::Press(
        Press::Move(Direction::Down),
        Kind::Nintendo,
    )));
    settle(&mut app);
    capture(&app, "controllers-nintendo", BOARD);

    // Uninstalling, held halfway.
    let mut app = library();
    let _ = app.update(Message::Activate(Target::Open(id(3))));
    let _ = app.update(Message::Activate(Target::Sheet(Sheet::Uninstall)));
    let _ = app.update(Message::Press(Press::Select));
    let since = app.hold.expect("held");
    app.motion.now = since + sherlock_ui::games::HOLD / 2;
    capture(&app, "uninstall-held", BOARD);

    // The Quick Access menu over a game, then the keyboard of a Wi-Fi password.
    let mut app = library();
    let _ = app.update(Message::Pad(PadEvent::Connected(Controller {
        device: "event7".into(),
        name: "Xbox Wireless Controller".into(),
        kind: Kind::Xbox,
        battery: None,
        rumble: true,
    })));
    app.quick.running = Some(id(1));
    let _ = app.update(Message::Press(Press::Home));
    let _ = app.update(Message::QuickRead(Box::new(quick_status())));
    let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    settle(&mut app);
    capture_over_game(&app, "quick-access", BOARD);
    // The Wi-Fi's networks, then a password.
    let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    let _ = app.update(Message::Press(Press::Select));
    let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    capture_over_game(&app, "quick-access-networks", BOARD);
    let _ = app.update(Message::Press(Press::Select));
    let _ = app.update(Message::Typed("motdepasse".into()));
    capture_over_game(&app, "quick-access-password", BOARD);

    // Sherlock asked on a game: his steps, what he found, the fixes.
    let mut app = library();
    let _ = app.update(Message::Activate(Target::Open(id(2))));
    let _ = app.update(Message::Activate(Target::Sherlock(id(2))));
    {
        use games::compat::{Cause, Confidence, Diagnosis, Fix, Kind as Why, Preset, Verdict};
        let found = Diagnosis {
            causes: vec![
                Cause {
                    kind: Why::VcRuntime,
                    evidence: vec![
                        "err:module:import_dll Library MSVCP140.dll (needed by Game.exe) not found"
                            .into(),
                    ],
                    confidence: Confidence::High,
                },
                Cause {
                    kind: Why::Dxvk,
                    evidence: vec!["err:   DXVK: No adapters found".into()],
                    confidence: Confidence::Medium,
                },
            ],
            steps: vec![
                Fix::Redistributable("vcrun2022"),
                Fix::LaunchOptions(Preset::Wined3d),
                Fix::SwitchTool("proton_experimental".into()),
                Fix::RepairPrefix,
            ],
            verdict: Verdict::Fixable,
        };
        let _ = app.update(Message::Diagnosed(id(2), Box::new(found)));
    }
    settle(&mut app);
    capture(&app, "sherlock-fixes", BOARD);
    // Halfway through his steps.
    let mut app = library();
    let _ = app.update(Message::Activate(Target::Open(id(2))));
    let _ = app.update(Message::Activate(Target::Sherlock(id(2))));
    if let Some((_, _, since)) = &app.diagnosis {
        app.motion.now = *since + sherlock_ui::games::STEP_EVERY * 2;
    }
    capture(&app, "sherlock-looking", BOARD);

    // The launchers as they are, after the library.
    let mut app = library();
    // Two lines of games, so that the launchers show without the scroll (the simulator does
    // not run the interface's scroll).
    app.full.games.truncate(8);
    for _ in 0..4 {
        press(&mut app, Press::Move(Direction::Down));
    }
    settle(&mut app);
    capture(&app, "launchers-dark", BOARD);

    let mut small = crate::app::tests::app();
    small.screen_size = iced::Size::new(1280.0, 720.0);
    let mut app = library();
    app.screen_size = small.screen_size;
    settle(&mut app);
    capture(&app, "home-1280x720", (1280.0, 720.0));
    small.loaded = false;
    capture(&small, "loading-1280x720", (1280.0, 720.0));
    sherlock_ui::i18n::set_thread_language(None);
}

/// The onboarding of the game mode (lot J-34), every screen in both themes, at 1080p (laid out
/// as the interface lays it out there: 1600 by 900 at a scale of 1.2) and at 1280 by 720.
#[test]
fn captures_of_the_onboarding() {
    use crate::onboarding::{Choice, Onboarding, Presence, Service, Step};
    sherlock_ui::i18n::set_thread_language(Some(sherlock_ui::i18n::Language::French));
    let sizes = [
        ("1080p", (1920.0, 1080.0), (1600.0, 900.0)),
        ("720p", (1280.0, 720.0), (1280.0, 720.0)),
    ];
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        color::set_active(which);
        for (size_name, screen, laid) in sizes {
            let shot = |app: &mut App, screen_name: &str| {
                settle(app);
                capture(
                    app,
                    &format!("onboarding-{screen_name}-{theme_name}-{size_name}"),
                    laid,
                );
            };
            let mut app = library();
            app.screen_size = iced::Size::new(screen.0, screen.1);
            app.full.libraries.push(games::source::Library {
                path: PathBuf::from("/run/media/jeux"),
                label: Some("Disque de jeux".into()),
                space: Some(games::source::Space {
                    free: 1_650_000_000_000,
                    total: 2_000_000_000_000,
                }),
            });
            app.onboarding = Some(Onboarding::first(None));
            app.focus = Focus::at(0, 0);
            app.notice = None;
            let _ = app.update(Message::Probed(vec![
                (Service::Steam, Presence::SignedOut),
                (Service::Discord, Presence::Absent),
            ]));
            shot(&mut app, "welcome");

            let _ = app.update(Message::Activate(Target::Onboard(Choice::Next)));
            assert_eq!(app.focused(), Some(Target::Connect(Service::Steam)));
            shot(&mut app, "accounts");

            // Steam's own sign-in window, framed (no window in the simulator: the place left).
            app.connecting = Some((Service::Steam, std::time::Instant::now()));
            app.focus = Focus::at(0, 0);
            shot(&mut app, "connect-steam");
            let _ = app.update(Message::Probed(vec![
                (Service::Steam, Presence::SignedIn),
                (Service::Discord, Presence::Open),
            ]));
            assert!(app.connecting.is_none(), "signed in: the frame ends");
            settle(&mut app);
            let now = app.motion.now;
            app.connected = Some((Service::Steam, now - Duration::from_millis(400)));
            capture(
                &app,
                &format!("onboarding-accounts-connected-{theme_name}-{size_name}"),
                laid,
            );
            app.connected = None;
            app.notice = None;

            app.connecting = Some((Service::Discord, std::time::Instant::now()));
            app.focus = Focus::at(0, 0);
            shot(&mut app, "connect-discord");
            let _ = app.update(Message::Activate(Target::ConnectDone));
            assert!(app.connecting.is_none());

            // « Ta manette »: a PlayStation controller, three buttons tried.
            let _ = app.update(Message::Pad(PadEvent::Connected(Controller {
                device: "event7".into(),
                name: "DualSense Wireless Controller".into(),
                kind: Kind::PlayStation,
                battery: Some(80),
                rumble: true,
            })));
            let _ = app.update(Message::Activate(Target::Onboard(Choice::Next)));
            assert_eq!(
                app.onboarding.as_ref().map(|o| o.step),
                Some(Step::Controller)
            );
            for press in [Press::Select, Press::Back, Press::Next] {
                let _ = app.update(Message::Pad(PadEvent::Press(press, Kind::PlayStation)));
            }
            assert_eq!(
                app.onboarding.as_ref().map(|o| o.step),
                Some(Step::Controller),
                "B tried does not leave the step"
            );
            shot(&mut app, "controller");

            let _ = app.update(Message::Activate(Target::Onboard(Choice::Next)));
            let _ = app.update(Message::Activate(Target::Place(1)));
            shot(&mut app, "library");

            let _ = app.update(Message::Activate(Target::Onboard(Choice::Next)));
            assert_eq!(app.saved.library, Some(PathBuf::from("/run/media/jeux")));
            shot(&mut app, "ready");
        }
    }
    color::set_active(Theme::Dark);
    sherlock_ui::i18n::set_thread_language(None);
}
