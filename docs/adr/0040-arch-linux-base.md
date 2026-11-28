# ADR 0040: The base is Arch Linux, our packages in a signed pacman repository, the image built with archiso

- Status: accepted (2026-11-28); its open points on the kernel, the boot loader and the network are decided
  by ADR 0042 and ADR 0043 (2026-11-28)
- Date: 2026-11-28
- Lot: Q-34

## Context

The plan built the base from source, without deriving from an existing distribution (ADR 0002):
a toolchain, then every package of the system rebuilt from our own recipes, inspired by Arch
Linux's (lots S-10 to S-16). J5 never really started: S-10 is paused. The part of the plan that
was never weighed is the upkeep. Steam, Proton, Mesa, the NVIDIA driver and the 32-bit libraries
alone pull in well over a thousand packages, whose security updates one author would have to
follow and rebuild every week (lot Q-06). Meanwhile the desktop (J1 to J4) runs on the author's
Debian and needs a base it can ship on.

Arch Linux already is what ADR 0002 asked for: glibc, systemd, pacman and makepkg, recipes that
are short and readable, current versions of Mesa, the kernel and the NVIDIA driver, a
`[multilib]` repository for Steam, and archiso, the tool that builds Arch's own install image.
On 27 November 2026 the author decided to move the base to Arch Linux. This ADR writes the
decision down and says what it replaces.

## Decision

**Arch's packages as they are.** The system is made of the packages of Arch Linux's official
repositories (`core`, `extra`, then `multilib`), taken without being rebuilt. SherlockOS is a
distribution based on Arch Linux; it is not called Arch Linux, and its name stays SherlockOS
(ADR 0022).

**Our packages in our own repository, on top of Arch's.** Our programs (compositor, shell,
Evidence, Control Room, `sherlockd`, the portal, the themes) are built from this repository by
our own recipes (`PKGBUILD`) under `distro/packages/`, in the CI, in an `archlinux` container.
They form the pacman repository `[sherlockos]`, listed before `[core]` and `[extra]` in
`pacman.conf`, so that a package of ours wins over one of the same name. An Arch package is only
rebuilt by us when we must change it (a patch, a build option), and the reason is written in its
recipe.

**A signed repository.** The packages and the database of `[sherlockos]` are signed with the
project's key, whose secret part lives in the secrets of the GitHub repository and nowhere in the
repository itself. A repository built without the key (a pull request, a fork, before the key
exists) is unsigned and marked as a development build: it is never published as the release
repository.

**The image built with archiso.** The image is built by `mkarchiso` from a profile of our own
under `distro/image/`, in the CI, in a privileged `archlinux` container, then started in the
QEMU boot bench of lot Q-04, which waits for the `BOOT-OK` line on the serial port. The first
image is the install key (an ISO that is also a disk image); the image of an installed disk
comes with the installer (S-15, S-21).

**Versions pinned by date.** Every build reads the Arch Linux Archive at a fixed date
(`https://archive.archlinux.org/repos/<year>/<month>/<day>/`), written in one file of the
repository, and the `archlinux` container image is pinned by its digest, as the Debian build
container reads a frozen `snapshot.debian.org`. The same commit installs the same packages.
Moving the date forward is a pull request like any other: the CI rebuilds the packages and the
image and boots it. An installed system takes the update with `pacman -Syu`.

## What it replaces

**ADR 0002 (amended).** glibc, systemd, pacman and makepkg stay. "Built from source, without
deriving from an existing distribution" and "recipes inspired by Arch's, without copying them
blindly" are replaced by this ADR: Arch's packages are used as they are, and our recipes only
cover our own programs and the few Arch packages we must change. Its consequence "the package
repository must be signed and maintained (S-12, Q-06)" now covers `[sherlockos]` only; Q-06
watches Arch's security advisories and moves the pinned date.

**ADR 0013 (amended).** "Packaged" now means taken from Arch's repositories: the code editor
and the browser are Arch packages, installed by the image or the installer, not recipes of ours.
The terminal's emulation engine is still a library taken from an existing project (L-15).

**The S track of the plan.** `ROADMAP.md` carries the new content of the lots. S-10 shrinks to
the package list of the image profile. S-12 becomes our repository. S-15 becomes the archiso
profile. S-16 enables Arch's `[multilib]`. J-10 takes Arch's `nvidia-open` package, its version
pinned by the date (ADR 0006 still applies: open modules, a pinned version, the one-hour test of
J-11 before moving it).

**The Debian build container (Q-03) stays** for what it does today: the QEMU bench, OVMF and the
witness image. Packages and images are built in the `archlinux` container.

## Left open, decided by later lots

- **The kernel** (S-11): Arch's `linux` package, `linux-lts`, or a kernel of our own
  configuration built as a package of `[sherlockos]`. The first image takes Arch's `linux`.
- **The boot loader of an installed system** (S-11, S-19): GRUB, as the plan says for its themed
  menu, or systemd-boot, which archiso already uses to start the UEFI install key.
- **The network service** (S-13, by its own ADR). Until then the image brings up wired network
  with `systemd-networkd`, which is part of `systemd`, and nothing more.
- **Where the repository is published** (GitHub Pages, the assets of a GitHub release, or a
  server), and so the `Server` line of `[sherlockos]` in the `pacman.conf` of an installed
  system.
- **The key**: who creates it, where its primary part is kept, and how its public part reaches
  installed systems (a `sherlockos-keyring` package, as Arch does with `archlinux-keyring`).

## Consequences

- Mesa, PipeWire, Steam, the NVIDIA driver and the 32-bit libraries come ready from Arch: J6 and
  J7 shrink to choosing, configuring and testing them.
- Arch is a rolling release. The pinned date must move often, at least weekly with Q-06, and
  each move goes through the CI (packages, image, boot). An image left on an old date falls
  behind on security.
- The builds depend on `archive.archlinux.org` and on Docker Hub's `archlinux` image. If the
  archive is unreachable, the CI cannot build an image.
- What was written for Debian has to follow, lot by lot: the install scripts print
  `apt install` commands; the session script looks for the polkit agent under
  `/usr/lib/x86_64-linux-gnu`; the packages server of Sherlock (A-15) plans and applies with APT
  and must move to pacman; greetd's user is `_greetd` on Debian and `greeter` on Arch (ADR 0026).
- Arch's packaging rules forbid `/usr/local`: our packages install the session's programs in
  `/usr/lib/sherlockos` and their data in `/usr/share/sherlockos`. The paths written in the code
  (`/usr/local/libexec/sherlockos` in the greeter and in the compositor's tests) are moved by
  S-17, the lot of the desktop on our base.
- The CI gains a heavy job (a release build of the workspace, then an image), run only when the
  `distro/` folder or its workflow changes, on `main`, and by hand (ADR 0003).

## What would make us reconsider

- An Arch package we need diverges from what SherlockOS needs so often that we rebuild a large
  part of the system again: then the old plan's cost comes back, and the question of the base is
  open again.
- The Arch Linux Archive stops keeping dated snapshots, or its availability breaks the CI too
  often: then a mirror of our own at a fixed date.
- Arch changes its policy on derived distributions or on the use of its name.

## Amendment (2026-11-28): the open points decided by the author

- **The kernel and the boot loader**: ADR 0042. Arch's `linux`, `linux-lts` as the fallback,
  both carried by `[sherlockos]` with NVIDIA modules built and tested by our CI; GRUB on btrfs
  with snapper and grub-btrfs for an installed system.
- **The network service**: ADR 0043, NetworkManager.
- **Where the repository is published, the key, the keyring package**: the lot of the automatic
  updates (publication on the author's server). It keeps the names this ADR and `docs/packages.md`
  use: the repository `[sherlockos]`, the group `sherlockos`, the package names.
