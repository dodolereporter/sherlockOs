//! Files dropped on the dock (lot D-21n), as on macOS: on an application, it opens them (« Ouvrir
//! avec »), when it says it opens their types; on the trash, they go to the trash; on the
//! downloads stack, they are copied into its folder. Dragged over the dock, the icon under the
//! pointer says whether it takes them: magnified and ringed when it does, dimmed when it does
//! not, and the source learns it (`wl_data_offer.accept`). From Evidence, from any application,
//! and from the Flatpak ones through the document portal (`dnd`, `portal`). Every step goes to
//! the log.

use std::path::{Path, PathBuf};

use iced::{Point, Task};

use crate::app::{Dock, Message};
use crate::dnd::Dragged;
use crate::entry::DesktopEntry;
use crate::items::Kind;

/// What an icon does with the files dropped on it.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Opens them with this application.
    OpenWith(Box<DesktopEntry>),
    /// Puts them in the trash.
    Trash,
    /// Copies them into the stack's folder.
    CopyInto(PathBuf),
}

/// Files dragged over the dock: their paths and types once read, and the icon under the
/// pointer with what it would do (`None` when it refuses them).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileDrop {
    pub files: Vec<Dragged>,
    pub at: Option<Point>,
    pub target: Option<(usize, Option<Action>)>,
}

/// Whether `app` opens `file`: its type, or one it derives from, is among those it declares.
pub fn opens(app: &DesktopEntry, file: &Dragged) -> bool {
    file.types
        .iter()
        .any(|kind| app.mime_types.iter().any(|m| m == kind))
}

/// What the icon of `kind` does with `files`: an application that opens every one of them, the
/// trash, a stack whose folder does not hold them already. `None`: it refuses them.
pub fn action(kind: &Kind, files: &[Dragged]) -> Option<Action> {
    if files.is_empty() {
        return None;
    }
    let inside = |folder: &Path| files.iter().all(|f| f.path.parent() == Some(folder));
    match kind {
        Kind::App(app) if files.iter().all(|f| opens(app, f)) => {
            Some(Action::OpenWith(app.clone()))
        }
        Kind::Trash(_) => Some(Action::Trash),
        Kind::Stack(folder) if !inside(folder) => Some(Action::CopyInto(folder.clone())),
        _ => None,
    }
}

/// `name` in `folder`, or with « (2) », « (3) »… before its extension when that is taken.
pub fn free_name(folder: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let first = folder.join(name);
    if !first.exists() {
        return first;
    }
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or(name).to_string_lossy();
    let extension = path.extension().map(|e| e.to_string_lossy());
    (2..)
        .map(|n| {
            let numbered = match &extension {
                Some(ext) => format!("{stem} ({n}).{ext}"),
                None => format!("{stem} ({n})"),
            };
            folder.join(numbered)
        })
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// Copies `paths` into `folder`, a name already there taken by a numbered one; a folder is
/// not copied (Evidence does that, with its progress). How many were copied.
pub fn copy_into(paths: &[PathBuf], folder: &Path) -> usize {
    let mut copied = 0;
    for path in paths {
        let (Some(name), false) = (path.file_name(), path.is_dir()) else {
            tracing::info!(path = %path.display(), "not copied into the stack: a folder");
            continue;
        };
        let to = free_name(folder, name);
        match std::fs::copy(path, &to) {
            Ok(_) => {
                tracing::info!(from = %path.display(), to = %to.display(), "copied into the stack");
                copied += 1;
            }
            Err(error) => tracing::warn!(%error, path = %path.display(), "not copied"),
        }
    }
    copied
}

/// Opens `paths` with `app`, its `Exec` read again from its desktop file for its field codes
/// (`%f`, `%F`, `%u`, `%U`).
pub fn open_with(app: &DesktopEntry, paths: &[PathBuf]) {
    let entry = mime_apps::entry::read_entry(&app.file)
        .and_then(|text| mime_apps::entry::parse(&app.id, &app.file, &text, &[]));
    let Some((program, args)) = entry.and_then(|e| e.command(paths)) else {
        tracing::warn!(app = %app.id, "no command opens the files");
        return;
    };
    let dir = app.path.as_deref().map(Path::new);
    match crate::launch::spawn(Path::new(&program), &args, dir, None, Some(&app.id)) {
        Ok(pid) => tracing::info!(app = %app.id, pid, count = paths.len(), "files opened"),
        Err(error) => tracing::warn!(%error, app = %app.id, "files not opened"),
    }
}

/// Puts `paths` in the trash of `trash`. How many went.
pub fn trash(paths: &[PathBuf], trash: &evidence::trash::Trash) -> usize {
    let mut gone = 0;
    for path in paths {
        match trash.put(path) {
            Ok(_) => {
                tracing::info!(path = %path.display(), "put in the trash from the dock");
                gone += 1;
            }
            Err(error) => tracing::warn!(%error, path = %path.display(), "not put in the trash"),
        }
    }
    gone
}

impl Dock {
    /// Files dragged over the dock at `point`: the icon under it, and whether it takes them.
    pub fn files_over(&mut self, point: Point) -> Task<Message> {
        let now = self.clock();
        let _ = self.hover(Some(point), now);
        let drop = self.file_drop.get_or_insert_with(FileDrop::default);
        drop.at = Some(point);
        self.retarget_drop()
    }

    /// The files dragged, read as they entered.
    pub fn files_known(&mut self, files: Vec<Dragged>) -> Task<Message> {
        tracing::info!(count = files.len(), "files dragged over the dock read");
        self.file_drop.get_or_insert_with(FileDrop::default).files = files;
        self.retarget_drop()
    }

    /// They went elsewhere, or were refused.
    pub fn files_left(&mut self) -> Task<Message> {
        self.file_drop = None;
        let now = self.clock();
        let _ = self.hover(None, now);
        Task::none()
    }

    /// The icon under the files and what it does with them, told to the source when it
    /// changes.
    fn retarget_drop(&mut self) -> Task<Message> {
        let Some(drop) = &self.file_drop else {
            return Task::none();
        };
        let layout = self.layout(self.now);
        let index = drop.at.and_then(|p| layout.icon_at(p));
        let target = index.map(|i| {
            let kind = &self.items[i].kind;
            (i, action(kind, &drop.files))
        });
        let takes = |t: &Option<(usize, Option<Action>)>| t.as_ref().is_some_and(|t| t.1.is_some());
        let changed = takes(&target) != takes(&drop.target);
        if target.as_ref().map(|t| t.0) != drop.target.as_ref().map(|t| t.0) {
            match &target {
                Some((i, Some(_))) => {
                    tracing::info!(icon = %self.items[*i].name, "takes the files")
                }
                Some((i, None)) => tracing::info!(icon = %self.items[*i].name, "refuses the files"),
                None => tracing::debug!("files between the icons"),
            }
        }
        let taken = takes(&target);
        if let Some(drop) = &mut self.file_drop {
            drop.target = target;
        }
        if changed && let Some(link) = &self.dnd {
            link.send(crate::dnd::Command::TakeFiles(taken));
        }
        Task::none()
    }

    /// The files dropped on the icon that took them: it does what it said.
    pub fn files_dropped(&mut self, paths: Vec<PathBuf>) -> Task<Message> {
        let action = self
            .file_drop
            .take()
            .and_then(|d| d.target)
            .and_then(|t| t.1);
        let now = self.clock();
        let _ = self.hover(None, now);
        let Some(action) = action else {
            tracing::info!("files dropped where nothing takes them");
            return Task::none();
        };
        tracing::info!(count = paths.len(), ?action, "files dropped on the dock");
        self.run_drop(action, paths);
        Task::none()
    }

    /// Runs `action` on `paths`, off the interface thread: the copies and the trash may wait on
    /// a disk.
    fn run_drop(&self, action: Action, paths: Vec<PathBuf>) {
        match action {
            Action::OpenWith(app) => {
                let worked = std::thread::Builder::new()
                    .name("dock-open".into())
                    .spawn(move || open_with(&app, &paths));
                if let Err(error) = worked {
                    tracing::warn!(%error, "cannot open the files");
                }
            }
            Action::Trash => {
                let worked =
                    std::thread::Builder::new()
                        .name("dock-trash".into())
                        .spawn(move || match evidence::trash::Trash::user() {
                            Some(bin) => {
                                trash(&paths, &bin);
                            }
                            None => tracing::warn!("no trash: the files stay"),
                        });
                if let Err(error) = worked {
                    tracing::warn!(%error, "cannot put the files in the trash");
                }
            }
            Action::CopyInto(folder) => {
                let worked =
                    std::thread::Builder::new()
                        .name("dock-copy".into())
                        .spawn(move || {
                            copy_into(&paths, &folder);
                        });
                if let Err(error) = worked {
                    tracing::warn!(%error, "cannot copy the files into the stack");
                }
            }
        }
    }
}
