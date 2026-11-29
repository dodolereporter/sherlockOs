# The installer

The installer puts SherlockOS on a disk from the install key (lot S-21, ADR 0048, proposed). It
has two parts:

- **the engine**, `sherlockos-install` (`desktop/install-engine`, package `sherlockos-installer`):
  runs a plan of installation, as root, with or without a window;
- **the window**, `sherlockos-installer` (`desktop/installer`, same package): the pages
  language, keyboard, network, disk, account, summary, installation, end; it builds the plan and
  starts the engine with `pkexec`.

For now the disk is erased whole, without encryption. The disk beside Windows or in free space,
and LUKS, come next.

## The window

It opens by itself in the key's session (`/etc/xdg/autostart/sherlockos-installer.desktop`, the
package being on the key only), full screen, laid out as the first start of Windows 11 in
SherlockOS's identity: one large card of glass over the lock screen's picture, blurred and
darkened; on its left a stage where Sherlock stands, animated as on the lock screen
(`sherlock-3d`, whole body; his still picture in software), with a sentence for each step and a
mood (he waves, looks at the list, thinks while installing, rejoices at the end, is sorry on an
error); his eyes and head follow the pointer elsewhere (lot M-01); on its right the step's question as a title, its large choices (squircle cards, a check
once chosen), and the buttons at the bottom right: « Retour », « Passer » when the step may be
skipped, and the step's answer (« Oui », « Suivant », « Installer », « Redémarrer »). A question
slides in on a spring. Its sizes are in `sherlock_ui::installer`, its texts in
`desktop/sherlock-ui/locales/{fr,en}/installer.ftl` (ADR 0047): the language chosen on the first
step applies at once.

| Page | What it asks |
| --- | --- |
| Welcome | The language: French or English |
| Keyboard | The layout (`KEYBOARDS`), with a field to try it |
| Network | Only when NetworkManager says the machine is offline: the installation does not need it, « Continuer sans réseau » |
| Disk | The disks `lsblk` lists, nothing of them mounted (the key is never offered), removable ones last; how (« Tout effacer », « À côté de Windows » once ADR 0049 is in); what will be erased, in salmon, on the page itself; the disk before and after, with a legend of names and sizes |
| Account | Full name, user name (drawn from the full name until typed), password twice, 6 characters at least |
| Summary | What will be erased, in salmon, then the settings; « Installer » is the only button that writes |
| Installing | The engine's steps, each with its name, and the progress of the copy |
| Done | The button that restarts |

The password is hashed by `openssl passwd -6` (on its standard input) before the plan is made;
the plan goes to `pkexec sherlockos-install run -` on its standard input, and is never written in
a file.

`cargo test -p installer --test render` draws every page in French and English, dark and light,
at 1920 × 1080, and three states at 1366 × 768, into `target/tmp/installer/`.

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

| `encryption` | Optional: `{ "passphrase" }`, SherlockOS's partition in a LUKS2 container (ADR 0050, proposed); the window gives the account's password |
| `account.grub_password_hash` | Optional: the password for GRUB's superuser, from `grub-mkpasswd-pbkdf2`, written to `/etc/sherlockos/grub-password` (0600) where `sherlockos-grub-config` reads it (lot S-19) |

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
| `check` | Also: the firmware's variables writable; the disk's EFI partition (its type read from the table with `sfdisk --json`, and file systems with `blkid --probe`, when udev has not probed the disk yet), shared if it has 64 MiB free; BitLocker refused; `ntfsfix --no-action` refuses a hibernated volume (fast startup) or one to be checked, saying what to do in Windows; `ntfsresize --no-action` at the size asked; room for the image and 4 GiB | |
| `shrink` | `ntfsresize --size`, then `sfdisk -N` to the size rounded up to 1 MiB (the start stays), then `ntfsresize --info` | yes |
| `partition` | In the largest free space: SherlockOS's own EFI partition first when Windows' is too full, then SherlockOS | |
| `bootloader` | The firmware's entry only (the fallback path stays Windows'); each system `os-prober` finds on an EFI partition joins GRUB's menu | |

The other steps are those of an erased disk.

### Encrypted (ADR 0050, proposed)

`partition` adds a clear `/boot` (ext4, 1 GiB) before SherlockOS's partition; the step `encrypt`
makes that partition a LUKS2 container (Argon2id, AES-XTS) and opens it as
`/dev/mapper/sherlockos`, the passphrase on the standard input only; the system is written
inside. `configure` moves the image's `/boot` onto its partition (and `/etc/fstab`), adds the
`encrypt` hook before `filesystems` (`/etc/mkinitcpio.conf.d/zz-sherlockos-luks.conf`) and
`cryptdevice=UUID=…:sherlockos` to GRUB's entries, whose kernels are now read on `/boot`; the
initramfs asks the passphrase, in the splash once Plymouth's hook is there. A recovery key
(eight groups of six digits) goes into a second slot and is given once to the window
(`{"event":"recovery-key"}`), which shows it on the last page; it is never in the journal.

When the account's password changes, Control Room is to offer changing the disk's too: the two
are separate slots (ADR 0050).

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

`just test-install-encrypted <iso>` installs `encrypted.json` and types its passphrase on the
serial port when the initramfs asks it (`BOOT_SERIAL_INPUT`).

The CI job `install` (`.github/workflows/ci-distro.yml`, after `image`) runs the three. The serial logs
and screenshots are in the `install` artifact, kept 3 days. The test account is `bench`, password
`sherlock`: on the bench's disk only.

## Not done yet

- The Wi-Fi networks listed on the network page (the window says to plug a cable for now).
- The key's session started by itself (the `live` account): until then the window is started
  from the applications.
- Beside an existing system: Windows found, NTFS shrunk (its own ADR), or free space; LUKS.
- The real machines: ASUS ROG Strix G17 G713IM, ASUS Zephyrus G14 (2024).
