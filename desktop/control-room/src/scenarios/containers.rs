//! « Conteneurs » (lot D-26s) against a fake Docker: a Unix socket of the test that answers the
//! Engine API's requests as Docker does (`/version`, `/containers/json`, `/system/df`, a start
//! and a stop) and logs them. Docker missing, stopped and closed to the user are said apart.
//! Captures: `containers-<size>-<theme>`, `containers-en-wide-light`,
//! `containers-absent-wide-dark`.

use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::net::UnixListener;

use super::*;
use crate::containers::{self, Engine, Msg, Paths, State};

const SHOP_DB: &str = "5a1e";
const FRONT: &str = "f00d";

/// A container id of the fake: its four letters, then zeros up to Docker's 64 digits.
fn id(start: &str) -> String {
    format!("{start:0<64}")
}

/// A fake Docker on `socket`: each request answered, its line logged in `log`.
fn fake_docker(socket: &Path, log: Arc<Mutex<Vec<String>>>) {
    let listener = UnixListener::bind(socket).expect("socket");
    let list = format!(
        r#"[{{"Id":"{}","Names":["/shop-db-1"],"Image":"postgres:16","State":"exited",
            "Labels":{{"com.docker.compose.project":"shop"}}}},
           {{"Id":"{}","Names":["/front-next"],"Image":"node:22-alpine","State":"running",
            "Labels":{{"com.docker.compose.project":"shop"}}}},
           {{"Id":"{}","Names":["/sandbox-notes"],"Image":"debian:trixie","State":"paused"}}]"#,
        id(SHOP_DB),
        id(FRONT),
        id("cafe")
    );
    let df = r#"{"LayersSize":4200000000,"Containers":[{"SizeRw":120000000}],
        "Volumes":[{"UsageData":{"Size":860000000}}],"BuildCache":[{"Size":310000000}]}"#;
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { return };
            let mut reader = BufReader::new(&stream);
            let mut request = String::new();
            let _ = reader.read_line(&mut request);
            // The headers, up to the blank line.
            let mut header = String::new();
            while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                header.clear();
            }
            let line = request.trim().to_owned();
            log.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(line.clone());
            let body = match line.split(' ').nth(1).unwrap_or("") {
                "/v1.41/version" => r#"{"Version":"29.1.0"}"#.to_owned(),
                "/v1.41/containers/json?all=1" => list.clone(),
                "/v1.41/system/df" => df.to_owned(),
                _ => String::new(),
            };
            let answer = match body.is_empty() {
                true => String::from("HTTP/1.1 204 No Content\r\n\r\n"),
                // Docker answers its lists in chunks.
                false => format!(
                    "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n",
                    body.len()
                ),
            };
            let _ = (&stream).write_all(answer.as_bytes());
        }
    });
}

#[test]
fn the_containers_page_reads_docker_and_starts_and_stops_a_container() {
    let (tmp, mut app) = bench("containers", Vec::new());
    let log = Arc::new(Mutex::new(Vec::new()));
    let dockerd = tmp.0.join("dockerd");
    fs::write(&dockerd, "").expect("dockerd");
    let paths = Paths {
        socket: tmp.0.join("docker.sock"),
        dockerd: dockerd.clone(),
        systemctl: tmp.0.join("no-systemctl").into_os_string(),
    };
    // Installed, its socket not there: stopped. No daemon at all: the module is missing.
    assert_eq!(containers::read(&paths), Engine::Stopped);
    let absent = Paths {
        dockerd: tmp.0.join("no-dockerd"),
        ..paths.clone()
    };
    assert_eq!(containers::read(&absent), Engine::Absent);

    fake_docker(&paths.socket, log.clone());
    app.containers.paths = paths.clone();
    let task = app.update(Message::Go(Page::Containers));
    super::users::drain(&mut app, task);
    let Some(Engine::Running {
        version,
        containers,
    }) = &app.containers.read
    else {
        panic!("docker read: {:?}", app.containers.read);
    };
    assert_eq!(version, "29.1.0");
    let names: Vec<&str> = containers.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["front-next", "sandbox-notes", "shop-db-1"]);
    assert_eq!(containers[2].state, State::Exited);
    let disk = app.containers.disk.expect("the room taken");
    assert_eq!(disk.images, 4_200_000_000);

    // « Arrêter » on the running one, « Démarrer » on the stopped one: Docker is asked.
    let messages: Vec<Message> = {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.click(t::START.get()).expect("Démarrer");
        ui.into_messages().collect()
    };
    assert!(
        matches!(messages.as_slice(), [Message::Containers(Msg::Toggle(started))] if *started == id(SHOP_DB)),
        "{messages:?}"
    );
    let task = app.update(Message::Containers(Msg::Toggle(id(SHOP_DB))));
    super::users::drain(&mut app, task);
    let task = app.update(Message::Containers(Msg::Toggle(id(FRONT))));
    super::users::drain(&mut app, task);
    let asked = log.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert!(asked.contains(&format!(
        "POST /v1.41/containers/{}/start HTTP/1.1",
        id(SHOP_DB)
    )));
    assert!(asked.contains(&format!(
        "POST /v1.41/containers/{}/stop?t=10 HTTP/1.1",
        id(FRONT)
    )));
    assert!(app.containers.busy.is_none() && app.containers.failed.is_none());
    // A container that is not listed is never asked for.
    let _ = app.update(Message::Containers(Msg::Toggle(String::from(
        "../../images",
    ))));
    assert!(app.containers.busy.is_none());
    assert_eq!(
        crate::search::search("docker")[0].setting.page(),
        Page::Containers
    );

    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        app.settle();
        for &(size, size_name) in &SIZES {
            let path = capture(&app, &format!("containers-{size_name}-{theme_name}"), size);
            assert!(path.exists(), "{}", path.display());
        }
    }
    {
        use sherlock_ui::i18n::{Language, set_thread_language};
        let _theme = in_theme(Theme::Light);
        set_thread_language(Some(Language::English));
        capture(&app, "containers-en-wide-light", SIZES[0].0);
        set_thread_language(None);
    }
    // Without the Development module: said, nothing else asked.
    let _theme = in_theme(Theme::Dark);
    let _ = app.update(Message::Containers(Msg::Read(Box::new(Engine::Absent))));
    app.settle();
    capture(&app, "containers-absent-wide-dark", SIZES[0].0);
}
