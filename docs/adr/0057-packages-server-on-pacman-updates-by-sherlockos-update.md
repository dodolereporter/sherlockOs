# ADR 0057: The packages server on pacman, the system updated whole by sherlockos-update

- Status: proposed
- Date: 2026-11-30
- Lot: A-15p

## Context

ADR 0038 gave Sherlock's packages server three steps (read, plan, apply as shown, through
polkit) on APT, the package manager of the Debian the desktop was first developed on, and said
that on our base "a pacman module gives the same plan, and the same tools stay". SherlockOS is
now Arch Linux (ADR 0040): APT and dpkg are not there, and the server failed on every call.

Two things of ADR 0038 do not carry over as written. Arch does not support partial upgrades:
updating one package without the rest, or after refreshing the databases without upgrading,
can leave a system whose libraries do not match. And an installed SherlockOS updates itself
only through `sherlockos-update` (lot S-19, `docs/updates.md`): the signed index, the date of
the Arch Linux Archive the CI tested, the kernel guard of ADR 0042, a snapshot before, the
migrations, the checks after. An update made by `pacman -Syu` would skip all of that.

## Decision

**Installing and removing, on pacman.** The plan is the transaction pacman prints without doing
it (`pacman -S --needed --print`, `pacman -R --print`: no right needed, no lock taken), with
`pacman -Qi` for what is installed and `pacman -Si` for the sizes; pacman's `vercmp` tells an
upgrade from a downgrade. It is applied by `pkexec --disable-internal-agent /usr/bin/pacman`
with the same arguments, `--noconfirm`: a conflict to remove is answered no, so the transaction
fails rather than remove what the plan did not show. The databases are never refreshed by the
server: they are those `sherlockos-update` installed with the system, so an installation never
makes a partial upgrade.

**Updating: the whole system, by sherlockos-update.** The updates read are the plan its last
check left (`/var/lib/sherlockos-update/plan` and `state`, readable by every user). A plan of an
update covers the whole system, never chosen packages, and is applied by `pkexec
--disable-internal-agent /usr/lib/sherlockos/sherlockos-update run --now`: the same run as
« Installer maintenant », with its guard, its snapshots and its migrations. An update the
script holds back (a kernel without its NVIDIA modules) is given as data, never applicable.

**What does not change.** The consent model of ADR 0038 stays whole: reads and plans free and
journaled, `appliquer_plan` destructive (the reinforced consent) on the plan's text and
fingerprint, the plan computed again just before and refused if it changed, applied once,
then polkit's password. The tools keep their names; `planifier_mise_a_jour` loses its list of
packages.

**Protected packages.** Arch has no "essential" flag. A plan that removes `base`, a package
`base` depends on, `glibc`, `pacman`, `systemd`, `polkit`, a kernel (`linux`, `linux-lts`),
`grub`, `sherlockos-update` or `sherlockos-keyring` is never applicable. A name pacman would
resolve to other packages (a group, a provider of a virtual name) is refused, as APT's
`Note, selecting` was.

## Consequences

- pacman cannot pin a version on `-S`: what bounds the small race between the second plan and
  the transaction is that only `sherlockos-update` changes the databases, under its own lock.
- `sherlockos-update run --now` follows the signed index again before it installs: if a new
  release was published between the plan and the consent, it installs that one, checked by the
  same guard. The plan shown says how many packages, not which release.
- The sizes of an update are not in the plan of `sherlockos-update`: its text says the count,
  and that a snapshot is taken before.
- The watcher of updates (A-22) reads the same state, as the user, without running anything:
  Arch does not mark security updates apart, so it alerts on updates found and left for the
  user (the result `available` or `ready`), not on security fixes.
- `sherlockd` depends on `pacman` and `polkit`, and suggests `sherlockos-update`.

## What would make us reconsider

- PackageKit or a helper of ours with its own polkit action (ADR 0038's own reasons).
- `sherlockos-update` taking a plan by its fingerprint, so that the update installed is exactly
  the one shown.
- Flatpak applications managed by Sherlock: a lot and an ADR of their own.
