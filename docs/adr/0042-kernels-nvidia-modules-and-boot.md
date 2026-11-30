# ADR 0042: Two kernels, NVIDIA modules built and tested by our CI, GRUB on btrfs with snapshots

- Status: accepted (2026-11-28)
- Date: 2026-11-28
- Lot: S-11 (decisions of the author, 2026-11-28)

## Context

ADR 0040 moved the base to Arch Linux and left the kernel and the boot loader of an installed
system open. The reference laptop renders games on an RTX 3060 (ADR 0006): an update that brings
a kernel without a working NVIDIA module leaves the author without his card, or without a
desktop. On Arch, the NVIDIA module comes either prebuilt for one kernel (`nvidia-open`,
`nvidia-open-lts`) or built on the machine by DKMS at each kernel update; Arch publishes a new
kernel in `[core]` without knowing whether our image still boots with it. Game mode (J8) also
wants a scheduler made for games, which sched_ext allows without patching the kernel. And an
installed system must be able to go back, after an update that breaks it, without a rescue key.

On 28 November 2026 the author decided the points below.

## Decision

**Two kernels.** Arch's `linux` is the kernel of SherlockOS; Arch's `linux-lts` is the fallback.
Both get the same NVIDIA driver. The boot menu shows two entries, « SherlockOS » (`linux`, the
default) and « Démarrage de secours » (`linux-lts`). Both are at least 6.12, for sched_ext (on
the date of 2026-11-27: `linux` 7.3.6, `linux-lts` 6.18.65).

**No DKMS: the NVIDIA modules are built by our CI.** For each of the two kernels, our CI builds
`nvidia-open` (the open kernel modules, ADR 0006) against that kernel's headers, then boots the
image with each kernel in the QEMU bench of Q-04. The kernel and its modules are published in
`[sherlockos]` only if that test passes: the boot reaches `BOOT-OK`, and the module loads
without a version or symbol error (in QEMU, without an NVIDIA card, `modprobe nvidia` is
expected to stop at "no NVIDIA device": the module was accepted by the kernel; a mismatch shows
earlier, as `Invalid module format` or `Unknown symbol`). The real load on a card is tried on the
author's laptop (rule 9 of `CONTRIBUTING.md`). A machine never builds a module.

**The kernel set, locked in our repository.** The kernels, their headers, their NVIDIA modules
and NVIDIA's user-space libraries move together, as one set whose versions are written in one
file of the repository:

- `linux`, `linux-headers`, `linux-lts`, `linux-lts-headers`, `nvidia-utils`,
  `lib32-nvidia-utils` (and the other packages built from the same Arch sources as
  `nvidia-utils`) are **Arch's own binary packages, copied unchanged** into `[sherlockos]` at the
  versions of the set, with Arch's signatures beside them. They are not rebuilt: a rebuild of
  two kernels costs hours of CI for an identical result, as long as we change nothing in them.
  If one day we must change the configuration of a kernel, its recipe joins `distro/packages/`
  under the same name.
- `nvidia-open` and `nvidia-open-lts` are **built by our CI**, under Arch's names, each
  depending on the **exact** version of its kernel and of `nvidia-utils`
  (`depends=(linux=7.3.6.arch1-1 nvidia-utils=620.73.04)`).

Arch's kernel never gets ahead, by two locks that do not depend on each other:

1. `[sherlockos]` is listed before `[core]` and `[extra]`: pacman takes a package from the first
   repository that has it, whatever its version in the following ones. While our repository
   carries `linux`, `pacman -Syu` installs ours, even when Arch's is newer.
2. The exact dependency of the modules: a `linux` other than the one of the set (installed by
   hand from `[core]`, or with `pacman -U`) breaks the dependency of `nvidia-open`, and pacman
   refuses the transaction.

The pinned date of the Arch Linux Archive (ADR 0040) and the kernel set move apart: the weekly
move of the date brings everything else, the set moves only when its test passes.

**sched_ext in game mode.** The kernel is the standard one (no patch): sched_ext is part of it
since 6.12. Game mode switches the `scx_lavd` scheduler on when it starts and off when it ends;
the rest of the time the kernel's own scheduler runs. The schedulers come from Arch's
`scx-scheds` package (the loader from `scx-tools`), installed by the image; the way game mode asks
for them (proposed: the `scx_loader` D-Bus service, allowed by a polkit rule to the user of the
active session for `scx_lavd` only) is decided by its lot, in J8.

**Boot of an installed system: GRUB on btrfs, with snapshots.** The root file system is btrfs,
in subvolumes (`@` for `/`, `@home`, `@log`, `@cache`, `@snapshots`), and `/boot` stays inside
`@`, so that a snapshot holds the kernel that goes with its modules. GRUB (`x86_64-efi`) is the
boot loader; the EFI partition only holds GRUB. snapper takes snapshots of `/` (before and after
each pacman transaction, and on a schedule), and grub-btrfs adds them to the boot menu, under the
two entries above, so that a snapshot boots from the menu. A snapshot boots read-only with a
writable layer in memory (grub-btrfs's overlay hook in the initramfs). The install key made with
archiso keeps systemd-boot, archiso's own loader, with the same two kernels.

## Consequences

- J-10 becomes a pipeline of our CI: modules built, tested, then published; DKMS is never
  installed. A new NVIDIA driver also goes through the set.
- A kernel security update reaches users only once its modules pass: a few hours to days late,
  the cost of never losing the card. The test is automatic, so the set can move as often as Arch
  publishes.
- The repository carries copies of Arch's kernel packages (about 250 MB per set with headers):
  the server that publishes it (lot of the updates) must have room for the current set and the
  previous one.
- The image installs `linux`, `linux-lts`, their modules and `nvidia-utils` from our repository.
- Two kernels and their initramfs fill `/boot` twice; in `@`, it is part of the snapshots.
- The installer (S-21) creates the btrfs subvolumes, installs GRUB and enables snapper and
  grub-btrfs. The rollback service of the updates relies on the same snapshots.
- ADR 0006 is amended: the pinned version of the driver is the one of the set.

## What would make us reconsider

- The QEMU test lets through modules that fail on real cards: then the set waits for a test on
  real hardware (a machine in the CI, or the author's) before it is published.
- Arch drops `linux-lts`, or one of the kernels falls under 6.12.
- grub-btrfs stops following GRUB or snapper, or booting a snapshot proves unreliable.
- sched_ext proves worse than the kernel's own scheduler for games, measured by J-17.

## Amendment (lot S-11c, 2026-11-28): rollback through the default subvolume

So that `snapper rollback` works (asked by the lot of the updates), `/` is mounted from btrfs's
**default** subvolume, `@` at install: neither `/etc/fstab` nor the kernel's command line names
it. GRUB's modules and menu move to the EFI partition (`/efi/grub`), where a rollback leaves them;
the menu names the default subvolume's path for the kernels, written by `sherlockos-grub-config`,
which runs again after each rollback. The kernels stay in `/boot` of the subvolume, with their
modules.

## Amendment (lot J-10, 2026-11-30): who gets the modules, who signs the copies

- **The modules only on a machine with an NVIDIA card.** The install key carries both kernels,
  both modules and `nvidia-utils`, so that its own session uses an NVIDIA card and so that the CI
  boots each kernel with its module. The disk the installer writes has the kernels of the set
  without their modules: `sherlockos-hardware-packages` proposes `nvidia-open` and
  `nvidia-open-lts` when the machine has an NVIDIA graphics card (lot S-23a), and a machine with
  AMD or Intel graphics alone never gets them. The exact dependency and the hold of
  `sherlockos-update` above apply wherever the modules are installed.
- **Signed by the project's key.** Arch's packages of the set are still copied unchanged, and
  their Arch signature is checked when the CI downloads them; in `[sherlockos]` they are signed by
  the project's key like every other package, since `publish.sh` (ADR 0045) publishes nothing
  signed by another key.
- **The kernel test of the key.** Besides the disk's two boots, the key is booted with `linux`
  through its menu and with `linux-lts` started by QEMU, as the module check needs a system that
  has the modules (`docs/kernels.md`).
