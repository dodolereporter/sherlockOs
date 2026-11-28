# ADR 0050: Encrypting SherlockOS with LUKS, unlocked once at boot

- Status: proposed
- Date: 2026-11-29
- Lot: S-21 (the installer)

## Context

A laptop lost or stolen gives its disk to whoever holds it: GRUB's password (lot S-19) stops a
changed command line, not a disk read from another system. The author asks the installer to
offer encryption, ticked by default on a laptop, with a plain sentence: « Protège tes fichiers si
l'ordinateur est perdu ou volé ». The system's kernels live in `/boot` of the `@` subvolume
(ADR 0042), so whatever starts them must read the encrypted file system.

## Decision

**SherlockOS's partition becomes a LUKS2 container holding the same btrfs; GRUB unlocks it with
the passphrase, and a key file inside the initramfs lets the system mount it without asking
again.**

- **The container.** `cryptsetup luksFormat --type luks2 --pbkdf pbkdf2 --hash sha512`, AES-XTS
  (`aes-xts-plain64`, 512-bit key). PBKDF2, not Argon2id: GRUB 2.12 opens LUKS2 with PBKDF2 only.
  The system's image is written inside the opened container (`/dev/mapper/sherlockos`), so
  nothing of the system is ever written in clear.
- **The passphrase** is the account's password by default (one secret to remember), or one of
  its own; the window gives it to the engine on its standard input, inside the plan, which is
  never written on a disk.
- **GRUB** gets `GRUB_ENABLE_CRYPTODISK`'s modules (`cryptodisk`, `luks2`, `pbkdf2`, `gcry_*`) in
  its image, and its menu starts with `cryptomount -u <uuid>`: the passphrase is asked once, by
  GRUB, in the theme of lot S-19.
- **The initramfs** gets a key file (`/etc/cryptsetup-keys.d/sherlockos.key`, 4096 random bytes,
  root's only) added to the container's second slot, through `FILES`, and the `encrypt` hook
  before `filesystems` (the udev initramfs that grub-btrfs needs, `docs/disk.md`); the kernel's
  command line names the container and the key: `cryptdevice=UUID=<uuid>:sherlockos
  cryptkey=rootfs:/etc/cryptsetup-keys.d/sherlockos.key`. The key file is inside the encrypted
  `/boot`, so it is as safe as the data, and the passphrase is asked once, by GRUB.
- **Default.** Ticked when the machine is a laptop (`/sys/class/dmi/id/chassis_type` 8, 9, 10,
  14, 31 or 32, or a battery in `/sys/class/power_supply`), not ticked otherwise; always
  untickable. Beside Windows, only SherlockOS's partition is encrypted.

## Consequences

- One passphrase at boot, asked by GRUB: unlocking with PBKDF2 in GRUB takes a few seconds on
  the reference laptops (to measure), which is why the iteration time is set to 2 s.
- A forgotten passphrase loses the data: the window says so, and the passphrase stays the
  account's unless the user asks otherwise.
- `snapper rollback` and the updates (S-19) are unchanged: btrfs sees no difference.
- The splash of lot S-20 is not the one asking: GRUB does, before it.

## What would change our mind

- GRUB gaining Argon2id: the container would then use it.
- Unlocking in GRUB measured too slow on the reference laptops: `/boot` would move to a small
  clear partition, the initramfs asking the passphrase in the splash instead.
- TPM2 unlocking (systemd-cryptenroll) once Secure Boot is in (postponed).
