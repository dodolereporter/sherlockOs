# Automatic updates

An installed SherlockOS updates itself from the `[sherlockos]` repository (ADR 0044) and Arch's,
as `sherlockos-update`, a script run as root by a systemd service (lot S-19). It never leaves
the system half updated, and never installs a kernel without the NVIDIA modules built for it
(ADR 0042).

## Layout

| Path | Installed as | Content |
| --- | --- | --- |
| `distro/update/sherlockos-update` | `/usr/lib/sherlockos/sherlockos-update` | The script |
| `distro/update/update.conf` | `/etc/sherlockos/update.conf` | The settings, written by Control Room |
| `distro/update/update.schema.json` | `/usr/share/sherlockos/update.schema.json` | Their keys, values and defaults |
| `distro/update/tests/` | | The tests, in the Arch container |

## Settings

`/etc/sherlockos/update.conf`, one `key=value` per line, `#` for comments. The file is read,
never run; a line that is not valid is ignored and said in the journal, and the default kept.

| Key | Values | Default | In Control Room |
| --- | --- | --- | --- |
| `mode` | `auto`, `notify`, `never` | `auto` | Yes |
| `time` | `HH:MM`, local time | `03:00` | Yes |
| `min_battery` | 0 to 100, percent, on battery only | `40` | Yes |
| `index_url` | `https://` (or `file://` for the tests) | the index of `repo-current` | No |
| `releases_url` | `https://` (or `file://`) | the releases of the repository | No |

The page of Control Room comes later; it writes this file through the settings server, from the
schema.

## Checking: `sherlockos-update check`

1. **One at a time.** A lock in `/run/lock`; if it is taken, or pacman's own lock exists, the
   check stops with status 75.
2. **The index.** It downloads the index (16 KiB at most, https only), checks it with `gpgv`
   and the key installed by `sherlockos-keyring`, and that its `serial` is not smaller than the
   last one taken (`/var/lib/sherlockos-update/serial`). Then
   `/etc/pacman.d/sherlockos-mirrorlist` names its release, written to a new file renamed over
   the old one. A missing index, a bad signature, an older serial, an unknown format: nothing
   changes, the machine stays on its release.
3. **The plan**, on a copy of the sync databases in `/var/lib/sherlockos-update/db`, with the
   real local database, as Arch's `checkupdates` does: pacman's own databases are not touched, so
   that a check never leaves a system whose databases are newer than its packages (a partial
   update for the next `pacman -S`).
4. **The kernels.** For `linux` with `nvidia-open`, and `linux-lts` with `nvidia-open-lts`, when
   both are installed: the module package the update would leave must depend on the exact
   version of the kernel the update would leave (`linux=7.3.6.arch1-1`, ADR 0042). If not, the
   whole update is held back, status 20, and the reason is said: a kernel never arrives
   without its module, and nothing else is installed in the meantime (that would be a partial
   update). pacman would refuse the transaction anyway; the check says why before anything is
   downloaded.

Status: 0 up to date, 10 an update is ready, 20 held back, 75 busy, 1 an error.

## Installing: `sherlockos-update run`

`run --scheduled` is what the timer starts; `run --now` is what the user asks for, from the
notification or Control Room, whatever the mode and the time.

1. **When.** Scheduled: nothing in mode `never`; nothing before the time of the settings, nor a
   second time after it the same day. The last occurrence of that time, today or yesterday, must
   be after the last run (`/var/lib/sherlockos-update/last-run`): a machine off at 3 o'clock
   updates at its next start.
2. **The check** above. Up to date, or held back: the run ends there.
3. **Download** of the plan into pacman's cache (`pacman -Swu` on the databases of the plan).
   Scheduled in mode `notify`: it ends there, `result=ready`, and the user is told.
4. **Wait** without installing, and try again at the next tick of the timer, when:
   - on battery (no mains online) under `min_battery` percent;
   - a game runs: `gamescope`, or `reaper`, Steam's launcher of games;
   - a program keeps the screen awake: an inhibitor of logind that blocks `idle`, as video
     players and presentation programs take. Game mode (J8) and a fullscreen presentation will
     take one too.
5. **The snapshot before**, `snapper -c root create --type pre`, described « Avant la mise à
   jour du JJ/MM/AAAA »: it shows in the boot menu through grub-btrfs (ADR 0042). No snapper, or
   no configuration `root`: nothing is installed, `result=error`. snap-pac's own snapshots are
   skipped for this transaction (`SNAP_PAC_SKIP`): the two of the update are enough.
6. **Install.** The databases of the plan are renamed into `/var/lib/pacman/sync`, then the
   keyrings first if they change (`archlinux-keyring`, `sherlockos-keyring`), then
   `pacman -Su --noconfirm`: the whole upgrade checked by the plan and the guard, never part of
   it. A question whose default answer is no (a conflict) stops pacman: nothing is forced.
7. **Checks after.** `pacman -Dk`; every unit of `dbus`, `systemd-logind`, `NetworkManager` and
   `greetd` active before is still active; no unit failed that had not before. A problem is
   written in the state (`result=problems`, `reason`), with the snapshot to go back to.
   A restart is needed when the kernel, the NVIDIA modules, `systemd`, `glibc`, Mesa or the
   compositor changed, or the running kernel's modules are gone (`restart=yes`).
8. **The snapshot after**, `--type post`, paired with the one before.

An attempt counts even when it fails: the next one is at the next scheduled time, not a snapshot
every quarter of an hour. Everything is written to the journal of the service.

## State

`/var/lib/sherlockos-update/state`, for Control Room, one `key=value` per line:

| Key | Value |
| --- | --- |
| `checked` | When the state was last written, UTC |
| `result` | `up-to-date`, `available`, `held`, `ready`, `waiting`, `installed`, `problems`, `error` |
| `available` | Packages to update |
| `installed` | Packages installed by the last update |
| `restart` | `yes` when the last update needs a restart |
| `snapshot` | The number of the snapshot taken before the last update |
| `reason` | Why it is held, waiting or failed, or the problems after, when there are |

## Tests

`just test-update` runs `distro/update/tests/test-check.sh`, then `test-run.sh`, in the Arch
container, each from `setup.sh`. With a
throwaway key, `sherlockos-keyring` built from its recipe and installed, and dated releases of
a fake repository served by `file://`, it checks: the index followed into the mirrorlist; an
update found; pacman's databases untouched; a kernel without its module held back, then let
through with it; an index with an older serial, signed by another key, or missing, each leaving
the mirrorlist as it was; busy while pacman runs; a setting out of bounds ignored. `test-run.sh`,
with snapper, systemctl and the power supplies stood in for: not yet after the run of the day;
waiting on battery and during a game; installed with a snapshot before and after, pacman's
databases those of the plan; mode `notify` downloads without installing, `--now` installs; a
unit failed after; refused without snapper; a kernel with its module installed and a restart
asked; a kernel without its module held with no snapshot taken; mode `never`. `just
check-scripts` runs shellcheck. The CI runs both in the job `scripts`. Not tried in the
container: logind's inhibitors (no logind there).

## Not done yet

- The systemd service and timer, the notifications, the package, going back by the boot menu
  (S-19c).
