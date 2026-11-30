# The install key

The image of SherlockOS is built with archiso, Arch Linux's own image tool (ADR 0040), from the
profile in `distro/image/profile/` and our `[sherlockos]` repository (`docs/packages.md`). This
first step of lot S-15 makes an install key: an ISO that is also a disk image, booted in UEFI
(ADR 0001), which starts a minimal system with our packages installed. The image of an installed
disk comes with the installer (S-21).

## Commands

| Command | What it does |
| --- | --- |
| `just packages` | Builds our packages first, in `distro/output/repo/` |
| `just kernels` | Builds the kernel set, in `distro/output/kernels/` (`docs/kernels.md`); `just image` adds it to the repository |
| `just image` | Builds the key in `distro/output/image/sherlockos-<version>-x86_64.iso` |
| `just test-boot distro/output/image/<file>.iso` | Boots it in the QEMU bench (`docs/boot-tests.md`) |

`just image` runs `distro/image/build.sh` in the Arch container, privileged: mkarchiso mounts
file systems while it installs the packages. It needs Docker and a few GB of disk. The version
and the date of the image are those of the commit (`SOURCE_DATE_EPOCH`), as for the packages.

Give the bench more memory and time than the witness image needs:
`BOOT_MEMORY=2048 BOOT_TIMEOUT=240 just test-boot distro/output/image/<file>.iso`.

To write the key on a USB stick: `dd if=<file>.iso of=/dev/<stick> bs=4M conv=fsync`.

## What is in it

| Item | Choice |
| --- | --- |
| Packages | Arch's `base`, `mkinitcpio`, `mkinitcpio-archiso`, at the date of `distro/arch/snapshot`; `linux`, `linux-lts`, `nvidia-open`, `nvidia-open-lts` and `nvidia-utils` from the kernel set (`docs/kernels.md`), so that the key's session uses an NVIDIA card; our packages through `sherlockos-base`, which also brings the graphics stack, PipeWire and the portals; the modules Office and Development, and the game scheduler (`docs/packages.md`, `docs/modules.md`) |
| Hardware | `sherlockos-hardware` (microcode in the initramfs, firmware, sound, Bluetooth, power profiles, fwupd); the packages of a maker, such as `sherlockos-hw-asus`, are proposed, not installed (`docs/hardware.md`) |
| Boot | systemd-boot from the EFI partition, 3 s menu: « SherlockOS » (`linux`) and « Démarrage de secours » (`linux-lts`, ADR 0042), archiso's initramfs, the root file system in squashfs (zstd) |
| Kernel command line | `console=tty0 console=ttyS0,115200`: the kernel and systemd also write on the serial port |
| Language | English by default, `en_US.UTF-8` (and `fr_FR.UTF-8` generated), Paris time; the installer writes the user's choice |
| Keyboard | US by default: `us` on the console, `us` for XKB (`/etc/X11/xorg.conf.d/00-keyboard.conf`); the installer writes the user's choice |
| Network | `systemd-networkd-wait-online.service` masked: the key enables it but runs NetworkManager, and Docker's `network-online.target` would wait two minutes for it, then fail (lot S-18). NetworkManager (ADR 0043) for wired, Wi-Fi and VPN, its D-Bus API used by Control Room and Sherlock; DNS through `systemd-resolved`, which NetworkManager finds by the link of `/etc/resolv.conf` |
| Journal | In memory |
| Docker | As on an installed system (`docs/containers.md`): the daemon started, `live` in the group `docker`; its data in memory, `tmpfs` on `/var/lib/docker` and `/var/lib/containerd` (the key's `/etc/fstab`) |
| Login | greetd with our login screen on the first console (`sherlockos-greeter`, `display-manager.service`), the SherlockOS session by default |
| Accounts | `live` (« SherlockOS »), in `wheel`, administrator without a password through sudo and polkit, on the key only; its session opened at once by greetd (`/etc/greetd/sherlockos.toml` of the key, `[initial_session]`) and its password emptied before greetd starts (`sherlockos-live-password.service`), so that the installer comes up without a login and the lock screen takes an empty password (lot S-28); the disk of an installed system has neither; `root` without a password, as on Arch's own key; nothing listens on the network |
| Administrators | The members of `wheel`, with their password: `/etc/sudoers.d/10-wheel` and Arch's polkit rule, on the key and on installed systems |
| pacman | Arch's mirror list at the same date as the build: `pacman -Syu` takes the next date only; Arch's `[multilib]` on (lot S-16), by a pacman hook of the profile while the image is built (`40-sherlockos-multilib.hook` and its sed script), as on an installed system (`docs/updates.md`) |

The boot marker also checks that `pacman-conf --repo-list` lists `multilib`, on the key and on an
installed system.

The locales are generated while the image is built, by a pacman hook of the profile that removes
itself at the end of the build (`40-locale-gen.hook`, `zzzz99-remove-custom-hooks-from-airootfs.hook`,
as archiso's own profiles do).

Not in it yet: `linux-firmware` (Wi-Fi and graphics on real hardware, S-23), the graphics stack
and the session started by default (S-14, S-17), the `[sherlockos]` repository in the
`pacman.conf` of the booted system (S-12b: where it is published is not decided).

## The BOOT-OK line

`sherlockos-boot-marker.service` runs `/usr/local/bin/sherlockos-boot-marker` in a virtual
machine only (`ConditionVirtualization=vm`): never on real hardware. It waits for the end of the
boot (`systemctl is-system-running --wait`), lowers the kernel's console level like the witness
image, then writes on `ttyS0`:

- `sherlockos: system <state>`, then the failed units, if any;
- `sherlockos: os-release ID=sherlockos NAME="SherlockOS"` (required for `BOOT-OK`);
- `sherlockos: kernel <release>`, then `sherlockos: package <name> <version>` for each of our
  packages;
- the Vulkan drivers and the sans-serif font: lavapipe and RADV must be there, the font must be Noto;
- the language and the keyboard as `localectl status` gives them;
- the groups of the `live` account, on the key;
- whether the login screen is up: `sherlockos-greeter` running as greetd's `greeter` user, then
  15 s to draw, so that the screenshot the bench takes at `BOOT-OK` shows it; greetd's log when
  it is not;
- the state of NetworkManager and of the devices, when the machine has a network card;
- the NVIDIA module of the running kernel, when the system has it (the key, with either kernel):
  its version magic and the kernel's log of its load (`docs/kernels.md`);
- the base and the modules (`docs/modules.md`): `sherlockos-base` installed, `sherlockos-desktop`
  gone, the modules named; the game scheduler, and Office's programs with the printing socket,
  checked when they are installed;
- Docker, when it is installed (the module Development, ADR 0060): the daemon, cgroups v2,
  Compose and Buildx, a container without network made from the system's `cat`, the
  administrators in the group `docker`; and always where its data is (`docs/containers.md`);
- `BOOT-OK`, only if the state is `running` (no unit failed), our packages are installed,
  `localectl` gives a language (`en_US` or `fr_FR`), a console keymap and an XKB layout, and on
  the key `LANG=en_US.UTF-8`, `VC Keymap: us` and `X11 Layout: us`, `live` is in
  `wheel`, NetworkManager is `connected` when there is a card, the kernel accepts the NVIDIA module
built for it, the NVIDIA modules are not proposed to a machine without an NVIDIA card, Docker's
container ran when Docker is there, and the login screen is up.

The unit is of type `exec`, not `oneshot`: a oneshot unit would be part of the boot it waits for.
A line ending is written first, in case a login prompt of the serial port is waiting on its line.

## In the CI

The job `image` of `.github/workflows/ci-distro.yml` runs after `repository`, on a machine of its
own:

1. downloads the repository of `repository`: our packages and the kernel set;
2. runs `just disk`, restores the build image of the bench from the cache of `ci-boot.yml`, and
   boots the disk with each of its kernels (`docs/disk.md`); the key's installer carries this disk's
   system, built once for both since lot Q-94;
3. runs `just image`, and uploads the ISO as the `sherlockos-image` artifact, kept 3 days;
4. runs `just test-boot` on the ISO, with 2048 MiB, 240 s and a network card behind QEMU's user
   network (`BOOT_NETWORK=1`);
5. boots the ISO again with its fallback kernel, « Démarrage de secours » (`linux-lts`), started by
   QEMU with the command line of that entry (`distro/output/image/fallback/`, written by
   `build.sh`): the boot marker tries the NVIDIA module of each kernel (`docs/kernels.md`);
6. uploads the serial logs and the screenshots as `disk-boot` and `image-boot`, even on failure.

The repository used by the image is the one of the same run, read from the disk with
`SigLevel = Optional TrustAll`: its signatures, when it has some, add nothing between two steps of
one run.
