# ADR 0052: What the installation writes outside the packages follows the updates

- Status: proposed
- Date: 2026-11-29
- Lot: S-25 (decision of the author, 2026-11-29: from the first beta, never install again)

## Context

The author decided that, from the first beta of 2027.0.0, a user installed on any preview reaches
the next one, and every one after, by the updates, without ever installing again. Before that
beta, nothing is promised.

pacman updates what packages own. An installation also writes what no package owns: the partition
table and the file systems, the btrfs subvolumes, `/etc/fstab`, the initramfs's hooks, GRUB on the
EFI partition and its menu, files of `/etc` (copied by `distro/disk/build.sh` into the system
image, or written by the installer's engine, ADR 0048), the units it enables, the user's account.
A change of those in the repository reaches new installations only: a system installed before
keeps the old layout forever, and drifts further from what the CI tests with each release.

## Decision

**Everything an installation writes outside a package is either owned by a package, or changed on
installed systems by a migration when it changes.**

- **A package first.** What can be a package's file is moved into one (`sherlockos-boot`,
  `sherlockos-update`, a package of `/etc` defaults): pacman then updates it, and keeps the user's
  changes with `backup=`. A package needed by the image goes in the dependencies of a package of
  ours (`sherlockos-desktop`), not only in `distro/disk/packages.x86_64`, which installed systems
  never read again.
- **Otherwise, a migration.** The pull request that changes such an item adds a numbered migration
  (`distro/update/migrations/NNNN-name`, `sherlockos-migrate`, docs/updates.md) that brings
  installed systems to the same state, idempotent, run after the packages of the update; one that
  fails sends the system back to the snapshot taken before.
- **What cannot change.** The partition table, the file systems' UUIDs, the user's choices
  (language, keyboard, time zone, host name, account) are never rewritten by an update: a migration
  may change their format, never their value. A change that would need a new partitioning is
  refused after the first beta, or comes with its own ADR.
- **The installer writes the final state.** A new system marks every migration it ships as
  applied (`sherlockos-migrate baseline`).
- **The CI checks it.** The workflow Migrations refuses a pull request that changes the installer's
  steps (`desktop/install-engine/src/run.rs`, `steps.rs`), the disk's build, its files or its list
  of packages, or the key's files copied into the disk, unless it adds a migration or says why none
  is needed (`no-migration: <why>` in its text or a commit message). The upgrade test of lot S-25
  then compares a system updated from the last preview with a new installation.

The inventory of what an installation writes today, and the class of each item, is kept in
`docs/installer.md`; every lot that adds an item adds its line.

## Consequences

- Lots that touch the installer or the image (beside Windows, LUKS, the GRUB theme, the splash)
  write a migration, or say why none is needed, from the first beta on.
- Some items move into packages over time, so that pacman, not a migration, carries them.
- Migrations accumulate; they are never removed while a preview they serve may still update.

## What would make us reconsider

- Migrations that cannot be tested well enough, and that break systems: the promise would then
  be limited to the updates the upgrade test covers.
- A change of layout too large for a migration (a new partitioning), wanted before the stable
  release.
