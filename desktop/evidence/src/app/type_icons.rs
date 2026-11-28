//! The icons of the files by their type (lot E-16): the type of each name and the icon of each
//! type are found off the interface thread, once, and kept for the life of the window. Until
//! then, and when the theme has none, a glyph of the type's family shows.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use sherlock_ui::icon::Icon;

use super::{App, Message};
use crate::icons::{AppIcon, TypeIcons};
use crate::listing::{Entry, Kind};

/// Names typed in one pass at most: a huge folder is typed in several.
pub const BATCH: usize = 2000;

/// What one pass found: the key of each name, and the icon of each key new to it.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub keys: Vec<(PathBuf, String)>,
    pub icons: Vec<(String, Option<(PathBuf, AppIcon)>)>,
}

/// The types and icons known.
#[derive(Debug, Default)]
pub struct Known {
    /// The key of each file: its type, or `app:<icon>` for a `.desktop` file.
    keys: HashMap<PathBuf, String>,
    /// The icon of each key; `None` when the theme has none.
    icons: HashMap<String, Option<(PathBuf, AppIcon)>>,
    finder: Option<Arc<TypeIcons>>,
    busy: bool,
}

impl Known {
    /// The icon of the theme for `entry`, if it is known and the theme has one.
    pub fn icon(&self, entry: &Entry) -> Option<&AppIcon> {
        self.found(entry).map(|(_, icon)| icon)
    }

    /// The file and the icon of the theme for `entry`.
    pub fn found(&self, entry: &Entry) -> Option<&(PathBuf, AppIcon)> {
        self.icons.get(self.keys.get(&entry.path)?)?.as_ref()
    }

    /// The glyph of the family of `entry`'s type, while its icon is not known or missing.
    pub fn glyph(&self, entry: &Entry) -> Icon {
        let key = self.keys.get(&entry.path).map_or("", String::as_str);
        family_glyph(key).unwrap_or_else(|| entry.icon())
    }
}

/// The glyph of the family of a type: image, sound, video; none for the others.
pub fn family_glyph(mime: &str) -> Option<Icon> {
    match mime.split('/').next()? {
        "image" => Some(Icon::Image),
        "audio" => Some(Icon::Music),
        "video" => Some(Icon::Video),
        _ => None,
    }
}

/// Types the names of `paths` and finds the icons of the keys not in `known`.
pub fn find(
    finder: &TypeIcons,
    catalog: &mime_apps::Catalog,
    paths: Vec<PathBuf>,
    known: &HashSet<String>,
) -> Found {
    let mut found = Found::default();
    let mut asked: HashSet<String> = HashSet::new();
    for path in paths {
        let mime = catalog.mime.type_of(&path, false);
        let key = TypeIcons::key(&path, &mime);
        if !known.contains(&key) && asked.insert(key.clone()) {
            let icon = finder.icon(&key, &catalog.mime);
            found.icons.push((key.clone(), icon));
        }
        found.keys.push((path, key));
    }
    found
}

impl App {
    /// Asks for the types and icons of the files shown that are not known yet, one pass at a
    /// time, once the applications and types are read.
    pub(super) fn type_icon_tasks(&mut self) -> Task<Message> {
        if self.type_icons.busy {
            return Task::none();
        }
        let Some(catalog) = self.catalog.clone() else {
            return Task::none();
        };
        let unknown =
            |e: &&Entry| e.kind != Kind::Folder && !self.type_icons.keys.contains_key(&e.path);
        let side = self
            .column_dirs
            .iter()
            .chain(self.peek.as_ref())
            .flat_map(|c| c.entries.iter());
        let paths: Vec<PathBuf> = self
            .entries
            .iter()
            .chain(side)
            .filter(unknown)
            .map(|e| e.path.clone())
            .take(BATCH)
            .collect();
        if paths.is_empty() {
            return Task::none();
        }
        let finder = self
            .type_icons
            .finder
            .get_or_insert_with(|| {
                let data: Vec<PathBuf> = catalog.dirs.data().cloned().collect();
                let theme = icon_theme::user_theme(&catalog.dirs.config_home);
                Arc::new(TypeIcons::new(
                    &data,
                    Some(self.config.home.as_path()),
                    theme.as_deref(),
                ))
            })
            .clone();
        self.type_icons.busy = true;
        let known: HashSet<String> = self.type_icons.icons.keys().cloned().collect();
        Task::perform(
            async move { find(&finder, &catalog, paths, &known) },
            Message::TypeIcons,
        )
    }

    pub(super) fn type_icons_found(&mut self, found: Found) {
        self.type_icons.busy = false;
        self.type_icons.keys.extend(found.keys);
        self.type_icons.icons.extend(found.icons);
    }

    /// The icon of the theme for a file, if known.
    pub(crate) fn type_icon(&self, entry: &Entry) -> Option<&AppIcon> {
        self.type_icons.icon(entry)
    }

    /// The glyph of a file while its icon is not known or missing.
    pub(crate) fn type_glyph(&self, entry: &Entry) -> Icon {
        self.type_icons.glyph(entry)
    }
}
