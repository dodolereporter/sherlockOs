# ADR 0055: Two install keys per release, which only install: a network one, and an offline one that carries the system once

- Status: proposed
- Date: 2026-11-30
- Lot: S-21 and S-24 (decisions of the author, 2026-11-30: two ISOs per version, the network one
  put forward; no live session, the key only installs; one kernel on both keys; NVIDIA carried as
  packages only; the names of the files)

## Context

The key of `v2027.0.0-beta.1` is 4,810,993,664 bytes, published in three parts
(`.iso.part01` to `.part03`): GitHub refuses a release file of 2 GiB or more, and `zstd -19` was
not enough (`docs/releases.md`). Since J-10 the key also carries NVIDIA's driver for its own
session, and the ISO of the CI is 5,241,884,672 bytes (4.88 GiB).

The author decided, on 30 November 2026:

1. each version has two ISOs: a **network** key, **one file under 2 GiB**, put forward; and a
   **complete, offline** key without the system twice, under 2 GiB, cut in parts on GitHub only
   if it cannot be helped (no hosting elsewhere);
2. **no live session**: the key only installs. It starts straight into the installer, full screen,
   in our compositor in a kiosk mode (as its `--greeter` mode), with the installer's window alone:
   no desktop and no applications on the key.

### What weighs what today

Read from the job `image` of CI distro (run 46451315204 on `main`, before J-10, and run
46452975015 of J-10), and from Arch's databases at the date of `distro/arch/snapshot`
(2026/11/27) for the packages of the disk:

| Item | Size | How it is known |
| --- | --- | --- |
| The ISO | 4,588 MiB; 4,999 MiB with NVIDIA | `ls -l` of the job |
| Its squashfs (`airootfs.sfs`, zstd, 1 MiB blocks) | 4,282 MiB; 4,693 MiB with NVIDIA | mksquashfs's summary |
| The rest of the ISO: both kernels, archiso's initramfs, the boot loader | 306 MiB | ISO minus squashfs |
| The installer's `system.img` inside the squashfs | 9,861 MiB of partition, sparse; 2,758 MiB of blocks in the disk image (btrfs, zstd:3) | `build.sh`'s message, `ls -s` of the disk |
| Its share of the squashfs | about 2.4 to 2.7 GiB | squashfs minus the live system, below |
| The live system in the squashfs | about 1.6 to 1.8 GiB; 2.0 to 2.2 GiB with NVIDIA | 4,232 MiB, then 5,264 MiB uncompressed (mksquashfs's total minus `system.img`); the packages' own compression times 1.0 to 1.15, the ratio NVIDIA's packages showed (356 MiB of packages, 411 MiB more squashfs) |
| The disk's packages | 578; 1,617 MiB downloaded, 4,226 MiB installed | pacstrap's totals |
| Of which Arch's | 559; 1,282 MiB, 3,681 MiB | Arch's databases |
| Of which ours | 19; about 335 MiB, of which `sherlockos-wallpapers` 192, `sherlockos-shell` 64, `sherlockos-themes` 49 | the release of the repository |
| Kernels' modules (`linux` 151, `linux-lts` 156) | 307 MiB, already compressed | Arch's databases |
| Firmware (`linux-firmware-*`, `sof-firmware`, microcode: 13 packages) | 309 MiB, already compressed | Arch's databases |
| Firefox | 88 MiB (307 installed) | Arch's databases |
| LLVM, Mesa, Vulkan drivers | 67 MiB (295 installed) | Arch's databases |
| NVIDIA on the key (`nvidia-utils`, `nvidia-open`, `nvidia-open-lts`) | 356 MiB (1,031 installed); not on the disk: an installed system gets it on an NVIDIA machine only | Arch's databases, the J-10 run |
| Each generic initramfs of the disk | about 110 MiB (`initramfs-linux-lts.img`: 115,633,142 bytes) | `ls` of the job |

So the system is carried twice: the live desktop (2.0 to 2.2 GiB) and the installer's image (2.4
to 2.7 GiB, worse compressed than the live one, btrfs's zstd:3 working by 128 KiB extents).
Modules and firmware, a third of each copy, are compressed already and gain nothing from any
compressor.

### The options for the offline key

| | Key | Estimated size, without NVIDIA's packages |
| --- | --- | --- |
| A | Today: live desktop, and the btrfs image inside it | 4.9 GiB, 3 parts |
| B | A minimal environment with the installer, and the system as a payload (`system.sfs`) | 2.4 to 2.75 GiB: kernel, firmware, Mesa and the base are in both |
| C | **The key boots on `system.sfs` itself, in kiosk mode**: nothing of the desktop starts, the installer copies the tree it runs from | 1.8 to 1.95 GiB |

The estimates count the modules and the firmware (616 MiB of packages, compressed already) at their
size, and the rest of the packages times 1.0 to 1.15 in squashfs.

B duplicates exactly what weighs most and compresses least (a kernel's modules and the firmware,
0.45 GiB), and does not fit. C keeps one copy: the files of the desktop are on the key because
they are what is installed, never because the key runs them.

## Decision

**Each release publishes two keys built from the same commit and tested by the same run. Both
start into the installer alone, in kiosk mode. The network key (one file, put forward) holds a
minimal environment and installs from our signed repository; the offline key boots on the very
system it installs, carried once.**

### What both keys share: the installer in kiosk mode

- **The kiosk.** The compositor gets a `--kiosk -- <program>` mode, as `--greeter`: one program
  full screen, no shortcut of the desktop, the volume and brightness keys kept, the screen's
  picture of the lock behind. A unit of the key (`sherlockos-installer-kiosk.service`, in place of
  `display-manager.service`) starts it on console 1 with `sherlockos-installer` and starts it
  again if it fails. No greetd, no login screen, no session of the desktop.
- **The `live` account becomes a technical account.** Same name (the window, the unit and the
  polkit rule of ADR 0048 already know it), no password, `nologin` as shell, **no longer in
  `wheel`**, and `/etc/sudoers.d/49-sherlockos-live` and the rule that let it administer
  everything (`49-sherlockos-live.rules`) are removed. polkit lets it, and nothing else:
  `pkexec sherlockos-install`, NetworkManager's Wi-Fi, powering off and restarting. root keeps no
  password on the key, as on Arch's, on the text consoles only, for help.
- **One key layer.** The kiosk's unit, the account, the installer's package and its rules,
  archiso's settings, the journal in memory: a small layer (under 0.05 GiB) laid over the root of
  each key, mounted by our initramfs hook (archiso's own mounts one image only).
- **One kernel.** Both keys boot `linux` only: the « Démarrage de secours » entry of the key
  (ADR 0042) goes; the installed system keeps `linux` and `linux-lts`.
- **Firmware and Wi-Fi.** The key keeps the firmware of `sherlockos-hardware` for graphics, Wi-Fi
  and wired cards (all `linux-firmware-*` it lists today), without its services (sound,
  Bluetooth, power profiles, fwupd). The page « Réseau » lists the Wi-Fi networks and connects
  through NetworkManager (still to do: today it says to plug a cable).
- **NVIDIA.** The key never loads NVIDIA's driver: on a machine whose only card is NVIDIA's, the
  installer's window runs on the firmware's framebuffer (simpledrm) with Mesa's software
  rendering, to try on such a machine. NVIDIA's packages are installed into the target when the
  card is there (`sherlockos-hardware-packages`): the network key downloads them with the system,
  the offline key carries them as files (below).

### The network key (`sherlockos-<version>-x86_64-net.iso`)

- **Its packages** (`distro/image/profile/packages.x86_64`): `base`, `linux`, `mkinitcpio`,
  `mkinitcpio-archiso`, the firmware above, NetworkManager, what the engine runs (`btrfs-progs`,
  `dosfstools`, `ntfs-3g`, `cryptsetup`, `grub`, `efibootmgr`, `os-prober`,
  `arch-install-scripts`), Mesa, the fonts, `sherlockos-compositor`, `sherlockos-installer`,
  the mascot, one picture of the lock, `sherlockos-keyring`. **Removed from today's list**:
  `sherlockos-desktop` (shell, Control Room, Evidence, the portal, `sherlockd`, themes,
  wallpapers, Firefox, kitty, Qt, GTK, PipeWire, Docker), `sherlockos-greeter` and greetd,
  `linux-lts`, `nvidia-open`, `nvidia-open-lts`, `nvidia-utils`, the services of
  `sherlockos-hardware`.
- **Estimate: 0.85 to 1.0 GiB, one file.** Boot files of one kernel, about 0.15 GiB (half of
  today's 306 MiB); in squashfs, the kernel's modules and the firmware at their size (151 and
  about 290 MiB), and the rest, about 260 to 350 MiB as Arch compresses it (LLVM and Mesa 67, the
  base and the engine's tools 150 to 200, fonts and ours 40 to 80), times 1.0 to 1.15. NVIDIA's
  packages are not on it: it downloads them. The build refuses a key of 2 GiB or more.
- **What it installs.** The engine (ADR 0048) partitions as today, then reads the signed index of
  the repository (ADR 0045) as `sherlockos-update check` reads it, and installs with `pacstrap`
  **the list of the disk** (`distro/disk/packages.x86_64`), from the release the index names and
  Arch's archive at the index's date: the newest published release, which the CI built, booted,
  installed and upgraded before `publish`. About 1.6 GiB is downloaded (1,617 MiB of packages,
  356 more on an NVIDIA card). Without a network, the key says so and names the offline key.
- **One recipe for both.** What `distro/disk/build.sh` does after `pacstrap` (the shared files,
  `pacman.conf` and the mirrorlists, snapper, grub-btrfs, root locked, locales, the units) moves
  into one script, run by `build.sh` on the CI's disk and by the engine on the user's: the system
  installed from the network is made by the code that made the tested disk. What can be a
  package's file moves into one first (ADR 0052), so that the network key brings the newest.
- **Migrations.** The network key may be older than the release it installs: its script knows
  the migrations up to its own number, the packages may bring newer ones. The engine marks applied
  only those up to the key's number (`sherlockos-migrate baseline --through NNNN`, to add), then
  runs the others, as an update would.

### The offline key (`sherlockos-<version>-x86_64-offline.iso`)

- **One copy of the system.** `distro/disk/build.sh` also writes the tree of its `@`, before the
  subvolumes are split, as a squashfs (`system.sfs`, zstd, 1 MiB blocks), without the two generic
  initramfs, which the engine builds again anyway (step `initramfs`). The key boots on it, the key
  layer over it, a writable layer in memory over both; its kiosk unit replaces greetd, so nothing
  of the desktop starts. Its package list is the disk's, plus the installer: nothing is removed,
  nothing more is started.
- **The installer copies, it no longer writes an image.** Step `write-system` makes btrfs on the
  partition with the options and subvolumes of `build.sh` and copies the tree of `system.sfs`
  into it, the key's layer left out; the progress is the bytes copied. btrfs is new, so `identity`
  no longer changes a UUID. Everything after is as today. This amends ADR 0048 (the payload).
- **NVIDIA, as packages only.** `nvidia-open`, `nvidia-open-lts` and `nvidia-utils`, signed, in a
  folder of the key layer: the engine installs them into the target on an NVIDIA machine
  (`pacman -U`, offline). The key itself never installs nor loads them.
- **Estimate: 2.1 to 2.3 GiB, so not under 2 GiB as estimated.** Boot files of one kernel 0.15
  GiB; `system.sfs` 1.58 to 1.73 GiB (modules and firmware 616 MiB at their size, the other 1,001
  MiB of packages times 1.0 to 1.15; the generic initramfs left out); the key layer under 0.05
  GiB; NVIDIA's packages 0.35 GiB. Without them it would be 1.8 to 1.95 GiB, still not clearly
  under. What the first build measures, and what may bring it under 2 GiB: `system.sfs` in xz
  with its x86 filter rather than zstd (on the 1 GiB that is not compressed already); archiso's
  initramfs reduced to what the key needs (today's boot files are not split by item); the system's
  own weight, of which the wallpapers are 192 MiB (a choice of the system, not of the key). If it
  stays over, the offline key is published in two parts, as `release.sh` does today, and the run
  says so.

### Releases and the CI

- **Release.** `release.sh` publishes both ISOs and one `SHA256SUMS` covering both; it refuses a
  network key of 2 GiB or more (it is never cut), and cuts the offline one only when it must. The notes put the network key first, then say
  when to take the other: no network, or a Wi-Fi card the key cannot drive. The compressed
  `.iso.zst` path goes: a squashfs ISO does not compress.
- **Build.** The network key needs only the repository: its own job, beside the disk's, so that
  the wall time of CI distro does not grow. The offline key is built from `system.sfs`, no longer
  from a sparse image of 10 GB. Two artifacts, `sherlockos-image` (offline) and
  `sherlockos-image-net`, about 3 to 3.5 GB per run instead of 5.2.
- **What stays tested.**
  - Both keys boot in the bench; their boot marker writes `BOOT-OK` when the kiosk runs the
    installer's window (no longer the login screen), `live` is not in `wheel`, the language, the
    keyboard and NetworkManager are as today; the screenshot shows the window.
  - The job `install` keeps its three installs (erase, beside Windows, encrypted) from the offline
    key, through the plan in fw_cfg and `sherlockos-install-auto.service`, as today.
  - A new job installs from the network key with `erase.json`, the run's repository and Arch's
    packages of the runner's cache served on a drive behind an index signed by a throwaway key (as
    the upgrade test's `prepare.sh` does): no test downloads from GitHub or Arch. The state of that
    system (`guest-state.sh`) must be the state of the one installed offline, but for
    `expected-differences`: the proof that the two keys install the same system.
  - The upgrade test keeps installing the previous preview from its offline key; `previous.sh`
    takes `…-offline.iso` only, and still reads the three parts of beta 1's `…-x86_64.iso`.
  - The window's own tests (`cargo test -p installer`) are unchanged. Nothing is lost: the key's
    desktop session, which the bench checked, no longer exists.

## Consequences

- The download put forward goes from three parts of 4.5 GiB to one file of about 1 GiB. The
  offline key goes to about 2.1 to 2.3 GiB: one file only if the first build, or the levers above,
  bring it under 2 GiB.
- Nobody tries the desktop from the key any more: the key's first screen is the installer's.
- The network key installs the newest tested release: a system up to date from its first start.
  The offline key installs what its own run tested.
- The key is safer: its account administers nothing but the install.
- Work, in this order: the kiosk mode and its unit, the `live` account narrowed; the shared recipe
  out of `build.sh`; `system.sfs`, the key layer and our initramfs hook; `write-system` as a copy;
  the network key's profile and the engine's network steps (index, `pacstrap`,
  `baseline --through`); the Wi-Fi page; `release.sh`, `previous.sh` and the jobs.
- The pull requests that change the engine's steps say `no-migration`: installed systems are not
  changed, and every installed system keeps updating as before. Beta 1's systems are not concerned.
- The network install depends on GitHub and on Arch's archive answering at install time, as the
  updates already do. Its speed is not measured.
- CI distro does more work (one key more, one install more, about 20 to 30 minutes of runner,
  estimated), in parallel jobs.

## What would make us reconsider

- The first builds: an offline key well over 2 GiB even with xz, which would ask whether NVIDIA's
  packages belong on it (0.35 GiB) or come once online through lot S-23b's notification.
- The installer's window not usable on simpledrm on an NVIDIA-only machine: the key would load
  NVIDIA's driver (0.4 GiB more on the network key; on the offline one, installed at start from
  the packages it carries).
- A machine whose `linux` fails where `linux-lts` works: the key's fallback entry would come back
  (0.15 GiB of boot files, and the lts modules on the network key).
- An install from the network that fails often on real machines (Wi-Fi, the archive's speed): the
  offline key would be put forward again.
