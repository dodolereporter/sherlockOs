//! Sherlock's application drawn without a screen (`iced_test`): the welcome, a request running
//! with its plan, its steps, its words and « Arrêter ». Captures in `target/tmp/sherlock-app-*`.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use iced_test::Simulator;
    use serde_json::json;
    use sherlock_app::app::{App, Message};
    use sherlock_conversations::Id;
    use sherlock_ui::sherlock_app as look;
    use sherlock_ui::theme;

    /// Writes the window's capture to `target/tmp/<name>-tiny-skia.png`.
    fn capture(app: &App, name: &str) {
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

    fn found(app: &App, what: &str) -> bool {
        let mut ui = Simulator::with_size(sherlock_app::settings(), look::WINDOW, app.view());
        ui.find(what).is_ok()
    }

    #[test]
    fn with_nothing_open_sherlock_welcomes() {
        let (app, _) = App::new(None, None);
        assert!(found(&app, "Demande à Sherlock"));
        assert!(found(&app, "Aucune conversation pour l'instant."));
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
            json!({"event": "step", "id": "a", "tool": "lister_paquets", "summary": "{}", "state": "waiting"}),
            json!({"event": "state", "id": "a", "state": "granted", "level": "lecture"}),
            json!({"event": "state", "id": "a", "state": "done"}),
            json!({"event": "step", "id": "b", "tool": "installer_paquets", "summary": "{\"paquets\":[\"steam\"]}", "state": "waiting"}),
            json!({"event": "delta", "text": "Il me faut ton accord pour "}),
        ] {
            let _ = app.update(Message::Event(event));
        }
        assert!(app.thread.running);
        assert_eq!(app.title(), "Prépare tout pour Steam — Sherlock");
        for shown in [
            "Arrêter",
            "Attend ton accord",
            "Libre · fait",
            "Il me faut ton accord pour ",
            "1. Vérifier les paquets · lister_paquets",
        ] {
            assert!(found(&app, shown), "{shown}");
        }
        capture(&app, "sherlock-app-running");
        let _ = app.update(Message::Event(json!({"event": "stopped"})));
        assert!(found(&app, "Arrêté.") && found(&app, "Envoyer"));
    }
}
