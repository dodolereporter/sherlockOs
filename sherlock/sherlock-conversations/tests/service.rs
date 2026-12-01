//! The conversations' service against a fake `sherlockd`, a shell script that writes the
//! events of `--ask` as the real one does: never the real sherlockd nor Claude Code.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};
    use sherlock_conversations::client::{Client, ClientError};
    use sherlock_conversations::service::{self, Service};
    use sherlock_conversations::{Id, Source, Store};

    /// A store, a service on its socket answered by `script`, and its client.
    fn service(name: &str, script: &str) -> (Client, PathBuf) {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("service-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("run")).unwrap();
        let fake = dir.join("sherlockd");
        std::fs::write(&fake, format!("#!/bin/sh\n{script}")).unwrap();
        let status = std::process::Command::new("chmod")
            .arg("+x")
            .arg(&fake)
            .status()
            .unwrap();
        assert!(status.success());
        let store = Store::open(&dir.join("data/sherlock")).unwrap();
        let listening = service::listen(&dir.join("run")).unwrap().unwrap();
        assert!(
            service::listen(&dir.join("run")).unwrap().is_none(),
            "alone"
        );
        let served = Service::new(store, fake);
        std::thread::spawn(move || served.serve(&listening.listener));
        (Client::new(&service::socket(&dir.join("run"))), dir)
    }

    /// The events of `id` until `last` (included), with a bound in time.
    fn until(client: &Client, id: &Id, last: &str) -> Vec<Value> {
        let start = Instant::now();
        let mut seen = Vec::new();
        for event in client.follow(id).unwrap() {
            let done = event["event"] == last;
            seen.push(event);
            if done || start.elapsed() > Duration::from_secs(20) {
                break;
            }
        }
        seen
    }

    /// The stored events of `id` once no request runs (`live` says `running: false`), with a
    /// bound in time.
    fn settled(client: &Client, id: &Id) -> Vec<Value> {
        let start = Instant::now();
        loop {
            let stored = until(client, id, "live");
            let ended = stored.last().is_some_and(|e| e["running"] == false);
            if ended || start.elapsed() > Duration::from_secs(20) {
                return stored;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn names(events: &[Value]) -> Vec<&str> {
        events.iter().filter_map(|e| e["event"].as_str()).collect()
    }

    /// Waits for `path` to exist.
    fn wait_for(path: &Path) {
        let start = Instant::now();
        while !path.exists() && start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    const ANSWERS: &str = r#"cat > "$(dirname "$0")/input"
echo '{"event":"started"}'
echo '{"event":"text","text":"Je regarde."}'
echo '{"event":"delta","text":"C'"'"'est"}'
echo '{"event":"answer","text":"C'"'"'est fait."}'
"#;

    #[test]
    fn a_request_is_stored_followed_and_its_recap_comes_with_the_next() {
        let (client, dir) = service("ask", ANSWERS);
        let made = client.create(Source::Launcher, None).unwrap();
        let id = Id::parse(&made.id).unwrap();
        client.ask(&id, "Relance front-next").unwrap();
        let seen = until(&client, &id, "answer");
        assert!(names(&seen).contains(&"answer"), "{seen:?}");
        // The stored events, without the words streamed, once the request has ended: the
        // answer reaches the followers before the service sees sherlockd end.
        let stored = settled(&client, &id);
        assert_eq!(
            names(&stored),
            ["request", "started", "text", "answer", "live"]
        );
        assert_eq!(stored[4]["running"], false);
        let list = client.list().unwrap();
        assert_eq!(
            (list[0].title.as_str(), list[0].source),
            ("Relance front-next", Source::Launcher)
        );
        // The second request carries the first exchange and the conversation's session.
        client.ask(&id, "Et ensuite ?").unwrap();
        let answers = client
            .follow(&id)
            .unwrap()
            .filter(|e| e["event"] == "answer")
            .take(2)
            .count();
        assert_eq!(answers, 2);
        let input: Value =
            serde_json::from_slice(&std::fs::read(dir.join("input")).unwrap()).unwrap();
        assert_eq!(input["request"], "Et ensuite ?");
        assert_eq!(
            input["history"],
            json!([["Relance front-next", "C'est fait."]])
        );
        assert_eq!(input["session"], id.as_str());
        // Lot A-28f: the files attached go to sherlockd, their paths kept with the request;
        // a relative path or a hidden character is left out.
        let attached = vec![
            "/home/camille/notes.txt".to_owned(),
            "relatif.txt".to_owned(),
            "/a\nb".to_owned(),
        ];
        // A request is refused while the last one runs (« busy »): its end first.
        settled(&client, &id);
        client.ask_with(&id, "Et ce fichier ?", &attached).unwrap();
        let answers = client
            .follow(&id)
            .unwrap()
            .filter(|e| e["event"] == "answer")
            .take(3)
            .count();
        assert_eq!(answers, 3);
        let input: Value =
            serde_json::from_slice(&std::fs::read(dir.join("input")).unwrap()).unwrap();
        assert_eq!(input["attachments"], json!(["/home/camille/notes.txt"]));
        let stored = until(&client, &id, "live");
        let last = stored
            .iter()
            .rev()
            .find(|e| e["event"] == "request")
            .unwrap();
        assert_eq!(last["attachments"], json!(["/home/camille/notes.txt"]));
        // Its name kept, never its content; a file that cannot be read, no fingerprint.
        assert_eq!(last["files"][0]["name"], "notes.txt");
        assert!(last["files"][0]["sha256"].is_null());
        let notes = dir.join("notes.txt");
        std::fs::write(&notes, "abc").unwrap();
        let attached = vec![notes.display().to_string()];
        settled(&client, &id);
        client.ask_with(&id, "Et maintenant ?", &attached).unwrap();
        let stored = settled(&client, &id);
        let last = stored
            .iter()
            .rev()
            .find(|e| e["event"] == "request")
            .unwrap();
        assert_eq!(
            (
                last["files"][0]["size"].as_u64(),
                last["files"][0]["sha256"].as_str()
            ),
            (
                Some(3),
                Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
            )
        );
        let text = std::fs::read_to_string(
            dir.join(format!("data/sherlock/conversations/{}.jsonl", id.as_str())),
        )
        .unwrap();
        assert!(!text.contains("\"abc\""), "never the content");
        let hits = client.search("FRONT").unwrap();
        assert_eq!(hits.len(), 1);
        client.rename(&id, "Le conteneur").unwrap();
        assert_eq!(client.list().unwrap()[0].title, "Le conteneur");
        client.delete(&id).unwrap();
        assert!(client.list().unwrap().is_empty());
        assert!(client.follow(&id).unwrap().next().is_none());
    }

    #[test]
    fn a_follower_that_comes_mid_request_gets_what_was_said_then_the_rest() {
        // Waits for a file before answering: the hand-over from the launcher to the application.
        let script = r#"cat > /dev/null
echo '{"event":"plan","steps":[]}'
while [ ! -e "$(dirname "$0")/go" ]; do sleep 0.05; done
echo '{"event":"answer","text":"Fini"}'
"#;
        let (client, dir) = service("follow", script);
        let id = Id::parse(&client.create(Source::Launcher, None).unwrap().id).unwrap();
        let mut first = client.follow(&id).unwrap();
        assert_eq!(first.next().unwrap()["event"], "live");
        client.ask(&id, "Installe Steam").unwrap();
        assert_eq!(first.next().unwrap()["event"], "request");
        assert_eq!(first.next().unwrap()["event"], "plan");
        // The application comes now.
        let mut second = client.follow(&id).unwrap();
        let replayed: Vec<Value> = (0..3).filter_map(|_| second.next()).collect();
        assert_eq!(names(&replayed), ["request", "plan", "live"]);
        assert_eq!(replayed[2]["running"], true);
        assert!(matches!(client.ask(&id, "Encore"), Err(ClientError::Refused(w)) if w == "busy"));
        std::fs::write(dir.join("go"), "").unwrap();
        assert_eq!(first.next().unwrap()["event"], "answer");
        assert_eq!(second.next().unwrap()["event"], "answer");
        // A follower stopped from another thread ends at once, without a next event.
        let (handle, mut third) = client.follow_with(&id).unwrap();
        handle.stop();
        assert!(third.next().is_none());
    }

    #[test]
    fn stop_kills_the_whole_request_and_an_end_without_answer_is_a_failure() {
        // Leaves a child of its own that would outlive it, and never answers.
        let script = r#"cat > /dev/null
sleep 60 &
echo $! > "$(dirname "$0")/child"
echo '{"event":"text","text":"Je cherche."}'
wait
"#;
        let (client, dir) = service("stop", script);
        let id = Id::parse(&client.create(Source::App, None).unwrap().id).unwrap();
        client.ask(&id, "Cherche").unwrap();
        wait_for(&dir.join("child"));
        until(&client, &id, "text");
        client.stop(&id).unwrap();
        let child = std::fs::read_to_string(dir.join("child")).unwrap();
        let alive = Path::new("/proc").join(child.trim());
        let start = Instant::now();
        while alive.exists() && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!alive.exists(), "the group was killed");
        let stored = until(&client, &id, "live");
        assert_eq!(names(&stored), ["request", "text", "stopped", "live"]);
        assert!(matches!(client.stop(&id), Err(ClientError::Refused(w)) if w == "not-running"));
        // A sherlockd that ends without an answer.
        let (client, _) = service("silent", "cat > /dev/null\n");
        let id = Id::parse(&client.create(Source::App, None).unwrap().id).unwrap();
        client.ask(&id, "Bonjour").unwrap();
        let seen = until(&client, &id, "failed");
        assert_eq!(seen.last().unwrap()["reason"], "failed");
    }

    #[test]
    fn without_sherlockd_or_a_valid_request_it_says_why() {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("service-missing");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("run")).unwrap();
        let store = Store::open(&dir.join("data/sherlock")).unwrap();
        let listening = service::listen(&dir.join("run")).unwrap().unwrap();
        let served = Service::new(store, dir.join("nonexistent"));
        std::thread::spawn(move || served.serve(&listening.listener));
        let client = Client::new(&service::socket(&dir.join("run")));
        let id = Id::parse(&client.create(Source::App, None).unwrap().id).unwrap();
        client.ask(&id, "Bonjour").unwrap();
        let seen = until(&client, &id, "failed");
        assert_eq!(seen.last().unwrap()["reason"], "no-sherlockd");
        for wrong in ["", &"x".repeat(17 * 1024)] {
            assert!(
                matches!(client.ask(&id, wrong), Err(ClientError::Refused(w)) if w == "invalid")
            );
        }
        let unknown = Id::new().unwrap();
        assert!(
            matches!(client.ask(&unknown, "x"), Err(ClientError::Refused(w)) if w == "unknown")
        );
        assert!(
            matches!(client.call(&json!({"op": "quit"})), Err(ClientError::Refused(w)) if w == "unknown")
        );
    }

    /// Lot A-28g: a conversation of a project hands sherlockd the project's folder, its
    /// instructions and its memory's file; moved out, nothing; a project removed takes its
    /// conversations with it, or lets them go.
    #[test]
    fn a_project_s_conversations_carry_it_until_they_leave_it() {
        use sherlock_conversations::projects::{Fields, Projects};
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("service-projects");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("run")).unwrap();
        let fake = dir.join("sherlockd");
        let script = format!(
            "#!/bin/sh\ncat > '{}'\necho '{{\"event\":\"answer\",\"text\":\"Fait.\"}}'\n",
            dir.join("input").display()
        );
        std::fs::write(&fake, script).unwrap();
        let status = std::process::Command::new("chmod")
            .arg("+x")
            .arg(&fake)
            .status()
            .unwrap();
        assert!(status.success());
        let store = Store::open(&dir.join("data/sherlock")).unwrap();
        let projects = Projects::open(&dir.join("data/sherlock")).unwrap();
        let listening = service::listen(&dir.join("run")).unwrap().unwrap();
        let served = Service::new(store, fake).with_projects(projects);
        std::thread::spawn(move || served.serve(&listening.listener));
        let client = Client::new(&service::socket(&dir.join("run")));
        let fields = Fields {
            name: "Site vitrine".into(),
            folder: Some("/srv/site".into()),
            instructions: "Utilise pnpm.".into(),
        };
        let project = client.save_project(None, &fields).unwrap();
        let project_id = Id::parse(&project.id).unwrap();
        let wrong = Fields {
            folder: Some("/".into()),
            ..fields.clone()
        };
        assert!(
            matches!(client.save_project(None, &wrong), Err(ClientError::Refused(w)) if w == "invalid")
        );
        let made = client
            .create(Source::App, Some(project.id.as_str()))
            .unwrap();
        let id = Id::parse(&made.id).unwrap();
        let asked = std::cell::Cell::new(0);
        let ask = |text: &str| {
            client.ask(&id, text).unwrap();
            asked.set(asked.get() + 1);
            let answers = client
                .follow(&id)
                .unwrap()
                .filter(|e| e["event"] == "answer" || e["event"] == "failed")
                .take(asked.get())
                .count();
            assert_eq!(answers, asked.get());
            // Its end, before the next request (refused « busy » while it runs).
            settled(&client, &id);
            serde_json::from_slice::<Value>(&std::fs::read(dir.join("input")).unwrap()).unwrap()
        };
        let input = ask("Lance le site");
        assert_eq!(input["project"]["folder"], "/srv/site");
        assert_eq!(input["project"]["instructions"], "Utilise pnpm.");
        assert!(
            input["project"]["memory"]
                .as_str()
                .unwrap()
                .ends_with("memoire.md")
        );
        client.move_to(&id, None).unwrap();
        assert_eq!(ask("Et sans projet ?")["project"], Value::Null);
        client.move_to(&id, Some(&project_id)).unwrap();
        assert_eq!(
            client.list().unwrap()[0].project.as_deref(),
            Some(project.id.as_str())
        );
        client.delete_project(&project_id, false).unwrap();
        assert_eq!(client.list().unwrap()[0].project, None, "let go");
        assert!(client.projects().unwrap().is_empty());
        let again = client.save_project(None, &fields).unwrap();
        let again_id = Id::parse(&again.id).unwrap();
        client.move_to(&id, Some(&again_id)).unwrap();
        client.delete_project(&again_id, true).unwrap();
        assert!(client.list().unwrap().is_empty(), "taken with it");
    }
}
