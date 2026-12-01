# Application logs

Lot D-53. Every application the session starts has its own systemd scope and its output in the
user's journal, as on GNOME and KDE. Before, the dock, the launcher and the others started
applications with their standard output and error thrown away: nothing an application said was
kept, and a bug seen on a machine could not be read anywhere.

## Reading an application's log

The application's name in the journal is its desktop file id without `.desktop`
(`org.mozilla.firefox`, `org.kde.konsole`, `evidence`, `control-room`), or the program's name
when it has no desktop file (`xdg-open`).

```sh
# Everything an application wrote, this boot.
journalctl --user -b -t evidence
# Followed live, with its warnings (its standard error) in color.
journalctl --user -f -t org.mozilla.firefox
# The scopes started, one per launch, with their applications.
systemctl --user list-units 'app-sherlockos-*'
# One launch: its unit, what systemd says of it and what the application wrote.
journalctl --user -u 'app-sherlockos-evidence-*'
# The cgroup tree: each application and every process it started.
systemd-cgls --user-unit app.slice
```

The standard output is logged at the `info` priority, the standard error at `warning`
(`journalctl -p warning` keeps the latter). A name with a dash is escaped in the unit's name
(`code-oss` gives `app-sherlockos-code\x2doss-…`): `-t code-oss` finds it as it is.

What does not go there:

- The shell itself (compositor, bar, dock, notifications, launcher, applications view) writes to
  the session's log, `~/.local/state/sherlockos/session.log` (`docs/compositor.md`, "Logs").
- The login screen writes to `journalctl -b -t sherlockos-greeter` (lot D-24i).
- An application started from a terminal writes to that terminal.
- Evidence also keeps its own `~/.local/state/sherlockos/evidence.log` (`docs/evidence.md`).

## How an application is started

`mime_apps::launch::command(id, program)` builds the command; the dock, the launcher, the
applications view, the bar's Sherlock menu, Evidence (« Ouvrir », « Ouvrir avec », the
terminal), Control Room (the browser of the release notes), the compositor (Super + comma,
the screenshot's thumbnail), Sherlock's application (a link) and `sherlockos-autostart` (the
autostart folders and the applications of the last session, lot D-49) all use it. The caller
adds the arguments, the environment, the folder, the activation token and the standard input,
as before.

What it builds depends on what the session has, checked at each launch:

| The session has | The command |
| --- | --- |
| The user's systemd manager (`$XDG_RUNTIME_DIR/systemd/private`), `systemd-run`, `systemd-cat` | `systemd-run --user --scope --unit=app-sherlockos-<id>-<random>`, then `systemd-cat --identifier=<id>`, then the application |
| journald only (`/run/systemd/journal/stdout`) | The application, its standard output and error connected to journald's stream socket under `<id>` (`sd_journal_stream_fd(3)`) |
| Neither (tests, a session without systemd) | The application with no output, as before |

`systemd-run --scope` and `systemd-cat` each run the next program in place: the process id the
caller gets is the application's, as before. The unit's name follows systemd's page "Desktop
Environments" (`app-<launcher>-<id>-<random>.scope`, as `app-gnome-…` and `app-kde-…`).

What the scope brings besides the log:

- The application leaves the cgroup of the program that started it: a dock or a bar that stops
  or restarts leaves it alone, and `systemd-oomd` or a memory limit sees it on its own.
- `systemctl --user stop app-sherlockos-<id>-<random>.scope` ends it with every process it
  started.
- `systemd-cgls` and `systemctl --user status` show which application a process belongs to.

A program that cannot be run (missing, not executable) is started without the scope: its
start fails at once in the caller, which says so in its own log, rather than in `systemd-run`.

`SHERLOCKOS_APP_SCOPES=0` in the session's environment leaves the scopes out; the output still
goes to the journal. It is there to tell a problem of the scopes from one of the application.

## Tests

`desktop/mime-apps/src/launch.rs`: the name and the escaped unit, the way chosen from fake
sockets and programs, the exact `systemd-run` and `systemd-cat` arguments, an application run
through stand-ins of both with its arguments intact, the two journal streams with their headers
and priorities read from a fake journald, a missing program failing at once, and a start
without journald. The dock's and the launcher's tests start real programs through it.
