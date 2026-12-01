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
| Packages | The installer alone (ADR 0055, `distro/image/profile/packages.x86_64`): Arch's `base`, `linux` (one kernel, of the kernel set), `mkinitcpio`, `mkinitcpio-archiso`, the microcode, NetworkManager, polkit, Mesa with the Vulkan drivers of AMD and Intel and lavapipe, the fonts of sherlock-ui and Noto; ours: `sherlockos-compositor`, `sherlockos-installer` (and the engine's tools it depends on), `sherlockos-mascot`, `sherlockos-keyring`, `sherlockos-release`. Never the desktop, `linux-lts` nor NVIDIA's driver: on an NVIDIA-only machine, the window runs on the firmware's framebuffer in software |
| Hardware | The firmware `sherlockos-hardware` lists (all its `linux-firmware-*`, read from that package by `build.sh`: graphics, Wi-Fi, wired), and its `sherlockos-hardware-packages`, which names the packages the installer downloads with the system (NVIDIA's modules); not its services |
| Size | One file under 2 GiB (`sherlockos-<version>-x86_64-net.iso`): `build.sh` refuses a larger key |
| Boot | GRUB from the EFI partition (archiso's `uefi.grub`), in SherlockOS's theme (`docs/boot-theme.md`), 5 s menu in English: « Install SherlockOS » (`linux`, the key's one kernel), « Firmware settings »; archiso's initramfs, the root file system in squashfs (zstd) |
| Kernel command line | `console=tty0 console=ttyS0,115200`: the kernel and systemd also write on the serial port |
| Language | English by default, `en_US.UTF-8` (and `fr_FR.UTF-8` generated), Paris time; the installer writes the user's choice |
| Keyboard | US by default: `us` on the console, `us` for XKB (`/etc/X11/xorg.conf.d/00-keyboard.conf`); the installer writes the user's choice |
| Network | `systemd-networkd-wait-online.service` masked: the key enables it but runs NetworkManager, and Docker's `network-online.target` would wait two minutes for it, then fail (lot S-18). NetworkManager (ADR 0043) for wired, Wi-Fi and VPN, its D-Bus API used by Control Room and Sherlock; DNS through `systemd-resolved`, which NetworkManager finds by the link of `/etc/resolv.conf` |
| Journal | In memory |
| Screen | No login nor desktop: `sherlockos-installer-kiosk.service` (`display-manager.service`) shows the installer alone, in the compositor's kiosk mode, as `live` on the first console (ADR 0055, `docs/installer.md`) |
| Accounts | `live` (« SherlockOS »), a technical account on the key only: no password, `nologin` as its shell, not in `wheel`; polkit lets it start the installer's engine and its update, join a network, power off and restart, nothing else (`49-sherlockos-live.rules`); the disk of an installed system has none; `root` without a password, as on Arch's own key, on the text consoles only; nothing listens on the network |
| Administrators | The members of `wheel`, with their password: `/etc/sudoers.d/10-wheel` and Arch's polkit rule, on the key and on installed systems |
| pacman | Arch's mirror list at the same date as the build: `pacman -Syu` takes the next date only |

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
- the groups and the shell of the `live` account, on the key: never `wheel`, `nologin`, no sudo
  rule, its password locked;
- whether the screen is up: on an installed system the login screen, `sherlockos-greeter` running
  as greetd's `greeter` user; on the key the installer, as `live`, in the kiosk; then 15 s to
  draw, so that the screenshot the bench takes at `BOOT-OK` shows it; the unit's log when it is
  not;
- the state of NetworkManager and of the devices, when the machine has a network card;
- the NVIDIA module of the running kernel, when the system has it (the key, with either kernel):
  its version magic and the kernel's log of its load (`docs/kernels.md`);
- Docker, when it is installed (the module Development, ADR 0060): the daemon, cgroups v2,
  Compose and Buildx, a container without network made from the system's `cat`, the
  administrators in the group `docker`; and always where its data is (`docs/containers.md`);
- `BOOT-OK`, only if the state is `running` (no unit failed), our packages are installed,
  `localectl` gives a language (`en_US` or `fr_FR`), a console keymap and an XKB layout, and on
  the key `LANG=en_US.UTF-8`, `VC Keymap: us` and `X11 Layout: us`, `live` is not an
  administrator, NetworkManager is `connected` when there is a card, the kernel accepts the NVIDIA module
built for it, the NVIDIA modules are not proposed to a machine without an NVIDIA card, Docker's
container ran when Docker is there, and the login screen is up.

The unit is of type `exec`, not `oneshot`: a oneshot unit would be part of the boot it waits for.
A line ending is written first, in case a login prompt of the serial port is waiting on its line.

## In the CI

The job `image` of `.github/workflows/ci-distro.yml` runs after `repository`, on a machine of its
own:

1. downloads the repository of `repository`: our packages and the kernel set;
2. runs `just disk`, restores the build image of the bench from the cache of `ci-boot.yml`, and
   boots the disk with each of its kernels (`docs/disk.md`); the key no longer carries it: its
   installer downloads the system (ADR 0055, `docs/installer.md`);
   then the disk's NVIDIA variant with each kernel, where the boot marker loads our NVIDIA
   modules (`docs/kernels.md`);
3. runs `just image`, and uploads the ISO as the `sherlockos-image` artifact, kept 3 days;
4. runs `just test-boot` on the ISO, with 2048 MiB, 240 s and a network card behind QEMU's user
   network (`BOOT_NETWORK=1`);
5. uploads the serial logs and the screenshots as `disk-boot` and `image-boot`, even on failure.

The repository used by the image is the one of the same run, read from the disk with
`SigLevel = Optional TrustAll`: its signatures, when it has some, add nothing between two steps of
one run.
