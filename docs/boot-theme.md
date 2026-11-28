# The boot menu's theme

`sherlockos-boot-theme` gives GRUB the look of the board `docs/design/planches/MenuBoot.dc.html`
(lot S-19): the background of the system screens with its two discs, the logo where the board has
Sherlock, the title « Que veux-tu démarrer ? », the entries as cards (the chosen one in cream),
the countdown as a green bar, and the keys to use. It works with the menu that
`sherlockos-grub-config` writes (`docs/disk.md`): GRUB's menu and modules are on the EFI
partition, and so is the theme.

## The menu

| Entry | Icon | What it starts |
| --- | --- | --- |
| « SherlockOS » | `boot-sherlockos.png` | `linux`, quietly, behind the splash |
| « Démarrage de secours (noyau LTS) » | `boot-secours.png` | `linux-lts`, every message shown. Its icon is close to SherlockOS's: its title tells them apart, since GRUB gives every entry the same colours |
| « Instantanés » | `boot-snapshot.png` | The submenu of grub-btrfs, once snapper took snapshots |
| The other systems | `boot-other-os.png` | Each system os-prober found, under its own name: Windows through its boot manager, a Linux system with its newest kernel |
| « Réglages du firmware » | `boot-firmware.png` | The UEFI settings, when the firmware can open them (`fwsetup`) |

The menu waits 3 s. As on a Mac, it does not show when SherlockOS is the only system and the last
boot reached the login screen: GRUB then waits one second on the background colour, and Escape,
F4 or Shift held shows the menu. GRUB writes `boot_success=0` in its environment block
(`/efi/grub/grubenv`) at each boot; `sherlockos-boot-done.service` writes `1` once the login screen
is started, then runs `sherlockos-boot-theme` again, which looks for the other systems.

The « SherlockOS » entry adds to the kernel's command line `quiet splash loglevel=3
rd.udev.log_level=3 systemd.show_status=auto vt.global_cursor_default=0
plymouth.ignore-serial-consoles nvidia-drm.modeset=1 nvidia-drm.fbdev=1` (`sherlockos_splash`, set
in `theme.cfg`): no text between the menu and the splash, and a screen on the NVIDIA card that
the splash can draw on. GRUB keeps the screen's mode for the kernel (`gfxpayload=keep`).

## Sharp text on every screen

GRUB cannot scale a theme: its fonts are pictures of a size. The theme is rendered twice, at
scale 1 and at scale 2, with fonts made by `grub-mkfont` from Inter (13, 17 and 34 px, and their
double) and JetBrains Mono for the command line. GRUB takes the screen's own mode
(`gfxmode=auto`). `sherlockos-boot-theme` chooses the scale from the preferred mode of the
connected screens, read in `/sys/class/drm`: 2 from 1600 lines (a 2560 by 1600 laptop, a 4K
screen), 1 below (1920 by 1080). `--scale` forces it.

## Files

| Path | Content |
| --- | --- |
| `distro/packages/sherlockos/boot-theme/render.sh` | Renders the theme at the build (`rsvg-convert`, `grub-mkfont`), before the workspace |
| `distro/packages/sherlockos/boot-theme/theme.cfg` | Sourced at the top of `grub.cfg`: scale, fonts, `gfxterm`, French, the splash's command line |
| `distro/packages/sherlockos/boot-theme/entries.cfg` | Sourced at its end: the other systems, the firmware, the hidden menu, `boot_success` |
| `distro/packages/sherlockos/boot-theme/sherlockos-boot-theme` | Copies the theme to `/efi/grub/sherlockos`, writes `settings.cfg` and `other-systems.cfg`, GRUB's French messages, `grubenv` |
| `distro/packages/sherlockos/boot-theme/icons/` | The author's icons, `boot-<entry>.png`, at 28 px (`1x/`) and 56 px (`2x/`) |
| `/usr/share/sherlockos/boot-theme/` | The rendered theme, in the package: `1x/` and `2x/`, each with its `theme.txt`, pictures, icons and fonts |

A pacman hook runs `sherlockos-boot-theme` when the package, `grub` or `os-prober` change. It does
nothing where `/efi/grub` does not exist (the install key, which boots with systemd-boot).

## The icons

The author's icons, `boot-sherlockos.png`, `boot-secours.png`, `boot-snapshot.png`,
`boot-other-os.png` and `boot-firmware.png`, are in `distro/packages/sherlockos/boot-theme/icons/`
at the size GRUB draws them: `1x/` at 28 px, `2x/` at 56 px. Each original was cut to its drawing
(the rounded square, without the margin around it), then reduced by averaging its pixels, and
written as a PNG without loss. To change one, replace both sizes under the same name.

## The test

The CI job `disk` boots the disk through GRUB with `BOOT_CAPTURES=1`: the bench takes a screenshot
every second (`capture-<second>.png` in the `disk-boot` artifact), the menu among the first. The
boot marker checks that the theme is on the EFI partition, that the command line holds `splash`
(the theme's `theme.cfg` ran), that GRUB wrote `boot_success=0` and that
`sherlockos-boot-done.service` then wrote `1`.

Not tried in the bench: a machine with another system (os-prober), the hidden menu (the bench
boots once), Escape and Shift, `fwsetup`.
