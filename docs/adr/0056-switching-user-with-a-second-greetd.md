# ADR 0056: Switching user from the lock screen, through a second greetd on a free console

- Status: accepted (by the author, 2026-11-30)
- Date: 2026-11-30
- Lot: D-24 (the study « Switching user without closing the session » of `docs/greeter.md`;
  answers of the author, 2026-11-30: five more sessions at most, logind's default for powering off,
  the list of open sessions later)

## Context

The lock screen should offer « Changer d'utilisateur »: a second person logs in while the first
session keeps running, locked, and each goes back to their own later, as on macOS.

Our login screen runs under greetd (ADR 0026), on console 1 (`/etc/greetd/sherlockos.toml`, package
`sherlockos-greeter`). greetd serves **one console and one session at a time**: it starts its
greeter again only once the session has ended, and refuses a second `create_session` while one
runs. It can, however, run several times, one instance per console, each with its own socket
(`/run/greetd-<pid>.sock`) and its own greeter.

What already exists:

- logind keeps several sessions on `seat0`, one active; changing the console changes the active
  session, and logind takes the screen and the input devices away from the others.
- Our compositor goes through libseat: it pauses and comes back on logind's signals
  (`PauseSession`, `ActivateSession` in `src/udev.rs`), and Ctrl + Alt + F1 to F12 change the
  console (`Shortcut::SwitchVt`).
- The lock is the compositor's (`ext-session-lock-v1`, ADR 0023): while locked, it draws only the
  lock's surfaces, and a crash of the lock program leaves the session locked.
- logind starts a text login (`autovt@`) on consoles 2 to 6 when one goes there (`NAutoVTs=6`).
- Since the first beta, installed systems are never installed again (ADR 0052).

The options:

1. **A second greetd, on demand, on a free console.** A templated unit starts greetd with our
   login screen on console N; the second user logs in there; logind keeps both sessions.
2. **Another display manager** that switches users itself (GDM, SDDM, LightDM): each draws its own
   greeter (GNOME Shell, QML, X11 greeters). Ours, its look and its Sherlock would be lost, and
   ADR 0026 undone.
3. **Our own display manager**, replacing greetd: PAM, the session worker, logind's registration,
   several sessions. A large program that runs as root and handles passwords, for one feature.
4. **greetd changed** to hold several sessions: against its design; a fork to maintain.
5. **Two users in one compositor**: the second user's programs would talk to a compositor that
   runs as the first user, who could read their screen and keys. Refused.

## Decision

**« Changer d'utilisateur » starts a second greetd with our login screen on a free console from 8
to 12, through a templated unit and a polkit rule shipped by the package `sherlockos-greeter`;
going back to a session is logind's `ActivateSession`.**

- **The unit.** `sherlockos-greetd@.service` (a template, static: never enabled) runs
  `greetd --config /usr/lib/sherlockos/greetd-switch.toml --vt %i` for `tty8` to `tty12`, with
  `Conflicts=` on `getty@` and `autovt@` of its console. Consoles 8 to 12 are outside
  `NAutoVTs`, so `logind.conf` is not changed. Its configuration is our login screen, as on
  console 1, with `--switch` passed to it. greetd switches to its console when it starts.
- **Starting it.** The lock screen's button runs `sherlockos-switch-user`
  (`/usr/lib/sherlockos/`, unprivileged): it picks the first console of 8 to 12 that no session
  of logind uses, or the console of a second login screen already waiting there, and starts its
  instance through systemd's D-Bus API. A polkit rule
  (`/usr/share/polkit-1/rules.d/50-sherlockos-switch-user.rules`, as `50-sherlockos-update.rules`)
  lets the active local session `start` those units only, named exactly. With five sessions open,
  the button says there is no room left.
- **The first session stays locked.** The button exists only on the lock screen; the session
  menu's « Changer d'utilisateur » locks first, then does the same. Switching changes nothing of
  the lock: back on console 1, the compositor shows the lock again before anything else, and only
  the first user's password opens it.
- **The second login screen** (`--switch`) lists the users as on console 1, and marks those with a
  session open. Choosing one of them does not log them in a second time (two sessions of one user
  would share `XDG_RUNTIME_DIR` and its sockets): it activates their session (`ActivateSession`,
  logind's `org.freedesktop.login1.chvt`, allowed to the active local session by systemd's own
  policy, to check on our snapshot), and their lock screen asks their password.
- **Going back from a session.** Ctrl + Alt + F1 (or Fn of the session's console), or « Changer
  d'utilisateur » and the open session chosen on the second login screen. A list of the open
  sessions in the session menu comes later, in a lot of its own.
- **When the second session ends.** greetd starts the login screen again on that console; in
  `--switch` mode, a login screen that finds its session ended activates another open session (the
  lock of the first one) and stops its instance. Its user `greeter` may `stop`
  `sherlockos-greetd@tty8…12.service`, and nothing else, through the same rule.
- **PAM.** Each instance uses greetd's own PAM service, `pam_systemd` registers the session with
  the console of its instance. The lock keeps its own service (`sherlockos-lock`). Nothing of PAM
  changes.
- **Powering off.** With two sessions open, logind asks the administrator's password to power off
  or restart (`…-multiple-sessions`, systemd's default, kept): the machine buttons of the lock and
  of the login screen ask it through polkit, or show the refusal; they never hide it.

### Never installing again

The unit, its configuration, `sherlockos-switch-user` and the rule are files of the package
`sherlockos-greeter`, under `/usr`: pacman brings them to every installed system with the update
that adds them, and changes them later. The unit is started on demand, never enabled, so no link
in `/etc/systemd/system` is needed, and neither `logind.conf` nor `/etc/greetd/sherlockos.toml`
changes. **No migration** (`no-migration: package files only, nothing enabled`).

### Testing it

The CI's bench has no keyboard and does not drive consoles the way a person does. What can be
tested, and where:

| What | Where |
| --- | --- |
| The choice of the console (sessions of logind faked), the refusal at five, the second login screen marking the open sessions and activating instead of logging in, the end of a second session | Tests of `desktop/greeter` and `sherlockos-switch-user`, with a fake logind on a private bus |
| The rule: the active session starts and the greeter stops exactly those units, nothing else | In the bench, with `pkcheck` against the installed rule |
| The unit: greetd and our login screen running on console 8, as `greeter`, a greeter session of logind on console 8 | The boot marker of the installed disk starts `sherlockos-greetd@tty8` |
| Two sessions: the bench's account `bench` logged in on console 8 through that instance's socket, logind listing both, then the session ended and the instance stopped | The boot marker, driving greetd's socket as the greeter does |
| The console switched (`chvt 8`, then `chvt 1`) and captured | The bench's screenshots (`screendump` of QEMU's display): to try; dropped from the CI if the bench's display does not follow |
| Ctrl + Alt + Fn on a real keyboard, the lock button, the screen and input given back on amdgpu and NVIDIA, sound following the active session, sleep with two sessions, the power buttons refused | On the machine, before merging (rule 9) |

## Consequences

- One login screen, ours, everywhere; greetd stays as it is.
- A second session costs a second compositor and the second user's programs, running beside the
  first ones (paused screen, the rest working: downloads, containers).
- The login screen gets a `--switch` mode, the lock screen a button, the session menu an entry.
- Five sessions at most, besides the one of console 1.
- What runs in the first session while it is inactive does not notify (the updates notify the
  active graphical sessions only).

## What would make us reconsider

- greetd's `--vt`, or the start of an instance while another holds console 1, not working as its
  manual says on our snapshot: one configuration file per console would then be shipped.
- The screen or the NVIDIA card not given back cleanly between two compositors on the machine.
- logind's policy refusing `ActivateSession` to the greeter's session: a narrow polkit rule would
  allow it.
- greetd gaining several sessions itself, or a display manager that keeps our login screen.

## Amendment (2026-12-01): powering off with other sessions open, and the units' names

Accepted by the author, 2026-12-01.

**What was wrong.** The decision said that logind asks the administrator's password to power off
or restart while other people's sessions are open, as systemd's default. On our snapshot (systemd
262, polkit 128), `org.freedesktop.login1.power-off-multiple-sessions` and
`reboot-multiple-sessions` are `yes` for the active local session: anyone at the keyboard, the
second login screen included, would close the other sessions without a word.

**What is decided instead.**

- **A rule of ours.** `/usr/share/polkit-1/rules.d/50-sherlockos-multiple-sessions.rules`
  (package `sherlockos-greeter`) answers `AUTH_ADMIN_KEEP` to those two actions, whoever asks.
  They only apply while another user's session is open: a machine with one session powers off as
  before. Sleep (`suspend-multiple-sessions`, `hibernate-multiple-sessions`) stays at systemd's
  default: it closes nothing, every session finds its work at wake-up, and the lid sleeps
  through logind without polkit anyway.
- **In the desktop**, the session's polkit agent (`polkit-kde-agent`, started by the session)
  asks the password, as for any administration action; the bar's « Éteindre » shows a refusal
  under its buttons (`launcher::system`).
- **On the lock screen and the login screen**, no agent can draw over them. They ask first
  (logind's `CanPowerOff`, `CanReboot`): on `challenge`, the screen says that other sessions are
  open and will lose what is not saved, and asks an administrator's password itself. That
  password goes to an agent of the screen's own process (`system_services::admin`), registered
  with polkit for that process only and for one call to logind's `PowerOff` or `Reboot`; it
  answers polkit's question through polkit's helper (its socket, `polkit-agent-helper.socket`, on
  polkit 126 and later; its set-user-id program otherwise), which runs PAM as the administrator
  and tells polkit. Nothing is checked by our code, and the password is wiped once sent.
- **The units' names.** The instance of `sherlockos-greetd@.service` is the console's number
  (`sherlockos-greetd@8.service`), not `@tty8`: greetd 0.10.3's `--vt` reads a number as it is.

Still no migration: the rule is a file of the package under `/usr`.
