//! The sessions of the seat, and the second login screen (ADR 0056, lot D-24m). « Changer
//! d'utilisateur » starts our login screen on a free console from 8 to 12, through the unit
//! `sherlockos-greetd@<console>.service` that the package `sherlockos-greeter` ships, and a
//! polkit rule lets the active local session start those units only. The session that asks
//! stays open, locked; logind keeps every session, one of them active.
//!
//! Everything goes through the system bus: logind (`org.freedesktop.login1`) for the sessions,
//! the lock and the console, systemd (`org.freedesktop.systemd1`) for the units. The tests give
//! it a private bus with a fake logind and a fake systemd.

use std::collections::HashMap;
use std::ops::RangeInclusive;

use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use crate::Result;

/// The consoles of the second login screens: outside logind's `NAutoVTs` (6), so that no text
/// login takes them, and five of them: five sessions besides the one of console 1.
pub const CONSOLES: RangeInclusive<u32> = 8..=12;

/// The exit code of `sherlockos-switch-user` when every console is taken by a session.
pub const NO_ROOM: u8 = 3;

const LOGIND: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_MANAGER: &str = "org.freedesktop.login1.Manager";
const LOGIND_SESSION: &str = "org.freedesktop.login1.Session";
const LOGIND_SEAT: &str = "org.freedesktop.login1.Seat";
const SEAT_PATH: &str = "/org/freedesktop/login1/seat/seat0";
const SYSTEMD: &str = "org.freedesktop.systemd1";
const SYSTEMD_PATH: &str = "/org/freedesktop/systemd1";
const SYSTEMD_MANAGER: &str = "org.freedesktop.systemd1.Manager";
const SYSTEMD_UNIT: &str = "org.freedesktop.systemd1.Unit";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// The unit of the login screen on `console`. The instance is the console's number, which
/// greetd's `--vt` takes as it is.
pub fn unit(console: u32) -> String {
    format!("sherlockos-greetd@{console}.service")
}

/// What a session of logind is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// A person's session.
    User,
    /// A login screen.
    Greeter,
    /// Anything else: a user's manager, a background session.
    Other,
}

/// A session of logind, as `ListSessions` and its properties give it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub uid: u32,
    /// The login name.
    pub user: String,
    /// Its console, 0 for none.
    pub console: u32,
    pub class: Class,
    /// Ended, its processes lingering: it holds nothing.
    pub closing: bool,
    pub active: bool,
}

impl Session {
    /// A person's session still open, on a console.
    pub fn is_open_user(&self) -> bool {
        self.class == Class::User && !self.closing && self.console > 0
    }

    fn on(&self, console: u32) -> bool {
        self.console == console && !self.closing
    }
}

/// Where « Changer d'utilisateur » goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// A login screen already waits there: show its console.
    Show(u32),
    /// Start a login screen on that console; greetd shows it when it starts.
    Start(u32),
    /// A person's session on every console.
    NoRoom,
}

/// The console for a second login screen: one where a login screen already waits (its session
/// there, or its unit `running`), else the first free one, else none.
pub fn choose(sessions: &[Session], running: impl Fn(u32) -> bool) -> Choice {
    let taken = |console| {
        sessions
            .iter()
            .any(|s| s.on(console) && s.class == Class::User)
    };
    let waiting = |console| {
        sessions
            .iter()
            .any(|s| s.on(console) && s.class == Class::Greeter)
            || running(console)
    };
    if let Some(console) = CONSOLES.clone().find(|&c| !taken(c) && waiting(c)) {
        return Choice::Show(console);
    }
    match CONSOLES.clone().find(|&c| !taken(c)) {
        Some(console) => Choice::Start(console),
        None => Choice::NoRoom,
    }
}

/// logind and systemd on a bus: the system bus, or the tests' own.
pub struct Seats {
    bus: Connection,
}

impl Seats {
    /// On the system bus.
    pub fn system() -> Result<Self> {
        Ok(Self {
            bus: Connection::system()?,
        })
    }

    /// On the bus `bus` (the tests).
    pub fn on(bus: Connection) -> Self {
        Self { bus }
    }

    /// A method called on `service`, its reply read as `R`.
    fn call<R>(
        &self,
        service: &str,
        path: &str,
        interface: &str,
        method: &str,
        body: Body<'_>,
    ) -> Result<R>
    where
        R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
    {
        let (service, interface) = (Some(service), Some(interface));
        let reply = match body {
            Body::None => self
                .bus
                .call_method(service, path, interface, method, &())?,
            Body::Text(text) => self
                .bus
                .call_method(service, path, interface, method, &(text,))?,
            Body::Texts(a, b) => self
                .bus
                .call_method(service, path, interface, method, &(a, b))?,
            Body::Number(n) => self
                .bus
                .call_method(service, path, interface, method, &(n,))?,
        };
        Ok(reply.body().deserialize()?)
    }

    /// Every session of logind, with its console, class and state.
    pub fn sessions(&self) -> Result<Vec<Session>> {
        type Listed = Vec<(String, u32, String, String, OwnedObjectPath)>;
        let listed: Listed = self.call(
            LOGIND,
            LOGIND_PATH,
            LOGIND_MANAGER,
            "ListSessions",
            Body::None,
        )?;
        let mut sessions = Vec::with_capacity(listed.len());
        for (id, uid, user, _seat, path) in listed {
            // A session that ended between the list and its properties is left out.
            let Ok(properties) = self.call::<HashMap<String, OwnedValue>>(
                LOGIND,
                path.as_str(),
                PROPERTIES,
                "GetAll",
                Body::Text(LOGIND_SESSION),
            ) else {
                continue;
            };
            let text = |name: &str| {
                properties
                    .get(name)
                    .and_then(|v| String::try_from(v.clone()).ok())
                    .unwrap_or_default()
            };
            let console = properties
                .get("VTNr")
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(0);
            let active = properties
                .get("Active")
                .and_then(|v| bool::try_from(v).ok())
                .unwrap_or(false);
            let class = match text("Class").as_str() {
                "user" => Class::User,
                "greeter" => Class::Greeter,
                _ => Class::Other,
            };
            sessions.push(Session {
                id,
                uid,
                user,
                console,
                class,
                closing: text("State") == "closing",
                active,
            });
        }
        Ok(sessions)
    }

    /// The unit of the login screen on `console` is started or starting.
    pub fn running(&self, console: u32) -> bool {
        let unit = unit(console);
        let Ok(path) = self.call::<OwnedObjectPath>(
            SYSTEMD,
            SYSTEMD_PATH,
            SYSTEMD_MANAGER,
            "GetUnit",
            Body::Text(&unit),
        ) else {
            // Not loaded: not running.
            return false;
        };
        let state = self.call::<OwnedValue>(
            SYSTEMD,
            path.as_str(),
            PROPERTIES,
            "Get",
            Body::Texts(SYSTEMD_UNIT, "ActiveState"),
        );
        state
            .ok()
            .and_then(|v| String::try_from(v).ok())
            .is_some_and(|s| s == "active" || s == "activating" || s == "reloading")
    }

    /// Starts the login screen on `console` (polkit: the active local session only).
    pub fn start(&self, console: u32) -> Result<()> {
        let unit = unit(console);
        let _: OwnedObjectPath = self.call(
            SYSTEMD,
            SYSTEMD_PATH,
            SYSTEMD_MANAGER,
            "StartUnit",
            Body::Texts(&unit, "replace"),
        )?;
        Ok(())
    }

    /// Stops the login screen on `console` (polkit: greetd's user only).
    pub fn stop(&self, console: u32) -> Result<()> {
        let unit = unit(console);
        let _: OwnedObjectPath = self.call(
            SYSTEMD,
            SYSTEMD_PATH,
            SYSTEMD_MANAGER,
            "StopUnit",
            Body::Texts(&unit, "replace"),
        )?;
        Ok(())
    }

    /// Shows `console` (logind's `chvt`, allowed to the local sessions).
    pub fn switch_to(&self, console: u32) -> Result<()> {
        self.call::<()>(
            LOGIND,
            SEAT_PATH,
            LOGIND_SEAT,
            "SwitchTo",
            Body::Number(console),
        )
    }

    /// Makes the session `id` the active one: its console shows, and its own lock screen asks
    /// its password.
    pub fn activate(&self, id: &str) -> Result<()> {
        self.call::<()>(
            LOGIND,
            LOGIND_PATH,
            LOGIND_MANAGER,
            "ActivateSession",
            Body::Text(id),
        )
    }

    /// The session of this process.
    fn own_session(&self) -> Result<OwnedObjectPath> {
        self.call(
            LOGIND,
            LOGIND_PATH,
            LOGIND_MANAGER,
            "GetSessionByPID",
            Body::Number(std::process::id()),
        )
    }

    /// Locks the session of this process (its owner may, without polkit).
    pub fn lock_own(&self) -> Result<()> {
        let session = self.own_session()?;
        self.call::<()>(LOGIND, session.as_str(), LOGIND_SESSION, "Lock", Body::None)
    }

    /// « Changer d'utilisateur »: locks the session of this process, then shows a second login
    /// screen, started if none waits. `Ok(None)`: no console left.
    pub fn switch_user(&self) -> Result<Option<Choice>> {
        // Locked first, so that coming back finds the lock (the lock screen itself is locked
        // already; its compositor ignores a second lock).
        if let Err(problem) = self.lock_own() {
            tracing::warn!(%problem, "switch user: the session could not be locked");
        }
        let sessions = self.sessions()?;
        let choice = choose(&sessions, |console| self.running(console));
        tracing::info!(?choice, "switch user");
        match choice {
            Choice::NoRoom => return Ok(None),
            Choice::Start(console) => self.start(console)?,
            Choice::Show(console) => {
                // Started again if it stopped meanwhile; nothing happens if it runs.
                self.start(console)?;
                self.switch_to(console)?;
            }
        }
        Ok(Some(choice))
    }
}

/// The arguments of a call: the few shapes logind and systemd take here.
#[derive(Clone, Copy)]
enum Body<'a> {
    None,
    Text(&'a str),
    Texts(&'a str, &'a str),
    Number(u32),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str, console: u32, class: Class) -> Session {
        Session {
            id: id.into(),
            uid: 1000,
            user: format!("user{id}"),
            console,
            class,
            closing: false,
            active: false,
        }
    }

    #[test]
    fn the_first_free_console_is_chosen() {
        let first = [session("1", 1, Class::User)];
        assert_eq!(choose(&first, |_| false), Choice::Start(8));
        let two = [session("1", 1, Class::User), session("2", 8, Class::User)];
        assert_eq!(choose(&two, |_| false), Choice::Start(9));
    }

    #[test]
    fn a_login_screen_waiting_is_shown_rather_than_another_started() {
        let sessions = [
            session("1", 1, Class::User),
            session("2", 8, Class::User),
            session("3", 10, Class::Greeter),
        ];
        assert_eq!(choose(&sessions, |_| false), Choice::Show(10));
        // Its unit started, its session not there yet.
        let starting = [session("1", 1, Class::User)];
        assert_eq!(choose(&starting, |c| c == 11), Choice::Show(11));
    }

    #[test]
    fn five_sessions_leave_no_room() {
        let mut sessions = vec![session("1", 1, Class::User)];
        for console in CONSOLES {
            sessions.push(session(&console.to_string(), console, Class::User));
        }
        assert_eq!(choose(&sessions, |_| true), Choice::NoRoom);
        // A session that ended, its processes lingering, holds nothing.
        sessions[3].closing = true;
        assert_eq!(choose(&sessions, |_| false), Choice::Start(10));
    }

    #[test]
    fn sessions_without_a_console_or_of_another_class_take_nothing() {
        let sessions = [
            session("1", 1, Class::User),
            session("2", 0, Class::User),
            session("3", 8, Class::Other),
        ];
        assert_eq!(choose(&sessions, |_| false), Choice::Start(8));
        assert!(!sessions[1].is_open_user());
        assert!(sessions[0].is_open_user());
    }
}
