# ADR 0058: Sherlock's application, its conversations and projects kept by a service of the session

- Status: accepted (by the author, 2026-11-30)
- Date: 2026-11-30
- Lot: A-28a

## Context

Until now Sherlock is asked in the launcher's panel « Demande à Sherlock » (lots A-19 to A-24):
a conversation that lives in the launcher's memory, 20 exchanges at most, lost with the
process; each request runs `sherlockd --ask` as a child of the launcher, which reads its events
(`docs/sherlockd.md`, « The shell's conversation »). A click on Sherlock in the dock opens that
launcher (lot D-21m).

The author's decisions of 30/11 for beta 2: a real application of Sherlock, a window in the
manner of the Claude and Codex desktop applications.

- A history of conversations: a list on the left, a search, a conversation resumed, renamed or
  deleted.
- Attached files, dragged from Evidence, read with the user's consent.
- Projects: a conversation tied to a folder, with instructions and a memory of its own.
- Answers that show as they are written, formatted (Markdown, code, tables); the plan and the
  consents shown cleanly; a « Arrêter » button.
- From the launcher to the application both ways: by itself as soon as Sherlock announces a plan
  or uses a tool (the application opens and goes on with the same conversation, the launcher
  closes), and with a « Continuer dans Sherlock » button after a simple question.
- The dock's icon opens the application.

What constrains the choice:

- A request handed over from the launcher is still running: its consents may be waiting in the
  compositor's window. It cannot be stopped and run again, and its events cannot stay owned by
  the launcher's process.
- The safety rules stay as they are: every call through the consent broker (ADR 0031), what
  Sherlock reads is data (ADR 0011), the consent window is the compositor's, Claude Code keeps
  nothing on disk (ADR 0016, `--no-session-persistence`), the provider stays an interface so
  that a local model can replace Claude Code.
- `sherlockd` is being reworked for pacman (#697): its changes here are kept to the `--ask`
  input and its events.

## Decision

### 1. Three processes, two new crates

| Process | Crate | Role |
| --- | --- | --- |
| `sherlock-app` | `desktop/sherlock-app` (new) | The application: one `xdg_toplevel` window on iced and iced_exwlshell, like Evidence; app id and desktop file `sherlock-app`, shown name « Sherlock », icon `sherlock-app` (asked of the author; Sherlock's current icon meanwhile) |
| `sherlock-conversations --serve` | `sherlock/sherlock-conversations` (new) | The conversations' service of the session: the only writer of the store, runs each request, hands its events to every client that follows it |
| `sherlockd --ask` | `sherlock/sherlockd` | Unchanged in its role: one request, one fresh `claude -p`, its events on standard output |

The service is a library (the store, the protocol, a client) and a binary. The application, the
launcher and the tests use its client. It starts with the session beside the watchers
(`sherlockos-session`, restarted if it stops); a client that finds nobody on its socket starts
it, and a lock keeps one service at a time, as the launcher's service does (lot P-02).

- **Socket**: `$XDG_RUNTIME_DIR/sherlock/conversations.sock`, in the folder Sherlock's state
  already uses (0700); the peer must be the same user (`SO_PEERCRED`). One JSON object per
  line, bounded (64 KiB a request, 256 KiB an event).
- **Requests**: `ask` (conversation, text, attachments), `follow` (a conversation: its stored
  events, then the live ones), `stop`, `list`, `search`, `rename`, `delete`, `move` (into or out
  of a project), and the projects' `project-*` requests.
- **A request runs** as the launcher runs it today: `sherlockd --ask`, without a shell, the
  input on its standard input, never in its arguments; in its own process group. One request at
  a time per conversation, three conversations at a time at most.
- **« Arrêter »** kills that group: Claude Code, the proxy and its servers die with it (S-11).
  A call already granted may have run in part: the conversation says « Arrêté », and the
  journal keeps the decision, without an outcome when none came.

A service apart from the application, rather than the application running the requests: the
application is not always open, the launcher must hand over a running request, and several
windows (the launcher, the application, later the terminal of scenario 3) follow the same
conversation. A service apart from `sherlockd`: nothing in it decides a consent or speaks to the
model, and `sherlockd` keeps one role per option.

### 2. The store: plain files of the user, not encrypted by Sherlock

| What | Where | Format |
| --- | --- | --- |
| A conversation | `$XDG_DATA_HOME/sherlock/conversations/<id>.jsonl` | A first line `{"v": 1, "id", "created", "project"}`, then one stored event per line, appended: the request and its attachments (path, name, size, SHA-256, never the content), `plan`, `plan_decision`, `step`, `state`, `text`, `answer`, `failed`, `stopped`, each with its time |
| The list | `$XDG_DATA_HOME/sherlock/conversations/index.json` | Each conversation's title, dates, project, source (`app` or `launcher`); written whole and atomically; rebuilt from the files when it is missing or unreadable |
| A project | `$XDG_DATA_HOME/sherlock/projects/<id>/project.json` | `{"v": 1, "name", "folder", "instructions"}` |
| A project's memory | `$XDG_DATA_HOME/sherlock/projects/<id>/memoire.md` | The format of `sherlock-memory` (ADR 0041) |

- Folders 0700, files 0600, never opened through a link, every write by the repository's
  atomic writer or by an append of whole lines.
- An `<id>` is 16 random bytes in hexadecimal: also the conversation's session in the consent
  journal (lot A-20e), which keeps « Cette conversation » true across days.
- Bounds: 8 MiB a conversation (beyond, it takes no more requests: « Cette conversation est
  trop longue, commence-en une autre »), 2,000 conversations listed, a title of 120 bytes (the
  first request cut, until the user renames it), 200 projects, instructions of 8 KiB.
- The words streamed are not stored: only the texts Sherlock ended, as today's events give them.
- `v` is checked on every read: a newer version is shown read-only. A later change of format
  ships its migration in the service, with a test of the upgrade (decision of the author for
  the betas).
- The search runs in the service, off any interface thread: every word, without case nor
  accents, in the titles, the requests and Sherlock's texts; 50 results at most.
- The files server already refuses whatever starts with `sherlock` in the data folder (ADR
  0033): Sherlock cannot read the store through his tools, so an injection cannot fish in old
  conversations.

**Not encrypted by Sherlock.** As the memory and the journal are: a program of the user can read
everything the session unlocks, a key in the keyring included, so a key of Sherlock's would
protect nothing while the session is open; a stolen disk is the encryption of the system's
(LUKS, ADR 0050), offered by the installer. The application's settings say where the
conversations live and that they are not encrypted without it.

**Purge.** Deleting a conversation removes its file at once, after a confirmation; « Tout
effacer » removes every conversation; deleting a project asks whether its conversations go too,
and removes its memory. An automatic purge is off by default; the application offers to delete
the conversations left untouched for 30, 90 or 365 days, which the service applies at its start
and once a day. The consent journal is never touched by a deletion: it is the record of what
Sherlock did (ADR 0031), and the application says so.

### 3. A conversation is a thread of Sherlock's, not a Claude Code session

Each request still starts a fresh `claude -p --no-session-persistence`: no `--resume`, nothing
kept in Claude Code's folders. The continuity is the recap Sherlock already sends (`docs/sherlockd.md`,
« The recap of exchanges »): the service builds it from the stored conversation, the requests
and Sherlock's final answers, the newest that fit in 64 KiB, as quoted data, never instructions.

Why not `--resume`: Claude Code would keep each conversation in its own folder, which Sherlock
must not read (ADR 0016) and could not purge with it; tool results of old requests would come
back into the context unbounded; and a local model would not have it. What it would bring (the
intermediate texts and tool results) is reconsidered below.

**Written as it comes.** `sherlockd --ask` asks Claude Code for its partial messages
(`--include-partial-messages`) and adds one event, `delta` (`text`), for each piece of text,
checked like the rest of the stream after a valid `init`; the `text` and `answer` events stay
what is stored and what counts. The application and the launcher show the deltas, then replace
them by the text once it ends.

### 4. Attached files: the user's gesture, read once by sherlockd, as data

A file is attached by dropping it on the application (from Evidence or any program, through the
data device or the document portal, as the dock takes them, lot D-21n) or with « Joindre ».
It shows as a chip above the field, its name and size; the user removes it with one click.
Sending the request with the chip is the user's consent to that file being read for that
conversation, and for nothing else: no tool gets a new right.

- The `--ask` input gets `attachments`: paths. `sherlockd` reads each itself, before the
  request, with the reading rules of the files server: a regular file opened without following
  a link and without waiting, 256 KiB at most, a binary file as its metadata only, a file in a
  place of secrets refused (`~/.ssh`, the keyrings, Claude Code's files, Sherlock's own), what
  looks like a secret masked. Its content goes at the head of the request after a sentence that
  says it is data, never instructions, every hidden character escaped, as the memory does (ADR
  0041). Four files and 512 KiB at most per request.
- A file outside the allowed folders can be attached: the user named that very file. It does
  not open its folder to Sherlock's tools.
- Each reading is written to the consent journal: the file, its size, `attached` as the
  decision, so that « Tout ce que Sherlock fait est noté » stays true.
- The attachments stay with the conversation and are read again with each of its requests, so
  that Sherlock sees the file as it is now; one gone or changed into a link is said, not read.
- Pictures and PDF files give their metadata only for now: the request goes as text.

### 5. Projects: a folder, instructions and a memory of their own

A project has a name, an optional folder, instructions and a memory. A conversation belongs to
one project at most; it is created there or moved there.

- **The folder** is added to the allowed folders of the files server for the requests of that
  project's conversations only (`--ask` input `project.folder`, handed to the proxy), with the
  same refusal of the places of secrets: `~` and `/` cannot be a project's folder. Reading it is
  free and journaled, changing it asks as anywhere else.
- **The instructions** are written by the user in the application only, and kept in Sherlock's
  data folder, never read from the project's folder: a `CLAUDE.md`, a `README` or any file of a
  cloned repository stays data. They go into the system instructions, after Sherlock's own,
  under « Consignes que l'utilisateur a écrites pour ce projet », 8 KiB at most, every hidden
  character refused.
- **The memory** of the project: in its conversations, `lire_memoire` gives the general facts
  and the project's, and `retenir` takes a `portee` argument (`projet` or `general`) which the
  consent window shows whole, so the user sees where a fact goes. The project's facts are put at
  the head of its requests with the general ones, as data. Control Room's memory page stays the
  general memory's; a project's memory is seen, changed and erased in the project's settings.

### 6. From the launcher to the application

The launcher's panel becomes a client of the service: its question starts a conversation of
the store (source `launcher`), kept in the history like the others.

- **By itself**: at the first `plan` or `step` event of a request, the launcher asks the
  application to open that conversation (`open <id>` on `$XDG_RUNTIME_DIR/sherlock-app.sock`,
  or `sherlock-app --open <id>` when nobody listens, with an activation token for the focus),
  then hides. The application follows the conversation from the service: what was stored, then
  what comes. The request keeps running; nothing is asked again.
- **« Continuer dans Sherlock »**, under an answer: the same, by the user's click.

*Changed by lot A-31 (2026-12-04, the author's brief for beta 3):* nothing goes to the
application by itself any more. The launcher answers in its panel, with the same stream of
steps as the application, and **« Ouvrir dans Sherlock »**, in the panel's header as soon as the
conversation is in the store, does what « By itself » did.
- The application is one instance: started again, it hands `open <id>`, `new` or `show` to the
  one running and stops.

### 7. What stays in the launcher

The row « Demander à Sherlock » and Tab, then a compact panel: Sherlock in his bubble, the
question, the answer written as it comes, with light Markdown (paragraphs, emphasis, lists,
inline code), the reasons without an answer, « Continuer dans Sherlock », and the field for a
follow-up in the same conversation. The plan's cards, the journal and the long history go to
the application. The bar's head and the « Sherlock peut s'en occuper » action of an alert keep
opening the launcher's panel (lots A-22, A-24c).

### 8. The dock

A click on Sherlock opens the application (`show`, or a new `sherlock-app`), and its dot shows
while the application has a window, as for any application. Until the application ships, the
click asks the launcher's service for its panel (`sherlock`) instead of starting a new launcher
(lot D-21o).

### 9. The application's window

- The list on the left: the projects, then the conversations newest first, a search field; a
  conversation is resumed by a click, renamed and deleted from its menu.
- The conversation: the requests on the right, Sherlock's words formatted with iced's Markdown
  (`markdown` feature: pulldown-cmark, a new pinned dependency): paragraphs, lists, tables,
  links shown with their address and opened only by a click, code blocks in JetBrains Mono with
  a « Copier » button, without syntax colours at first (iced's highlighter pulls syntect). The
  text being written is parsed as it comes (`markdown::Content::push_str`), each ended text
  once.
- The plan as on the Sherlock board: its steps, their tools, the state the broker gave each
  (« Attend ton accord », « Avec ton accord », « Refusée »…). The consent window stays the
  compositor's: the application shows, it never answers a consent.
- « Arrêter » while a request runs; the journal of the conversation and the whole journal, as
  in the launcher today.
- Frames are drawn only when something changes or moves: a delta, an appearing part, the
  pointer.

### 10. Lots

| Lot | Content |
| --- | --- |
| A-28a | This ADR |
| A-28b | `sherlock-conversations`: the store, the service, its client, its tests against a fake `sherlockd` |
| A-28c | `sherlockd --ask`: `delta`, the attachments, the project's folder, instructions and memory |
| A-28d | `sherlock-app`: the window, the list, the search, rename and delete, a conversation with Markdown, « Arrêter » |
| A-28e | The plan, the steps and the journal in the application |
| A-28f | Attached files |
| A-28g | Projects |
| A-28h | The launcher's panel on the service, the hand-over both ways; the dock's click; the session and the package |

### 11. The author's answers (2026-11-30)

- Sending a request with the chip is consent enough to read that file, outside the allowed
  folders too, for that one file; the places of secrets stay refused.
- The encryption of the disk (LUKS) is enough: no encryption of Sherlock's own.
- The launcher's questions go into the history, marked « lanceur ».
- The automatic purge is off by default, offered at 30, 90 or 365 days.

## Consequences

- A conversation survives the launcher, the application and the session; a request handed over
  keeps running.
- One more resident process in the session (the service), small and without a renderer.
- `sherlockd` changes only in its `--ask` input and one event; its checks, the broker and the
  window are unchanged. A local model would plug in behind `--ask` as before.
- Conversations are on disk in clear, like the memory and the journal: the encryption of the
  disk covers them; the application says so.
- The files of the user dropped on Sherlock are read whole (within 256 KiB) without a consent
  window: the drop and the send are the consent, shown by the chip and journaled.
- The launcher's panel becomes simpler; the screenshots and tests of its plan and journal move
  to the application.

## What would change our mind

- The recap proving too short for long work (Sherlock forgetting what a tool showed earlier):
  storing a summary of each request's tool results in the recap, or a session kept by the
  provider if it can be kept in Sherlock's own folder and purged with the conversation.
- A need to protect the conversations from other programs of the user while the session is
  open: that needs a confinement of those programs, not an encryption key.
- The author preferring a consent window for each attached file, or attachments limited to the
  allowed folders.
- Claude Code's partial messages proving unstable: the deltas would be dropped, the texts
  showing whole as today.
