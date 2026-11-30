# The base and the modules

SherlockOS is a base, always installed, and modules chosen at the installation and changed
afterwards (ADR 0060). This page says what each one holds and how the systems installed before
the modules keep what they had. Adding and removing a module, the installer's page « Modules »,
Control Room's and Sherlock's come with the next lots (below).

## The packages

| Package | Holds | Installed |
| --- | --- | --- |
| `sherlockos-base` | The system, the desktop, Evidence, Control Room, Sherlock, the graphics stack, the sound, the portals, the fonts, Firefox, Kitty, Flatpak with Flathub (`docs/packages.md`) | Always |
| `sherlockos-module-office` | GNOME Text Editor, Papers, Loupe, mpv, CUPS (its socket enabled by a link of the package), `libreoffice-fresh` and its French interface | Checked by default |
| `sherlockos-module-gaming` | Steam (Proton comes through Steam), the 32-bit Mesa and Vulkan drivers (`lib32-mesa`, `lib32-vulkan-radeon`, `-intel`, `-swrast`), `lib32-pipewire`, `sherlockos-game-scheduler` | Checked on a machine with a dedicated card |
| `sherlockos-module-development` | `sherlockos-containers` (Docker, Compose, Buildx, the administrators in `docker`, `docs/containers.md`), `git`, `base-devel` | Unchecked |
| `sherlockos-module-creation` | GIMP, Krita, Kdenlive, Audacity, Inkscape, Qt's multimedia through FFmpeg | Unchecked |

- A module is installed when its meta-package is: `pacman -Qq | grep '^sherlockos-module-'`.
- Each depends on the base, never on another module; the base never on a module.
- Nothing of the base, nor of `sherlockos-desktop`, comes from `[multilib]`: Arch's `[multilib]`
  is on in every system (lot S-16), but an update of a system installed before resolves its
  packages before the migration that turns it on.
- WPS Office, an option of Office from Flathub, is not a package: it comes with the lot that adds
  modules (ADR 0060).

## The systems installed before the modules

They keep what they had. `sherlockos-desktop` stays in the repository as a meta-package of
transition: it depends on `sherlockos-base`, `sherlockos-module-office`,
`sherlockos-module-development` and `sherlockos-game-scheduler`. The update that brings the modules
installs them as its dependencies (LibreOffice comes with Office); then the migration
`0007-modules`:

1. marks those four packages explicitly installed (`pacman -D --asexplicit`), as a new
   installation has them;
2. removes `sherlockos-desktop` alone (`pacman -R`, without `-s`: nothing else goes), without a
   snapshot of snap-pac, the update taking its own around the migrations.

A system without `sherlockos-desktop`, or whose `sherlockos-desktop` is still the one of before
(no `sherlockos-base`), is left. The module Gaming is not added by the update: its packages come
from `[multilib]`, which the old `pacman.conf` does not have when the update resolves; the game
scheduler stays, and the module is offered (Control Room, Sherlock).

## The images

Until the installer installs from the network with the modules chosen (ADR 0055), the disk it
writes and the install key carry the base, Office, Development and the game scheduler: the set of
the systems installed before, so that the upgrade test compares like with like
(`distro/disk/packages.x86_64`, `distro/image/profile/packages.x86_64`).

## Checks

| Check | What it does |
| --- | --- |
| `distro/packages/check-modules.sh` | Run by `just packages` after the repository: `pacman -Sp` on an empty system of the base alone, the base with each module, every module, with `[multilib]`; of `sherlockos-desktop` and of the base without it. A dependency that does not resolve fails the build |
| `distro/update/tests/test-migration-modules.sh` | The migration, pacman stood in for: the four packages kept and explicit, `sherlockos-desktop` removed alone, twice; a package missing; the old `sherlockos-desktop` and a new system left (`just test-update`) |
| The boot marker (`docs/image.md`) | `sherlockos-base` installed, `sherlockos-desktop` gone, the modules named; the game scheduler, Office's programs and the printing socket, Docker, each checked when it is installed |

## Next

In order (ADR 0060): `sherlockos-migrate`'s module header and `sherlockos-update module` with its
unit and polkit rule; the installer's page « Modules » and the engine's `pacstrap` of the modules;
Control Room's page « Modules »; the CI's installs of the base alone and of every module, and the
module added then removed; Sherlock's module tools and offers.
