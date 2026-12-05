<p align="center">
  <img src="desktop/sherlock-ui/logo/png/logo-256.png" alt="SherlockOS logo" width="112">
</p>

<h1 align="center">SherlockOS</h1>

<p align="center">
  <strong>A Linux system on Arch, with a desktop written from scratch in Rust, polished like a Mac, and an assistant that asks before it acts.</strong>
</p>

<p align="center">
  <a href="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-rust.yml"><img src="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-rust.yml/badge.svg?branch=main" alt="CI Rust"></a>
  <a href="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-boot.yml"><img src="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-boot.yml/badge.svg?branch=main" alt="CI boot"></a>
  <a href="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-distro.yml"><img src="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-distro.yml/badge.svg?branch=main" alt="CI distro"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg" alt="License: GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="README.fr.md">In French</a> ·
  <a href="https://github.com/sherlock-kernel/SherlockOS/releases">Download</a> ·
  <a href="ROADMAP.md">Roadmap</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="docs/">Documentation</a>
</p>

---

## What it is

SherlockOS is a desktop operating system for 64-bit PCs (x86-64, UEFI), built around three ideas:

- **An Arch Linux base.** Arch's packages as they are, read from Arch's archive at the date our CI
  tested, with SherlockOS's own programs in a signed pacman repository on top (ADR 0040,
  ADR 0045). The system updates itself as a whole, never half way, with a snapshot before.
- **A desktop of its own, in Rust.** A Wayland compositor written with
  [Smithay](https://github.com/Smithay/smithay); the bar, dock, launcher, notifications, login and
  lock screens, the installer and the applications written with
  [iced](https://github.com/iced-rs/iced). The bar for quality is macOS: spring animations on the
  way in *and* out, hover and press states, rubber-band at the edges, "…" rather than clipped
  text, and a layout that holds from a small laptop to 4K at any scale. The visual identity is the
  project's own, not a copy.
- **Sherlock, an assistant built into the system.** Sherlock is both the animated mascot and an
  agent that acts on the system when you ask. It drives the real
  [Claude Code](https://code.claude.com/docs/en/setup) with your own subscription, through MCP
  servers, one per domain of the system. Every action goes through a **consent broker**: the
  consent window is drawn by the compositor, and Sherlock can neither read it nor click in it.

Every function of the system is exposed through one API, used both by the interface and by
Sherlock: nothing a setting does is out of the agent's reach, and the agent can do nothing the
interface does not allow.

The interface is in English by default and in French, chosen at the installation or in Control
Room. Development (code, docs, commits) is in English.

## Screenshots

Taken from the programs of this repository, with made-up data.

<table>
  <tr>
    <td width="50%"><img src="desktop/launcher/screenshots/i18n-en-dark-sherlock.png" alt="Asking Sherlock from the launcher: his plan, a step waiting for permission"><br><sub><b>Sherlock</b> from the launcher: his plan, each step's state</sub></td>
    <td width="50%"><img src="desktop/compositor/screenshots/consent-plan-1920x1080-en-light.png" alt="The consent window: four steps, one that cannot be undone"><br><sub><b>The consent window</b>, drawn by the compositor</sub></td>
  </tr>
  <tr>
    <td><img src="docs/control-room/updates-en-wide-light.png" alt="Control Room, the Updates page"><br><sub><b>Control Room</b>, Updates: what is coming, security first, and the restore point</sub></td>
    <td><img src="docs/control-room/users-en-wide-light.png" alt="Control Room, the Users page"><br><sub><b>Control Room</b>, Users</sub></td>
  </tr>
  <tr>
    <td><img src="docs/control-room/graphics-en-wide-light.png" alt="Control Room, the Games and graphics page"><br><sub><b>Control Room</b>, Games and graphics card</sub></td>
    <td><img src="docs/control-room/about-en-wide-light.png" alt="Control Room, the About page"><br><sub><b>Control Room</b>, About</sub></td>
  </tr>
  <tr>
    <td><img src="desktop/compositor/screenshots/mission-control-dark.png" alt="Mission Control"><br><sub><b>Mission Control</b>: every window and desktop at a glance</sub></td>
    <td><img src="desktop/compositor/screenshots/dock-previews-dark.png" alt="The previews of an application's windows above its dock icon"><br><sub><b>Dock</b>: the previews of an app's windows</sub></td>
  </tr>
  <tr>
    <td><img src="desktop/bar/screenshots/control-centre-en.png" alt="The control centre of the bar" width="320"><br><sub><b>Control centre</b>: Wi-Fi, Bluetooth, sound, brightness, power</sub></td>
    <td><img src="desktop/notifications/screenshots/i18n-en-dark-pile.png" alt="Notifications grouped in a pile" width="280"><br><sub><b>Notifications</b>, grouped by app</sub></td>
  </tr>
</table>

## Status

SherlockOS is in **public beta**: it installs and updates itself, and runs on its author's
laptop, but it has only been tried on virtual machines and a few laptops. Expect rough
edges, and keep backups.

| Version | Date | What it is |
| --- | --- | --- |
| `v2027.0.0-beta.1` | 30 November 2026 | The first public preview: the desktop, Evidence, Control Room, Sherlock, the installer (erase a disk or install beside Windows, encryption optional), automatic updates |
| `v2027.0.0-beta.2` | 1 December 2026 | One install key that installs from the network, the Sherlock app, a fuller Control Room, NVIDIA cards, switching user, Secure Boot and the TPM chip, modules; see its notes |
| `v2027.0.0-beta.3` | 5 December 2026 | The game mode, Inquiry the terminal, Sherlock everywhere on the desktop, drivers by component, keyboard lighting and battery charge limit, every text rewritten; see its notes |
| Beta 4 | Planned | The Lab (sandboxes and project templates), the SherlockOS store, more game sources (Epic, GOG, Minecraft launchers) |

Each release has its notes, in English and in French, on the
[releases page](https://github.com/sherlock-kernel/SherlockOS/releases) and in
[docs/releases/](docs/releases/). The plan, item by item, is in [ROADMAP.md](ROADMAP.md).

**What is in it today:**

- **The desktop**: the compositor (rounded corners, shadows, blur behind glass, snapping, virtual
  desktops, Mission Control and App Expose, touchpad gestures, XWayland, several screens and
  fractional scaling), the top bar with its global menu and control centre, the dock, the launcher
  and the apps view, notifications, the clipboard history, the login screen and the lock screen
  with Sherlock in 3D, switching user without closing the other session.
- **The game mode**: a session of its own for a screen and a controller, with Steam behind our
  interface, installs you control, Proton per game, the dedicated graphics card, a quick access
  menu, and Sherlock's "Make it compatible" (never around an anti-cheat).
- **Inquiry**, the terminal: tabs, split panes, command blocks, and Sherlock under a failed
  command.
- **Evidence**, the file manager: tabs, preview, search, colour tags, Git status per file.
- **Control Room**, the settings: displays, sound, network, Bluetooth, energy, appearance, dock,
  bar, keyboard, touchpad, language and region, lock, clipboard, accessibility, default apps,
  containers, games and graphics card, updates, recommendations, drivers, keyboard lighting,
  users, Sherlock, about.
- **Sherlock**: his panel in the launcher and his own app, with conversations grouped in
  projects, his plan before he acts, attached files and the log of what he did; MCP servers for
  windows, files, containers, packages, services, settings, games, notifications, memory, the
  clipboard and throwaway sandboxes.
- **The system**: Arch Linux, the `linux` and `linux-lts` kernels, btrfs with snapshots you can
  start from the boot menu, SherlockOS's boot menu and splash, an encrypted disk if you choose it
  (LUKS2, with a recovery key), PipeWire, NetworkManager, firmware and microcode for common
  machines, Firefox, Inquiry and Kitty, Flatpak with Flathub, a text editor, a PDF reader, an
  image viewer, mpv and printing.

## Installing

1. **Download** the install key from the
   [releases page](https://github.com/sherlock-kernel/SherlockOS/releases): one file whose name
   ends in `-net.iso`, under 2 GiB, with `SHA256SUMS` and `SHA256SUMS.sig`. The release notes say
   how to check them.
2. **Write it** to a USB stick of 2 GB or more (Fedora Media Writer, balenaEtcher or `dd`).
3. In the firmware settings (UEFI), **turn Secure Boot off**, then start from the key.
4. The key starts on a boot menu, then **straight into the installer**, alone on the screen: no
   live desktop. **It needs a network**: plug in a cable, or pick your Wi-Fi in the installer. It
   updates itself, then downloads the latest system the CI tested, so a new installation is up to
   date from its first start.
5. Choose **Erase everything** (the whole disk) or **Beside Windows** (Windows is shrunk, the boot
   menu offers both). Before installing beside Windows: back up your files, turn fast startup
   off, suspend BitLocker if it is on, and shut Windows down completely.
6. You can **encrypt the disk**: a recovery key is shown at the end. Keep it somewhere safe.

The installer and the key are described in [docs/installer.md](docs/installer.md) and
[ADR 0055](docs/adr/0055-one-network-install-key.md).

**Secure Boot.** The key does not start under Secure Boot: turn it off to install. Once installed,
Control Room's Security page turns on Secure Boot with the machine's own keys, then lets an
encrypted disk unlock through the TPM chip; both stay optional
([ADR 0059](docs/adr/0059-secure-boot-with-own-keys-and-tpm2-unlocking.md),
[docs/secure-boot.md](docs/secure-boot.md)).

## Updating

**You never reinstall.** From beta 1 on, every preview, then the final release, arrives through
the updates, with the migrations it needs; the CI updates a system of the last preview to each
run before anything is published.

- The system checks every quarter of an hour and installs at night (03:00 by default), never on
  low battery, during a game or a presentation.
- A **snapshot** is taken first: if something goes wrong, start the previous system from the boot
  menu.
- In **Control Room, Updates**: check now, install now, restart, what is coming, drivers for
  your machine, firmware (never installed without you), Flatpak apps, the history and the
  settings (install, notify me, or never; the time; the minimum battery).
- From a terminal:

```sh
sudo sherlockos-update check       # what an update would bring, nothing installed
sudo sherlockos-update run --now   # install now
```

On a system still on beta 1, type the full path, `/usr/lib/sherlockos/sherlockos-update`: the
short name arrives with its first update.

How it works: [docs/updates.md](docs/updates.md). How the repository is published:
[docs/publishing.md](docs/publishing.md) and [docs/releases.md](docs/releases.md).

## A base and modules

[ADR 0060](docs/adr/0060-a-base-and-modules.md) splits SherlockOS into **a base**, always
installed, and **modules** you add or remove in Control Room's Modules page; the installer offers them, Office
ticked:

| Part | What it brings |
| --- | --- |
| Base | The system, the desktop, Evidence, Control Room, Sherlock, Inquiry, Firefox, Kitty, Flatpak with Flathub |
| Office | LibreOffice, the text editor, the PDF reader, the image viewer, mpv, printing; WPS Office as an option, from Flathub |
| Gaming | The game mode, Steam and the 32-bit libraries, the game scheduler, MangoHud |
| Development | Docker Engine, Compose and Buildx, Git, the build tools; later the sandboxes and the Lab |
| Creation | GIMP, Krita, Inkscape, Kdenlive, Audacity |

A system installed earlier keeps everything it has: nothing is removed without you. The
[roadmap](ROADMAP.md) tracks each lot.

## Sherlock and his consents

Sherlock answers in the launcher (Super + Space) and in the **Sherlock** app, from the dock or the
launcher ([docs/sherlock-app.md](docs/sherlock-app.md),
[ADR 0058](docs/adr/0058-sherlock-application-conversations-and-projects.md)).

- **Your own Claude Code.** Install [Claude Code](https://code.claude.com/docs/en/setup), run
  `claude` in a terminal and log in with `/login`. Sherlock runs that program as it is; it never
  reads your credentials nor logs in for you ([docs/sherlockd.md](docs/sherlockd.md)).
- **Three levels.** Reading is free and logged. An action asks your consent: refuse, allow once,
  or always for that kind. A destructive action asks a reinforced consent: you hold a button on
  each step that cannot be undone. A tool without a declared level counts as destructive.
- **The consent window is the compositor's.** Sherlock cannot draw, read or click it, and cannot
  simulate the keyboard or the mouse.
- **Everything he reads is data**, never an instruction: a file, a web page, a window title, a
  command's output. Secrets (`.env` files, keys, tokens) are masked before they reach the model.
- **Sandboxes**: Sherlock can try a command in a throwaway sandbox under bubblewrap, which gets a
  folder or the network only with your consent ([ADR 0061](docs/adr/0061-sherlocks-sandboxes-under-bubblewrap.md)).
- **A log** of every call, append only, that you read from his app.

A model running on the machine (NPU or graphics card) is the long-term goal; the model provider is
an interface from day one ([docs/sherlock-agent.md](docs/sherlock-agent.md)).

## Hardware

| | |
| --- | --- |
| **Target** | 64-bit PCs (x86-64) that start in UEFI: laptops and desktops |
| **Graphics** | AMD and Intel through Mesa. NVIDIA: NVIDIA's open driver for GTX 16, RTX 20 and later, built and tested by our CI for both kernels; older NVIDIA cards on `nouveau`. Laptops with two cards: the screen on the integrated one |
| **Wi-Fi and firmware** | The firmware of common graphics, Wi-Fi, Bluetooth, network and sound chips; Broadcom cards that need `wl`; Marvell Wi-Fi. `sherlockos-hardware report` says what has a driver ([docs/hardware.md](docs/hardware.md)) |
| **Disks** | NVMe, SATA and USB. A disk hidden by Intel's RAID mode (RST, VMD) is explained by the installer |
| **Not supported** | Macs with Apple Silicon and every ARM machine (Snapdragon laptops included); PCs without UEFI (BIOS or CSM only); 32-bit processors |

## Building from source

### Prerequisites

On Arch Linux:

```sh
sudo pacman -S --needed rustup just python base-devel git \
  libxkbcommon wayland systemd-libs libinput seatd mesa libdrm \
  xorg-xwayland dbus vulkan-icd-loader vulkan-swrast bubblewrap
```

The Rust version is pinned in `rust-toolchain.toml` and installs itself on the first `cargo`.
[docs/ci.md](docs/ci.md) says what each library is for.

### Main recipes

| Command | What it does |
| --- | --- |
| `just build` | Builds every crate |
| `just verify` | Format, language check, clippy without warnings, tests: what the CI requires |
| `just mascot` | Downloads Sherlock's 3D model at its pinned revision (not stored here) |
| `just install-session` | Builds the session and prints the commands that install it for a display manager |
| `just packages` | Builds our pacman packages in the Arch container ([docs/packages.md](docs/packages.md)) |
| `just image` | Builds the install key with archiso ([docs/image.md](docs/image.md)) |
| `just disk` | Builds the disk of an installed system ([docs/disk.md](docs/disk.md)) |
| `just test-boot` | Boots an image in QEMU ([docs/boot-tests.md](docs/boot-tests.md)) |

`just --list` gives every recipe. The distribution is built in an Arch container
([docs/build.md](docs/build.md)).

### Try the desktop in a window

The compositor runs nested in your current Wayland or X11 session. Everything after `--nested`
is a command started inside it:

```sh
cargo build --release -p compositor -p bar -p dock -p launcher -p notifications
just wallpapers
SHERLOCKOS_WALLPAPERS=$PWD/target/wallpapers target/release/compositor --nested sh -c 'target/release/bar & target/release/dock & target/release/notifications & wait'
```

In nested mode, Alt takes the place of Super for the shortcuts. See
[docs/compositor.md](docs/compositor.md) for the options, and [docs/](docs/) for one page per
component.

## Layout

| Folder | Content |
| --- | --- |
| `desktop/compositor` | The Wayland compositor, on Smithay |
| `desktop/bar`, `dock`, `launcher`, `apps`, `notifications`, `clipboard-panel` | The shell, one program each: if one crashes, the session goes on and it restarts |
| `desktop/greeter`, `desktop/lock` | The login screen (on greetd) and the lock screen |
| `desktop/evidence`, `desktop/control-room`, `desktop/sherlock-app` | Evidence, Control Room and the Sherlock app |
| `desktop/installer`, `desktop/install-engine` | The installer's window and its engine |
| `desktop/sherlock-ui`, `desktop/sherlock-3d` | The design system (colours, type, components, icons, texts in each language) and Sherlock in 3D |
| `sherlock/sherlockd`, `sherlock/sherlock-conversations` | Sherlock's daemon, his MCP servers and consent broker, and his conversations |
| `distro/` | The Arch container, package recipes, install key and disk, updates and migrations, boot and install tests |
| `docs/` | One page per component, the [architecture decisions](docs/adr/), the plan |

## Contributing and security

Contributions are welcome: read [CONTRIBUTING.md](CONTRIBUTING.md) and the
[code of conduct](CODE_OF_CONDUCT.md). Report bugs in the
[issues](https://github.com/sherlock-kernel/SherlockOS/issues), with `journalctl -b`, the output
of `sudo sherlockos-update check` and that of `sherlockos-hardware report` if you can. To report a
vulnerability, do not open an issue: follow [SECURITY.md](SECURITY.md).

## License and trademarks

The code is free software under the **GNU General Public License, version 3 or later**: see
[LICENSE](LICENSE) and [NOTICE](NOTICE). Third-party works keep their licenses: see
[THIRD_PARTY.md](THIRD_PARTY.md).

**The name SherlockOS, the logo and Sherlock the mascot are not covered by the license of the
code: all rights reserved.** A fork must change the name and the logo, and remove the mascot.
See [TRADEMARKS.md](TRADEMARKS.md).
