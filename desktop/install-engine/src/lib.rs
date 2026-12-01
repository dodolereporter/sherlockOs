//! The engine of SherlockOS's installer (lot S-21, ADR 0048): a plan of installation, checked,
//! then run step by step. The window (`desktop/installer`) builds the plan and reads the events;
//! `sherlockos-install` runs it as root, with or without the window. See `docs/installer.md`.

pub mod controllers;
pub mod disks;
pub mod modules;
pub mod plan;
pub mod probe;
pub mod run;
pub mod source;
pub mod steps;

pub use plan::{Plan, PlanError};
pub use run::{Event, Paths, RunError, install};
pub use steps::{Operation, Payload, Step, operations, operations_from};
