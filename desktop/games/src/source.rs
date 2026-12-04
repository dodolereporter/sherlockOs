//! The sources of games (ADR 0062, amended by lot J-26): Steam, Heroic, Lutris, and those to
//! come (Prism Launcher, a game added by hand…). The Games interface and Sherlock's games server
//! talk to a `Source` only, never to a launcher's files: each source lists its games, finds
//! their art, says how far a download is, and does what its `Capabilities` say it can (install,
//! remove, move, verify, choose a compatibility tool, repair a prefix, launch, read a log).
//!
//! A game is named by an `Id` that starts with its source, as ADR 0044 named them:
//! `steam:<appid>`, `lutris:<slug>`, `heroic:<runner>:<appName>`. A source checks the rest of
//! the id itself (`Source::valid`), so that no id ever reaches a launcher as an option, a path
//! or a URL of another kind.
//!
//! The sources are found when asked (`discover`): a launcher installed after the start of the
//! interface shows at its next reading.

pub mod heroic;
pub mod lutris;
pub mod steam;

use std::ffi::OsString;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub use crate::steam::{Art, Library, Space, Status};

/// Bytes read of a launcher's listing, at most.
const MAX_OUTPUT: u64 = 16 * 1024 * 1024;
/// How long a launcher may take to list its games.
const LIST_TIMEOUT: Duration = Duration::from_secs(20);

/// A game's identifier: its source, `:`, what the source names it by.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(String);

impl Id {
    /// The id of `local` in the source `key`, unchecked: the sources make theirs.
    pub fn new(key: &str, local: &str) -> Self {
        Self(format!("{key}:{local}"))
    }

    /// `text` as an id, if a known source accepts it.
    pub fn parse(text: &str) -> Option<Self> {
        let (key, local) = text.split_once(':')?;
        let valid = match key {
            steam::KEY => steam::valid(local),
            lutris::KEY => lutris::valid(local),
            heroic::KEY => heroic::valid(local),
            _ => false,
        };
        valid.then(|| Self(text.to_owned()))
    }

    /// The source's key: `steam`, `lutris`, `heroic`.
    pub fn source(&self) -> &str {
        self.0.split_once(':').map_or("", |(key, _)| key)
    }

    /// What the source names the game by.
    pub fn local(&self) -> &str {
        self.0.split_once(':').map_or("", |(_, local)| local)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// How a launcher is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Install {
    Native,
    Flatpak,
}

impl Install {
    pub fn key(self) -> &'static str {
        match self {
            Self::Native => "natif",
            Self::Flatpak => "flatpak",
        }
    }
}

/// What a source can do. The interface shows only the actions of the game's source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    /// Lists the games of the account that are not installed.
    pub owned: bool,
    pub install: bool,
    pub uninstall: bool,
    /// Moves an installed game to another library.
    pub relocate: bool,
    pub verify: bool,
    /// Pauses and resumes its downloads (all of them at once for Steam).
    pub pause: bool,
    /// Chooses the compatibility tool (Proton) of a game.
    pub compat_tools: bool,
    /// Puts a broken Windows prefix aside for a new one.
    pub repair_prefix: bool,
    pub launch: bool,
    /// Reads the log of a game's last run.
    pub logs: bool,
}

/// Time played, as the source keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Played {
    Minutes(u64),
    /// Already written by the launcher (Lutris' `1:30:00`).
    Text(String),
}

/// The last start, as the source keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastPlayed {
    /// Seconds since 1970.
    Seconds(u64),
    Text(String),
}

/// A game as its source lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: Id,
    pub name: String,
    pub installed: bool,
    /// Installed: its size on disk; not installed: about how big it is, if known.
    pub size: Option<u64>,
    pub last_played: Option<LastPlayed>,
    pub playtime: Option<Played>,
    pub install: Install,
}

/// A download under way: where it stands, bytes done and in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub status: Status,
    pub done: u64,
    pub total: u64,
}

/// The program and the arguments that start a game: its launcher and the game's address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// How the games of a background launcher start (`Source::configure`).
#[derive(Debug, Clone)]
pub struct Settings {
    /// The dedicated card's offload variables, empty with one card (ADR 0062).
    pub offload: Vec<(String, String)>,
    /// Gives a launcher's command the environment the interface was started with.
    pub prepare: fn(&mut Command) -> &mut Command,
}

/// How a game runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Runtime {
    #[default]
    Unknown,
    Native,
    /// Through a compatibility layer (Proton, Wine).
    Compat,
}

/// What the interface shows of a game beyond its listing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Details {
    pub runtime: Runtime,
    /// Whether the prefix's Documents are the user's, when the game has a prefix.
    pub documents_linked: Option<bool>,
}

/// A compatibility tool a game can run with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    /// The name the source knows it by.
    pub name: String,
    pub display: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} cannot do this")]
    Unsupported(&'static str),
    #[error("no game {0}")]
    NotFound(String),
    #[error("{0} is missing")]
    Missing(&'static str),
    #[error("{0}")]
    Failed(String),
}

/// A source of games. Every change runs off the interface's thread: it may stop and start the
/// launcher, or copy a game.
pub trait Source: Send + Sync + fmt::Debug {
    /// The key of its ids: `steam`, `lutris`, `heroic`.
    fn key(&self) -> &'static str;
    fn install(&self) -> Install;
    fn capabilities(&self) -> Capabilities;
    /// Its games, installed ones and, with `Capabilities::owned`, the others of the account.
    fn games(&self) -> Vec<Listed>;
    /// The libraries it installs into, with their free space.
    fn libraries(&self) -> Vec<Library> {
        Vec::new()
    }
    /// The library `id` is installed in.
    fn library_of(&self, _id: &Id) -> Option<PathBuf> {
        None
    }
    fn art(&self, _id: &Id, _art: Art) -> Option<PathBuf> {
        None
    }
    /// How far the download of `id` is, if one is under way.
    fn progress(&self, _id: &Id) -> Option<Progress> {
        None
    }
    /// The game it runs now.
    fn running(&self) -> Option<Id> {
        None
    }
    /// Whether an account is signed in, when the source needs one (Steam's sign-in window is
    /// then shown, ADR 0062).
    fn signed_in(&self) -> bool {
        true
    }
    /// Starts the launcher in the background, if it runs there (Steam, without a window).
    fn start_background(&self) -> Result<(), Error> {
        Ok(())
    }
    /// Shows the launcher's own sign-in, never ours (lot J-34): `true` starts it so that its
    /// sign-in window opens, `false` closes it again while no account is signed in.
    fn sign_in(&self, show: bool) -> Result<(), Error> {
        if show {
            self.start_background()
        } else {
            Ok(())
        }
    }
    /// How to start `id`; the caller spawns it with the environment it chooses.
    fn launch(&self, id: &Id) -> Result<Launch, Error>;
    /// Opens the launcher itself, its own interface (ADR 0062, amended by lot J-32).
    fn launcher(&self) -> Option<Launch> {
        None
    }
    /// Opens `id`'s page in the launcher's own interface.
    fn open_in_launcher(&self, _id: &Id) -> Option<Launch> {
        None
    }
    /// The launcher's name, as its maker writes it (« Steam »).
    fn name(&self) -> &'static str;
    /// Every download under way, read at once (the interface asks every second).
    fn downloads(&self) -> Vec<(Id, Progress)> {
        Vec::new()
    }
    /// How the games of a launcher running in the background start: the dedicated card's
    /// variables, and what the interface gives a child before its own environment narrowed.
    fn configure(&mut self, _settings: &Settings) {}
    /// What to do just before `id` starts: Steam links the prefix's Documents to `documents`.
    fn before_launch(&self, _id: &Id, _documents: &Path) -> Result<(), Error> {
        Ok(())
    }
    /// What the interface shows of `id` beyond its listing.
    fn details(&self, _id: &Id) -> Details {
        Details::default()
    }
    /// The last `lines` of the log of `id`'s last run.
    fn log(&self, _id: &Id, _lines: usize) -> Option<Vec<String>> {
        None
    }
    fn install_game(&self, _id: &Id, _library: &Path) -> Result<(), Error> {
        Err(Error::Unsupported(self.key()))
    }
    fn uninstall(&self, _id: &Id) -> Result<(), Error> {
        Err(Error::Unsupported(self.key()))
    }
    /// Moves `id` to `library`; `moved` is told the bytes copied so far.
    fn relocate(
        &self,
        _id: &Id,
        _library: &Path,
        _moved: &mut dyn FnMut(u64),
    ) -> Result<(), Error> {
        Err(Error::Unsupported(self.key()))
    }
    /// Ends the game `id` running, as its launcher's « Stop » does.
    fn stop(&self, _id: &Id) -> Result<(), Error> {
        Err(Error::Unsupported(self.key()))
    }
    fn verify(&self, _id: &Id) -> Result<(), Error> {
        Err(Error::Unsupported(self.key()))
    }
    fn pause_downloads(&self) -> Result<(), Error> {
        Err(Error::Unsupported(self.key()))
    }
    fn resume_downloads(&self) -> Result<(), Error> {
        Err(Error::Unsupported(self.key()))
    }
    fn tools(&self) -> Vec<Tool> {
        Vec::new()
    }
    /// The tool chosen for `id`, `None` for the source's default.
    fn chosen_tool(&self, _id: &Id) -> Option<String> {
        None
    }
    fn choose_tool(&self, _id: &Id, _tool: Option<&str>) -> Result<(), Error> {
        Err(Error::Unsupported(self.key()))
    }
    /// Puts the prefix of `id` aside (renamed with `stamp`), never removed.
    fn repair_prefix(&self, _id: &Id, _stamp: &str) -> Result<(), Error> {
        Err(Error::Unsupported(self.key()))
    }
}

/// Where the session's files and programs are: the user's folders, `/sys`, the folders where a
/// launcher's program is looked for. Fakes in the tests.
#[derive(Debug, Clone)]
pub struct Places {
    pub home: PathBuf,
    pub config_home: PathBuf,
    pub data_home: PathBuf,
    pub sys: PathBuf,
    pub path: OsString,
}

impl Places {
    /// The session's, from the environment.
    pub fn of_session() -> Option<Self> {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let xdg = |name, default: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(default))
        };
        Some(Self {
            config_home: xdg("XDG_CONFIG_HOME", ".config"),
            data_home: xdg("XDG_DATA_HOME", ".local/share"),
            sys: PathBuf::from("/sys"),
            path: OsString::from("/usr/local/bin:/usr/bin:/bin:/usr/local/games:/usr/games"),
            home,
        })
    }

    /// A home, a `/sys` and a search path of their own: the tests'.
    pub fn at(home: &Path, sys: &Path, path: &Path) -> Self {
        Self {
            home: home.to_owned(),
            config_home: home.join(".config"),
            data_home: home.join(".local/share"),
            sys: sys.to_owned(),
            path: path.as_os_str().to_owned(),
        }
    }

    /// The program `name` in `path`, if it is there.
    pub fn program(&self, name: &str) -> Option<PathBuf> {
        std::env::split_paths(&self.path)
            .map(|dir| dir.join(name))
            .find(|p| p.is_file())
    }

    /// The folder of a Flatpak application's data, if it is installed for the user.
    pub fn flatpak(&self, id: &str) -> Option<PathBuf> {
        let dir = self.home.join(".var/app").join(id);
        (dir.is_dir() && self.program("flatpak").is_some()).then_some(dir)
    }

    /// The launcher `program`, natively, or its Flatpak `flatpak` run with `args`.
    pub fn launcher(
        &self,
        install: Install,
        program: &str,
        flatpak: &str,
        args: Vec<String>,
    ) -> Result<Launch, Error> {
        match install {
            Install::Native => self
                .program(program)
                .map(|program| Launch { program, args })
                .ok_or(Error::Missing("launcher")),
            Install::Flatpak => {
                let program = self.program("flatpak").ok_or(Error::Missing("flatpak"))?;
                let mut all = vec![String::from("run"), String::from(flatpak)];
                all.extend(args);
                Ok(Launch { program, args: all })
            }
        }
    }
}

/// The environment a launcher gets: emptied, then only what a program of the session needs
/// (its folders, its display, its bus, its language), the search path of `places`.
pub fn environment(places: &Places) -> Vec<(OsString, OsString)> {
    let mut kept: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(name, _)| {
            let name = name.to_string_lossy();
            matches!(
                name.as_ref(),
                "HOME"
                    | "USER"
                    | "LOGNAME"
                    | "LANG"
                    | "LANGUAGE"
                    | "TZ"
                    | "DISPLAY"
                    | "WAYLAND_DISPLAY"
                    | "XAUTHORITY"
                    | "DBUS_SESSION_BUS_ADDRESS"
                    | "XDG_RUNTIME_DIR"
                    | "XDG_SESSION_TYPE"
                    | "XDG_CURRENT_DESKTOP"
                    | "XDG_DATA_DIRS"
                    | "XDG_CONFIG_DIRS"
            ) || name.starts_with("LC_")
                || (name.starts_with("XDG_") && name.ends_with("_HOME"))
        })
        .collect();
    kept.push(("PATH".into(), places.path.clone()));
    kept
}

/// What `program` prints on `args`, within `LIST_TIMEOUT` and `MAX_OUTPUT`; `None` if it fails.
pub(crate) fn output(places: &Places, program: &Path, args: &[&str]) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .envs(environment(places))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.take(MAX_OUTPUT).read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + LIST_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    Some(String::from_utf8_lossy(&reader.join().ok()?).into_owned())
}

/// The sources installed for the session, Steam first.
pub fn discover(places: &Places) -> Vec<Box<dyn Source>> {
    let mut found: Vec<Box<dyn Source>> = Vec::new();
    if let Some(steam) = steam::SteamSource::find(places) {
        found.push(Box::new(steam));
    }
    if let Some(lutris) = lutris::Lutris::find(places) {
        found.push(Box::new(lutris));
    }
    if let Some(heroic) = heroic::Heroic::find(places) {
        found.push(Box::new(heroic));
    }
    found
}

/// The source of `id` among `sources`.
pub fn source_of<'a>(sources: &'a [Box<dyn Source>], id: &Id) -> Option<&'a dyn Source> {
    sources
        .iter()
        .find(|s| s.key() == id.source())
        .map(AsRef::as_ref)
}

/// Every game of every source.
pub fn all_games(sources: &[Box<dyn Source>]) -> Vec<Listed> {
    sources.iter().flat_map(|s| s.games()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_never_options_paths_nor_urls() {
        for good in [
            "steam:1145360",
            "lutris:hades",
            "lutris:the-witcher-3",
            "heroic:legendary:Fortnite_x-1",
            "heroic:gog:1207658924",
        ] {
            let id = Id::parse(good).unwrap_or_else(|| panic!("{good}"));
            assert_eq!(id.as_str(), good);
        }
        let id = Id::parse("heroic:gog:12").unwrap();
        assert_eq!((id.source(), id.local()), ("heroic", "gog:12"));
        for bad in [
            "steam:",
            "steam:-1",
            "steam:12a",
            "steam:12345678901",
            "steam:1;reboot",
            "steam://rungameid/1",
            "steam:1:2",
            "lutris:../../bin/sh",
            "lutris:--help",
            "lutris:Hades",
            "lutris:a b",
            "heroic:epic:x",
            "heroic:gog:a&runner=x",
            "heroic:legendary:--no-gui",
            "heroic:legendary:a/../b",
            "/usr/bin/steam",
            "prism:x",
            "",
        ] {
            assert!(Id::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_launcher_natively_or_as_a_flatpak() {
        let dir = std::env::temp_dir().join(format!("games-source-{}", std::process::id()));
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("lutris"), "").unwrap();
        std::fs::write(bin.join("flatpak"), "").unwrap();
        let places = Places::at(&dir, &dir, &bin);
        let native = places
            .launcher(
                Install::Native,
                "lutris",
                "net.lutris.Lutris",
                vec!["x".into()],
            )
            .unwrap();
        assert_eq!(native.program, bin.join("lutris"));
        assert_eq!(native.args, ["x"]);
        let flatpak = places
            .launcher(
                Install::Flatpak,
                "lutris",
                "net.lutris.Lutris",
                vec!["x".into()],
            )
            .unwrap();
        assert_eq!(flatpak.args, ["run", "net.lutris.Lutris", "x"]);
        assert!(
            places
                .launcher(Install::Native, "heroic", "h", vec![])
                .is_err()
        );
        assert!(discover(&places).is_empty(), "no launcher's files");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
