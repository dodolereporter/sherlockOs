# ADR 0050: Encrypting SherlockOS with LUKS, unlocked by the initramfs in the splash

- Status: proposed
- Date: 2026-11-29
- Lot: S-21 (the installer)

## Context

A laptop lost or stolen gives its disk to whoever holds it: GRUB's password (lot S-19) stops a
changed command line, not a disk read from another system. The author asks the installer to
offer encryption, ticked by default on a laptop, with a plain sentence: « Protège tes fichiers si
l'ordinateur est perdu ou volé ». The system's kernels live in `/boot` of the `@` subvolume
(ADR 0042).

Unlocking in GRUB was considered first and left: the passphrase is typed in GRUB's text prompt,
outside the theme; GRUB's PBKDF2 takes 10 to 30 seconds on a laptop, and GRUB opens LUKS2 with
PBKDF2 only, not Argon2id. The boot lot already draws a « Mot de passe du disque » field in the
Plymouth splash (#563).

## Decision

**SherlockOS's partition becomes a LUKS2 container (Argon2id) holding the same btrfs; `/boot`
stays clear on a partition of its own; the initramfs asks the passphrase, through the splash.**

- **Partitions.** EFI, then `/boot` (ext4, 1 GiB, both kernels and their initramfs), then the
  container. Beside Windows, the same two after Windows' shrink. The system's image is written
  inside the opened container (`/dev/mapper/sherlockos`): nothing of it is ever written in clear.
- **The container.** `cryptsetup luksFormat --type luks2 --pbkdf argon2id`, AES-XTS 512.
- **Boot.** `/boot` of the image moves to its partition (`/etc/fstab`), GRUB's menu reads the
  kernels there; the initramfs gets the `encrypt` hook before `filesystems`, after Plymouth's
  when the splash is installed, and the kernel's command line `cryptdevice=UUID=<uuid>:sherlockos`.
  GRUB's superuser (lot S-19) still guards editing the command line.
- **The passphrase** is the account's password by default (one secret to remember); the window
  gives it to the engine on its standard input, inside the plan, never written on a disk.
- **A recovery key**, eight groups of six digits, goes into a second slot; the engine gives it to
  the window once, which shows it on the last page to write down, as FileVault does. It is never
  in the journal.
- **Changing the password.** The account's password and the disk's are two slots that drift
  apart once one changes: Control Room's page of the account, when the password changes, offers
  to change the disk's too (`cryptsetup luksChangeKey`, through polkit), and says which one
  unlocks the disk otherwise. To build with Control Room's account page.
- **Default.** Ticked when the machine is a laptop (`/sys/class/dmi/id/chassis_type` 8, 9, 10,
  14, 31 or 32, or a battery in `/sys/class/power_supply`), not ticked otherwise; always
  untickable. Beside Windows, only SherlockOS's partitions change.

## Consequences

- One passphrase at each start, in the splash; Argon2id's cost is the kernel's, a second or so.
- `/boot` in clear can be altered by whoever holds the machine (a kernel or initramfs that
  records the passphrase). Without Secure Boot an encrypted `/boot` would not stop that either
  (GRUB itself is clear on the EFI partition); both are closed by Secure Boot, postponed.
- The kernels leave the btrfs snapshots: a snapshot booted from GRUB's « Instantanés » starts
  with the kernel of `/boot`, whose modules may not be the snapshot's. Rolling back across a
  kernel update needs the kernel package reinstalled after it: to handle with lot S-19.
- A forgotten password and a lost recovery key lose the data: the window says so.

## What would change our mind

- Secure Boot in place (unified kernel images signed): `/boot` could then live on the EFI
  partition and be trusted.
- TPM2 unlocking (systemd-cryptenroll), once Secure Boot is in.
