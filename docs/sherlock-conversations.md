# Sherlock's conversations

`sherlock/sherlock-conversations` holds what Sherlock's application, the launcher and the
service of the session share about the conversations (ADR 0058). Lot A-28b1 lays the store;
lot A-28b2 the service that runs the requests, the store's only writer, and its client.

## The store

Under Sherlock's data folder, `$XDG_DATA_HOME/sherlock` (`~/.local/share/sherlock` by default):

| Path | Content |
| --- | --- |
| `conversations/<id>.jsonl` | A first line `{"v": 1, "id", "created", "source", "project"}`, then one event per line, each with its time `at` (seconds since 1970), appended whole |
| `conversations/index.json` | `{"v": 1, "conversations": [...]}`: each conversation's id, title, creation, last activity, project and source (`app` or `launcher`) |

- **An id** is 16 random bytes from `/dev/urandom` in lower-case hexadecimal (`Id`): a name read
  back is taken only when it is exactly that, so that it never names another file. It is also
  the conversation's session in the consent journal (lot A-20e).
- **The events** are those of `sherlockd --ask` (`docs/sherlockd.md`, « The shell's
  conversation »), plus `request` (the user's text), `stopped`, `title` (a rename) and
  `project` (a move). The words streamed are not stored, only the ended texts.
- **The title** is the first request on one line, cut to 120 bytes, until the user renames the
  conversation. A rename and a move are events of the file, so the list can always be made
  again from the files.
- **The index** is written whole: a new file, then renamed over the old one, under a lock
  of the store's, so that a rename and a request's end written from two threads keep both. Missing,
  unreadable or of another version, it is rebuilt from the files. Only a request, an end, a
  rename or a move writes it.
- **Folders 0700, files 0600**, never opened through a link (a link planted in place of a
  conversation is refused, one in place of the index is replaced), never a pipe.
- **Bounds**: 8 MiB a conversation (`Full` beyond: it takes no more requests), an event of
  256 KiB, 2,000 conversations (`TooMany`), an index read within 4 MiB.
- **Versions**: `v` is checked; a file of a newer version is never written to (`Newer`). A
  later change of format ships its migration here, with a test of the upgrade.
- **Not encrypted by Sherlock**: the encryption of the disk covers it (ADR 0050, the author's
  answer in ADR 0058). The files server refuses whatever starts with `sherlock` in the data
  folder (ADR 0033): Sherlock's tools never read the conversations.

| Function | What it does |
| --- | --- |
| `Store::open(root)` | The store, its folders created 0700, a folder replaced by a link refused |
| `create(source, project, now)` | A new conversation |
| `append(id, event, now)` | One event at the end, with its time |
| `events(id)` | Its events, in order |
| `list()` | The conversations, the most recent first |
| `rename(id, title, now)`, `delete(id)`, `delete_all()` | As the user asks |
| `purge(age, now)` | Deletes those untouched for `age` seconds: the automatic purge, off by default |
| `search(query)` | Every word, without case nor accents, in the titles, the requests and Sherlock's words; 50 results, each with the line where the first word is |
| `recap(id)` | The requests and their final answers that fit in 64 KiB, the newest, for sherlockd's recap |

## The service

`sherlock-conversations --serve`, one per session, started by `sherlockos-session` beside the
watchers and started again if it stops (lot A-28h; a lock, `conversations.lock`, dropped by the
kernel with its holder; a second one finds it and stops). It listens on
`$XDG_RUNTIME_DIR/sherlock/conversations.sock`, in the folder of Sherlock's state (0700), and
answers only a client of the same user (`SO_PEERCRED`). One JSON object per line, 64 KiB at
most; a client has 5 s to send its line and to read what it is sent, so that a client that
stops reading never holds the service.

| Request | Answer |
| --- | --- |
| `{"op": "create", "source", "project"}` | `{"ok": true, "conversation": {...}}` |
| `{"op": "ask", "id", "text", "attachments"}` | `{"ok": true}`; `busy` while a request runs in that conversation, or three run |
| `{"op": "follow", "id"}` | The stored events, `{"event": "live", "running"}`, then the live ones as they come, until the client goes |
| `{"op": "stop", "id"}` | The request's process group killed, `stopped` stored; `not-running` otherwise |
| `{"op": "list"}`, `{"op": "search", "query"}` | `conversations`, `hits` (each with its `excerpt`) |
| `{"op": "rename", "id", "title"}`, `{"op": "delete", "id"}`, `{"op": "delete-all"}` | `{"ok": true}`; a deletion stops what runs first |

A failure is `{"ok": false, "error": …}` with one word: `unknown`, `invalid`, `busy`, `full`,
`newer`, `too-many`, `not-running`, `io`.

**A request** runs as the launcher's did: `sherlockd --ask` (beside the session's programs,
`$SHERLOCKOS_BIN`, or in the `PATH`), without a shell, in a process group of its own; on its
standard input, never in its arguments: the request (16 KiB at most), the recap of the
conversation (`Store::recap`, its oldest exchanges dropped until the whole input fits the
64 KiB sherlockd reads) and the conversation's id as its session in the consent journal. The
request is stored first: a full or newer conversation takes no more. Its events are read on a
thread of their own (lines of 256 KiB, 10,000 events at most), stored and handed to the
followers as they come; a `delta` (the words streamed, from lot A-28c) is only handed. An end
without `answer` nor `failed` stores `failed` (`failed`); a sherlockd that does not start,
`failed` (`no-sherlockd`).

**Attached files** (lot A-28f): `ask` takes `attachments`, absolute paths of 4096 bytes at
most without control characters, four at most; anything else is left out. They go to
`sherlockd --ask`, which reads them, and are kept with the request's event, never their
content: `attachments` (the paths) and `files`, each `{"path", "name", "size", "sha256"}`
(`fingerprint::of`, ADR 0058), which says which version of the file went with the request. The
file is opened without following a link and without waiting, a regular file only, hashed up to
64 MiB, before the service's lock; a link, a folder, a file gone or unreadable gives `null`
size and fingerprint, a larger one its size only.

**Following** is what lets the launcher hand a running request over to the application: the
stored events and the registration of the follower happen under one lock, so nothing is lost
nor sent twice between them.

**The client** (`client::Client`) is blocking: each program calls it off its interface thread.
`follow` gives an iterator of the events, which ends when the caller drops it or the service
goes. `Client::of_session` is the session's service (its socket in `$XDG_RUNTIME_DIR`);
`with_service` runs a call and, when nobody listens, starts `sherlock-conversations --serve`
(`$SHERLOCKOS_BIN`, or the `PATH`) and tries again, 10 times 300 ms apart: the application and
the launcher's panel (lot A-28h) share it.

Dependencies added to the crate: `rustix` (the peer of the socket, the kill of a group, without
`unsafe`), `tracing` and `tracing-subscriber`, at the versions sherlockd pins.

## Projects (lot A-28g)

A project has a name, an optional folder, the instructions the user wrote for it and a memory
of its own (ADR 0058, section 5), under Sherlock's data folder (`projects::Projects`):

| Path | Content |
| --- | --- |
| `projects/<id>/project.json` | `{"v": 1, "id", "name", "folder", "instructions", "created"}`, written whole and atomically |
| `projects/<id>/memoire.md` | The project's memory, in the format of `sherlock-memory` |

- **Checked** (`Fields::checked`): a name of one line, 120 bytes at most; a folder absolute,
  neither `/` nor the home folder, 4096 bytes at most (whether it lies in a place of secrets
  is sherlockd's to say, where it knows the session's places); instructions of 8 KiB at most,
  without hidden or bidirectional characters, their line breaks kept. 200 projects at most.
- **The instructions** are written in the application only, never read from the project's
  folder: a `README` or a `CLAUDE.md` of a cloned repository stays data.
- **The service** answers `project-list`, `project-create` and `project-update` (`name`,
  `folder`, `instructions`), `project-delete` (`conversations`: its conversations go with it
  when `true`, else they leave it) and `move` (`id`, `project` or `null`). A conversation is
  created in a project with `create`'s `project`.
- **A request of a project's conversation** hands `sherlockd --ask` the project: its name,
  folder, instructions and its memory's file (`"project": {…}` in the input, `null` outside a
  project). What sherlockd does with them comes with its part of the lot.
- Deleting a project removes its folder, its memory with it.

## Tests

`cargo test -p sherlock-conversations`: the events kept and the first request naming the
conversation, the modes; the list rebuilt from the files (rename and project included) when the
index is broken, missing or of another version, a file whose name is no id left aside; a
conversation full, a newer one never written, links never followed; the search without case nor
accents and its excerpt; the recap's newest exchanges within its bound; deleted, purged and all
erased. `tests/service.rs`, against a fake `sherlockd` (a shell script, never the real one nor
Claude Code): a request stored and followed, the words streamed not stored, the next request
carrying the recap and the session; a follower that comes mid-request gets what was said then
the rest, `busy` meanwhile; « Arrêter » kills the whole group, a child of the request
included; an end without an answer, a missing sherlockd, a request empty, too long or for an
unknown conversation, an unknown operation. `projects` (kept, changed, removed with its memory, the modes;
the fields out of bounds refused) and `tests/service.rs` (a project's conversation hands its
folder, instructions and memory to sherlockd; moved out, nothing; a project removed lets its
conversations go, or takes them).
