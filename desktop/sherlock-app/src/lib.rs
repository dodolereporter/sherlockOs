//! Sherlock's application (ADR 0058, lot A-28d): a window of its own for the conversations
//! with Sherlock, kept by the conversations' service of the session
//! (`sherlock/sherlock-conversations`). See `docs/sherlock-app.md`.

pub mod app;
pub mod conversations;
pub mod instance;
pub mod thread;
