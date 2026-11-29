//! Colour tags, as the Finder's (lot E-18): seven colours, each with a name the user may
//! change. A file's tags are the names, kept where the freedesktop "Common Extended Attributes"
//! keep them: the extended attribute `user.xdg.tags`, a list separated by commas, which Dolphin
//! and other file managers read too. On a file system without extended attributes (some
//! network shares, FAT keys), they go to a file of Evidence's instead
//! (`$XDG_DATA_HOME/evidence/tags`, one line per file: its path, a tab, its tags).
//!
//! The names of the colours are in `$XDG_CONFIG_HOME/evidence/tags`, one per line, in the
//! order of `sherlock_ui::evidence::TAG_COLORS`.

use std::collections::HashMap;
use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sherlock_ui::texts::evidence as texts;

/// The extended attribute of the tags.
pub const ATTRIBUTE: &str = "user.xdg.tags";
/// Number of colours.
pub const COLORS: usize = 7;
/// Longest list of tags read from a file, and longest name of a colour.
const MAX_ATTRIBUTE: usize = 4096;
pub const MAX_NAME: usize = 40;
/// Longest file of names, or of tags, read.
const MAX_FILE: u64 = 1 << 20;

/// The names of the colours, in their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names(pub [String; COLORS]);

impl Default for Names {
    fn default() -> Self {
        Self(texts::TAG_NAMES.map(String::from))
    }
}

impl Names {
    /// The names from `path`, the default ones where it says nothing.
    pub fn read(path: &Path) -> Self {
        let mut names = Self::default();
        if let Ok(text) = mime_apps::file::read_bounded(path, MAX_FILE) {
            for (slot, line) in names.0.iter_mut().zip(text.lines()) {
                if let Some(name) = valid(line) {
                    *slot = name;
                }
            }
        }
        names
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        std::fs::create_dir_all(dir)?;
        mime_apps::file::write_atomically(path, &(self.0.join("\n") + "\n"))
    }

    /// The colour of a tag, if it is one of the colours' names.
    pub fn color_of(&self, tag: &str) -> Option<usize> {
        self.0.iter().position(|name| name == tag)
    }

    /// The colours of `tags`, in the colours' order.
    pub fn colors(&self, tags: &[String]) -> Vec<usize> {
        let mut colors: Vec<usize> = tags.iter().filter_map(|t| self.color_of(t)).collect();
        colors.sort_unstable();
        colors.dedup();
        colors
    }
}

/// A name a tag may have: trimmed, not empty, without a comma (the list's separator) nor a
/// control character, at most `MAX_NAME` characters.
pub fn valid(name: &str) -> Option<String> {
    let name = name.trim();
    let ok = !name.is_empty()
        && name.chars().count() <= MAX_NAME
        && !name.chars().any(|c| c == ',' || c.is_control());
    ok.then(|| name.to_owned())
}

/// The file of Evidence's tags, for the files that cannot keep them, once set by `use_store`.
static STORE: Mutex<Option<Store>> = Mutex::new(None);

#[derive(Debug, Default)]
struct Store {
    path: PathBuf,
    /// Read on first use.
    tags: Option<HashMap<PathBuf, Vec<String>>>,
}

/// Where the tags go when a file system has no extended attributes: set once per process,
/// the first place given is kept (one user, one data folder).
pub fn use_store(path: PathBuf) {
    if let Ok(mut store) = STORE.lock()
        && store.is_none()
    {
        *store = Some(Store { path, tags: None });
    }
}

impl Store {
    fn tags(&mut self) -> &mut HashMap<PathBuf, Vec<String>> {
        let path = &self.path;
        self.tags.get_or_insert_with(|| {
            let text = mime_apps::file::read_bounded(path, MAX_FILE).unwrap_or_default();
            text.lines()
                .filter_map(|line| {
                    let (file, tags) = line.split_once('\t')?;
                    Some((PathBuf::from(file), split(tags)))
                })
                .collect()
        })
    }

    fn save(&mut self) -> io::Result<()> {
        let path = self.path.clone();
        let mut lines: Vec<String> = self
            .tags()
            .iter()
            .filter(|(file, tags)| !tags.is_empty() && !file.to_string_lossy().contains('\n'))
            .map(|(file, tags)| format!("{}\t{}", file.display(), tags.join(",")))
            .collect();
        lines.sort();
        let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        std::fs::create_dir_all(dir)?;
        mime_apps::file::write_atomically(&path, &(lines.join("\n") + "\n"))
    }
}

/// The tags of a list `a,b,c`: trimmed, empty ones left out.
pub fn split(list: &str) -> Vec<String> {
    list.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(String::from)
        .collect()
}

/// Whether an error says the file system keeps no extended attributes.
fn unsupported(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(libc::ENOTSUP | libc::EPERM))
        || error.raw_os_error() == Some(libc::EOPNOTSUPP)
}

/// The tags of `path`: its attribute, or Evidence's file when the file system has none.
pub fn read(path: &Path) -> Vec<String> {
    match get_attribute(path) {
        Ok(Some(list)) => split(&list),
        Ok(None) => Vec::new(),
        Err(error) if unsupported(&error) => STORE
            .lock()
            .ok()
            .and_then(|mut s| s.as_mut().map(|s| s.tags().get(path).cloned()))
            .flatten()
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// Gives `path` the tags `tags` (none removes them): its attribute, or Evidence's file when
/// the file system keeps no attributes.
pub fn write(path: &Path, tags: &[String]) -> io::Result<()> {
    match set_attribute(path, &tags.join(",")) {
        Err(error) if unsupported(&error) => {
            let mut store = STORE.lock().map_err(|_| io::Error::other("tags locked"))?;
            let store = store.as_mut().ok_or(error)?;
            if tags.is_empty() {
                store.tags().remove(path);
            } else {
                store.tags().insert(path.to_path_buf(), tags.to_vec());
            }
            store.save()
        }
        other => other,
    }
}

fn c_path(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(|_| io::ErrorKind::InvalidInput.into())
}

fn c_name() -> CString {
    CString::new(ATTRIBUTE).unwrap_or_default()
}

/// The attribute's text, `None` when the file has none.
fn get_attribute(path: &Path) -> io::Result<Option<String>> {
    let (file, name) = (c_path(path)?, c_name());
    let mut buffer = vec![0u8; MAX_ATTRIBUTE];
    // SAFETY: both strings end with a nul byte and live through the call; the buffer is
    // `MAX_ATTRIBUTE` bytes long, its length is the one given.
    let read = unsafe {
        libc::getxattr(
            file.as_ptr(),
            name.as_ptr(),
            buffer.as_mut_ptr().cast(),
            buffer.len(),
        )
    };
    if read < 0 {
        let error = io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(libc::ENODATA) => Ok(None),
            _ => Err(error),
        };
    }
    buffer.truncate(usize::try_from(read).unwrap_or(0));
    Ok(Some(String::from_utf8_lossy(&buffer).into_owned()))
}

/// Sets the attribute to `list`, or removes it when `list` is empty.
fn set_attribute(path: &Path, list: &str) -> io::Result<()> {
    let (file, name) = (c_path(path)?, c_name());
    let done = if list.is_empty() {
        // SAFETY: both strings end with a nul byte and live through the call.
        let done = unsafe { libc::removexattr(file.as_ptr(), name.as_ptr()) };
        if done < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ENODATA) {
            return Ok(());
        }
        done
    } else {
        // SAFETY: both strings end with a nul byte and live through the call; the value is
        // `list.len()` bytes long.
        unsafe {
            libc::setxattr(
                file.as_ptr(),
                name.as_ptr(),
                list.as_ptr().cast(),
                list.len(),
                0,
            )
        }
    };
    if done < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// The tags of `current` with the tag `name` added, or taken away when `remove`.
pub fn toggled(current: &[String], name: &str, remove: bool) -> Vec<String> {
    let mut tags: Vec<String> = current.iter().filter(|t| *t != name).cloned().collect();
    if !remove {
        tags.push(name.to_owned());
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn names_are_read_kept_and_checked() {
        let tmp = TempDir::new("tag-names");
        let file = tmp.path().join("evidence/tags");
        assert_eq!(Names::read(&file), Names::default());
        let mut names = Names::default();
        names.0[1] = String::from("Urgent");
        names.write(&file).expect("write");
        let read = Names::read(&file);
        assert_eq!(read.0[1], "Urgent");
        assert_eq!(read.color_of("Urgent"), Some(1));
        assert_eq!(
            read.colors(&[String::from("Rouge"), String::from("projet")]),
            [0]
        );
        assert_eq!(valid("  Lu  ").as_deref(), Some("Lu"));
        assert_eq!(valid("a,b"), None);
        assert_eq!(valid(""), None);
    }

    #[test]
    fn tags_go_to_the_attribute_or_to_the_file() {
        let tmp = TempDir::new("tags");
        use_store(tmp.path().join("store"));
        let file = tmp.path().join("note.txt");
        std::fs::write(&file, "x").expect("write");
        assert!(read(&file).is_empty());
        let tags = vec![String::from("Rouge"), String::from("Bleu")];
        write(&file, &tags).expect("write");
        assert_eq!(read(&file), tags);
        // Kept as freedesktop says, where the file system can.
        if let Ok(Some(list)) = get_attribute(&file) {
            assert_eq!(list, "Rouge,Bleu");
        }
        write(&file, &[]).expect("write");
        assert!(read(&file).is_empty());
        assert_eq!(split(" a, ,b "), ["a", "b"]);
        assert_eq!(toggled(&tags, "Rouge", true), ["Bleu"]);
        assert_eq!(toggled(&["Bleu".into()], "Vert", false), ["Bleu", "Vert"]);
    }
}
