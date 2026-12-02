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
- WPS Office, an option of Office from Flathub, is not a package (below).

## Adding and removing a module

One path for Control Room and Sherlock, in `sherlockos-update` (its functions in
`sherlockos-update-modules`):

| Command | Who | What it does |
| --- | --- | --- |
| `sherlockos-update module list` | Anyone | Each module and option, `installed` or `absent` |
| `sherlockos-update module plan add\|remove <id>` | Anyone | What would change: `install <name> <version> <download size>` and `remove <name> <version> <installed size>` lines from pacman (an addition on the databases of the last check, the upgrade waiting included), the units started or stopped, the Flathub application, the data kept; nothing is locked nor changed. When the plan's copy of the databases lacks a repository of `pacman.conf` (one turned on since the last check, such as `[multilib]`), the plan first makes the check: itself as root, otherwise through `sherlockos-update-check.service`, which the user of the session may start; when the databases still cannot be made it says `the package databases are not synced`, and Control Room asks for a connection and a new try |
| `sherlockos-update module add\|remove <id>` | root | What the unit runs |

Control Room and Sherlock start `sherlockos-module@add-<id>.service` or `@remove-<id>` through
systemd's D-Bus API (`StartUnit`); polkit asks the administrator's password, kept a few minutes
(`50-sherlockos-module.rules`). The run is the system's: closing the window never stops pacman.
It takes the updates' lock: one transaction at a time.

- **Adding** follows the index and makes the plan as `check` does, then refuses while an update is
  held back (a kernel without its NVIDIA modules) or before a first index; downloads; takes a
  snapshot « Avant l'ajout du module … »; puts the plan's databases in place and runs **the whole
  upgrade and the module in one transaction** (`pacman -Su --needed sherlockos-module-<id>`):
  never a partial upgrade. Then the migrations and the `.pacnew` as an update, the module's units
  started (`start=`), a snapshot after. On a machine with NVIDIA's driver, Gaming takes
  `lib32-nvidia-utils` in the same transaction, marked a dependency. When the system was updated
  with it, the updates' state says so.
- **Removing** takes a snapshot « Avant le retrait du module … », stops the module's units
  (`stop=`), removes the Flathub applications of its options, then `pacman -Rs` of the
  meta-package (and NVIDIA's 32-bit libraries with Gaming): what it alone brought, as
  dependencies, goes; never `-c` nor `-n`, so nothing another package needs, nor a configuration
  file changed here (kept as `.pacsave`). The data stays (`keep=`): Docker's images and volumes,
  the Steam library.
- **WPS Office** (`office-wps`), an option of Office: `flatpak install --system` from Flathub once
  Office is there (added first if not), removed alone or with Office. Proprietary, not tested by
  the CI.

`/var/lib/sherlockos-update/module`, one `key=value` per line, for Control Room: `changed`,
`action` (`add`, `remove`), `id`, `result` (`running`, `done`, `failed`), `step` (`check`,
`download`, `install`, `remove`, `flatpak`) while it runs, `snapshot`, `restart=yes` when the
upgrade made with it asks one, `reason` of a failure. The journal:
`journalctl -u 'sherlockos-module@*'`.

## The descriptions

`distro/modules/<id>.conf`, installed in `/usr/share/sherlockos/modules` by `sherlockos-base`, one
`key=value` per line:

| Key | Value |
| --- | --- |
| `package` | The meta-package of a module |
| `module`, `flatpak` | For an option: its module, its Flathub application |
| `default` | Checked in the installer: `yes`, `no`, `dedicated-card` |
| `commands` | The programs it brings, for Sherlock's offers |
| `start`, `stop` | Units started once it is added, stopped before it is removed |
| `nvidia` | Packages added with it when NVIDIA's driver is there |
| `keep` | What stays when it is removed, said in its plan |

## The systems installed before the modules

They keep what they had. `sherlockos-desktop` stays in the repository as a meta-package of
transition: it depends on `sherlockos-base`, `sherlockos-module-office`,
`sherlockos-module-development` and `sherlockos-game-scheduler`. The update that brings the modules
installs them as its dependencies (LibreOffice comes with Office); then the migration
`0011-modules`:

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
| `distro/update/tests/test-migration-multilib-database.sh` | The migration `0012-multilib-database`, pacman stood in for: `pacman -Sy` when `[multilib]` is on and its database is not there, nothing otherwise, a failing pacman said and never an error (`just test-update`) |
| `distro/update/tests/test-migration-modules.sh` | The migration, pacman stood in for: the four packages kept and explicit, `sherlockos-desktop` removed alone, twice; a package missing; the old `sherlockos-desktop` and a new system left (`just test-update`) |
| `distro/update/tests/test-modules.sh` | The modules' functions, the rest of `sherlockos-update`, pacman, snapper, systemctl and flatpak stood in for: the list, the plans, an addition in the upgrade's transaction between two snapshots, refused while held or before an index, a plan that makes the databases a turned-on repository lacks, NVIDIA's libraries with Gaming, a removal with its units and options, WPS Office with its module, a failure in the state |
| `distro/update/tests/test-migrate.sh` | Also a module's migration run where it is installed, skipped elsewhere |
| The boot marker (`docs/image.md`) | `sherlockos-base` installed, `sherlockos-desktop` gone, the modules named; the game scheduler, Office's programs and the printing socket, Docker, each checked when it is installed |

## Next

Control Room's page « Modules » is there (lot S-30e, `docs/control-room.md`): the list, the plan
before the password, the unit, the run followed. In order (ADR 0060): the installer's page
« Modules » and the engine's `pacstrap` of the modules; the CI's installs of the base alone and of every module, and the
module added then removed; Sherlock's module tools and offers.
