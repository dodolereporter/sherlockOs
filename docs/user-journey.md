# The user's journey

The bench proves that the install key boots, installs and updates. `just test-journey` proves that
the installed system can be used: it logs in on the real login screen with the keyboard, locks and
unlocks the session, starts every application of the menu, and checks what a user finds in the
session. It runs in the CI's `install` job, on the disk `just test-install` has just installed, in
QEMU only. It takes about 6 minutes, the boot included (5 min 45 s on 30 November 2026,
with two applications waiting their 45 s).

```sh
just test-install distro/output/image/<file>.iso
just test-journey                      # distro/tests/output/install/disk.qcow2 by default
```

## The test account

`distro/tests/install/erase.json` creates the account `bench`, full name « Camille Martin »
(a made-up name), password `sherlock`. It exists on the bench's disks only: the plan reaches the
installer through QEMU's fw_cfg (`docs/installer.md`), never through a package.

## How it runs

`distro/tests/journey/guest-journey.sh` is given to the installed system as the boot marker's test
script (`BOOT_FW_CFG_SCRIPT`, `docs/boot-tests.md`), through fw_cfg, which only the hypervisor
writes. The boot marker runs it as root once the login screen is up, before `BOOT-OK`.

The script cannot press keys itself: it asks the bench. A line `sherlockos-bench: keys <key>... end`
on the serial port makes `boot.sh` press those keys on QEMU's virtual keyboard (QMP `send-key`);
`sherlockos-bench: screenshot <name> end` takes `<name>.png` of the virtual screen. Each request is
done once, in order. The keys go through the same path as a real keyboard: the kernel, libinput,
the compositor, the greeter or the lock screen.

In order, each step reported on the serial port as `journey: …`:

1. **The account**: its full name is the plan's. A stand-in `claude` is put in `~/.local/bin`, where
   Claude Code's installer puts it.
2. **The login screen before any input**: the boot marker asks for `greeter-3s.png` 3 s after the
   greeter started, and the journey takes `journey-login.png` when it starts (about 15 s in), both
   before any key or pointer input; then a key without effect (Shift) and `journey-login-key.png`.
   Once the boot is over, `distro/tests/journey.sh` compares them (`journey/visible.py`): in the
   middle of the screen, the band of the date and time and the band of Sherlock, the name and the
   field must each have at least half the bright pixels of the screen after the key. A greeter
   whose entrance stopped before its elements faded in (seen on a real machine, where they showed
   only once the mouse moved) shows the picture alone there, and fails. QEMU's screen (`-vga std`)
   did not show that bug when this check was written.
3. **Login**: the password typed on the login screen (greetd and `sherlockos-greeter`), Enter. The
   session must come within 90 s: the compositor, the bar, the dock, the notifications and the
   launcher running 10 s later.
4. **The session's environment**: read from the dock's process, the one the applications it starts
   inherit. `command -v claude` must find `~/.local/bin/claude`; `~/.config/user-dirs.dirs` must
   exist, and every folder it names.
5. **Lock**: `loginctl lock-session`, then `lock confirmed` in `session.log`. A wrong password must
   be answered `authentication: authentication refused` (not `PAM unavailable`), the right one must
   unlock (`session unlocked`). The screenshot `journey-lock-refused.png` shows the name above the
   field: the full name, « Camille Martin ».
6. **Every application of the menu**: the entries read as the launcher reads them (the
   `applications` folder of each data folder of the session, the user's first, then
   `/usr/share/sherlockos` before `/usr/share`; the first entry of an id kept), of type
   Application, without `NoDisplay` nor `Hidden`, whose `TryExec` is found, started as the launcher
   and the dock start it: its `Exec` with the session's environment, the field codes dropped,
   `kitty -e` before it for `Terminal=true`. A new window must show within 45 s, and a process of
   it must still live 5 s later; then its processes are stopped before the next one. The
   compositor writes `window shown app=<id>` (or `X11 window shown app=<class>`) in `session.log`
   when a window shows its first content: the test waits for that line.
7. **Evidence on Documents**: Evidence's `Exec` given the documents folder, as the launcher gives
   a folder; its inotify watch (`/proc/<pid>/fdinfo`) must be on that folder, not on the home
   folder it falls back to.
8. **`session.log`**: no line at the `ERROR` level, but those listed in `expected_errors` (none
   yet).

`visible.py --self-test` checks the comparison on made-up screens first.

Every failure is listed at the end (`journey: FAILED: …`, then the list), with the last 120 lines
of `session.log`. One failure is enough: the boot marker writes no `BOOT-OK`, and the bench stops
on its `sherlockos: no BOOT-OK` line instead of waiting for its timeout.

## What it would have caught

These bugs were found by hand on the installed beta 1; each fails a step:

| Bug | Step that fails |
| --- | --- |
| The lock screen's PAM service included Debian's `common-auth` (#691) | 5: the wrong password gets `PAM unavailable: PAM status 6`, the right one does not unlock |
| Control Room's entry ran `control-room`, not in the `PATH` (#688) | 6: `sh: exec: control-room: not found`, no window |
| The session's `PATH` without `~/.local/bin` (#688) | 4: `claude` not found |
| No user folders (#688) | 4: no `user-dirs.dirs`; 7: no documents folder |
| The login screen's time and form gone until the mouse moves (seen on a real machine, not in QEMU) | 2: the screens before any input miss their bright pixels |
| The lock screen showed the login name (#694) | 5: `journey-lock-refused.png` would show `bench`; it is read on the screenshot, not by the test |

The first run on a system with every fix found two more: `qv4l2` and `qvidcap`, webcam test
tools of v4l-utils (pulled by mpv's ffmpeg), were in the menu; the first cannot start
(`libQt6Core5Compat.so.6` missing), the second shows nothing without a camera.
`sherlockos-desktop` now hides them (`NoDisplay` entries in `/usr/share/sherlockos/applications`).

## What it leaves behind

In `distro/tests/output/install/journey/`, uploaded with the `install` artifact: `serial.log`
(the whole journey), `screenshot.png` (the end), and one screenshot per step:
`greeter-3s.png`, `journey-login.png`, `journey-login-key.png`, `journey-desktop.png`, `journey-locked.png`, `journey-lock-refused.png`,
`journey-unlocked.png`, `journey-app-<entry>.png` for each application, and
`journey-evidence-documents.png`.

## Not done yet

- The full name on the lock screen is read on the screenshot by a person, not by the test.
- The applications are started as the launcher starts them, not by a click on the launcher or the
  dock: there is no pointer in the test yet.
