# ADR 0048: The installer's engine writes the tested system image, from a plan, as root

- Status: proposed
- Date: 2026-11-28
- Lot: S-21 (the installer, moved forward at the author's request)

## Context

The installer (S-21) must put SherlockOS on a disk: erase it, or share it with Windows or another
system, with LUKS as an option. It has a window (iced, `desktop/installer`) that runs in the key's
session as the `live` user, and it must also run with no window, so that the CI installs in QEMU
and the author can script an install. Writing a disk needs root. `distro/disk/build.sh` (lot S-11)
already builds and tests, in the CI, the disk of an installed system: GPT, EFI, btrfs in
subvolumes, both kernels, GRUB, snapper (`docs/disk.md`).

Three ways to make the installed system:

1. **pacstrap from the network**, as Arch's own install: needs a network and our repository
   published (S-12b), and builds on each machine a system the CI never booted.
2. **Copy the key's own root** (as Calamares does on Arch-based systems): no extra space on the
   key, but the key's system differs from the disk's (archiso's initramfs and hooks, the live
   account, no kernel in `/boot`), and the copy must be undone by a second set of rules beside
   `build.sh`.
3. **Write the disk's btrfs file system that `build.sh` made**, carried by the key, then give it
   its own identity.

## Decision

**The engine writes the system image of `distro/disk/build.sh` (way 3), as the steps of a
declarative plan, in a separate program run as root.**

- **The payload.** `distro/image/build.sh` takes the « SherlockOS » partition of
  `distro/output/disk/sherlockos.img` and puts it in the key as
  `/usr/share/sherlockos/installer/system.img`. The system installed is the one the CI booted, at
  the same package versions as the key. Nothing of `build.sh` is copied.
- **The plan.** A JSON file, version 1: the target disk and its layout, language, keyboard, time
  zone, host name, the account with its password already hashed (crypt(5)). Unknown fields are
  refused; every name is checked before anything is written. `sherlockos-install check` gives the
  list of steps and marks the destructive ones: the window's summary lists them, and nothing is
  written before its « Installer » button.
- **The steps.** For an erased disk: a new GPT table (EFI 512 MiB, then SherlockOS), FAT32, the
  image written on its partition, a new btrfs UUID (`btrfstune -U`), the file system grown to the
  partition, the subvolumes mounted as the image's own fstab lists them, the new UUIDs written in
  fstab and GRUB's menu, language, keyboard, time zone, host name, a new machine id, the user's
  account in `wheel` and root locked, pacman's keyring made on the machine, the initramfs rebuilt,
  `grub-install` (the firmware's entry and the fallback path).
- **The program.** `sherlockos-install` (`desktop/install-engine`), in the package
  `sherlockos-installer`, on the key only. It writes one JSON event per line on its standard
  output (step, progress, done, failed) and every command with its output in
  `/var/log/sherlockos-install.log`, copied into the installed system.
- **The privileges.** The window stays unprivileged and starts the engine with `pkexec`, the plan
  on the engine's standard input. A polkit rule of the key only lets `live` do it without a
  password (with the window's lot). The engine trusts nothing of the window: it checks the plan
  itself.
- **The bench.** In a virtual machine given a plan through QEMU's fw_cfg, a unit of the package
  runs the plan and writes `INSTALL-OK`; the CI then boots the installed disk to its `BOOT-OK`.

The other layouts (beside Windows with NTFS shrunk, in free space) and LUKS come as new kinds of
`layout` and a new step each, with their own ADR for shrinking NTFS.

## Consequences

- The key holds the system twice: its own squashfs, and the image (about 1.5 GB used, the rest
  sparse). The `image` job of the CI builds the disk before the key.
- An install is quick and the same on every machine: one large write, then small changes. Its
  progress is real (bytes written).
- What `build.sh` leaves for the bench must be undone by the engine: root without a password
  (locked), the machine id and the UUIDs (new ones).
- The installed system is generic: initramfs without `autodetect`, as on the disk.

## What would change our mind

- A key too large for 8 GB sticks: the image would then be compressed apart, or the system
  copied from the key's own root (way 2).
- Our repository published (S-12b) with a network almost always there: pacstrap would bring the
  latest packages at install time.
