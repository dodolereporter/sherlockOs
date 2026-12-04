//! The Games interface's side of Steam (ADR 0062): the client's files read within bounds, the
//! way the game mode lists, installs and starts the games without a window of Steam.
//!
//! - `vdf`: Valve's KeyValues text, read and written back;
//! - `appinfo`: the client's binary `appinfo.vdf`, for the names of the games not installed;
//! - `steam`: the client, its libraries and their free space, the manifests and the state of
//!   each download, the account, its games, the covers, the game running;
//! - `proton`: the Proton versions and the one chosen for a game;
//! - `documents`: the Windows « Documents » of a prefix linked to the user's own;
//! - `client`: Steam's client started without a window, stopped, handed `steam://` addresses;
//! - `source`: the sources of games (Steam, Heroic, Lutris) behind one trait, which the Games
//!   interface and Sherlock's games server talk to (lot J-26);
//! - `compat`: why a game fails under Proton, and the fixes to try with consent (lot J-30);
//! - `ops`: what changes Steam's files: an install queued, a game removed or moved, the Proton
//!   version of a game, a prefix put aside.

pub mod appinfo;
pub mod client;
pub mod compat;
pub mod documents;
pub mod ops;
pub mod proton;
pub mod source;
pub mod steam;
pub mod vdf;
