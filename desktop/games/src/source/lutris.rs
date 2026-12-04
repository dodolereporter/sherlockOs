//! Lutris as a source of games (ADR 0044): its installed games from its own listing
//! (`lutris --list-games --installed --json`), launched by `lutris:rungame/<slug>`. It neither
//! installs nor removes from our interface.

use serde_json::Value;

use super::{Capabilities, Error, Id, Install, LastPlayed, Launch, Listed, Places, Played, Source};

pub const KEY: &str = "lutris";
pub const FLATPAK: &str = "net.lutris.Lutris";

/// A Lutris slug: `[a-z0-9-]`, 1 to 128, not starting with `-`.
pub fn valid(local: &str) -> bool {
    (1..=128).contains(&local.len())
        && !local.starts_with('-')
        && local
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[derive(Debug, Clone)]
pub struct Lutris {
    places: Places,
    install: Install,
}

impl Lutris {
    pub fn find(places: &Places) -> Option<Self> {
        let install =
            if places.program("lutris").is_some() && places.data_home.join("lutris").is_dir() {
                Install::Native
            } else {
                places.flatpak(FLATPAK).map(|_| Install::Flatpak)?
            };
        Some(Self {
            places: places.clone(),
            install,
        })
    }
}

/// The games of Lutris' JSON listing, which may follow a line or two of its log.
pub fn parse(text: &str, install: Install) -> Vec<Listed> {
    let games = text
        .find('[')
        .and_then(|at| serde_json::from_str::<Vec<Value>>(&text[at..]).ok())
        .unwrap_or_default();
    let shown = |v: &Value| match v {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    games
        .iter()
        .filter_map(|game| {
            let slug = game["slug"].as_str().filter(|s| valid(s))?;
            Some(Listed {
                id: Id::new(KEY, slug),
                name: game["name"].as_str().unwrap_or(slug).to_owned(),
                installed: true,
                size: None,
                last_played: shown(&game["lastplayed"]).map(LastPlayed::Text),
                playtime: shown(&game["playtime"]).map(Played::Text),
                install,
            })
        })
        .collect()
}

impl Source for Lutris {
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
        let listing = ["--list-games", "--installed", "--json"];
        let text = match self.install {
            Install::Native => self
                .places
                .program("lutris")
                .and_then(|p| super::output(&self.places, &p, &listing)),
            Install::Flatpak => self.places.program("flatpak").and_then(|p| {
                let mut args = vec!["run", FLATPAK];
                args.extend(listing);
                super::output(&self.places, &p, &args)
            }),
        };
        text.map(|t| parse(&t, self.install)).unwrap_or_default()
    }

    fn name(&self) -> &'static str {
        "Lutris"
    }

    fn launcher(&self) -> Option<Launch> {
        self.places
            .launcher(self.install, "lutris", FLATPAK, Vec::new())
            .ok()
    }

    fn launch(&self, id: &Id) -> Result<Launch, Error> {
        if id.source() != KEY || !valid(id.local()) {
            return Err(Error::NotFound(id.to_string()));
        }
        let address = format!("lutris:rungame/{}", id.local());
        self.places
            .launcher(self.install, "lutris", FLATPAK, vec![address])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_its_listing_after_its_log() {
        let text = "2026-11-28 INFO Startup\n[{\"slug\": \"celeste\", \"name\": \"Celeste\", \
                    \"playtime\": \"1:30:00\", \"lastplayed\": 1795000000}, \
                    {\"slug\": \"--evil\", \"name\": \"Evil\"}]";
        let games = parse(text, Install::Native);
        assert_eq!(
            games.len(),
            1,
            "a slug that could pass for an option is left out"
        );
        assert_eq!(games[0].id.as_str(), "lutris:celeste");
        assert_eq!(games[0].playtime, Some(Played::Text("1:30:00".into())));
        assert_eq!(
            games[0].last_played,
            Some(LastPlayed::Text("1795000000".into()))
        );
        assert!(parse("no listing", Install::Native).is_empty());
    }
}
