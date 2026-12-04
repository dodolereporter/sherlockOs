//! Steam's client, read from its own files (ADR 0062): where it is installed, its libraries and
//! their free space, the manifest of each installed game and the state of its download, the
//! account signed in, the games of that account, the covers, the game running now.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::appinfo;
use crate::vdf::{self, Document, Vdf};

/// Bytes read of a text file of the client, at most.
const MAX_FILE: u64 = 32 * 1024 * 1024;
/// Libraries, manifests, covers' folders looked at, at most.
const MAX_LIBRARIES: usize = 16;
const MAX_MANIFESTS: usize = 4000;
const MAX_CACHE: usize = 20_000;
const MAX_USERS: usize = 16;

/// The Flatpak of Steam.
pub const FLATPAK: &str = "com.valvesoftware.Steam";
/// What turns a 64-bit Steam id into the account's folder under `userdata`.
const ACCOUNT_BASE: u64 = 76_561_197_960_265_728;

/// A text file of the client, `MAX_FILE` at most.
pub(crate) fn read(path: &Path) -> Option<String> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// A KeyValues file of the client.
pub(crate) fn document(path: &Path) -> Option<Document> {
    vdf::parse(&read(path)?)
}

/// A Steam client installed for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Steam {
    /// The client's folder: `~/.local/share/Steam`, or the Flatpak's.
    pub root: PathBuf,
    /// The folder `registry.vdf` is in (`~/.steam`).
    pub dot_steam: PathBuf,
    pub flatpak: bool,
}

/// One of the client's libraries: a folder holding `steamapps`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    pub path: PathBuf,
    /// The name the user gave it in Steam, if any.
    pub label: Option<String>,
    /// Bytes free and in all on its file system.
    pub space: Option<Space>,
}

impl Library {
    pub fn steamapps(&self) -> PathBuf {
        self.path.join("steamapps")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    pub free: u64,
    pub total: u64,
}

/// The free and total bytes of the file system holding `path`, for an unprivileged user.
pub fn space(path: &Path) -> Option<Space> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `path` is a valid C string that outlives the call, and `stats` is a buffer of the
    // size `statvfs` writes; it is read only once the call said it was filled.
    let done = unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) };
    if done != 0 {
        return None;
    }
    // SAFETY: `statvfs` returned 0, so it filled the whole structure.
    let stats = unsafe { stats.assume_init() };
    let block = stats.f_frsize;
    Some(Space {
        free: stats.f_bavail.saturating_mul(block),
        total: stats.f_blocks.saturating_mul(block),
    })
}

/// The bits of a manifest's `StateFlags` the interface reads (the client's `EAppState`).
pub mod flags {
    pub const UPDATE_REQUIRED: u32 = 2;
    pub const FULLY_INSTALLED: u32 = 4;
    pub const FILES_MISSING: u32 = 32;
    pub const FILES_CORRUPT: u32 = 128;
    pub const UPDATE_RUNNING: u32 = 256;
    pub const UPDATE_PAUSED: u32 = 512;
    pub const UPDATE_STARTED: u32 = 1024;
    pub const UNINSTALLING: u32 = 2048;
    pub const VALIDATING: u32 = 131_072;
    pub const PREALLOCATING: u32 = 524_288;
    pub const DOWNLOADING: u32 = 1_048_576;
    pub const STAGING: u32 = 2_097_152;
    pub const COMMITTING: u32 = 4_194_304;
}

/// What a game's manifest says it is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Ready to play.
    Installed,
    /// Its download or update runs.
    Downloading,
    /// Its download is paused in the client.
    Paused,
    /// Waiting for the client to download it (a new manifest, an update not started).
    Queued,
    /// The client checks its files.
    Validating,
    Uninstalling,
    /// Files missing or damaged: to verify.
    Damaged,
}

impl Status {
    pub fn of(state: u32) -> Self {
        use flags::*;
        let any = |bits: u32| state & bits != 0;
        if any(UNINSTALLING) {
            Self::Uninstalling
        } else if any(VALIDATING) {
            Self::Validating
        } else if any(UPDATE_PAUSED) {
            Self::Paused
        } else if any(UPDATE_RUNNING | DOWNLOADING | PREALLOCATING | STAGING | COMMITTING) {
            Self::Downloading
        } else if any(FILES_MISSING | FILES_CORRUPT) {
            Self::Damaged
        } else if any(UPDATE_REQUIRED | UPDATE_STARTED) || !any(FULLY_INSTALLED) {
            Self::Queued
        } else {
            Self::Installed
        }
    }
}

/// An `appmanifest_<appid>.acf`: a game the client has installed or is installing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub appid: u32,
    pub name: String,
    /// Its folder under the library's `steamapps/common`.
    pub installdir: String,
    /// The library it is in.
    pub library: PathBuf,
    pub state: u32,
    pub size_on_disk: u64,
    pub bytes_to_download: u64,
    pub bytes_downloaded: u64,
    pub bytes_to_stage: u64,
    pub bytes_staged: u64,
    /// Seconds since 1970, 0 for never.
    pub last_played: u64,
}

impl Manifest {
    pub fn status(&self) -> Status {
        Status::of(self.state)
    }

    /// Bytes done and to do of the running download (staging included), if one is known.
    pub fn progress(&self) -> Option<(u64, u64)> {
        let total = self.bytes_to_download + self.bytes_to_stage;
        (total > 0).then(|| {
            let done = self.bytes_downloaded.min(self.bytes_to_download)
                + self.bytes_staged.min(self.bytes_to_stage);
            (done, total)
        })
    }

    /// The game's folder.
    pub fn folder(&self) -> PathBuf {
        self.library.join("steamapps/common").join(&self.installdir)
    }

    /// Reads a manifest's text, found in `library`.
    pub fn parse(text: &str, library: &Path) -> Option<Self> {
        let doc = vdf::parse(text)?;
        let app = &doc.value;
        let number = |key| app.number_at(&[key]).unwrap_or(0);
        let appid = u32::try_from(app.number_at(&["appid"])?).ok()?;
        let installdir = app.text_at(&["installdir"])?.to_owned();
        // A folder name, never a path out of `common`.
        if installdir.is_empty() || installdir.contains('/') || installdir == ".." {
            return None;
        }
        Some(Self {
            appid,
            name: app.text_at(&["name"]).unwrap_or_default().to_owned(),
            installdir,
            library: library.to_owned(),
            state: u32::try_from(number("StateFlags")).unwrap_or(0),
            size_on_disk: number("SizeOnDisk"),
            bytes_to_download: number("BytesToDownload"),
            bytes_downloaded: number("BytesDownloaded"),
            bytes_to_stage: number("BytesToStage"),
            bytes_staged: number("BytesStaged"),
            last_played: number("LastPlayed"),
        })
    }
}

/// The manifest that asks the client to download a game into the library it is written in
/// (ADR 0062): the client, started again, takes it as a game whose update is required.
pub fn install_manifest(appid: u32, name: &str, installdir: &str) -> String {
    let text = |t: &str| Vdf::Text(t.to_owned());
    let value = Vdf::Map(vec![
        ("appid".into(), text(&appid.to_string())),
        ("Universe".into(), text("1")),
        ("name".into(), text(name)),
        (
            "StateFlags".into(),
            text(&(flags::UPDATE_REQUIRED | flags::UPDATE_STARTED).to_string()),
        ),
        ("installdir".into(), text(installdir)),
        ("SizeOnDisk".into(), text("0")),
        ("AutoUpdateBehavior".into(), text("0")),
        ("UserConfig".into(), Vdf::map()),
        ("MountedConfig".into(), Vdf::map()),
    ]);
    vdf::write(&Document::new("AppState", value))
}

/// The account the client signs in with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Its 64-bit Steam id.
    pub id: u64,
    pub persona: String,
    /// Whether the client signs in by itself (a password or token remembered).
    pub remembered: bool,
}

impl Account {
    /// Its folder under `userdata`.
    pub fn folder(&self) -> u64 {
        self.id.saturating_sub(ACCOUNT_BASE)
    }
}

/// A piece of art of the library cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// The tall cover of the library grid.
    Portrait,
    /// The wide one of the store.
    Header,
    /// The background of a game's page.
    Hero,
    /// The game's title, drawn on the hero.
    Logo,
}

impl Art {
    fn names(self) -> &'static [&'static str] {
        match self {
            Self::Portrait => &["library_600x900.jpg", "library_600x900_2x.jpg"],
            Self::Header => &["header.jpg", "library_header.jpg"],
            Self::Hero => &["library_hero.jpg"],
            Self::Logo => &["logo.png"],
        }
    }
}

/// A game of the account: installed, being installed, or only owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub appid: u32,
    pub name: String,
    /// Its manifest when it is in a library.
    pub manifest: Option<Manifest>,
    /// Where the client installs it, and about how big it is, from `appinfo.vdf`.
    pub installdir: Option<String>,
    pub size: Option<u64>,
    /// Seconds since 1970, 0 for never.
    pub last_played: u64,
    pub playtime_minutes: u64,
}

impl Steam {
    /// The client of the user whose home is `home`: native first, then the Flatpak.
    pub fn find(home: &Path) -> Option<Self> {
        let native = [home.join(".local/share/Steam"), home.join(".steam/steam")];
        for root in native {
            if root.join("steamapps").is_dir() {
                return Some(Self {
                    root: root.canonicalize().unwrap_or(root),
                    dot_steam: home.join(".steam"),
                    flatpak: false,
                });
            }
        }
        let app = home.join(".var/app").join(FLATPAK);
        let root = app.join(".local/share/Steam");
        root.join("steamapps").is_dir().then(|| Self {
            root,
            dot_steam: app.join(".steam"),
            flatpak: true,
        })
    }

    /// The libraries of `libraryfolders.vdf`, the client's own folder first.
    pub fn libraries(&self) -> Vec<Library> {
        let mut libraries = vec![Library {
            path: self.root.clone(),
            label: None,
            space: None,
        }];
        let file = self.root.join("steamapps/libraryfolders.vdf");
        if let Some(doc) = document(&file) {
            for (_, folder) in doc.value.entries() {
                let Some(path) = folder.text_at(&["path"]).map(PathBuf::from) else {
                    continue;
                };
                if !path.is_absolute() || libraries.len() >= MAX_LIBRARIES {
                    continue;
                }
                let label = folder
                    .text_at(&["label"])
                    .filter(|l| !l.is_empty())
                    .map(str::to_owned);
                let same = |l: &Library| l.path == path || same_folder(&l.path, &path);
                match libraries.iter_mut().find(|l| same(l)) {
                    Some(library) => library.label = label,
                    None => libraries.push(Library {
                        path,
                        label,
                        space: None,
                    }),
                }
            }
        }
        libraries.retain(|l| l.steamapps().is_dir());
        for library in &mut libraries {
            library.space = space(&library.path);
        }
        libraries
    }

    /// The manifests of every library.
    pub fn manifests(&self) -> Vec<Manifest> {
        let mut manifests = Vec::new();
        for library in self.libraries() {
            let Ok(entries) = std::fs::read_dir(library.steamapps()) else {
                continue;
            };
            for entry in entries.flatten().take(MAX_MANIFESTS) {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                    continue;
                }
                if let Some(manifest) = read(&entry.path())
                    .and_then(|text| Manifest::parse(&text, &library.path))
                    .filter(|m| !manifests.iter().any(|o: &Manifest| o.appid == m.appid))
                {
                    manifests.push(manifest);
                }
            }
        }
        manifests
    }

    /// The account the client signed in with last, from `config/loginusers.vdf`.
    pub fn account(&self) -> Option<Account> {
        let doc = document(&self.root.join("config/loginusers.vdf"))?;
        doc.value.entries().iter().find_map(|(id, user)| {
            let flag = |key| user.text_at(&[key]) == Some("1");
            if !flag("MostRecent") {
                return None;
            }
            Some(Account {
                id: id.parse().ok()?,
                persona: user
                    .text_at(&["PersonaName"])
                    .or(user.text_at(&["AccountName"]))
                    .unwrap_or_default()
                    .to_owned(),
                remembered: flag("AllowAutoLogin") || flag("RememberPassword"),
            })
        })
    }

    /// Whether the client signs in without asking: the Games interface shows Steam's sign-in
    /// window otherwise (ADR 0062).
    pub fn signed_in(&self) -> bool {
        self.account().is_some_and(|a| a.remembered)
    }

    /// The game the client runs now, from `registry.vdf`'s `RunningAppID`.
    pub fn running(&self) -> Option<u32> {
        let doc = document(&self.dot_steam.join("registry.vdf"))?;
        let id = doc
            .value
            .number_at(&["HKCU", "Software", "Valve", "Steam", "RunningAppID"])?;
        u32::try_from(id).ok().filter(|&id| id != 0)
    }

    /// The apps the account has a trace of: in its `localconfig.vdf` and `sharedconfig.vdf`,
    /// and in the library cache. Ids only: tools and DLC are among them.
    pub fn account_apps(&self, account: &Account) -> BTreeSet<u32> {
        let user = self
            .root
            .join("userdata")
            .join(account.folder().to_string());
        let mut apps = BTreeSet::new();
        let files = [
            user.join("config/localconfig.vdf"),
            user.join("7/remote/sharedconfig.vdf"),
        ];
        for file in files {
            if let Some(doc) = document(&file)
                && let Some(map) = doc.value.path(&["Software", "Valve", "Steam", "apps"])
            {
                apps.extend(
                    map.entries()
                        .iter()
                        .filter_map(|(id, _)| id.parse::<u32>().ok()),
                );
            }
        }
        if let Ok(entries) = std::fs::read_dir(self.root.join("appcache/librarycache")) {
            for entry in entries.flatten().take(MAX_CACHE) {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let id = name.split(['_', '.']).next().unwrap_or_default();
                if let Ok(id) = id.parse() {
                    apps.insert(id);
                }
            }
        }
        apps.remove(&0);
        apps
    }

    /// Play time and last start of the account's games, from its `localconfig.vdf`; without
    /// an account known, from the user folder written last.
    fn playtimes(&self, account: Option<&Account>) -> Option<Vdf> {
        let users = self.root.join("userdata");
        let file = match account {
            Some(account) => users
                .join(account.folder().to_string())
                .join("config/localconfig.vdf"),
            None => {
                std::fs::read_dir(&users)
                    .ok()?
                    .flatten()
                    .take(MAX_USERS)
                    .map(|user| user.path().join("config/localconfig.vdf"))
                    .filter_map(|file| {
                        Some((std::fs::metadata(&file).ok()?.modified().ok()?, file))
                    })
                    .max()?
                    .1
            }
        };
        let doc = document(&file)?;
        doc.value
            .path(&["Software", "Valve", "Steam", "apps"])
            .cloned()
    }

    /// The games of the library: those of the libraries, then those the account owns (its
    /// traces whose `appinfo.vdf` type is a game), the last played first, then by name.
    pub fn games(&self) -> Vec<Game> {
        let manifests = self.manifests();
        let account = self.account();
        let mut wanted: BTreeSet<u32> = manifests.iter().map(|m| m.appid).collect();
        if let Some(account) = &account {
            wanted.extend(self.account_apps(account));
        }
        let infos = appinfo::read(&self.root.join("appcache/appinfo.vdf"), &wanted)
            .inspect_err(
                |error| tracing::warn!(%error, "the names of the account's games are not read"),
            )
            .unwrap_or_default();
        let times = self.playtimes(account.as_ref());
        let time = |appid: u32, key| {
            times
                .as_ref()
                .and_then(|t| t.number_at(&[&appid.to_string(), key]))
                .unwrap_or(0)
        };
        let mut games: Vec<Game> = Vec::new();
        for appid in wanted {
            let manifest = manifests.iter().find(|m| m.appid == appid).cloned();
            let info = infos.get(&appid);
            // An app without manifest is a game of the account only if appinfo says so.
            if manifest.is_none() && info.is_none_or(|i| i.kind != "game") {
                continue;
            }
            // Steam's own tools (Proton, its runtimes) have manifests too.
            if info.is_some_and(|i| i.kind == "tool" || i.kind == "config") {
                continue;
            }
            let name = info
                .map(|i| i.name.clone())
                .or_else(|| manifest.as_ref().map(|m| m.name.clone()))
                .unwrap_or_default();
            if name.is_empty() || tool_name(&name) {
                continue;
            }
            let last_played =
                time(appid, "LastPlayed").max(manifest.as_ref().map_or(0, |m| m.last_played));
            games.push(Game {
                appid,
                name,
                installdir: info.and_then(|i| i.installdir.clone()),
                size: info.and_then(|i| i.size),
                manifest,
                last_played,
                playtime_minutes: time(appid, "Playtime"),
            });
        }
        games.sort_by(|a, b| {
            b.last_played
                .cmp(&a.last_played)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        games
    }

    /// A piece of art of `appid` in the library cache, in any of the client's layouts.
    pub fn art(&self, appid: u32, art: Art) -> Option<PathBuf> {
        let cache = self.root.join("appcache/librarycache");
        let folder = cache.join(appid.to_string());
        for name in art.names() {
            let flat = cache.join(format!("{appid}_{name}"));
            if flat.is_file() {
                return Some(flat);
            }
            if folder.join(name).is_file() {
                return Some(folder.join(name));
            }
        }
        // The newer client keeps some of them one folder deeper, named by a checksum.
        let entries = std::fs::read_dir(&folder).ok()?;
        entries
            .flatten()
            .take(64)
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .find_map(|dir| {
                art.names()
                    .iter()
                    .map(|name| dir.join(name))
                    .find(|p| p.is_file())
            })
    }
}

/// Steam's tools also have manifests: not games.
fn tool_name(name: &str) -> bool {
    name.starts_with("Proton ")
        || name == "Proton Experimental"
        || name.starts_with("Steam Linux Runtime")
        || name.starts_with("Steamworks Common")
}

fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
