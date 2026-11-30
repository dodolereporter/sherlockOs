# ADR 0055: Two install keys per release, a network one in one file and an offline one that carries the system once

- Status: proposed
- Date: 2026-11-30
- Lot: S-21 and S-24 (decision of the author, 2026-11-30: two ISOs per version, the network one put
  forward)

## Context

The key of `v2027.0.0-beta.1` is 4,810,993,664 bytes, published in three parts
(`.iso.part01` to `.part03`): GitHub refuses a release file of 2 GiB or more, and `zstd -19` was
not enough (`docs/releases.md`). Since J-10 the key carries NVIDIA's driver for its own session,
and the ISO of the CI is 5,241,884,672 bytes (4.88 GiB). A download in three parts that must be put
back together with `cat` is the first thing a new user meets.

The author decided, on 30 November 2026, that each version has two ISOs:

1. a **network** install key, **one file under 2 GiB**, the one the release puts forward;
2. a **complete, offline** key, without the system twice, aiming at under 2 GiB, otherwise cut in
   parts on GitHub (no hosting elsewhere).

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
| Kernels' modules (`linux`, `linux-lts`) | 307 MiB, already compressed | Arch's databases |
| Firmware (`linux-firmware-*`, `sof-firmware`, microcode: 13 packages) | 309 MiB, already compressed | Arch's databases |
| Firefox | 88 MiB (307 installed) | Arch's databases |
| LLVM, Mesa, Vulkan drivers | 67 MiB (295 installed) | Arch's databases |
| NVIDIA on the key (`nvidia-utils`, `nvidia-open`, `nvidia-open-lts`) | 356 MiB (1,031 installed); not on the disk, an installed system gets it on an NVIDIA machine only | Arch's databases, the J-10 run |
| Each generic initramfs of the disk | about 110 MiB (`initramfs-linux-lts.img`: 115,633,142 bytes) | `ls` of the job |

So the system is carried twice: the live system (2.0 to 2.2 GiB) and the installer's image (2.4 to
2.7 GiB, worse compressed than the live one, btrfs's zstd:3 working by 128 KiB extents). Modules
and firmware, a third of each copy, are compressed already and gain nothing from any compressor.

### The options

| | Key | Estimated size | One file |
| --- | --- | --- | --- |
| A | Today: live system, and the btrfs image inside it | 4.9 GiB | No, 3 parts |
| B | Live system, and the system as its own squashfs beside it | 3.7 to 4.2 GiB | No |
| C | **Offline: the key boots on the system the installer writes**, one copy | 2.1 to 2.3 GiB | Not sure, see below |
| D | **Network: a small installing system**, the system from the repository | 1.3 to 1.6 GiB | Yes |
| E | Network: today's whole live desktop, without the image | 2.2 to 2.5 GiB | No |

E is refused: the desktop to try, with both kernels and NVIDIA, does not fit under 2 GiB.

## Decision

**Each release publishes two keys built from the same commit and tested by the same run: a network
key of one file (D), put forward, and an offline key that boots on the very system it installs
(C).**

### The network key (`sherlockos-<version>-x86_64-net.iso`)

- **What it holds.** An installing system, not the desktop to try: `base`, one kernel (`linux`
  and its NVIDIA modules, no `linux-lts`), all the firmware of `sherlockos-hardware` (Wi-Fi and
  graphics), NetworkManager, Mesa, NVIDIA's driver (as the key today, for the window on an NVIDIA
  card), our compositor, login screen and installer, the fonts and one picture of the lock, pacman
  and `sherlockos-keyring`. No Firefox, no applications, no wallpapers.
- **Estimate: 1.3 to 1.6 GiB.** Boot files of one kernel, about 0.15 GiB (half of today's 306
  MiB); packages about 1,150 to 1,250 MiB as Arch compresses them (kernel 151, firmware 309,
  NVIDIA 356, LLVM and Mesa 67, fonts 40, ours 70 to 130, the base about 150 to 200), times 1.0 to
  1.15 in squashfs. Without NVIDIA: 1.0 to 1.2 GiB. The build refuses a key of 2 GiB or more.
- **What it installs.** The engine (ADR 0048) partitions as today, then reads the signed index of
  the repository (ADR 0045) as `sherlockos-update check` reads it, and installs with `pacstrap`
  **the list of the disk** (`distro/disk/packages.x86_64`), from the release the index names and
  Arch's archive at the index's date: the newest published release, which the CI built, booted,
  installed and upgraded before `publish` (ADR 0042). On an NVIDIA card, the packages
  `sherlockos-hardware-packages` proposes come in the same transaction.
- **One recipe for both.** What `distro/disk/build.sh` does after `pacstrap` (the shared files,
  `pacman.conf` and the mirrorlists, snapper, grub-btrfs, root locked, locales, the units) moves
  into one script, run by `build.sh` on the CI's disk and by the engine on the user's: the system
  installed from the network is made by the code that made the tested disk. What can be a
  package's file moves into one first (ADR 0052), so that the network key brings the newest.
- **Migrations.** The network key may be older than the release it installs: its script knows
  the migrations up to its own number, the packages may bring newer ones. The engine marks applied
  only those up to the key's number (`sherlockos-migrate baseline --through NNNN`, to add), then
  runs the others, as an update would.
- **The network.** The page « Réseau » lists the Wi-Fi networks and connects through
  NetworkManager (still to do: today it says to plug a cable). On this key it cannot be skipped;
  without a network, it names the offline key. About 1.6 GiB is downloaded (1,617 MiB of packages,
  356 more on an NVIDIA card).

### The offline key (`sherlockos-<version>-x86_64.iso`, the name of today)

- **One copy of the system.** `distro/disk/build.sh` also writes the tree of its `@`, before the
  subvolumes are split, as a squashfs (`system.sfs`, zstd, 1 MiB blocks), without the two generic
  initramfs, which the engine builds again anyway (step `initramfs`). The key boots on it:
  `system.sfs`, then a small layer of the key (the `live` account, the installer and its rules,
  archiso's settings, the journal in memory), then a writable layer in memory, mounted by our
  initramfs hook (archiso's own mounts one image only). The desktop the user tries is the system
  the installer writes.
- **The installer copies, it no longer writes an image.** Step `write-system` makes btrfs on the
  partition with the options and subvolumes of `build.sh` and copies the tree of `system.sfs`
  into it, the key's layer left out; the progress is the bytes copied. btrfs is new, so `identity`
  no longer changes a UUID. Everything after is as today. This amends ADR 0048 (the payload).
- **NVIDIA.** The key carries `nvidia-open`, `nvidia-open-lts` and `nvidia-utils` as signed
  packages (0.35 GiB): the engine installs them into the target on an NVIDIA machine
  (`pacman -U`, offline), and on such a machine only, the key installs them at its start into its
  memory layer for its own session (about 1 GiB of memory, a delay at start to measure).
  Installing them both in the key's layer and as packages would cost 0.4 GiB more.
- **Estimate: 2.1 to 2.3 GiB.** Boot files 0.30 GiB (both kernels, the « Démarrage de secours »
  of ADR 0042 kept); `system.sfs` 1.4 to 1.6 GiB (1,617 MiB of packages times 1.0 to 1.15, minus
  0.22 GiB of initramfs); the key's layer under 0.05 GiB; NVIDIA 0.35 GiB. **Under 2 GiB is
  probable only without NVIDIA (1.7 to 1.95 GiB) or with one kernel on the key (1.9 to 2.15 GiB).**
  Otherwise it is published in two parts, as `release.sh` does today. The first build gives the
  real figure; this ADR stands either way.

### Releases and the CI

- **Release.** `release.sh` publishes both ISOs and one `SHA256SUMS` covering every file; it
  refuses a network key of 2 GiB or more (it is never cut), and cuts the offline one when needed.
  The notes put the network key first, then say when to take the other: no network, or Wi-Fi
  that needs a driver the key lacks. The compressed `.iso.zst` path goes: a squashfs ISO does not
  compress.
- **Build.** The network key needs only the repository: its own job, beside the disk's, so that
  the wall time of CI distro does not grow. The offline key is built from `system.sfs`, no longer
  from a sparse image of 10 GB. Two artifacts, `sherlockos-image` (offline) and
  `sherlockos-image-net`, about 3.5 to 3.9 GB per run instead of 5.2.
- **Tests.** Both keys boot to `BOOT-OK`. The job `install` keeps its three installs (erase,
  beside Windows, encrypted) from the offline key; a new job installs from the network key with
  the plan `erase.json`, the run's repository and Arch's packages of the runner's cache served on
  a drive behind an index signed by a throwaway key (as the upgrade test's `prepare.sh` does), so
  that no test downloads from GitHub or Arch. The state of that system (`guest-state.sh`) must be
  the state of the one installed offline, but for `expected-differences`: the proof that the two
  keys install the same system.
- **Upgrade.** `upgrade.sh` keeps installing the previous preview from its offline key (no network
  in the bench needed); `previous.sh` takes the offline ISO only, and still reads the three parts
  of beta 1.

## Consequences

- The download put forward goes from three parts of 4.5 GiB to one file of about 1.5 GiB.
- The network key installs the newest tested release: a system up to date from its first start,
  without a first update of the size of the system. The offline key installs what its own run
  tested.
- The key no longer offers the whole desktop to try on the network key: only the offline one does,
  and what it shows is exactly the installed system.
- Work, in this order: the shared recipe out of `build.sh`; `system.sfs` and the key's layers
  (our initramfs hook); `write-system` as a copy; NVIDIA as packages on the offline key; the
  network key's profile and the engine's network steps (index, `pacstrap`, `baseline --through`);
  the Wi-Fi page; `release.sh`, `previous.sh` and the jobs.
- The pull requests that change the engine's steps say `no-migration`: installed systems are not
  changed, and every installed system keeps updating as before. Beta 1's systems are not concerned.
- The network install depends on GitHub and on Arch's archive answering at install time, as the
  updates already do. Its speed is not measured; it is the user's line, not the key, that decides.
- CI distro does more work (one key more to build, one install more, about 20 to 30 minutes of
  runner, estimated), in parallel jobs.

## What would make us reconsider

- The first builds: an offline key under 2 GiB with NVIDIA would drop the parts; a network key
  near 2 GiB would drop NVIDIA from it (the installer's window then runs on the firmware's
  framebuffer of an NVIDIA-only machine, to try).
- An install from the network that fails often on real machines (Wi-Fi, the archive's speed): the
  offline key would be put forward again.
- Starting the offline key on an NVIDIA machine too slow, or short of memory, with the packages
  installed at start: they would go into the key's layer as well (0.4 GiB more).
- A release of our repository removed before an old network key is used: it reads the index, never
  a named release, so this only matters if the index itself moves; ADR 0045 keeps its address.
