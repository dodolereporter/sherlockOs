//! Evidence, the desktop file manager: navigation, listing with git status, copy, cut, paste,
//! rename, trash and preview. See `docs/evidence.md`.
//!
//! The `listing`, `ops`, `trash`, `git` and `preview` modules do not depend on iced, so they
//! are tested on temporary folders. `app` and `view` make up the iced application.

pub mod app;
pub mod ask;
pub mod clock;
pub mod devices;
pub mod dnd;
pub mod drag_image;
pub mod filter;
pub mod git;
pub mod icons;
pub mod keyring;
pub mod layout;
pub mod listing;
pub mod log_file;
pub mod menu;
pub mod menubar;
pub mod network;
pub mod ops;
pub mod pathbar;
pub mod places;
pub mod portal;
pub mod prefs;
pub mod preview;
pub mod probe;
pub mod selection;
pub mod shell;
pub mod smb;
pub mod startup;
pub mod tags;
pub mod thumbs;
pub mod transfer;
pub mod transfer_job;
pub mod trash;
pub mod udisks;
pub mod undo;
mod view;
pub mod views;
pub mod watch;

#[cfg(test)]
mod icon_bench;
#[cfg(test)]
mod scenarios;
#[cfg(test)]
mod testing;
