# Overview

SherlockOS is a personal Linux operating system, a passion project with no customer nor
commercial deadline. The goal is a version 0.1 good enough for daily use on a laptop.

It rests on three ideas:

- **A desktop entirely of its own, in Rust.** Compositor, bar, dock, launcher, notifications,
  login screen, files, settings and terminal are written for the project. The finish aimed at is
  that of a Mac: smooth, consistent, careful in the details. The visual identity is the
  project's own (`docs/identity.md`), not a copy of macOS.
- **Sherlock, an AI agent built into the system.** Sherlock is both the animated mascot of the
  OS and an agent that acts on the system when asked. It goes through MCP servers and asks for
  consent before any action (`docs/sherlock-agent.md`).
- **An OS made to develop and to play.** Docker is built in, with sandboxes and development
  tools preinstalled. Steam and Proton run, with a game mode tuned for NVIDIA cards.

The principle that ties it all: every function of the system is exposed through an API, and that
same API serves the interface and Sherlock. Nothing a setting does may be out of the agent's
reach, and the agent may do nothing the interface does not allow.

The system is based on Arch Linux (ADR 0040): Arch's packages as they are, our programs in our
own signed pacman repository on top, the image built with archiso. It uses glibc, systemd and
pacman. How to write the name SherlockOS is in ADR 0022. The milestones and lots are in
`docs/plan.md` and `ROADMAP.md`.

Nothing is written for one machine in particular: everything goes through hardware detection, so
that the OS also starts on an AMD, an Intel or an NVIDIA machine alone. The interface is in
French, addressing the user as "tu", in short and plain sentences; the default keyboard is the
French AZERTY.

## The building blocks

Each block has a folder in the repository and one or more boards in `docs/design/`.

### The base, in `distro/`

- Arch Linux, read at a frozen date of Arch's archive (ADR 0040). Our packages are built in an
  `archlinux` container, the image with archiso, and each image is tested in QEMU.
- glibc, systemd, pacman and makepkg. Our recipes (PKGBUILD) cover only our programs and the
  few Arch packages we must change.
- A generic kernel with the usual drivers as modules, complete firmware.
- 64-bit and 32-bit libraries, since Steam needs both.
- Mesa for AMD and Intel, NVIDIA's driver with open kernel modules at a pinned version.
- PipeWire for sound, D-Bus, Docker Engine and Compose active from boot.
- GRUB with a theme of its own, then an animated boot screen with Sherlock.
- Networking through NetworkManager (ADR 0043).

### The compositor, in `desktop/compositor`

- Written in Rust with Smithay: a Wayland compositor, with XWayland for X11 applications.
- Floating windows that snap to half the screen. Named and numbered workspaces.
- Rounded corners, shadows, blur behind glass surfaces, spring animations, 60 frames per
  second held.
- Two graphics cards: display on one, games rendered on the other.
- A fullscreen game is shown directly, without composition.
- It draws Sherlock's consent window itself: no other program can draw it or click in it.
- Shortcuts: Super + Space calls Sherlock, Super + L locks, Super + Q closes the window,
  Super + M minimizes, Super + arrows snap or maximize, Super + G enters the game mode,
  Super + comma opens the settings.

### The shell, in `desktop/`

The bar, the dock, the launcher and the notifications are separate programs, anchored to the
screen through layer-shell. If one crashes, the session goes on and it restarts.

- **Top bar.** Floating, 36 pixels. On the left the Sherlock button, the active application's
  name and its menus. In the middle the workspaces. On the right the running containers, the
  sandboxes, network, sound, battery, date and time.
- **Dock.** Floating, centered at the bottom. Icons grow around the pointer and push their
  neighbors. A dot marks open applications. Sherlock is in the middle. A right click opens the
  application's menu. The dock hides in game mode.
- **Launcher.** A search field that returns applications, settings, files, and an entry to hand
  the request to Sherlock.
- **Notifications.** A center of notifications grouped by application, with action buttons.
  Silenced in game mode.
- **Quick settings.** Wi-Fi, Bluetooth, do not disturb, game mode, volume, brightness, graphics
  card, power profile.
- **Menus.** The Sherlock menu (session, settings, updates, lock, power off), application menus
  with submenus, the desktop's right click.

### Login and lock

- The login screen relies on greetd for authentication; only the interface is ours.
- It offers two sessions: Desktop and Game mode.
- Once the session is locked, no window is visible nor clickable.

### The applications

- **Files.** Sidebar with favorites, Docker volumes, sandboxes, trash. Grid, list and column
  views. Breadcrumb. Git state per file in a repository. A preview panel with actions by file
  type: build the image of a Dockerfile, run in a sandbox.
- **Terminal.** Our interface on an existing emulation engine. A segmented prompt: folder,
  branch and git state, project language, containers, duration. Each command and its output form
  a block to copy, rerun or fold. The project's recipes run in a click. Under an error, Sherlock
  offers an explanation or a fix.
- **Settings.** Network, Bluetooth, screens, sound, appearance, dock and bar, Sherlock,
  containers, game and graphics card, updates, users, about. Each setting goes through the API
  that Sherlock uses too.
- **Lab.** The development environment: projects, sandboxes, containers, installed tools,
  project templates. A sandbox is a disposable space built on Docker: its network can be cut,
  the home folder hidden, it can be frozen or thrown away.
- **Games.** Steam's library and catalog in our interface. The Steam client runs without a
  window in the background; purchases go to Steam.

### The game mode

- A fullscreen session, driven with a gamepad, that opens straight on the library.
- During a game: notifications silenced, containers and sandboxes paused, performance power
  profile, dock hidden.
- On NVIDIA: variable refresh rate, frame limiter, shader cache kept.

### The installer

- Six steps: language and keyboard, disk, account, profile, summary, installation.
- Three disk modes: next to the existing system, the whole disk, partitions by hand. Nothing is
  written before the summary.
- Three profiles: Development, Game, NVIDIA driver. The graphics card is detected.
- Sherlock goes along each step with a sentence of help.

## Glossary

| Term | Meaning in this project |
| --- | --- |
| Lot | A unit of work that fits in one pull request, with an ID such as D-10 |
| Milestone | A state of the project checked by an exit criterion, from J0 to J11 |
| ADR | An architecture decision record, in `docs/adr/` |
| Board | A screen of the design, in `docs/design/planches/` |
| Reference laptop | The machine on which everything is tested first: AMD processor, NVIDIA card wired to the HDMI port |
| Compositor | The program that shows the windows and receives the keyboard and the mouse |
| Shell | The bar, the dock, the launcher and the notifications |
| layer-shell | The protocol that anchors a program to an edge of the screen |
| MCP | Model Context Protocol: how an AI agent calls tools |
| Consent broker | The check every action of Sherlock goes through |
| Sandbox | A disposable, isolated space to try code or a command |
| Explicit synchronization | The way of sharing images that NVIDIA's driver expects under Wayland |
| RTD3 | The NVIDIA card's sleep when it is not used |
