# Secure Boot and the TPM2

SherlockOS starts with Secure Boot when the user asks for it, with keys made for the machine,
and an encrypted disk can then open without its password, through the TPM2, as BitLocker does.
The decision, its reasons and its limits: ADR 0059. Nothing changes on a machine until
`sherlockos-secure-boot setup` runs.

## The tool

`sherlockos-secure-boot` (package `sherlockos-boot`, with `sbctl` and `gnupg`), as root:

| Command | What it does |
| --- | --- |
| `status` | `secure_boot` (on, off, unsupported), `setup_mode`, `chain` (set up here), `keys_enrolled`, `tpm2`, `encrypted`, `tpm2_token` |
| `setup` | From the firmware's Setup Mode: sbctl's keys (PK, KEK, db in `/var/lib/sbctl`), GRUB's OpenPGP key (RSA 4096, `/var/lib/sherlockos/secure-boot`, root's only), GRUB built with it, every file GRUB reads signed and checked, then the keys enrolled with Microsoft's (`sbctl enroll-keys --microsoft`) |
| `install-grub` | GRUB's image written again (see below); run by `sherlockos-grub-install` when the `grub` package changes |
| `sign` | Every file GRUB reads signed again when its signature is missing or does not check |
| `sign-file FILE` | `FILE.sig`, checked; a writer signs its new file before it renames it |
| `check` | Every signature checked; those that fail listed, exit 1 |
| `tpm-enroll` | The disk's key sealed in the TPM2 to PCR 7 (`systemd-cryptenroll --tpm2-pcrs=7`, a token already there replaced), the password read on standard input or asked; then `linux`'s initramfs built again |
| `tpm-remove` | The TPM2 token taken off (`systemd-cryptenroll --wipe-slot=tpm2`): the password at each start |
| `firmware-update` | `fwupdmgr update` run as root, after `tpm-bridge` when the disk has a TPM2 token (Control Room's « Installer » runs it through `pkexec`) |
| `tpm-bridge` | A temporary second TPM2 token, sealed to no PCR, unlocked by the first (`systemd-cryptenroll --unlock-tpm2-device=auto --tpm2-pcrs=`); its slot and boot are noted in `tpm2-bridge` |
| `tpm-reseal` | Run by `sherlockos-secure-boot-reseal.service` at the first start after the bridge: the token sealed again to the new PCR 7 and every older TPM2 token wiped, the bridge with them |

Control Room runs `setup`, `tpm-enroll` and `tpm-remove` through `pkexec` (polkit action
`org.sherlockos.secure-boot`, the administrator's password each time). `status` needs no
right: the marks of `/var/lib/sherlockos/secure-boot` are readable, GRUB's private key stays in
its `gnupg` folder, root's only.

Every command but `status`, `setup`, `tpm-enroll` and `tpm-remove` does nothing on a machine where `setup` never
ran, so that the hooks below can be installed everywhere.

Setup Mode: in the firmware's settings, « Clear Secure Boot keys » or « Reset to Setup Mode »
(the name changes with the maker). After `setup`, Secure Boot is turned on in the same settings
if the firmware did not turn it on by itself. The way back is the firmware's « restore factory
keys »: SherlockOS then no longer starts with Secure Boot on until `setup` runs again.

## The chain

| Step | Checked by | With |
| --- | --- | --- |
| GRUB (`EFI/SherlockOS/grubx64.efi`, `EFI/BOOT/BOOTX64.EFI` unless another system's) | The firmware | The db key (sbctl) |
| GRUB's modules | Built into its image by `grub-mkimage`: it loads none it needs from the disk | |
| `grub.cfg`, the theme, `grub-btrfs.cfg`, `other-systems.cfg`, the fonts, the translations, the modules' copies | GRUB (`check_signatures=enforce`, set by its built-in key) | GRUB's OpenPGP key, `<file>.sig` beside |
| The kernels | GRUB, then the firmware's `LoadImage` | Both keys |
| The initramfs | GRUB | GRUB's key |

`setup` and `sign` end with a `sync` of the EFI partition, of `/boot` and of the tool's state,
`sign-file` with one of its signature: the keys are enrolled only once every signature is on the
disk and grub-btrfs's path unit is enabled, and the mark of the enrollment is synced after it. A FAT partition
keeps its writes in memory for some seconds, and a machine stopped then (the bench's, right after
`setup`) started a signed GRUB that found no `grub.cfg.sig`: with `check_signatures=enforce` it
reads no menu and stops at its shell, without a word (lot S-31f).

`grubenv`, written at each start, is the one file GRUB reads unsigned (`load_env --skip-sig`).
The kernels and initramfs of `/boot` keep their signatures beside them, so that a snapshot copies
them with the kernels. Shim is not used (`--disable-shim-lock`).

## Who signs

| Writer | How |
| --- | --- |
| `sherlockos-grub-config` | `sign-file` on the new menu, both renamed |
| `sherlockos-boot-theme` | `sign` before the new theme replaces the old one, and after |
| `sherlockos-grub-install` | `install-grub` instead of `grub-install`, then `sign` |
| mkinitcpio | Its post hook, `/usr/lib/initcpio/post/sherlockos-secure-boot` |
| pacman | `zz-sherlockos-secure-boot.hook`, after sbctl's own `zz-sbctl.hook` (kernels, initcpio, GRUB, our themes) |
| grub-btrfs | `sherlockos-secure-boot-sign.path`, when `grub-btrfs.cfg` changes (enabled by `setup`) |

## The TPM2

`tpm-enroll` refuses unless Secure Boot is on with this machine's keys: PCR 7 would otherwise
seal a state anyone can reproduce. The initramfs of `linux` (systemd's, `docs/splash.md`) then
names the disk with `tpm2-device=auto` (the install hook `sherlockos-ask-password` reads the
token in the LUKS header when it builds): the disk opens alone while Secure Boot's state stays the
same, and the splash asks for the password when it changed (Secure Boot turned off, keys changed,
a dbx update). The rescue entry (`linux-lts`, busybox) always asks for the password. Run
`tpm-enroll` again after such a change.

## A firmware update does not kill the TPM unlock

A dbx (or other UEFI) update changes PCR 7: the token would stop opening the disk, and the
password would be asked until `tpm-enroll` runs again. As BitLocker suspends its protection, the
update goes through a one-start bridge (ADR 0059, addendum):

1. **Before** installing, `firmware-update` (Control Room's « Installer » for firmware, one
   password) opens the disk's header with the existing token and adds a second TPM2 token sealed
   to no PCR. The slot is noted in `/var/lib/sherlockos/secure-boot/tpm2-bridge`. If this fails,
   nothing is installed.
2. fwupd installs. A failed or empty update removes the bridge's slot at once.
3. At the **first start after**, the new PCR 7 does not match the first token, the bridge opens
   the disk: no password. `sherlockos-secure-boot-reseal.service` (shipped enabled, it runs only
   when the mark exists) seals a new token to this start's PCR 7, unlocked by the bridge, and
   wipes every older TPM2 token, the bridge included. If sealing fails, it removes the bridge
   alone; if even that fails, the mark stays and each start tries again, with a warning in the
   journal from the third.

What is automatic: the bridge, the re-sealing, the removal, and the failure cases above, for
firmware installed through Control Room (`firmware-update`). `sherlockos-update` only lists
firmware, it never installs it.

What is not: a dbx or firmware update done by something else (`fwupdmgr` typed in a terminal,
Windows Update, the firmware's own menu) changes PCR 7 with no bridge: the password is asked once
and `tpm-enroll` seals again. Clearing the keys to run `setup` again loses the token as well.

The cost, as with BitLocker's suspension: between the bridge and the next start, the disk opens
on this machine's TPM whatever the boot chain is (the token has no PCR). A machine stolen and
started in that window opens. The bridge exists for one start at most, and the window is closed
by the restart the update needs anyway: Control Room says that the firmware installs at the next
restart.

## The test

`distro/packages/sherlockos/boot/tests/test-secure-boot.sh` (`just test-update`), on any machine
with gpg, sbctl and GRUB stood in for: nothing done before `setup`, `setup` refused outside Setup
Mode, GRUB built with its key and signed at both paths, every file signed with real OpenPGP
signatures, the keys enrolled last with Microsoft's, a changed file found and signed again alone,
another system's fallback path left, the TPM refused without Secure Boot; the firmware bridge (a
token or none, the bridge before fwupd, the re-sealing at the next start and not before, a failed
update, a failing re-sealing), with `systemd-cryptenroll`, `cryptsetup` and `fwupdmgr` stood in for.

`just test-secure-boot` (`distro/tests/secure-boot.sh`, CI job `image`): the disk starts on
OVMF's Secure Boot firmware in Setup Mode (`BOOT_SECURE_BOOT=1` of `distro/tests/boot.sh`),
`setup` runs from the boot marker's test script; the disk starts again with Secure Boot on,
through GRUB with its key, to `BOOT-OK`, and `check` passes. The serial logs are in the
`disk-boot` artifact.

`just test-tpm` (`distro/tests/tpm.sh`, CI job `install`, after `just test-install-encrypted`):
that encrypted disk starts on OVMF's Secure Boot firmware with a TPM2 emulated by `swtpm`
(`BOOT_TPM` of `distro/tests/boot.sh`, its state kept between the starts): Secure Boot set up,
then the disk sealed with `tpm-enroll` (the password typed both times), then a start without any
key pressed to `BOOT-OK` (the boot marker accepts a disk the TPM2 opened), then, with the
firmware's variables back in Setup Mode (PCR 7 changed), the password asked in the splash and
typed. The serial logs are in the `install` artifact.

## Not done yet

- Control Room's « Sécurité » page and the installer's offer (ADR 0059): the tool is their
  backend.

## Limits of the second beta

- **Windows chainloaded by GRUB.** Under Secure Boot, GRUB checks the boot manager of Windows
  as any file it reads, and it has no signature of ours: its entry fails. Windows starts from the
  firmware's boot menu (F8 or Esc at power-on, depending on the maker), which checks it against
  Microsoft's certificates, kept in db. Signing it after checking its Authenticode signature, at
  each start since Windows' updates replace it, is left for later (ADR 0059).
- **NVIDIA's modules are not signed**: Arch's kernel enforces no module signature (ADR 0059).
