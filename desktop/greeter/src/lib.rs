//! The login screen of SherlockOS (lot D-24, ADR 0026), a greeter of greetd: greetd runs PAM and
//! starts the session, this program asks who logs in and relays the conversation. It runs as
//! greetd's user, in the compositor started with `--greeter`. See `docs/greeter.md`.
//!
//! - `greetd`: the client of greetd's IPC;
//! - `login`: a whole login, from the user name to the session started;
//! - `users`, `sessions`, `memory`: who may log in, what can be started, who logged in last;
//! - `app`: the screen.

pub mod app;
pub mod greetd;
pub mod login;
pub mod memory;
pub mod sessions;
pub mod trace;
pub mod users;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer};
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use iced_exwlshell::shell::ShellType;
use lock::app::Mascot;
use sherlock_ui::{color, theme};
use system_services::secret::Secret;

use crate::app::{Greeter, Login, Message, Remember, Seat};
use crate::login::Report;
use crate::memory::Memory;
use crate::sessions::Session;

/// greetd, reached once through `GREETD_SOCK` and kept for the next attempts.
#[derive(Default)]
pub struct Greetd(Mutex<Option<greetd::Greetd>>);

impl Login for Greetd {
    fn log_in(&self, user: &str, password: Secret, session: &Session) -> Result<Report, String> {
        let mut held = self.0.lock().map_err(|_| "greetd: poisoned".to_owned())?;
        let greetd = match held.as_mut() {
            Some(greetd) => greetd,
            None => held.insert(greetd::Greetd::connect().map_err(|e| e.to_string())?),
        };
        let report = login::log_in(greetd, user, password, &session.launch());
        // A broken connection is opened again at the next attempt.
        if report.is_err() {
            *held = None;
        }
        report.map_err(|e| e.to_string())
    }
}

/// logind, for the login screen of a second console (ADR 0056).
pub struct Logind(pub system_services::seats::Seats);

impl Seat for Logind {
    fn open(&self) -> std::collections::HashMap<String, String> {
        let mut sessions = match self.0.sessions() {
            Ok(sessions) => sessions,
            Err(problem) => {
                tracing::warn!(%problem, "the open sessions cannot be read");
                return Default::default();
            }
        };
        sessions.retain(system_services::seats::Session::is_open_user);
        // The first console of a user first: it is the one kept.
        sessions.sort_by_key(|s| std::cmp::Reverse(s.console));
        sessions.into_iter().map(|s| (s.user, s.id)).collect()
    }

    fn activate(&self, id: &str) -> Result<(), String> {
        self.0.activate(id).map_err(|problem| problem.to_string())
    }
}

/// The program was started with `--switch`: the login screen of a second console (ADR 0056).
pub fn switch_asked() -> bool {
    std::env::args_os().skip(1).any(|arg| arg == "--switch")
}

/// The console of this login screen, as `pam_systemd` gives it.
fn own_console() -> Option<u32> {
    std::env::var("XDG_VTNR").ok()?.parse().ok()
}

/// Where a login on the console `console` is marked: in `/run`, emptied at each boot, created
/// for greetd's user by `tmpfiles.d`.
pub fn marker(console: u32) -> PathBuf {
    PathBuf::from(format!("/run/sherlockos-greeter/session-{console}"))
}

/// The login screen of a second console started again once its session ended (`marker` there):
/// another open session is activated, the first console's first, and this console's login
/// screen stopped. `true` when it was; the screen shows as usual otherwise.
pub fn switch_ended(
    seats: &system_services::seats::Seats,
    console: u32,
    marker: &std::path::Path,
) -> bool {
    if std::fs::remove_file(marker).is_err() {
        return false;
    }
    tracing::info!(
        console,
        "the session of this console ended: back to another one"
    );
    let mut sessions = seats.sessions().unwrap_or_default();
    sessions.retain(|s| s.is_open_user() && s.console != console);
    sessions.sort_by_key(|s| s.console);
    if let Some(session) = sessions.first()
        && let Err(problem) = seats.activate(&session.id)
    {
        tracing::warn!(%problem, "the other session could not be activated");
    }
    match seats.stop(console) {
        Ok(()) => true,
        Err(problem) => {
            tracing::warn!(%problem, "this login screen could not be stopped");
            false
        }
    }
}

/// The memory, written to its file.
pub struct MemoryFile(pub PathBuf);

impl Remember for MemoryFile {
    fn save(&self, memory: &Memory) {
        if let Err(err) = memory::save(&self.0, memory) {
            tracing::warn!(path = %self.0.display(), "cannot remember the last user: {err}");
        }
    }
}

/// The model of Sherlock, read on a thread of its own (the still picture until it is ready),
/// and the accounts of AccountsService, asked on another one once the screen shows.
fn start() -> iced::Task<Message> {
    let accounts = lock::in_background("accounts", users::accounts, |accounts| {
        accounts.map(Message::Accounts)
    });
    let mascot = lock::in_background(
        "mascot",
        || {
            let path = sherlock_3d::locate::find()?;
            sherlock_3d::Model::open(&path)
                .inspect_err(|err| tracing::warn!(path = %path.display(), "mascot: {err}"))
                .ok()
        },
        |model| Some(Message::Mascot(model.map(|m| Mascot(Arc::new(m))))),
    );
    iced::Task::batch([mascot, accounts])
}

/// Every screen gets a surface over everything, which takes the keyboard.
pub fn layer_settings() -> LayerShellSettings {
    LayerShellSettings {
        anchor: Anchor::all(),
        layer: Layer::Overlay,
        exclusive_zone: -1,
        keyboard_interactivity: KeyboardInteractivity::Exclusive,
        start_mode: StartMode::AllScreens,
        ..LayerShellSettings::default()
    }
}

/// Shows the screen until someone logs in: the program ends, and greetd starts the session.
pub fn run() -> Result<(), iced_exwlshell::Error> {
    // A login screen of a second console (ADR 0056): logind, and its console.
    let switch = match (switch_asked(), own_console()) {
        (true, Some(console)) => match system_services::seats::Seats::system() {
            Ok(seats) => {
                let marker = marker(console);
                if switch_ended(&seats, console, &marker) {
                    // systemd stops greetd, and this program with it.
                    std::thread::sleep(std::time::Duration::from_secs(10));
                }
                Some((Arc::new(Logind(seats)), marker))
            }
            Err(problem) => {
                tracing::warn!(%problem, "no logind: the open sessions are not shown");
                None
            }
        },
        (true, None) => {
            tracing::warn!("--switch without XDG_VTNR: the open sessions are not shown");
            None
        }
        _ => None,
    };
    color::set_active(color::Theme::Dark);
    iced_exwlshell::disable_clipboard();
    // The files only: AccountsService completes the names once the screen shows (`start`).
    let users = users::list(&users::Sources::default());
    let sessions = sessions::list(&sessions::folders());
    let path = memory::path();
    let memory = memory::load(&path);
    tracing::info!(
        users = users.len(),
        sessions = sessions.len(),
        "login screen"
    );
    // The layout chosen on the screen goes where the compositor of the login screen reads its
    // own (lot I-05).
    let keyboard = desktop_config::keyboard::config_file(|key| std::env::var_os(key));
    let make = move || {
        let mut greeter = Greeter::new(
            users.clone(),
            sessions.clone(),
            memory.clone(),
            Arc::new(Greetd::default()),
            Arc::new(MemoryFile(path.clone())),
            Arc::new(lock::machine::Systemctl),
        );
        greeter.set_keyboard_file(keyboard.clone());
        // Other sessions open: an administrator's password before a power off (ADR 0056).
        let greeter = greeter.with_admin(Arc::new(lock::admin::Logind::default()));
        match &switch {
            Some((seat, marker)) => greeter.with_switch(seat.clone(), Some(marker.clone())),
            None => greeter,
        }
    };
    iced_exwlshell::daemon(
        move || (make(), start()),
        namespace,
        Greeter::update,
        Greeter::view,
    )
    .theme(|_: &Greeter, _| Some(theme::theme()))
    // Transparent: the compositor shows the picture of the lock behind from its first frame
    // (lot D-24d), and this program's own fades in over it.
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: color::palette().text_primary.into(),
    })
    .subscription(Greeter::subscription)
    .on_new_shell(|info| {
        matches!(info.shell, ShellType::LayerShell).then_some(Message::Surface(info.window))
    })
    .settings(lock::settings())
    .wl_settings(ExWlSettings {
        layer_settings: layer_settings(),
        ..ExWlSettings::default()
    })
    .run()
}

fn namespace() -> String {
    String::from("sherlockos-greeter")
}
