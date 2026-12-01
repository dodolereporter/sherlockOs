//! Starting an application of the session (lot D-53, `docs/app-logs.md`): each one in a systemd
//! scope of its own, its output in the user's journal under its name.
//!
//! The dock, the launcher, the applications view, the bar, Evidence, Control Room, the
//! compositor's Super + comma and `sherlockos-autostart` start applications through `command`.
//! They used to give them no standard output nor error: nothing an application said was kept.
//!
//! What `command` builds depends on what the session has:
//!
//! - The user's systemd manager (its private socket in `$XDG_RUNTIME_DIR/systemd/`),
//!   `systemd-run` and `systemd-cat`: `systemd-run --user --scope` in the unit
//!   `app-sherlockos-<id>-<random>.scope`, then `systemd-cat --identifier=<id>`, then the
//!   application. Both execute the next program in place: the process id the caller gets is the
//!   application's. The scope is the cgroup of the application and of everything it starts, as
//!   GNOME and KDE do (systemd's "Desktop Environments" page): it no longer belongs to the
//!   program that started it, `systemctl --user stop` ends all of it, and journald tags each
//!   line with the unit.
//! - journald alone: the standard output and error connected to its stream socket, as
//!   `sd_journal_stream_fd(3)` does, under the same identifier.
//! - Neither (the tests, a session without systemd): no output, as before.
//!
//! The standard output is logged as info, the standard error as warning, as GLib does for the
//! applications GNOME starts. `SHERLOCKOS_APP_SCOPES=0` leaves the scopes out, the journal kept.

use std::ffi::{OsStr, OsString};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

/// journald's stream socket.
pub const JOURNAL_SOCKET: &str = "/run/systemd/journal/stdout";
/// The launcher's part of the unit names, as `gnome` or `kde` in theirs.
pub const LAUNCHER: &str = "sherlockos";
/// Set to `0`, applications start without a scope of their own; their output still goes to the
/// journal.
pub const SCOPES_VAR: &str = "SHERLOCKOS_APP_SCOPES";
/// syslog's priorities of the standard output and of the standard error.
pub const INFO: u8 = 6;
pub const WARNING: u8 = 4;

/// How this session starts its applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// In a scope of the user's systemd manager, through `systemd-run` then `systemd-cat`.
    Scope {
        systemd_run: PathBuf,
        systemd_cat: PathBuf,
        /// Where what `systemd-run` itself says (a refusal) goes.
        journal: PathBuf,
    },
    /// The standard output and error on journald's stream socket at this path.
    Journal(PathBuf),
    /// No output.
    Nothing,
}

impl Way {
    /// What this session has.
    pub fn detect() -> Self {
        Self::detect_with(|key| std::env::var_os(key), Path::new(JOURNAL_SOCKET))
    }

    /// What a session with the environment `var` and journald's socket at `journal` has.
    pub fn detect_with(var: impl Fn(&str) -> Option<OsString>, journal: &Path) -> Self {
        if !is_socket(journal) {
            return Self::Nothing;
        }
        let manager = var("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .is_some_and(|dir| is_socket(&dir.join("systemd/private")));
        let wanted = var(SCOPES_VAR).is_none_or(|value| value != "0");
        let path = var("PATH").unwrap_or_default();
        if manager
            && wanted
            && let Some(systemd_run) = find(&path, "systemd-run")
            && let Some(systemd_cat) = find(&path, "systemd-cat")
        {
            return Self::Scope {
                systemd_run,
                systemd_cat,
                journal: journal.to_owned(),
            };
        }
        Self::Journal(journal.to_owned())
    }

    /// The command that starts `program` as the application `id`: its desktop file id, or the
    /// program's name when it has none. The caller adds the arguments, the environment, the
    /// folder and the standard input, then spawns it.
    ///
    /// A program that cannot be run is started without a scope: its spawn fails at once, as
    /// it did, rather than `systemd-run` failing later where the caller does not see it.
    pub fn command(&self, id: &str, program: impl AsRef<OsStr>) -> Command {
        let name = name(id);
        let program = program.as_ref();
        match self {
            Self::Scope {
                systemd_run,
                systemd_cat,
                journal,
            } if crate::entry::is_executable(&program.to_string_lossy()) => {
                let mut command = Command::new(systemd_run);
                command
                    .args(["--user", "--scope", "--quiet", "--collect"])
                    .arg(format!("--unit={}", unit(&name, random())))
                    .arg(format!("--description={name}"))
                    .arg("--")
                    .arg(systemd_cat)
                    .arg(format!("--identifier={name}"))
                    .arg(format!("--priority={}", priority_name(INFO)))
                    .arg(format!("--stderr-priority={}", priority_name(WARNING)))
                    .args(["--level-prefix=false", "--"])
                    .arg(program)
                    .stdout(Stdio::null())
                    .stderr(stream(journal, &name, WARNING));
                command
            }
            Self::Scope { journal, .. } | Self::Journal(journal) => {
                let mut command = Command::new(program);
                command
                    .stdout(stream(journal, &name, INFO))
                    .stderr(stream(journal, &name, WARNING));
                command
            }
            Self::Nothing => {
                let mut command = Command::new(program);
                command.stdout(Stdio::null()).stderr(Stdio::null());
                command
            }
        }
    }
}

/// The command that starts `program` as the application `id` in this session (`Way::command`).
pub fn command(id: &str, program: impl AsRef<OsStr>) -> Command {
    Way::detect().command(id, program)
}

/// The application's name in the journal: its desktop file id without `.desktop`, or the
/// program's file name; never empty, never a line break.
pub fn name(id: &str) -> String {
    let base = id.rsplit('/').next().unwrap_or(id);
    let base = base.strip_suffix(".desktop").unwrap_or(base);
    let name: String = base.chars().filter(|c| !c.is_control()).collect();
    match name.trim() {
        "" => String::from("app"),
        name => name.to_owned(),
    }
}

/// The unit of an application, without `.scope`: `app-sherlockos-<name>-<random>`, the name
/// escaped as `systemd-escape` does (a dash is `\x2d`, so that the name reads back).
pub fn unit(name: &str, random: u32) -> String {
    let mut escaped = String::new();
    for byte in name.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b':' | b'_' | b'.' => {
                escaped.push(char::from(byte));
            }
            _ => escaped.push_str(&format!("\\x{byte:02x}")),
        }
    }
    // A unit name holds 255 bytes at most, `.scope` included.
    escaped.truncate(200);
    format!("app-{LAUNCHER}-{escaped}-{random:08x}")
}

/// The first lines of a journal stream (`sd_journal_stream_fd(3)`): the identifier, no unit,
/// the priority, no `<N>` prefixes, nothing copied to syslog, the kernel log or the console.
pub fn header(name: &str, priority: u8) -> String {
    format!("{name}\n\n{priority}\n0\n0\n0\n0\n")
}

/// A stream of journald at `socket` for `name`, or nothing when it cannot be had.
fn stream(socket: &Path, name: &str, priority: u8) -> Stdio {
    match connect(socket, name, priority) {
        Ok(stream) => Stdio::from(OwnedFd::from(stream)),
        Err(_) => Stdio::null(),
    }
}

/// Connects to journald's stream socket at `socket` as `name`.
pub fn connect(socket: &Path, name: &str, priority: u8) -> io::Result<UnixStream> {
    let mut stream = UnixStream::connect(socket)?;
    stream.write_all(header(name, priority).as_bytes())?;
    // journald never writes back.
    stream.shutdown(std::net::Shutdown::Read)?;
    Ok(stream)
}

/// `systemd-cat`'s name of a priority.
fn priority_name(priority: u8) -> &'static str {
    match priority {
        INFO => "info",
        WARNING => "warning",
        _ => "notice",
    }
}

fn is_socket(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.file_type().is_socket())
}

/// `program` in the folders of `path`, an executable file.
fn find(path: &OsStr, program: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|dir| dir.join(program))
        .find(|candidate| crate::entry::is_executable(&candidate.to_string_lossy()))
}

/// A different number for each launch, so that two windows of an application get two units.
fn random() -> u32 {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let mut hasher = std::hash::RandomState::new().build_hasher();
    hasher.write_u64(COUNT.fetch_add(1, Ordering::Relaxed));
    hasher.write_u32(std::process::id());
    if let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        hasher.write_u128(now.as_nanos());
    }
    // The low half of the hash.
    hasher.finish() as u32
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    use super::*;

    fn scratch(what: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("app-launch-{what}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn script(path: &Path, text: &str) {
        std::fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn an_application_is_named_by_its_desktop_id_or_its_program() {
        assert_eq!(name("org.kde.konsole.desktop"), "org.kde.konsole");
        assert_eq!(name("firefox"), "firefox");
        assert_eq!(name("/usr/bin/xdg-open"), "xdg-open");
        assert_eq!(name("bad\nname.desktop"), "badname");
        assert_eq!(name(""), "app");
        assert_eq!(name(".desktop"), "app");
    }

    #[test]
    fn the_unit_escapes_the_name_as_systemd_does() {
        assert_eq!(
            unit("org.kde.konsole", 0x2a),
            "app-sherlockos-org.kde.konsole-0000002a"
        );
        assert_eq!(
            unit("code-oss", 0xdead_beef),
            "app-sherlockos-code\\x2doss-deadbeef"
        );
        assert_eq!(
            unit("a b/é", 1),
            "app-sherlockos-a\\x20b\\x2f\\xc3\\xa9-00000001"
        );
        assert!(unit(&"x".repeat(400), 1).len() < 250);
        assert_ne!(random(), random(), "two launches, two units");
    }

    #[test]
    fn the_way_follows_what_the_session_has() {
        let dir = scratch("detect");
        let journal = dir.join("stdout");
        let runtime = dir.join("runtime");
        std::fs::create_dir_all(runtime.join("systemd")).unwrap();
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        script(&bin.join("systemd-run"), "exit 0");
        script(&bin.join("systemd-cat"), "exit 0");
        let env = |scopes: Option<&'static str>| {
            let (runtime, bin) = (runtime.clone(), bin.clone());
            move |key: &str| match key {
                "XDG_RUNTIME_DIR" => Some(runtime.clone().into_os_string()),
                "PATH" => Some(bin.clone().into_os_string()),
                SCOPES_VAR => scopes.map(OsString::from),
                _ => None,
            }
        };
        assert_eq!(Way::detect_with(env(None), &journal), Way::Nothing);
        let _journald = UnixListener::bind(&journal).unwrap();
        // journald, but no manager.
        assert_eq!(
            Way::detect_with(env(None), &journal),
            Way::Journal(journal.clone())
        );
        let _manager = UnixListener::bind(runtime.join("systemd/private")).unwrap();
        assert_eq!(
            Way::detect_with(env(None), &journal),
            Way::Scope {
                systemd_run: bin.join("systemd-run"),
                systemd_cat: bin.join("systemd-cat"),
                journal: journal.clone(),
            }
        );
        assert_eq!(
            Way::detect_with(env(Some("0")), &journal),
            Way::Journal(journal.clone()),
            "scopes turned off"
        );
        std::fs::remove_file(bin.join("systemd-cat")).unwrap();
        assert_eq!(
            Way::detect_with(env(None), &journal),
            Way::Journal(journal.clone()),
            "no systemd-cat"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_scope_runs_systemd_run_then_systemd_cat_then_the_application() {
        let way = Way::Scope {
            systemd_run: "/usr/bin/systemd-run".into(),
            systemd_cat: "/usr/bin/systemd-cat".into(),
            journal: "/nonexistent/stdout".into(),
        };
        let mut command = way.command("org.example.Editor.desktop", "sh");
        command.arg("--new");
        assert_eq!(command.get_program(), "/usr/bin/systemd-run");
        let args: Vec<_> = command.get_args().map(|a| a.to_string_lossy()).collect();
        assert_eq!(args[..4], ["--user", "--scope", "--quiet", "--collect"]);
        assert!(
            args[4].starts_with("--unit=app-sherlockos-org.example.Editor-"),
            "{}",
            args[4]
        );
        assert_eq!(
            args[5..],
            [
                "--description=org.example.Editor",
                "--",
                "/usr/bin/systemd-cat",
                "--identifier=org.example.Editor",
                "--priority=info",
                "--stderr-priority=warning",
                "--level-prefix=false",
                "--",
                "sh",
                "--new",
            ]
        );
    }

    #[test]
    fn a_program_that_cannot_run_fails_at_once_without_a_scope() {
        let way = Way::Scope {
            systemd_run: "/usr/bin/systemd-run".into(),
            systemd_cat: "/usr/bin/systemd-cat".into(),
            journal: "/nonexistent/stdout".into(),
        };
        let mut command = way.command("missing", "/nonexistent/program");
        assert_eq!(command.get_program(), "/nonexistent/program");
        assert!(command.spawn().is_err());
    }

    #[test]
    fn through_the_scope_the_application_runs_with_its_arguments() {
        let dir = scratch("scope");
        // Stand-ins that run what follows their `--`, as the real ones do once ready.
        let run_rest = "while [ \"$1\" != -- ]; do shift; done; shift; exec \"$@\"";
        script(&dir.join("systemd-run"), run_rest);
        script(&dir.join("systemd-cat"), run_rest);
        let way = Way::Scope {
            systemd_run: dir.join("systemd-run"),
            systemd_cat: dir.join("systemd-cat"),
            journal: dir.join("missing"),
        };
        let marker = dir.join("ran");
        let mut command = way.command("sample.desktop", "sh");
        command.args(["-c", "printf '%s' \"$1\" > \"$2\"", "sh", "one arg"]);
        command.arg(&marker);
        assert!(command.status().unwrap().success());
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "one arg");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn without_a_manager_the_output_reaches_the_journal_under_the_name() {
        let dir = scratch("journal");
        let socket = dir.join("stdout");
        let listener = UnixListener::bind(&socket).unwrap();
        let mut command = Way::Journal(socket).command("org.example.Editor.desktop", "sh");
        command.args(["-c", "echo said; echo failed >&2"]);
        assert!(command.status().unwrap().success());
        // The command keeps its copies of the streams until it goes.
        drop(command);
        let read = || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut text = String::new();
            stream.read_to_string(&mut text).unwrap();
            text
        };
        // The standard output was connected first.
        assert_eq!(read(), "org.example.Editor\n\n6\n0\n0\n0\n0\nsaid\n");
        assert_eq!(read(), "org.example.Editor\n\n4\n0\n0\n0\n0\nfailed\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn without_journald_the_application_still_starts() {
        let mut command = Way::Nothing.command("true", "true");
        assert!(command.status().unwrap().success());
        let mut command = Way::Journal("/nonexistent/stdout".into()).command("true", "true");
        assert!(command.status().unwrap().success());
    }
}
