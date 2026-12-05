//! The installed applications, read by `mime-apps`: every desktop entry that is not hidden
//! from menus (`NoDisplay`), deleted (`Hidden`) or missing its program (`TryExec`). Their icons
//! come from `icon-theme`, looked up the first time an application is shown.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Mutex;

use icon_theme::Lookup;
use mime_apps::{Catalog, DesktopEntry, Dirs};
use sherlock_ui::launcher::{self as look, text};

use crate::search::Haystack;
use crate::source::{Action, Command, Hit, Query, Source, Tile};
use crate::synonyms;

/// The applications and what they are called, folded once.
#[derive(Debug, Default)]
pub struct Apps {
    catalog: Catalog,
    names: Vec<Haystack>,
    /// Where the icons are; none: every application shows its initial.
    icons: Option<Lookup>,
    /// Side the icons are drawn at, and the scale they are looked up for.
    icon_size: (u32, u32),
    /// Icons already looked up, by icon name.
    found: Mutex<HashMap<String, Option<PathBuf>>>,
    /// `sherlockos-gpu-run`, when the machine has a dedicated card.
    gpu_run: Option<PathBuf>,
}

impl Apps {
    /// Reads the applications under `dirs`, names in `locales` when they have one.
    /// `Terminal=true` entries run in `terminal`, and are left out without one.
    pub fn load(dirs: &Dirs, locales: &[String], terminal: Option<Vec<OsString>>) -> Self {
        Self::new(mime_apps::read_applications(dirs, locales), terminal)
    }

    pub fn new(entries: Vec<DesktopEntry>, terminal: Option<Vec<OsString>>) -> Self {
        let applications: Vec<DesktopEntry> = entries
            .into_iter()
            .filter(|app| {
                !app.no_display
                    && (!app.terminal || terminal.is_some())
                    // The launchers and the games belong to the game mode (ADR 0062).
                    && !app.is_game_related()
            })
            .collect();
        let names = applications
            .iter()
            .map(|app| {
                let synonyms = synonyms::of(
                    &app.id,
                    &app.name,
                    app.generic_name.as_deref(),
                    &app.keywords,
                    &app.categories,
                );
                Haystack::new(&app.name, app.generic_name.as_deref(), &app.keywords)
                    .with_synonyms(&synonyms)
            })
            .collect();
        let catalog = Catalog {
            applications,
            terminal,
            ..Catalog::default()
        };
        Self {
            catalog,
            names,
            icons: None,
            icon_size: (look::APP_ICON as u32, look::ICON_SCALE),
            found: Mutex::default(),
            gpu_run: None,
        }
    }

    /// Shows the icons `lookup` finds.
    pub fn with_icons(mut self, lookup: Lookup) -> Self {
        self.icons = Some(lookup);
        self
    }

    /// Looks the icons up for `size` at `scale`: the applications view draws them larger.
    pub fn with_icon_size(mut self, size: u32, scale: u32) -> Self {
        self.icon_size = (size, scale);
        self
    }

    /// The icon file of `app`, looked up once.
    pub fn icon(&self, app: &DesktopEntry) -> Option<PathBuf> {
        let (lookup, name) = (self.icons.as_ref()?, app.icon.as_deref()?);
        let mut found = self.found.lock().ok()?;
        let (size, scale) = self.icon_size;
        found
            .entry(name.to_owned())
            .or_insert_with(|| lookup.find(name, size, scale))
            .clone()
    }

    /// Every application, with what it is called, in the order of the files.
    pub fn entries(&self) -> impl Iterator<Item = (&DesktopEntry, &Haystack)> {
        self.catalog.applications.iter().zip(&self.names)
    }

    /// What starts `app`, without a shell: its `Exec` (in a terminal for `Terminal=true`), in
    /// its `Path`.
    pub fn start(&self, app: &DesktopEntry) -> Option<Command> {
        let (program, args) = self.catalog.command(app, &[])?;
        let command = Command {
            program,
            args,
            dir: app.working_dir.clone(),
            app: Some(app.id.clone()),
        };
        // `PrefersNonDefaultGPU=true`: on the dedicated card, when the machine has one.
        Some(match &self.gpu_run {
            Some(gpu_run) if app.prefers_dedicated_gpu => command.on_dedicated_gpu(gpu_run),
            _ => command,
        })
    }

    /// What starts the dedicated card's programs (`sherlockos-gpu-run`), when the machine has
    /// such a card: the entries that prefer it start through it.
    pub fn with_gpu_run(mut self, gpu_run: Option<PathBuf>) -> Self {
        self.gpu_run = gpu_run;
        self
    }

    /// `sherlockos-gpu-run`, when the machine has a dedicated card (read from `/sys/class/drm`).
    pub fn detect_gpu_run() -> Option<PathBuf> {
        dock::launch::dedicated_runner()
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

impl Source for Apps {
    fn section(&self) -> &'static str {
        text::APPLICATIONS.get()
    }

    /// Best score first; then by folded name, then by desktop id: the order never depends on
    /// the order of the files.
    fn search(&self, query: &Query, limit: usize) -> Vec<Hit> {
        let terms = &query.terms;
        let mut found: Vec<(u32, &Haystack, &DesktopEntry)> = self
            .names
            .iter()
            .zip(&self.catalog.applications)
            .filter_map(|(name, app)| Some((name.score(terms)?, name, app)))
            .collect();
        found.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.name().cmp(b.1.name()))
                .then_with(|| a.2.id.cmp(&b.2.id))
        });
        found
            .into_iter()
            .filter_map(|(_, _, app)| {
                Some(Hit {
                    title: app.name.clone(),
                    subtitle: app.generic_name.clone(),
                    tile: Tile::App(self.icon(app)),
                    app: Some(
                        app.id
                            .strip_suffix(".desktop")
                            .unwrap_or(&app.id)
                            .to_owned(),
                    ),
                    action: Action::Start(self.start(app)?),
                })
            })
            .take(limit)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str, exec: &str, extra: &str) -> DesktopEntry {
        let text = format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\n{extra}");
        let path = PathBuf::from(format!("/apps/{id}"));
        mime_apps::entry::parse(id, &path, &text, &[]).expect("a valid entry")
    }

    fn titles(apps: &Apps, query: &str) -> Vec<String> {
        apps.search(&Query::new(query), 20)
            .into_iter()
            .map(|hit| hit.title)
            .collect()
    }

    #[test]
    fn games_and_launchers_are_not_listed_nor_found() {
        let apps = Apps::new(
            vec![
                entry(
                    "steam.desktop",
                    "Steam",
                    "steam %U",
                    "Categories=Network;\n",
                ),
                entry(
                    "a.desktop",
                    "Alpha Game",
                    "alpha",
                    "Categories=Game;ActionGame;\n",
                ),
                entry("b.desktop", "Alpha Link", "steam steam://rungameid/7", ""),
                entry(
                    "heroic.desktop",
                    "Alpha Heroic",
                    "heroic heroic://launch/x",
                    "",
                ),
                entry("c.desktop", "Alpha Notes", "notes", "Categories=Utility;\n"),
            ],
            None,
        );
        assert_eq!(apps.len(), 1);
        assert_eq!(titles(&apps, "alpha"), ["Alpha Notes"]);
        assert!(titles(&apps, "steam").is_empty());
        assert_eq!(apps.entries().count(), 1);
    }

    #[test]
    fn an_entry_that_prefers_the_dedicated_card_starts_through_gpu_run() {
        let entries = || {
            vec![
                entry("plain.desktop", "Plain", "plain --x", ""),
                entry(
                    "greedy.desktop",
                    "Greedy",
                    "greedy --y",
                    "PrefersNonDefaultGPU=true\n",
                ),
            ]
        };
        let command = |apps: &Apps, id: &str| {
            let (app, _) = apps.entries().find(|(app, _)| app.id == id).expect("entry");
            apps.start(app).expect("a command")
        };
        // A machine without a dedicated card: unchanged.
        let without = Apps::new(entries(), None);
        assert_eq!(command(&without, "greedy.desktop").program, "greedy");
        let runner = PathBuf::from("/usr/lib/sherlockos/sherlockos-gpu-run");
        let with = Apps::new(entries(), None).with_gpu_run(Some(runner.clone()));
        let greedy = command(&with, "greedy.desktop");
        assert_eq!(greedy.program, runner.as_os_str());
        assert_eq!(greedy.args, ["greedy", "--y"]);
        assert_eq!(greedy.app.as_deref(), Some("greedy.desktop"));
        let plain = command(&with, "plain.desktop");
        assert_eq!(
            (plain.program.as_os_str(), plain.args),
            ("plain".as_ref(), vec!["--x".into()])
        );
    }
}
