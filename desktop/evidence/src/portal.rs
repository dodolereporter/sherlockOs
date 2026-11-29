//! Files given to and taken from sandboxed applications (lot E-19): Flatpak applications
//! (Vesktop, Zen…) cannot open a path of the host they get in `text/uri-list`. As GNOME Files
//! and Dolphin do, Evidence also offers `application/vnd.portal.filetransfer`: the key of a
//! transfer of the document portal (`org.freedesktop.portal.FileTransfer`, served by
//! `xdg-document-portal`). The files go to the portal as descriptors (`AddFiles`), and the
//! other application gets them, in its sandbox, from the key (`RetrieveFiles`). Evidence reads
//! such a key the same way when a sandboxed application gives it files.

use std::collections::HashMap;
use std::fs::File;
use std::os::fd::{AsFd as _, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use zbus::blocking::Connection;
use zbus::zvariant::{Fd, Value};

/// The type of the data: the key of a transfer.
pub const FILE_TRANSFER: &str = "application/vnd.portal.filetransfer";
pub const SERVICE: &str = "org.freedesktop.portal.Documents";
pub const PATH: &str = "/org/freedesktop/portal/documents";
pub const INTERFACE: &str = "org.freedesktop.portal.FileTransfer";
/// Longest key read: the portal's are a few dozen characters.
pub const MAX_KEY: usize = 256;

/// The session bus, opened on first use and kept.
fn bus() -> Option<&'static Connection> {
    static BUS: OnceLock<Option<Connection>> = OnceLock::new();
    BUS.get_or_init(|| match Connection::session() {
        Ok(bus) => Some(bus),
        Err(error) => {
            tracing::warn!(%error, "no session bus for the document portal");
            None
        }
    })
    .as_ref()
}

/// A key for `paths`, read only, on the session's portal.
pub fn export(paths: &[PathBuf]) -> Option<String> {
    export_on(bus()?, paths)
}

/// The files of a key, on the session's portal.
pub fn retrieve(key: &str) -> Option<Vec<PathBuf>> {
    retrieve_on(bus()?, key)
}

/// A transfer of `paths` on the portal of `bus`: `StartTransfer`, then the files as
/// descriptors (`AddFiles`). The transfer stops by itself once read (`autostop`).
pub fn export_on(bus: &Connection, paths: &[PathBuf]) -> Option<String> {
    let files: Vec<OwnedFd> = paths
        .iter()
        .filter_map(|p| File::open(p).ok().map(OwnedFd::from))
        .collect();
    if files.is_empty() {
        return None;
    }
    let options: HashMap<&str, Value<'_>> = HashMap::from([
        ("writable", Value::from(false)),
        ("autostop", Value::from(true)),
    ]);
    let reply = bus
        .call_method(
            Some(SERVICE),
            PATH,
            Some(INTERFACE),
            "StartTransfer",
            &(options,),
        )
        .map_err(|error| tracing::warn!(%error, "document portal: no transfer"))
        .ok()?;
    let key: String = reply.body().deserialize().ok()?;
    let fds: Vec<Fd<'_>> = files.iter().map(|f| Fd::from(f.as_fd())).collect();
    let none: HashMap<&str, Value<'_>> = HashMap::new();
    bus.call_method(
        Some(SERVICE),
        PATH,
        Some(INTERFACE),
        "AddFiles",
        &(key.as_str(), fds, none),
    )
    .map_err(|error| tracing::warn!(%error, "document portal: files not added"))
    .ok()?;
    tracing::info!(key = %key, files = paths.len(), "files given to the document portal");
    Some(key)
}

/// The files of the transfer `key` on the portal of `bus`.
pub fn retrieve_on(bus: &Connection, key: &str) -> Option<Vec<PathBuf>> {
    let key = key.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    if key.is_empty() || key.len() > MAX_KEY {
        return None;
    }
    let none: HashMap<&str, Value<'_>> = HashMap::new();
    let reply = bus
        .call_method(
            Some(SERVICE),
            PATH,
            Some(INTERFACE),
            "RetrieveFiles",
            &(key, none),
        )
        .map_err(|error| tracing::warn!(%error, "document portal: files not retrieved"))
        .ok()?;
    let files: Vec<String> = reply.body().deserialize().ok()?;
    let paths: Vec<PathBuf> = files
        .into_iter()
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect();
    (!paths.is_empty()).then_some(paths)
}

/// Whether `path` is a document the portal exports (`/run/user/<uid>/doc/…`): a copy of the
/// sandbox's file, never moved away from it.
pub fn is_document(path: &Path) -> bool {
    let mut parts = path
        .components()
        .skip(1)
        .map(|c| c.as_os_str().to_string_lossy());
    parts.next().as_deref() == Some("run")
        && parts.next().as_deref() == Some("user")
        && parts.next().is_some()
        && parts.next().as_deref() == Some("doc")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_documents_of_the_portal_are_known() {
        assert!(is_document(Path::new("/run/user/1000/doc/ab12/photo.png")));
        assert!(!is_document(Path::new("/run/user/1000/photo.png")));
        assert!(!is_document(Path::new("/home/user/doc/photo.png")));
    }
}
