//! Lot A-28h: the panel « Demande à Sherlock » on a real conversations' service, answered by a
//! fake `sherlockd` (never the real one nor Claude Code): its questions kept in the history,
//! marked « lanceur », and the conversation handed over to Sherlock's application.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use iced::futures::StreamExt as _;
    use launcher::app::{self, Launcher, Message};
    use launcher::source::Command;
    use sherlock_conversations::client::Client;
    use sherlock_conversations::service::{self, Service};
    use sherlock_conversations::{Source, Store};

    /// A service in a folder of its own, answered by `script`; the input of each request is
    /// kept in `input`.
    fn service(dir: &Path, script: &str) -> Client {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir.join("run")).unwrap();
        let fake = dir.join("sherlockd");
        let input = dir.join("input");
        std::fs::write(
            &fake,
            format!("#!/bin/sh\ncat > '{}'\n{script}", input.display()),
        )
        .unwrap();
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

    /// A launcher on that service, whose starts are recorded instead of run.
    fn launcher(client: &Client) -> (Launcher, Arc<Mutex<Vec<Command>>>) {
        let started = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&started);
        let spawn: app::Spawn = Arc::new(move |command: &Command, _: Option<&str>| {
            record.lock().unwrap().push(command.clone());
            Ok(1)
        });
        let launcher = Launcher::new(Vec::new(), spawn).with_conversations(Some(client.clone()));
        (launcher, started)
    }

    /// Asks `request` in the panel's conversation and hands each event of the service to the
    /// launcher, as its task does.
    fn ask(launcher: &mut Launcher, client: &Client, request: &str) {
        let mut events = launcher
            .conversation
            .ask(Some(client), request, Duration::ZERO)
            .unwrap();
        while let Some(event) = iced::futures::executor::block_on(events.next()) {
            let _ = launcher.update(Message::Sherlock(event));
        }
        let _ = launcher.update(Message::SherlockEnded);
        // The service sees sherlockd end after the answer reached us: a next request asked
        // before would be refused « busy ».
        if let Some(id) = launcher.conversation.id.clone() {
            settled(client, &id);
        }
    }

    /// Waits for no request of `id` to run (`live` says `running: false`), with a bound in time.
    fn settled(client: &Client, id: &sherlock_conversations::Id) {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            let live = client
                .follow(id)
                .unwrap()
                .find(|event| event["event"] == "live");
            if live.is_some_and(|event| event["running"] == false) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn opened(started: &Mutex<Vec<Command>>) -> Vec<Vec<String>> {
        started
            .lock()
            .unwrap()
            .iter()
            .map(|c| {
                let program = PathBuf::from(&c.program);
                let name = program.file_name().unwrap().to_string_lossy().into_owned();
                std::iter::once(name)
                    .chain(c.args.iter().map(|a| a.to_string_lossy().into_owned()))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_question_of_the_launcher_is_kept_and_a_simple_answer_stays_in_the_panel() {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("launcher-conversations");
        let client = service(
            &dir,
            "echo '{\"event\":\"text\",\"text\":\"Je regarde.\"}'\n\
             echo '{\"event\":\"answer\",\"text\":\"Il est 22 h.\"}'\n",
        );
        let (mut launcher, started) = launcher(&client);
        ask(&mut launcher, &client, "Quelle heure est-il ?");
        let exchange = &launcher.conversation.exchanges[0];
        assert_eq!(exchange.answer.as_deref(), Some("Il est 22 h."));
        assert!(opened(&started).is_empty(), "a simple answer stays here");
        // Kept in the history, marked « lanceur », its id the journal's session.
        let listed = client.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].source, Source::Launcher);
        assert_eq!(listed[0].title, "Quelle heure est-il ?");
        let id = launcher.conversation.id.clone().unwrap();
        assert_eq!(id.as_str(), listed[0].id);
        assert_eq!(launcher.conversation.session.as_deref(), Some(id.as_str()));
        // A follow-up goes on in the same conversation, with its recap.
        ask(&mut launcher, &client, "Et demain ?");
        assert_eq!(client.list().unwrap().len(), 1);
        let input = std::fs::read_to_string(dir.join("input")).unwrap();
        assert!(input.contains("Il est 22 h.") && input.contains(id.as_str()));
        // « Continuer dans Sherlock », in the panel's header: the application opens that
        // conversation.
        launcher.sherlock = true;
        let mut ui = iced_test::simulator::Simulator::with_size(
            launcher::settings(),
            (sherlock_ui::launcher::WIDTH, launcher.height()),
            launcher.view_panel(),
        );
        assert!(ui.find("Continuer dans Sherlock").is_ok());
        drop(ui);
        let _ = launcher.update(Message::ContinueInApp);
        assert_eq!(
            opened(&started),
            [vec![
                "sherlock-app".to_owned(),
                "--open".into(),
                id.to_string()
            ]]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Lot A-31: a request that plans and calls tools answers in the panel too; the
    /// application opens only on « Continuer dans Sherlock ».
    #[test]
    fn a_request_with_steps_answers_in_the_panel() {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("launcher-hand-over");
        let client = service(
            &dir,
            "echo '{\"event\":\"plan\",\"steps\":[{\"title\":\"Relancer\",\"description\":\"\",\"tool\":\"restart\"}]}'\n\
             echo '{\"event\":\"step\",\"id\":\"a\",\"tool\":\"restart\",\"summary\":\"{}\",\"state\":\"waiting\",\"plan\":0}'\n\
             echo '{\"event\":\"state\",\"id\":\"a\",\"state\":\"done\"}'\n\
             echo '{\"event\":\"answer\",\"text\":\"Relancé.\"}'\n",
        );
        let (mut launcher, started) = launcher(&client);
        ask(&mut launcher, &client, "Relance front-next");
        assert!(opened(&started).is_empty(), "the answer stays here");
        assert!(!launcher.closing);
        let exchange = &launcher.conversation.exchanges[0];
        assert_eq!(exchange.answer.as_deref(), Some("Relancé."));
        let line = &exchange.steps.lines[0];
        assert_eq!(
            (line.text.as_str(), line.state),
            ("Relancer", sherlock_ui::sherlock::steps::State::Done)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
