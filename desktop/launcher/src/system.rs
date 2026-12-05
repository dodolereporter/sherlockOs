//! System commands: « Verrouiller », « Se déconnecter », « Redémarrer », « Éteindre ». The
//! launcher never runs them itself: it hands them to a `Session`, which `Systemd` implements
//! with `loginctl` and `systemctl`, run directly, without a shell. Tests use a fake one.

use std::ffi::OsString;
use std::process::Stdio;
use std::time::{Duration, Instant};

use sherlock_ui::launcher::{Glyph, text};

use crate::launch::LaunchError;
use crate::search::fold;
use crate::source::{Action, Command, Hit, Power, Query, Source, Tile};

/// The script that switches between the desktop and the game mode (ADR 0062).
pub const MODE_PROGRAM: &str = "sherlockos-mode";

/// `sherlockos-mode`, when it is installed beside the session's programs (the folder `var`
/// gives for `SHERLOCKOS_BIN`): without it the game mode is not offered.
pub fn game_mode_program(var: impl Fn(&str) -> Option<OsString>) -> Option<std::path::PathBuf> {
    var("SHERLOCKOS_BIN")
        .map(|dir| std::path::Path::new(&dir).join(MODE_PROGRAM))
        .filter(|path| path.is_file())
}

/// What runs a session command.
pub trait Session: Send + Sync {
    fn run(&self, power: Power) -> Result<(), LaunchError>;
}

/// The session through systemd: `loginctl` for the session, `systemctl` for the machine. The
/// session is `$XDG_SESSION_ID`, else the caller's (an empty id, as `loginctl` documents it).
#[derive(Debug, Clone, Default)]
pub struct Systemd {
    pub session_id: Option<String>,
}

impl Systemd {
    pub fn from_env() -> Self {
        Self {
            session_id: std::env::var("XDG_SESSION_ID")
                .ok()
                .filter(|id| !id.is_empty()),
        }
    }

    /// The command for `power`, built and not run.
    pub fn command(&self, power: Power) -> Command {
        let session = || OsString::from(self.session_id.clone().unwrap_or_default());
        let (program, args) = match power {
            Power::Lock => ("loginctl", vec!["lock-session".into(), session()]),
            Power::LogOut => ("loginctl", vec!["terminate-session".into(), session()]),
            Power::Reboot => ("systemctl", vec!["reboot".into()]),
            Power::PowerOff => ("systemctl", vec!["poweroff".into()]),
            Power::GameMode => {
                let program = game_mode_program(|key| std::env::var_os(key))
                    .unwrap_or_else(|| MODE_PROGRAM.into());
                return Command {
                    program: program.into_os_string(),
                    args: vec!["game".into()],
                    dir: None,
                    app: None,
                };
            }
        };
        Command {
            program: program.into(),
            args,
            dir: None,
            app: None,
        }
    }
}

/// How long a session command is waited for: what logind or polkit refuse, they refuse at once.
/// A command still running past it (polkit asking for a password, the machine going down) is
/// left to end on its own, reaped by a thread.
pub const REFUSAL_WAIT: Duration = Duration::from_millis(300);

/// The longest refusal kept, in bytes.
const MAX_REFUSAL: u64 = 512;

impl Session for Systemd {
    /// Runs the command and reads its exit code for `REFUSAL_WAIT`: a refusal (another session
    /// open, polkit) is an error with its reason, which the bar shows under its buttons,
    /// instead of nothing at all.
    fn run(&self, power: Power) -> Result<(), LaunchError> {
        run_waiting(&self.command(power), REFUSAL_WAIT)
    }
}

/// Runs `command` without a shell, then waits `wait` at most for its answer.
pub fn run_waiting(command: &Command, wait: Duration) -> Result<(), LaunchError> {
    use std::io::Read;
    let program = || command.program.to_string_lossy().into_owned();
    let mut child = std::process::Command::new(&command.program)
        .args(&command.args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| LaunchError::Spawn {
            program: program(),
            source,
        })?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                let mut detail = String::new();
                if let Some(stderr) = child.stderr.take() {
                    let _ = stderr.take(MAX_REFUSAL).read_to_string(&mut detail);
                }
                let detail = match detail.trim() {
                    "" => status.to_string(),
                    text => text.to_owned(),
                };
                return Err(LaunchError::Refused {
                    program: program(),
                    detail,
                });
            }
            Ok(None) if start.elapsed() < wait => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => break,
            Err(source) => {
                return Err(LaunchError::Spawn {
                    program: program(),
                    source,
                });
            }
        }
    }
    // Still running: reaped when it ends, without holding the caller.
    let reaper = std::thread::Builder::new()
        .name(String::from("session-command"))
        .spawn(move || {
            let _ = child.wait();
        });
    if let Err(error) = reaper {
        tracing::warn!(%error, "cannot wait for the session command");
    }
    Ok(())
}

/// No session: every command is refused. The launcher's default until one is given.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoSession;

impl Session for NoSession {
    fn run(&self, power: Power) -> Result<(), LaunchError> {
        Err(LaunchError::Spawn {
            program: format!("{power:?}"),
            source: std::io::Error::other("no session to run it"),
        })
    }
}

/// Where the system section goes: before the files when a command is found by its name,
/// after them when it is only found by a keyword (`crate::arrange` holds one of each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    ByName,
    ByKeyword,
}

/// The four commands, a source. A command is offered only when the query starts its name as
/// shown (« se d », « étein ») or is one of its keywords in full (`logout`): a query that only
/// looks like one (« logo », « déco ») offers nothing.
#[derive(Debug, Clone)]
pub struct System {
    placement: Placement,
    /// Each command, its folded name and its keywords.
    commands: Vec<(Power, String, Vec<&'static str>)>,
}

impl System {
    /// The commands of this session: « Mode jeu » only when `sherlockos-mode` is installed.
    pub fn new(placement: Placement) -> Self {
        let game = game_mode_program(|key| std::env::var_os(key)).is_some();
        Self::with_game_mode(placement, game)
    }

    /// The commands, with « Mode jeu » when `game_mode`.
    pub fn with_game_mode(placement: Placement, game_mode: bool) -> Self {
        let command = |power| {
            let (title, _, _) = describe(power);
            let words = match power {
                Power::Lock => text::LOCK_WORDS,
                Power::LogOut => text::LOG_OUT_WORDS,
                Power::Reboot => text::REBOOT_WORDS,
                Power::PowerOff => text::POWER_OFF_WORDS,
                Power::GameMode => text::GAME_MODE_WORDS,
            };
            (power, fold(title), words.get().split_whitespace().collect())
        };
        Self {
            placement,
            commands: [Power::Lock, Power::LogOut, Power::Reboot, Power::PowerOff]
                .into_iter()
                .chain(game_mode.then_some(Power::GameMode))
                .map(command)
                .collect(),
        }
    }
}

impl Default for System {
    fn default() -> Self {
        Self::new(Placement::ByName)
    }
}

/// Title, line and glyph of a command.
pub fn describe(power: Power) -> (&'static str, &'static str, Glyph) {
    match power {
        Power::Lock => (text::LOCK.get(), text::LOCK_LINE.get(), Glyph::Lock),
        Power::LogOut => (text::LOG_OUT.get(), text::LOG_OUT_LINE.get(), Glyph::LogOut),
        Power::Reboot => (text::REBOOT.get(), text::REBOOT_LINE.get(), Glyph::Reboot),
        Power::PowerOff => (
            text::POWER_OFF.get(),
            text::POWER_OFF_LINE.get(),
            Glyph::PowerOff,
        ),
        Power::GameMode => (
            text::GAME_MODE.get(),
            text::GAME_MODE_LINE.get(),
            Glyph::Gamepad,
        ),
    }
}

impl Source for System {
    fn section(&self) -> &'static str {
        text::SYSTEM.get()
    }

    /// The commands found by their name first, then those found by a keyword, each in the
    /// order written. The whole list goes to the placement it calls for, the other one has
    /// none.
    fn search(&self, query: &Query, limit: usize) -> Vec<Hit> {
        let wanted = query.terms.join(" ");
        if wanted.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<(Placement, Power)> = self
            .commands
            .iter()
            .filter_map(|(power, name, words)| {
                if name.starts_with(&wanted) {
                    Some((Placement::ByName, *power))
                } else {
                    words
                        .contains(&wanted.as_str())
                        .then_some((Placement::ByKeyword, *power))
                }
            })
            .collect();
        found.sort_by_key(|(placement, _)| *placement != Placement::ByName);
        let placement = found.first().map(|(p, _)| *p);
        if placement != Some(self.placement) {
            return Vec::new();
        }
        found
            .into_iter()
            .take(limit)
            .map(|(_, power)| {
                let (title, line, glyph) = describe(power);
                Hit {
                    title: title.to_owned(),
                    subtitle: Some(line.to_owned()),
                    tile: Tile::Glyph(glyph),
                    app: None,
                    action: Action::Session(power),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod refusal_tests {
    use super::*;

    fn sh(script: &str) -> Command {
        Command {
            program: "sh".into(),
            args: vec!["-c".into(), script.into()],
            dir: None,
            app: None,
        }
    }

    #[test]
    fn a_refusal_is_read_and_a_long_command_is_not_waited_for() {
        // Its children would hold a copy of the lock of `instance`'s tests (`crate::PROCESSES`).
        let _processes = crate::processes();
        assert!(run_waiting(&sh("exit 0"), REFUSAL_WAIT).is_ok());
        let refused = run_waiting(
            &sh("echo 'Access denied' >&2; exit 1"),
            Duration::from_secs(5),
        );
        let Err(LaunchError::Refused { detail, .. }) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(detail, "Access denied");
        // Polkit asking for a password, the machine going down: not waited for.
        let start = Instant::now();
        assert!(run_waiting(&sh("sleep 30"), Duration::from_millis(100)).is_ok());
        assert!(start.elapsed() < Duration::from_secs(5));
        assert!(matches!(
            run_waiting(&sh("exit 0").with_program("/no/such/program"), REFUSAL_WAIT),
            Err(LaunchError::Spawn { .. })
        ));
    }

    impl Command {
        fn with_program(mut self, program: &str) -> Self {
            self.program = program.into();
            self
        }
    }
}

#[cfg(test)]
mod game_mode_tests {
    use super::*;

    fn titles(system: &System, query: &str) -> Vec<String> {
        system
            .search(&Query::new(query), 10)
            .into_iter()
            .map(|h| h.title)
            .collect()
    }

    #[test]
    fn game_mode_is_found_by_its_words_only_when_it_is_installed() {
        let with = System::with_game_mode(Placement::ByKeyword, true);
        for word in ["jeu", "jeux", "game", "games", "steam"] {
            assert_eq!(titles(&with, word), [text::GAME_MODE.get()], "{word}");
        }
        let without = System::with_game_mode(Placement::ByKeyword, false);
        assert!(titles(&without, "jeu").is_empty());
        assert!(titles(&without, "steam").is_empty());
    }

    #[test]
    fn game_mode_is_found_by_its_name_and_asks_to_confirm() {
        let system = System::with_game_mode(Placement::ByName, true);
        assert_eq!(titles(&system, "mode"), [text::GAME_MODE.get()]);
        assert!(Power::GameMode.needs_confirmation());
    }

    #[test]
    fn game_mode_runs_the_script_beside_the_session_programs() {
        let dir = std::env::temp_dir().join(format!("launcher-mode-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let var = |_: &str| Some(dir.clone().into_os_string());
        assert_eq!(game_mode_program(var), None);
        let script = dir.join(MODE_PROGRAM);
        let _ = std::fs::write(&script, "");
        assert_eq!(game_mode_program(var), Some(script));
        let _ = std::fs::remove_dir_all(&dir);
        let command = Systemd::default().command(Power::GameMode);
        assert!(command.program.to_string_lossy().ends_with(MODE_PROGRAM));
        assert_eq!(command.args, ["game"]);
    }
}
