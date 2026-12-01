//! Where the model file lives (ADR 0024).
//!
//! `sherlock.glb` is not in this repository: it is downloaded by `just mascot` from the public
//! repository `dodolereporter/sherlock`, at a pinned revision checked by its SHA-256, with
//! its seasonal variants in `seasons/` next to it (lot M-02).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::Model;
use crate::season::{self, Date, Theme};

/// Environment variable that names the model file, ahead of every folder.
pub const VARIABLE: &str = "SHERLOCKOS_MASCOT";

/// Path of the model under a data folder.
pub const RELATIVE: &str = "sherlockos/mascot/sherlock.glb";

/// Folder of the seasonal models, next to `sherlock.glb`.
pub const SEASONS: &str = "seasons";

/// The places the model is looked for, in order:
///
/// 1. the file named by `SHERLOCKOS_MASCOT`;
/// 2. `$XDG_DATA_HOME/sherlockos/mascot/sherlock.glb`;
/// 3. `~/.local/share/sherlockos/mascot/sherlock.glb`;
/// 4. the same under every folder of `$XDG_DATA_DIRS` (`/usr/local/share:/usr/share` when
///    unset), where the system installs it.
pub fn candidates() -> Vec<PathBuf> {
    candidates_from(&|name| std::env::var_os(name))
}

/// The first candidate that is a file.
pub fn find() -> Option<PathBuf> {
    candidates().into_iter().find(|path| path.is_file())
}

/// The model to show on `date`: the outfit of the first of its themes (`season::themes`) found
/// next to a candidate, else `find`. Without a date, or with `SHERLOCKOS_MASCOT`, the file
/// `find` gives, as it is.
pub fn find_dressed(date: Option<Date>) -> Option<PathBuf> {
    dressed_from(&|name| std::env::var_os(name), date, &|path| path.is_file())
}

/// `find_dressed`, reading the environment through `var` and asking `exists` for each file.
pub fn dressed_from(
    var: &dyn Fn(&str) -> Option<OsString>,
    date: Option<Date>,
    exists: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let found = candidates_from(var);
    let named = var(VARIABLE).is_some_and(|value| !value.is_empty());
    if let Some(date) = date.filter(|_| !named) {
        for theme in season::themes(date) {
            if let Some(path) = found
                .iter()
                .map(|model| season_file(model, theme))
                .find(|path| exists(path))
            {
                return Some(path);
            }
        }
    }
    found.into_iter().find(|path| exists(path))
}

/// Where the outfit `theme` lies next to the model `model`.
pub fn season_file(model: &Path, theme: Theme) -> PathBuf {
    model.with_file_name(SEASONS).join(theme.file_name())
}

/// Reads the model to show on `date` (`find_dressed`); an outfit that cannot be read gives way
/// to `sherlock.glb`. `None` without a model, after saying why in the log.
pub fn open(date: Option<Date>) -> Option<Model> {
    let path = find_dressed(date)?;
    match Model::open(&path) {
        Ok(model) => {
            tracing::info!(path = %path.display(), "mascot");
            Some(model)
        }
        Err(err) => {
            tracing::warn!(path = %path.display(), "mascot: {err}");
            let plain = find().filter(|plain| *plain != path)?;
            Model::open(&plain)
                .inspect_err(|err| tracing::warn!(path = %plain.display(), "mascot: {err}"))
                .ok()
        }
    }
}

/// `candidates`, reading the environment through `var`.
pub fn candidates_from(var: &dyn Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let set = |name: &str| var(name).filter(|value| !value.is_empty());
    let mut found = Vec::new();
    if let Some(file) = set(VARIABLE) {
        found.push(PathBuf::from(file));
    }
    // The XDG specification ignores relative paths.
    if let Some(data) = set("XDG_DATA_HOME").map(PathBuf::from)
        && data.is_absolute()
    {
        found.push(data.join(RELATIVE));
    }
    if let Some(home) = set("HOME").map(PathBuf::from) {
        let path = home.join(".local/share").join(RELATIVE);
        if !found.contains(&path) {
            found.push(path);
        }
    }
    let dirs = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    for dir in std::env::split_paths(&dirs) {
        if dir.is_absolute() {
            found.push(Path::new(&dir).join(RELATIVE));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| OsString::from(v))
        }
    }

    #[test]
    fn the_variable_comes_first_then_the_user_then_the_system() {
        let vars = env(&[
            (VARIABLE, "/tmp/sherlock.glb"),
            ("XDG_DATA_HOME", "/data"),
            ("HOME", "/home/alex"),
            ("XDG_DATA_DIRS", "/usr/share"),
        ]);
        assert_eq!(
            candidates_from(&vars),
            [
                "/tmp/sherlock.glb",
                "/data/sherlockos/mascot/sherlock.glb",
                "/home/alex/.local/share/sherlockos/mascot/sherlock.glb",
                "/usr/share/sherlockos/mascot/sherlock.glb",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn the_outfit_of_the_day_comes_first_wherever_it_lies() {
        let vars = env(&[("HOME", "/home/alex"), ("XDG_DATA_DIRS", "/usr/share")]);
        let user = "/home/alex/.local/share/sherlockos/mascot";
        let system = "/usr/share/sherlockos/mascot";
        let files = [
            format!("{system}/sherlock.glb"),
            format!("{system}/seasons/sherlock-hiver.glb"),
            format!("{system}/seasons/sherlock-automne.glb"),
            format!("{user}/seasons/sherlock-automne.glb"),
        ];
        let exists = |path: &Path| files.iter().any(|f| Path::new(f) == path);
        let first_of_december = Some(Date::new(2026, 12, 1));
        // No Christmas file yet: the winter outfit, before the autumn one of the user's folder.
        assert_eq!(
            dressed_from(&vars, first_of_december, &exists),
            Some(PathBuf::from(format!(
                "{system}/seasons/sherlock-hiver.glb"
            )))
        );
        assert_eq!(
            dressed_from(&vars, Some(Date::new(2026, 10, 1)), &exists),
            Some(PathBuf::from(format!(
                "{user}/seasons/sherlock-automne.glb"
            )))
        );
        // No outfit for spring, none wanted, or a file named: sherlock.glb.
        let plain = Some(PathBuf::from(format!("{system}/sherlock.glb")));
        assert_eq!(
            dressed_from(&vars, Some(Date::new(2027, 4, 1)), &exists),
            plain
        );
        assert_eq!(dressed_from(&vars, None, &exists), plain);
        let named = env(&[
            (VARIABLE, "/tmp/sherlock.glb"),
            ("XDG_DATA_DIRS", "/usr/share"),
        ]);
        let exists = |path: &Path| path == Path::new("/tmp/sherlock.glb") || exists(path);
        assert_eq!(
            dressed_from(&named, first_of_december, &exists),
            Some(PathBuf::from("/tmp/sherlock.glb"))
        );
    }

    #[test]
    fn defaults_without_variables() {
        let vars = env(&[("HOME", "/home/alex"), ("XDG_DATA_HOME", "relative")]);
        assert_eq!(
            candidates_from(&vars),
            [
                "/home/alex/.local/share/sherlockos/mascot/sherlock.glb",
                "/usr/local/share/sherlockos/mascot/sherlock.glb",
                "/usr/share/sherlockos/mascot/sherlock.glb",
            ]
            .map(PathBuf::from)
        );
    }
}
