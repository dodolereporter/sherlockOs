//! Sherlock's application drawn without a screen (`iced_test`). Captures in
//! `target/tmp/sherlock-app-*`.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use iced_test::Simulator;
    use serde_json::json;
    use sherlock_app::app::{App, Message};
    use sherlock_conversations::client::Client;
    use sherlock_conversations::service::{self, Service};
    use sherlock_conversations::{Id, Source, Store};
    use sherlock_ui::sherlock_app as look;
    use sherlock_ui::theme;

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
        let served = Service::new(store, fake);
        std::thread::spawn(move || served.serve(&listening.listener));
        Client::new(&service::socket(&dir.join("run")))
    }

    /// Writes the window's capture to `target/tmp/<name>-tiny-skia.png`: still, what comes in
    /// at rest (« Réduire les animations »).
    fn capture(app: &App, name: &str) {
        sherlock_ui::motion::set_reduced(true);
        let (width, height) = look::WINDOW;
        let mut ui = Simulator::with_size(sherlock_app::settings(), (width, height), app.view());
        let snapshot = ui.snapshot(&theme::theme()).unwrap();
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
        let _ = snapshot.matches_image(&path);
        assert!(
            path.with_file_name(format!("{name}-tiny-skia.png"))
                .exists()
        );
    }

    /// Whether Sherlock said `what`, ended or being written: his words are rich text, which
    /// the simulator's selector does not read; the captures show them.
    fn said(app: &App, what: &str) -> bool {
        use sherlock_app::thread::Part;
        app.thread.writing.contains(what)
            || app
                .thread
                .parts
                .iter()
                .any(|p| matches!(p, Part::Said(s) if s.contains(what)))
    }

    fn found(app: &App, what: &str) -> bool {
        let mut ui = Simulator::with_size(sherlock_app::settings(), look::WINDOW, app.view());
        ui.find(what).is_ok()
    }

    #[test]
    fn with_nothing_open_sherlock_welcomes() {
        let (app, _) = App::new(None, None);
        assert!(found(&app, "Demande à Sherlock"));
        assert!(found(&app, "Aucune conversation."));
        assert!(found(&app, "Nouvelle conversation"));
        capture(&app, "sherlock-app-empty");
    }

    #[test]
    fn a_request_runs_its_words_come_and_stop_shows() {
        let (mut app, _) = App::new(None, None);
        let id = Id::new().unwrap();
        let summary = json!({"id": id.as_str(), "title": "Prépare tout pour Steam",
            "created": 1, "updated": 2, "project": null, "source": "app"});
        let _ = app.update(Message::Listed(Ok(vec![
            serde_json::from_value(summary).unwrap(),
        ])));
        let _ = app.update(Message::Open(id));
        for event in [
            json!({"event": "request", "text": "Prépare tout pour lancer Steam"}),
            json!({"event": "plan", "steps": [
                {"title": "Vérifier les paquets", "description": "La liste des paquets.", "tool": "lister_paquets"},
                {"title": "Installer Steam", "description": "steam et la pile 32 bits.", "tool": "installer_paquets"}]}),
            json!({"event": "step", "id": "a", "tool": "lister_paquets", "summary": "{}", "state": "waiting", "plan": 0}),
            json!({"event": "state", "id": "a", "state": "granted", "level": "lecture"}),
            json!({"event": "state", "id": "a", "state": "done"}),
            json!({"event": "step", "id": "b", "tool": "installer_paquets", "summary": "{\"paquets\":[\"steam\"]}", "state": "waiting", "plan": 1}),
            json!({"event": "step", "id": "c", "tool": "redemarrer_conteneur", "summary": "{\"conteneur\":\"front-next\"}", "state": "waiting"}),
            json!({"event": "state", "id": "c", "state": "refused", "level": "action"}),
            json!({"event": "delta", "text": "Il me faut ton accord pour "}),
        ] {
            let _ = app.update(Message::Event(event));
        }
        assert!(app.thread.running);
        assert_eq!(app.title(), "Prépare tout pour Steam — Sherlock");
        // The plan's steps as lines of the stream (lot A-31): the first done, the second
        // waiting for the consent window.
        for shown in [
            "Arrêter",
            "Attend ton accord",
            "Vérifier les paquets",
            "Installer Steam",
            "Je relance front-next",
            "Refusée",
        ] {
            assert!(found(&app, shown), "{shown}");
        }
        assert!(said(&app, "Il me faut ton accord pour "));
        capture(&app, "sherlock-app-running");
        let _ = app.update(Message::Event(json!({"event": "stopped"})));
        assert!(found(&app, "Réponse arrêtée.") && found(&app, "Envoyer"));
    }

    /// Lot A-28d2: Sherlock's words as Markdown: a title, emphasis, a list, a table, inline
    /// code, a code block with its « Copier », a link; while written too.
    #[test]
    fn sherlock_s_words_are_formatted() {
        let (mut app, _) = App::new(None, None);
        let id = Id::new().unwrap();
        let _ = app.update(Message::Open(id));
        let answer = "## Ce qui tourne\n\nLe conteneur **front-next** tourne, la base *aussi*.\n\n\
            - `front-next` : en marche\n- `db` : en marche\n\n\
            | Conteneur | État |\n| --- | --- |\n| front-next | en marche |\n| db | arrêté |\n\n\
            ```sh\ndocker compose up -d db\n```\n\n\
            Voir [la doc](https://docs.docker.com).";
        for event in [
            json!({"event": "request", "text": "Où en sont mes conteneurs ?"}),
            json!({"event": "answer", "text": answer}),
            json!({"event": "request", "text": "Et la base ?"}),
            json!({"event": "delta", "text": "Je la **relance"}),
        ] {
            let _ = app.update(Message::Event(event));
        }
        assert!(found(&app, "Copier"), "the code block's button");
        assert_eq!(app.thread.rendered.len(), 1);
        let items = app.thread.rendered.values().next().unwrap().items().len();
        assert_eq!(items, 6, "title, paragraph, list, table, code, paragraph");
        assert!(
            !app.thread.writing_rendered.items().is_empty(),
            "written as it comes"
        );
        capture(&app, "sherlock-app-markdown");
        assert!(!sherlock_app::outside::openable("file:///etc/passwd"));
    }

    /// Lot A-28d3: the list searched, its excerpt; the conversation open renamed and deleted,
    /// the deletion confirmed first.
    #[test]
    fn the_list_is_searched_and_a_conversation_renamed_then_deleted() {
        let client = service(
            "search",
            "echo '{\"event\":\"answer\",\"text\":\"Fait.\"}'\n",
        );
        for request in ["Installe Steam", "Le réseau est lent"] {
            let made = client.create(Source::App, None).unwrap();
            let id = Id::parse(&made.id).unwrap();
            client.ask(&id, request).unwrap();
            let end = client
                .follow(&id)
                .unwrap()
                .find(|e| e["event"] == "answer" || e["event"] == "failed");
            assert_eq!(end.unwrap()["event"], "answer");
        }
        let (mut app, _) = App::new(Some(client.clone()), None);
        let _ = app.update(Message::Listed(Ok(client.list().unwrap())));
        let _ = app.update(Message::Search("STEAM".into()));
        let found = client.search("STEAM").unwrap();
        // An answer for a query no longer typed changes nothing.
        let _ = app.update(Message::Found(Ok(Vec::new()), "ste".into()));
        assert!(app.hits.is_none());
        let _ = app.update(Message::Found(Ok(found), "STEAM".into()));
        assert_eq!(app.hits.as_ref().map(Vec::len), Some(1));
        assert!(found_text(&app, "Installe Steam"));
        assert!(!found_text(&app, "Le réseau est lent"));
        capture(&app, "sherlock-app-search");
        let _ = app.update(Message::Search(String::new()));
        assert!(app.hits.is_none() && found_text(&app, "Le réseau est lent"));
        let id = Id::parse(&app.list[0].id).unwrap();
        let _ = app.update(Message::Open(id.clone()));
        assert!(found_text(&app, "Renommer") && found_text(&app, "Supprimer"));
        let _ = app.update(Message::Rename);
        assert_eq!(app.renaming.as_deref(), Some(app.list[0].title.as_str()));
        let _ = app.update(Message::RenameInput("Le Wi-Fi".into()));
        let _ = app.update(Message::RenameDone);
        assert!(app.renaming.is_none());
        let _ = app.update(Message::Delete);
        assert!(found_text(&app, "Supprimer définitivement"));
        assert!(found_text(
            &app,
            "Le journal des actions de Sherlock est conservé."
        ));
        let _ = app.update(Message::ConfirmDelete);
        client.delete(&id).unwrap();
        let _ = app.update(Message::Deleted(Ok(())));
        assert!(app.open.is_none() && !app.confirm_delete);
    }

    fn found_text(app: &App, what: &str) -> bool {
        found(app, what)
    }

    /// Lot A-28f: files attached show above the field by their name, each taken off by its
    /// button, four at most, each once; they come back when the conversation opens again.
    #[test]
    fn attached_files_show_above_the_field() {
        use sherlock_app::instance::Asked;
        let (mut app, _) = App::new(None, None);
        for path in [
            "/home/camille/notes.txt",
            "/home/camille/notes.txt",
            "/home/camille/plan.md",
        ] {
            let _ = app.update(Message::Instance(Asked::Attach(path.into())));
        }
        assert_eq!(
            app.attached,
            ["/home/camille/notes.txt", "/home/camille/plan.md"]
        );
        assert!(found(
            &app,
            "Ces fichiers sont envoyés à Sherlock avec ta demande."
        ));
        capture(&app, "sherlock-app-attached");
        let _ = app.update(Message::Remove(0));
        assert_eq!(app.attached, ["/home/camille/plan.md"]);
        for n in 0..6 {
            let _ = app.update(Message::Instance(Asked::Attach(format!("/tmp/{n}").into())));
        }
        assert_eq!(app.attached.len(), 4);
        // Another conversation: its own files, those of its last request.
        let _ = app.update(Message::Open(Id::new().unwrap()));
        assert!(app.attached.is_empty());
        let request =
            json!({"event": "request", "text": "Lis-le", "attachments": ["/home/camille/plan.md"]});
        let _ = app.update(Message::Event(request));
        let _ = app.update(Message::Event(json!({"event": "answer", "text": "Lu."})));
        let _ = app.update(Message::Event(json!({"event": "live", "running": false})));
        assert_eq!(app.attached, ["/home/camille/plan.md"]);
        // Started with `--attach`: the file is there at once.
        let (app, _) = App::new(None, Some(Asked::Attach("/home/camille/a.txt".into())));
        assert_eq!(app.attached, ["/home/camille/a.txt"]);
    }

    /// Lot A-28g: the projects in the list, one chosen with its welcome, then its settings
    /// with its memory's facts; a conversation of the launcher marked.
    #[test]
    fn projects_show_in_the_list_and_their_settings() {
        use sherlock_app::project::Edit;
        use sherlock_conversations::Summary;
        use sherlock_conversations::projects::Project;
        let (mut app, _) = App::new(None, None);
        let id = Id::new().unwrap().as_str().to_owned();
        let project = Project {
            id: id.clone(),
            name: "Site de Camille".into(),
            folder: Some("/home/camille/Code/site".into()),
            instructions: "Utilise pnpm.\nCite les fichiers que tu lis.".into(),
            created: 0,
        };
        let summary = |title: &str, project: Option<&str>, source| Summary {
            id: Id::new().unwrap().as_str().to_owned(),
            title: title.into(),
            created: 0,
            updated: 0,
            project: project.map(str::to_owned),
            source,
        };
        let _ = app.update(Message::Listed(Ok(vec![
            summary("Corriger le menu", Some(&id), Source::App),
            summary("Quelle heure à Tokyo ?", None, Source::Launcher),
        ])));
        let _ = app.update(Message::Project(Edit::Listed(Ok(vec![project]))));
        assert!(found(&app, "PROJETS") && found(&app, "Nouveau projet"));
        assert!(found(&app, "lanceur"), "a launcher's question is marked");
        assert!(found(&app, "Plus tôt"), "under its day (lot A-31c)");
        let _ = app.update(Message::Project(Edit::Pick(Some(id.clone()))));
        assert!(found(&app, "Toutes les conversations"));
        assert!(found(&app, "Réglages du projet"));
        assert!(!found(&app, "Quelle heure à Tokyo ?"));
        capture(&app, "sherlock-app-project");
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("app-project-window");
        let _ = std::fs::remove_dir_all(&dir);
        app.root = Some(dir.clone());
        let memory = app.memory_of(&id).unwrap();
        sherlock_memory::remember(&memory, "Le site se déploie le vendredi.").unwrap();
        let _ = app.update(Message::Project(Edit::Open(Some(id.clone()))));
        assert!(found(&app, "MÉMOIRE DU PROJET"));
        assert!(found(&app, "Le site se déploie le vendredi."));
        assert!(found(&app, "Supprimer le projet"));
        capture(&app, "sherlock-app-project-settings");
        let _ = app.update(Message::Project(Edit::Delete));
        assert!(found(&app, "Les garder hors projet"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Lot A-28e: the journal of the conversation open, then all of it, as in the launcher.
    #[test]
    fn the_journal_shows_the_conversation_s_decisions_then_all() {
        let (mut app, _) = App::new(None, None);
        let id = Id::new().unwrap();
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("app-journal");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.jsonl");
        let lines = [
            json!({"time": 10, "id": 1, "tool": "lire_fichier", "level": "lecture",
                   "decision": "granted", "session": id.as_str()}),
            json!({"time": 20, "id": 2, "tool": "redemarrer_conteneur", "level": "action",
                   "decision": "granted", "session": id.as_str()}),
            json!({"time": 30, "id": 1, "tool": "vider_corbeille", "level": "destructif",
                   "decision": "denied", "session": "another"}),
        ];
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(&path, text).unwrap();
        app.journal_path = Some(path.clone());
        let _ = app.update(Message::Open(id.clone()));
        let _ = app.update(Message::Event(
            json!({"event": "request", "text": "Relance le site"}),
        ));
        let _ = app.update(Message::Event(json!({"event": "live", "running": false})));
        assert!(found(&app, "Journal"));
        let _ = app.update(Message::Journal);
        let _ = app.update(Message::JournalRead(sherlock_app::journal::read(&path)));
        assert_eq!(app.journal_shown().len(), 2, "only this conversation's");
        assert!(found(
            &app,
            "TOUTES LES ACTIONS DE SHERLOCK SONT ENREGISTRÉES."
        ));
        assert!(found(&app, "Lecture : lire_fichier"));
        assert!(found(&app, "redemarrer_conteneur, avec ton accord"));
        assert!(!found(&app, "vider_corbeille : refusé"));
        capture(&app, "sherlock-app-journal");
        let _ = app.update(Message::JournalAll(true));
        assert!(found(&app, "vider_corbeille : refusé"));
        // Shown again, the conversation comes back.
        let _ = app.update(Message::Journal);
        assert!(app.journal.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
