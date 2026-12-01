# Autostart (lot D-44)

The applications that start with the session: Discord minimized in the tray, a sync client, a
password manager. `sherlockos-autostart` (crate `desktop/autostart`) reads the `.desktop` files of
the autostart folders once, starts what it should, and stops once the last one is started. The
session script starts it with the shell (`desktop/compositor/session/sherlockos-session`);
`SHERLOCKOS_AUTOSTART=0` leaves it out.

It follows the Desktop Application Autostart Specification.

## Where the entries are

- `$XDG_CONFIG_HOME/autostart` (`~/.config/autostart`), the user's, first;
- then each `$XDG_CONFIG_DIRS/autostart` (`/etc/xdg/autostart`), in order.

A file name seen once hides the same name further down. A user turns a system entry off with a
file of the same name holding `Hidden=true`, which is what the settings of KDE and GNOME write.

## What is left out

| Key or reason | Rule |
| --- | --- |
| `Hidden=true` | Left out, and hides the system file of the same name |
| `OnlyShowIn` | Started only if it names one of `XDG_CURRENT_DESKTOP` (`SherlockOS` in the session). An entry for `KDE` or `GNOME` alone is not ours |
| `NotShowIn` | Left out if it names `SherlockOS` |
| `TryExec` | Left out when the program is not installed |
| `X-GNOME-Autostart-enabled=false` | Left out |
| `X-KDE-autostart-condition=file:group:key:default` | The boolean `key` of `[group]` in the configuration file `file` (the user's first, then `XDG_CONFIG_DIRS`), `default` when it is not set. Left out when false |
| `Terminal=true` | Left out: the session has no terminal to give it |
| Not an application, no `Exec` or no `Name` | Left out |
| `EXCLUDED` | Left out: the session already does it (below) |

The log of the session says why each entry is left out: `autostart: left out id=… skip=…`.

## What the session already does

`EXCLUDED` in `desktop/autostart/src/lib.rs` names them, by file name (without `.desktop`) or by
program. Most entries of KDE and GNOME already say `OnlyShowIn=KDE` or `GNOME`: this list is for
those that do not, or not always.

| Entries | Why |
| --- | --- |
| `polkit-kde-authentication-agent-1`, `org.kde.polkit-kde-authentication-agent-1`, `polkit-gnome-authentication-agent-1`, `polkit-mate-authentication-agent-1`, `lxpolkit` | The session starts the first polkit agent installed (lot D-35b): two agents fight over the requests |
| `gnome-keyring-secrets`, `gnome-keyring-daemon`, `kwalletd5`, `kwalletd6`, `org.kde.kwalletd5`, `org.kde.kwalletd6`, `pam_kwallet_init` | The session starts the keyring itself, on its own bus |
| `nm-applet`, `nm-tray`, `blueman`, `blueman-applet` | The bar shows the network and Bluetooth |
| `xembedsniproxy`, `org.kde.plasmashell`, `org.kde.kded6` | Parts of the Plasma session |
| `org.kde.xwaylandvideobridge`, `xwaylandvideobridge` | KDE's bridge for X11 screen sharing: it opens a screen share through the portal as soon as it starts (a white window, a tray icon with a red dot); X11 applications reach our portal themselves (lots D-28d, D-28g) |

## How it starts them

- The command is the `Exec` line, split by its quoting rules and its field codes expanded with
  no file (`%U`, `%f`… vanish, `%c` is the name, `%k` the file): `mime_apps`, the same code as
  Evidence and the launcher. Nothing goes through a shell. `Path` is the working directory.
- `X-GNOME-Autostart-Delay` (seconds) delays it, from the start of `sherlockos-autostart`, at
  most 300 s. The entries start the soonest first.
- The child gets the environment of the session (`WAYLAND_DISPLAY`, `DISPLAY` with XWayland),
  with `sherlock_ui::gpu::for_child`, and no standard input. It runs in its own systemd scope,
  its output in the user's journal under its id (`journalctl --user -t <id>`, lot D-53,
  `docs/app-logs.md`), no longer in the session's log. It is not watched: an application that
  stops is not started again.

## The applications of the last session (lot D-49)

As macOS's « Rouvrir les fenêtres lors de la prochaine connexion », the applications that had a
window when the last session ended start again at login, before the delayed autostart entries.

- **What is kept.** The desktop ids (file name without `.desktop`) of the applications that have
  a window, in the order of the dock, at most 24. The dock knows them: it owns the matching of a
  window to its desktop entry (its `app_id` or X11 class, `StartupWMClass`, the last part of a
  reverse-DNS name). An open application without a desktop entry cannot be started again and is
  not kept. Neither the windows' places nor their documents are kept: each application opens
  as it does when it is started.
- **Where.** `$XDG_STATE_HOME/sherlockos/last-session` (`~/.local/state/sherlockos/`), one id per
  line, written atomically (`desktop_config::session`): it is state, not a setting.
- **When.** The dock hands the list to a thread of its own at each change of the windows, which
  writes it once it has stayed the same for `SAVE_DELAY` (5 s). At the end of a session
  (`loginctl terminate-session`, power off) every program of the session stops within a
  second, the dock with the applications: the windows that close then are never written, and
  the list stays the one of the session at rest. A session that crashes keeps the last list
  too. Closing an application during the session takes it off the list.
- **At login.** `sherlockos-autostart` takes the list once (read, then renamed to
  `last-session.read`, even when turned off), then starts each application still
  installed (in the `applications` folders of `XDG_DATA_HOME` and `XDG_DATA_DIRS`), at once,
  without files. One that is gone since, needs a terminal, is one the session runs itself
  (`EXCLUDED`), or that the autostart folders start anyway, is left out, with a line in the log:
  `reopen: left out id=… skip=Gone`. The dock starts at the same time, without a window: it
  writes nothing while the last session's list is still there, until autostart has taken it,
  or `CONSUME_WAIT` (2 min) when autostart is left out of the session. Its first lists, empty
  or partial while the applications start again, never replace the one to reopen. A dock
  started again during the session waits the same way before replacing its own list.
- **The setting.** `~/.config/sherlockos/session.conf`, `reopen-apps = false` turns it off (on by
  default, as on macOS). No page of Control Room shows it yet: the file is the setting. The
  dock keeps the list either way, so that turning it on again reopens the last session.

```text
# Reopen the applications of the last session at login (true by default).
reopen-apps = true
```

Nothing of the system changes: both files are the user's, made when first needed, so an
installed system takes it with the update of its packages, without a migration.

## Tests

- `desktop/autostart/src/lib.rs`: the user hiding a system entry, `OnlyShowIn` and `NotShowIn`,
  `X-GNOME-Autostart-enabled`, `TryExec`, `Terminal`, the KDE condition, the exclusions, the
  delays and their bound. Temporary folders only.
- `desktop/autostart/tests/launch.rs`: the program run under `env -i` on temporary folders: the
  entries start a recording script, without a shell, the delayed one a second later; a `KDE`
  entry and a hidden one do not start.
- `desktop/autostart/src/lib.rs`, lot D-49: the last session's applications in their order, at
  once, without files, their `Path` kept; one gone, one in a terminal, one excluded and one the
  autostart folders start are left out.
- `desktop/autostart/tests/launch.rs`, lot D-49: the program under `env -i` starts an
  application of `last-session` again, leaves out one gone since, and starts nothing once
  `session.conf` says `reopen-apps = false`; the list is taken (renamed) both times.
- `desktop/desktop-config/src/session.rs`: the setting, the folders, the list read and written
  back (invalid ids, repeats and more than 24 left out).
- `desktop/dock/src/session.rs` and `desktop/dock/tests/several.rs`: a list written once it
  stays, one that lives less than the delay (the end of a session) never; at login, the last
  session's list kept until autostart takes it, whatever the dock sees meanwhile (this failed
  before the fix), and replaced after `CONSUME_WAIT` when nothing takes it; the dock's list of
  the fixtures' windows, in its order, and again when a window closes.
- `desktop/compositor/tests/session.rs`: the session script starts it, and leaves it out with
  `SHERLOCKOS_AUTOSTART=0`.

## Left for later

- « Rouvrir les applications à la connexion » in Control Room (it would write `reopen-apps` in
  `session.conf`), and the windows' places and workspaces, which the applications would have
  to be told of.

- A page of Control Room to turn entries on and off (it would write `Hidden=true` in
  `~/.config/autostart`).
- `X-GNOME-AutoRestart`, and the session's own way of restarting what stops.
