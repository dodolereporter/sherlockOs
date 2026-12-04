# Automatic updates

An installed SherlockOS updates itself from the `[sherlockos]` repository (ADR 0045) and Arch's,
as `sherlockos-update`, a script run as root by a systemd service (lot S-19). It never leaves
the system half updated, and never installs a kernel without the NVIDIA modules built for it
(ADR 0042).

## Layout

| Path | Installed as | Content |
| --- | --- | --- |
| `distro/update/sherlockos-update` | `/usr/lib/sherlockos/sherlockos-update` | The script |
| `distro/update/sherlockos-migrate` | `/usr/lib/sherlockos/sherlockos-migrate` | The migrations' runner |
| `distro/update/migrations/NNNN-name` | `/usr/lib/sherlockos/migrations/` | The migrations |
| `distro/update/sherlockos-pacnew` | `/usr/lib/sherlockos/sherlockos-pacnew` | The `.pacnew` left by an update |
| `distro/update/sherlockos-update-settings` | `/usr/lib/sherlockos/sherlockos-update-settings` | Changes `mode`, `time` and `min_battery`, run by Control Room through pkexec |
| `distro/update/sherlockos-update-notify` | `/usr/lib/sherlockos/sherlockos-update-notify` | The notifications, run as the user |
| `distro/update/sherlockos-update.service`, `.timer` | `/usr/lib/systemd/system/` | The scheduled run, every quarter of an hour, enabled by the package |
| `distro/update/sherlockos-update-now.service` | `/usr/lib/systemd/system/` | The run asked by the user |
| `distro/update/sherlockos-update-check.service` | `/usr/lib/systemd/system/` | The check asked by the user, « Rechercher des mises à jour » of Control Room |
| `distro/update/50-sherlockos-update.rules` | `/usr/share/polkit-1/rules.d/` | Lets the active user start the run and the check asked |
| `distro/update/sherlockos-update-modules` | `/usr/lib/sherlockos/sherlockos-update-modules` | The modules' functions, sourced by `sherlockos-update module` (`docs/modules.md`) |
| `distro/update/sherlockos-module@.service` | `/usr/lib/systemd/system/` | A module added or removed, `add-<id>` or `remove-<id>` |
| `distro/update/50-sherlockos-module.rules` | `/usr/share/polkit-1/rules.d/` | Starting it asks the administrator's password, kept a few minutes |
| `distro/update/org.sherlockos.update.policy` | `/usr/share/polkit-1/actions/` | The action of pkexec for the settings: the administrator's password, kept a few minutes |
| `distro/update/update.conf` | `/etc/sherlockos/update.conf` | The settings, written by Control Room, kept on upgrade |
| `distro/update/update.schema.json` | `/usr/share/sherlockos/update.schema.json` | Their keys, values and defaults |
| `distro/packages/sherlockos-update/PKGBUILD` | | The package, built by `build-any.sh` in `just packages`, in the `sherlockos` group |
| `distro/update/tests/` | | The tests, in the Arch container |

## Settings

`/etc/sherlockos/update.conf`, one `key=value` per line, `#` for comments. The file is read,
never run; a line that is not valid is ignored and said in the journal, and the default kept.

| Key | Values | Default | In Control Room |
| --- | --- | --- | --- |
| `mode` | `auto`, `notify`, `never` | `auto` | Yes |
| `time` | `HH:MM`, local time | `03:00` | Yes |
| `min_battery` | 0 to 100, percent, on battery only | `40` | Yes |
| `index_url` | `https://` (or `file://` for the tests) | the index of `repo-current` in `sherlock-kernel/packages`: `https://github.com/sherlock-kernel/packages/releases/download/repo-current/sherlockos-index.asc` | No |
| `releases_url` | `https://` (or `file://`) | the releases of `sherlock-kernel/packages`: `https://github.com/sherlock-kernel/packages/releases/download` | No |
| `archive_url` | `https://` (or `file://`) | `https://archive.archlinux.org/repos` | No |

The file belongs to root. Control Room's page writes it with
`pkexec /usr/lib/sherlockos/sherlockos-update-settings mode=notify time=04:30 min_battery=30`
(lot D-26f): polkit asks the administrator's password through the session's agent, kept a few
minutes (`auth_admin_keep`, action `org.sherlockos.update.settings`), and pkexec runs nothing else
for it. The script takes one to three of `mode`, `time` and `min_battery`, each checked by the
rules `sherlockos-update` reads them with; the addresses never change from there. It replaces the
last line of each key (the one that counts), or adds one at the end, keeps every other line and
comment, and replaces the file whole in one rename, 0644 as the package installs it. A pair that
is not valid refuses the whole call, status 2, and nothing is written. pkexec clears the
environment: `SHERLOCKOS_UPDATE_CONF`, for the tests, cannot move the file written.

The two addresses live in the script and the schema, both of the package `sherlockos-update`:
neither the installation nor the package writes them into `update.conf`. When the repository moved
from the releases of SherlockOS to those of `sherlock-kernel/packages` (lot Q-99, 30 November
2026), the new package was enough, without a migration. The mirrorlist `sherlockos` of an installed
system, which holds `releases_url`, is written by the service from each index whose serial grows:
the first index read at the new address, always newer, rewrites it. Until then, the old address
still answers, through GitHub's redirection (`docs/publishing.md`).

Before lot Q-99, `sherlockos-update` did not follow redirections, and GitHub answers every release
asset with one: a system installed before it never read an index from GitHub (its `[sherlockos]`
names no release, `check` answers 30), so it cannot take the new package by itself. No preview was
published then: only test installations are concerned. Once, by hand, with the tag named by the
index of `sherlock-kernel/packages` (`pacman -U` checks the package's signature with the key of
`sherlockos-keyring`):

```sh
sudo pacman -U https://github.com/sherlock-kernel/packages/releases/download/<repo-tag>/sherlockos-update-<version>-<rel>-any.pkg.tar.zst
```

The next run of the timer reads the index and follows the releases from then on.

## On an installed system

The disk of an installed system (`distro/disk/build.sh`, written by the installer) carries
`sherlockos-update` and `sherlockos-keyring`, and its `/etc/pacman.conf` reads `[sherlockos]`
first, then Arch's repositories, through the mirrorlists of the service (ADR 0045):

```ini
[sherlockos]
SigLevel = Required DatabaseRequired
Include = /etc/pacman.d/sherlockos-mirrors/sherlockos

[core]
Include = /etc/pacman.d/sherlockos-mirrors/arch

[extra]
Include = /etc/pacman.d/sherlockos-mirrors/arch

[multilib]
Include = /etc/pacman.d/sherlockos-mirrors/arch
```

`[multilib]` (lot S-16) holds Arch's 32-bit libraries, which Steam and Proton need: none is
installed by default, they come with the module Gaming (ADR 0060). It is on in every system, the
module installed or not, so that the module resolves when it is added, at the installation or
later: no package can change `pacman.conf`, and an update's `pacman -Su` runs before its
migrations. It is read at the same date as
`[core]` and `[extra]`, through the same mirrorlist. A system installed before turns it on with the
migration `0010-multilib`, which uncomments the two lines the installation left commented, and
leaves a `pacman.conf` whose user changed them. Its database was left to the next check, so the
migration `0012-multilib-database` (lot Q-159) downloads the sync databases when `[multilib]` is on
and its database is missing: not a partial upgrade, the mirrorlists name the archive of the date of
the index the system was just updated to, so only the missing database comes in. It never fails
(offline, pacman busy): the plan of a module refreshes the databases itself (`docs/modules.md`).

Until the first index is read, `/etc/pacman.d/sherlockos-mirrors` points at the folder `0`, made
by the build: `sherlockos` without a server (no release is known when the disk is built: it is
published after its test), `arch` at the date of `distro/arch/snapshot` the disk was built from.
The first index replaces both. The installer makes pacman's keyring on the machine, which
`pacman-key --populate` fills with the key of `sherlockos-keyring`. The timer is enabled by its
package.

The boot marker of an installed system (`docs/disk.md`) checks that pacman lists `[sherlockos]`
before `[core]`, that the timer is active, and that `sherlockos-update check`, given an index that
cannot be read, answers: 30 on a system just installed, a plan on one that followed an index.

## Checking: `sherlockos-update check`

`sherlockos-update` is linked into `/usr/bin` (lot Q-113), so that the command the release notes
give runs from a terminal; the program itself stays in `/usr/lib/sherlockos`.

1. **One at a time.** A lock in `/run/lock`; if it is taken, or pacman's own lock exists, the
   check stops with status 75.
2. **The index.** It downloads the index (16 KiB at most, https only, following GitHub's
   redirections, to its storage or from an old address, over https), checks it with `gpgv`
   and the key installed by `sherlockos-keyring`, and that its `serial` is not smaller than the
   last one taken (`/var/lib/sherlockos-update/serial`). Then it writes, in
   `/etc/pacman.d/sherlockos-mirrors.d/<serial>/`, `sherlockos` (the release of the index) and
   `arch` (the Arch Linux Archive at the index's `arch_snapshot`, the date the CI built and booted
   that release with), and switches the link `/etc/pacman.d/sherlockos-mirrors` to that folder in
   one rename (ADR 0045): pacman reads both from the same index, or both from the previous one.
   A missing index, a bad signature, an older serial, an unknown format or date: nothing
   changes, the machine stays where it is.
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

**Firmware.** When fwupd is installed (lot S-23a), each check first asks it for new firmware of the
machine and of its devices (`fwupdmgr refresh`, then `fwupdmgr get-updates --json`, nothing asked
on a terminal). A device with a new version is listed in `/var/lib/sherlockos-update/firmware`
(« name: version -> new version »), counted in the state (`firmware`), and the user is told « Nouveau
firmware disponible » once per list. **The service never installs a firmware**: only the user
does, with fwupd's own tools, after reading what it changes.

**Security.** When the plan is not empty, the check reads the advisories of Arch's security
tracker (`https://security.archlinux.org/all.json`, 32 MiB at most) and lists in
`/var/lib/sherlockos-update/security` the updates of the plan that fix one: the version installed
is before the advisory's fixed version, the version planned is not (`vercmp`). One line per
package and advisory, `name AVG-… severity type`, counted in the state (`security`). A tracker
that cannot be read lists nothing and changes nothing else. The packages of `[sherlockos]` are
listed in `ours`, beside the plan, so that Control Room tells ours from Arch's. Advisories are
matched by package name: a split package the tracker names only by its base is not found.

Before the plan, a system that has read no index since it was installed (its mirrorlist of
`[sherlockos]` names no server yet, see below) stops there: status 30, `result=no-release`. The
timer tries again at its next tick, without counting it as the run of the day.

Status: 0 up to date, 10 an update is ready, 20 held back, 30 no release followed yet, 75 busy,
1 an error.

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
7. **Migrations**, right after the packages: those the new `sherlockos-update` brings and the
   system has not applied yet (below). One that fails stops them, and the system goes back to the
   snapshot of step 5.
8. **The `.pacnew`** (below).
9. **Checks after.** `pacman -Dk`; every unit of `dbus`, `systemd-logind`, `NetworkManager` and
   `greetd` active before is still active; no unit failed that had not before. A problem is
   written in the state (`result=problems`, `reason`), with the snapshot to go back to.
   A restart is needed when the kernel, the NVIDIA modules, `systemd`, `glibc`, Mesa or the
   compositor changed, a migration was applied, or the running kernel's modules are gone
   (`restart=yes`).
10. **The snapshot after**, `--type post`, paired with the one before.

**Flatpak.** When the run has checked (and installed, if there was something) in mode `auto`, or
was asked by the user, the Flatpak applications are updated after the system, if `flatpak` is
installed: those of the system (`flatpak update --system --noninteractive`), then those of each
user who has some (`~/.local/share/flatpak`), as that user. Not while the run waits (battery, game,
presentation), not in mode `notify` without the user, nor more than once per run of the day. What
Flatpak says goes to the journal of the service; `flatpak=updated` or `flatpak=failed` goes to the
state beside the system's result, which a failure of Flatpak never changes.

An attempt counts even when it fails: the next one is at the next scheduled time, not a snapshot
every quarter of an hour. Everything is written to the journal of the service.

## Migrations

From the first beta of 2027.0.0, a system installed from any preview reaches the next one, and
every one after, by its updates, without being installed again. Packages bring their own files;
what no package owns (the subvolumes, `fstab`, the initramfs's hooks, GRUB on the EFI partition,
files the installer wrote in `/etc`) changes on installed systems through a **migration**.

A migration is an executable file of `distro/update/migrations/`, named `NNNN-name`: the next
number, four digits, then lower case letters, digits and `-`. The package `sherlockos-update`
installs them in `/usr/lib/sherlockos/migrations`. `sherlockos-migrate`:

| Command | What it does |
| --- | --- |
| `sherlockos-migrate status` | `applied=NNNN`, then `pending=NNNN-name` for each one to apply |
| `sherlockos-migrate run` | Applies those, in the order of their numbers, each once; stops at the first that fails |
| `sherlockos-migrate baseline` | Marks every migration present as applied: a new system has nothing to migrate |
| `sherlockos-migrate baseline --through NNNN` | Marks those up to NNNN only: a system the install key's recipe made, from newer packages (ADR 0055) |

- **Once each, in order.** `/var/lib/sherlockos/migration` holds the number of the last one
  applied, written after each success; a system without it applies them all. Two migrations of
  one number are refused, and nothing runs.
- **Of a module.** A migration whose first lines say `# module: <id>` runs only where
  `sherlockos-module-<id>` is installed; elsewhere it is marked applied and said skipped. A module
  added later reaches the same state through its own packages (ADR 0060, `docs/modules.md`).
- **Idempotent.** A migration runs as root from `/`, nothing on its standard input,
  `SHERLOCKOS_MIGRATION` set to its name, 30 minutes at most. It must give the same result when
  it runs again (after a failure, or on a system installed before the migrations existed): it
  checks before it changes, and changes by writing a new file renamed over the old one.
- **Journal.** What it prints goes, after its name, to the journal of the service and to
  `/var/log/sherlockos/migrations.log` (in `@log`: it stays when the system goes back).
- **When.** `sherlockos-update run` applies them after `pacman -Su`, before the checks and the
  restart it proposes. Migrations left by a `pacman -Syu` made by hand are applied at the next run,
  between a snapshot before and one after, once nothing waits (battery, game).
- **A new system.** The installer runs `sherlockos-migrate baseline` in the installed system, and
  `distro/disk/build.sh` in the disk it builds. Installed from the network (ADR 0055), the key may
  be older than the packages it installs: its recipe marks applied those up to the last one it
  knows (`baseline --through`, the number in `/usr/share/sherlockos/install-recipe/migration`),
  and the engine then runs the others (`sherlockos-migrate run`), as an update would.

**A migration that fails** stops the migrations (the next ones are not applied, its name is kept in
`/var/lib/sherlockos/migration-failed`). The update then goes back to the snapshot taken before
it, as `snapper rollback` by hand does: a writable copy of that snapshot becomes btrfs's default
subvolume, `sherlockos-grub-config` writes the boot menu for it, and the state (`result=rolled-back`,
the migration named in `reason`) is written both in the running system and in that copy. The user
is told « La mise à jour a été annulée », with « Redémarrer »: the next start boots the system of
before the update. The timer does not try that release again; the next index, or « Installer »
asked by the user, does.

## Configuration files: the `.pacnew`

When an update brings a new version of a file of `/etc` that was changed on the machine, pacman
never overwrites it: it writes the new one beside it, `<file>.pacnew`. After `pacman -Su`,
`sherlockos-pacnew merge` looks at each `.pacnew` of `/etc`:

| The file | What happens |
| --- | --- |
| The same as its `.pacnew` | The `.pacnew` is removed |
| Of our packages (group `sherlockos`), as the version before the update installed it | Replaced by the new one |
| Of our packages, changed here on other lines than the new version changes | Both merged (`diff3 -m`, with the version before as the base, read from the package in pacman's cache) |
| Of our packages, the same lines changed here and in the new version, or the version before not in the cache | Left as it is, with its `.pacnew` |
| Of another package | Left as it is, with its `.pacnew` |

A file replaced or merged is first copied into `/var/lib/sherlockos-update/pacnew-backup/`. The
files left are listed in `/var/lib/sherlockos-update/pacnew`, counted in the state (`pacnew`), and
the user is told « Fichiers de configuration à comparer » once per list: nothing is overwritten
without the user.

## The service

`sherlockos-update.timer` starts `sherlockos-update.service` 5 minutes after the start, then a
quarter of an hour after each run: the script decides whether the time has come, so that a new
time set in Control Room needs no change of the timer. The service runs in the background
(`Nice=10`, idle I/O), never on the install key (`/run/archiso`), with a timeout of 4 hours that
pacman never reaches in practice. During the transaction it holds a logind inhibitor that blocks
shutdown and sleep (« Mise à jour en cours »).

`sherlockos-update-now.service` runs `run --now`: the button « Installer » of the notification,
and « Installer maintenant » of Control Room's « Mises à jour » (lot D-26k).
`sherlockos-update-check.service` runs `check` (statuses 10, 20, 30 and 75 are answers, not
failures): « Rechercher des mises à jour » of that page, which writes the state and downloads
nothing into pacman's cache. polkit lets the user of the active local session start these two,
and nothing else of the updates (`systemctl start --no-block <unit>`, as Control Room does, or
`org.freedesktop.systemd1.Manager.StartUnit` on D-Bus). Neither asks for a password, by the author's choice:
what they install is only what the signed index names. Changing the settings does
(`sherlockos-update-settings`, above).

The journal: `journalctl -u sherlockos-update -u sherlockos-update-now`; pacman's own log is
`/var/log/pacman.log`.

## Notifications

To each active graphical session, as its user (`systemd-run --user --machine=<user>@.host`),
by `notify-send` and our notification daemon:

| Event | Title | Action |
| --- | --- | --- |
| Installed | « SherlockOS est à jour » | |
| Installed, restart needed | « Redémarre pour finir la mise à jour » | « Redémarrer » (`systemctl reboot`) |
| Downloaded, mode `notify` | « Mises à jour prêtes » | « Installer » |
| A migration failed, gone back | « La mise à jour a été annulée », the snapshot named | « Redémarrer », « Expliquer », « Réparer » |
| Installed, a problem after | « Mise à jour installée, avec un problème », the snapshot named | « Expliquer », « Réparer » |
| Failed | « La mise à jour a échoué », the snapshot named | « Expliquer », « Réparer » |
| Held back (kernel) | « Mise à jour en attente » | |
| New firmware (fwupd) | « Nouveau firmware disponible », the number of devices, « Rien n'est installé sans ton accord » | |
| `.pacnew` left to compare | « Fichiers de configuration à comparer », their number | |

« Prêtes » and « en attente » are said once per release of the index, not at every run.

On a failure (lot A-32), « Expliquer » and « Réparer » run `launcher --ask <request>`
(`$SHERLOCKOS_BIN`, else `/usr/lib/sherlockos`): Sherlock's panel opens with the request written
in it, which the user reads and sends or not. « Expliquer » asks him to say what happened from the
journal and change nothing; « Réparer » asks him for a plan. Nothing runs without the consent
window (`docs/sherlock-everywhere.md`).

## The upgrade test

From the first beta on, a system installed from any preview must reach the next ones by its
updates (lot S-25). The job `upgrade` of `.github/workflows/ci-distro.yml` (`just test-upgrade
<iso> [previous iso]`, `distro/tests/upgrade.sh`) checks it on every run of `CI distro`, before
anything is published:

1. **The reference**: this run's key installs a new system (`distro/tests/install.sh`), which
   boots once more with `distro/tests/upgrade/guest-state.sh` given to its boot marker through
   QEMU's fw_cfg (`BOOT_FW_CFG_SCRIPT`, `docs/boot-tests.md`): its state, one line each.
2. **The system under test**: the install key of the last preview published (releases
   `v<version>-beta.<n>` and `-rc.<n>`, lot S-24, whole, compressed or in parts, its `SHA256SUMS`
   checked with its signature by the project key; `distro/tests/upgrade/previous.sh`), installed
   the same way. Without a preview yet, the new system of step 1 itself. A network key (ADR 0055)
   names in its notes the release of the packages it installs: `previous.sh` writes it beside the
   key (`packages`: `tag=`, `arch_snapshot=`). `prepare.sh <previous iso>` then downloads that
   release (kept for ever by `publish.sh`), signs it again with the throwaway key of step 3, and
   lays it out on a drive of its own, `previous-drive.img`, with Arch's packages of the disk's
   list (read from that release's installer) at that date, downloaded from the archive into a
   cache thrown away afterwards; the preview's key installs from it, as a user's key did from
   GitHub on the day of the preview, its installer brought up to date first (lot S-24c). Beta 1's
   key carries its system and needs none.
3. **The update**: `distro/tests/upgrade/prepare.sh` (Arch container) puts this run's repository
   on a drive, signed again by a throwaway key and laid out as GitHub serves a release, behind an
   index of that key. The system boots with that drive and `guest-upgrade.sh`, which trusts the
   key and runs the real `sherlockos-update run --now` against that index (Arch's packages come
   from the archive, at this run's date): packages, migrations. Its writes are kept
   (`BOOT_PERSIST`), and synced to the disk before the bench restarts the machine (lot Q-153: the
   boot menu a migration writes on the EFI partition was lost otherwise).
4. **The restart**, through the system's own boot menu, to its boot marker, then its state.
5. **The comparison**: the lines of both states must be the same, but for the patterns of
   `distro/tests/upgrade/expected-differences`: the packages and their versions, the units
   enabled and active, the subvolumes and the default one, `fstab` (UUIDs left out), the kernel's
   command line, the initramfs's `HOOKS`, `os-release`, the last migration applied, the files of
   the EFI partition, whether GRUB's modules there are those of the `grub` installed, and its
   menu. A difference fails the job, and `publish` with it. The differences, the states and the
   serial logs are in the `upgrade` artifact.

The preview's own boot marker runs the scripts: a preview older than this test cannot be the
system under test. Before the first beta, nothing is promised (ADR 0052).

## Moving Arch's date

Arch's packages come from the Arch Linux Archive at the date of `distro/arch/snapshot`, the one
the CI tested (ADR 0045). The workflow `Arch snapshot` (`.github/workflows/arch-snapshot.yml`),
every Monday and by hand, runs `distro/update/advance-arch-snapshot.sh`: yesterday's date, if
the archive holds the databases of `core`, `extra` and `multilib` for it, written in place of
the old one. It pushes the branch `auto/arch-snapshot`, opens (or updates) its pull request, and
starts `CI Rust`, `CI boot` and `CI distro` on it: a pull request opened with the CI's token
starts no workflow by itself. The pull request is merged only when they are green; the next
release then carries the new date, and machines follow.

The author allows it once: Settings, Actions, General, « Allow GitHub Actions to create and
approve pull requests ».

The workflow `Arch watch`, on Mondays after it, says what that date lacks: the advisories of
Arch's security tracker fixed since, and our packages gone or moved, in one issue (`docs/ci.md`,
« The watch over Arch », lot Q-06).

## Going back

Each update leaves a pair of snapshots, « Avant la mise à jour du JJ/MM/AAAA » and « Après la
mise à jour » (`snapper list`). When the system no longer starts, or works worse:

1. at the start, in the boot menu of GRUB, open the snapshots' submenu of grub-btrfs and choose
   « Avant la mise à jour du … » (its number is in the notification and in the state);
2. the system starts from that snapshot, read-only with a writable layer in memory (ADR 0042):
   check that it works; nothing is changed on the disk yet;
3. to stay on it: `sudo snapper rollback <number>`, then restart normally. The update can be
   tried again later, or held by setting the mode to `never` until a fixed release.

Step 3 depends on how the installer (S-21) lays out the subvolumes: `snapper rollback` needs
the root mounted from the default subvolume of btrfs rather than `subvol=@` written in `fstab`
and on the kernel's command line. To check with S-11 and S-21.

## State

`/var/lib/sherlockos-update/state`, for Control Room, one `key=value` per line:

| Key | Value |
| --- | --- |
| `checked` | When the state was last written, UTC |
| `result` | `no-release`, `up-to-date`, `available`, `held`, `ready`, `waiting`, `installed`, `problems`, `rolled-back`, `error` |
| `available` | Packages to update |
| `installed` | Packages installed by the last update |
| `restart` | `yes` when the last update needs a restart |
| `boot` | The boot (`/proc/sys/kernel/random/boot_id`) the restart was asked from, written with `restart`: once the machine has restarted, Control Room no longer asks for it |
| `snapshot` | The number of the snapshot taken before the last update |
| `reason` | Why it is held, waiting or failed, or the problems after, when there are |
| `security` | Advisories of Arch's security tracker the plan fixes, listed in `security` beside the state |
| `firmware` | Devices with a new firmware, said by fwupd, listed in `firmware` beside the state |
| `pacnew` | The configuration files left with a `.pacnew` by the last update, listed in `pacnew` beside the state |
| `flatpak` | `updated` or `failed`: the Flatpak applications, after the last run that installed |

## Progress

While it runs, `sherlockos-update` writes `/var/lib/sherlockos-update/progress`, replaced as a
whole at each step: `pid=` (its process) and `step=`, one of `check`, `download`, `snapshot`,
`install`, `migrations`, `checks`, `applications`, in that order. The file is removed when the
process ends; a check refused because another run holds the lock leaves that run's. Control Room
shows it while `/proc/<pid>` exists: a run killed, or a machine stopped, leaves a file that
shows nothing.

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
container: logind's inhibitors (no logind there). `test-package.sh` builds and installs the
package: its files, the timer enabled, the settings kept on upgrade and valid, the units checked
by `systemd-analyze verify`; and the notifier with `notify-send` stood in for: texts, singular
and plural, « Redémarrer » restarts, « Installer » starts the run asked, the snapshot named,
arguments that are not numbers not shown. `test-run.sh` also checks who is told what, and that
« en attente » is said once. `test-check.sh` also checks Arch's mirrorlist at the index's date, both behind one link,
an index with a malformed date ignored, the folders of older indexes removed.
`test-check-migrations.sh`, in a throwaway git repository: the check of the workflow Migrations
(ADR 0052, `docs/installer.md`), a change the installation writes refused alone, let through with a
migration or a reason, the migrations added well numbered and executable.
`test-run.sh` also runs migrations after the packages: one that fails, the system sent back to
the snapshot before with its state, the user asked to restart, the release not tried again by the
timer; then, at the next release, the migration left applied between two snapshots.
`test-settings.sh`, on any machine: `sherlockos-update-settings` on a throwaway `update.conf`, each
key in its line, the comments kept, a key added, a value, a key or an address refused leaving the
file as it was, what it writes valid by `sherlockos-update`'s rules; `test-package.sh` checks the
policy installed, well formed, naming that program.
`test-migrate.sh`, on any machine: the order, once each, the journal, a failure that stops the next
ones, a new system marked applied, a file that is not a migration, two of one number.
`test-run.sh` also asks a stand-in of `fwupdmgr`: no new firmware, then one, counted, named and
told once, and never installed (no `update` nor `install` asked of it).
`test-pacnew.sh`, on any machine with diff3, with pacman and bsdtar stood in for: a `.pacnew` the
same as its file removed, a file of ours not changed here replaced, changed on other lines merged,
the same line changed left, another package's file left, the file of before kept; `test-run.sh`
checks that the update counts and lists what is left, and tells the user once.
`test-run.sh` also updates Flatpak's applications with `flatpak` stood in for: the system's,
those of a user as that user, none for a user without; a failure said in the state, the system's
result kept; nothing on battery, in mode `notify` without the user, or before the time.
`test-check.sh` also checks that a system that read no index yet stops at status 30, the packages
of `[sherlockos]` listed, and, against a fake tracker, that only the advisory the update fixes is
listed (not one it does not fix yet, one of a package it does not touch, one that does not affect
Arch, one not fixed).
`test-advance.sh` moves the date against a fake archive by `file://`: only the date line changes,
nothing for the same or an older day, refused when the archive lacks a repository's database.
`test-run.sh` also checks that a restart asked names the boot it is asked from, that the progress
says the snapshot and the checks by the run's own process, and is gone after; `test-package.sh`
that systemd accepts `sherlockos-update-check.service`.

