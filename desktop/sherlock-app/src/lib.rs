//! Sherlock's application (ADR 0058, lot A-28d): a window of its own for the conversations
//! with Sherlock, kept by the conversations' service of the session
//! (`sherlock/sherlock-conversations`). See `docs/sherlock-app.md`. Lot A-28d1a lays the
//! conversation as the window shows it, made from its events.

pub mod thread;
