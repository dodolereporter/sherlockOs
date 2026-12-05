//! Heroic as a source of games (ADR 0044), read only for now: the games it installed from Epic
//! (Legendary) and GOG, with their play time, launched by `heroic://launch`. Installing,
//! removing and Wine versions stay in Heroic until this source learns them (`docs/games.md`).

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{Capabilities, Error, Id, Install, LastPlayed, Launch, Listed, Places, Played, Source};

pub const KEY: &str = "heroic";
pub const FLATPAK: &str = "com.heroicgameslauncher.hgl";
/// Bytes read of one of Heroic's files, at most.
const MAX_FILE: u64 = 16 * 1024 * 1024;

/// What Heroic names a game by, after `heroic:`: `legendary:<appName>` or `gog:<appName>`.
pub fn valid(local: &str) -> bool {
    match local.split_once(':') {
        Some(("legendary" | "gog", app)) => app_name(app),
        _ => false,
    }
}

/// A Heroic application name: `[A-Za-z0-9_-]`, 1 to 64, not starting with `-`.
fn app_name(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && !text.starts_with('-')
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

#[derive(Debug, Clone)]
pub struct Heroic {
    places: Places,
    /// Its configuration folder.
    config: PathBuf,
    install: Install,
}

impl Heroic {
    pub fn find(places: &Places) -> Option<Self> {
        let native = places.config_home.join("heroic");
        let (config, install) = if native.is_dir() {
            (native, Install::Native)
        } else {
            places
                .flatpak(FLATPAK)
                .map(|dir| (dir.join("config/heroic"), Install::Flatpak))
                .filter(|(dir, _)| dir.is_dir())?
        };
        Some(Self {
            places: places.clone(),
            config,
            install,
        })
    }
}

fn json(path: &Path) -> Option<Value> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE).read_to_end(&mut bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// The games Heroic installed, from its configuration folder `config`.
pub fn read(config: &Path, install: Install) -> Vec<Listed> {
    let times = json(&config.join("store/timestamp.json")).unwrap_or(Value::Null);
    let game = |runner: &str, app: &str, title: &str, size: Option<u64>| {
        let time = &times[app];
        Listed {
            id: Id::new(KEY, &format!("{runner}:{app}")),
            name: title.to_owned(),
            installed: true,
            size,
            last_played: time["lastPlayed"]
                .as_str()
                .map(|t| LastPlayed::Text(t.to_owned())),
            playtime: time["totalPlayed"].as_u64().map(Played::Minutes),
            install,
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
        if app_name(app) {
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
        let Some(app) = entry["appName"].as_str().filter(|a| app_name(a)) else {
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

impl Source for Heroic {
    fn key(&self) -> &'static str {
        KEY
    }

    fn install(&self) -> Install {
        self.install
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            launch: true,
            ..Capabilities::default()
        }
    }

    fn games(&self) -> Vec<Listed> {
        read(&self.config, self.install)
    }

    fn name(&self) -> &'static str {
        "Heroic"
    }

    fn launcher(&self) -> Option<Launch> {
        self.places
            .launcher(self.install, "heroic", FLATPAK, Vec::new())
            .ok()
    }

    fn launch(&self, id: &Id) -> Result<Launch, Error> {
        let Some((runner, app)) = id.local().split_once(':').filter(|_| valid(id.local())) else {
            return Err(Error::NotFound(id.to_string()));
        };
        let args = vec![
            String::from("--no-gui"),
            format!("heroic://launch?appName={app}&runner={runner}"),
        ];
        self.places.launcher(self.install, "heroic", FLATPAK, args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_epic_and_gog_games_with_their_time() {
        let dir = std::env::temp_dir().join(format!("games-heroic-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "legendaryConfig/legendary/installed.json",
            r#"{"Fortnite": {"title": "Fortnite", "install_size": 30000000000},
                "a&runner=x": {"title": "Evil"}}"#,
        );
        write(
            "gog_store/installed.json",
            r#"{"installed": [{"appName": "1207658924", "install_path": "/jeux/Gwent"}]}"#,
        );
        write(
            "store/timestamp.json",
            r#"{"Fortnite": {"totalPlayed": 95, "lastPlayed": "2026-11-27T20:00:00Z"}}"#,
        );
        let games = read(&dir, Install::Native);
        let ids: Vec<&str> = games.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["heroic:legendary:Fortnite", "heroic:gog:1207658924"]);
        assert_eq!(games[0].playtime, Some(Played::Minutes(95)));
        assert_eq!(games[1].name, "Gwent");
        assert!(Id::parse(ids[0]).is_some() && Id::parse(ids[1]).is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
