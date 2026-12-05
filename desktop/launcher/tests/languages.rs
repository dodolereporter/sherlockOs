//! Lot I-03: the launcher and its panel « Demande à Sherlock » in French and in English, in both
//! themes, as a session in either language shows them. A test binary of its own: it changes the
//! active theme, which the other tests leave dark. Captures `launcher-i18n-<lang>-<theme>-*`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::container;
use iced::{Element, Length};
use iced_test::simulator::Simulator;
use launcher::app::{self, Launcher, Message};
use launcher::apps::Apps;
use launcher::ask::Ask;
use launcher::files::Files;
use launcher::source::Command;
use mime_apps::{Catalog, Dirs};
use serde_json::json;
use sherlock_ui::color::{self, Theme};
use sherlock_ui::i18n::{Language, set_thread_language};
use sherlock_ui::launcher as look;
use sherlock_ui::theme;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/data")
}

/// The applications of the fixtures, named in `language`.
fn apps(language: Language) -> Apps {
    let data = fixtures();
    let dirs = Dirs {
        config_home: data.join("config"),
        config_dirs: Vec::new(),
        data_home: data,
        data_dirs: Vec::new(),
    };
    Apps::load(&dirs, &[language.code().into()], None)
}

/// Every source, the files of an empty folder; nothing ever starts.
fn launcher(language: Language) -> Launcher {
    let spawn: app::Spawn = Arc::new(|_: &Command, _: Option<&str>| Ok(1));
    let home = std::env::temp_dir().join(format!("launcher-i18n-{}", std::process::id()));
    let sources = launcher::arrange(apps(language), Files::ready(home, Catalog::default()), Ask);
    Launcher::new(sources, spawn)
        .with_screen((1920.0, 1080.0))
        .with_conversations(None)
}

fn settled(launcher: &mut Launcher) {
    // Each time further on: what came after the last frame settles too (a step waits 450 ms
    // as running before it says it waits for the consent, lot A-31).
    static FRAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = FRAMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let _ = launcher.update(Message::Frame(Instant::now() + Duration::from_secs(5 * n)));
}

fn on_desktop(element: Element<'_, Message>) -> Element<'_, Message> {
    container(element)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::desktop)
        .into()
}

/// Whether the panel shows `text`.
fn shows(launcher: &Launcher, text: &str) -> bool {
    let size = (look::WIDTH, launcher.height());
    let mut ui = Simulator::with_size(launcher::settings(), size, launcher.view_panel());
    ui.find(text).is_ok()
}

/// Writes the screenshot to `target/tmp/<name>-tiny-skia.png`, returns its size in bytes.
fn capture(launcher: &Launcher, name: &str) -> Result<u64, Box<dyn std::error::Error>> {
    let size = (look::WIDTH, launcher.height());
    let mut ui = Simulator::with_size(
        launcher::settings(),
        size,
        on_desktop(launcher.view_panel()),
    );
    let snapshot = ui.snapshot(&theme::theme())?;
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
    let written = path.with_file_name(format!("{name}-tiny-skia.png"));
    let _ = std::fs::remove_file(&written);
    snapshot.matches_image(&path)?;
    Ok(std::fs::metadata(&written)?.len())
}

/// What each language says, where the captures look for it.
struct Said {
    results: [&'static str; 3],
    system: [&'static str; 2],
    plan: [&'static str; 2],
    journal: [&'static str; 2],
}

const FRENCH: Said = Said {
    results: ["Échap", "Entrée", "APPLICATIONS"],
    system: ["Éteindre", "Éteins l'ordinateur"],
    plan: ["Attend ton accord", "J'utilise l'outil containers_list"],
    journal: ["restart, avec ton accord", "Lecture : list_packages"],
};

const ENGLISH: Said = Said {
    results: ["Esc", "Enter", "APPLICATIONS"],
    system: ["Shut down", "Turn off the computer"],
    plan: [
        "Waiting for your permission",
        "I use the tool containers_list",
    ],
    journal: ["restart, with your permission", "Read: list_packages"],
};

#[test]
fn the_launcher_speaks_french_and_english_in_both_themes() {
    for (language, said) in [(Language::French, FRENCH), (Language::English, ENGLISH)] {
        set_thread_language(Some(language));
        for (which, shade) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
            color::set_active(which);
            let name = |part: &str| format!("launcher-i18n-{}-{shade}-{part}", language.code());
            let mut launcher = launcher(language);
            let _ = launcher.update(Message::Query("te".into()));
            settled(&mut launcher);
            for text in said.results {
                assert!(shows(&launcher, text), "{text}");
            }
            assert!(capture(&launcher, &name("results")).expect("screenshot written") > 2_000);
            // A system command by the start of its name, in the session's language.
            let start: String = said.system[0].chars().take(4).collect();
            let _ = launcher.update(Message::Query(start.to_lowercase()));
            settled(&mut launcher);
            assert!(shows(&launcher, said.system[0]), "{}", said.system[0]);
            assert!(shows(&launcher, said.system[1]), "{}", said.system[1]);
            assert!(capture(&launcher, &name("system")).expect("screenshot written") > 2_000);
            // The calculator writes with the region's separator: French until `init`.
            let _ = launcher.update(Message::Query("5 / 2".into()));
            assert!(launcher.hits().any(|h| h.title == "2,5"));
            let _ = launcher.update(Message::Query("5.0 / 2".into()));
            assert!(launcher.hits().any(|h| h.title == "2.5"));
            // Sherlock's panel: the plan and the states of its steps.
            let _ = launcher.update(Message::Query("Relance front-next".into()));
            let _ = launcher.update(Message::Key(app::Key::Tab));
            assert!(launcher.sherlock);
            launcher.conversation.exchanges.clear();
            launcher
                .conversation
                .exchanges
                .push(launcher::sherlock::Exchange {
                    request: "Relance front-next".into(),
                    ..Default::default()
                });
            for event in [
                json!({"event": "step", "id": "a", "tool": "containers_list", "summary": "{}", "state": "waiting"}),
                json!({"event": "state", "id": "a", "state": "granted", "level": "lecture"}),
                json!({"event": "state", "id": "a", "state": "done"}),
                json!({"event": "step", "id": "b", "tool": "container_restart", "summary": "{\"name\":\"front-next\"}", "state": "waiting"}),
            ] {
                let _ = launcher.update(Message::Sherlock(event));
            }
            settled(&mut launcher);
            for text in said.plan {
                assert!(shows(&launcher, text), "{text}");
            }
            assert!(capture(&launcher, &name("sherlock")).expect("screenshot written") > 2_000);
            // The journal, its lines as whole sentences around the tool's name.
            let now = launcher.conversation.started.unwrap_or_default();
            let entries = [
                format!(
                    r#"{{"time":{now},"id":1,"tool":"list_packages","level":"lecture","arguments":"{{}}","decision":"granted"}}"#
                ),
                format!(
                    r#"{{"time":{now},"id":2,"tool":"restart","level":"action","arguments":"{{}}","decision":"granted"}}"#
                ),
            ];
            let dir = std::env::temp_dir().join(format!(
                "launcher-i18n-journal-{}-{}",
                std::process::id(),
                language.code()
            ));
            std::fs::create_dir_all(&dir).expect("folder");
            let path = dir.join("journal.jsonl");
            std::fs::write(&path, entries.join("\n") + "\n").expect("journal");
            let _ = launcher.update(Message::ShowJournal);
            let _ = launcher.update(Message::Journal(launcher::journal::read(&path)));
            settled(&mut launcher);
            for text in said.journal {
                assert!(shows(&launcher, text), "{text}");
            }
            assert!(capture(&launcher, &name("journal")).expect("screenshot written") > 2_000);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
    color::set_active(Theme::Dark);
    set_thread_language(None);
}
