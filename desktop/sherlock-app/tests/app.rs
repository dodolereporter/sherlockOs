//! Sherlock's application on a real conversations' service answered by a fake `sherlockd`:
//! never the real one nor Claude Code. The window itself is drawn by the tests of A-28d1c.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;
    use sherlock_app::app::{App, Message, notice};
    use sherlock_app::project::Edit;
    use sherlock_app::thread::Part;
    use sherlock_conversations::client::Client;
    use sherlock_conversations::projects::Projects;
    use sherlock_conversations::service::{self, Service};
    use sherlock_conversations::{Id, Source, Store};

    /// A service in a folder of its own, answered by `script`.
    fn service(name: &str, script: &str) -> Client {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("app-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("run")).unwrap();
        let fake = dir.join("sherlockd");
        std::fs::write(&fake, format!("#!/bin/sh\ncat > /dev/null\n{script}")).unwrap();
        let status = std::process::Command::new("chmod")
            .arg("+x")
            .arg(&fake)
            .status()
            .unwrap();
        assert!(status.success());
        let store = Store::open(&dir.join("data/sherlock")).unwrap();
        let listening = service::listen(&dir.join("run")).unwrap().unwrap();
        let projects = Projects::open(&dir.join("data/sherlock")).unwrap();
        let served = Service::new(store, fake).with_projects(projects);
        std::thread::spawn(move || served.serve(&listening.listener));
        Client::new(&service::socket(&dir.join("run")))
    }

    #[test]
    fn a_conversation_of_the_service_is_followed_whole() {
        let client = service(
            "whole",
            "echo '{\"event\":\"text\",\"text\":\"Je regarde.\"}'\n\
             echo '{\"event\":\"answer\",\"text\":\"Le conteneur tourne.\"}'\n",
        );
        let made = client.create(Source::App, None).unwrap();
        let id = Id::parse(&made.id).unwrap();
        client.ask(&id, "Où en est front-next ?").unwrap();
        let end = client
            .follow(&id)
            .unwrap()
            .find(|e| e["event"] == "answer" || e["event"] == "failed");
        assert_eq!(end.unwrap()["event"], "answer");
        let (mut app, _) = App::new(Some(client.clone()), None);
        let _ = app.update(Message::Listed(Ok(client.list().unwrap())));
        let _ = app.update(Message::Open(id.clone()));
        assert_eq!(app.title(), "Où en est front-next ? — Sherlock");
        for event in client.follow(&id).unwrap() {
            let live = event["event"] == "live";
            let _ = app.update(Message::Event(event));
            if live {
                break;
            }
        }
        assert!(app.thread.live && !app.thread.running);
        assert_eq!(
            app.thread.parts,
            [
                Part::Request("Où en est front-next ?".into()),
                Part::Said("Je regarde.".into()),
                Part::Said("Le conteneur tourne.".into()),
            ]
        );
    }

    #[test]
    fn the_field_sends_once_and_the_service_s_word_is_said() {
        let (mut app, _) = App::new(None, None);
        let _ = app.update(Message::Send);
        assert!(!app.sending, "nothing written, nothing sent");
        let _ = app.update(Message::Compose("Et la base ?".into()));
        let _ = app.update(Message::Send);
        assert!(app.sending);
        let _ = app.update(Message::Asked(Ok(()), "Et la base ?".into()));
        assert!(app.composer.is_empty() && !app.sending);
        let _ = app.update(Message::Asked(Err("busy".into()), String::new()));
        assert_eq!(app.notice, Some(notice("busy")));
        assert_eq!(notice("io"), notice("unknown"), "the service not found");
        // A request running: the field waits, « Arrêter » is offered.
        let _ = app.update(Message::Open(Id::new().unwrap()));
        let _ = app.update(Message::Event(json!({"event": "request", "text": "x"})));
        let _ = app.update(Message::Compose("encore".into()));
        let _ = app.update(Message::Send);
        assert!(!app.sending && app.thread.running);
        let _ = app.update(Message::New);
        assert!(app.open.is_none() && !app.thread.running);
    }

    /// Lot A-28g: a project made from its settings, chosen in the list (only its
    /// conversations shown), its memory's facts read and forgotten, a conversation moved in.
    #[test]
    fn a_project_is_kept_chosen_and_its_memory_changed() {
        let client = service(
            "projects",
            "echo '{\"event\":\"answer\",\"text\":\"Fait.\"}'\n",
        );
        let (mut app, _) = App::new(Some(client.clone()), None);
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("app-projects/data/sherlock");
        app.root = Some(root);
        let edit = |app: &mut App, edit| {
            let _ = app.update(Message::Project(edit));
        };
        edit(&mut app, Edit::Open(None));
        edit(&mut app, Edit::Name("  Site  ".into()));
        edit(&mut app, Edit::Folder("/srv/site".into()));
        let fields = app.settings.as_ref().unwrap().fields();
        assert_eq!(
            (fields.name.as_str(), fields.folder.as_deref()),
            ("Site", Some("/srv/site"))
        );
        let saved = client.save_project(None, &fields).unwrap();
        edit(&mut app, Edit::Saved(Ok(saved.clone())));
        assert!(app.settings.is_none());
        assert_eq!(app.project.as_ref(), Some(&saved.id));
        edit(&mut app, Edit::Listed(Ok(client.projects().unwrap())));
        assert_eq!(app.picked().unwrap().name, "Site");
        // Only the project's conversations, while it is chosen; a launcher's one beside.
        let project = Id::parse(&saved.id).unwrap();
        let inside = client.create(Source::App, Some(&saved.id)).unwrap();
        let outside = client.create(Source::Launcher, None).unwrap();
        let _ = app.update(Message::Listed(Ok(client.list().unwrap())));
        let shown: Vec<String> = app.shown().iter().map(|(s, _)| s.id.clone()).collect();
        assert_eq!(shown, std::slice::from_ref(&inside.id));
        edit(&mut app, Edit::Pick(None));
        assert_eq!(app.shown().len(), 2);
        // Its memory, read in its settings; a fact forgotten is gone from the file.
        let memory = app.memory_of(&saved.id).unwrap();
        sherlock_memory::remember(&memory, "Utilise pnpm.").unwrap();
        sherlock_memory::remember(&memory, "Le site est en Astro.").unwrap();
        edit(&mut app, Edit::Open(Some(saved.id.clone())));
        let settings = app.settings.as_ref().unwrap();
        assert_eq!((settings.name.as_str(), settings.facts.len()), ("Site", 2));
        edit(&mut app, Edit::Forget(0));
        assert_eq!(sherlock_memory::facts(&memory), ["Le site est en Astro."]);
        edit(&mut app, Edit::Saved(Err("invalid".into())));
        assert!(app.settings.as_ref().unwrap().invalid);
        // A conversation opened closes the settings; moved into the project, it says so.
        let id = Id::parse(&outside.id).unwrap();
        let _ = app.update(Message::Open(id.clone()));
        assert!(app.settings.is_none());
        assert_eq!(app.place().unwrap().id, None);
        client.move_to(&id, Some(&project)).unwrap();
        edit(&mut app, Edit::Moved(Ok(())));
        let _ = app.update(Message::Listed(Ok(client.list().unwrap())));
        assert_eq!(app.place().unwrap().name, "Site");
        // Removed with its conversations: none left, and nothing chosen.
        client.delete_project(&project, true).unwrap();
        edit(&mut app, Edit::Listed(Ok(client.projects().unwrap())));
        assert!(app.projects.is_empty() && app.picked().is_none());
        assert!(client.list().unwrap().is_empty());
    }
}
