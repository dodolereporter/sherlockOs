# The game scheduler

Game mode runs games with `scx_lavd`, a scheduler made for games and interactive programs, loaded
through sched_ext (ADR 0042, lot J-19). The kernels of SherlockOS are Arch's standard ones, both
at least 6.12: sched_ext is part of them, nothing is patched. Outside game mode, the kernel's own
scheduler runs.

## The system side

The `sherlockos-game-scheduler` package (in the module Gaming, `docs/modules.md`; the systems installed before the modules keep it) brings:

| File | Role |
| --- | --- |
| `sherlockos-game-scheduler.service` | Runs `/usr/bin/scx_lavd` (Arch's `scx-scheds`). While it runs, sched_ext schedules with lavd; when it stops, the kernel takes the scheduling back by itself |
| `50-sherlockos-game-scheduler.rules` (polkit) | The user of the active local session may start and stop this unit, without a password; nothing else is opened by it |

Game mode (J-16) will start the unit through systemd's D-Bus API (`StartUnit`, then `StopUnit`
when it ends), as the user of the session: polkit's rule lets it through. By hand:
`systemctl start sherlockos-game-scheduler` and `cat /sys/kernel/sched_ext/root/ops` (`lavd`).

Rather than `scx_loader` (Arch's `scx-tools`), which manages every scheduler behind a single
polkit action that cannot tell them apart, the unit lets polkit allow `scx_lavd` alone.

## The test

The boot marker (`docs/image.md`) starts the unit, waits for `/sys/kernel/sched_ext/state` to say
`enabled` with `lavd` in `root/ops`, stops it, waits for `disabled`, and writes both on the
serial port; `BOOT-OK` needs both. The gain for games is measured by J-17, on the author's
machine.
