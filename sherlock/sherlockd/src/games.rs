//! The games of the session, for the games server (lot A-18, ADR 0044): what Steam, Lutris and
//! Heroic have installed, natively or as Flatpak, read from their own files (Steam's KeyValues,
//! Heroic's JSON) or their own listing (`lutris --list-games --json`), within bounds; the cards
//! of `/sys/class/drm`; Proton's log of a Steam game. Nothing here starts a game.

use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::files_server::date;
use crate::own_server::{masked, plain};

/// Bytes read of a launcher's file, of `lutris`'s listing, of a Proton log's end.
const MAX_FILE: u64 = 16 * 1024 * 1024;
const MAX_LOG: u64 = 256 * 1024;
/// Steam libraries, manifests, user folders and cards looked at, at most.
const MAX_LIBRARIES: usize = 16;
const MAX_MANIFESTS: usize = 4000;
const MAX_USERS: usize = 16;
const MAX_CARDS: usize = 8;
/// Nesting of a KeyValues file, its entries at most.
const MAX_DEPTH: usize = 32;
const MAX_ENTRIES: usize = 200_000;
/// How long `lutris` may take to list its games.
const LIST_TIMEOUT: Duration = Duration::from_secs(20);

pub const STEAM_FLATPAK: &str = "com.valvesoftware.Steam";
pub const LUTRIS_FLATPAK: &str = "net.lutris.Lutris";
pub const HEROIC_FLATPAK: &str = "com.heroicgameslauncher.hgl";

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
    fn flatpak(&self, id: &str) -> Option<PathBuf> {
        let dir = self.home.join(".var/app").join(id);
        (dir.is_dir() && self.program("flatpak").is_some()).then_some(dir)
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

/// An installed game, as its launcher knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    /// `steam:<appid>`, `lutris:<slug>`, `heroic:<runner>:<appName>`.
    pub id: String,
    pub name: String,
    pub install: Install,
    pub size: Option<u64>,
    pub last_played: Option<String>,
    pub playtime: Option<String>,
}

impl Game {
    pub fn launcher(&self) -> &str {
        self.id.split(':').next().unwrap_or_default()
    }
}

/// A file of a launcher: a regular file, never through a final link, `MAX_FILE` at most.
fn read(path: &Path) -> Option<String> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn json(path: &Path) -> Option<Value> {
    serde_json::from_str(&read(path)?).ok()
}

/// A value of Valve's KeyValues text format (`.vdf`, `.acf`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vdf {
    Text(String),
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    /// The value of `key`, whatever its case (Steam writes `apps` and `Apps`).
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Self::Map(entries) => entries
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Self::Text(_) => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Map(_) => None,
        }
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Self::Map(entries) => entries,
            Self::Text(_) => &[],
        }
    }

    fn path(&self, keys: &[&str]) -> Option<&Vdf> {
        keys.iter().try_fold(self, |value, key| value.get(key))
    }
}

/// One token of KeyValues.
enum Token {
    Open,
    Close,
    Text(String),
}

fn tokens(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => tokens.push(Token::Open),
            '}' => tokens.push(Token::Close),
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '"' => {
                let mut value = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => value.push('\n'),
                            Some('t') => value.push('\t'),
                            Some(other) => value.push(other),
                            None => break,
                        },
                        other => value.push(other),
                    }
                }
                tokens.push(Token::Text(value));
            }
            c if c.is_whitespace() => {}
            c => {
                let mut value = String::from(c);
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() || matches!(c, '{' | '}' | '"') {
                        break;
                    }
                    value.push(c);
                    chars.next();
                }
                // `[$WIN32]`: a condition after a value, ignored.
                if !value.starts_with('[') {
                    tokens.push(Token::Text(value));
                }
            }
        }
        if tokens.len() > MAX_ENTRIES * 2 {
            break;
        }
    }
    tokens
}

/// `text` as KeyValues: its keys and values, `MAX_DEPTH` levels at most. `None` when it is not.
pub fn vdf(text: &str) -> Option<Vdf> {
    fn map(tokens: &mut std::vec::IntoIter<Token>, depth: usize) -> Option<Vec<(String, Vdf)>> {
        let mut entries = Vec::new();
        loop {
            let key = match tokens.next() {
                None if depth == 0 => return Some(entries),
                Some(Token::Close) if depth > 0 => return Some(entries),
                Some(Token::Text(key)) => key,
                _ => return None,
            };
            let value = match tokens.next()? {
                Token::Text(value) => Vdf::Text(value),
                Token::Open if depth < MAX_DEPTH => Vdf::Map(map(tokens, depth + 1)?),
                _ => return None,
            };
            entries.push((key, value));
        }
    }
    Some(Vdf::Map(map(&mut tokens(text).into_iter(), 0)?))
}

/// Minutes as people say them: `45 min`, `12 h 05`.
fn minutes(minutes: u64) -> String {
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {:02}", minutes / 60, minutes % 60)
    }
}

/// A plain name of Steam's tools, which are not games: Proton, its runtimes, its libraries.
fn steam_tool(name: &str) -> bool {
    ["Proton", "Steam Linux Runtime", "Steamworks Common"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// The Steam installations: native (`~/.local/share/Steam`, `~/.steam/steam`), Flatpak.
pub fn steam_roots(places: &Places) -> Vec<(PathBuf, Install)> {
    let mut roots: Vec<(PathBuf, Install)> = Vec::new();
    let flatpak = places
        .flatpak(STEAM_FLATPAK)
        .map(|dir| dir.join(".local/share/Steam"));
    let candidates = [
        (Some(places.data_home.join("Steam")), Install::Native),
        (Some(places.home.join(".steam/steam")), Install::Native),
        (flatpak, Install::Flatpak),
    ];
    for (root, install) in candidates {
        let Some(root) = root.and_then(|r| r.canonicalize().ok()) else {
            continue;
        };
        if root.join("steamapps").is_dir() && !roots.iter().any(|(r, _)| *r == root) {
            roots.push((root, install));
        }
    }
    roots
}

/// Steam's library folders of `root`: itself, then those of `libraryfolders.vdf`.
pub fn steam_libraries(root: &Path) -> Vec<PathBuf> {
    let mut libraries = vec![root.to_owned()];
    let file = read(&root.join("steamapps/libraryfolders.vdf")).and_then(|t| vdf(&t));
    let folders = file.as_ref().and_then(|f| f.get("libraryfolders"));
    for (_, folder) in folders.map(Vdf::entries).unwrap_or_default() {
        let Some(path) = folder.get("path").and_then(Vdf::text) else {
            continue;
        };
        let path = PathBuf::from(path);
        if path.is_absolute() && !libraries.contains(&path) && libraries.len() < MAX_LIBRARIES {
            libraries.push(path);
        }
    }
    libraries
}

/// The play time of each game of `root`, in minutes, from the latest user's `localconfig.vdf`.
fn steam_playtimes(root: &Path) -> Option<Vdf> {
    let users = std::fs::read_dir(root.join("userdata")).ok()?;
    let newest = users
        .flatten()
        .take(MAX_USERS)
        .map(|user| user.path().join("config/localconfig.vdf"))
        .filter_map(|file| Some((std::fs::metadata(&file).ok()?.modified().ok()?, file)))
        .max()?;
    let config = vdf(&read(&newest.1)?)?;
    config
        .path(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"])
        .cloned()
}

/// The games Steam has installed under `root`, its tools left aside.
pub fn steam_games(root: &Path, install: Install) -> Vec<Game> {
    let playtimes = steam_playtimes(root);
    let mut games = Vec::new();
    for library in steam_libraries(root) {
        let Ok(entries) = std::fs::read_dir(library.join("steamapps")) else {
            continue;
        };
        for entry in entries.flatten().take(MAX_MANIFESTS) {
            let name = entry.file_name();
            let Some(appid) = name
                .to_str()
                .and_then(|n| n.strip_prefix("appmanifest_"))
                .and_then(|n| n.strip_suffix(".acf"))
                .filter(|n| steam_appid(n))
            else {
                continue;
            };
            let Some(state) = read(&entry.path())
                .and_then(|t| vdf(&t))
                .and_then(|m| m.get("AppState").cloned())
            else {
                continue;
            };
            let field = |key| state.get(key).and_then(Vdf::text);
            let number = |key| field(key).and_then(|v| v.parse::<u64>().ok());
            let title = plain(field("name").unwrap_or(appid), 100);
            // StateFlags 4: fully installed.
            let installed = number("StateFlags").is_some_and(|f| f & 4 != 0);
            if field("appid") != Some(appid) || !installed || steam_tool(&title) {
                continue;
            }
            let playtime = playtimes
                .as_ref()
                .and_then(|p| p.path(&[appid, "Playtime"]))
                .and_then(Vdf::text)
                .and_then(|m| m.parse().ok())
                .map(minutes);
            let last_played = number("LastPlayed")
                .filter(|t| *t > 0)
                .and_then(|t| i64::try_from(t).ok())
                .map(date);
            games.push(Game {
                id: format!("steam:{appid}"),
                name: title,
                install,
                size: number("SizeOnDisk"),
                last_played,
                playtime,
            });
        }
    }
    games
}

/// A Steam application id: 1 to 10 digits.
pub fn steam_appid(text: &str) -> bool {
    (1..=10).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

/// A Lutris slug: `[a-z0-9-]`, 1 to 128, not starting with `-`.
pub fn lutris_slug(text: &str) -> bool {
    (1..=128).contains(&text.len())
        && !text.starts_with('-')
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A Heroic application name: `[A-Za-z0-9_-]`, 1 to 64, not starting with `-`.
pub fn heroic_app(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && !text.starts_with('-')
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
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

/// What `program` prints on `args`, within `LIST_TIMEOUT` and `MAX_FILE`; `None` if it fails.
fn output(places: &Places, program: &Path, args: &[&str]) -> Option<String> {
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
        let _ = stdout.take(MAX_FILE).read_to_end(&mut bytes);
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

/// How Lutris is installed, if it is.
pub fn lutris(places: &Places) -> Option<Install> {
    if places.program("lutris").is_some() && places.data_home.join("lutris").is_dir() {
        Some(Install::Native)
    } else {
        places.flatpak(LUTRIS_FLATPAK).map(|_| Install::Flatpak)
    }
}

/// The games Lutris has installed, from its own listing.
pub fn lutris_games(places: &Places, install: Install) -> Vec<Game> {
    let listing = ["--list-games", "--installed", "--json"];
    let text = match install {
        Install::Native => places
            .program("lutris")
            .and_then(|p| output(places, &p, &listing)),
        Install::Flatpak => places.program("flatpak").and_then(|p| {
            let mut args = vec!["run", LUTRIS_FLATPAK];
            args.extend(listing);
            output(places, &p, &args)
        }),
    };
    // Lutris may print a line or two before its JSON.
    let games = text
        .as_deref()
        .and_then(|t| t.find('[').map(|at| &t[at..]))
        .and_then(|t| serde_json::from_str::<Vec<Value>>(t).ok())
        .unwrap_or_default();
    let shown = |v: &Value| match v {
        Value::String(text) if !text.is_empty() => Some(plain(text, 40)),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    games
        .iter()
        .filter_map(|game| {
            let slug = game["slug"].as_str().filter(|s| lutris_slug(s))?;
            Some(Game {
                id: format!("lutris:{slug}"),
                name: plain(game["name"].as_str().unwrap_or(slug), 100),
                install,
                size: None,
                last_played: shown(&game["lastplayed"]),
                playtime: shown(&game["playtime"]),
            })
        })
        .collect()
}

/// Heroic's configuration folder, and how it is installed, if it is.
pub fn heroic(places: &Places) -> Option<(PathBuf, Install)> {
    let native = places.config_home.join("heroic");
    if native.is_dir() {
        return Some((native, Install::Native));
    }
    places
        .flatpak(HEROIC_FLATPAK)
        .map(|dir| (dir.join("config/heroic"), Install::Flatpak))
        .filter(|(dir, _)| dir.is_dir())
}

/// The games Heroic has installed: Epic's (Legendary) and GOG's, with their play time.
pub fn heroic_games(config: &Path, install: Install) -> Vec<Game> {
    let times = json(&config.join("store/timestamp.json")).unwrap_or(Value::Null);
    let game = |runner: &str, app: &str, title: &str, size: Option<u64>| {
        let time = &times[app];
        Game {
            id: format!("heroic:{runner}:{app}"),
            name: plain(title, 100),
            install,
            size,
            last_played: time["lastPlayed"].as_str().map(|t| plain(t, 40)),
            playtime: time["totalPlayed"].as_u64().map(minutes),
        }
    };
    let mut games = Vec::new();
    let epic = json(&config.join("legendaryConfig/legendary/installed.json"));
    for (app, entry) in epic
        .as_ref()
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if heroic_app(app) {
            let title = entry["title"].as_str().unwrap_or(app);
            games.push(game(
                "legendary",
                app,
                title,
                entry["install_size"].as_u64(),
            ));
        }
    }
    let gog = json(&config.join("gog_store/installed.json"));
    let installed = gog.as_ref().and_then(|g| g["installed"].as_array());
    for entry in installed.into_iter().flatten() {
        let Some(app) = entry["appName"].as_str().filter(|a| heroic_app(a)) else {
            continue;
        };
        // GOG's list has no title: the folder the game is in names it.
        let folder = entry["install_path"].as_str().map(Path::new);
        let title = folder
            .and_then(Path::file_name)
            .and_then(|n| n.to_str())
            .unwrap_or(app);
        games.push(game("gog", app, title, None));
    }
    games
}

/// Every installed game of every launcher found.
pub fn all_games(places: &Places) -> Vec<Game> {
    let mut games = Vec::new();
    for (root, install) in steam_roots(places) {
        games.extend(steam_games(&root, install));
    }
    if let Some(install) = lutris(places) {
        games.extend(lutris_games(places, install));
    }
    if let Some((config, install)) = heroic(places) {
        games.extend(heroic_games(&config, install));
    }
    games
}

/// The cards of `/sys/class/drm`: vendor, driver, power state, the one that started the screen.
pub fn cards(places: &Places) -> Vec<Value> {
    let Ok(entries) = std::fs::read_dir(places.sys.join("class/drm")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| {
            n.strip_prefix("card")
                .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
        })
        .collect();
    names.sort();
    names
        .into_iter()
        .take(MAX_CARDS)
        .map(|name| {
            let device = places.sys.join("class/drm").join(&name).join("device");
            let text = |file: &str| {
                std::fs::read_to_string(device.join(file))
                    .ok()
                    .map(|t| plain(t.trim(), 40))
            };
            let vendor = match text("vendor").as_deref() {
                Some("0x10de") => "NVIDIA",
                Some("0x1002") => "AMD",
                Some("0x8086") => "Intel",
                Some(_) => "autre",
                None => "?",
            };
            let driver = std::fs::read_link(device.join("driver"))
                .ok()
                .and_then(|l| l.file_name().map(|n| plain(&n.to_string_lossy(), 40)));
            serde_json::json!({
                "carte": name,
                "fabricant": vendor,
                "pilote": driver,
                // `active`, or `suspended`: the card sleeps (lot J-18).
                "alimentation": text("power/runtime_status"),
                "ecran_de_demarrage": text("boot_vga").map(|b| b == "1"),
            })
        })
        .collect()
}

/// The last `lines` of Proton's log of the Steam game `appid` (`~/steam-<appid>.log`, written
/// when the game runs with `PROTON_LOG=1`), masked and without hidden characters. `None` when
/// there is none.
pub fn proton_log(places: &Places, appid: &str, lines: usize) -> Option<Vec<String>> {
    let path = places.home.join(format!("steam-{appid}.log"));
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
            .map(|line| masked(&plain(line, 500)))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyvalues_read_with_their_case_escapes_and_bounds() {
        let text = "// a comment\n\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\
                    \"/games/Steam \\\"x\\\"\"\n\t\t\"Apps\" { \"620\" \"1\" }\n\t}\n}\n";
        let file = vdf(text).unwrap();
        let folder = file.path(&["libraryfolders", "0"]).unwrap();
        assert_eq!(
            folder.get("path").and_then(Vdf::text),
            Some("/games/Steam \"x\"")
        );
        assert!(folder.path(&["apps", "620"]).is_some(), "any case");
        assert!(vdf("\"a\" { \"b\"").is_none(), "unclosed");
        assert!(vdf("}").is_none());
        let deep = "\"a\" {".repeat(MAX_DEPTH + 2);
        assert!(vdf(&deep).is_none(), "too deep");
    }

    #[test]
    fn identifiers_never_options_paths_nor_urls() {
        assert!(steam_appid("1145360") && !steam_appid("") && !steam_appid("12a"));
        assert!(!steam_appid("12345678901"));
        assert!(lutris_slug("hades") && lutris_slug("the-witcher-3"));
        for bad in ["-x", "../x", "a b", "Hades", "a/b", "x;y", ""] {
            assert!(!lutris_slug(bad), "{bad}");
        }
        assert!(heroic_app("Fortnite_x-1") && !heroic_app("--no-gui"));
        assert!(!heroic_app("a&runner=x") && !heroic_app("a/../b"));
        assert_eq!(minutes(45), "45 min");
        assert_eq!(minutes(725), "12 h 05");
        assert!(steam_tool("Proton 9.0") && !steam_tool("Hades"));
    }
}
