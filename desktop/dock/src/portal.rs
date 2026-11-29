//! The files a sandboxed application drags to the dock (lot D-21n): a Flatpak application offers
//! the key of a transfer of the document portal (`org.freedesktop.portal.FileTransfer`, served
//! by `xdg-document-portal`) when its own paths mean nothing on the host, and the portal gives
//! the files. The same reading as Evidence's (lot E-19); called on a reading thread only, never
//! on the interface's.

use std::collections::HashMap;
use std::path::PathBuf;

use zbus::blocking::Connection;
use zbus::zvariant::Value;

pub const SERVICE: &str = "org.freedesktop.portal.Documents";
pub const PATH: &str = "/org/freedesktop/portal/documents";
pub const INTERFACE: &str = "org.freedesktop.portal.FileTransfer";
/// Longest key read: the portal's are a few dozen characters.
pub const MAX_KEY: usize = 256;

/// The files of the transfer `key`, on the session's portal; none when it cannot say.
pub fn retrieve(key: &str) -> Vec<PathBuf> {
    match Connection::session() {
        Ok(bus) => retrieve_on(&bus, key),
        Err(error) => {
            tracing::warn!(%error, "no session bus for the document portal");
            Vec::new()
        }
    }
}

/// The files of the transfer `key` on the portal of `bus`.
pub fn retrieve_on(bus: &Connection, key: &str) -> Vec<PathBuf> {
    let key = key.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    if key.is_empty() || key.len() > MAX_KEY {
        return Vec::new();
    }
    let none: HashMap<&str, Value<'_>> = HashMap::new();
    let reply = bus.call_method(
        Some(SERVICE),
        PATH,
        Some(INTERFACE),
        "RetrieveFiles",
        &(key, none),
    );
    let files: Vec<String> = match reply.map(|r| r.body().deserialize()) {
        Ok(Ok(files)) => files,
        Ok(Err(error)) => {
            tracing::warn!(%error, "document portal: an answer not understood");
            return Vec::new();
        }
        Err(error) => {
            tracing::warn!(%error, "document portal: files not retrieved");
            return Vec::new();
        }
    };
    tracing::info!(count = files.len(), "files given by the document portal");
    files
        .into_iter()
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect()
}
