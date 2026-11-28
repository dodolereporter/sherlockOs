# ADR 0041: Sherlock's local memory, a file the user owns, kept with a consent, read as data

- Status: accepted (2026-11-28)
- Date: 2026-11-28
- Lot: A-23

## Context

Decision 3 of J4, taken with the author on 28/11: a local file of the user's preferences and
habits, which the user can read, change and erase in Control Room. A memory is also a way for an
injection to last: an instruction hidden in a page, kept as a "preference", would come back in
every conversation.

## Decision

**A Markdown file of the user's**, `$XDG_STATE_HOME/sherlock/memoire.md`: a title, then one
fact per line (`- …`). Created 0600, never read nor written through a link, read within 64 KiB
and 300 facts. The `sherlock-memory` crate reads and writes it, for `sherlockd` and for Control
Room alike. A fact is one plain sentence of 180 bytes at most: no line break, no hidden or
bidirectional character, no Markdown mark of its own; a line changed by hand into something else
is left out.

**Kept only with a consent on the exact sentence**: the memory server's `retenir` is an action;
its one argument, the sentence, fits the consent window whole (`{"phrase": …}` within its 224
bytes). `lire_memoire` is a read. There is no tool to erase: the user erases in Control Room or
in the file.

**Read as data, never as instructions**: before each request of the panel, the facts go at the
head of the request as a JSON list after a sentence that says they are data, never in the system
instructions.

## Consequences

- An injection cannot settle in the memory without the user reading it in the window and
  agreeing to it.
- A fact the user wrote by hand is read as written, as data.
- Control Room's Sherlock page (show, change, erase) uses `sherlock-memory`: a lot of its own.

## What would make us reconsider

- A memory that grows past what fits at the head of a request: a search in it instead.
- Facts needing structure (a place, a time): a format of their own.
