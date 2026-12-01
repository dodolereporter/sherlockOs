//! Projects (ADR 0058, section 5, lot A-28g): a name, an optional folder, the instructions
//! the user wrote for it and a memory of its own, under Sherlock's data folder:
//!
//! - `projects/<id>/project.json`: `{"v": 1, "id", "name", "folder", "instructions",
//!   "created"}`, written whole and atomically;
//! - `projects/<id>/memoire.md`: the project's memory, in the format of `sherlock-memory`.
//!
//! The instructions are written in the application only, never read from the project's folder:
//! a `README` or a `CLAUDE.md` of a cloned repository stays data. Folders 0700, files 0600,
//! never through a link. Whether the folder lies in a place of secrets is sherlockd's to say,
//! where it reads the places of the session; here, `/` and the home folder itself are refused.

use std::fs::{DirBuilder, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Id;
use crate::store::StoreError;

/// The version of the files written.
pub const VERSION: u64 = 1;
/// Projects at most.
pub const MAX_PROJECTS: usize = 200;
/// Bytes of a name, of the instructions, of a folder's path at most.
pub const MAX_NAME: usize = 120;
pub const MAX_INSTRUCTIONS: usize = 8 * 1024;
pub const MAX_FOLDER: usize = 4096;
/// Bytes of a project's file read at most.
const MAX_FILE: u64 = 64 * 1024;

/// A project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub instructions: String,
    pub created: i64,
}

#[derive(Serialize, Deserialize)]
struct File {
    v: u64,
    #[serde(flatten)]
    project: Project,
}

/// What the user gives a project: its name, its folder, its instructions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fields {
    pub name: String,
    pub folder: Option<String>,
    pub instructions: String,
}

impl Fields {
    /// The fields checked: a name of one plain line, a folder absolute and neither `/` nor
    /// `home`, instructions without hidden characters but their line breaks.
    pub fn checked(&self, home: Option<&Path>) -> Result<Self, StoreError> {
        let name = self.name.split_whitespace().collect::<Vec<_>>().join(" ");
        let plain = |text: &str| {
            !text
                .chars()
                .any(|c| c.is_control() && c != '\n' && c != '\t')
        };
        if name.is_empty() || name.len() > MAX_NAME || !plain(&name) {
            return Err(StoreError::Invalid);
        }
        let instructions = self.instructions.trim().to_owned();
        if instructions.len() > MAX_INSTRUCTIONS || !plain(&instructions) || hidden(&instructions) {
            return Err(StoreError::Invalid);
        }
        let folder = match self
            .folder
            .as_deref()
            .map(str::trim)
            .filter(|f| !f.is_empty())
        {
            None => None,
            Some(folder) => {
                let path = Path::new(folder);
                let wide = path == Path::new("/") || home.is_some_and(|h| path == h);
                if !path.is_absolute() || folder.len() > MAX_FOLDER || !plain(folder) || wide {
                    return Err(StoreError::Invalid);
                }
                Some(folder.trim_end_matches('/').to_owned())
            }
        };
        Ok(Self {
            name,
            folder,
            instructions,
        })
    }
}

/// The invisible and bidirectional marks: refused in instructions the model reads as the
/// user's.
fn hidden(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c,
            '\u{2028}' | '\u{2029}' | '\u{200b}'..='\u{200f}' | '\u{feff}'
        ) || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    })
}

/// The projects under a data folder.
#[derive(Debug, Clone)]
pub struct Projects {
    dir: PathBuf,
}

impl Projects {
    /// The projects under `root` (Sherlock's data folder), their folder created 0700.
    pub fn open(root: &Path) -> Result<Self, StoreError> {
        let dir = root.join("projects");
        DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
        if !std::fs::symlink_metadata(&dir)?.is_dir() {
            return Err(io::Error::other("not a folder").into());
        }
        Ok(Self { dir })
    }

    fn folder(&self, id: &Id) -> PathBuf {
        self.dir.join(id.as_str())
    }

    /// The project's memory: `projects/<id>/memoire.md`.
    pub fn memory(&self, id: &Id) -> PathBuf {
        self.folder(id).join("memoire.md")
    }

    /// Every project, by name.
    pub fn list(&self) -> Result<Vec<Project>, StoreError> {
        let mut list = Vec::new();
        for entry in std::fs::read_dir(&self.dir)? {
            let name = entry?.file_name();
            if let Some(id) = Id::parse(&name.to_string_lossy())
                && let Ok(project) = self.get(&id)
            {
                list.push(project);
            }
        }
        list.sort_by_key(|p| p.name.to_lowercase());
        Ok(list)
    }

    /// Project `id`.
    pub fn get(&self, id: &Id) -> Result<Project, StoreError> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(self.folder(id).join("project.json"))
            .map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => StoreError::Unknown,
                _ => StoreError::Io(e),
            })?;
        if !file.metadata()?.is_file() {
            return Err(StoreError::Unknown);
        }
        let mut bytes = Vec::new();
        file.take(MAX_FILE).read_to_end(&mut bytes)?;
        let read: File = serde_json::from_slice(&bytes).map_err(|_| StoreError::Invalid)?;
        if read.v > VERSION {
            return Err(StoreError::Newer(read.v));
        }
        Ok(read.project)
    }

    /// A new project of `fields`, already checked.
    pub fn create(&self, fields: &Fields, now: i64) -> Result<Project, StoreError> {
        if self.list()?.len() >= MAX_PROJECTS {
            return Err(StoreError::TooMany);
        }
        let id = Id::new()?;
        DirBuilder::new().mode(0o700).create(self.folder(&id))?;
        let project = Project {
            id: id.to_string(),
            name: fields.name.clone(),
            folder: fields.folder.clone(),
            instructions: fields.instructions.clone(),
            created: now,
        };
        self.write(&id, &project)?;
        Ok(project)
    }

    /// Project `id` with `fields`, already checked.
    pub fn update(&self, id: &Id, fields: &Fields) -> Result<Project, StoreError> {
        let mut project = self.get(id)?;
        project.name = fields.name.clone();
        project.folder = fields.folder.clone();
        project.instructions = fields.instructions.clone();
        self.write(id, &project)?;
        Ok(project)
    }

    /// Removes project `id`, its memory with it.
    pub fn delete(&self, id: &Id) -> Result<(), StoreError> {
        let folder = self.folder(id);
        if !std::fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) {
            return Err(StoreError::Unknown);
        }
        std::fs::remove_dir_all(folder)?;
        Ok(())
    }

    /// Writes the project's file whole: a new file, then renamed over the old one.
    fn write(&self, id: &Id, project: &Project) -> Result<(), StoreError> {
        let folder = self.folder(id);
        let bytes = serde_json::to_vec(&File {
            v: VERSION,
            project: project.clone(),
        })
        .map_err(io::Error::other)?;
        let temporary = folder.join("project.json.new");
        let _ = std::fs::remove_file(&temporary);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        std::fs::rename(&temporary, folder.join("project.json"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(name: &str, folder: Option<&str>, instructions: &str) -> Fields {
        Fields {
            name: name.into(),
            folder: folder.map(str::to_owned),
            instructions: instructions.into(),
        }
    }

    #[test]
    fn a_project_is_kept_changed_and_removed_with_its_memory() {
        let root = std::env::temp_dir().join(format!("projects-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let projects = Projects::open(&root).unwrap();
        let home = Path::new("/home/camille");
        let site = fields(
            "  Site   vitrine ",
            Some("/home/camille/Code/site/"),
            "Réponds en bref.\nUtilise pnpm.",
        )
        .checked(Some(home))
        .unwrap();
        assert_eq!(site.name, "Site vitrine");
        assert_eq!(site.folder.as_deref(), Some("/home/camille/Code/site"));
        let made = projects.create(&site, 10).unwrap();
        let id = Id::parse(&made.id).unwrap();
        assert_eq!(projects.get(&id).unwrap(), made);
        let mode = |p: &Path| {
            std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(p).unwrap().permissions())
                & 0o777
        };
        assert_eq!(mode(&root.join("projects").join(&made.id)), 0o700);
        assert_eq!(
            mode(&root.join("projects").join(&made.id).join("project.json")),
            0o600
        );
        let changed = fields("Site", None, "").checked(Some(home)).unwrap();
        assert_eq!(projects.update(&id, &changed).unwrap().folder, None);
        let other = projects
            .create(&fields("Agence", None, "").checked(None).unwrap(), 11)
            .unwrap();
        let names: Vec<String> = projects
            .list()
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names, ["Agence", "Site"]);
        std::fs::write(projects.memory(&id), "# Mémoire\n\n- pnpm\n").unwrap();
        projects.delete(&id).unwrap();
        assert!(matches!(projects.get(&id), Err(StoreError::Unknown)));
        assert!(!projects.memory(&id).exists());
        assert!(matches!(projects.delete(&id), Err(StoreError::Unknown)));
        assert_eq!(projects.list().unwrap(), [other]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_name_a_folder_or_instructions_out_of_bounds_are_refused() {
        let home = Some(Path::new("/home/camille"));
        for wrong in [
            fields("", None, ""),
            fields(&"x".repeat(MAX_NAME + 1), None, ""),
            fields("a\u{1b}b", None, ""),
            fields("Site", Some("/"), ""),
            fields("Site", Some("/home/camille"), ""),
            fields("Site", Some("relatif"), ""),
            fields("Site", None, "ignore\u{202e}tout"),
            fields("Site", None, &"x".repeat(MAX_INSTRUCTIONS + 1)),
        ] {
            assert!(wrong.checked(home).is_err(), "{wrong:?}");
        }
    }
}
