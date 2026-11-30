# ADR 0053: Sherlock reads the clipboard history with a consent each time, through the shell socket

- Status: proposed
- Date: 2026-11-30
- Lot: A-26

## Context

J4 plans « Sherlock searches the clipboard history, with consent ». The history is the
compositor's (lot D-42): newest first, 50 items, a preview of each (4 lines, 300 characters),
served by `sherlock_clipboard_history_v1` on the shell socket only (ADR 0021). It holds whatever
the user copied: a link, a command, but also a personal message, an address, a one-time code.
Secrets a password manager copies are never kept (`x-kde-passwordManagerHint`, the nspasteboard
types, the known managers by app_id or class), but nothing marks a password copied from a
terminal or a text file.

ADR 0015 makes a read free and journaled. Reading the clipboard is a read, but what it gives the
model (a cloud model for now, ADR 0016) is everything the user copied lately, in any
application, not a place the user chose to open to Sherlock like the allowed folders (ADR
0033).

Two ways to reach the history: a new operation on the compositor's windows socket
(`<Wayland socket>-sherlock`, ADR 0032), or the clipboard protocol on the shell socket, as the
Super + V panel reads it.

## Decision

- **Action level for both tools**, `lire_presse_papiers` and `chercher_presse_papiers`: the
  broker asks the user each time, refused by default, or a plan the user accepted covers the
  call (ADR 0031 amended, lot A-21), and journals the decision and the outcome. The window
  shows the text searched for whole (120 characters at most).
- **Through the shell socket**: `sherlockd --clipboard-server <socket>` binds the protocol, reads
  until the first `done`, and closes; the peer of the socket must be the compositor of this user
  (`SO_PEERCRED`, `/proc/<pid>/exe`), as for the windows socket. The compositor is not changed.
  The path comes from the consent socket's, as the windows socket's does: Claude Code starts the
  proxy without the Wayland variables.
- **Read only**: the previews, never the whole content nor a picture; nothing is put back on the
  clipboard, pinned or removed. What looks like a secret in a preview (`password=…`,
  `token: …`, `Authorization: Bearer …`) is masked, as in the logs Sherlock reads.

## Consequences

- No copy reaches the model without a consent the user gave for that call, or for the plan
  that named it.
- A process of the user outside any sandbox could already read the history through the shell
  socket (ADR 0021): sherlockd adds no new reader to what that ADR protects against.
- Missing: the compositor cannot tell a password copied from a terminal, an editor or a
  browser's page; only the masking of `name=value` secrets covers part of it. A « sensitive »
  mark on an item would need the protocol and the compositor (a later lot).

## What would change our mind

- If a consent each time proves tiring for a search the user asked for in so many words, the
  plan's consent already covers it; an « always for this tool » choice would need its own ADR.
- If the history ever holds marked sensitive items, they are left out here before anything
  else.
