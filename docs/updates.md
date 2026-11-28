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

## State

`/var/lib/sherlockos-update/state`, for Control Room, one `key=value` per line:

| Key | Value |
| --- | --- |
| `checked` | When the last check ended, UTC |
| `result` | `up-to-date`, `available`, `held`, `error` |
| `available` | Packages to update |
| `reason` | Why it is held or failed, when it is |

## Tests

`just test-update` runs `distro/update/tests/test-check.sh` in the Arch container. With a
throwaway key, `sherlockos-keyring` built from its recipe and installed, and dated releases of
a fake repository served by `file://`, it checks: the index followed into the mirrorlist; an
update found; pacman's databases untouched; a kernel without its module held back, then let
through with it; an index with an older serial, signed by another key, or missing, each leaving
the mirrorlist as it was; busy while pacman runs; a setting out of bounds ignored. `just
check-scripts` runs shellcheck. The CI runs both in the job `scripts`.

## Not done yet

- Installing: conditions (mains or battery, not during a game or a presentation), the snapshot
  before, `pacman -Syu`, the checks after (S-19b).
- The systemd service and timer, the notifications, the package, going back by the boot menu
  (S-19c).
