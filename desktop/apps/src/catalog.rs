//! The applications the view shows: those the launcher finds (`launcher::apps`), in the order of
//! their names, filtered by the launcher's search and by their category.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::OnceLock;

use icon_theme::Lookup;
use launcher::apps::Apps;
use launcher::search::{Haystack, terms};
use launcher::source::Command;
use mime_apps::{DesktopEntry, Dirs};
use sherlock_ui::apps as look;

use crate::categories::{self, Category};

/// An application of the grid.
#[derive(Debug, Clone)]
pub struct Tile {
    pub entry: DesktopEntry,
    /// What starts it, without a shell.
    pub command: Command,
    /// Its names, folded for the search.
    names: Haystack,
    /// Its category in the view, from its `Categories`.
    pub category: Category,
    /// Its icon file, once looked up (`Catalog::icon`).
    icon: OnceLock<Option<PathBuf>>,
}

impl Tile {
    pub fn name(&self) -> &str {
        &self.entry.name
    }

    /// Its desktop file id without `.desktop`, as the dock pins it.
    pub fn id(&self) -> &str {
        let id = self.entry.id.as_str();
        id.strip_suffix(".desktop").unwrap_or(id)
    }
}

/// Every application, sorted by name.
#[derive(Debug, Default)]
pub struct Catalog {
    apps: Apps,
    tiles: Vec<Tile>,
    /// Where an application without an icon of its own is looked for by its id, then by
    /// generic names: the session's themes in their `Applications` folders, then in their
    /// `Categories` folders.
    fallback: Option<(Lookup, Lookup)>,
}

impl Catalog {
    /// The applications of `apps` that something starts, sorted by folded name, then by desktop
    /// id: the order never depends on the order of the files.
    pub fn new(apps: Apps) -> Self {
        let mut tiles: Vec<Tile> = apps
            .entries()
            .filter_map(|(entry, names)| {
                Some(Tile {
                    command: apps.start(entry)?,
                    category: categories::of(&entry.categories),
                    entry: entry.clone(),
                    names: names.clone(),
                    icon: OnceLock::new(),
                })
            })
            .collect();
        tiles.sort_by(|a, b| {
            a.names
                .name()
                .cmp(b.names.name())
                .then_with(|| a.entry.id.cmp(&b.entry.id))
        });
        Self {
            apps,
            tiles,
            fallback: None,
        }
    }

    /// Looks the icons the entries do not name, or that their theme lacks, up in `lookup`
    /// (`Catalog::icon`).
    pub fn with_fallback(mut self, lookup: Lookup) -> Self {
        let apps = lookup.clone().context("Applications");
        self.fallback = Some((apps, lookup.context("Categories")));
        self
    }

    /// Reads the applications under `dirs`, as the launcher does: names in `locales`, no
    /// `NoDisplay`, `Hidden` or missing `TryExec`, a terminal for `Terminal=true`.
    pub fn load(dirs: &Dirs, locales: &[String], terminal: Option<Vec<OsString>>) -> Self {
        Self::new(Apps::load(dirs, locales, terminal).with_gpu_run(Apps::detect_gpu_run()))
    }

    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Looks every icon up now, off the interface's thread: the view then finds them at once.
    pub fn look_up_icons(&self) {
        for tile in &self.tiles {
            let _ = self.icon(tile);
        }
    }

    /// The icon file of `tile`, looked up the first time it is drawn: the one its entry names
    /// (`Icon`), in the session's themes, SherlockOS's first; else the one of its desktop id
    /// (`firefox`, `konsole` for `org.kde.konsole`); else a generic one, of its precise
    /// categories (a terminal), then of its category in the view. `None`, and the view shows
    /// its initial, only when no theme has any of them.
    pub fn icon(&self, tile: &Tile) -> Option<PathBuf> {
        tile.icon
            .get_or_init(|| {
                self.apps
                    .icon(&tile.entry)
                    .or_else(|| self.fallback_icon(tile))
            })
            .clone()
    }

    fn fallback_icon(&self, tile: &Tile) -> Option<PathBuf> {
        let (apps, generic) = self.fallback.as_ref()?;
        let (size, scale) = (look::ICON_LOOKUP, look::ICON_SCALE);
        let id = tile.id();
        let short = id.rsplit('.').next().map(str::to_lowercase);
        let own = [Some(id.to_owned()), short].into_iter().flatten();
        let precise = categories::specific_icons(&tile.entry.categories).map(String::from);
        own.chain(precise)
            .find_map(|name| apps.find(&name, size, scale))
            .or_else(|| {
                let name = tile.category.generic_icon()?;
                generic.find(name, size, scale)
            })
    }

    /// The categories that hold an application, in the order of the chips, `All` first.
    pub fn categories(&self) -> Vec<Category> {
        Category::ALL
            .into_iter()
            .filter(|c| *c == Category::All || self.tiles.iter().any(|t| t.category == *c))
            .collect()
    }

    /// The tiles whose desktop ids are `ids`, by their place in `tiles`, in the order of `ids`;
    /// the ids of applications gone are skipped.
    pub fn places(&self, ids: &[String]) -> Vec<usize> {
        ids.iter()
            .filter_map(|id| self.tiles.iter().position(|t| t.id() == id))
            .collect()
    }

    /// The tiles of `category` that match `query`, by their place in `tiles`: all of them in
    /// order for an empty query; otherwise the launcher's fuzzy search, best score first, then
    /// by name.
    pub fn filter(&self, query: &str, category: Category) -> Vec<usize> {
        let terms = terms(query);
        let tiles = self
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, tile)| category.holds(tile.category));
        if terms.is_empty() {
            return tiles.map(|(index, _)| index).collect();
        }
        let mut found: Vec<(u32, usize)> = tiles
            .filter_map(|(index, tile)| Some((tile.names.score(&terms)?, index)))
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        found.into_iter().map(|(_, index)| index).collect()
    }
}
