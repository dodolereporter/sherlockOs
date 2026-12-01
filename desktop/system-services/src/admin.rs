//! Powering off or restarting while other people's sessions are open (ADR 0056, amended
//! 2026-12-01). SherlockOS's polkit rule makes logind's `power-off-multiple-sessions` and
//! `reboot-multiple-sessions` ask an administrator's password. In the desktop, the session's
//! polkit agent asks it; on the lock screen and the login screen, which no agent can draw over,
//! the screen asks it itself, then hands it to this module: a polkit authentication agent of
//! this process only, registered for the time of one call to logind, which answers polkit's
//! question with that password through polkit's helper. Nothing is checked here: PAM, through
//! polkit's helper, says whether the password is right.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

use crate::secret::Secret;
use crate::{Problem, Result};

const LOGIND: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_MANAGER: &str = "org.freedesktop.login1.Manager";
const POLKIT: &str = "org.freedesktop.PolicyKit1";
const AUTHORITY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
const AUTHORITY: &str = "org.freedesktop.PolicyKit1.Authority";
/// Where this process serves its agent.
pub const AGENT_PATH: &str = "/org/sherlockos/AdminAgent";

/// What the machine does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    PowerOff,
    Reboot,
}

impl Leave {
    fn method(self) -> &'static str {
        match self {
            Self::PowerOff => "PowerOff",
            Self::Reboot => "Reboot",
        }
    }

    fn can(self) -> &'static str {
        match self {
            Self::PowerOff => "CanPowerOff",
            Self::Reboot => "CanReboot",
        }
    }
}

/// The system bus, where logind and polkit are.
pub fn system() -> Result<Connection> {
    Ok(Connection::system()?)
}

/// Whether logind lets this process power off or restart: `yes`, or `challenge` when it wants
/// an administrator's password (other people's sessions open), `no`, `na`.
pub fn can(bus: &Connection, leave: Leave) -> Result<String> {
    let reply = bus.call_method(
        Some(LOGIND),
        LOGIND_PATH,
        Some(LOGIND_MANAGER),
        leave.can(),
        &(),
    )?;
    Ok(reply.body().deserialize()?)
}

/// How polkit's helper is reached: its socket (polkit 126 and later, `polkit-agent-helper.socket`),
/// or its program, set-user-id, given the user's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Helper {
    Socket(PathBuf),
    Program(PathBuf),
}

impl Helper {
    /// The socket when it is there, the program otherwise.
    pub fn system() -> Self {
        let socket = PathBuf::from("/run/polkit/agent-helper.socket");
        match socket.exists() {
            true => Self::Socket(socket),
            false => Self::Program(PathBuf::from("/usr/lib/polkit-1/polkit-agent-helper-1")),
        }
    }
}

/// How long polkit's helper may take: PAM waits 3 s after a wrong password (pam_faildelay).
const HELPER_TIMEOUT: Duration = Duration::from_secs(30);

/// Answers polkit's question for `user`, `cookie` given, with `password` (the helper's lines,
/// `polkitagentsession.c`): `true` when the helper says SUCCESS.
pub fn answer(
    helper: &Helper,
    user: &str,
    cookie: &str,
    password: &Secret,
) -> std::io::Result<bool> {
    match helper {
        Helper::Socket(path) => {
            let stream = UnixStream::connect(path)?;
            stream.set_read_timeout(Some(HELPER_TIMEOUT))?;
            let mut writer = stream.try_clone()?;
            writer.write_all(format!("{user}\n{cookie}\n").as_bytes())?;
            converse(BufReader::new(stream), writer, password)
        }
        Helper::Program(path) => {
            let mut child = Command::new(path)
                .arg(user)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
                return Err(std::io::Error::other("the helper has no pipes"));
            };
            stdin.write_all(format!("{cookie}\n").as_bytes())?;
            let answered = converse(BufReader::new(stdout), stdin, password);
            let _ = child.wait();
            answered
        }
    }
}

/// The helper's conversation: a hidden prompt gets the password, a visible one the same (PAM
/// asks nothing else of an administrator here), the messages are logged.
fn converse(
    mut lines: impl BufRead,
    mut writer: impl Write,
    password: &Secret,
) -> std::io::Result<bool> {
    let mut line = String::new();
    loop {
        line.clear();
        if lines.read_line(&mut line)? == 0 {
            return Ok(false);
        }
        let line = line.trim_end();
        if line.starts_with("PAM_PROMPT_ECHO_OFF") || line.starts_with("PAM_PROMPT_ECHO_ON") {
            // One buffer of its exact size, wiped once sent.
            let answer = Secret::new(format!("{}\n", password.as_str()));
            writer.write_all(answer.as_str().as_bytes())?;
        } else if let Some(text) = line.strip_prefix("PAM_ERROR_MSG ") {
            tracing::info!(text, "polkit's helper");
        } else if line.starts_with("PAM_TEXT_INFO") {
            continue;
        } else if line.starts_with("SUCCESS") {
            return Ok(true);
        } else {
            // FAILURE, or anything unknown.
            return Ok(false);
        }
    }
}

/// The agent of this process: the password, used once, and the user it is for.
struct Agent {
    password: Mutex<Option<Secret>>,
    /// The administrator to authenticate: this uid when polkit lists it, else polkit's first.
    preferred: Option<u32>,
    helper: Helper,
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    async fn begin_authentication(
        &self,
        action_id: String,
        _message: String,
        _icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) -> zbus::fdo::Result<()> {
        let uids: Vec<u32> = identities
            .iter()
            .filter(|(kind, _)| kind == "unix-user")
            .filter_map(|(_, details)| details.get("uid").and_then(|v| u32::try_from(v).ok()))
            .collect();
        let uid = self
            .preferred
            .filter(|p| uids.contains(p))
            .or_else(|| uids.first().copied())
            .ok_or_else(|| zbus::fdo::Error::Failed("no administrator to ask".into()))?;
        let user = user_name(uid)
            .ok_or_else(|| zbus::fdo::Error::Failed(format!("no account for uid {uid}")))?;
        let password = self
            .password
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("poisoned".into()))?
            .take()
            .ok_or_else(|| zbus::fdo::Error::Failed("the password was used".into()))?;
        tracing::info!(action_id, user, "an administrator's password for polkit");
        let helper = self.helper.clone();
        // On a thread of its own: PAM may take seconds, and the bus goes on meanwhile.
        let (sender, receiver) = futures::channel::oneshot::channel();
        let spawned = std::thread::Builder::new()
            .name("polkit-helper".into())
            .spawn(move || {
                let _ = sender.send(answer(&helper, &user, &cookie, &password));
            });
        if let Err(err) = spawned {
            return Err(zbus::fdo::Error::Failed(err.to_string()));
        }
        match receiver.await {
            Ok(Ok(true)) => Ok(()),
            Ok(Ok(false)) => Err(zbus::fdo::Error::AuthFailed("wrong password".into())),
            Ok(Err(err)) => Err(zbus::fdo::Error::Failed(format!("polkit's helper: {err}"))),
            Err(_) => Err(zbus::fdo::Error::Failed("no answer".into())),
        }
    }

    fn cancel_authentication(&self, _cookie: String) {
        if let Ok(mut password) = self.password.lock() {
            *password = None;
        }
    }
}

/// The login name of `uid`, from the password database.
fn user_name(uid: u32) -> Option<String> {
    let mut buffer = vec![0u8; 4096];
    // SAFETY: plain data, zeroed, then filled by `getpwuid_r`.
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut found: *mut libc::passwd = std::ptr::null_mut();
    // SAFETY: every pointer is valid for the call, the buffer's length is its own.
    let status = unsafe {
        libc::getpwuid_r(
            uid,
            &mut entry,
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            &mut found,
        )
    };
    if status != 0 || found.is_null() || entry.pw_name.is_null() {
        return None;
    }
    // SAFETY: `pw_name` points into `buffer`, a C string `getpwuid_r` wrote.
    let name = unsafe { std::ffi::CStr::from_ptr(entry.pw_name) };
    name.to_str().ok().map(str::to_owned)
}

/// When this process started, in clock ticks since boot (`/proc/self/stat`, field 22): polkit
/// names a process by its pid and that time.
fn start_time() -> Option<u64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // After the name, which ends with the last ')'; the state is field 3.
    let rest = stat.rsplit_once(')')?.1;
    rest.split_whitespace().nth(19)?.parse().ok()
}

/// This process, as polkit names it.
fn subject() -> Result<(&'static str, HashMap<&'static str, Value<'static>>)> {
    let start = start_time().ok_or_else(|| Problem::Failed("no start time".into()))?;
    // SAFETY: getuid cannot fail.
    let uid = unsafe { libc::getuid() };
    let details = HashMap::from([
        ("pid", Value::from(std::process::id())),
        ("start-time", Value::from(start)),
        ("uid", Value::from(i32::try_from(uid).unwrap_or(-1))),
    ]);
    Ok(("unix-process", details))
}

/// Powers off or restarts with an administrator's password: an agent of this process answers
/// polkit with `password` (for `preferred` when polkit lists them) while logind is asked.
/// `Refused` when the password is wrong or the administrator is not allowed.
pub fn leave_as_admin(
    bus: &Connection,
    leave: Leave,
    password: Secret,
    preferred: Option<u32>,
    helper: Helper,
) -> Result<()> {
    let agent = Agent {
        password: Mutex::new(Some(password)),
        preferred,
        helper,
    };
    bus.object_server().at(AGENT_PATH, agent)?;
    let subject = subject()?;
    let registered = bus.call_method(
        Some(POLKIT),
        AUTHORITY_PATH,
        Some(AUTHORITY),
        "RegisterAuthenticationAgent",
        &(&subject, "", AGENT_PATH),
    );
    let left = registered.map_err(Problem::from).and_then(|_| {
        bus.call_method(
            Some(LOGIND),
            LOGIND_PATH,
            Some(LOGIND_MANAGER),
            leave.method(),
            &(true,),
        )
        .map(drop)
        .map_err(Problem::from)
    });
    let _ = bus.call_method(
        Some(POLKIT),
        AUTHORITY_PATH,
        Some(AUTHORITY),
        "UnregisterAuthenticationAgent",
        &(&subject, AGENT_PATH),
    );
    let _ = bus.object_server().remove::<Agent, _>(AGENT_PATH);
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_answers_the_prompt_and_success_is_read() {
        let lines = "PAM_TEXT_INFO hello\nPAM_PROMPT_ECHO_OFF Password: \nSUCCESS\n";
        let mut sent = Vec::new();
        let ok = converse(
            lines.as_bytes(),
            &mut sent,
            &Secret::new("motdepasse".into()),
        )
        .unwrap();
        assert!(ok);
        assert_eq!(sent, b"motdepasse\n");
        let refused = "PAM_PROMPT_ECHO_OFF Password: \nPAM_ERROR_MSG nope\nFAILURE\n";
        assert!(!converse(refused.as_bytes(), Vec::new(), &Secret::new("x".into())).unwrap());
        // A helper that leaves without a word, or says anything else, is a failure.
        assert!(!converse("".as_bytes(), Vec::new(), &Secret::new("x".into())).unwrap());
        assert!(!converse("WHAT\n".as_bytes(), Vec::new(), &Secret::new("x".into())).unwrap());
    }

    #[test]
    fn this_process_is_named_by_its_pid_and_start_time() {
        let (kind, details) = subject().unwrap();
        assert_eq!(kind, "unix-process");
        assert_eq!(details["pid"], Value::from(std::process::id()));
        assert!(start_time().unwrap() > 0);
        assert_eq!(user_name(0).as_deref(), Some("root"));
    }
}
