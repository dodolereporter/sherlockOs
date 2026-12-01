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

It is the key's screen (ADR 0055): `sherlockos-installer-kiosk.service`, the key's
`display-manager.service`, starts `compositor --kiosk -- sherlockos-installer` as the key's
account `live` on the first console, without greetd nor a login, and starts it again if it stops
(`docs/compositor.md`). The window is full screen, laid out as the first start of Windows 11 in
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
| Welcome | The language: English (chosen first, the key's own) or French |
| Keyboard | The layout (`KEYBOARDS`), with a field to try it: the language's own until one is picked, US for English, French AZERTY for French; every layout stays offered |
| Network | Left out when a cable (or any link but Wi-Fi) reaches the network. The Wi-Fi networks around, strongest first, with their signal and a padlock when protected; one picked asks its password (hidden, or shown by the eye), unless it is open or saved; « Réseau masqué… » joins one by its name; a wrong password, a short one (under 8 characters, never sent), an enterprise network, polkit's refusal and a time out each have their sentence. Read again every 3 s while shown, a new scan every 15 s. « Continuer sans réseau » while the key carries the system (`NETWORK_REQUIRED`, ADR 0055) |
| Modules | From the network only (left out when the key carries the system's image): the modules of ADR 0060 as cards, each with what it brings and about what it downloads (ADR 0060's estimate, in whole megabytes); Office checked, Gaming checked on a machine with a dedicated card (`controllers::dedicated_card`: an NVIDIA display controller, or two display controllers or more), Development and Creation unchecked; WPS Office's box under Office, unchecked, with its sentence (proprietary, from Flathub, not tested). Checking WPS Office checks Office; unchecking Office takes WPS Office with it. The modules chosen make the smallest disk larger (lot S-30d) |
| Disk | The disks `lsblk` lists, nothing of them mounted (the key is never offered), removable ones last; how (« Tout effacer », « À côté de Windows » once ADR 0049 is in); what will be erased, in salmon, on the page itself; the disk before and after, with a legend of names and sizes |
| Account | Full name, user name (drawn from the full name until typed), password twice, 6 characters at least, and the computer's name, each under its label: proposed as macOS does from the first name and the model the firmware gives (`product_family`, else `product_name`, placeholders such as « To be filled by O.E.M. » left out): `alex-rog-strix-g17`, `alex-sherlockos` without a model, `sherlockos` without a name; typed in lower case, a host name (letters, digits, dashes, 1 to 63, no dash at either end); it goes to the plan's `system.hostname` |
| Summary | What will be erased, in salmon, then the settings, the computer's name and the modules (« Le socle seul » without any, « Ceux de la clé » from the key's image); « Effacer et installer » (« Installer » beside Windows) is the only button that writes |
| Installing | The engine's steps, each with its name, and the progress of the copy |
| Done | The button that restarts |

| « Modules » (lot S-30d) | |
| --- | --- |
| A machine with a dedicated card, in French | ![Modules](installer/modules-fr-dark.png) |
| In English, light | ![Modules, English](installer/modules-en-light.png) |
| The summary with the modules | ![Summary](installer/summary-modules-fr-dark.png) |

The network goes through NetworkManager on the system bus, with the calls of the bar and Control
Room (`system_services::network`): `RequestScan`, `AddAndActivateConnection` (or the saved
connection), followed to its end. The key's account needs polkit's yes for
`org.freedesktop.NetworkManager.network-control`, `settings.modify.system`, `wifi.scan` and
`enable-disable-wifi`: `49-sherlockos-live.rules` gives `live` NetworkManager's actions, `pkexec`
of the engine and of the installer's update, and powering off and restarting; nothing else.
`live` has no password, `/usr/bin/nologin` as its shell, and is not in `wheel` (ADR 0055).

**A disk hidden by Intel's RAID mode** (lot S-34). Many laptops leave the factory with their
SATA controller in « RAID » (Intel Rapid Storage Technology) or with VMD on: the NVMe disk sits
behind a controller that Linux does not see through, and the Disk page would show nothing, or only
a second disk. When `/sys` shows one of Intel's PCI devices of the RAID class (`8086`, class
`0104`: RST's SATA controller or VMD) and `lsblk` shows no NVMe disk
(`install_engine::controllers`), the page says so in amber, above the list or in place of « Je ne
trouve aucun disque » (`installer-disk-raid`, `-fix`, `-windows`): set « SATA Mode » to AHCI or
turn « VMD Controller » off in the BIOS, then start from the key again; with Windows on the disk,
first suspend BitLocker and run `bcdedit /set {current} safeboot minimal`, let Windows start once
in safe mode after the change, then `bcdedit /deletevalue {current} safeboot` (Microsoft's way,
without which Windows no longer starts). When the kernel's `vmd` driver shows the disks behind
VMD, nothing is said. Text alone until the warning icon reaches `sherlock-ui`. Tests: `cargo test
-p install-engine controllers` (fake `/sys`: RST, VMD, AHCI, AMD's RAID, none) and `-p installer`
(the page with and without the NVMe disk).

The password is hashed by `openssl passwd -6` (on its standard input) before the plan is made;
the plan goes to `pkexec sherlockos-install run -` on its standard input, and is never written in
a file.

**At the keyboard.** Tab and Shift + Tab walk the page's controls in their visual order: its
choices (each card takes the focus, Enter or Space chooses it), its fields, its check box and
segments, then « Retour » and the step's answer; the focus ring shows where the focus is, and a
control under the fold (the list of keyboards, a small screen) is scrolled into view. A key no
control takes answers the page: Enter does what the step's answer does, but never « Installer »,
which only a click or its own focus presses; Escape goes back wherever « Retour » is (a first
Escape in a field leaves the field). The slider beside Windows is the mouse's only; its advised
size is already chosen. `cargo test -p installer --test keyboard` walks every page.

**What runs while the window waits.** Sherlock's animation redraws the window 30 times a second,
on the GPU only: drawn on the processor (tiny-skia, or Vulkan on lavapipe), the stage shows his
stills, rendered once. A page's slide asks a frame of the screen for about 0.4 s, then nothing.
The disks (`lsblk`) are read once at the start, on a thread of their own; NetworkManager once at
the start, then every 3 s while the network page only is shown, over D-Bus, off the interface's
thread; the password is hashed off the interface's thread too.
`cargo test -p installer --test frames -- --nocapture` prints what a frame of each page costs in
software.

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
  "system": { "language": "en", "keyboard": "us", "timezone": "Europe/Paris", "hostname": "sherlockos" },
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
| `modules` | Optional (lot S-30d, ADR 0060): the modules installed with the base, `office`, `gaming`, `development`, `creation`, each once; absent, the base alone. From the network only: a key with an image refuses them |
| `options` | Optional: the options of the modules chosen, `office-wps` (with `office`) |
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
| `configure` | Language, keyboard (console and X11), time zone, host name, grub-btrfs's submenu in the system's language (« Snapshots », or « Instantanés » in French), a new machine id, every migration marked applied (`docs/updates.md`) | |
| `account` | root locked, the user's account in `wheel`, its password through `chpasswd` | |
| `keyring` | pacman's keyring made on the machine | |
| `drivers` | What `sherlockos-hardware-packages` names for the machine (NVIDIA's modules, ASUS's tools), from the key's `/usr/share/sherlockos/installer/drivers`: copied into the system's pacman cache, then `pacman -U --needed`; nothing on a machine that needs nothing; a failure is said in the journal, never stops the installation (`docs/hardware.md`). From the network there is no such step: pacstrap installs them with the system's packages | |
| `initramfs` | `mkinitcpio -P`, with the chosen keyboard: `linux`'s with the machine's drivers (`zz-sherlockos-autodetect.conf`), `linux-lts`'s with every one (its preset), lot S-31, `docs/splash.md` | |
| `bootloader` | As the disk image (lot S-11c, `docs/disk.md`): the menu written on the EFI partition, `/efi/grub/grub.cfg`, by `sherlockos-grub-config` for the default subvolume; `grub-install --boot-directory=/efi` for the firmware's entry « SherlockOS » and the fallback path `EFI/BOOT/BOOTX64.EFI`; then the menu's theme, `sherlockos-boot-theme --no-probe` (lot S-19: the key is not listed as another system, the first boot that reaches the login screen probes) | |
| `finish` | The journal copied, everything unmounted; with LUKS, the volume closed after every other mount of it is gone (a desktop session may have mounted it as it appeared), tried for a few seconds, a failure only a warning: everything is written by then (lot S-29) | |

### From the network (ADR 0055)

A key without a system image (`/usr/share/sherlockos/installer/system.img`) installs from our
signed repository and Arch's archive, at the date the CI tested. The steps change so:

| Step | What it does | Destroys data |
| --- | --- | --- |
| `index` | After `check`, before anything is written: the signed index downloaded (`curl`, https or file only, 16 KiB at most) and checked as `sherlockos-update check` checks it (`gpgv` with the key of `sherlockos-keyring`, `format=1`, a serial, a tag `repo-YYYY.MM.DD-N`, a date); pacman's keyring of the installation made in `/run/sherlockos-install/network/gnupg` from the key's keyrings (Arch's and ours); a `pacman.conf` for `pacstrap`: the index's release of `[sherlockos]` first, then Arch's archive at its date, packages and our database signed | |
| `mount` | btrfs on SherlockOS's partition (in its LUKS container when encrypted), the subvolumes `@` (the default one), `@home`, `@log`, `@cache`, `@snapshots`, and Docker's `@docker` (710) and `@containerd` (711) outside the snapshots (lot S-18), mounted as `/etc/fstab` will list them, the EFI partition on `/efi` | yes (erased disk) |
| `write-system` | The recipe's `prepare`, then one `pacstrap` of the disk's list (`/usr/share/sherlockos/install-recipe/packages.x86_64`) less the modules it names for the systems installed before them (its `sherlockos-module-*` and the game scheduler), the meta-packages of the modules chosen, and the packages `sherlockos-hardware-packages` names for this machine (NVIDIA's modules), with `lib32-nvidia-utils` when Gaming goes with NVIDIA's driver (`install_engine::modules`); then each option from Flathub in the new system (`arch-chroot … flatpak install --system flathub com.wps.Office`), whose failure the journal says without stopping the installation; the progress is the bytes downloaded, then the packages installed; the downloaded files are removed from the installed system's cache | |
| `configure` | First the recipe shared with `distro/disk/build.sh` (`docs/disk.md`): `configure` with the index's date and the last migration the key knows; then `/etc/fstab`; then as above, but the migrations newer than the key's are run (`sherlockos-migrate run`) instead of marked | |

The check counts the modules chosen against the disk: `SYSTEM_BYTES` holds the disk's list of
the systems installed before the modules (Office and Development in it) and NVIDIA's driver;
Gaming adds 559 MiB and NVIDIA's 32-bit libraries 576, Creation 1,805 (ADR 0060's estimates).
The migrations of the new system, a module's included, are marked applied: a module's units run
at its first start, as on any boot.

There is no `write-system` of an image, and no `identity`: btrfs is new. The window says
« Installation du système » for `write-system` and « Lecture du dépôt signé de SherlockOS » for
`index`.

`/run/sherlockos-install/source.conf`, when it exists (the bench's mirror), changes where things
are read: `index_url`, `releases_url`, `archive_url` (https or file), `keyring` (gpgv's), and
`trust_key` with `trust_fingerprint`, a key pacman trusts for this installation only. A setting not
known is refused.

### The key updates its installer (ADR 0055)

A key is written once and kept: before the installer starts, `sherlockos-installer-update.service`
(package `sherlockos-installer`, before `display-manager.service` and the bench's
`sherlockos-install-auto.service`) runs `/usr/lib/sherlockos/sherlockos-installer-update`:

1. it waits for NetworkManager's first connection, 10 s at most, then reads the signed index as
   the engine does (`source.conf` too);
2. when the index's `installer_key` is greater than the key's generation
   (`/usr/share/sherlockos/installer-key`, from `distro/image/installer-key`), the key keeps its
   own installer: a newer key exists;
3. else, with a keyring of its own (ours, and the bench's throwaway key) and our repository alone,
   never Arch's, it compares the release's `sherlockos-installer` with the key's (`vercmp`): newer,
   it is downloaded, then installed into the key's running system, in memory; the same or older,
   nothing changes;
4. 30 s at most (the download first, the installation only with 5 s left, so that the unit's own
   limit of 45 s never stops pacman half way); whatever happens, the installer starts after it.

Its state, for the window: `/run/sherlockos-installer-update.state`, `result=` `updated`,
`current`, `newer-key`, `offline` or `failed`, a `reason=` and the `version=` that will run.

**The generation.** `distro/image/installer-key` holds a number, written into each key by
`image/build.sh` and into each index by `publish.sh` (`installer_key=`). Raise it in the pull
request that makes `sherlockos-installer` need something a key of the generation before does not
have (a library, a tool, a firmware): older keys then keep their installer.

The bench's mirror holds this run's `sherlockos-installer` one release newer (`pkgrel` + 1, a mark
`/usr/share/sherlockos/installer-bench-update` beside its files): `sherlockos-install-auto` runs the
update from the mirror first, its output kept in `/run/sherlockos-installer-update.log` and copied to
the serial port after (never written there directly: the serial getty hangs the port up as it
starts, and a redirection that fails skips the command), and `install.sh` fails when the key did
not bring its installer up to date. `distro/packages/sherlockos/installer/tests/test-installer-update.sh` (`just test-update`)
tries the rest against a fake repository: an older installer never installed, one asking for a
newer key left, an index of another key or none.

### Beside Windows (ADR 0049, proposed)

| Step | What it does | Destroys data |
| --- | --- | --- |
| `check` | Also: the firmware's variables writable; the disk's EFI partition (lsblk's partitions put back under their disk by PKNAME, as it lists them flat without NAME; its type read from the table with `sfdisk --json`, and file systems with `blkid --probe`, when udev has not probed the disk yet), shared if it has 64 MiB free; BitLocker refused; `ntfsfix --no-action` refuses a hibernated volume (fast startup) or one to be checked, saying what to do in Windows; `ntfsresize --no-action` at the size asked; room for the image and 4 GiB | |
| `shrink` | `ntfsresize --size`, then `sfdisk -N` to the size rounded up to 1 MiB (the start stays), then `ntfsresize --info --force` (the shrink marks the volume for Windows' check at its next start) | yes |
| `partition` | In the largest free space: SherlockOS's own EFI partition first when Windows' is too full, then SherlockOS | |
| `bootloader` | The firmware's entry only: the fallback path stays Windows', marked in `/etc/sherlockos/grub-not-fallback` so that `sherlockos-grub-install` never writes it; each system `os-prober` finds on an EFI partition, and Windows' boot manager on the shared one in any case, gets an entry in `/efi/grub/other-systems.cfg`, which the menu reads last and `sherlockos-grub-config` never rewrites | |

The other steps are those of an erased disk.

Windows is refused, before anything is written, when it is hibernated, uses fast startup, is
marked for a check of its disk, or is encrypted by BitLocker: it must be shut down fully, fast
startup turned off (`ntfsfix --no-action`, then the dry run of `ntfsresize`, never forced). The
only `--force` is the read after SherlockOS's own shrink.

**For the user:** at the first start of Windows after the installation, Windows checks its disk
(chkdsk) once. This is normal: the shrink marks the volume for that check.

### Encrypted (ADR 0050, proposed)

`partition` adds a clear `/boot` (ext4, 1 GiB) before SherlockOS's partition; the step `encrypt`
makes that partition a LUKS2 container (Argon2id, AES-XTS) and opens it as
`/dev/mapper/sherlockos`, the passphrase on the standard input only; the system is written
inside. `configure` moves the image's `/boot` onto its partition (and `/etc/fstab`), adds the
`encrypt` hook before `filesystems` (`/etc/mkinitcpio.conf.d/zz-sherlockos-luks.conf`) and
`cryptdevice=UUID=…:sherlockos` to `/etc/kernel/cmdline`; `bootloader` gives
`sherlockos-grub-config` the clear `/boot` (`--boot-uuid`), so that the menu reads the kernels at
its top, GRUB being unable to open the container. The initramfs asks the passphrase, in the
splash once Plymouth's hook is there. A recovery key (eight groups of six digits) goes into a
second slot and is given once to the window (`{"event":"recovery-key"}`), which shows it on the
last page; it is never in the journal.

When the account's password changes, Control Room is to offer changing the disk's too: the two
are separate slots (ADR 0050).

## What an installation writes, and how it changes later

From the first beta of 2027.0.0, an installed system reaches every later release by its updates
(ADR 0052, proposed). Each item written outside a package is in one of three classes:

- **package**: a package owns it, or a package's hook writes it again at each update;
- **migration**: no package owns it; when the repository changes it, the pull request adds a
  migration (`distro/update/migrations/`, `docs/updates.md`) for the systems installed before;
- **never**: written once for this machine; an update may change its format through a
  migration, never its value.

The workflow Migrations refuses a pull request that changes the paths below without a migration or
a line `no-migration: <why>` (`distro/update/check-migrations.sh`).

**Written into the system image** by `distro/disk/build.sh` (the first installation of every
machine), most of it through the recipe it shares with the engine,
`distro/disk/sherlockos-install-recipe` (`docs/disk.md`):

| Item | Where | Class |
| --- | --- | --- |
| The packages of `distro/disk/packages.x86_64` | pacman's database | migration (a package added there is never installed on older systems: put it in the dependencies of `sherlockos-base`, or of a module's meta-package, instead: ADR 0060) |
| Subvolumes `@` (default), `@home`, `@log`, `@cache`, `@snapshots`, `@docker`, `@containerd` | btrfs | migration (one may be added; moving data needs care: `0009-containers` added the last two) |
| `/etc/fstab` | `@` | migration |
| `/etc/kernel/cmdline` | `@` | migration |
| `HOOKS` and `SNAPPER_CONFIGS` of `/etc/mkinitcpio.conf.d/sherlockos.conf` (then `mkinitcpio -P`) | `distro/disk/rootfs` | migration (to move into `sherlockos-boot`) |
| `/etc/conf.d/snapper`, `/etc/snapper/configs/root` | `distro/disk/rootfs`, snapper's template | migration |
| `/etc/default/grub-btrfs/config` (submenu, folders on `/efi/grub`) | edited in place; a `backup` file of `grub-btrfs` | migration |
| `/etc/pacman.conf` (`[sherlockos]`, the `Include` of the mirrorlists, `[multilib]` uncommented) | edited in place; a `backup` file of `pacman` | migration (`0010-multilib`) |
| `/etc/pacman.d/sherlockos-mirrors` and its folder `0` | then rewritten by `sherlockos-update` | package (`sherlockos-update`) |
| Units enabled: `snapper-timeline.timer`, `snapper-cleanup.timer`, `grub-btrfsd.service`, `greetd.service` | `/etc/systemd/system` | migration |
| The key's settings copied from `distro/image/profile/airootfs` (`recipe-files.sh`): `/etc/locale.gen`, `/etc/sudoers.d/10-wheel`, `/etc/resolv.conf`, NetworkManager and systemd-resolved enabled, `display-manager.service`, the boot marker and its unit | `@` | migration (the boot marker: to leave installed systems) |
| `/etc/locale.conf`, `/etc/vconsole.conf`, `/etc/X11/xorg.conf.d/00-keyboard.conf`, `/etc/localtime`, `/etc/hostname` | then rewritten by the installer | never (the user's choices) |
| The locales generated, the initramfs of both kernels | `locale-gen`, `mkinitcpio -P` | package (pacman's hooks build them again) |
| The migrations marked applied | `/var/lib/sherlockos/migration` | package (`sherlockos-migrate baseline`) |
| GRUB on the EFI partition (`EFI/BOOT/BOOTX64.EFI`, `/grub`), its menu | `grub-mkimage`, `sherlockos-grub-config` | package (GRUB written again when `grub` or `sherlockos-boot` changes, lot S-25) |

**Written by the engine** (`desktop/install-engine/src/run.rs`, `steps.rs`) on the machine:

| Step | Item | Class |
| --- | --- | --- |
| `partition`, `format-efi` | The GPT table, its two partitions, FAT32 labelled `SHERLOCKOS` | never |
| `identity` | btrfs's new UUID, read with the EFI partition's | never |
| `mount` | Those UUIDs written in `/etc/fstab`, `/boot/grub/grub.cfg`, `/etc/kernel/cmdline` | migration (the files' format) |
| `configure` | `/etc/hostname`, `/etc/locale.conf`, `/etc/vconsole.conf`, `/etc/X11/xorg.conf.d/00-keyboard.conf`, `/etc/localtime`, a new `/etc/machine-id`, the submenu's name in `/etc/default/grub-btrfs/config` | never |
| `configure` | Every migration marked applied (`sherlockos-migrate baseline`) | package |
| `account` | root locked; the user in `wheel`, with `/bin/bash` and the password hashed | never (a new group for users: migration, or a unit of a package, as `docker` given to the members of `wheel` by `sherlockos-containers`) |
| `keyring` | pacman's keyring of the machine, filled with the keys of the keyring packages | package (the keyring packages fill it again) |
| `drivers` | The packages the machine needs, and their files in `/var/cache/pacman/pkg` | package (systems installed before are offered them by `sherlockos-hardware-offer`) |
| `initramfs` | Both kernels' initramfs, with the chosen keyboard | package (pacman's hooks) |
| `initramfs` | `/etc/mkinitcpio.conf.d/zz-sherlockos-autodetect.conf`, `/etc/mkinitcpio.d/linux-lts.preset` | migration |
| `bootloader` | `grub-install`: `EFI/SherlockOS/grubx64.efi` with the firmware's entry « SherlockOS », the fallback `EFI/BOOT/BOOTX64.EFI` | package (GRUB written again by its hook with the same options, lot S-25); the firmware's entry: never |
| `finish` | `/var/log/sherlockos-install.log` | never |

| `bootloader`, beside Windows | `/efi/grub/other-systems.cfg`: an entry for each system `os-prober` found | never (a system added later: run `os-prober` again) |
| `bootloader`, beside Windows | `/etc/sherlockos/grub-not-fallback`: the fallback path is Windows' | never |

| `partition`, `encrypt`, encrypted | The clear `/boot` (ext4), the LUKS2 container, its recovery key in a second slot | never |
| `configure`, encrypted | `/boot` in `/etc/fstab`, `/etc/mkinitcpio.conf.d/zz-sherlockos-luks.conf`, `cryptdevice=` in `/etc/kernel/cmdline` | migration |
| `configure` | GRUB's password hash in `/etc/sherlockos/grub-password`, when the plan gives one | never |

## The system image

Since ADR 0055 the key carries no image: `just image` no longer puts the disk's partition into it,
and the engine installs from the network (« From the network » above). An older key that carries
`/usr/share/sherlockos/installer/system.img` (beta 1) still writes it.

## The test

```sh
just test-mirror
INSTALL_MIRROR=distro/tests/output/upgrade/drive.img just test-install distro/output/image/<file>.iso
```

**The bench's mirror** (ADR 0055): the virtual machine never reaches GitHub nor Arch's archive.
`just test-mirror` (`distro/tests/upgrade/prepare.sh`, in the Arch container) writes a drive
labelled `sherlockos-test`: this run's repository signed again by a throwaway key, as a release
behind an index of that key, as GitHub serves them; Arch's packages of the disk's list and the
databases of the date of `distro/arch/snapshot`, as the archive serves them (`arch/<date>/<repo>/os/x86_64`);
the key itself (`test.asc`, `test.fpr`, `test.gpg`). `INSTALL_MIRROR` gives it to the key read
only, after the target disk (`BOOT_MIRROR` of `boot.sh`). `sherlockos-install-auto` mounts it and
writes `/run/sherlockos-install/source.conf` with its `file://` addresses and the throwaway key,
which the engine trusts for that installation only. The upgrade test uses the same drive.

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
Windows' entry of GRUB's menu, which shows since there is another system (the keys End, Up and
Enter, pressed through QMP: « Réglages du firmware » comes last) to WINDOWS-OK.

`just test-install-encrypted <iso>` installs `encrypted.json`, then boots the disk: GRUB reads
the kernels on the clear `/boot`, and the splash asks the passphrase (it does not ask on the
serial port). The bench types it on the keyboard through QMP, as an AZERTY keyboard types it,
25 s after GRUB's menu and again every 20 s until `BOOT-OK` (`BOOT_KEYS_DELAY`,
`BOOT_KEYS_EVERY`).

`just test-install-hardware <iso> <bus> [vga]` (lot S-36) installs `erase.json` on a disk plugged
as real machines' are, then boots it alone plugged the same way: `nvme` (`/dev/nvme0n1`), `ahci`
(SATA on q35's controller, `/dev/sda`) or `usb` (`usb-storage` on an xHCI controller, `/dev/sda`),
the plan's target changed to match (`INSTALL_BUS`); with QEMU's standard VGA or `virtio`
(virtio-gpu, `INSTALL_VGA`). What it proves: the engine names the partitions of each kind of disk
(`nvme0n1p1`), the initramfs built on the key finds the disk when it is not virtio, and GRUB
starts from it. The bench takes `BOOT_DRIVE_BUS`, `BOOT_IMAGE_BUS` and `BOOT_VGA`
(`distro/tests/boot.sh`).

The CI job `install` (`.github/workflows/ci-distro.yml`, after `image`) runs the three first ones;
the job `install-hardware`, beside it, three more on their own machines: NVMe with virtio-gpu,
SATA, USB (one installation each, about the time of `test-install`), each from its own copy of the
bench's mirror (`just test-mirror`, `INSTALL_MIRROR`). `publish` waits for both. The serial logs
and screenshots are in the `install` artifact, kept 3 days. The test account is `bench`, full name
« Camille Martin », password `sherlock`: on the bench's disk only. `just test-journey` then logs in
with it on that disk (`docs/user-journey.md`).

## Not done yet

- The window saying that a newer key exists (`result=newer-key`), and offering to start again on
  the newer installer once the Wi-Fi is joined.

- The Wi-Fi networks listed on the network page (the window says to plug a cable for now).
- Beside an existing system: Windows found, NTFS shrunk (its own ADR), or free space; LUKS.
- The real machines: ASUS ROG Strix G17 G713IM, ASUS Zephyrus G14 (2024).
