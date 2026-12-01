//! The « Sécurité » page's view of `sherlockos-secure-boot` (ADR 0059, `docs/secure-boot.md`):
//! the state its `status` prints, which any user may read; « Activer le Secure Boot »
//! (`setup`), « Déverrouiller avec la puce TPM » (`tpm-enroll`, the disk's password on its
//! standard input) and « Retirer » (`tpm-remove`), each through `pkexec` (polkit asks the
//! administrator's password each time); « Ouvrir les réglages du firmware », `systemctl reboot
//! --firmware-setup`. Every call runs off the interface thread.

use std::ffi::OsString;
use std::io::Write;
use std::process::{Command, Stdio};

use iced::Task;

/// The programs the page runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub tool: OsString,
    pub pkexec: OsString,
    pub systemctl: OsString,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            tool: OsString::from("/usr/bin/sherlockos-secure-boot"),
            pkexec: OsString::from("pkexec"),
            systemctl: OsString::from("systemctl"),
        }
    }
}

/// Secure Boot as the firmware says it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SecureBoot {
    On,
    #[default]
    Off,
    /// Not started through UEFI, or a firmware without Secure Boot.
    Unsupported,
}

/// What `sherlockos-secure-boot status` prints.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub secure_boot: SecureBoot,
    /// The firmware has no platform key: keys can be enrolled.
    pub setup_mode: bool,
    /// This machine's chain is set up: GRUB with its key, everything signed.
    pub chain: bool,
    pub keys_enrolled: bool,
    pub tpm2: bool,
    pub encrypted: bool,
    pub token: bool,
}

impl Status {
    /// Secure Boot on with this machine's keys: what the TPM may be sealed to.
    pub fn ours(&self) -> bool {
        self.secure_boot == SecureBoot::On && self.chain && self.keys_enrolled
    }
}

/// Reads the `key=value` lines of `status`; a key missing keeps its default.
pub fn parse(text: &str) -> Status {
    let mut status = Status::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let yes = value.trim() == "yes";
        match key.trim() {
            "secure_boot" => {
                status.secure_boot = match value.trim() {
                    "on" => SecureBoot::On,
                    "unsupported" => SecureBoot::Unsupported,
                    _ => SecureBoot::Off,
                }
            }
            "setup_mode" => status.setup_mode = yes,
            "chain" => status.chain = yes,
            "keys_enrolled" => status.keys_enrolled = yes,
            "tpm2" => status.tpm2 = yes,
            "encrypted" => status.encrypted = yes,
            "tpm2_token" => status.token = yes,
            _ => {}
        }
    }
    status
}

/// What the page asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// « Activer le Secure Boot »: the keys made, everything signed, the keys enrolled.
    SetUp,
    /// « Déverrouiller avec la puce TPM »: the disk's key sealed to PCR 7.
    Seal,
    /// « Retirer »: the TPM's token taken off.
    Unseal,
    /// « Ouvrir les réglages du firmware »: a restart into them.
    Firmware,
}

/// How an action ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// polkit said no, or its window was dismissed (pkexec's 126 and 127).
    Refused,
    /// The tool refused (a wrong password, no Setup Mode) or failed.
    Failed,
}

/// The page's messages.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Read the state again.
    Read,
    Status(Option<Status>),
    /// The disk's password, typed for « Déverrouiller avec la puce TPM ».
    Password(String),
    /// A button pressed. « Activer le Secure Boot » asks to be pressed twice: the first press
    /// shows what it changes.
    Ask(Action),
    Done(Action, Outcome),
}

/// What the page shows.
#[derive(Debug, Default)]
pub struct View {
    pub paths: Paths,
    pub status: Option<Status>,
    pub password: String,
    pub running: Option<Action>,
    pub last: Option<(Action, Outcome)>,
    /// « Activer » pressed once: the second press confirms.
    pub armed: bool,
}

impl View {
    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Read => {
                let paths = self.paths.clone();
                Task::perform(async move { read(&paths) }, Msg::Status)
            }
            Msg::Status(status) => {
                self.status = status;
                Task::none()
            }
            Msg::Password(text) => {
                self.password = text.chars().take(512).collect();
                Task::none()
            }
            Msg::Ask(action) => {
                if self.running.is_some() {
                    return Task::none();
                }
                if action == Action::SetUp && !self.armed {
                    self.armed = true;
                    return Task::none();
                }
                if action == Action::Seal && self.password.is_empty() {
                    return Task::none();
                }
                self.armed = false;
                self.running = Some(action);
                self.last = None;
                let paths = self.paths.clone();
                // The password leaves the page with the call, and is not kept.
                let password = std::mem::take(&mut self.password);
                Task::perform(async move { run(&paths, action, &password) }, move |end| {
                    Msg::Done(action, end)
                })
            }
            Msg::Done(action, outcome) => {
                self.running = None;
                self.last = Some((action, outcome));
                self.update(Msg::Read)
            }
        }
    }
}

/// The state, or none when the tool is missing or failed.
pub fn read(paths: &Paths) -> Option<Status> {
    let output = Command::new(&paths.tool)
        .arg("status")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| tracing::warn!(%error, "sherlockos-secure-boot did not start"))
        .ok()?;
    if !output.status.success() {
        tracing::warn!(status = %output.status, "sherlockos-secure-boot status failed");
        return None;
    }
    Some(parse(&String::from_utf8_lossy(&output.stdout)))
}

/// The arguments of an action's program.
pub fn command(paths: &Paths, action: Action) -> (OsString, Vec<OsString>) {
    let tool = |what: &str| {
        let args = vec![paths.tool.clone(), OsString::from(what)];
        (paths.pkexec.clone(), args)
    };
    match action {
        Action::SetUp => tool("setup"),
        Action::Seal => tool("tpm-enroll"),
        Action::Unseal => tool("tpm-remove"),
        Action::Firmware => {
            let args = ["reboot", "--firmware-setup"].map(OsString::from).to_vec();
            (paths.systemctl.clone(), args)
        }
    }
}

/// Runs an action and waits for it; the disk's password goes on its standard input.
pub fn run(paths: &Paths, action: Action, password: &str) -> Outcome {
    let (program, args) = command(paths, action);
    let child = Command::new(&program)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            tracing::warn!(%error, ?action, "the program did not start");
            return Outcome::Failed;
        }
    };
    // Closed at once for the others: the password, for the seal, then the end of the input.
    if let Some(mut stdin) = child.stdin.take()
        && action == Action::Seal
    {
        let _ = writeln!(stdin, "{password}");
    }
    match child.wait().map(|s| s.code()) {
        Ok(Some(0)) => Outcome::Done,
        Ok(Some(126 | 127)) if action != Action::Firmware => Outcome::Refused,
        Ok(code) => {
            tracing::warn!(?code, ?action, "the action failed");
            Outcome::Failed
        }
        Err(error) => {
            tracing::warn!(%error, ?action, "the action could not be waited for");
            Outcome::Failed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_is_read_as_the_tool_prints_it() {
        let text = "secure_boot=on\nsetup_mode=no\nchain=yes\nkeys_enrolled=yes\ntpm2=yes\n\
                    encrypted=yes\ntpm2_token=no\n";
        let status = parse(text);
        assert_eq!(status.secure_boot, SecureBoot::On);
        assert!(status.chain && status.keys_enrolled && status.tpm2 && status.encrypted);
        assert!(!status.setup_mode && !status.token);
        assert!(status.ours());
        let status = parse("secure_boot=unsupported\nnonsense\nchain=no\n");
        assert_eq!(status.secure_boot, SecureBoot::Unsupported);
        assert!(!status.ours());
        assert!(!parse("secure_boot=on\nchain=yes\nkeys_enrolled=no\n").ours());
    }

    #[test]
    fn each_action_goes_through_pkexec_but_the_firmware_s() {
        let paths = Paths::default();
        let (program, args) = command(&paths, Action::Seal);
        assert_eq!(program, "pkexec");
        assert_eq!(args, ["/usr/bin/sherlockos-secure-boot", "tpm-enroll"]);
        assert_eq!(command(&paths, Action::SetUp).1[1], "setup");
        assert_eq!(command(&paths, Action::Unseal).1[1], "tpm-remove");
        let (program, args) = command(&paths, Action::Firmware);
        assert_eq!(program, "systemctl");
        assert_eq!(args, ["reboot", "--firmware-setup"]);
    }

    #[test]
    fn setting_up_asks_twice_and_sealing_needs_the_password() {
        let mut view = View {
            paths: Paths {
                tool: OsString::from("/nonexistent/sherlockos-secure-boot"),
                pkexec: OsString::from("/nonexistent/pkexec"),
                systemctl: OsString::from("/nonexistent/systemctl"),
            },
            ..View::default()
        };
        let _ = view.update(Msg::Ask(Action::SetUp));
        assert!(view.armed && view.running.is_none());
        let _ = view.update(Msg::Ask(Action::SetUp));
        assert_eq!(view.running, Some(Action::SetUp));
        let _ = view.update(Msg::Ask(Action::Seal));
        assert_eq!(view.running, Some(Action::SetUp), "one action at a time");
        let _ = view.update(Msg::Done(Action::SetUp, Outcome::Refused));
        assert_eq!(view.last, Some((Action::SetUp, Outcome::Refused)));
        let _ = view.update(Msg::Ask(Action::Seal));
        assert!(view.running.is_none(), "no password, nothing asked");
        let _ = view.update(Msg::Password("disk-password".to_owned()));
        let _ = view.update(Msg::Ask(Action::Seal));
        assert_eq!(view.running, Some(Action::Seal));
        assert!(view.password.is_empty(), "the password is not kept");
    }

    #[test]
    fn a_missing_program_fails_and_a_missing_tool_reads_nothing() {
        let paths = Paths {
            tool: OsString::from("/nonexistent/sherlockos-secure-boot"),
            pkexec: OsString::from("/nonexistent/pkexec"),
            systemctl: OsString::from("/nonexistent/systemctl"),
        };
        assert_eq!(run(&paths, Action::SetUp, ""), Outcome::Failed);
        assert_eq!(read(&paths), None);
    }
}
