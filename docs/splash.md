# The splash

`sherlockos-plymouth` is plymouth's theme of SherlockOS (lot S-20), after the board
`docs/design/planches/Demarrage.dc.html`: on the background of the system screens (`#0A1424` and
its two discs), the logo floats in its disc (up 8 px and back in 4.5 s), a cream dot circles the
disc's green ring as a magnifying glass searching (6 s a turn), and the bar's green part goes
back and forth below (1.8 s), with « Échap pour voir le détail du démarrage ». Escape shows
plymouth's details, as on any plymouth theme. Every movement eases in and out; nothing blinks.

The same screen shows at shutdown and reboot, without the hint. When a disk asks for its LUKS
password, the bar gives way to a field in the style of the login screen (« Mot de passe du
disque », a cream dot per character).

The theme is a plymouth script (`sherlockos.script`). It draws no text itself: the two texts are
pictures rendered at the build with Pango and Inter, so that no font has to be in the initramfs.
The pictures exist at 1x and 2x; the script scales the nearest to the screen, from the board's
1440 by 900 (1.2 on a 1920 by 1080 screen, 1.8 on 2560 by 1600).

## From GRUB to the login screen without a flash

| Step | What keeps the screen still |
| --- | --- |
| GRUB | The screen's own mode, kept for the kernel (`gfxpayload=keep`), its background colour; the menu hidden after a good boot (`docs/boot-theme.md`) |
| Kernel | `quiet loglevel=3`, `vt.global_cursor_default=0`: no text, no cursor. The EFI stub is quiet too |
| initramfs | `plymouth` right after `udev` in `HOOKS` (`distro/disk/rootfs/etc/mkinitcpio.conf.d/sherlockos.conf`), the graphics drivers from the `kms` hook; `rd.udev.log_level=3` |
| systemd | `systemd.show_status=auto`: only errors |
| Login screen | `plymouth-quit.service` quits with `--retain-splash` (a drop-in of the package): the splash's last picture stays until greetd's compositor draws over it, instead of the text console in between |

The command line is the one of the « SherlockOS » entry (`sherlockos_splash` in GRUB's
`theme.cfg`). It holds `plymouth.ignore-serial-consoles`, so that a serial console (the bench's)
does not take the splash's place.

## NVIDIA

On a laptop whose screen is on the integrated card (the reference machine, the ASUS G14 in its
hybrid mode), the splash draws on `amdgpu` or `i915`, which the `kms` hook puts in the initramfs.
When the screen is on the NVIDIA card (a MUX switched to the dedicated card, a desktop), the
command line holds `nvidia-drm.modeset=1 nvidia-drm.fbdev=1`; the splash then draws once the
NVIDIA modules load, or on the firmware's framebuffer until they do. Putting the NVIDIA modules
in the initramfs belongs to the kernel set (J-10).

## Files

| Path | Content |
| --- | --- |
| `distro/packages/sherlockos/plymouth/sherlockos.script` | The splash |
| `distro/packages/sherlockos/plymouth/render.sh` | Its pictures, rendered at the build (`rsvg-convert`, `pango-view`) |
| `distro/packages/sherlockos/plymouth/plymouth-quit-sherlockos.conf` | `plymouth quit --retain-splash` |
| `distro/packages/sherlockos/sherlockos-plymouth.install` | Makes it plymouth's theme (`plymouth-set-default-theme`) |
| `/usr/share/plymouth/themes/sherlockos/` | The theme, in the package |

## The test

The CI job `disk` boots through GRUB with `BOOT_CAPTURES=1`: a screenshot every second during the
boot (the splash between the menu and the login screen), then the bench presses the power button
and takes the shutdown's (`shutdown-<second>.png`), all in the `disk-boot` artifact. The boot
marker checks that plymouth's theme is `sherlockos` and that it is in the initramfs of `linux`.

Not tried in the bench: the LUKS password (the disk is not encrypted), the reference machine's
cards. Sherlock himself in the splash waits for pictures rendered from his model (D-30): the
board's still picture is too small for a 2x screen.
