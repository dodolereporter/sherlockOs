//! What the Games interface changes in Steam's files (ADR 0062), always with the client stopped
//! (`client::Client::stop`) except the install, which the client finds when it starts again:
//! a manifest written in the chosen library, a game removed or moved to another library, the
//! Proton version chosen for a game, a prefix put aside for Proton to make it again.

use std::io;
use std::path::{Path, PathBuf};

use crate::steam::{self, Manifest};
use crate::vdf::{self, Document, Vdf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}: {1}")]
    Io(String, io::Error),
    #[error("the game is already in {0}")]
    Exists(String),
    #[error("{0} is not a file of Steam this interface can change")]
    Format(String),
}

fn io(path: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
    move |error| Error::Io(path.display().to_string(), error)
}

/// Writes `text` to `path` whole or not at all: a temporary file renamed over it.
pub(crate) fn write_whole(path: &Path, text: &str) -> Result<(), Error> {
    let tmp = path.with_extension("sherlockos-tmp");
    std::fs::write(&tmp, text).map_err(io(&tmp))?;
    std::fs::rename(&tmp, path).map_err(io(path))
}

/// The manifest's path of `appid` in `library`.
pub fn manifest_path(library: &Path, appid: u32) -> PathBuf {
    library.join(format!("steamapps/appmanifest_{appid}.acf"))
}

/// Asks the client to install `appid` in `library`: its manifest, written there.
pub fn queue_install(
    library: &Path,
    appid: u32,
    name: &str,
    installdir: &str,
) -> Result<PathBuf, Error> {
    if installdir.is_empty() || installdir.contains('/') || installdir == ".." {
        return Err(Error::Format(installdir.to_owned()));
    }
    let path = manifest_path(library, appid);
    if path.exists() {
        return Err(Error::Exists(library.display().to_string()));
    }
    write_whole(&path, &steam::install_manifest(appid, name, installdir))?;
    Ok(path)
}

/// What a game leaves when removed: its folder, its manifest, its partial download. Its prefix
/// and its shader cache stay (the saves of the prefix, the next install's shaders).
pub fn uninstall(manifest: &Manifest) -> Result<(), Error> {
    let steamapps = manifest.library.join("steamapps");
    for folder in [
        manifest.folder(),
        steamapps
            .join("downloading")
            .join(manifest.appid.to_string()),
        steamapps.join("temp").join(manifest.appid.to_string()),
    ] {
        match std::fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(io(&folder)(error));
            }
            _ => {}
        }
    }
    let path = manifest_path(&manifest.library, manifest.appid);
    std::fs::remove_file(&path).map_err(io(&path))
}

/// Moves a game to `library`: a rename on the same file system, a copy (with `progress` called
/// with the bytes copied) then the removal otherwise. The manifest moves last: until then the
/// client still finds the game where it was.
pub fn move_to(
    manifest: &Manifest,
    library: &Path,
    progress: &mut dyn FnMut(u64),
) -> Result<(), Error> {
    let from = manifest.folder();
    let to = library.join("steamapps/common").join(&manifest.installdir);
    let new_manifest = manifest_path(library, manifest.appid);
    if to.exists() || new_manifest.exists() {
        return Err(Error::Exists(library.display().to_string()));
    }
    let common = library.join("steamapps/common");
    std::fs::create_dir_all(&common).map_err(io(&common))?;
    match std::fs::rename(&from, &to) {
        Ok(()) => {}
        Err(error) if error.raw_os_error() == Some(libc::EXDEV) => {
            let mut copied = 0;
            if let Err(error) = copy_tree(&from, &to, &mut copied, progress) {
                // The half copy goes; the game stays whole where it was.
                let _ = std::fs::remove_dir_all(&to);
                return Err(error);
            }
            std::fs::remove_dir_all(&from).map_err(io(&from))?;
        }
        Err(error) => return Err(io(&from)(error)),
    }
    let old_manifest = manifest_path(&manifest.library, manifest.appid);
    std::fs::copy(&old_manifest, &new_manifest).map_err(io(&new_manifest))?;
    std::fs::remove_file(&old_manifest).map_err(io(&old_manifest))
}

fn copy_tree(
    from: &Path,
    to: &Path,
    copied: &mut u64,
    progress: &mut dyn FnMut(u64),
) -> Result<(), Error> {
    let meta = std::fs::symlink_metadata(from).map_err(io(from))?;
    if meta.file_type().is_symlink() {
        let target = std::fs::read_link(from).map_err(io(from))?;
        std::os::unix::fs::symlink(target, to).map_err(io(to))
    } else if meta.is_dir() {
        std::fs::create_dir(to).map_err(io(to))?;
        for entry in std::fs::read_dir(from).map_err(io(from))? {
            let entry = entry.map_err(io(from))?;
            copy_tree(&entry.path(), &to.join(entry.file_name()), copied, progress)?;
        }
        Ok(())
    } else {
        let bytes = std::fs::copy(from, to).map_err(io(to))?;
        *copied += bytes;
        progress(*copied);
        Ok(())
    }
}

/// Bytes of a folder, links not followed: what a move copies.
pub fn size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_dir() {
        std::fs::read_dir(path)
            .map(|entries| entries.flatten().map(|e| size(&e.path())).sum())
            .unwrap_or(0)
    } else {
        meta.len()
    }
}

/// Chooses the Proton version of `appid` in `config.vdf` (`None`: Steam's default), as the
/// client writes it.
pub fn choose_tool(config: &Path, appid: u32, tool: Option<&str>) -> Result<(), Error> {
    let mut doc = match std::fs::read_to_string(config) {
        Ok(text) => vdf::parse(&text).ok_or_else(|| Error::Format(config.display().to_string()))?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Document::new("InstallConfigStore", Vdf::map())
        }
        Err(error) => return Err(io(config)(error)),
    };
    let mapping = doc
        .value
        .map_mut("Software")
        .map_mut("Valve")
        .map_mut("Steam")
        .map_mut("CompatToolMapping");
    let id = appid.to_string();
    match tool {
        Some(name) => {
            let entry = mapping.map_mut(&id);
            entry.set("name", Vdf::Text(name.to_owned()));
            entry.set("config", Vdf::Text(String::new()));
            entry.set("priority", Vdf::Text("250".into()));
        }
        None => mapping.remove(&id),
    }
    if let Some(parent) = config.parent() {
        std::fs::create_dir_all(parent).map_err(io(parent))?;
    }
    write_whole(config, &vdf::write(&doc))
}

/// The prefix of `appid` in `library`.
pub fn prefix(library: &Path, appid: u32) -> PathBuf {
    library.join("steamapps/compatdata").join(appid.to_string())
}

/// Puts the prefix aside as `<appid>.sherlockos-<stamp>`: Proton makes a new one at the next
/// start; the old one is never removed here. Returns where it went, `None` without a prefix.
pub fn repair_prefix(library: &Path, appid: u32, stamp: &str) -> Result<Option<PathBuf>, Error> {
    let prefix = prefix(library, appid);
    if !prefix.exists() {
        return Ok(None);
    }
    let mut aside = prefix.with_file_name(format!("{appid}.sherlockos-{stamp}"));
    let mut n = 2;
    while aside.exists() {
        aside = prefix.with_file_name(format!("{appid}.sherlockos-{stamp}-{n}"));
        n += 1;
    }
    std::fs::rename(&prefix, &aside).map_err(io(&prefix))?;
    Ok(Some(aside))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::Status;

    fn dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("games-ops-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a/steamapps/common")).unwrap();
        std::fs::create_dir_all(dir.join("b/steamapps")).unwrap();
        dir
    }

    fn installed(root: &Path) -> Manifest {
        let library = root.join("a");
        queue_install(&library, 620, "Portal 2", "Portal 2").unwrap();
        let game = library.join("steamapps/common/Portal 2");
        std::fs::create_dir_all(game.join("bin")).unwrap();
        std::fs::write(game.join("bin/portal2"), vec![7u8; 4096]).unwrap();
        std::os::unix::fs::symlink("bin/portal2", game.join("run")).unwrap();
        let text = std::fs::read_to_string(manifest_path(&library, 620)).unwrap();
        Manifest::parse(&text, &library).unwrap()
    }

    #[test]
    fn queues_an_install_once() {
        let root = dir("queue");
        let library = root.join("b");
        let path = queue_install(&library, 620, "Portal 2", "Portal 2").unwrap();
        let manifest = Manifest::parse(&std::fs::read_to_string(&path).unwrap(), &library).unwrap();
        assert_eq!(manifest.status(), Status::Queued);
        assert!(matches!(
            queue_install(&library, 620, "Portal 2", "Portal 2"),
            Err(Error::Exists(_))
        ));
        assert!(matches!(
            queue_install(&library, 1, "x", "../x"),
            Err(Error::Format(_))
        ));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn moves_then_removes() {
        let root = dir("move");
        let manifest = installed(&root);
        assert_eq!(size(&manifest.folder()), 4096 + "bin/portal2".len() as u64);
        let mut seen = 0;
        move_to(&manifest, &root.join("b"), &mut |bytes| seen = bytes).unwrap();
        let moved = root.join("b/steamapps/common/Portal 2");
        assert!(moved.join("bin/portal2").is_file());
        assert!(!manifest.folder().exists());
        assert!(!manifest_path(&root.join("a"), 620).exists());
        let text = std::fs::read_to_string(manifest_path(&root.join("b"), 620)).unwrap();
        let manifest = Manifest::parse(&text, &root.join("b")).unwrap();
        let _ = seen;

        std::fs::create_dir_all(prefix(&root.join("b"), 620)).unwrap();
        uninstall(&manifest).unwrap();
        assert!(!moved.exists());
        assert!(!manifest_path(&root.join("b"), 620).exists());
        // The prefix stays.
        assert!(prefix(&root.join("b"), 620).is_dir());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn chooses_a_tool_as_the_client_writes_it() {
        let root = dir("tool");
        let config = root.join("config/config.vdf");
        choose_tool(&config, 620, Some("GE-Proton9-20")).unwrap();
        choose_tool(&config, 7, Some("proton_9")).unwrap();
        assert_eq!(
            crate::proton::chosen(&config, 620).as_deref(),
            Some("GE-Proton9-20")
        );
        choose_tool(&config, 620, None).unwrap();
        assert_eq!(crate::proton::chosen(&config, 620), None);
        assert_eq!(
            crate::proton::chosen(&config, 7).as_deref(),
            Some("proton_9")
        );
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(text.starts_with("\"InstallConfigStore\""));
        assert!(text.contains("\"priority\"\t\t\"250\""));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn puts_a_prefix_aside() {
        let root = dir("repair");
        let library = root.join("a");
        assert_eq!(repair_prefix(&library, 620, "20261204").unwrap(), None);
        std::fs::create_dir_all(prefix(&library, 620).join("pfx")).unwrap();
        let aside = repair_prefix(&library, 620, "20261204").unwrap().unwrap();
        assert!(aside.ends_with("620.sherlockos-20261204"));
        assert!(aside.join("pfx").is_dir());
        std::fs::create_dir_all(prefix(&library, 620)).unwrap();
        let again = repair_prefix(&library, 620, "20261204").unwrap().unwrap();
        assert!(again.ends_with("620.sherlockos-20261204-2"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
