//! The installer of SherlockOS (lot S-21, ADR 0048): a window that walks through the language,
//! the keyboard, the network, the disk and the account, shows what will be erased, then starts
//! the engine (`install-engine`) as root and follows it to the restart.
//!
//! - `model`: the pages and the choices, and the plan they make, without the toolkit.

pub mod model;
