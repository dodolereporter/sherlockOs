//! Steam as a source of games (ADR 0062): its games read from its files (`crate::steam`), its
//! changes made with its client stopped (`crate::client`, `crate::ops`), Proton chosen per game.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::{
    Art, Capabilities, Details, Error, Id, Install, LastPlayed, Launch, Library, Listed, Places,
    Played, Progress, Runtime, Settings, Source, Status, Tool,
};
use crate::client::{Address, Client};
use crate::steam::{FLATPAK, Manifest, Steam};
use crate::{documents, ops, proton};

pub const KEY: &str = "steam";
/// Bytes read of a Proton log's end, at most.
const MAX_LOG: u64 = 256 * 1024;

/// A Steam application id: 1 to 10 digits.
pub fn valid(local: &str) -> bool {
    (1..=10).contains(&local.len()) && local.bytes().all(|b| b.is_ascii_digit())
}

/// The appid of a Steam game's id.
pub fn appid(id: &Id) -> Option<u32> {
    (id.source() == KEY && valid(id.local()))
        .then(|| id.local().parse().ok())
        .flatten()
}

pub fn id(appid: u32) -> Id {
    Id::new(KEY, &appid.to_string())
}

#[derive(Debug)]
pub struct SteamSource {
    pub steam: Steam,
    client: Client,
    places: Places,
    /// Its downloads paused by the interface: the client stays stopped after a change.
    paused: AtomicBool,
}

impl SteamSource {
    pub fn find(places: &Places) -> Option<Self> {
        let steam = Steam::find(&places.home)?;
        let mut client = Client::new(steam.clone(), Vec::new());
        client.path = std::env::split_paths(&places.path).collect();
        Some(Self {
            steam,
            client,
            places: places.clone(),
            paused: AtomicBool::new(false),
        })
    }

    /// The client's settings, such as the dedicated card's variables its games inherit.
    pub fn with_client(mut self, change: impl FnOnce(&mut Client)) -> Self {
        change(&mut self.client);
        self
    }

    fn manifest(&self, id: &Id) -> Result<Manifest, Error> {
        let appid = appid(id).ok_or_else(|| Error::NotFound(id.to_string()))?;
        self.steam
            .manifests()
            .into_iter()
            .find(|m| m.appid == appid)
            .ok_or_else(|| Error::NotFound(id.to_string()))
    }

    /// Stops the client, makes `change`, starts it again unless its downloads are paused.
    fn stopped<T>(&self, change: impl FnOnce() -> Result<T, ops::Error>) -> Result<T, Error> {
        self.client.stop().map_err(failed)?;
        let done = change().map_err(failed);
        if !self.paused.load(Ordering::Relaxed) {
            self.client.start().map_err(failed)?;
        }
        done
    }
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::Failed(error.to_string())
}

impl Source for SteamSource {
    fn key(&self) -> &'static str {
        KEY
    }

    fn install(&self) -> Install {
        if self.steam.flatpak {
            Install::Flatpak
        } else {
            Install::Native
        }
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            owned: true,
            install: true,
            uninstall: true,
            relocate: true,
            verify: true,
            pause: true,
            compat_tools: true,
            repair_prefix: true,
            launch: true,
            logs: true,
        }
    }

    fn games(&self) -> Vec<Listed> {
        let install = self.install();
        self.steam
            .games()
            .into_iter()
            .map(|game| {
                let installed = game
                    .manifest
                    .as_ref()
                    .is_some_and(|m| m.status() == Status::Installed);
                let size = match &game.manifest {
                    Some(m) if installed => Some(m.size_on_disk),
                    _ => game.size,
                };
                Listed {
                    id: id(game.appid),
                    name: game.name,
                    installed,
                    size,
                    last_played: (game.last_played > 0)
                        .then_some(LastPlayed::Seconds(game.last_played)),
                    playtime: (game.playtime_minutes > 0)
                        .then_some(Played::Minutes(game.playtime_minutes)),
                    install,
                }
            })
            .collect()
    }

    fn libraries(&self) -> Vec<Library> {
        self.steam.libraries()
    }

    fn library_of(&self, id: &Id) -> Option<PathBuf> {
        self.manifest(id).ok().map(|m| m.library)
    }

    fn art(&self, id: &Id, art: Art) -> Option<PathBuf> {
        self.steam.art(appid(id)?, art)
    }

    fn progress(&self, id: &Id) -> Option<Progress> {
        let manifest = self.manifest(id).ok()?;
        let status = manifest.status();
        if status == Status::Installed {
            return None;
        }
        let (done, total) = manifest.progress().unwrap_or((0, 0));
        Some(Progress {
            status,
            done,
            total,
        })
    }

    fn running(&self) -> Option<Id> {
        self.steam.running().map(id)
    }

    fn signed_in(&self) -> bool {
        self.steam.signed_in()
    }

    /// A client already running without an account has its sign-in window hidden since it
    /// mapped: it is started again, so that the window maps while the compositor's mark is there.
    fn sign_in(&self, show: bool) -> Result<(), Error> {
        if self.steam.signed_in() {
            return Ok(());
        }
        self.client.stop().map_err(failed)?;
        if show {
            self.paused.store(false, Ordering::Relaxed);
            self.client.start().map_err(failed)?;
        }
        Ok(())
    }

    fn start_background(&self) -> Result<(), Error> {
        if self.paused.load(Ordering::Relaxed) {
            return Ok(());
        }
        self.client.start().map_err(failed)
    }

    fn name(&self) -> &'static str {
        "Steam"
    }

    fn launcher(&self) -> Option<Launch> {
        self.places
            .launcher(
                self.install(),
                "steam",
                FLATPAK,
                vec!["steam://open/games".into()],
            )
            .ok()
    }

    fn open_in_launcher(&self, id: &Id) -> Option<Launch> {
        let appid = appid(id)?;
        let address = format!("steam://nav/games/details/{appid}");
        self.places
            .launcher(self.install(), "steam", FLATPAK, vec![address])
            .ok()
    }

    fn launch(&self, id: &Id) -> Result<Launch, Error> {
        let appid = appid(id).ok_or_else(|| Error::NotFound(id.to_string()))?;
        let address = Address::Run(appid).url();
        self.places
            .launcher(self.install(), "steam", FLATPAK, vec![address])
    }

    fn downloads(&self) -> Vec<(Id, Progress)> {
        self.steam
            .manifests()
            .into_iter()
            .filter(|m| m.status() != Status::Installed)
            .map(|m| {
                let (done, total) = m.progress().unwrap_or((0, 0));
                let progress = Progress {
                    status: m.status(),
                    done,
                    total,
                };
                (id(m.appid), progress)
            })
            .collect()
    }

    fn configure(&mut self, settings: &Settings) {
        self.client.offload = settings.offload.clone();
        self.client.prepare = settings.prepare;
    }

    fn before_launch(&self, id: &Id, documents: &Path) -> Result<(), Error> {
        let manifest = self.manifest(id)?;
        let compatdata = ops::prefix(&manifest.library, manifest.appid);
        documents::link(&compatdata, documents, manifest.appid)
            .map(|_| ())
            .map_err(failed)
    }

    fn details(&self, id: &Id) -> Details {
        let Ok(manifest) = self.manifest(id) else {
            return Details::default();
        };
        let compatdata = ops::prefix(&manifest.library, manifest.appid);
        if !compatdata.join("pfx").is_dir() {
            return Details {
                runtime: Runtime::Native,
                documents_linked: None,
            };
        }
        Details {
            runtime: Runtime::Compat,
            documents_linked: Some(documents::of_prefix(&compatdata).is_symlink()),
        }
    }

    /// The end of Proton's log (`~/steam-<appid>.log`, written when the game runs with
    /// `PROTON_LOG=1`), never through a link. The caller masks what looks like a secret.
    fn log(&self, id: &Id, lines: usize) -> Option<Vec<String>> {
        let appid = appid(id)?;
        let path = self.places.home.join(format!("steam-{appid}.log"));
        let mut file: File = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
            .ok()?;
        let size = file.metadata().ok().filter(|m| m.is_file())?.len();
        file.seek(SeekFrom::Start(size.saturating_sub(MAX_LOG)))
            .ok()?;
        let mut bytes = Vec::new();
        file.take(MAX_LOG).read_to_end(&mut bytes).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let all: Vec<&str> = text.lines().collect();
        Some(
            all[all.len().saturating_sub(lines)..]
                .iter()
                .map(|line| (*line).to_owned())
                .collect(),
        )
    }

    /// Writes the game's manifest in `library` (ADR 0062); without its folder's name, Steam's
    /// own dialog asks it.
    fn install_game(&self, id: &Id, library: &Path) -> Result<(), Error> {
        let appid = appid(id).ok_or_else(|| Error::NotFound(id.to_string()))?;
        let game = self
            .steam
            .games()
            .into_iter()
            .find(|g| g.appid == appid)
            .ok_or_else(|| Error::NotFound(id.to_string()))?;
        let Some(installdir) = game.installdir else {
            return self.client.open(Address::Install(appid)).map_err(failed);
        };
        self.stopped(|| ops::queue_install(library, appid, &game.name, &installdir).map(|_| ()))
    }

    fn uninstall(&self, id: &Id) -> Result<(), Error> {
        let manifest = self.manifest(id)?;
        self.stopped(|| ops::uninstall(&manifest))
    }

    fn relocate(&self, id: &Id, library: &Path, moved: &mut dyn FnMut(u64)) -> Result<(), Error> {
        let manifest = self.manifest(id)?;
        self.stopped(|| ops::move_to(&manifest, library, moved))
    }

    /// Steam starts a game under its `reaper` (`… SteamLaunch AppId=<appid> -- …`), which
    /// takes the game's processes down with it: it is told to end, as the client's « Stop ».
    fn stop(&self, id: &Id) -> Result<(), Error> {
        let appid = appid(id).ok_or_else(|| Error::NotFound(id.to_string()))?;
        let pids = reapers(std::path::Path::new("/proc"), appid);
        if pids.is_empty() {
            return Err(Error::NotFound(id.to_string()));
        }
        for pid in pids {
            // SAFETY: `kill` takes a pid and a signal number, no memory; a pid gone since is
            // only an error.
            let _ = unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        Ok(())
    }

    fn verify(&self, id: &Id) -> Result<(), Error> {
        let appid = appid(id).ok_or_else(|| Error::NotFound(id.to_string()))?;
        self.client.open(Address::Validate(appid)).map_err(failed)
    }

    /// Stops the client, which keeps its downloads' state in their manifests: all of them pause.
    fn pause_downloads(&self) -> Result<(), Error> {
        self.paused.store(true, Ordering::Relaxed);
        self.client.stop().map_err(failed)
    }

    fn resume_downloads(&self) -> Result<(), Error> {
        self.paused.store(false, Ordering::Relaxed);
        self.client.start().map_err(failed)
    }

    fn tools(&self) -> Vec<Tool> {
        proton::tools(&self.steam)
            .into_iter()
            .map(|t| Tool {
                name: t.name,
                display: t.display,
            })
            .collect()
    }

    fn chosen_tool(&self, id: &Id) -> Option<String> {
        proton::chosen(&proton::config_file(&self.steam), appid(id)?)
    }

    fn choose_tool(&self, id: &Id, tool: Option<&str>) -> Result<(), Error> {
        let appid = appid(id).ok_or_else(|| Error::NotFound(id.to_string()))?;
        let config = proton::config_file(&self.steam);
        self.stopped(|| ops::choose_tool(&config, appid, tool))
    }

    fn repair_prefix(&self, id: &Id, stamp: &str) -> Result<(), Error> {
        let manifest = self.manifest(id)?;
        self.stopped(|| ops::repair_prefix(&manifest.library, manifest.appid, stamp).map(|_| ()))
    }
}

/// The pids under `proc` of Steam's `reaper` for `appid`, the user's own only being readable.
pub fn reapers(proc: &Path, appid: u32) -> Vec<i32> {
    let wanted = format!("AppId={appid}");
    let Ok(entries) = std::fs::read_dir(proc) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
        .filter(|pid| {
            let Ok(line) = std::fs::read(proc.join(pid.to_string()).join("cmdline")) else {
                return false;
            };
            let words: Vec<&[u8]> = line.split(|b| *b == 0).collect();
            words.iter().any(|w| w.ends_with(b"reaper"))
                && words.contains(&&b"SteamLaunch"[..])
                && words.contains(&wanted.as_bytes())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn lists_reads_the_log_and_launches_by_appid() {
        let dir = std::env::temp_dir().join(format!("games-source-steam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("home");
        let bin = dir.join("bin");
        let steamapps = home.join(".local/share/Steam/steamapps");
        let manifest = |appid: &str, name: &str, flags: u32| {
            format!(
                "\"AppState\" {{ \"appid\" \"{appid}\" \"name\" \"{name}\" \"installdir\" \
                 \"{name}\" \"StateFlags\" \"{flags}\" \"SizeOnDisk\" \"1500\" \
                 \"BytesToDownload\" \"100\" \"BytesDownloaded\" \"40\" }}"
            )
        };
        write(
            &steamapps.join("appmanifest_1145360.acf"),
            &manifest("1145360", "Hades", 4),
        );
        write(
            &steamapps.join("appmanifest_400.acf"),
            &manifest("400", "Portal", 1026 | 256),
        );
        write(
            &steamapps.join("appmanifest_1493710.acf"),
            &manifest("1493710", "Proton 8.0", 4),
        );
        write(&home.join("steam-1145360.log"), "one\ntwo\nthree\n");
        write(&bin.join("steam"), "");
        let places = Places::at(&home, &dir, &bin);
        let source = SteamSource::find(&places).unwrap();
        let games = source.games();
        let names: Vec<&str> = games.iter().map(|g| g.name.as_str()).collect();
        assert!(
            names.contains(&"Hades") && names.contains(&"Portal"),
            "{names:?}"
        );
        assert!(!names.contains(&"Proton 8.0"), "a tool is not a game");
        let hades = games.iter().find(|g| g.name == "Hades").unwrap();
        assert!(hades.installed && hades.size == Some(1500));
        assert_eq!(hades.id.as_str(), "steam:1145360");
        let portal = Id::parse("steam:400").unwrap();
        let progress = source.progress(&portal).unwrap();
        assert_eq!(
            (progress.status, progress.done, progress.total),
            (Status::Downloading, 40, 100)
        );
        assert!(source.progress(&hades.id).is_none());
        assert_eq!(source.log(&hades.id, 2).unwrap(), ["two", "three"]);
        assert!(source.log(&portal, 2).is_none());
        let launch = source.launch(&hades.id).unwrap();
        assert_eq!(launch.args, ["steam://rungameid/1145360"]);
        assert!(source.launch(&Id::new("lutris", "hades")).is_err());
        // The reaper of a game, found by its command line.
        let proc = dir.join("proc");
        for (pid, line) in [
            (
                "4242",
                "/steam/ubuntu12_32/reaper\0SteamLaunch\0AppId=1145360\0--\0game.exe\0",
            ),
            (
                "4243",
                "/steam/ubuntu12_32/reaper\0SteamLaunch\0AppId=400\0--\0x\0",
            ),
            ("4244", "bash\0AppId=1145360\0"),
        ] {
            write(&proc.join(pid).join("cmdline"), line);
        }
        assert_eq!(reapers(&proc, 1_145_360), [4242]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
