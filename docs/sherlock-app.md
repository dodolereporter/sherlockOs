# Sherlock's application

`desktop/sherlock-app` is Sherlock's application (ADR 0058): the conversations with Sherlock in
a window of their own, kept by the conversations' service of the session
(`docs/sherlock-conversations.md`). It comes in several lots: A-28d1a lays the conversation as
the window will show it, and the application's sizes, styles and texts; A-28d1b its state on
the service, and one application at a time; A-28d1c its window; A-28d2 formats Sherlock's words; A-28d3 searches the list, renames and deletes; A-28e shows the plan as on the Sherlock board; A-28f attaches files; A-28g its projects; the search, the plan,
attached files, projects and the hand-over from the launcher follow.

## The window (lot A-28d1c)

An `xdg_toplevel` window made by `iced_exwlshell`, as Control Room's (ADR 0029), app id
`sherlock-app`, 1100 by 720 at first. It draws its own title bar: Sherlock's icon, « Sherlock »,
the title of the conversation open, the three window buttons; a drag moves it, a double click
maximizes it. Its desktop entry, `sherlock-app.desktop` (lot E-20d), names its icon after it,
`sherlock-app`: the author's tile in SherlockOS's icon theme, Sherlock's drawing in hicolor. It
runs `sherlock-app --attach %f`: a file opened with Sherlock is attached to the next request,
and from the menu, without a file, the window shows itself. `sherlockos-shell` links
`/usr/bin/sherlock-app` to the program, as Evidence, so that the entry finds it (Q-105).

**In the session** (lot A-28h): the package `sherlockos-shell` ships `sherlock-app` and
`sherlock-conversations` in `/usr/lib/sherlockos`; `sherlockos-session` starts
`sherlock-conversations --serve` beside the watchers, started again if it stops. A click on
Sherlock in the dock opens the application, whose windows give his icon its dot
(`docs/dock.md`).

| Part | What it shows |
| --- | --- |
| The list, on the left (260) | « Nouvelle conversation » in green, the search, « Projets » (each with how many conversations it holds), then the conversations, the most recent first under their day (« Aujourd'hui », « Hier », « Cette semaine », « Plus tôt »; not while a search ranks them). Each row has its title, semibold when open on the green of the entry open, and a quiet second line: the line a search found, else its time today or yesterday and « lanceur » when it came from there. Hover and press fade in, as in every navigation; a hairline parts the list from the conversation (lot A-31c). Empty: « Aucune conversation pour l'instant. » |
| The conversation, on the right | Its header: the title in Space Grotesk, its project or « lanceur » under it, then its place, « Journal », « Renommer », « Supprimer », over a hairline. The requests in a soft accent bubble on the right; under each, Sherlock's mark (his logo and name), the stream of his steps, his texts, the answer, or why there is none. 760 wide at most, centered, scrolled to its end |
| Nothing open | « Demande à Sherlock » and its line, as on the Sherlock board |
| The field, at the bottom | « Ta demande »; Enter or « Envoyer » sends it, in the conversation open or in a new one made for it. While a request runs, « Arrêter » takes the place of « Envoyer » |

- **The words as they are written**: the `delta` events of a request (lot A-28c) show at the end
  of the conversation while a text is written; the text takes their place once it ends.
  « Sherlock réfléchit… », with a spinner, shows while a request runs and nothing is being
  written nor any step running.
- **The answer once**: Claude Code gives its last texts, then the same words as the answer;
  the texts the answer repeats go (as lot Q-112 does in the launcher).
- **« Arrêter »** asks the service to stop the request: its whole process group goes, and the
  conversation says « Arrêté. ». A request the service lost (the session restarted) says
  « Interrompu avant la fin. ».
- **What went wrong** shows under the field: the service not found, three requests already
  running, a conversation too long, or written by a newer version.
- Ctrl + N opens a new conversation.

The consent window stays the compositor's: the application only shows what the broker decided,
it never answers a consent.

## The steps as a stream (lot A-31)

The plan and the calls of a request are no longer cards: they are one block of short lines,
`sherlock_ui::sherlock::steps`, which the launcher's panel shows too. Each line is an icon and
a sentence in the first person: the title of a step of the plan, as Sherlock wrote it, or for a
call outside the plan our own sentence for its tool (`sherlock-steps.ftl`, « Je relance
front-next », its values set in as in the consent window, cut the same way). Its icon says its
state: a ring for a step planned, a spinner while it runs, a lock in amber on an amber line
with « Attend ton accord » while the consent window is open, a green check once done, a
salmon cross with « Refusée » or « N'a pas abouti », a grey cross with « Interrompue » when the
request ended before it. A call waits 450 ms as running before it says it waits for the
consent: a call at the read level is granted by then, and never flashes amber.

What comes live comes in: each part of the conversation, each line of the stream and the words
being written fade in and rise by 6 px over 260 ms; a conversation opened fades in. What the
store kept shows at once. The window asks for frames only while something comes in
(`window::frames`); « Réduire les animations » shows everything at once. The composer is raised
above the conversation by a menu's shadow.

## From the launcher (lots A-28h, A-31)

The launcher's panel « Demande à Sherlock » is a client of the same service (`docs/launcher.md`,
« Sherlock »): its questions are conversations of the store with the source `launcher`, and
their answer stays in the panel, with the same stream of steps (lot A-31). On « Ouvrir dans
Sherlock », in the panel's header, it starts
`sherlock-app --open <id>` with an activation token and closes: a running application gets
`open <id>` from that start (`instance`), and follows the conversation from the service, what
was stored then what comes; the request keeps running, nothing is asked again.

## Attached files (lot A-28f)

A file is attached by `sherlock-app --attach <path>` (an absolute path): what Evidence's
« Ouvrir avec » and a file dropped on Sherlock in the dock will start, once the application's
desktop file declares it (lot A-28h); a running application is handed `attach <path>` and shows
it. It shows as a chip above the field, by its name, with a button « Retirer », and the line
« Sherlock lira ces fichiers avec ta demande. ». Four at most, each once.

- Sending the request with its chips is the user's consent to those files being read
  (ADR 0058 and the author's answer): the service hands their paths to `sherlockd --ask`, which
  reads them itself with the files server's rules, as data, and notes each in the journal
  (`docs/sherlockd.md`, « Attached files »). No tool of the model gets a new right.
- The files stay with the conversation: kept with its request in the store (their paths, never
  their content), they come back above the field when the conversation opens again, and are
  read again with each request, so that Sherlock sees them as they are now.
- Not yet: a file dropped on the window itself (the drop needs the data device, as Evidence and
  the dock speak it), and pictures read as pictures (sherlockd gives their metadata only).

## Projects (lot A-28g)

A project (ADR 0058, section 5) has a name, an optional folder, the instructions the user writes
for it and a memory of its own; the conversations' service keeps them
(`docs/sherlock-conversations.md`, « Projects »), sherlockd uses them (`docs/sherlockd.md`,
« A conversation's project »).

- **« Projets »**, in the list under the search: each project by its name, then « Nouveau
  projet ». A click chooses one: the list shows only its conversations, under its name, and
  « Nouvelle conversation » makes one in it; « Toutes les conversations », or a second click,
  shows every conversation again. Chosen with nothing open, the window shows its name, what its
  conversations get, and « Réglages du projet ».
- **Its settings** take the conversation's place: its name, its folder (« Sherlock pourra lire
  ce dossier… »), its instructions in a text editor (« Seules celles que tu écris ici
  comptent »), the facts of its memory, each with « Oublier », then « Garder », « Annuler » and
  « Supprimer le projet ». Fields the service refuses (a name of more than one line, a folder
  relative, `/` or the home folder, instructions over 8 KiB) say so under the form.
- **Its memory** is the file sherlockd's memory server writes (`projects/<id>/memoire.md` under
  Sherlock's data folder): read when the settings open, a fact forgotten written back at once,
  as Control Room's memory page does for the general memory (`sherlock-memory`).
- **Deleting it** asks about its conversations: « Les supprimer aussi » or « Les garder hors
  projet »; its memory goes with it.
- **A conversation moves** by the dropdown of its header: « Aucun projet » or a project.
- **A question of the launcher** (source `launcher`) is marked « lanceur » in the list (the
  author's answer in ADR 0058).

## The plan, as on the Sherlock board (lot A-28e)

The plan Sherlock announces before acting (`plan` event) is a card: « Le plan de Sherlock » and
its count (« 2 étapes »), then each step with its number in a disc, its title, its description
and its tool in the code font, and on the right the state of the call that took it (the
`plan` field of its `step` event): « Prévue » before, then the broker's words (« Attend ton
accord », « Libre · fait », « Refusée »…). The disc is green once done, amber while the step
waits for the consent (its row on an amber veil with an amber edge, as on the board), salmon
when refused or failed. A call that takes a step shows only there; a call outside the plan
keeps its own card after it. The consent window stays the compositor's.

## The journal (lot A-28e)

« Journal », in the header of the conversation open, shows the consent journal in the
conversation's place, as the launcher's panel does: « Tout ce que Sherlock fait est noté »,
« Cette conversation » (the lines whose session is the conversation's id, ADR 0058) or « Tout »,
then each decision with its time, the newest first, in the launcher's words (« A lu : … »,
« …, avec ton accord », « … : refusé », « (erreur) »). The journal's end is read off the
interface thread (`sherlock_conversations::journal`, the launcher's reading moved there and
shared, 256 KiB, 60 lines), again at each decision of the broker while it is shown. A
conversation deleted leaves its lines: the journal is the record of what Sherlock did.

## Search, rename, delete (lot A-28d3)

- **« Rechercher »**, under « Nouvelle conversation »: each change of the field asks the
  service (`Store::search`: every word, without case nor accents, in the titles, the requests
  and Sherlock's words, 50 at most). The conversations found replace the list, each with the
  line where the first word is, unless it only repeats the title; « Rien trouvé. » otherwise.
  An answer for a query no longer typed is dropped. The field emptied, the list comes back.
- **The header** of the conversation open: its title, « Renommer », « Supprimer ».
- **« Renommer »** puts the title in a field, focused; Enter or « Garder » sends the new name
  (the service keeps it on one line, 120 bytes at most). An empty name changes nothing.
- **« Supprimer »** asks first: « Supprimer pour de bon », and the line « Le journal de ce que
  Sherlock a fait reste : il ne s'efface pas. ». Confirmed, the service stops what runs there
  and removes the file; the window comes back to a new conversation, the list read again.

## Sherlock's words as Markdown (lot A-28d2)

iced's own Markdown (its `markdown` feature, on `pulldown-cmark` 0.12, a new dependency pinned
in the lock): titles, emphasis, lists, tables, links, inline code and code blocks. Each ended
text is parsed once, when it comes (`Thread::rendered`, by its place in the conversation): the
view never parses. The words being written are parsed as they come
(`markdown::Content::push_str`), then give way to the text.

- **Fonts and colours** are the interface's: Inter, JetBrains Mono for code, inline code on
  the inset colour, links in light blue (`markdown::settings`).
- **A code block** is on the window's code area (`theme::code_block`), in the code font,
  scrolled sideways when a line is long, with « Copier » above it: `wl-copy` gets the code on
  its standard input and keeps offering it once the window is closed, as the launcher's copy.
  No syntax colours: iced's highlighter would pull syntect.
- **A link** shows in blue and opens only on a click, with `xdg-open`, without a shell, and only
  for `https://`, `http://` and `mailto:`: a `file://` link or anything else Sherlock wrote
  stays closed (`outside::openable`).

## A conversation, from its events

`thread::Thread` is made from the events of a conversation as the service hands them (its
stored events, `live`, then the live ones):

| Event | What it does |
| --- | --- |
| `request` | A request of the user; a request runs |
| `delta` | Words of the text being written, shown at once (lot A-28c) |
| `text` | A text of Sherlock's; the words written give way to it |
| `plan` | The plan announced before acting |
| `step`, `state` | A call of a tool, and the state the consent broker gave it |
| `answer` | The final answer; the texts it repeats go (as lot Q-112 does in the launcher) |
| `failed`, `stopped` | Why there is no answer: offline, Claude Code missing or not logged in, no sherlockd, a failure, « Arrêter » |
| `live` | The stored events are read; a request stored as running that the service no longer runs was lost on the way: « Interrompu avant la fin. » |

## The application's state (lot A-28d1b)

`app::App`: the conversations of the list, the one open and its `Thread`, the field, what went
wrong last. Every call to the service (list, create, ask, stop) runs off the interface thread
(`Task::perform` on iced's pool).

- **Opening a conversation** follows it on a thread of its own (`conversations::follow`): its
  stored events, then the live ones; leaving it ends the following at once, through the
  client's `Following` handle. The list is read again at each request and each end.
- **Sending** the field asks in the conversation open, or in a new one made for it; nothing
  is sent while a request runs there or a request is being handed. Accepted, the field empties;
  refused, it stays, and the service's word is said: « Sherlock répond déjà à trois
  demandes… » (`busy`), a conversation too long (`full`) or of a newer version (`newer`), the
  service not found (anything else).
- **« Arrêter »** asks the service to stop the request: its whole process group goes.
- **The service not found**: the client (`Client::with_service`, shared with the launcher)
  starts `sherlock-conversations --serve` (`$SHERLOCKOS_BIN`, or the `PATH`) and tries again,
  10 times 300 ms apart; the session starts
  it (lot A-28h), but a window opened elsewhere still finds its conversations.
- **One application at a time** (`instance`): the first listens on
  `$XDG_RUNTIME_DIR/sherlock-app.sock`; a later start hands it one line and leaves: `show`,
  `new` (`--new`) or `open <id>` (`--open <id>`, the launcher's hand-over). Any other line, or
  an id that is not 32 hexadecimal digits, is ignored.

## Texts and sizes

`sherlock_ui::sherlock_app`: the window's sizes, the styles of a request and of the field, and
the texts (`desktop/sherlock-ui/locales/{fr,en}/sherlock-app.ftl`). The states of a step and the
reasons without an answer are the launcher's texts (`sherlock_ui::launcher::sherlock`).

## Running it

```sh
cargo run -p sherlock-conversations -- --serve &   # the session starts it
cargo run -p sherlock-app
```

## Tests

`cargo test -p sherlock-app`: `thread` (the words while written then the text, the steps
following the broker, a lost request said, only the texts the answer repeats dropped),
`instance` (the lines and the arguments), and `tests/app.rs` on a real service answered by a
fake `sherlockd`: a conversation followed whole; the field sent once, waiting while a request
runs, the service's word said. `tests/window.rs`, drawn without a screen: the welcome; a request
running with its plan, its steps and its words, « Arrêter », then « Arrêté. ». Captures:
`target/tmp/sherlock-app-empty` and `sherlock-app-running`. With A-28d2: `outside` (only the web and mail open); the Markdown
of an answer and of words being written, parsed once, the code block's « Copier »; capture
`sherlock-app-markdown`. With A-28d3: the list searched through a real service (only the
answer to the query typed counts, the field emptied brings the list back), the conversation
renamed, deleted once confirmed; capture `sherlock-app-search`. With A-28f: chips shown, each once, four at most, taken off,
back with the conversation; capture `sherlock-app-attached`. With A-28g: a project kept from its
settings through a real service, chosen (only its conversations listed), its memory's facts read
and forgotten, a conversation moved into it, the project removed with its conversations; the
list's section, the launcher's mark and the settings drawn; captures `sherlock-app-project` and
`sherlock-app-project-settings`. With A-28e, the journal: the
conversation's lines, then all of them; capture `sherlock-app-journal`.
