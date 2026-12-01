# ADR 0059: Secure Boot with the machine's own keys, and the disk unlocked by the TPM2

- Status: accepted (by the author, 2026-11-30: GRUB with its OpenPGP check, systemd-boot with
  UKIs only if the CI shows that chain too fragile, said first; PCR 7 only, without a PIN, a PIN
  as a choice later; the disk's question in the system's language)
- Date: 2026-11-30
- Lot: S-31 (decisions of the author, 2026-11-30: Secure Boot of level 1 with `sbctl`, and the
  encrypted disk unlocked by the TPM2 as BitLocker does, both in the second beta)

## Context

SherlockOS is installed and runs with Secure Boot turned off, and an encrypted system (ADR 0050)
asks for the disk's password at every start. The author decided:

- **Secure Boot, level 1**: keys made for each machine with `sbctl`, enrolled once the firmware
  is in Setup Mode, guided; Microsoft's keys kept, so that Windows still starts beside; what boots
  signed, and signed again by the updates. Level 2 (a shim signed by Microsoft) is not decided.
- **The disk unlocked by the TPM2**, as BitLocker does: `systemd-cryptenroll --tpm2`, sealed to
  the state of the boot (PCR 7, and what keeps kernel updates from breaking it); the password and
  the recovery key stay as fallbacks; offered by the installer, and by Control Room for systems
  already installed, never by installing again; tested in the CI with OVMF's Secure Boot and
  `swtpm`.

What the reference laptop has (read on 2026-11-30): a TPM 2.0 (`/sys/class/tpm/tpm0`; Arch's
kernel has `TCG_TIS` and `TCG_CRB` built in), Secure Boot off and the firmware already in Setup
Mode (`SetupMode` = 1), the kernel's lockdown `none`, module signatures not enforced
(`MODULE_SIG=y`, no `MODULE_SIG_FORCE`), `libcryptsetup-token-systemd-tpm2.so` and `tpm2-tss`
installed.

What GRUB does under Secure Boot, read in its sources (2.12 and 2.14; Arch ships 2.16, to be
checked in the CI): with Secure Boot on, GRUB locks itself down (`grub_lockdown`). Kernels,
modules, fonts and chainloaded images must then be accepted by one of its checks ("verification
requested but nobody cares" otherwise). Without shim (`--disable-shim-lock`), the only one left
is GRUB's own OpenPGP check, enforced when a key is built into GRUB. Shim itself never checks the
initramfs, `grub.cfg` or the theme. Also, GRUB 2.12 starts a kernel through its EFI stub with the
firmware's `LoadImage`, which checks its signature against `db`.

So the usual recipe, `sbctl` signing GRUB and the kernel, is not a chain: `grub.cfg` on the FAT
EFI partition and the initramfs on the clear `/boot` (ADR 0050) can be changed by anyone who
starts another system (any shim signed by Microsoft) from a USB stick. Today that allows a planted
initramfs that records the password. With a TPM sealed to PCR 7 only, it would be worse: a
command line `init=/bin/sh` or a changed initramfs would get the disk's key handed over by the TPM,
without any password.

## Decision

**Secure Boot with the machine's own keys, a boot chain where GRUB checks every file it reads,
and a TPM2 token sealed to PCR 7, read by a systemd initramfs for `linux`; the rescue entry keeps
the password.**

### The keys

- `sbctl create-keys` on the machine: PK, KEK and db in `/var/lib/sbctl`, root's only, on the
  encrypted root. `sbctl enroll-keys --microsoft`: Microsoft's certificates stay in KEK and db
  (Windows' boot manager, and the option ROMs of graphics cards, which a firmware without them
  may refuse to start). Never enrolled without them.
- Enrolling needs Setup Mode. Control Room reads `SetupMode`; otherwise it explains how to clear
  the keys in the firmware, and restarts into it (`systemctl reboot --firmware-setup`). Once
  enrolled, Secure Boot is turned on in the firmware if it did not turn on by itself.

### A chain where GRUB checks everything

GRUB stays (ADR 0042: the theme, the snapshots, Windows beside), checking files itself:

- **GRUB**: one EFI image with every module it uses built in (locked down, it loads none from the
  disk), an OpenPGP public key built in (`grub-install --pubkey`), so that it enforces
  `check_signatures`. The image is signed with the db key (`sbctl sign`), at both of its paths
  (the firmware's entry and `EFI/BOOT/BOOTX64.EFI`).
- **What GRUB reads** has a detached signature (`<file>.sig`) made with a second key, OpenPGP
  RSA 4096, root's only on the encrypted root: `grub.cfg`, `other-systems.cfg`, the theme
  (`theme.cfg`, `entries.cfg`, `theme.txt`, pictures, fonts), `grub-btrfs.cfg`, the kernels and
  their initramfs. `grubenv`, which changes at each start, is read with `load_env --skip-sig`.
- **The kernels** are signed twice: OpenPGP for GRUB, and with the db key for the firmware's
  `LoadImage`.
- **Each writer signs what it writes**: `sherlockos-grub-config`, `sherlockos-grub-install`,
  `sherlockos-boot-theme`, the path unit of `grub-btrfs.cfg` (each snapshot), a post hook of
  mkinitcpio, sbctl's pacman hook for the EFI files. It writes the signature, checks it with
  `gpgv`, and only then replaces the file, as `sherlockos-grub-install` already does (lot S-25):
  GRUB refuses a file whose signature is wrong.
- **Windows** (ADR 0049): its boot manager, chainloaded by GRUB, needs a signature of ours too,
  and Windows' updates replace it. At each start, SherlockOS checks Microsoft's Authenticode
  signature of `bootmgfw.efi` (`sbverify`) before signing it again. The firmware's boot menu
  always starts Windows directly.
- **NVIDIA's modules are not signed** at this level. Arch's kernel enforces no module signature
  and is not locked down under Secure Boot, so a signature with the db key would change nothing.
  Signed modules would need a key in the kernel's keyring, or MOK through shim (level 2).

### The TPM2

- **The token**: `systemd-cryptenroll --tpm2-device=auto --tpm2-pcrs=7`, in a LUKS2 slot of its
  own. The password's slot and the recovery key's stay.
- **PCR 7 only.** It measures Secure Boot's state and the certificates that checked what started
  (our db key for GRUB; Microsoft's for another system's shim). Since GRUB starts only files the
  machine signed, PCR 7 means "this machine starting its own, unchanged SherlockOS". Kernel,
  initramfs, GRUB and menu updates do not change it. It changes when Secure Boot is turned off,
  the keys change, or the firmware's forbidden list (dbx) is updated (fwupd, Windows Update): the
  splash then asks for the password, and Control Room offers to seal again. PCR 4, 8, 9 and 11
  change at each update and would need predicting (`systemd-pcrlock`): left out.
- **What it protects**: as BitLocker without a PIN, the machine starts alone up to the login
  screen; the data is then protected by the login and the lock screen. A PIN
  (`--tpm2-with-pin`) can come later as a choice.
- **Only with our keys enrolled and Secure Boot on**: otherwise PCR 7 would seal a state anyone
  can reproduce, and Control Room refuses.

### What the TPM imposes on the initramfs

Arch's busybox `encrypt` hook cannot use a TPM2 token: it gives `cryptsetup open` the password
on `--key-file=-` and never tries tokens. TPM2 unlocking therefore needs the systemd initramfs
for `linux`: `systemd`, `sd-vconsole` and `sd-encrypt` instead of `udev`, `keymap` and `encrypt`;
`rd.luks.name=<uuid>=sherlockos` instead of `cryptdevice=`; `/etc/crypttab.initramfs` with
`tpm2-device=auto`. `plymouth` comes after `systemd`, as `zz-sherlockos-plymouth.conf` already
does, and `systemd-cryptsetup` asks through plymouth when the TPM refuses.

What that change breaks, and how it is replaced:

| Today (busybox) | With the systemd initramfs |
| --- | --- |
| `grub-btrfs-overlayfs`: a snapshot started read-only with a layer in memory | systemd's own `systemd.volatile=overlay`, added to the snapshots' entries (`GRUB_BTRFS_SNAPSHOT_KERNEL_PARAMETERS`) |
| `sherlockos-crypt-prompt`: the question in the system's language | `systemd-cryptsetup` asks in English only (« Please enter passphrase for disk… »). A small password agent of ours in the initramfs, in place of `systemd-ask-password-plymouth` for the disk, asks plymouth the question in the system's language (English by default, French when chosen) and answers through `systemd-reply-password` |
| `/run/sherlockos-crypt-prompt` (lot S-31) | The initramfs's journal, kept by `systemd-journald` |
| `cryptdevice=` | `rd.luks.name=`; a migration changes `/etc/kernel/cmdline` |

The busybox route with `cryptsetup`'s token plugin, tried by a hook of ours before `encrypt`, is
left: nobody maintains it, and the plugin needs `libsystemd-shared` all the same.

**The rescue entry keeps the busybox initramfs and the password.** `linux-lts`, which already has
an initramfs of its own with every driver (lot S-31), keeps today's hooks. A systemd initramfs
that breaks never leaves the machine unable to start: on an encrypted system the kernels are on
the clear `/boot`, outside the snapshots (ADR 0050), so no snapshot would help.

### Where the user turns it on

- **Control Room, a « Sécurité » page** (after the Updates page's lots): Secure Boot's state
  (off, Setup Mode, on with our keys, on with other keys), « Activer le Secure Boot » (keys,
  signatures, enrollment, restart), « Déverrouiller le disque avec la puce TPM » (asks the disk's
  password once, through a polkit helper), the token's state, « Sceller de nouveau » after a
  change of PCR 7, a reminder of the recovery key. Sherlock reaches the same functions; the
  enrollment of keys is an action with the reinforced consent.
- **The installer**: when the firmware is in Setup Mode, « Activer le Secure Boot » (the keys made
  and enrolled, everything signed); when there is a TPM2 and the disk is encrypted,
  « Déverrouiller avec la puce TPM » is prepared. The token itself is sealed at the first start
  with Secure Boot on: the first session asks for the disk's password once. The installer never
  keeps the password.
- **Installed systems**: the update brings the tools (`sbctl`, the signing hooks) and changes
  nothing else until the user turns it on in Control Room. No installation again.

### The CI

OVMF's Secure Boot firmware (`OVMF_CODE_4M.secboot.fd`, its variables in Setup Mode, and with
Microsoft's keys) and `swtpm` (`-tpmdev emulator`, `tpm-crb`). The bench gains:

- an installation from Setup Mode with Secure Boot and the TPM, then a start to `BOOT-OK` without
  any key pressed;
- a `grub.cfg` changed without a signature, then a kernel without one: GRUB refuses (its error on
  the serial port);
- Secure Boot turned off in the variables: the password asked in the splash, typed, `BOOT-OK`;
- the upgrade test with a kernel update: still without any key pressed;
- a snapshot's entry, read-only with `systemd.volatile=overlay`; the rescue entry with the
  password.

### In lots

1. `sbctl`, GRUB with its OpenPGP key and the signed files, the writers that sign; the CI with
   OVMF's Secure Boot.
2. Control Room's « Sécurité » page: the state and the enrollment.
3. The systemd initramfs for `linux` (the French agent, the snapshots), the rescue entry on
   busybox, its migration.
4. The TPM2 token, its page, the CI with `swtpm`.
5. The installer.

### The language

SherlockOS is in English by default, like every system; French is chosen at the installation and
in Control Room (decision of the author, 2026-11-30). Everything of the boot follows the system's
language, English when none is chosen: the disk's question (the agent above, and
`sherlockos-crypt-prompt` on the rescue entry), GRUB's messages and entries (`set lang` of
`theme.cfg`), the splash.

## Consequences

- A start with nothing to type, on a machine whose boot chain is its own and checked from the
  firmware to the initramfs and the command line.
- Each file GRUB reads must be signed by whoever writes it: one writer that forgets, and GRUB
  refuses it (the menu, a snapshot's entry). The boot marker checks every signature, and each
  writer checks its signature before replacing a file.
- The keys live on the machine: root on the running system can sign anything. Secure Boot here
  protects the machine at rest, not against its own administrator.
- A dbx update (fwupd, Windows Update) asks for the password once, until the token is sealed
  again, unless it goes through Control Room (see the addendum below).
- **Beside Windows with BitLocker**: enrolling our keys changes PCR 7 for Windows too, which then
  asks for its own recovery key once. The installer refuses a BitLocker volume, but Windows may
  turn on its device encryption later: the « Sécurité » page says so before enrolling.
- Some firmwares misbehave with keys other than their maker's; Microsoft's kept make that rare.
  The way back is the firmware's « restore factory keys », which the page names.
- The disk's question loses Arch's busybox path on `linux` (two initramfs flavours to test, one
  per kernel), and the record of lot S-31 becomes a journal entry.

## What would change our mind

- GRUB's OpenPGP chain proving fragile in the CI (a file no writer signs, GRUB 2.16 behaving
  otherwise): systemd-boot with signed unified kernel images (UKI) and a PCR 11 policy signed for
  each kernel, giving up GRUB's theme and its snapshots' menu.
- A shim signed by Microsoft (level 2): the key would start with Secure Boot on, and modules
  could be signed through MOK.
- `grub-btrfs` or Arch's `encrypt` supporting the systemd initramfs, or TPM2 tokens, upstream.

## Addendum: firmware updates and the TPM2 token (lot S-31g)

A dbx update installed from Control Room left the author's disk asking for its password, with a
token that no longer opened. Decision: like BitLocker's suspension, `sherlockos-secure-boot
firmware-update` adds a temporary TPM2 token sealed to no PCR (`systemd-cryptenroll
--unlock-tpm2-device=auto --tpm2-pcrs=`, available since systemd 248, checked on 262) before fwupd
installs; at the first start after, `sherlockos-secure-boot-reseal.service` seals a new token to the
new PCR 7, unlocked by the bridge, and wipes every older TPM2 token in the same command
(`--wipe-slot=tpm2`). The bridge is removed alone if sealing fails, and again at each start if
even that fails. No password is typed, none is stored, and the LUKS password and recovery slots
are never touched.

Consequences: the disk opens on this TPM without PCR between the bridge and the next start (the
window BitLocker's suspension has too); Control Room says that the firmware installs at the next
restart. Not covered: an update installed by something else than Control Room, and our own keys
changed by running `setup` again (Setup Mode clears the TPM's state anyway): the password once,
then `tpm-enroll`. Details: `docs/secure-boot.md`.
