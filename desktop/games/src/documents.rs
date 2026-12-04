//! The Windows « Documents » of a game's Proton prefix made the user's own (ADR 0062):
//! `compatdata/<appid>/pfx/drive_c/users/steamuser/Documents` becomes a link to the user's
//! documents folder, so that saves and mods (Les Sims 4's) are found in
//! `~/Documents/Electronic Arts/Les Sims 4`. What the prefix held moves first; nothing is
//! removed but a file identical to the one already in the user's folder.

use std::io;
use std::path::{Path, PathBuf};

/// Entries moved at most in one prefix: beyond, the rest waits for the next start.
const MAX_ENTRIES: usize = 100_000;

/// What `link` found and did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linked {
    /// The prefix is not made yet: Proton makes it at the game's first start.
    NoPrefix,
    /// The link was already there.
    Already,
    /// The link is made, after `moved` entries went into the user's folder.
    Made { moved: usize },
}

/// The user's documents folder: `XDG_DOCUMENTS_DIR` of `user-dirs.dirs`, `~/Documents`
/// otherwise.
pub fn folder(home: &Path, config_home: &Path) -> PathBuf {
    let dirs = std::fs::read_to_string(config_home.join("user-dirs.dirs")).unwrap_or_default();
    dirs.lines()
        .filter_map(|line| line.trim().strip_prefix("XDG_DOCUMENTS_DIR="))
        .map(|value| value.trim().trim_matches('"'))
        .find_map(|value| {
            let path = match value.strip_prefix("$HOME") {
                Some(rest) => home.join(rest.trim_start_matches('/')),
                None => PathBuf::from(value),
            };
            // `$HOME/` alone means the folder is disabled: the documents then go to Documents.
            (path.is_absolute() && path != home).then_some(path)
        })
        .unwrap_or_else(|| home.join("Documents"))
}

/// The folder of a prefix's Documents.
pub fn of_prefix(compatdata: &Path) -> PathBuf {
    compatdata.join("pfx/drive_c/users/steamuser/Documents")
}

/// Links the Documents of the prefix in `compatdata` (`compatdata/<appid>`) to `documents`;
/// `appid` names the copies kept beside a different file of the same name.
pub fn link(compatdata: &Path, documents: &Path, appid: u32) -> io::Result<Linked> {
    let inside = of_prefix(compatdata);
    let Some(user) = inside.parent().filter(|u| u.is_dir()) else {
        return Ok(Linked::NoPrefix);
    };
    std::fs::create_dir_all(documents)?;
    let mut moved = 0;
    match std::fs::symlink_metadata(&inside) {
        Ok(meta) if meta.file_type().is_symlink() => {
            if std::fs::read_link(&inside)? == documents {
                return Ok(Linked::Already);
            }
            // A link elsewhere (an older Proton's): only the link goes.
            std::fs::remove_file(&inside)?;
        }
        Ok(meta) if meta.is_dir() => {
            moved = merge(&inside, documents, appid, 0)?;
            // Only an empty folder is removed: anything left means a move failed.
            std::fs::remove_dir(&inside)?;
        }
        Ok(_) => {
            // A file where the folder should be: kept in the user's folder.
            place(&inside, documents, "Documents", appid)?;
            moved = 1;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    std::os::unix::fs::symlink(documents, user.join("Documents"))?;
    Ok(Linked::Made { moved })
}

/// Moves every entry of `from` into `to`: a folder merges into the folder of the same name, a
/// file identical to the one there goes, a different one is kept beside it. Returns the entries
/// moved; `from` is empty after it unless an error stopped it.
fn merge(from: &Path, to: &Path, appid: u32, count: usize) -> io::Result<usize> {
    let mut moved = count;
    for entry in std::fs::read_dir(from)? {
        if moved >= MAX_ENTRIES {
            return Err(io::Error::other(
                "too many entries in the prefix's Documents",
            ));
        }
        let entry = entry?;
        let source = entry.path();
        let name = entry.file_name();
        let target = to.join(&name);
        let source_meta = std::fs::symlink_metadata(&source)?;
        match std::fs::symlink_metadata(&target) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                carry(&source, &target)?;
            }
            Err(error) => return Err(error),
            Ok(target_meta) if source_meta.is_dir() && target_meta.is_dir() => {
                moved = merge(&source, &target, appid, moved)?;
                std::fs::remove_dir(&source)?;
                continue;
            }
            Ok(target_meta)
                if source_meta.is_file()
                    && target_meta.is_file()
                    && same_content(&source, &target)? =>
            {
                std::fs::remove_file(&source)?;
            }
            Ok(_) => {
                place(&source, to, &name.to_string_lossy(), appid)?;
            }
        }
        moved += 1;
    }
    Ok(moved)
}

/// Moves `source` into `folder` beside the entry of the same name: `<stem> (<appid>).<ext>`,
/// then `<stem> (<appid>) 2.<ext>`… the first name free.
fn place(source: &Path, folder: &Path, name: &str, appid: u32) -> io::Result<()> {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && source.is_file() => (stem, Some(ext)),
        _ => (name, None),
    };
    for n in 1..1000 {
        let suffix = if n == 1 {
            format!("{stem} ({appid})")
        } else {
            format!("{stem} ({appid}) {n}")
        };
        let candidate = folder.join(match ext {
            Some(ext) => format!("{suffix}.{ext}"),
            None => suffix,
        });
        if std::fs::symlink_metadata(&candidate).is_err() {
            return carry(source, &candidate);
        }
    }
    Err(io::Error::other("no free name beside the user's file"))
}

/// A rename, or a copy then the removal of the source when they are on two file systems (a
/// library on another disk than the home).
fn carry(source: &Path, target: &Path) -> io::Result<()> {
    match std::fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(error) if error.raw_os_error() == Some(libc::EXDEV) => {
            copy(source, target)?;
            let meta = std::fs::symlink_metadata(source)?;
            if meta.is_dir() {
                std::fs::remove_dir_all(source)
            } else {
                std::fs::remove_file(source)
            }
        }
        Err(error) => Err(error),
    }
}

fn copy(source: &Path, target: &Path) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(source)?;
    if meta.file_type().is_symlink() {
        std::os::unix::fs::symlink(std::fs::read_link(source)?, target)
    } else if meta.is_dir() {
        std::fs::create_dir(target)?;
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            copy(&entry.path(), &target.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(source, target).map(|_| ())
    }
}

fn same_content(a: &Path, b: &Path) -> io::Result<bool> {
    use std::io::Read;
    if std::fs::metadata(a)?.len() != std::fs::metadata(b)?.len() {
        return Ok(false);
    }
    let (mut a, mut b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    let (mut x, mut y) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(true);
        }
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("games-docs-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn reads_the_documents_folder() {
        let home = dir("folder");
        let config = home.join(".config");
        assert_eq!(folder(&home, &config), home.join("Documents"));
        write(
            &config.join("user-dirs.dirs"),
            "# comment\nXDG_DOCUMENTS_DIR=\"$HOME/Mes documents\"\n",
        );
        assert_eq!(folder(&home, &config), home.join("Mes documents"));
        write(
            &config.join("user-dirs.dirs"),
            "XDG_DOCUMENTS_DIR=\"$HOME/\"\n",
        );
        assert_eq!(folder(&home, &config), home.join("Documents"));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn waits_for_the_prefix() {
        let root = dir("noprefix");
        let documents = root.join("Documents");
        assert_eq!(
            link(&root.join("compatdata/1"), &documents, 1).unwrap(),
            Linked::NoPrefix
        );
        assert!(!documents.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn moves_everything_then_links() {
        let root = dir("link");
        let documents = root.join("Documents");
        let compatdata = root.join("compatdata/1222670");
        let inside = of_prefix(&compatdata);
        let sims = "Electronic Arts/Les Sims 4";
        write(&inside.join(sims).join("saves/Slot_1.save"), "partie");
        write(&inside.join(sims).join("Options.ini"), "prefix");
        write(&inside.join(sims).join("same.txt"), "same");
        write(&inside.join("notes"), "prefix notes");
        write(&documents.join(sims).join("Options.ini"), "user");
        write(&documents.join(sims).join("same.txt"), "same");
        write(&documents.join("notes"), "user notes");
        write(&documents.join("notes (1222670)"), "older copy");
        write(&documents.join("Cours/plan.odt"), "untouched");

        let done = link(&compatdata, &documents, 1222670).unwrap();
        assert!(
            matches!(done, Linked::Made { moved } if moved >= 4),
            "{done:?}"
        );
        assert_eq!(std::fs::read_link(&inside).unwrap(), documents);
        let read = |p: &str| std::fs::read_to_string(documents.join(p)).unwrap();
        assert_eq!(read(&format!("{sims}/saves/Slot_1.save")), "partie");
        assert_eq!(read(&format!("{sims}/Options.ini")), "user");
        assert_eq!(read(&format!("{sims}/Options (1222670).ini")), "prefix");
        assert_eq!(read(&format!("{sims}/same.txt")), "same");
        assert!(!documents.join(sims).join("same (1222670).txt").exists());
        assert_eq!(read("notes"), "user notes");
        assert_eq!(read("notes (1222670)"), "older copy");
        assert_eq!(read("notes (1222670) 2"), "prefix notes");
        assert_eq!(read("Cours/plan.odt"), "untouched");
        // Through the link, the game finds its saves where it left them.
        assert_eq!(
            std::fs::read_to_string(inside.join(sims).join("saves/Slot_1.save")).unwrap(),
            "partie"
        );

        assert_eq!(
            link(&compatdata, &documents, 1222670).unwrap(),
            Linked::Already
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn replaces_a_link_elsewhere_and_an_empty_folder() {
        let root = dir("relink");
        let documents = root.join("Documents");
        let compatdata = root.join("compatdata/7");
        let inside = of_prefix(&compatdata);
        std::fs::create_dir_all(&inside).unwrap();
        assert_eq!(
            link(&compatdata, &documents, 7).unwrap(),
            Linked::Made { moved: 0 }
        );
        std::fs::remove_file(&inside).unwrap();
        std::fs::create_dir_all(root.join("elsewhere")).unwrap();
        write(&root.join("elsewhere/kept"), "kept");
        std::os::unix::fs::symlink(root.join("elsewhere"), &inside).unwrap();
        assert_eq!(
            link(&compatdata, &documents, 7).unwrap(),
            Linked::Made { moved: 0 }
        );
        assert_eq!(std::fs::read_link(&inside).unwrap(), documents);
        assert!(root.join("elsewhere/kept").is_file());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
