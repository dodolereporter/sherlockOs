# The disk of an installed system

`distro/disk/build.sh` builds the disk of an installed SherlockOS, as ADR 0042 describes it, so
that the CI boots it in the QEMU bench before the installer (S-21) exists: two kernels, GRUB,
btrfs in subvolumes, snapper and grub-btrfs (lot S-11).

## Commands

| Command | What it does |
| --- | --- |
| `just packages` | Builds our packages first, in `distro/output/repo/` |
| `just disk` | Builds `distro/output/disk/sherlockos.img`, and the fallback kernel's files for its test |
| `BOOT_MEMORY=2048 BOOT_TIMEOUT=240 just test-boot distro/output/disk/sherlockos.img` | Boots it through GRUB |

The fallback kernel, started by QEMU with the command line of its GRUB entry:

```sh
BOOT_KERNEL=distro/output/disk/vmlinuz-linux-lts BOOT_INITRD=distro/output/disk/initramfs-linux-lts.img \
BOOT_APPEND="$(cat distro/output/disk/cmdline)" BOOT_MEMORY=2048 BOOT_TIMEOUT=240 \
just test-boot distro/output/disk/sherlockos.img
```

`just disk` runs in the privileged Arch container (`docs/packages.md`), and mounts nothing: the
EFI partition is written with mtools, btrfs with `mkfs.btrfs --rootdir`, the partition table with
`sfdisk`, all into files. The image is sparse: its size is that of the disk, its blocks only those
written.

## What is in it

| Item | Choice |
| --- | --- |
| Partitions | GPT: EFI (FAT32, 256 MiB, mounted on `/efi`), then btrfs |
| Subvolumes | `@` on `/`, `@home`, `@log` on `/var/log`, `@cache` on `/var/cache`, `@snapshots` on `/.snapshots`; zstd compression |
| Kernels | Arch's `linux` and `linux-lts`, in `/boot` of `@`: a snapshot holds the kernel that goes with its modules |
| Initramfs | udev hooks without `autodetect` (built in a container), French keyboard, btrfs, grub-btrfs's overlay hook to boot a read-only snapshot |
| GRUB | `EFI/BOOT/BOOTX64.EFI`, made by `grub-mkimage`, finds `/@/boot/grub` by the UUID of btrfs |
| Menu | « SherlockOS » (`linux`, default, 3 s), « Démarrage de secours » (`linux-lts`), « Instantanés » once grub-btrfs listed snapshots; on the screen and on the serial port |
| Snapshots | snapper's `root` configuration from its default template, `snap-pac` (before and after each pacman transaction), its timeline and cleanup timers, `grub-btrfsd` |
| The rest | As the install key (`docs/image.md`): our packages, French, AZERTY, NetworkManager, the `wheel` administrators, the boot marker; not the key's `live` account (the installer creates the user's); greetd and our login screen; the journal on disk |

The menu is written by `build.sh` from `distro/disk/grub.cfg`, not by `grub-mkconfig`, which
cannot probe a folder in a container. On an installed system, the installer (S-21) installs GRUB
with `grub-install` and keeps the same two entries.

## The test

The boot marker (`docs/image.md`) checks more on a btrfs root: that `/` is the `@` subvolume, that
snapper takes a snapshot, and that grub-btrfs then writes its entries (`/boot/grub/grub-btrfs.cfg`).
`BOOT-OK` only comes when all of them pass, and the kernel's release is written before it, so that
the log says which kernel booted.

The CI job `image` (`.github/workflows/ci-distro.yml`, after `packages`) builds the disk and boots
it twice, before it builds the install key that carries the disk's system (one build of the disk
for both since lot Q-94): through GRUB, whose default entry starts `linux`, with a network card, then `linux-lts` started by QEMU with
the command line of the « Démarrage de secours » entry. The menu itself is not driven in the
bench: choosing its second entry is tried on the author's machine. The serial logs and the
screenshots are in the `disk-boot` artifact, kept 3 days; the disk is not uploaded.

## Not done yet

- The NVIDIA modules of both kernels and the kernel set (J-10, ADR 0042).
- GRUB's own theme (S-19), and `grub-mkconfig` set up for our two entries (with the installer).
