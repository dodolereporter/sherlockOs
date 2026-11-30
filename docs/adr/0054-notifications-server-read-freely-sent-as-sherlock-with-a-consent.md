# ADR 0054: The notifications server: read freely, a notification sent as Sherlock with a consent

- Status: proposed
- Date: 2026-11-30
- Lot: A-27

## Context

J4 plans a notifications MCP server: Sherlock reads the recent notifications and sends one (to
say a long task is done, for instance). The desktop's daemon (`docs/notifications.md`) keeps
the 100 newest in memory and serves them to the bar's centre through its private interface
`org.sherlockos.Notifications.History`; any program of the session sends one through
`org.freedesktop.Notifications.Notify`.

Two risks: what the notifications say comes from every application (a message, a one-time
code, a text written to mislead Sherlock), and a notification is a way to speak to the user
outside Sherlock's panel: a model obeying an injection could send « Ta session a expiré, tape
ton mot de passe dans… », or pass for another application, or ask for a click.

## Decision

- **Reading is a read** (ADR 0015): free and journaled, like a service's journal or a file of
  the allowed folders. It is what the user's own bubbles showed. The texts go to the model as
  data, one line of JSON after a sentence that says so, every hidden character escaped, what
  looks like a secret masked (`token=…`, `password: …`).
- **Sending is an action**: the broker asks the user, refused by default, and the window shows
  the exact title and text. Always as « Sherlock », with his icon, no button, the daemon's
  default time; one line each (60 and 140 characters), no hidden character, the markup's
  characters escaped so the bubble shows what the window showed; a call the window cannot show
  whole (`MAX_SHOWN`) is refused.
- Nothing is closed, removed or cleared, and no action of another application's notification
  is invoked.

## Consequences

- A notification of Sherlock's never reaches the screen without the user having read it first,
  word for word, in the consent window.
- Reading puts the recent notifications in what the model reads (a cloud model for now, ADR
  0016) without asking. A one-time code in the form `code: 123456` is masked, but a bare number
  in a sentence is not.
- With Do not disturb on, the notification waits in the centre, and the model is told so.

## What would change our mind

- If the author wants each read asked too (as the clipboard's, ADR 0053), the tool's annotation
  changes to the action level, one line.
- An action button on Sherlock's notifications (« Ouvrir Sherlock ») would need its own lot: a
  click must not run anything the user did not consent to.
