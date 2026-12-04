//! Steam's client, driven without a window (ADR 0062): started silent with the dedicated card's
//! variables (the games it starts inherit them) and its web views off the card, stopped and
//! waited for before its files are changed, handed `steam://` addresses.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::steam::{FLATPAK, Steam};

/// How long the client may take to stop.
const STOP_TIMEOUT: Duration = Duration::from_secs(40);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot start {program}: {source}")]
    Spawn {
        program: String,
        source: std::io::Error,
    },
    #[error("Steam's client did not stop within {0:?}")]
    Stuck(Duration),
    #[error("{0} is not an address this interface hands Steam")]
    Address(String),
}

/// An address of the client this interface uses: a game's id is all it carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Address {
    Run(u32),
    Validate(u32),
    /// Steam's own install dialog: the fall back when a written manifest is ignored.
    Install(u32),
}

impl Address {
    pub fn url(self) -> String {
        match self {
            Self::Run(id) => format!("steam://rungameid/{id}"),
            Self::Validate(id) => format!("steam://validate/{id}"),
            Self::Install(id) => format!("steam://install/{id}"),
        }
    }
}

/// The client of a `Steam`, and the variables its games get.
#[derive(Debug, Clone)]
pub struct Client {
    pub steam: Steam,
    /// The dedicated card's offload variables, empty with one card.
    pub offload: Vec<(String, String)>,
    /// Where `steam` and `flatpak` are looked for.
    pub path: Vec<PathBuf>,
    /// Gives the client's command the environment the interface was started with, before the
    /// interface narrowed its own renderer down (ADR 0018): the games must see every card.
    pub prepare: fn(&mut Command) -> &mut Command,
}

impl Client {
    pub fn new(steam: Steam, offload: Vec<(String, String)>) -> Self {
        let path = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_else(|| vec![PathBuf::from("/usr/bin")]);
        Self {
            steam,
            offload,
            path,
            prepare: |command| command,
        }
    }

    fn program(&self, name: &str) -> Option<PathBuf> {
        self.path
            .iter()
            .map(|dir| dir.join(name))
            .find(|p| p.is_file())
    }

    /// The command that runs the client with `args`: `steam …` or `flatpak run … …`.
    pub fn command(&self, args: &[&str]) -> Option<Command> {
        let mut command = if self.steam.flatpak {
            let mut command = Command::new(self.program("flatpak")?);
            command.args(["run", FLATPAK]);
            command
        } else {
            Command::new(self.program("steam")?)
        };
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Some(command)
    }

    /// Whether the client runs: the process of `~/.steam/steam.pid` is alive and is Steam.
    pub fn running(&self) -> bool {
        let Some(pid) = std::fs::read_to_string(self.steam.dot_steam.join("steam.pid"))
            .ok()
            .and_then(|p| p.trim().parse::<u32>().ok())
        else {
            return false;
        };
        std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .is_ok_and(|comm| comm.trim().starts_with("steam"))
    }

    fn spawn(&self, args: &[&str], offload: bool) -> Result<(), Error> {
        let program = if self.steam.flatpak {
            "flatpak"
        } else {
            "steam"
        };
        let mut command = self.command(args).ok_or_else(|| Error::Spawn {
            program: program.into(),
            source: std::io::ErrorKind::NotFound.into(),
        })?;
        (self.prepare)(&mut command);
        if offload {
            command.envs(self.offload.iter().map(|(k, v)| (k, v)));
        }
        use std::os::unix::process::CommandExt;
        let mut child = command
            .process_group(0)
            .spawn()
            .map_err(|source| Error::Spawn {
                program: program.into(),
                source,
            })?;
        // The client forks and stays: reaped on a thread of its own.
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    /// Starts the client without a window, its games on the dedicated card.
    pub fn start(&self) -> Result<(), Error> {
        if self.running() {
            return Ok(());
        }
        self.spawn(&["-silent", "-cef-disable-gpu"], true)
    }

    /// Stops the client and waits until it is gone: its files can be changed then.
    pub fn stop(&self) -> Result<(), Error> {
        if !self.running() {
            return Ok(());
        }
        self.spawn(&["-shutdown"], false)?;
        let start = Instant::now();
        while self.running() {
            if start.elapsed() > STOP_TIMEOUT {
                return Err(Error::Stuck(STOP_TIMEOUT));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        Ok(())
    }

    /// Hands the client an address; it starts first if needed, silent.
    pub fn open(&self, address: Address) -> Result<(), Error> {
        let url = address.url();
        if self.running() {
            self.spawn(&[&url], true)
        } else {
            self.spawn(&["-silent", "-cef-disable-gpu", &url], true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_carry_only_the_id() {
        assert_eq!(Address::Run(620).url(), "steam://rungameid/620");
        assert_eq!(Address::Validate(7).url(), "steam://validate/7");
        assert_eq!(Address::Install(1).url(), "steam://install/1");
    }

    #[test]
    fn not_running_without_its_pid_file() {
        let dir = std::env::temp_dir().join(format!("games-client-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let steam = Steam {
            root: dir.join("Steam"),
            dot_steam: dir.clone(),
            flatpak: false,
        };
        let mut client = Client::new(steam, Vec::new());
        client.path = vec![dir.join("bin")];
        assert!(!client.running());
        // The pid of this test is not Steam's.
        std::fs::write(dir.join("steam.pid"), std::process::id().to_string()).unwrap();
        assert!(!client.running());
        assert!(client.command(&["-silent"]).is_none());
        assert!(client.stop().is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
