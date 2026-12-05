# Packages and the [sherlockos] repository

The base of SherlockOS is Arch Linux (ADR 0040): Arch's packages as they are, and our own
programs in our own pacman repository, `[sherlockos]`, listed before Arch's. This page says how
that repository is built, versioned and signed (lot S-12).

## Layout

| Path | Content |
| --- | --- |
| `distro/arch/snapshot` | The date of the Arch Linux Archive every build reads |
| `distro/arch/container.sh` | Runs a command in the `archlinux` container, the repository on `/repo` |
| `distro/arch/setup.sh` | In the container: pacman pointed at the archive, system at the date, `builder` user |
| `distro/arch/fetch.sh` | pacman's downloader: tries a file again after a connection, TLS or server error, waiting longer each time, never after a 404 (lot Q-88) |
| `distro/packages/sherlockos/PKGBUILD` | The recipe: one build of the workspace, split into our packages |
| `distro/packages/<name>/PKGBUILD` | The recipes of the other programs we build, from their authors' sources (`supergfxctl`); `build.sh` builds each one after ours |
| `distro/packages/build.sh` | Builds the packages and the repository, in the container |
| `distro/packages/sign.sh` | Signs the packages and the database, in the container |
| `distro/output/repo/` | The result, ignored by git |

## The packages

All built from the same commit, all in the `sherlockos` group (`pacman -S sherlockos` would
install them all, every module included: nothing uses it). The base and the modules (ADR 0060) are
in `docs/modules.md`.

| Package | Content |
| --- | --- |
| `sherlockos-compositor` | `compositor`, and the `ptrace_scope` setting (`/usr/lib/sysctl.d`) |
| `sherlockos-shell` | `sherlockos-session` and its entry for the login screen, bar, dock, launcher, applications view, clipboard panel, notifications, lock screen and its PAM service, autostart, application icons, lock pictures, portal setting; depends on `xdg-user-dirs`, with which the session creates the user's folders in its language (Q-105) |
| `sherlockos-evidence` | Evidence, linked into `/usr/bin`, and its desktop entry |
| `sherlockos-terminal` | Inquiry, the terminal, linked into `/usr/bin` and as `x-terminal-emulator`, its desktop entry, and `/etc/xdg/xdg-terminals.list` that makes it the default (lot T-01) |
| `sherlockos-control-room` | Control Room, linked into `/usr/bin` as `control-room`, which its desktop entry runs (Q-105), and that entry; it depends on `openssl` and `shadow`, which its Users page runs (D-26r) |
| `sherlockos-portal` | `sherlock-portal`, its portal file and its D-Bus service |
| `sherlockos-themes` | The icon theme (`/usr/share/icons/SherlockOS`), the cursor themes (`/usr/share/icons/sherlockos`, `sherlockos-light`), `toolkit-theme` |
| `sherlockos-release` | The name: `os-release` (`NAME="SherlockOS"`, `ID=sherlockos`, `ID_LIKE=arch`, `LOGO=sherlockos`), the logo in the hicolor theme and in `/usr/share/pixmaps` |
| `sherlockos-wallpapers` | The wallpaper variants, 1920, 2560 and 3840 wide (about 200 MB) |
| `sherlockd` | Sherlock's daemon |
| `sherlockos-greeter` | The login screen, greetd's configuration for it (`/etc/greetd/sherlockos.toml`, read through a drop-in of `greetd.service`), its memory folder (`docs/greeter.md`); « Changer d'utilisateur » (ADR 0056): `sherlockos-switch-user`, the unit `sherlockos-greetd@.service` of the second login screens, its configuration and its polkit rule. It provides `greetd-greeter`, instead of Arch's `agreety` |
| `sherlockos-mascot` | Sherlock's 3D model, downloaded by the recipe at the revision and checksum of the justfile's `mascot_revision` and `mascot_sha256`, and his seasonal outfits of `assets/mascot/seasons.sha256` in `seasons/` (lot M-02); all rights reserved (`TRADEMARKS.md`, ADR 0024) |
| `sherlockos-game-scheduler` | The game scheduler: a unit that runs `scx_lavd`, a polkit rule that lets the active session start and stop it (`docs/game-scheduler.md`) |
| `sherlockos-boot` | `sherlockos-grub-config`, which writes GRUB's menu for the default btrfs subvolume, and its template (`docs/disk.md`); installed systems only |
| `sherlockos-boot-theme` | GRUB's theme at scales 1 and 2, the other systems found by os-prober, the menu hidden after a boot that reached the login screen (`docs/boot-theme.md`); installed systems only |
| `sherlockos-plymouth` | plymouth's theme (two-step): the firmware's logo kept, SherlockOS's below it, a discreet bar, from the boot to the login screen and at shutdown, the LUKS password; `plymouth quit --retain-splash` (`docs/splash.md`) |
| `sherlockos-base` | Nothing of its own: the base of ADR 0060. Depends on all the packages above, and on what the desktop needs from Arch (lot S-14): Mesa and the Vulkan drivers (`vulkan-radeon`, `vulkan-intel`, `vulkan-swrast`), libinput, XWayland, PipeWire with WirePlumber and its PulseAudio and ALSA sides, `xdg-desktop-portal` and its GTK backend, `gnome-keyring`, `polkit-kde-agent`, `accountsservice` (the accounts of Control Room's Users page, lot D-26r), the Noto fonts with emoji, Inter and JetBrains Mono; Firefox, Kitty, and Flatpak with the Flathub remote (lot S-26). As dependencies, they also reach systems already installed at their next update. The images install this one. Nothing of it comes from `[multilib]` |
| `sherlockos-module-office`, `-gaming`, `-development`, `-creation` | The modules: one meta-package each, on top of the base (`docs/modules.md`). Office ships the link that enables CUPS's socket |
| `sherlockos-desktop` | The meta-package of transition of the systems installed before the modules: the base, Office, Development and the game scheduler; removed by the migration `0011-modules` once they are marked installed (`docs/modules.md`) |
| `sherlockos-containers` | Docker Engine, Compose and Buildx (Arch's `docker`, `docker-compose`, `docker-buildx`), the daemon started with the system, the administrators put in the group `docker` by `sherlockos-docker-group.service` (`docs/containers.md`) |
| `sherlockos-hardware` | Microcode, firmware, sound, Bluetooth, power profiles, firmware updates, and `sherlockos-hardware-packages` (`docs/hardware.md`) |
| `sherlockos-hw-asus` | `asusctl` (Arch) and `supergfxctl` (ours), for ASUS machines (`docs/hardware.md`) |
| `supergfxctl` | Built from asus-linux.org's sources at a pinned version and checksum (`distro/packages/supergfxctl`): not in Arch's repositories |

The session's programs go to `/usr/lib/sherlockos`, their data to `/usr/share/sherlockos`:
`sherlockos-session` finds both from its own folder, as it finds `/usr/local/libexec/sherlockos`
and `/usr/local/share/sherlockos` after `just install-session`. Arch packages never install into
`/usr/local`. The files of the repository name the packaged folder (the session's entry, the
portal's D-Bus service, the tests); `just install-session` rewrites them for `/usr/local` on the
author's Debian (lot S-17).

## The name of the system

Arch's `filesystem` package owns `/usr/lib/os-release`, which `/etc/os-release` links to. Rather
than rebuilding `filesystem`, `sherlockos-release` keeps its own file in
`/usr/lib/sherlockos/os-release` and a pacman hook (`sherlockos-release.hook`) copies it over
Arch's each time `filesystem` or `sherlockos-release` is installed or upgraded: a new
`filesystem` from Arch never brings the name back. `pacman -Qkk filesystem` reports the file as
changed, which is expected.

## Commands

| Command | What it does |
| --- | --- |
| `just packages` | Builds the packages and the repository in `distro/output/repo/`, unsigned |
| `just sign-packages` | Signs `distro/output/repo/` with the key of `PACMAN_SIGNING_KEY` and `PACMAN_SIGNING_KEY_ID` |

They need Docker, like the build container (`docs/build.md`), and several GB of disk: the Arch image,
Rust, the build of the workspace and the wallpapers. The downloaded packages and crates are kept
in `ARCH_CACHE` (`~/.cache/sherlockos/arch` by default), outside the repository.

`ARCH_CARGO_TARGET`, when set, names a folder outside the repository that the build keeps as
cargo's target folder: the next build compiles again only the workspace's own crates, not its
dependencies. The CI's runners keep one each (lot Q-94, `docs/ci.md`); unset, as by default, each
build starts from nothing. The recipe dates the sources at the time of the build (`git archive`
dates them at the commit), so that a kept target never passes a commit's crates for already built.

`build.sh` builds the **last commit** (`git archive HEAD`), not the working tree: commit first.
It says so when files are changed and not committed.

To try the repository on an Arch machine, add it before `[core]` in `/etc/pacman.conf`:

```ini
[sherlockos]
# Unsigned development build: never on a machine you rely on.
SigLevel = Optional TrustAll
Server = file:///path/to/sherlockOs/distro/output/repo
```

## Versions

**Ours** (ADR 0046). The version of SherlockOS is in `VERSION` at the root, `2027.0.0` now
(YEAR.MAJOR.MINOR, `-beta.N` for the betas of a later major); the workspace's `Cargo.toml` carries
the same, which `build.sh` checks. The packages of a commit tagged `v<VERSION>` carry it alone
(`2027.2.0-beta.1` becomes `2027.2.0beta1` for pacman); every other commit gives
`<version>.r<commits>.g<commit>`, for instance `2027.0.0.r1234.g0123456789`, greater at each
commit of `main`, so that `pacman -Syu` takes it. The CI checks out the whole history for the
count; a shallow clone is refused. `distro/tests/versions.sh` checks these forms and the order
`vercmp` gives them; `build.sh` runs it first. `sherlockos-release` writes the version into
`os-release`: `VERSION="2027.0.0 (Lisbon)"`, `VERSION_ID=2027.0`, `VERSION_CODENAME=lisbon` (the
codename of each major in `distro/packages/sherlockos/release/codenames`), `BUILD_ID=` the
version of the packages.

**Arch's.** Every build reads the Arch Linux Archive at the date of `distro/arch/snapshot`
(`https://archive.archlinux.org/repos/<date>/`), and the container image is pinned by its digest
in `container.sh`. The same commit installs the same packages, Rust included (Arch's `rust`
package, whose version must be at least the `rust-version` of `Cargo.toml`: cargo refuses an older
one).

To move to newer Arch packages: change the date in `distro/arch/snapshot`, in a pull request of
its own, and let the CI rebuild and boot. To move the container image: read the digest of
`archlinux:base-devel` on Docker Hub and change it in `container.sh`; it only has to bring
pacman, the rest comes from the archive.

## Signing

Without a key, the repository is a **development build**: no signature, a `DEVELOPMENT` file at
its root, and the CI artifact is called `sherlockos-repo-development`. It is never published as
the release repository. This is the case of every pull request.

With the key, on `main`, the CI signs every package (`<package>.sig`; a package reused from the
published release keeps its signature when it is one of the signing subkey, lot S-37), the copies
of Arch's packages of the kernel set too (`docs/kernels.md`), and the database
(`sherlockos.db.sig`), removes `DEVELOPMENT` and uploads `sherlockos-repo`. `sign.sh` runs in a
container of its own, after the build: the key never enters the container where the recipe's
code runs, and lives in a throwaway keyring.

The key was created on 2026-11-28 (its fingerprints and expiry: `docs/publishing.md`). What the
author did, once, on a machine of his own:

1. A primary key that only certifies, kept offline, and a signing subkey for the CI. The name
   carries no address, since the public key will be in the repository:

   ```sh
   gpg --quick-generate-key "SherlockOS packages" ed25519 cert never
   gpg --quick-add-key <primary fingerprint> ed25519 sign 2y
   gpg --list-keys --with-subkey-fingerprints "SherlockOS packages"
   ```

2. The subkey alone, without a passphrase (the CI cannot type one), from a throwaway keyring:

   ```sh
   export GNUPGHOME="$(mktemp -d)"
   gpg --export-secret-subkeys --armor <subkey fingerprint>! | gpg --import  # asks the passphrase
   gpg --passwd <subkey fingerprint>                                          # empty passphrase
   gpg --export-secret-subkeys --armor <subkey fingerprint>! >subkey.asc
   ```

   The two first commands read the author's usual keyring: run them with `GNUPGHOME` unset, or
   export to a file first.

3. The secrets of the GitHub repository, then the file and the throwaway keyring erased:

   ```sh
   gh secret set PACMAN_SIGNING_KEY <subkey.asc
   gh secret set PACMAN_SIGNING_KEY_ID --body <subkey fingerprint, 40 digits>
   shred -u subkey.asc && rm -rf "$GNUPGHOME"
   ```

4. The public key (`gpg --armor --export <primary fingerprint>`) goes into the repository with
   lot S-12b, in a `sherlockos-keyring` package, so that installed systems trust it through
   `pacman-key --populate sherlockos` (`docs/publishing.md`).

The subkey expires after two years: a new one is added with `gpg --quick-add-key`, and the
secrets are replaced. A stolen subkey is revoked from the primary key, which never left the
author's machine.

## In the CI

The workflow `.github/workflows/ci-distro.yml` runs on a pull request that changes what the
packages are made of (its job `changes`, lot Q-94, `docs/ci.md`), on the commits of `main` that
do, every Monday (a date of the archive that breaks shows within the week) and by hand:

1. `packages` runs `just packages` (a release build of the workspace, then the wallpapers: the
   longest part), and hands the packages to `repository` (`sherlockos-packages`, kept 1 day);
2. `kernels`, beside it, builds the kernel set (`docs/kernels.md`), handed on as
   `sherlockos-kernels`;
3. `repository` adds the set to the repository (`distro/kernels/merge.sh`), takes each package
   whose content is the one published from the published release, with its version and its
   signature (`distro/packages/reuse.sh`, `docs/publishing.md`), then on `main` runs
   `just sign-packages` if the `PACMAN_SIGNING_KEY` secret is set and `just test-signed-repo`, and
   uploads `distro/output/repo/` as the `sherlockos-repo` or `sherlockos-repo-development`
   artifact, kept 5 days: the repository the images are built from, booted, and published
   (`docs/publishing.md`).

`namcap`'s advice on each package is in the log of the build step, for information: it does not
fail the job. It calls the dependencies on Wayland, `libxkbcommon`, Vulkan, Mesa, PAM and
PipeWire "maybe not needed": the programs load those libraries at run time (`dlopen`), where
namcap cannot see them, so they stay.

## Not done yet

- **S-12b** (`docs/publishing.md`, ADR 0045): the `sherlockos-keyring` package, and the
  repository published as GitHub releases behind a signed index.
- **S-17**: the greeter and the mascot in packages, the paths of the code moved to
  `/usr/lib/sherlockos`, the scripts written for Debian (`apt install`, the polkit agent's path)
  moved to Arch.
