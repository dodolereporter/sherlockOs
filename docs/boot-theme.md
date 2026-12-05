# The boot menu's theme

`sherlockos-boot-theme` gives GRUB the look of the board `docs/design/planches/MenuBoot.dc.html`
(lot S-19): the background of the system screens with its two discs, SherlockOS's wordmark where the board has
Sherlock, the title « Que veux-tu démarrer ? », the entries as cards (the chosen one in cream),
the countdown, as a line of text and a thin bar that empties, and the keys to use. It works with the menu that
`sherlockos-grub-config` writes (`docs/disk.md`): GRUB's menu and modules are on the EFI
partition, and so is the theme.

## The menu

| Entry | Icon | What it starts |
| --- | --- | --- |
| « SherlockOS » | `boot-sherlockos.png` | `linux`, quietly, behind the splash |
| « Démarrage de secours (noyau LTS) » | `boot-secours.png` | `linux-lts`, every message shown. Its icon is close to SherlockOS's: its title tells them apart, since GRUB gives every entry the same colours |
| « Instantanés » | `boot-snapshot.png` | The submenu of grub-btrfs, once snapper took snapshots |
| The other systems | `boot-other-os.png` | Each system the installer found beside SherlockOS (ADR 0049), under its own name: Windows through its boot manager. They are in `/efi/grub/other-systems.cfg`, which only the installer writes |
| « Réglages du firmware » | `boot-firmware.png` | The UEFI settings, when the firmware can open them (`fwsetup`) |

The menu shows at every start and waits 3 s, whether SherlockOS is alone or beside other systems
and whether the last boot reached the login screen or not (before lot Q-160 it stayed hidden after
a good boot). GRUB writes `boot_success=0` in its environment block (`/efi/grub/grubenv`) at each
boot; `sherlockos-boot-done.service` writes `1` once the login screen is started, then runs
`sherlockos-boot-theme` again. The menu no longer reads it; it stays as a record of the last boot.

The « SherlockOS » entry adds to the kernel's command line `quiet splash loglevel=3
rd.udev.log_level=3 systemd.show_status=auto vt.global_cursor_default=0
plymouth.ignore-serial-consoles plymouth.use-simpledrm nvidia-drm.modeset=1 nvidia-drm.fbdev=1` (`sherlockos_splash`, set
in `theme.cfg`): no text between the menu and the splash, and a screen on the NVIDIA card that
the splash can draw on. GRUB keeps the screen's mode for the kernel (`gfxpayload=keep`).

## The language

The menu follows the system's language (lot S-31d, ADR 0059): English by default, like the rest of
SherlockOS, French when it was chosen at the installation or in Control Room.
`sherlockos-boot-theme` reads `LANG` in `/etc/locale.conf` and writes `sherlockos_lang` (`en` or
`fr`) into `settings.cfg`. `theme.cfg` then sets GRUB's `lang` (its own messages, `fr.mo` beside
the theme), the entries' names (`sherlockos_rescue_title`, `sherlockos_snapshots_title`,
`sherlockos_firmware_title`, in English in `grub.cfg` by default), and the theme: `theme.txt` in
English, `theme.fr.txt` with the French texts (`render.sh`, `texts_en` and `texts_fr`). A language
changed in Control Room shows once `sherlockos-boot-theme` ran again, after the next start that
reaches the login screen. The names in this page are the French ones.

| English | French |
| --- | --- |
| What do you want to start? | « Que veux-tu démarrer ? » |
| Rescue start (LTS kernel) | « Démarrage de secours (noyau LTS) » |
| Snapshots | « Instantanés » |
| Firmware settings | « Réglages du firmware » |

`distro/packages/sherlockos/boot-theme/tests/test-boot-theme.sh` (`just test-update`) checks the
language read and the French texts.

## Sharp text on every screen

GRUB cannot scale a theme: its fonts are pictures of a size. The theme is rendered three times:
at scale 1 and at scale 2, with fonts made by `grub-mkfont` from Inter (13, 17 and 34 px, and
their double) and JetBrains Mono for the command line, and a compact one for small screens (one
column in proportions of the screen, 12, 15 and 24 px, no wordmark).

GRUB's `auto` mode is the firmware's, which on many laptops is not the panel's own: the picture is
then stretched by the panel and looks soft. `sherlockos-boot-theme` reads the panel's native mode
(the first, preferred mode listed in `/sys/class/drm/card*-*/modes` of the internal screen,
`eDP`, `LVDS` or `DSI`, else of the first connected one) and writes `set gfxmode=<native>,auto` in
`settings.cfg`: GRUB takes the native mode when the firmware offers it, and falls back to `auto`
when it does not. Nothing is read where there is no display (the build of an image), and the
mode stays `auto`. The scale follows the same mode: 2 from 1600 lines (a 2560 by 1600 laptop, a
4K screen), 1 below. `--scale` and `--gfxmode` force them; the bench's disk asks for 1920 by 1080.
`SHERLOCKOS_DRM_DIR` points the script at a stand-in for `/sys/class/drm` (the tests').

### The selection and the countdown

The entries are cards filled by a faint white (4 %) with a 1 px outline, the chosen one in cream
with a slightly larger radius (nine-piece pictures rendered at the scale, `item_*.png` and
`select_*.png`). The countdown is a text (« Starting automatically in 3 s ») and, above it, a
`progress_bar` with the same `__timeout__` id: a pill of 10 px (at scale 1) whose track
(`bar_*.png`, faint white) and fill (`hl_*.png`, the board's green `#85C595`) are nine-piece
pictures of one shape, the fill laid over the track (`highlight_overlay`), so that its end stays rounded as it shrinks. The icons are the
author's, reduced by area averaging from 1254 px pictures (`The icons` below); they are not
resampled again.

### The hand over to the splash

GRUB cannot animate, so the menu does not try to: the chosen entry keeps the screen's mode for the
kernel (`gfxpayload=keep`), and the terminal's background is `#0A1424`, the colour of the splash
(`BackgroundStartColor` of `sherlockos.plymouth`). The menu goes away, the screen is that one flat
colour, then plymouth draws the splash on it: no mode change and no other colour in between. The
panel's native mode makes the framebuffer plymouth takes (`simpledrm`) the panel's own, so the
splash is as sharp as the menu.

GRUB has no variable for the screen's size, yet many machines start it at 800 by 600 or 1024 by
768 (an old firmware, a projector, a virtual machine). So, when the menu shows, `entries.cfg`
tries the themes from the largest: each folder has a probe font, whose characters (28 by 62 px at
scale 1) are too big for GRUB to open its graphical terminal on a screen smaller than 1120 by 744
(40 columns and 12 rows at least). The first theme whose terminal opens is used, the compact one
otherwise; if even that one cannot open, GRUB's own text menu stays on the firmware's console,
never a black screen.

## The serial port

The menu also shows on the first serial port, for the QEMU bench, which reads « GNU GRUB » there.
GRUB knows a terminal named `serial` only once the `serial` command found a UART, and
`terminal_output` refuses the whole command when it names a terminal it does not know. So
`grub.cfg` adds the serial terminal (`terminal_output --append serial`) only when `serial`
succeeded, and says so in `sherlockos_serial`; GRUB prints « serial port `com0' isn't found » on
screen when `serial` fails, even inside an `if`, so `grub.cfg` runs `serial` only when the
firmware's SMBIOS system manufacturer is `QEMU` (`smbios --type 1 --get-string 4`), never on a real
machine (lot Q-156); `theme.cfg` starts the graphical terminal alone,
then appends the serial one when there is one (lot S-31b). Before, a machine without a serial
port (the reference laptop, most laptops) never got the theme: `terminal_output gfxterm serial`
failed, and GRUB's text menu stayed. The bench always has a serial port and cannot show that
case; `grub-script-check` reads both files.

## Files

| Path | Content |
| --- | --- |
| `distro/packages/sherlockos/boot-theme/render.sh` | Renders the theme at the build (`rsvg-convert`, `grub-mkfont`), before the workspace |
| `distro/packages/sherlockos/boot-theme/theme.cfg` | Sourced at the top of `grub.cfg`: scale, fonts, `gfxterm`, French, the splash's command line |
| `distro/packages/sherlockos/boot-theme/entries.cfg` | Sourced at its end: the other systems (`/efi/grub/other-systems.cfg`, counted in `sherlockos_others`), the firmware, the start of the themed menu |
| `distro/packages/sherlockos/boot-theme/sherlockos-boot-theme` | Copies the theme to `/efi/grub/sherlockos`, writes `settings.cfg`, GRUB's French messages, `grubenv` |
| `distro/packages/sherlockos/boot-theme/sherlockos-backlight-save` | Saves the panel's brightness in `grubenv` (`sherlockos_backlight`, steps of 5); `theme.cfg` gives it to the kernel as `sherlockos.backlight=` and the initramfs sets it before the splash (`docs/splash.md`, "The backlight") |
| `distro/packages/sherlockos/boot-theme/icons/` | The author's icons, `boot-<entry>.png`, at 28 px (`1x/`) and 56 px (`2x/`) |
| `/usr/share/sherlockos/boot-theme/` | The rendered theme, in the package: `1x/` and `2x/`, each with its `theme.txt`, pictures, icons and fonts |

A pacman hook runs `sherlockos-boot-theme` when the package or `grub` change. It does
nothing where `/efi/grub` does not exist (the install key, whose menu is made by its build).

## The install key's menu

The key boots GRUB too (archiso's `uefi.grub` boot mode, ADR 0055), with the same theme:
`distro/image/build.sh` takes it from this run's `sherlockos-boot-theme` and puts it beside the
key's menu, `distro/image/profile/grub/grub.cfg` (`/boot/grub/sherlockos` on the key). The key is
in English (lot S-21s): its entries, and GRUB's own messages, whose translation it does not carry. GRUB's binary is archiso's, with every module inside: the menu loads those it
needs, then reads the theme from the key. The key does not know the screen: the 2x theme is tried
first, then 1x, then the compact one. Its entries: « Install SherlockOS », « Fallback boot (LTS
kernel) » while the key has two kernels, « Firmware settings »; 5 s, always shown. The serial port
is added only when the machine has one, as on an installed system (« The serial port » below).

## The wordmark

SherlockOS's wordmark, the ring and « SherlockOS », is the author's picture, cut out of its black
background and kept in one place for every screen that shows it (GRUB, the splash, the
installer): `assets/logo/sherlockos-wordmark.png`, light letters for a dark background, and
`assets/logo/sherlockos-wordmark-dark.png`, letters `#14233B` for a light one (1847 by 429, the
identity's colours, transparent around the drawing). Each pixel was taken as one of the drawing's
three colours over black: its alpha is how much of that colour it holds, so that no dark halo
stays around the ring or the letters. GRUB takes it reduced to 260 and 520 px wide
(`boot-theme/wordmark-1x.png`, `wordmark-2x.png`).

## The icons

The author's icons, `boot-sherlockos.png`, `boot-secours.png`, `boot-snapshot.png`,
`boot-other-os.png` and `boot-firmware.png`, are in `distro/packages/sherlockos/boot-theme/icons/`
at the size GRUB draws them: `1x/` at 28 px, `2x/` at 56 px. Each original was cut to its drawing
(the rounded square, without the margin around it), then reduced by averaging its pixels, and
written as a PNG without loss. To change one, replace both sizes under the same name.

## Security

Without a lock, anyone at the keyboard could press `e` in the menu, add `init=/bin/bash`,
`rd.break` or `systemd.unit=rescue.target` to the command line, and get a root shell; or press
`c` for GRUB's console, which reads every file system. So:

- GRUB has a superuser, `sherlockos` (`set superusers`, exported so that the submenus keep it).
  Editing an entry and the console ask for the administrator's password: `password_pbkdf2`, with
  the PBKDF2 hash that `grub-mkpasswd-pbkdf2` gives.
- The hash is in `/etc/sherlockos/grub-password`, root's only (0600), and `sherlockos-grub-config`
  copies it into `/efi/grub/grub.cfg` (the EFI partition is root's only once mounted). The
  installer (S-21) derives it from the administrator's password the user chooses; the password
  itself is never written on the disk. `sherlockos-grub-config` refuses a file others can read, or
  that does not hold such a hash.
- Without the file (the bench's disk), nobody can edit an entry nor open the console: GRUB asks
  for a password that does not exist.
- The entries that boot a system do so without the password (`--unrestricted`): « SherlockOS »,
  « Démarrage de secours », « Instantanés » and the snapshots inside it, the other systems. grub-btrfs
  writes its entries restricted and has no setting for it: `sherlockos-grub-btrfs-unrestricted`,
  run by a path unit each time `grub-btrfs.cfg` changes, adds `--unrestricted` to them.
  « Réglages du firmware » stays restricted.
- root is locked (`passwd -l root`): no root login, and the rescue and emergency targets, which
  go through `sulogin`, give no shell. Administrators use `sudo` with their own password.

The boot marker checks that `grub.cfg` sets and exports `superusers`, that every entry but the
firmware's is `--unrestricted`, that root is locked and that the rescue and emergency units run
`sulogin`.

What it does not protect: anyone with the machine in hand can boot another system from a USB
stick, or take the disk out, and read everything on it that is not encrypted. Only LUKS protects
the data (the splash of lot S-20 asks for its password); Secure Boot, which would refuse a
GRUB or a kernel that is not ours, comes later. mkinitcpio still opens a shell without a password
when the root file system cannot be mounted at all: reaching it takes a broken disk, not a
command line, since the command line can no longer be edited.

## The test

The CI job `disk` boots the disk through GRUB with `BOOT_CAPTURES=1`: the bench takes a screenshot
every second (`capture-<second>.png` in the `disk-boot` artifact), the menu at 1920 by 1080 among
the first. Then `distro/tests/disk-variant.sh` writes copies of the disk with GRUB at 800 by 600,
1024 by 768 and 1920 by 1080 and a stand-in Windows entry (never booted), that the bench starts
for screenshots only (`BOOT_CAPTURE_ONLY=1`, `boot-disk-<size>/`). The boot marker checks that the
theme is on the EFI partition, that the command line holds `splash` (the theme's `theme.cfg` ran),
that GRUB wrote `boot_success=0` and that `sherlockos-boot-done.service` then wrote `1`.

Tried in the bench: SherlockOS installed beside a stand-in Windows, the menu shown and Windows started from it (`just test-install-beside`, `docs/installer.md`). Not tried: `fwsetup`.
