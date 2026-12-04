//! Control Room, the settings application: a page per domain, each setting written to the file
//! its program already reads and follows live. See `docs/control-room.md`.
//!
//! `settings`, `search`, `thumbnails`, `sound`, `apps`, `displays` and `arrangement` do not
//! depend on iced, so that they are tested on temporary folders; `app`, `view` and `pages` make
//! up the iced application.

pub mod about;
pub mod app;
pub mod apps;
pub mod arrangement;
pub mod bluetooth;
pub mod clipboard;
pub mod containers;
pub mod displays;
pub mod energy;
pub mod follow;
pub mod graphics;
pub mod instance;
pub mod keylight;
pub(crate) mod lists;
pub mod memory;
pub mod modules;
pub mod network;
mod pages;
pub mod recommendations;
pub mod scroll;
pub mod search;
pub mod security;
pub mod settings;
pub mod shell;
pub mod sound;
pub mod thumbnails;
pub mod updates;
pub mod users;
mod view;

#[cfg(test)]
mod scenarios;
