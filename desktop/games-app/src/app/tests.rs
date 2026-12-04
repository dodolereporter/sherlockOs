use super::*;
use games::steam::Manifest;

fn game(appid: u32, name: &str, last_played: u64, manifest: Option<Manifest>) -> Game {
    Game {
        appid,
        name: name.into(),
        manifest,
        installdir: Some(name.into()),
        size: Some(1_000),
        last_played,
        playtime_minutes: 0,
    }
}

fn manifest(appid: u32, state: u32) -> Manifest {
    Manifest {
        appid,
        name: String::new(),
        installdir: "x".into(),
        library: PathBuf::from("/games"),
        state,
        size_on_disk: 0,
        bytes_to_download: 100,
        bytes_downloaded: 25,
        bytes_to_stage: 0,
        bytes_staged: 0,
        last_played: 0,
    }
}

/// An interface on a library of 8 games: two installed and played, one downloading.
fn app() -> App {
    let (mut app, _) = App::new(false);
    app.steam = None;
    app.client = None;
    app.screen = Screen::Home(Section::Library);
    app.full.games = (1..=8)
        .map(|i| {
            let installed = (i <= 2).then(|| manifest(i, 4));
            let downloading = (i == 3).then(|| manifest(i, 1026 | 256));
            game(
                i,
                &format!("Jeu {i}"),
                if i <= 2 { 100 - u64::from(i) } else { 0 },
                installed.or(downloading),
            )
        })
        .collect();
    app.focus = Focus::at(1, 0);
    app
}

#[test]
fn lays_the_home_out_in_rows() {
    let app = app();
    let targets = app.targets();
    assert_eq!(targets[0].len(), 4, "the way back and the three sections");
    assert_eq!(targets[1], [Target::Play(1), Target::Open(1)]);
    assert_eq!(targets[2].len(), 6);
    assert_eq!(targets[3].len(), 2);
    assert_eq!(app.focused(), Some(Target::Play(1)));
}

#[test]
fn the_controller_walks_the_grid_and_opens_a_game() {
    let mut app = app();
    let _ = app.update(Message::Press(Press::Move(Direction::Down)));
    assert_eq!(app.focused(), Some(Target::Open(1)));
    let _ = app.update(Message::Press(Press::Move(Direction::Right)));
    let _ = app.update(Message::Press(Press::Move(Direction::Right)));
    assert_eq!(app.focused(), Some(Target::Open(3)));
    let _ = app.update(Message::Press(Press::Select));
    assert_eq!(app.screen, Screen::Game(3));
    // A download: pause and cancel.
    assert_eq!(app.targets()[1], [Target::Pause, Target::CancelDownload(3)]);
    let _ = app.update(Message::Press(Press::Back));
    assert_eq!(app.screen, Screen::Home(Section::Library));
    assert_eq!(
        app.focused(),
        Some(Target::Open(3)),
        "the focus comes back where it was"
    );
}

#[test]
fn a_game_not_installed_opens_the_install_sheet() {
    let mut app = app();
    let _ = app.update(Message::Activate(Target::Open(5)));
    assert_eq!(app.targets()[1], [Target::Sheet(Sheet::Install)]);
    let _ = app.update(Message::Press(Press::Select));
    assert_eq!(app.sheet, Some(Sheet::Install));
    let _ = app.update(Message::Press(Press::Back));
    assert_eq!(app.sheet, None);
    assert_eq!(app.screen, Screen::Game(5));
}

#[test]
fn an_installed_game_offers_everything() {
    let mut app = app();
    let _ = app.update(Message::Activate(Target::Open(1)));
    let targets = app.targets();
    assert_eq!(targets[1], [Target::Play(1)]);
    assert_eq!(targets[2].len(), 5);
    let _ = app.update(Message::Activate(Target::Sheet(Sheet::Uninstall)));
    assert_eq!(app.targets(), [vec![Target::Confirm], vec![Target::Back]]);
}

#[test]
fn sections_follow_the_shoulders() {
    let mut app = app();
    let _ = app.update(Message::Press(Press::Next));
    assert_eq!(app.screen, Screen::Home(Section::Recent));
    assert_eq!(app.shown(Section::Recent).len(), 2);
    let _ = app.update(Message::Press(Press::Next));
    assert_eq!(app.screen, Screen::Home(Section::Downloads));
    assert_eq!(app.shown(Section::Downloads).len(), 1);
    let _ = app.update(Message::Press(Press::Next));
    assert_eq!(app.screen, Screen::Home(Section::Downloads));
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
    let mut quick = Quick {
        manifests: vec![manifest(3, 1026 | 256)],
        signed_in: true,
        ..Quick::default()
    };
    let _ = app.refreshed(quick.clone());
    app.rates.get_mut(&3).unwrap().seen.0 -= Duration::from_secs(2);
    quick.manifests[0].bytes_downloaded = 45;
    let _ = app.refreshed(quick);
    let (speed, left) = app.rate(3).unwrap();
    assert!((speed - 10.0).abs() < 0.5, "{speed}");
    assert_eq!(left, Some(5));
}
