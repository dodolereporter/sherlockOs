# ADR 0060: A base and modules, chosen at the installation and changed in Control Room

- Status: accepted (by the author, 2026-11-30): old systems keep Development in the transition;
  Inkscape joins Creation; LibreOffice `fresh` in Office, with WPS Office offered as an option from
  Flathub, unchecked, not tested by the CI
- Date: 2026-11-30
- Lot: S-30 (decision of the author, 2026-11-30, for beta 2: SherlockOS becomes a base and
  modules to choose, at the installation and afterwards, a module removed as well)

## Context

Today one meta-package, `sherlockos-desktop`, brings everything to every machine: the desktop,
the everyday programs (lot S-26) and the game scheduler. The lots of beta 2 make it grow for
everyone: Docker (#682, lot S-18, through a new dependency of `sherlockos-desktop`), Arch's
`[multilib]` (#683, lot S-16), then Steam and its 32-bit libraries (J-12), LibreOffice. A
machine that only browses carries a compiler and Docker; a developer's carries Steam.

The author decided on 30 November 2026 that SherlockOS becomes **a base always installed, and
modules chosen at the installation and changed afterwards in Control Room**, a module removed
as well. Systems already installed keep everything; nothing is removed without the user.

What constrains the design:

- **Arch has no partial upgrade.** A package installed from databases newer or older than the
  system can break it. An installed SherlockOS takes its packages only through
  `sherlockos-update`: the signed index, Arch's archive at the date the CI tested, the kernel
  guard, the snapshots, the migrations (ADR 0045, ADR 0057, `docs/updates.md`).
- **Never install again** (ADR 0052): a system of any preview reaches every later release by its
  updates, including a jump of several releases at once.
- **An old system is updated by its old script.** `sherlockos-update` runs `pacman -Su`, then the
  migrations of the new packages. A migration cannot prepare what pacman needs to resolve the
  update it comes with: a package of `[multilib]` pulled by an update of beta 1, whose
  `pacman.conf` has no `[multilib]`, fails the whole update, at every try.
- **The installation comes from the network** (ADR 0055): the engine runs `pacstrap` from the
  release the index names, and what is installed must be what the CI tested.
- **One API for the interface and Sherlock** (the project's context): Control Room and Sherlock add
  and remove a module the same way.

### What weighs what

Computed from Arch's databases at the date of `distro/arch/snapshot` (2026/11/27), the dependencies
followed with the first provider (the native one before `lib32-`), beyond what the base already
brings; our own packages left out. An estimate: `pacman` is the measure, in the CI lot.

| | Packages | Downloaded | Installed | Largest |
| --- | --- | --- | --- | --- |
| Base (Arch's part) | 521 | 1,248 MiB | 3,521 MiB | firmware, kernels, Firefox |
| Office | +81 | 233 MiB | 847 MiB | `libreoffice-fresh` 424, its French pack 37 |
| Gaming | +95 | 152 MiB | 559 MiB | `lib32-llvm-libs` 170, `lib32-mesa` 55, `steam` 20 |
| Gaming, with an NVIDIA card | +1 | 118 MiB more | 576 MiB more | `lib32-nvidia-utils` |
| Development | +35 | 195 MiB | 781 MiB | `gcc` 221, `docker` 120, `containerd` 89 |
| Creation | +183 | 428 MiB | 1,805 MiB | `qt6-webengine` 284, `krita` 198, `inkscape` 190, `gimp` 151 |

Steam downloads its own runtime and Proton at its first start, outside these figures.

## Decision

### The base and the modules

**The base, always installed**: the system (kernels, firmware, hardware, boot, splash, updates,
keyrings, the name), the desktop (compositor, bar, dock, launcher, session, lock screen, login
screen, themes, wallpapers, the mascot, the portal), Evidence, Control Room, Sherlock (switched
off in Control Room, as today), the graphics stack, the sound, the portals, the fonts, Firefox,
Kitty and Flatpak with Flathub.

| Module | Package | Content | Installer's default |
| --- | --- | --- | --- |
| Office (« Bureautique ») | `sherlockos-module-office` | GNOME Text Editor, Papers, Loupe, mpv, CUPS (its socket link moves here), `libreoffice-fresh` and `libreoffice-fresh-fr`; WPS Office as an option (below) | Checked; WPS Office unchecked |
| Gaming (« Jeux ») | `sherlockos-module-gaming` | The 32-bit Mesa and Vulkan drivers and PipeWire, Steam (Proton comes through Steam), `sherlockos-game-scheduler`; later the NVIDIA profile (J-17) and the game mode session (J8) | Checked when a dedicated card is found |
| Development (« Développement ») | `sherlockos-module-development` | `sherlockos-containers` (#682: Docker, Compose, Buildx, the daemon started with the system, the administrators in `docker`, without a password: the author's choice), `git`, `base-devel`; later the sandboxes and the Lab's templates | Unchecked |
| Creation (« Création ») | `sherlockos-module-creation` | GIMP, Krita, Kdenlive, Audacity, Inkscape | Unchecked |

**A dedicated card** is, for the installer's default: an NVIDIA display controller (as
`sherlockos-hardware-packages` detects it), or two display controllers or more (a hybrid
laptop). A desktop whose only card is a discrete AMD or Intel one is not told apart from an
integrated chip yet: its user checks the module.

### The packages

- **`sherlockos-base`**, a meta-package: what `sherlockos-desktop` depends on today, less the
  programs of Office and the game scheduler. The images and the installation install it, never
  `sherlockos-desktop`.
- **One meta-package per module**, `sherlockos-module-<id>`, `arch=any`: its dependencies, and
  only the few files that belong to the module (the CUPS socket link). A module depends on the
  base, never on another module; the base never depends on a module.
- **Nothing of the base comes from `[multilib]`**, nor anything `sherlockos-desktop` pulls (below):
  only the Gaming module may, because only the module's own path installs it, after
  `[multilib]` is on. The CI checks it.
- **A module is installed when its meta-package is**: `pacman -Qq` of `sherlockos-module-*` is
  the only truth, read by the installer's summary, Control Room, Sherlock and the migrations. No
  other list is kept.
- **A description of each module**, `distro/modules/<id>.conf`, installed in
  `/usr/share/sherlockos/modules/` by `sherlockos-base`: its package, the units to start after it
  is added and to stop before it is removed (`docker.service`, `docker.socket`,
  `containerd.service`), the commands and desktop entries it brings (for Sherlock), the
  installer's default. Its names and descriptions are in sherlock-ui's locales (ADR 0047).
- **The group `sherlockos`** stays on every package (the `.pacnew` rule reads it):
  `pacman -S sherlockos` would install every module, and is used by nothing.
- **NVIDIA's 32-bit libraries.** `lib32-nvidia-utils` depends on the machine, so the Gaming
  module cannot name it: `sherlockos-hardware-packages` names it when the Gaming module is
  installed and an NVIDIA card is there, and the module's addition on such a machine takes it in
  the same transaction. It follows the version of `nvidia-utils` that the kernel set locks
  (`docs/kernels.md`), which then carries it too.

### Systems installed before the modules

They keep what they have. `sherlockos-desktop` stays in the repository, as a meta-package of
transition, as long as a preview may update: it depends on `sherlockos-base`,
`sherlockos-module-office`, `sherlockos-module-development` and `sherlockos-game-scheduler`. At
the update that brings the modules, `pacman -Su` installs them as its dependencies; then a
migration of the base, `0007-modules`, marks `sherlockos-base` and those packages as explicitly
installed (`pacman -D --asexplicit`) and removes `sherlockos-desktop` alone (`pacman -R`, without
`-s`: nothing else goes). The system is then the one a new installation with Office and
Development would give, plus the game scheduler.

- **Office**: the system had its programs; LibreOffice comes with the module.
- **Development**: Docker was coming to every system with #682, as the plan promised it « d'origine »
  (ADR 0009). Keeping it in the transition keeps what #682 gives those systems.
- **Gaming is not added by the update.** Its 32-bit packages need `[multilib]`, which the old
  system's `pacman.conf` does not have when its old script runs `pacman -Su`: the update would fail
  at every try. The game scheduler, which beta 1 had, stays. Sherlock and Control Room offer the
  module.
- **Creation** is new: offered, never imposed.

### Adding and removing a module

**One path, in `sherlockos-update`**, for Control Room and Sherlock:

| Command | Who | What it does |
| --- | --- | --- |
| `sherlockos-update module plan add\|remove <id>` | Anyone | The plan, computed on copies of the databases as `check` does: the packages added, updated and removed, the sizes, the data kept |
| `sherlockos-update module add <id>` | root, through its unit | Follows the index, then **the whole upgrade and the module in one transaction** (`pacman -Su sherlockos-module-<id>` on the plan's databases): never a partial upgrade, the kernel guard, a snapshot before (« Avant l'ajout du module Jeux ») and after, the migrations, the checks; then starts the module's units |
| `sherlockos-update module remove <id>` | root, through its unit | Stops the module's units, a snapshot before, `pacman -Rs --noconfirm sherlockos-module-<id>`, a snapshot after |

- **A system unit**, `sherlockos-module@<verb>-<id>.service`, started through systemd's D-Bus
  API: closing Control Room never cuts pacman, the journal is the service's, and it holds the
  lock of the updates (one transaction at a time). A polkit rule asks the administrator's
  password, kept a few minutes (`auth_admin_keep`): adding software is for every user. The
  progress and the result are written in a state file Control Room reads.
- **What a removal takes away**: the meta-package and the dependencies it alone brought
  (installed as dependencies, required by nothing else). Never `-c` (cascade), never `-n`: a
  configuration file changed on the machine stays as a `.pacsave`. A package the user installed
  himself stays, as do the base and the protected packages of ADR 0057.
- **What a removal keeps**: the data. Docker's images, containers and volumes (`@docker`,
  `@containerd`), the Steam library, the documents, the `docker` group's members. Adding the
  module again finds them. Erasing Docker's data is a separate action, destructive, offered
  unchecked with its size at the removal (a later lot).
- **The plan shown is the plan applied**: Control Room shows what goes and what stays before the
  password, Sherlock through its consent (below).

### Migrations of a module

- A migration that belongs to a module says so in its header: `# module: <id>`.
  `sherlockos-migrate` applies it only when `sherlockos-module-<id>` is installed; otherwise it is
  marked applied and the journal says « skipped: module not installed ». The numbers stay one
  sequence.
- **A module added later reaches the same state without its migrations**: what a module puts
  outside its packages is done by an idempotent unit of its own package, run at each boot and by
  `module add` (as `sherlockos-docker-group.service` of #682). A module migration only brings
  systems that already had the module. The CI checks it (below).
- **#682 and #683 stay migrations of the base**, numbered after the boot's `0003` (initramfs,
  #711) and `0004` (serial console) when they are taken into their modules: `0005-containers` and
  `0006-multilib`.
  - `0005-containers` makes `@docker` and `@containerd`: they are part of the base's disk layout,
    on every system, empty without the module. A module added from Control Room then never
    touches `fstab`, and Docker's data survives a removal and the snapshots of `@`.
  - `0006-multilib` turns `[multilib]` on in `pacman.conf`, which no package can change (it
    belongs to `pacman`, as a `backup` file): on every system, so that the Gaming module can be
    resolved when it is added, at the installation and afterwards. A repository on costs a database
    read at each check; no 32-bit package is installed without the module.
  - The conversion takes `0007-modules`, after them. A number taken meanwhile by another lot moves
    these at the merge, as the rule of `docs/updates.md` says.

### Flatpak or packages

**Arch's packages, for every module, Creation included.** GIMP 3.2.8, Krita 6.0.5, Kdenlive
26.08.3, Audacity 3.7.9 and Inkscape are in Arch at the date of the archive. As packages, they are:

- **tested**: the CI resolves, installs and boots them at the date it publishes; the virtual
  machine of the bench never reaches Flathub (ADR 0055);
- **installed from the tested release**: the engine's `pacstrap` and `module add` read the same
  signed release and dated archive;
- **updated and taken back with the system**: one updater, the snapshots before and after;
- **sharing the system's libraries**: Flatpak would add its runtimes (KDE, GNOME) beside them.

Flatpak, with Flathub, stays in the base for what the user installs himself, updated by
`sherlockos-update` (`docs/updates.md`).

**One exception, WPS Office**, which the author wants offered: proprietary, not in Arch, it comes
from Flathub (`com.wps.Office`). It is an **option of the Office module**, unchecked by default,
in the installer and in Control Room, said as « Logiciel propriétaire, installé depuis Flathub »:

- the module's description names it (`flatpak=com.wps.Office`); the module's unit installs it
  after the module's packages, `flatpak install --system --noninteractive flathub com.wps.Office`,
  and removes it with the module or alone (`flatpak uninstall --system`);
- at the installation, the engine installs it in the new system once its packages are there; a
  failure (Flathub not answering) never stops the installation: the journal says it, and Control
  Room offers it again;
- **it is not tested by the CI** (the bench never reaches Flathub), and the page says so; it is
  updated with the other Flatpak applications by `sherlockos-update`.

### At the installation (ADR 0055)

- **A page « Modules »** in the installer's window, after « Réseau » and before « Disque »: the four
  modules as cards, each with what it brings and its size, read from the release the index names;
  the defaults above, WPS Office as a box under Office. The summary lists them.
- **The plan** gets `modules`, a list of ids (`["office", "gaming"]`), and `options`, a list of
  the modules' options (`["office-wps"]`); absent means the base alone. A module or an option the
  engine does not know is refused.
- **The engine** runs one `pacstrap` of the disk's list (`sherlockos-base` instead of
  `sherlockos-desktop`), the modules' meta-packages and the machine's packages (NVIDIA, and
  `lib32-nvidia-utils` with Gaming), from the index's release, `[multilib]` on. Its check counts
  the modules' size against the room on the disk. It runs the units of the modules' packages as a
  boot would; the migrations of a new system are marked applied, module ones included.
- **The key updates its installer** (ADR 0055): a newer installer knows the newer modules.

### In Control Room

A page « Modules »: each module with its state, what it brings, its size; « Ajouter » and
« Retirer »; WPS Office's box under Office, with its sentence; the plan before the password (what is added, what goes, what stays); the progress
read from the state; « Reconnecte-toi » after Development (the `docker` group counts at the next
login) and « Redémarre » when a removal takes a session away (the game mode). It belongs to the
zone of the updates' page, and comes after it.

### Sherlock

- **The packages server knows the modules** (ADR 0057): a tool reads them (installed, what each
  brings, the sizes), a tool plans an addition or a removal, and the plan goes through the same
  `appliquer_plan`: reinforced consent on its text and fingerprint, then polkit's password, then
  the same unit as Control Room.
- **It offers the module that is missing**, never installs it alone. When a request needs a
  program of a module that is not there (the containers server finds no Docker; « installe Steam »;
  a command of the terminal not found, that a module's description names), Sherlock says so and
  asks: « Le module Développement n'est pas installé : Docker, git et les outils pour compiler,
  195 Mo à télécharger. Je l'ajoute ? »
- **It removes a module only when asked**, with the plan of what goes and what stays.
- The bar, the containers server and the Lab treat Docker missing as a state of their own, not
  as an error: « Docker n'est pas installé ».

### The CI

1. **Resolution, at each build of the repository** (cheap, in the `packages` job): `pacman -Sp`
   of the base alone, of the base with each module, of all of them, `[multilib]` on; and of
   `sherlockos-desktop` with `[multilib]` off (an old system's update must resolve).
2. **The reference disk** of `build.sh` carries the base and every module: the boot marker checks
   each installed module (Docker for Development, the 32-bit Vulkan loader for Gaming), and only
   those installed.
3. **The installs**: one with every module (compared with the reference), one with the base alone,
   one with the defaults of a machine without a dedicated card (Office: the bench's case).
4. **Added later is installed from the start, removed is never installed**: on the system of the
   base alone, `module add` of each module against the bench's local mirror, a restart, the boot
   marker; its state must be the state of the install with every module. Then `module remove` of
   each, a restart: the state of the base alone, the data folders kept.
5. **The upgrade test** (beta 1 to this run): the system ends with the base, Office, Development
   and the game scheduler, without `sherlockos-desktop`, and is compared with a new install of the
   same modules.

## What it amends

- **ADR 0009**: Docker Engine and Compose are packaged and active from the boot **when the
  Development module is installed**.
- **ADR 0040** and the context: the 32-bit libraries come with the Gaming module; `[multilib]` is
  on everywhere.
- **ADR 0052**: a package needed by every system goes in the dependencies of `sherlockos-base`,
  one of a module in its meta-package, never only in the disk's list.
- **ADR 0055**: `pacstrap` of the disk's list and of the modules chosen.
- **ADR 0057**: `sherlockos-base` joins the protected packages; module plans join the server.
- **The installer's three profiles** of the context (Development, Gaming, NVIDIA driver): the
  modules replace them; the NVIDIA driver is the machine's, not a choice (`sherlockos-hardware-packages`).

## Consequences

- A new installation weighs what its user chose: from about 1.6 GiB to download for the base to
  about 2.6 GiB with every module (2.7 with NVIDIA's 32-bit libraries), WPS Office aside.
- Every program, page and server that uses a module's program checks that it is there: the bar,
  the containers server, Evidence's actions on a Dockerfile, the Lab, the game mode.
- Adding a module also updates the system when an update is waiting: the plan says so.
- The work, in order, each its own pull request:
  1. the packages: `sherlockos-base`, the four meta-packages, `sherlockos-desktop` of transition,
     the modules' descriptions, the migration `0007-modules`, the disk's list;
  2. `sherlockos-migrate`'s module header, `sherlockos-update module`, its unit and polkit rule
     (the zone of the updates);
  3. #682 and #683 in their place: Docker under Development (`sherlockos-containers` moves from
     `sherlockos-desktop` to the module);
  4. the installer's page « Modules », the plan's field and the engine's `pacstrap` (the zone of
     the network key);
  5. Control Room's page « Modules » (the zone of the updates);
  6. the CI's resolution, installs and module test (the zone of the CI);
  7. Sherlock's module tools and offers.

## What would make us reconsider

- A module whose packages conflict with another's, or with the base: modules would then need a
  rule of their own, tested pair by pair.
- Flathub's applications better kept than Arch's for creation (versions, plugins), and a way for
  the CI to test them: the Creation module would move to Flatpak.
- An old system that must have the Gaming module by its update: `sherlockos-update` would first
  need to turn `[multilib]` on before `pacman -Su`, in a release that every old system takes before
  the module.
- Removals that leave systems broken more often than they free space: removal would become
  « hide » only.
