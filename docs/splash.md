# The splash

`sherlockos-plymouth` is plymouth's theme of SherlockOS (lot S-20). As on Fedora or Manjaro,
the maker's logo that the firmware shows at power-on (the ACPI BGRT image, ROG or ASUS on
the reference machine) stays on the screen, at the very place the firmware drew it: no flash
between the firmware and the splash. SherlockOS's logo (the ring and the word, the author's
picture) comes below it, and below both a discreet bar goes back and forth, after the board
`docs/design/planches/Demarrage.dc.html` (a green part of 84 px crossing a track of 220 by 5,
easing in and out, 2 s). Nothing blinks.

Without a firmware logo (none, or one the firmware marks invalid), the background is the one of
the system screens, `#0A1424`, with SherlockOS's logo and the bar.

The same screen shows at shutdown and reboot. When a disk asks for its LUKS password, a field in
the style of the login screen shows below the logos, with a lock and a cream dot per character.
Escape shows plymouth's details, as on any plymouth theme.

## Where

`sherlockos-plymouth` is a dependency of `sherlockos-desktop`: it reaches the systems installed
before it at their next update, with plymouth, whose files make mkinitcpio's own pacman hook build
the initramfs again. The migration `distro/update/migrations/0002-splash` builds it again when
that hook did not (plymouth was already there), unless the user chose another theme
(`docs/updates.md`). An update of the package leaves the theme the user chose.

The install key has the package too, with the desktop, and shows no splash: its command line
(archiso's systemd-boot) asks for none, and `zz-sherlockos-plymouth.conf` leaves the initramfs of
archiso's hooks as it is.

## How

The theme uses plymouth's own `two-step` plugin, whose firmware background reads
`/sys/firmware/acpi/bgrt` (`status`, `xoffset`, `yoffset`, the image) and draws the image where
the firmware put it, on black as the firmware does (`UseFirmwareBackground` in every mode). Our
logo is its `watermark.png`, centred at 72 % of the height, clear of a firmware logo centred on the screen (OVMF's is) with room between them: the author's laptop's logo (480 × 270 at 1920 × 1080) ends at 62.5 %, and at 63 % ours touched it (lot Q-111); the bar is its throbber, at 82 %; the
password's field takes the bar's place. A plymouth script cannot read the firmware's logo, which
is why the theme is not a script.

| File | What it is |
| --- | --- |
| `distro/packages/sherlockos/plymouth/sherlockos.plymouth` | The theme: places, colours, the firmware background |
| `distro/packages/sherlockos/plymouth/sherlockos-splash-initramfs.hook` | pacman hook: the initramfs built again (`mkinitcpio -P`) when the theme's files change and nothing else would rebuild it (lot Q-111) |
| `distro/packages/sherlockos/plymouth/watermark.png` | SherlockOS's wordmark (`assets/logo/sherlockos-wordmark.png`, `docs/boot-theme.md`) reduced to 320 px wide |
| `distro/packages/sherlockos/plymouth/render.sh` | The bar's 60 frames, the field, its dot and its lock, rendered at the build with `rsvg-convert` |
| `distro/packages/sherlockos/plymouth/plymouth-quit-sherlockos.conf` | `plymouth quit --retain-splash` |
| `distro/packages/sherlockos/sherlockos-plymouth.install` | Makes it plymouth's theme (`plymouth-set-default-theme`) |
| `distro/packages/sherlockos/plymouth/zz-sherlockos-plymouth.conf` | `plymouth` right after `udev` or `systemd` in `HOOKS`, before `encrypt` |

The pictures are drawn at 1x: on a screen plymouth counts as HiDPI (2560 by 1600 on 14 inches),
plymouth doubles them. The firmware's logo keeps its own pixels.

## From the firmware to the login screen without a flash

| Step | What keeps the screen still |
| --- | --- |
| GRUB | The menu hidden after a good boot (`docs/boot-theme.md`): GRUB then draws nothing, and the firmware's logo stays; when the menu shows, its mode is kept for the kernel (`gfxpayload=keep`) |
| Kernel | `quiet loglevel=3`, `vt.global_cursor_default=0`: no text, no cursor. The EFI stub is quiet too |
| initramfs | `plymouth` right after `udev` in `HOOKS` (see below), the graphics drivers from the `kms` hook; `rd.udev.log_level=3` |
| systemd | `systemd.show_status=auto`: only errors |
| Login screen | `plymouth-quit.service` quits with `--retain-splash` (a drop-in of the package): the splash stays until greetd's compositor draws over it, instead of the text console in between |

The command line is the one of the « SherlockOS » entry (`sherlockos_splash` in GRUB's
`theme.cfg`). It holds `plymouth.ignore-serial-consoles`, so that a serial console (the bench's)
does not take the splash's place.

## The disk's password

A root encrypted with LUKS is opened in the initramfs by the `encrypt` hook, placed before
`filesystems` (the installer, ADR 0050). For the password to be asked in the splash's style,
`plymouth` must come before `encrypt`: Arch's `encrypt` hook then asks through
`plymouth ask-for-password`. With a systemd initramfs, `sd-encrypt` asks through
`systemd-ask-password`, which plymouth answers the same way, as long as `plymouth` comes after
`systemd`.

The package guarantees the order whatever `HOOKS` the system sets, the installer's included:
`/etc/mkinitcpio.conf.d/zz-sherlockos-plymouth.conf`, read last (its name sorts after the
others), takes `plymouth` out of `HOOKS` and puts it back right after `udev` or `systemd`. The
expected order is therefore, on an encrypted installed system:

```
HOOKS=(base udev plymouth keyboard autodetect microcode modconf kms keymap block sherlockos-crypt-prompt encrypt filesystems grub-btrfs-overlayfs)
```

Arch's `encrypt` hook asks in English (« A password is required to access the sherlockos
volume »). The same drop-in puts `sherlockos-crypt-prompt` right before it (lot S-21h): its install
hook writes the question in the system's language, read from `LANG` in `/etc/locale.conf` when the
initramfs is built (« Mot de passe du disque chiffré », else « Password of the encrypted disk »);
its run hook, sourced by the init in the same shell as `encrypt`, defines a function `plymouth`
that puts that question in place of encrypt's in `ask-for-password` and passes everything else
to plymouth (`command plymouth`). Arch's hook stays Arch's own. Tested by
`distro/packages/sherlockos/plymouth/tests/test-crypt-prompt.sh` (`just test-update`).

The installer may write `HOOKS` with or without `plymouth`; it must not put `encrypt` before
`udev`. The boot marker checks the order on the disk, the order with `encrypt` added, and prints
whether Arch's `encrypt` hook asks through plymouth.

Arch's `encrypt` asks through plymouth when `plymouth --ping` answers, on the kernel's last
console otherwise. The run hook records which one it was (lot S-31) in one line of the kernel's
log, `sherlockos-crypt-prompt: asked=plymouth` or `asked=console`, the time since the kernel
started, the screens' connectors plymouth could draw on at that time (`card1-eDP-1:connected`)
and the kernel's consoles. Not in `/run`: busybox's `switch_root` leaves the initramfs's `/run`
behind. The hook has an empty `run_hook`: mkinitcpio lists a hook in the init's `HOOKS`, the
ones it sources, only when it has one, and without it the question stayed encrypt's own until
lot S-31. The boot marker prints the line, with the run hooks of the initramfs, and fails on
`asked=console`; on a machine, `sudo dmesg | grep sherlockos-crypt-prompt` says how the
last start asked.

## The initramfs of an installed machine

The image's initramfs is built in a container (`distro/disk/rootfs/etc/mkinitcpio.conf.d/sherlockos.conf`),
so it holds every driver: 120 MB, and each build of it warns about firmware missing for server
cards. The installer (lot S-31) makes it the machine's:

| Kernel | Initramfs | Why |
| --- | --- | --- |
| `linux`, the « SherlockOS » entry | `autodetect`: the machine's own drivers, as udev's `/sys` lists them when it is built; `keyboard` before it, so every keyboard's driver stays (a keyboard plugged later types the disk's password) | Small, fast to load and to build, no warning for others' firmware |
| `linux-lts`, « Démarrage de secours » | Every driver: its preset, `/etc/mkinitcpio.d/linux-lts.preset`, skips `autodetect` (`-S autodetect`) | The rescue entry starts after a change of hardware, or the disk moved to another machine; then `sudo mkinitcpio -P` makes `linux`'s for it |

`/etc/mkinitcpio.conf.d/zz-sherlockos-autodetect.conf` puts `keyboard autodetect` right after
`udev` (or `systemd`). Every build of `linux`'s initramfs (a kernel update, `mkinitcpio -P`)
detects the machine again. The build of `linux-lts`'s still warns about firmware missing for
server cards: those warnings are harmless. No `consolefont`: no font is set in
`/etc/vconsole.conf`, and the hook only warned; whoever sets `FONT=` adds it back.

The migration `0003-initramfs` does the same on systems installed before. The boot marker prints
both sizes and checks the order and the preset.

## NVIDIA

On a laptop whose screen is on the integrated card (the reference machine, the ASUS G14 in its
hybrid mode), the splash draws on `amdgpu` or `i915`, which the `kms` hook puts in the initramfs.
When the screen is on the NVIDIA card (a MUX switched to the dedicated card, a desktop), the
command line holds `nvidia-drm.modeset=1 nvidia-drm.fbdev=1`; the splash then draws once the
NVIDIA modules load, or on the firmware's framebuffer until they do. Putting the NVIDIA modules
in the initramfs belongs to the kernel set (J-10).

## The test

The CI job `image` boots the disk through GRUB with `BOOT_CAPTURES=1`: a screenshot every second
during the boot (the splash between the menu and the login screen), then the bench presses the
power button and takes the shutdown's (`shutdown-<second>.png`), all in the `disk-boot` artifact. QEMU's
firmware (OVMF) draws its own logo and publishes it as a BGRT, so the screenshots show the
placement under a firmware logo; the boot marker prints what `/sys/firmware/acpi/bgrt` holds. It
checks, on an installed system, that plymouth's theme is `sherlockos` and that it is in the
initramfs of `linux`.

The copies of the disk that `distro/tests/disk-variant.sh` writes for the boot menu's screenshots
add `bgrt_disable` to the command line: the one at 800 by 600 runs long enough to show the
splash without a firmware logo.

Tried in the bench: the LUKS password asked through plymouth (`just test-install-encrypted`,
`docs/installer.md`, the record above). Not tried: the reference machine's cards.
