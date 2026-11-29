# The installer

The installer puts SherlockOS on a disk from the install key (lot S-21, ADR 0048, proposed). It
has two parts:

- **the engine**, `sherlockos-install` (`desktop/install-engine`, package `sherlockos-installer`):
  runs a plan of installation, as root, with or without a window;
- **the window** (`desktop/installer`, to come): the steps language, keyboard, network, disk,
  account, summary, installation; it builds the plan and starts the engine with `pkexec`.

This first part installs on a whole disk, erased, without encryption. The disk beside Windows or
in free space, LUKS, and the window come next.

## The engine

```sh
sherlockos-install check plan.json      # the steps, as JSON: nothing is written
sherlockos-install run plan.json        # installs; events on the standard output
sherlockos-install run -                # the plan on the standard input (the window's way)
```

`--system <image>` names another system image than the key's
(`/usr/share/sherlockos/installer/system.img`). The journal of an installation is
`/var/log/sherlockos-install.log`, then `/var/log/sherlockos-install.log` of the installed system.

### The plan

```json
{
  "version": 1,
  "target": { "device": "/dev/nvme0n1", "layout": { "kind": "erase" } },
  "system": { "language": "fr", "keyboard": "fr", "timezone": "Europe/Paris", "hostname": "sherlockos" },
  "account": { "user": "…", "full_name": "…", "password_hash": "$y$…" }
}
```

| Field | Values |
| --- | --- |
| `target.device` | A whole disk under `/dev` |
| `target.layout.kind` | `erase`: a new GPT table, EFI (512 MiB) then SherlockOS on the rest; `beside`: in the largest free space, after `shrink` (ADR 0049) |
| `target.layout.shrink` | With `beside`: `{ "partition", "bytes" }`, Windows' NTFS partition of the same disk and its new size (16 GiB at least), or `null` |
| `system.language` | `fr` or `en` (`fr_FR.UTF-8`, `en_US.UTF-8`) |
| `system.keyboard` | `fr`, `us`, `gb`, `de`, `be`, `ch-fr`, `es`, `it` (`KEYBOARDS` in `plan.rs`) |
| `system.timezone` | A name of the tz database, checked in the installed system |
| `system.hostname` | Lower case letters, digits and `-`, 63 at most |
| `account.user` | A user name for `useradd`, not a system account's |
| `account.password_hash` | The password hashed by crypt(5), yescrypt (`$y$`) or SHA-512 (`$6$`) |

A field the engine does not know is refused, as is a plan of another version.

### The events

One JSON object per line: `{"event":"step","step":"write-system","index":3,"count":12,"detail":"…"}`,
`{"event":"progress","step":"write-system","fraction":0.42}`, `{"event":"done"}`, or
`{"event":"failed","step":"…","message":"…"}`. The window shows its own text for each step.

### The steps of an erased disk

| Step | What it does | Destroys data |
| --- | --- | --- |
| `check` | The system image is there, the disk large enough (the image, EFI, 4 GiB free), nothing of it mounted | |
| `partition` | `wipefs`, then a new GPT table with `sfdisk` | yes |
| `format-efi` | FAT32 on the EFI partition | yes |
| `write-system` | The system image (btrfs, `docs/disk.md`) written on the second partition | yes |
| `identity` | A new UUID for btrfs (`btrfstune -U`), the EFI partition's read | |
| `mount` | The subvolumes as the image's fstab lists them, btrfs grown to the partition, the new UUIDs in fstab and GRUB's menu | |
| `configure` | Language, keyboard (console and X11), time zone, host name, a new machine id | |
| `account` | root locked, the user's account in `wheel`, its password through `chpasswd` | |
| `keyring` | pacman's keyring made on the machine | |
| `initramfs` | `mkinitcpio -P`, with the chosen keyboard | |
| `bootloader` | `grub-install`: the firmware's entry « SherlockOS », and the fallback path `EFI/BOOT/BOOTX64.EFI` | |
| `finish` | The journal copied, everything unmounted | |

### Beside Windows (ADR 0049, proposed)

| Step | What it does | Destroys data |
| --- | --- | --- |
| `check` | Also: the firmware's variables writable; the disk's EFI partition (lsblk's partitions put back under their disk by PKNAME, as it lists them flat without NAME; its type read from the table with `sfdisk --json`, and file systems with `blkid --probe`, when udev has not probed the disk yet), shared if it has 64 MiB free; BitLocker refused; `ntfsfix --no-action` refuses a hibernated volume (fast startup) or one to be checked, saying what to do in Windows; `ntfsresize --no-action` at the size asked; room for the image and 4 GiB | |
| `shrink` | `ntfsresize --size`, then `sfdisk -N` to the size rounded up to 1 MiB (the start stays), then `ntfsresize --info` | yes |
| `partition` | In the largest free space: SherlockOS's own EFI partition first when Windows' is too full, then SherlockOS | |
| `bootloader` | The firmware's entry only (the fallback path stays Windows'); each system `os-prober` finds on an EFI partition joins GRUB's menu | |

The other steps are those of an erased disk.

## The system image

`just image` puts the « SherlockOS » partition of `distro/output/disk/sherlockos.img` into the key
when the disk was built first: `just packages`, `just disk`, then `just image`. Without it the
key boots, and the engine refuses to install (`no system image`).

## The test

```sh
just test-install distro/output/image/<file>.iso
```

`distro/tests/install.sh` makes a blank disk of 24 GiB, boots the key in the bench with that disk
as `/dev/vdb` and `distro/tests/install/erase.json` given through QEMU's fw_cfg
(`opt/org.sherlockos/install-plan`). On the key, `sherlockos-install-auto.service` (in a virtual
machine only, doing nothing without a plan) runs the engine and writes `INSTALL-OK` on the serial
port. The installed disk then boots alone, and its boot marker writes `BOOT-OK`
(`docs/image.md`). The bench passes the plan through `BOOT_DRIVE`, `BOOT_FW_CFG` and
`BOOT_MARKER` (`docs/boot-tests.md`).

`just test-install-beside <iso>` makes a fake Windows disk in the Arch container
(`distro/tests/install/windows-disk.sh`: Windows' four partitions, an empty NTFS volume, a boot
manager that writes WINDOWS-OK), installs with `beside.json` (NTFS shrunk to 16 GiB), then boots
twice with the firmware's variables kept: SherlockOS from its firmware entry to `BOOT-OK`, then
GRUB's last entry (the keys End and Enter, pressed through QMP) to WINDOWS-OK.

The CI job `install` (`.github/workflows/ci-distro.yml`, after `image`) runs both. The serial logs
and screenshots are in the `install` artifact, kept 3 days. The test account is `bench`, password
`sherlock`: on the bench's disk only.

## Not done yet

- The window, started on the key over the session, with Sherlock beside each step.
- Beside an existing system: Windows found, NTFS shrunk (its own ADR), or free space; LUKS.
- The real machines: ASUS ROG Strix G17 G713IM, ASUS Zephyrus G14 (2024).
