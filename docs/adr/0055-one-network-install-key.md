# ADR 0055: One install key per release, from the network, which only installs

- Status: accepted (by the author, 2026-11-30, with the key's installer updating itself)
- Date: 2026-11-30
- Lot: S-21 and S-24 (decisions of the author, 2026-11-30: a network key in one file; no live
  session, the key only installs, in kiosk mode; one kernel; the offline key given up)

## Context

The key of `v2027.0.0-beta.1` is 4,810,993,664 bytes, published in three parts
(`.iso.part01` to `.part03`): GitHub refuses a release file of 2 GiB or more, and `zstd -19` was
not enough (`docs/releases.md`). Since J-10 the key also carries NVIDIA's driver for its own
session, and the ISO of the CI is 5,241,884,672 bytes (4.88 GiB). A download in three parts, put
back together with `cat`, is the first thing a new user meets.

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
| The live desktop in the squashfs | about 1.6 to 1.8 GiB; 2.0 to 2.2 GiB with NVIDIA | 4,232 MiB, then 5,264 MiB uncompressed (mksquashfs's total minus `system.img`); the packages' own compression times 1.0 to 1.15, the ratio NVIDIA's packages showed (356 MiB of packages, 411 MiB more squashfs) |
| The disk's packages | 578; 1,617 MiB downloaded, 4,226 MiB installed | pacstrap's totals |
| Of which Arch's | 559; 1,282 MiB, 3,681 MiB | Arch's databases |
| Of which ours | 19; about 335 MiB, of which `sherlockos-wallpapers` 192, `sherlockos-shell` 64, `sherlockos-themes` 49 | the release of the repository |
| Kernels' modules (`linux` 151, `linux-lts` 156) | 307 MiB, already compressed | Arch's databases |
| Firmware (`linux-firmware-*`, `sof-firmware`, microcode: 13 packages) | 309 MiB, already compressed | Arch's databases |
| Firefox | 88 MiB (307 installed) | Arch's databases |
| LLVM, Mesa, Vulkan drivers | 67 MiB (295 installed) | Arch's databases |
| NVIDIA (`nvidia-utils`, `nvidia-open`, `nvidia-open-lts`) | 356 MiB (1,031 installed) | Arch's databases, the J-10 run |
| Each generic initramfs of the disk | about 110 MiB (`initramfs-linux-lts.img`: 115,633,142 bytes) | `ls` of the job |

The system is carried twice, the live desktop and the installer's image, and modules and firmware,
a third of each copy, are compressed already: no compressor brings that under 2 GiB.

### The options

| | Key | Estimated size |
| --- | --- | --- |
| A | Today: live desktop, and the btrfs image inside it | 4.9 GiB, 3 parts |
| B | Offline: a minimal environment, and the system as a payload (`system.sfs`) | 2.4 to 2.75 GiB, 2.75 to 3.1 with NVIDIA's packages |
| C | Offline: the key boots on `system.sfs` itself, in kiosk mode, one copy of the system | 1.8 to 1.95 GiB, 2.1 to 2.3 with NVIDIA's packages |
| D | **Network: a minimal environment and the installer; the system from our repository** | 0.85 to 1.0 GiB |

The estimates count the modules and the firmware at their size, and the rest of the packages times
1.0 to 1.15 in squashfs. C is the smallest offline key: a squashfs of the disk's `@` without its
generic initramfs (1.58 to 1.73 GiB), the boot files of one kernel (0.15 GiB), a layer of the key
(under 0.05 GiB), NVIDIA's packages for the target (0.35 GiB). With them it is over 2 GiB; without
them it is under by a margin smaller than the estimate's own error.

## Decision

**Each release publishes one install key, `sherlockos-<version>-x86_64-net.iso`, of one file under
2 GiB: a minimal environment that starts straight into the installer, in kiosk mode, and installs
the system from our signed repository and Arch's archive at the date the CI tested.** The offline
key is given up (options B and C), for the figures above; it can come back later (see the end).

### The key: the installer alone, in kiosk mode

- **The kiosk.** The compositor gets a `--kiosk -- <program>` mode, as `--greeter`: one program
  full screen, no shortcut of the desktop, the volume and brightness keys kept, the picture of the
  lock behind. A unit of the key (`sherlockos-installer-kiosk.service`, in place of
  `display-manager.service`) starts it on console 1 with `sherlockos-installer`, and starts it
  again if it fails. No greetd, no login screen, no desktop, no applications.
- **The `live` account becomes a technical account.** Same name (the window, the unit and the
  polkit rule of ADR 0048 already know it), no password, `nologin` as shell, **no longer in
  `wheel`**; `/etc/sudoers.d/49-sherlockos-live` and the rule that let it administer everything
  (`49-sherlockos-live.rules`) are removed. polkit lets it, and nothing else:
  `pkexec sherlockos-install`, NetworkManager's connections, powering off and restarting. root
  keeps no password on the key, as on Arch's, on the text consoles only, for help.
- **One kernel.** The key boots `linux` only: its « Démarrage de secours » entry (ADR 0042) goes.
  The installed system keeps `linux` and `linux-lts`.
- **NVIDIA.** The key never loads NVIDIA's driver: on a machine whose only card is NVIDIA's, the
  installer's window runs on the firmware's framebuffer (simpledrm) with Mesa's software
  rendering, to try on such a machine. NVIDIA's packages are downloaded with the system when the
  card is there (`sherlockos-hardware-packages`).
- **Its packages** (`distro/image/profile/packages.x86_64`): `base`, `linux`, `mkinitcpio`,
  `mkinitcpio-archiso`, the firmware of `sherlockos-hardware` for graphics, Wi-Fi and wired cards
  (all the `linux-firmware-*` it lists), NetworkManager, what the engine runs (`btrfs-progs`,
  `dosfstools`, `ntfs-3g`, `cryptsetup`, `grub`, `efibootmgr`, `os-prober`,
  `arch-install-scripts`), Mesa, the fonts, `sherlockos-compositor`, `sherlockos-installer`, the
  mascot, one picture of the lock, `sherlockos-keyring`. **Removed from today's list**:
  `sherlockos-desktop` (shell, Control Room, Evidence, the portal, `sherlockd`, themes,
  wallpapers, Firefox, kitty, Qt, GTK, PipeWire, Docker), `sherlockos-greeter` and greetd,
  `linux-lts`, `nvidia-open`, `nvidia-open-lts`, `nvidia-utils`, the services of
  `sherlockos-hardware` (sound, Bluetooth, power profiles, fwupd), and the system image.
- **Estimate: 0.85 to 1.0 GiB, one file.** Boot files of one kernel, about 0.15 GiB (half of
  today's 306 MiB); in squashfs, the kernel's modules and the firmware at their size (151 and
  about 290 MiB), and the rest, about 260 to 350 MiB as Arch compresses it (LLVM and Mesa 67, the
  base and the engine's tools 150 to 200, fonts and ours 40 to 80), times 1.0 to 1.15. The build
  refuses a key of 2 GiB or more, and `release.sh` never cuts it.

### The installation needs the network

- **The page « Réseau » is a prerequisite of beta 2.** It must list the Wi-Fi networks, ask the
  passphrase and connect through NetworkManager (today it only says to plug a cable, and offers
  « Continuer sans réseau »). It can no longer be skipped: without a network, nothing can be
  installed, and the page says so. A wired network works as today. The key carries all the
  firmware of Wi-Fi cards that `sherlockos-hardware` lists.
- **What is downloaded.** About 1.6 GiB (1,617 MiB of packages), 356 MiB more on an NVIDIA card,
  from GitHub (our repository, ADR 0045) and Arch's archive, as the updates already do. The window
  shows the progress of the download, then of the installation.

### What the engine does

The engine (ADR 0048) partitions, formats and opens LUKS as today. Then, instead of writing an
image (this amends ADR 0048's payload):

1. **The index.** It downloads the signed index of the repository and checks it as
   `sherlockos-update check` does (`gpgv`, the key of `sherlockos-keyring` on the key, the
   format): it names a release of `[sherlockos]` and Arch's date (`arch_snapshot`).
2. **The packages.** btrfs and its subvolumes made as `build.sh` makes them; then `pacstrap` of
   **the list of the disk** (`distro/disk/packages.x86_64`) from that release and Arch's archive at
   that date, with `SigLevel = Required` for both; NVIDIA's packages in the same transaction when
   the card is there.
3. **The recipe.** What `distro/disk/build.sh` does after `pacstrap` (the files shared with the
   key, `distro/disk/rootfs`, `pacman.conf` and the mirrorlists of that index, snapper,
   grub-btrfs, root locked, locales, the units) moves into **one script, run by `build.sh` on the
   CI's disk and by the engine on the user's**. What can be a package's file moves into one first
   (ADR 0052).
4. **The migrations.** The key may be older than the release it installs: its recipe knows the
   migrations up to its own number, the packages may bring newer ones. The engine marks applied
   only those up to the key's number (`sherlockos-migrate baseline --through NNNN`, to add), then
   runs the others, as an update would.
5. Then the steps of today: language, keyboard, account, keyring, initramfs, GRUB.

### The key updates its installer

A key is written once and kept: without this, a fix to the installer would need a new ISO, and an
old key would install with an old installer. So the kiosk's unit, once the network is up and before
it starts `sherlockos-installer`, reads the signed index (as step 1 below) and, when the repository
has newer `sherlockos-installer` and `sherlockos-install-engine` packages that the key can run,
installs them into the key's running system (its root is in memory: nothing is written to the
key), then starts the installer.

- **Which ones.** The packages declare the oldest key they run on (`installer_key=` in the index,
  from the version of the key's environment); a newer key is needed, for instance, when the
  installer needs a library the key does not have. Then the key keeps its own installer and says
  that a newer key exists.
- **Checked as the system is.** By pacman, with the key's keyring: a package not signed by the
  project's key is refused. The kernel, the firmware and the rest of the key's environment are never
  updated: that would need a restart. A key too old for a new machine's hardware still needs a newer
  key.
- **Never blocking.** No network yet, an index or a download that fails, a time limit (30 s): the
  key's own installer starts, and its log says why. The Wi-Fi page is the installer's own, so a key
  without a wired network starts with its own installer, joins the Wi-Fi, then offers to restart the
  installer on the newer one, before the first question it asks is answered.
- **Tested.** The CI boots the key against its local mirror, holding an installer one version newer
  than the key's, and checks that the installation was made by the newer one; and against a mirror
  whose newer installer asks for a newer key, that the key's own installs.

New ISOs are then cut for the releases (betas, release candidates, versions) and when the key's
kernel must change, not for each fix to the installer.

### Installed is tested: how the CI makes sure of it

The system installed on a machine is built by `pacstrap` from the disk's list, at the index's
release and date. It is the system the CI tested because:

- **The same inputs.** The index names a release of `[sherlockos]` whose files never change once
  published, and a date of Arch's archive, which never changes either: `pacstrap` of the same list
  gives the same packages at the same versions, signed. The disk's list names the providers pacman
  would otherwise ask for (`jack2` or `pipewire-jack`, `iptables`), so that no choice depends on a
  default.
- **Published only once tested.** The job `publish` of CI distro sends a release of the repository,
  and the index that names it, only after `image` (which builds and boots the disk), `install` and
  `upgrade` passed on that run, with those package files and that date (ADR 0042, ADR 0045).
- **The same recipe.** `build.sh` and the engine run one script after `pacstrap`.
- **Checked.** The job `install` installs from this run's key in the bench, and the state of each
  installed system (`guest-state.sh`) must be the state of the disk `build.sh` made and booted, but
  for `expected-differences` (UUIDs, host name, the account). A difference fails the run, and
  nothing is published.
- **An older key, a newer release.** A user's key is often older than the index. The job `upgrade`
  also installs with **the previous preview's key** from this run's repository, and compares that
  system with the one this run's key installs: an older key must install the newest release
  exactly as a new key does.

### The CI

- **The bench never reaches GitHub nor Arch's archive for an install.** The runner already holds
  this run's repository and Arch's packages at the snapshot's date (the pacman cache the disk's
  build filled). `distro/tests/upgrade/prepare.sh`'s way is reused: a drive with this repository,
  signed again by a throwaway key and laid out as GitHub serves a release, Arch's packages and
  databases of that date beside it, behind an index of that key. The plan given through fw_cfg
  names the index on that drive, and the key's unit of the bench (virtual machines only, as
  `sherlockos-install-auto.service`) trusts the throwaway key. The Internet is used by the runner,
  as it is today, never by the virtual machine.
- **The three installs** (erase, beside Windows, encrypted) go through the network key and that
  mirror, then each disk boots to `BOOT-OK`, as today. Each install downloads about 1.6 GiB from a
  local drive instead of writing an image: slower, to measure; the three run in parallel jobs if
  the wall time grows.
- **The key boots** to its kiosk: its boot marker writes `BOOT-OK` when the kiosk runs the
  installer's window (no longer the login screen), `live` is not in `wheel`, the language, the
  keyboard and NetworkManager are as today; the screenshot shows the window.
- **The upgrade test** still starts from the previous preview published, installed in the bench:
  beta 1 from its own key (offline, three parts, which `previous.sh` already reads), and from beta
  2 on, a network key, which needs the repository of that preview. `publish.sh` then keeps for
  ever the release of `sherlock-kernel/packages` named by each preview (`release.sh` writes its tag
  and Arch's date into the release), and `previous.sh` serves it on a drive as above, with Arch's
  packages of that date from the archive, as the upgrade test already downloads them.
- **The build.** The key needs only the repository, not the disk: its own job, beside the disk's.
  One artifact, `sherlockos-image`, of about 1 GB per run instead of 5.2. The disk itself is no
  longer carried by anything: it is the CI's reference, booted and compared.

### Releases

`release.sh` publishes `sherlockos-<version>-x86_64-net.iso`, whole, and `SHA256SUMS` with its
signature; it refuses an ISO of 2 GiB or more, and its parts and `.iso.zst` paths go. The notes say
that the installation needs a network, wired or Wi-Fi.

## Consequences

- The download goes from three parts of 4.5 GiB to one file of about 1 GiB.
- Nobody tries the desktop from the key: its first screen is the installer's. The key is safer: its
  account administers nothing but the install.
- A machine without a network that works under the key cannot be installed: no Wi-Fi card the key
  drives, and no cable. The notes say it.
- An installed system is up to date from its first start: it gets the newest tested release, not
  the key's; and the installer is the newest one the key can run.
- Beta 2 waits for the Wi-Fi page, the kiosk, the engine's network steps and the shared recipe.
- Work, in this order: the shared recipe out of `build.sh`; the engine's index and `pacstrap`
  steps, `baseline --through`; the local mirror of the bench and the three installs through it;
  the kiosk mode, its unit and the `live` account narrowed; the key's list; the Wi-Fi page;
  `release.sh`, `publish.sh` and `previous.sh`.
- The pull requests that change the engine's steps say `no-migration`: installed systems are not
  changed, and every one keeps updating as before. Beta 1's systems are not concerned.
- The install depends on GitHub and on Arch's archive answering at install time, as the updates
  already do. Its speed on a user's line is not measured.

## What would make us reconsider

- **An offline key.** It comes back when it fits in one file: option C measured under 2 GiB with
  NVIDIA's packages, by xz with its x86 filter on `system.sfs`, a smaller archiso initramfs or a
  lighter system (the wallpapers are 192 MiB); or when installs fail too often for want of a
  network.
- The installer's window not usable on simpledrm on an NVIDIA-only machine: the key would carry and
  load NVIDIA's driver (0.4 GiB more, still one file).
- A machine whose `linux` fails where `linux-lts` works: the key's fallback entry would come back
  (about 0.3 GiB more).
- GitHub or Arch's archive too slow or too often down at install time.
