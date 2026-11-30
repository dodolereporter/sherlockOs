# Sherlock's application

`desktop/sherlock-app` is Sherlock's application (ADR 0058): the conversations with Sherlock in
a window of their own, kept by the conversations' service of the session
(`docs/sherlock-conversations.md`). It comes in several lots: A-28d1a lays the conversation as
the window will show it, and the application's sizes, styles and texts; the window itself, its
list, Markdown, the search, the plan, attached files, projects and the hand-over from the
launcher follow.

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

## Texts and sizes

`sherlock_ui::sherlock_app`: the window's sizes, the styles of a request and of the field, and
the texts (`desktop/sherlock-ui/locales/{fr,en}/sherlock-app.ftl`). The states of a step and the
reasons without an answer are the launcher's texts (`sherlock_ui::launcher::sherlock`).

## Tests

`cargo test -p sherlock-app`: `thread` (the words while written then the text, the steps
following the broker, a lost request said, only the texts the answer repeats dropped).
