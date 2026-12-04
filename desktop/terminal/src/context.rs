//! What the prompt's segments and the project's sidebar show about the shell's folder: its
//! git branch and changes, its toolchain, its recipes, its compose file and containers. Read
//! off the window's thread after each prompt (git and docker are asked, two seconds at most).

use std::path::{Path, PathBuf};

use crate::project::{self, GitState, Service, Toolchain};
use crate::recipes::{self, Found};

/// The folder's context.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub directory: Option<PathBuf>,
    /// The project's root: the folder of `.git`, or the folder itself.
    pub root: Option<PathBuf>,
    pub git: Option<GitState>,
    pub toolchain: Option<Toolchain>,
    pub recipes: Option<Found>,
    pub compose: Option<PathBuf>,
    pub services: Vec<Service>,
}

impl Context {
    /// The project's name: its root's folder, as the tabs of the board name them.
    pub fn project(&self) -> Option<String> {
        let root = self.root.as_ref().or(self.directory.as_ref())?;
        if home().as_deref() == Some(root.as_path()) {
            return Some("~".into());
        }
        root.file_name().map(|n| n.to_string_lossy().into_owned())
    }

    /// The branch, or the short commit when detached.
    pub fn branch(&self) -> Option<String> {
        let git = self.git.as_ref()?;
        git.branch.clone().or_else(|| git.detached.clone())
    }

    pub fn running(&self) -> usize {
        project::running_count(&self.services)
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// `path` with the home folder written `~`.
pub fn tilde(path: &Path) -> String {
    if let Some(home) = home()
        && let Ok(rest) = path.strip_prefix(&home)
    {
        if rest.as_os_str().is_empty() {
            return "~".into();
        }
        return format!("~/{}", rest.display());
    }
    path.display().to_string()
}

/// Reads the context of `directory`. Blocking: run it off the window's thread.
pub fn read(directory: &Path) -> Context {
    let root = project::search_dirs(directory)
        .into_iter()
        .find(|dir| dir.join(".git").exists());
    let compose = project::compose_file(directory);
    let services = compose
        .as_deref()
        .map(project::services)
        .unwrap_or_default();
    Context {
        directory: Some(directory.to_path_buf()),
        root,
        git: project::git_state(directory),
        toolchain: project::toolchain(directory),
        recipes: recipes::find(directory),
        compose,
        services,
    }
}

/// The local time as « 21:46 »: the offset of the machine's zone is asked once to `date`.
pub fn clock() -> String {
    static OFFSET: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    let offset = *OFFSET.get_or_init(|| {
        project::run_bounded("date", &["+%z"], None, std::time::Duration::from_secs(1))
            .and_then(|out| parse_offset(out.trim()))
            .unwrap_or(0)
    });
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let minutes = (now + offset).rem_euclid(86_400) / 60;
    sherlock_ui::i18n::Region::current().clock((minutes / 60) as u8, (minutes % 60) as u8)
}

/// `+0100` → 3600 seconds.
fn parse_offset(text: &str) -> Option<i64> {
    let (sign, digits) = match text.as_bytes().first()? {
        b'+' => (1, &text[1..]),
        b'-' => (-1, &text[1..]),
        _ => return None,
    };
    if digits.len() != 4 {
        return None;
    }
    let hours: i64 = digits[..2].parse().ok()?;
    let minutes: i64 = digits[2..].parse().ok()?;
    Some(sign * (hours * 3600 + minutes * 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_offsets() {
        assert_eq!(parse_offset("+0100"), Some(3600));
        assert_eq!(parse_offset("-0530"), Some(-(5 * 3600 + 30 * 60)));
        assert_eq!(parse_offset("UTC"), None);
    }

    #[test]
    fn the_project_is_named_by_its_root() {
        let context = Context {
            directory: Some("/srv/projets/api/src".into()),
            root: Some("/srv/projets/api".into()),
            ..Context::default()
        };
        assert_eq!(context.project().as_deref(), Some("api"));
        assert_eq!(tilde(Path::new("/srv/x")), "/srv/x");
    }
}
