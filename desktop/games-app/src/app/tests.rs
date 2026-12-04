use super::*;
use games::source::{Capabilities, Error, Install, LastPlayed, Launch, Listed, Played};

/// A source of games of its own: what a test gives it, nothing read from the machine.
#[derive(Debug, Default)]
pub struct Fake {
    pub games: Vec<Listed>,
    pub downloads: Vec<(Id, Progress)>,
}

impl Source for Fake {
    fn key(&self) -> &'static str {
        "steam"
    }

    fn name(&self) -> &'static str {
        "Steam"
    }

    fn launcher(&self) -> Option<Launch> {
        Some(Launch {
            program: "/bin/true".into(),
            args: Vec::new(),
        })
    }

    fn install(&self) -> Install {
        Install::Native
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            owned: true,
            install: true,
            uninstall: true,
            relocate: true,
            verify: true,
            pause: true,
            compat_tools: true,
            repair_prefix: true,
            launch: true,
            logs: true,
        }
    }

    fn games(&self) -> Vec<Listed> {
        self.games.clone()
    }

    fn downloads(&self) -> Vec<(Id, Progress)> {
        self.downloads.clone()
    }

    fn launch(&self, _id: &Id) -> Result<Launch, Error> {
        Err(Error::Missing("launcher"))
    }
}

pub fn id(n: u32) -> Id {
    games::source::steam::id(n)
}

pub fn listed(n: u32, name: &str, installed: bool, last_played: u64) -> Listed {
    Listed {
        id: id(n),
        name: name.into(),
        installed,
        size: Some(12_400_000_000),
        last_played: (last_played > 0).then_some(LastPlayed::Seconds(last_played)),
        playtime: (last_played > 0).then_some(Played::Minutes(600 + u64::from(n))),
        install: Install::Native,
    }
}

/// An interface on a library of 12 games: four installed and played, one downloading, the
/// rest owned only.
pub fn app() -> App {
    let games: Vec<Listed> = (1..=12)
        .map(|i| {
            listed(
                i,
                &format!("Jeu {i}"),
                i <= 4,
                if i <= 4 {
                    1_795_000_000 - u64::from(i)
                } else {
                    0
                },
            )
        })
        .collect();
    let downloading = (
        id(5),
        Progress {
            status: Status::Downloading,
            done: 25,
            total: 100,
        },
    );
    let fake = Fake {
        games: games.clone(),
        downloads: vec![downloading.clone()],
    };
    let mut app = App::with_sources(Arc::new(vec![Box::new(fake)]), false);
    let mut full = Full {
        games,
        signed_in: true,
        ..Full::default()
    };
    full.capabilities
        .insert("steam".into(), Fake::default().capabilities());
    let _ = app.loaded(full);
    app.quick = Quick {
        downloads: vec![downloading],
        running: None,
        signed_in: true,
    };
    app.focus = Focus::at(1, 0);
    app
}

#[test]
fn lays_the_home_out_as_the_board() {
    let app = app();
    let targets = app.targets();
    assert_eq!(
        targets[0].len(),
        8,
        "the way back, the five tabs, the search, « Comptes et services »"
    );
    assert_eq!(targets[1], [Target::Play(id(1)), Target::Open(id(1))]);
    assert_eq!(app.grid_start(), 2);
    assert_eq!(targets[2].len(), look::COLUMNS);
    assert_eq!(targets[3].len(), 12 - look::COLUMNS);
    assert_eq!(app.focused(), Some(Target::Play(id(1))));
}

#[test]
fn the_controller_walks_the_shelves_and_opens_a_game() {
    let mut app = app();
    let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    assert_eq!(app.focused(), Some(Target::Open(id(1))));
    for _ in 0..4 {
        let _ = app.update(Message::Press(Press::Move(Direction::Right)));
    }
    assert_eq!(app.focused(), Some(Target::Open(id(5))));
    let _ = app.update(Message::Press(Press::Select));
    assert_eq!(app.screen, Screen::Game(id(5)));
    // A download: pause and cancel.
    assert_eq!(
        app.targets()[1],
        [Target::Pause, Target::CancelDownload(id(5))]
    );
    let _ = app.update(Message::Press(Press::Back));
    assert_eq!(app.screen, Screen::Tab(Tab::Library));
    assert_eq!(
        app.focused(),
        Some(Target::Open(id(5))),
        "the focus comes back where it was"
    );
}

#[test]
fn a_game_not_installed_opens_the_install_sheet() {
    let mut app = app();
    let _ = app.update(Message::Activate(Target::Open(id(9))));
    assert_eq!(app.targets()[1], [Target::Sheet(Sheet::Install)]);
    let _ = app.update(Message::Press(Press::Select));
    assert_eq!(app.sheet, Some(Sheet::Install));
    let _ = app.update(Message::Press(Press::Back));
    assert_eq!(app.sheet, None);
    assert_eq!(app.screen, Screen::Game(id(9)));
}

#[test]
fn an_installed_game_offers_what_its_source_can_do() {
    let mut app = app();
    let _ = app.update(Message::Activate(Target::Open(id(1))));
    let targets = app.targets();
    assert_eq!(targets[1], [Target::Play(id(1))]);
    // « Favoris », then what the source does (one library: nowhere to move it), Sherlock.
    assert_eq!(targets[2].len(), 6);
    assert_eq!(targets[2][5], Target::Sherlock(id(1)));
    let _ = app.update(Message::Activate(Target::Sheet(Sheet::Uninstall)));
    assert_eq!(app.targets(), [vec![Target::Confirm], vec![Target::Back]]);
    // A source that only launches offers only « Jouer ».
    app.full.capabilities.insert(
        "steam".into(),
        Capabilities {
            launch: true,
            ..Capabilities::default()
        },
    );
    let _ = app.update(Message::Press(Press::Back));
    assert_eq!(app.targets()[1], [Target::Play(id(1))]);
    assert_eq!(app.targets()[2], [Target::Favorite(id(1))]);
}

#[test]
fn tabs_follow_the_shoulders() {
    let mut app = app();
    let _ = app.update(Message::Press(Press::Next));
    assert_eq!(app.screen, Screen::Tab(Tab::Recent));
    assert_eq!(app.targets()[1].len(), 4, "the four games played");
    let _ = app.update(Message::Press(Press::Next));
    assert_eq!(app.screen, Screen::Tab(Tab::Favorites));
    assert_eq!(app.targets().len(), 1, "no favorite yet");
    let _ = app.update(Message::Press(Press::Next));
    assert_eq!(app.screen, Screen::Tab(Tab::Controllers));
    assert_eq!(app.targets().len(), 1, "no controller yet");
    let _ = app.update(Message::Press(Press::Next));
    assert_eq!(app.screen, Screen::Tab(Tab::Downloads));
    assert_eq!(
        app.targets()[1..],
        [
            vec![Target::Pause],
            vec![Target::Open(id(5)), Target::CancelDownload(id(5))]
        ]
    );
    let _ = app.update(Message::Press(Press::Next));
    assert_eq!(app.screen, Screen::Tab(Tab::Downloads));
    let _ = app.update(Message::Press(Press::Previous));
    assert_eq!(app.screen, Screen::Tab(Tab::Controllers));
}

#[test]
fn a_favorite_is_kept_and_shown_in_its_tab() {
    let mut app = app();
    let _ = app.update(Message::Activate(Target::Open(id(2))));
    assert_eq!(app.targets()[2][0], Target::Favorite(id(2)));
    let _ = app.update(Message::Activate(Target::Favorite(id(2))));
    assert_eq!(app.favorites, [id(2)]);
    let _ = app.update(Message::Activate(Target::Back));
    let _ = app.update(Message::Activate(Target::Tab(Tab::Favorites)));
    assert_eq!(app.targets()[1], [Target::Open(id(2))]);
}

#[test]
fn a_shelf_keeps_the_focus_in_view() {
    assert_eq!(first_shown(0, 20, 8), 0);
    assert_eq!(first_shown(6, 20, 8), 0);
    assert_eq!(first_shown(7, 20, 8), 1);
    assert_eq!(first_shown(19, 20, 8), 12);
    assert_eq!(first_shown(3, 4, 8), 0);
}

#[test]
fn the_background_follows_the_focused_game() {
    let mut app = app();
    let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    assert_eq!(app.motion.backdrop.as_deref(), Some("steam:1"));
    let _ = app.update(Message::Press(Press::Move(Direction::Right)));
    assert_eq!(app.motion.backdrop.as_deref(), Some("steam:2"));
    assert_eq!(app.motion.previous.as_deref(), Some("steam:1"));
}

#[test]
fn steam_s_copy_of_a_press_is_left_out() {
    let mut app = app();
    let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    let _ = app.update(Message::Key(Press::Move(Direction::Down)));
    assert_eq!(app.focus.row, 2, "one move, not two");
    std::thread::sleep(ECHO);
    let _ = app.update(Message::Key(Press::Move(Direction::Down)));
    assert_eq!(app.focus.row, 3);
}

#[test]
fn measures_the_speed_of_a_download() {
    let mut app = app();
    let progress = |done| Progress {
        status: Status::Downloading,
        done,
        total: 100,
    };
    let mut quick = Quick {
        downloads: vec![(id(5), progress(25))],
        signed_in: true,
        ..Quick::default()
    };
    let _ = app.refreshed(quick.clone());
    app.rates.get_mut(&id(5)).unwrap().seen.0 -= Duration::from_secs(2);
    quick.downloads[0].1 = progress(45);
    let _ = app.refreshed(quick);
    let (speed, left) = app.rate(&id(5)).unwrap();
    assert!((speed - 10.0).abs() < 0.5, "{speed}");
    assert_eq!(left, Some(5));
}

#[test]
fn grows_with_the_screen_never_below_the_board() {
    let mut app = app();
    app.screen_size = Size::new(1920.0, 1080.0);
    assert!((app.scale_factor() - 1.2).abs() < 1e-3);
    assert!((app.logical().height - 900.0).abs() < 1.0);
    app.screen_size = Size::new(1366.0, 768.0);
    assert_eq!(app.scale_factor(), 1.0);
    app.screen_size = Size::new(3840.0, 2160.0);
    assert_eq!(app.scale_factor(), look::MAX_SCALE);
}

#[test]
fn a_destructive_confirmation_is_held_not_pressed() {
    let mut app = app();
    let _ = app.update(Message::Activate(Target::Open(id(1))));
    let _ = app.update(Message::Activate(Target::Sheet(Sheet::Uninstall)));
    assert!(app.holding_needed());
    // Pressed and let go at once: nothing.
    let _ = app.update(Message::Press(Press::Select));
    assert!(app.hold.is_some());
    let _ = app.update(Message::Released(Press::Select));
    assert!(app.hold.is_none());
    assert_eq!(app.sheet, Some(Sheet::Uninstall));
    // Held long enough: done.
    let _ = app.update(Message::Press(Press::Select));
    let since = app.hold.unwrap();
    let _ = app.update(Message::Frame(since + look::HOLD / 2));
    assert!((app.held() - 0.5).abs() < 0.01);
    assert_eq!(app.sheet, Some(Sheet::Uninstall));
    let _ = app.update(Message::Frame(since + look::HOLD));
    assert!(app.hold.is_none());
    assert_eq!(app.sheet, None, "uninstalling");
    assert!(app.busy.is_some());
}

#[test]
fn the_keyboard_searches_the_library() {
    let mut app = app();
    let _ = app.update(Message::Activate(Target::Search));
    assert!(app.keyboard.is_some());
    assert_eq!(app.targets().len(), crate::osk::LAYOUT.len());
    // « z », « e » on the second row, then a physical keyboard's « u ».
    let _ = app.update(Message::Activate(Target::Key(1, 1)));
    let _ = app.update(Message::Typed("u".into()));
    assert_eq!(app.keyboard.as_ref().unwrap().text, "zu");
    let _ = app.update(Message::Press(Press::Options));
    assert_eq!(app.keyboard.as_ref().unwrap().text, "z", "X erases");
    let _ = app.update(Message::Typed("Jeu 1".into()));
    let _ = app.update(Message::Press(Press::Menu));
    assert!(app.keyboard.is_none());
    assert_eq!(app.search, "zJeu 1");
    assert!(app.grid(Tab::Library).is_empty());
    let _ = app.update(Message::Activate(Target::Search));
    for _ in 0..6 {
        let _ = app.update(Message::Press(Press::Erase));
    }
    let _ = app.update(Message::Typed("jeu 1".into()));
    let _ = app.update(Message::Press(Press::Back));
    let names: Vec<&str> = app
        .grid(Tab::Library)
        .iter()
        .map(|g| g.name.as_str())
        .collect();
    assert_eq!(names, ["Jeu 1", "Jeu 10", "Jeu 11", "Jeu 12"]);
    assert_eq!(app.focused(), Some(Target::Open(id(1))));
}

#[test]
fn the_controller_used_last_names_the_buttons() {
    let mut app = app();
    let pad = crate::pad::Controller {
        device: "event7".into(),
        name: "DualSense Wireless Controller".into(),
        kind: crate::pad::Kind::PlayStation,
        battery: Some(80),
        rumble: true,
    };
    let _ = app.update(Message::Pad(crate::pad::Event::Connected(pad)));
    assert_eq!(app.kind, crate::pad::Kind::PlayStation);
    assert!(app.controller);
    let _ = app.update(Message::Pad(crate::pad::Event::Press(
        Press::Next,
        crate::pad::Kind::Xbox,
    )));
    assert_eq!(app.kind, crate::pad::Kind::Xbox);
    assert_eq!(app.screen, Screen::Tab(Tab::Recent));
    let _ = app.update(Message::Activate(Target::Tab(Tab::Controllers)));
    assert_eq!(app.targets()[1], [Target::Rumble("event7".into())]);
    let _ = app.update(Message::Pad(crate::pad::Event::Gone("event7".into())));
    assert!(!app.controller && app.controllers.is_empty());
    assert_eq!(app.targets().len(), 1);
}

#[test]
fn the_guide_button_opens_the_quick_access_menu_over_everything() {
    let mut app = app();
    let _ = app.update(Message::Press(Press::Home));
    assert!(app.menu.is_some());
    let status = crate::quick::Status {
        sound: Some(system_services::audio::Sound {
            volume: 50,
            muted: false,
        }),
        ..crate::quick::Status::default()
    };
    let _ = app.update(Message::QuickRead(Box::new(status)));
    // The menu takes the presses: down to the tools, not the library's grid.
    let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    assert_eq!(app.focus, Focus::at(1, 0), "the page's focus does not move");
    let menu = app.menu.as_ref().unwrap();
    assert_eq!(menu.focused(false), Some(crate::quick::Item::Fps));
    // No game runs: no « Quitter le jeu ».
    assert_eq!(
        menu.rows(app.quick_running()).last().unwrap(),
        &[crate::quick::Item::Desktop]
    );
    let _ = app.update(Message::Press(Press::Back));
    assert!(app.menu.is_none(), "B closes it");
    let _ = app.update(Message::Service(launcher::service::Request::Toggle));
    assert!(app.menu.is_some(), "Super + G");
    let _ = app.update(Message::Press(Press::Home));
    assert!(app.menu.is_none());
}

#[test]
fn quitting_the_game_is_held() {
    let mut app = app();
    app.quick.running = Some(id(1));
    let _ = app.update(Message::Press(Press::Home));
    let _ = app.update(Message::QuickRead(Box::default()));
    let rows = app.menu.as_ref().unwrap().rows(true).len();
    for _ in 0..rows {
        let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    }
    let _ = app.update(Message::Press(Press::Move(Direction::Right)));
    assert!(app.holding_needed());
    let _ = app.update(Message::Press(Press::Select));
    let since = app.hold.expect("held");
    let _ = app.update(Message::Released(Press::Select));
    assert!(app.menu.is_some(), "let go too early");
    let _ = app.update(Message::Press(Press::Select));
    let since = app.hold.unwrap_or(since);
    let _ = app.update(Message::Frame(since + look::HOLD));
    assert!(app.menu.is_none(), "closed, the game told to end");
    assert!(app.busy.is_some());
}

#[test]
fn y_asks_sherlock_and_his_fixes_are_chosen() {
    use games::compat::{AntiCheat, Cause, Confidence, Diagnosis, Fix, Kind as Why, Verdict};
    let mut app = app();
    app.focus = Focus::at(2, 1);
    assert_eq!(app.focused(), Some(Target::Open(id(2))));
    let _ = app.update(Message::Press(Press::Sherlock));
    assert_eq!(app.screen, Screen::Game(id(2)));
    assert_eq!(app.sheet, Some(Sheet::Sherlock));
    assert_eq!(
        app.targets(),
        [vec![Target::Back]],
        "nothing to choose while he looks"
    );
    let found = Diagnosis {
        causes: vec![Cause {
            kind: Why::VcRuntime,
            evidence: vec!["err:module:import_dll Library MSVCP140.dll not found".into()],
            confidence: Confidence::High,
        }],
        steps: vec![Fix::Redistributable("vcrun2022"), Fix::RepairPrefix],
        verdict: Verdict::Fixable,
    };
    let _ = app.update(Message::Diagnosed(id(2), Box::new(found)));
    assert_eq!(
        app.targets(),
        [
            vec![Target::Fix(0)],
            vec![Target::Fix(1)],
            vec![Target::Back]
        ]
    );
    assert!(!app.holding_needed());
    let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    assert!(app.holding_needed(), "the prefix made again is held");
    // An anti-cheat that refuses Linux: nothing to choose.
    let _ = app.update(Message::Press(Press::Sherlock));
    let blocked = Diagnosis {
        causes: vec![Cause {
            kind: Why::AntiCheatBlocked(AntiCheat::Vanguard),
            evidence: Vec::new(),
            confidence: Confidence::High,
        }],
        steps: Vec::new(),
        verdict: Verdict::Blocked {
            why: AntiCheat::Vanguard,
        },
    };
    let _ = app.update(Message::Diagnosed(id(2), Box::new(blocked)));
    assert_eq!(app.targets(), [vec![Target::Back]]);
}

#[test]
fn ready_to_play_warns_before_the_launch() {
    let mut app = app();
    app.cards = (Some("AMD"), Some("NVIDIA"));
    app.dedicated = false;
    let _ = app.update(Message::Activate(Target::Play(id(1))));
    assert_eq!(app.warnings, [Warning::Driver]);
    assert_eq!(app.sheet, Some(Sheet::Ready));
    assert_eq!(app.targets()[0], [Target::PlayAnyway(id(1))]);
    let _ = app.update(Message::Activate(Target::PlayAnyway(id(1))));
    assert_eq!(app.sheet, None);
    assert!(app.starting.is_some(), "started anyway");
    // Nothing found: the game starts at once.
    app.dedicated = true;
    app.starting = None;
    let _ = app.update(Message::Activate(Target::Play(id(1))));
    assert!(app.warnings.is_empty() && app.sheet.is_none() && app.starting.is_some());
}

#[test]
fn the_launchers_stay_reachable_after_the_library() {
    let mut app = app();
    let rows = app.targets();
    assert_eq!(rows.last().unwrap(), &[Target::Launcher("steam")]);
    assert_eq!(app.launchers(), [("steam", "Steam")]);
    // The fake source opens no game page of its own: no « Ouvrir dans ».
    let _ = app.update(Message::Activate(Target::Open(id(1))));
    assert!(
        !app.targets()[2]
            .iter()
            .any(|t| matches!(t, Target::OpenIn(_)))
    );
}

#[test]
fn the_onboarding_goes_step_by_step_and_frames_a_sign_in() {
    use crate::onboarding::{Choice, Onboarding, Presence, Service, Step};
    let mut app = app();
    app.onboarding = Some(Onboarding::first(None));
    app.focus = Focus::at(0, 0);
    let _ = app.update(Message::Probed(vec![
        (Service::Steam, Presence::SignedOut),
        (Service::Discord, Presence::Installed),
    ]));
    let step = |app: &App| app.onboarding.as_ref().map(|o| o.step);
    assert_eq!(app.focused(), Some(Target::Onboard(Choice::Next)));
    let _ = app.update(Message::Press(Press::Select));
    assert_eq!(step(&app), Some(Step::Accounts));
    assert_eq!(
        app.targets(),
        [
            vec![Target::Connect(Service::Steam)],
            vec![Target::Connect(Service::Discord)],
            vec![
                Target::Onboard(Choice::Next),
                Target::Onboard(Choice::Later)
            ],
        ]
    );
    // Steam's own window over our frame: only « Annuler » there, B cancels.
    app.connecting = Some((Service::Steam, Instant::now()));
    assert_eq!(app.targets(), [vec![Target::Back]]);
    let _ = app.update(Message::Press(Press::Back));
    assert!(app.connecting.is_none());
    assert_eq!(step(&app), Some(Step::Accounts), "cancelled, not gone back");
    // Signed in under it: the frame ends, the card glows, Steam has no button left.
    app.connecting = Some((Service::Steam, Instant::now()));
    let _ = app.update(Message::Probed(vec![
        (Service::Steam, Presence::SignedIn),
        (Service::Discord, Presence::Installed),
    ]));
    assert!(app.connecting.is_none());
    app.motion.now = Instant::now();
    assert!(app.glow(Service::Steam) > 0.0);
    assert_eq!(app.targets()[0], [Target::Connect(Service::Discord)]);
    // Discord's frame ends with « Terminé ».
    app.connecting = Some((Service::Discord, Instant::now()));
    assert_eq!(app.targets(), [vec![Target::ConnectDone]]);
    let _ = app.update(Message::Activate(Target::ConnectDone));
    assert!(app.connecting.is_none());
    // « Plus tard » on each step, then « Aller à la bibliothèque ».
    for next in [Step::Controller, Step::Library, Step::Ready] {
        let _ = app.update(Message::Activate(Target::Onboard(Choice::Later)));
        assert_eq!(step(&app), Some(next));
    }
    let _ = app.update(Message::Activate(Target::Onboard(Choice::Next)));
    assert!(app.onboarding.is_none());
    assert!(app.saved.done);
    assert_eq!(app.screen, Screen::Tab(Tab::Library));
    // Again from the header, from « Tes comptes »; B leaves it there.
    let _ = app.update(Message::Activate(Target::Accounts));
    assert_eq!(step(&app), Some(Step::Accounts));
    let _ = app.update(Message::Press(Press::Back));
    assert!(app.onboarding.is_none());
}
