# Sherlock's application

`desktop/sherlock-app` is Sherlock's application (ADR 0058): the conversations with Sherlock in
a window of their own, kept by the conversations' service of the session
(`docs/sherlock-conversations.md`). It comes in several lots: A-28d1a lays the conversation as
the window will show it, and the application's sizes, styles and texts; A-28d1b its state on
the service, and one application at a time; the window itself, Markdown, the search, the plan,
attached files, projects and the hand-over from the launcher follow.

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
- **The service not found**: the application starts `sherlock-conversations --serve`
  (`$SHERLOCKOS_BIN`, or the `PATH`) and tries again, 10 times 300 ms apart; the session starts
  it (lot A-28h), but a window opened elsewhere still finds its conversations.
- **One application at a time** (`instance`): the first listens on
  `$XDG_RUNTIME_DIR/sherlock-app.sock`; a later start hands it one line and leaves: `show`,
  `new` (`--new`) or `open <id>` (`--open <id>`, the launcher's hand-over). Any other line, or
  an id that is not 32 hexadecimal digits, is ignored.

## Texts and sizes

`sherlock_ui::sherlock_app`: the window's sizes, the styles of a request and of the field, and
the texts (`desktop/sherlock-ui/locales/{fr,en}/sherlock-app.ftl`). The states of a step and the
reasons without an answer are the launcher's texts (`sherlock_ui::launcher::sherlock`).

## Tests

`cargo test -p sherlock-app`: `thread` (the words while written then the text, the steps
following the broker, a lost request said, only the texts the answer repeats dropped),
`instance` (the lines and the arguments), and `tests/app.rs` on a real service answered by a
fake `sherlockd`: a conversation followed whole; the field sent once, waiting while a request
runs, the service's word said.
