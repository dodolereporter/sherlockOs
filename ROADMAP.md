# Roadmap

Everything planned for SherlockOS, by milestone and by area, with its state and the ID of its
lot. A lot is one unit of work that fits in one pull request; its ID prefixes the commits
(`D-10: …`). The detailed plan, in French, is `docs/plan.md`; the decisions are in `docs/adr/`.

States:

- **Done**: merged into `main`.
- **In review**: a pull request is open, or a contributor is working on it now.
- **Planned**: not started.
- **Partly done**, **Paused**, **Open question**: said as such; an open question waits for a decision.

A milestone is reached when its exit criterion is checked, not when its lots are written.
The first public beta, `2027.0.x` (ADR 0046), is the merge of both tracks (J10): the desktop,
developed first on an existing distribution, running on the project's own base.

| Milestone | Content | Exit criterion | State |
| --- | --- | --- | --- |
| J0 Foundations | Repository, CI, build container, QEMU bench, toolkit choice | CI green, a minimal image boots in QEMU unattended | Reached |
| J1 Nested compositor | Windows, moving, corners, shadows, XWayland | A browser and a terminal run in the compositor, in a window | Reached |
| J2 Shell | Bar, dock, launcher, notifications, component library | The desktop of the design is reproduced, animated dock included | Reached |
| J3 Real session | DRM, login, lock, portals, settings, files | A week of daily work on it without going back to another desktop | In progress: the features done, the week of daily work to check |
| J4 Sherlock v1 | Daemon, consents, journal, five MCP servers, animated mascot | The "restart front-next" scenario works end to end, consent included | Nearly done: the real trials remain |
| J5 Bootable base | Arch Linux base, our signed pacman repository, archiso image factory | The image rebuilds from scratch in CI and takes a package update | Nearly done: the image builds and boots in CI, the signed repository, the updates and the upgrade test are in `main`; multilib and Docker in review |
| J6 Desktop on our base | Arch's graphics stack, sound, network, our session by default | The desktop starts on our base in QEMU, then on real hardware | In progress: the key and the installed disk boot to our login screen in QEMU; installed on the reference laptop with beta 1 |
| J7 NVIDIA, Steam, Proton | Driver, 32-bit libraries, Steam, gamepads | Three Proton games start on an NVIDIA card | Planned |
| J8 Game mode | Games app, fullscreen session, NVIDIA profile, containers paused | From boot to a game with a gamepad, without touching the keyboard | Planned |
| J9 Lab | Native Docker, sandboxes, tools, project templates | A sandbox is created, frozen and thrown away; a project template starts in one click | Planned |
| J10 First public beta, `2027.0.x` | Dual-boot install, updates, hardware tests | Two weeks of daily use without going back | In progress: beta 1 published (see "Betas" below) |
| J11 Boot and installer | Themed boot menu, boot splash, graphical installer | A full install beside an existing system, without a command line | In progress: the boot menu theme, the splash and the installer are in `main`; the network install key in review |

### Betas

The versions are cut by hand from `main` (`docs/releases.md`); every one is kept.

| Beta | Content | State |
| --- | --- | --- |
| `v2027.0.0-beta.1` | The first public preview: what `main` held then | Published on 30 November 2026 |
| `v2027.0.0-beta.2` | Everything planned up to J6, with NVIDIA's modules (J-10), Secure Boot and the disk unlocked by the TPM, the network install key, Sherlock's application (A-28) and the base with its modules (S-30, ADR 0060) | In progress |
| Beta 3 | J7 to J9: Steam and Proton, game mode, the Lab | Planned |

From beta 1 on, an installed system is never asked to install again: what changes outside the
packages goes through a migration of `sherlockos-update`, and the CI updates a system of the last
preview to each run (S-25d to S-25f).

---

## J0: foundations (reached)

| ID | Item | State |
| --- | --- | --- |
| Q-01 | Repository skeleton, rules, ADR template, pinned Rust version | Done |
| Q-02 | Rust CI: format, clippy without warnings, tests | Done |
| Q-03 | Build container of the distribution | Done |
| Q-04 | QEMU boot bench: headless boot, serial marker, screenshot | Done |
| D-00 | iced against Slint: iced chosen (ADR 0014) | Done |
| Q-07 | All development in English (ADR 0017) | Done |
| Q-08 | Language check in `just verify` and in CI, sturdier boot marker | Done |
| Q-09 | CI runner disk space | Done |
| Q-05 | Visual tests of the desktop: screenshots compared with a reference, a rendering regression fails CI | Done (#677) |
| Q-06 | Weekly watch of package versions and security issues | Done |

## J1: nested compositor (reached)

| ID | Item | State |
| --- | --- | --- |
| D-10 | Minimal compositor: windows, keyboard, mouse, move, resize | Done |
| D-11 | Rendering: rounded corners, shadows, spring animations | Done |
| D-12 | Layer-shell, several screens, fractional scaling | Done |
| D-13 | XWayland | Done |
| D-17 | Window handling: grab band, cursors, snapping to edges, keyboard snapping | Done |
| D-02 | GPU rendering of the shell (ADR 0018) | Done |
| D-06 | linux-dmabuf in the compositor | Done |
| D-11b | Size-only snapping (animated since D-18c1); the blur and closing animation parts moved to D-34 and D-37 | Done |

## J2: shell (reached)

| ID | Item | State |
| --- | --- | --- |
| D-01 | `sherlock-ui`: colors, radii, type, base components, logo | Done |
| D-03 | Application icons | Done |
| D-04 | Wallpapers | Done |
| D-05a, D-05b, D-05c | Light theme, switched live, automatic mode by the hour (ADR 0019) | Done |
| D-07 | Cursor theme | Done |
| D-08 | Window decorations | Done |
| D-09, D-09b | GTK and Qt themes that follow the desktop | Done |
| D-18a | Private shell protocol `sherlock-shell-v1` (ADR 0021) | Done |
| D-18w | Virtual workspaces (`ext-workspace-v1`) | Done |
| D-18b, D-18c1, D-18c2, D-18d | Working bar, maximized windows, dock on the protocol, smart hiding | Done |
| D-19, D-19b, Q-14 | Genie effect when minimizing into the dock | Done |
| D-20, D-20b, D-20c, D-20d | Top bar, control centre, calendar, notification centre, battery, Bluetooth | Done |
| D-21, D-21b | Dock with magnification, bounce, smooth add and remove, reorder by drag | Done |
| D-22a, D-22b | Launcher and search, calculator, system commands, files | Done |
| D-23 | Notifications | Done |
| D-27, E-01a, E-01b, E-01c, Q-13 | Evidence, the file manager: views, multiple selection, context menu, "Open with" | Done |
| D-31 | Touchpad gestures | Done |
| D-33 | Mission Control | Done |
| D-34 | Window opening and closing animations | Done |
| P-01 | Compositor performance | Done |
| UI-01 to UI-07 | Design system audit: animated switch, ellipsis, hover and press states, exit animations everywhere, cursors | Done |
| C-01a, C-01b | Compositor fixes: windows under the bar, larger window buttons, default wallpaper | Done |
| Q-10 | The name SherlockOS (ADR 0022) | Done |
| Q-11, Q-15 | Pointer focus after restoring, small fixes | Done |

---

## J3: real session (in progress)

The features of the milestone are in `main` but a few; its exit criterion, a week of daily work
on the desktop, is still to be checked on the reference laptop.

### Session, security and power

| ID | Item | State |
| --- | --- | --- |
| D-14 | Real session: DRM, libseat, VT switching, entry for a display manager | Done |
| Q-12 | The session's own D-Bus | Done |
| D-35a, D-35c | Media keys with an on-screen display, simple screenshot | Done |
| D-35b | XWayland on by default, polkit agent, keyring, file portal | Done |
| D-35d | Elastic on-screen display, keyboard backlight | Done |
| D-25a, D-25b, D-25c | Secure lock: strict `ext-session-lock-v1`, PAM off the UI thread, Sherlock in 3D, rescue mode, lock on inactivity, before sleep and on the lid (ADR 0023) | Done |
| D-25d | Sherlock's bubble follows the theme | Done |
| D-25e | The lock comes down like a curtain | Done (#247) |
| D-25f | A hung lock program is replaced, PAM time limit, log on disk | Done |
| D-25g | Input watched while locked, a lock blind to keys is replaced | Done (#247) |
| D-25h to D-25m | Lock watchdog tolerant of a slow start under load, and the lock's follow-ups | Done (#247) |
| D-25i | Network, keyboard layout and battery at the bottom of the lock; Sherlock waves before power off | Done |
| D-25n | Wrong passwords counted and slowed by the lock itself, never locked for good (`pam_faillock` cannot work with the user's rights) | Done |
| D-25o | The screens darken with a countdown before inactivity locks the session | Done |
| D-38 | Screens off like an old television, a veil before inactivity, sleep and wake | Done (#247) |
| D-43 | No lock on inactivity while a video plays (idle-inhibit) | Done (#247) |
| D-47 | logind's idle inhibitor held during a fullscreen video, a game or a presentation | Done |
| D-44 | XDG autostart | Done |
| D-53 | Every application the session starts in a systemd scope of its own, its output in the user's journal (`docs/app-logs.md`) | Done (#748) |
| D-46, Q-39 | Layer-shell offered on the shell socket only; the session's programs out of `PATH` | Done (#247) |

### Login

| ID | Item | State |
| --- | --- | --- |
| D-24a | The compositor's greeter mode and a greetd client (ADR 0026) | Done (#247) |
| D-24b | Login screen: users, sessions (Desktop or Game mode), Sherlock | Done (#247) |
| D-24c | `just install-greeter`, arrival of the bar and the dock | Done (#247) |
| D-24d | A single bubble, Sherlock looks at the field, elements enter and leave one by one | Done (#247) |
| D-24e | The curtain: login, session and lock on one frozen picture | Done (#247) |
| D-24f | Session command quoted for greetd, bounded waits | Done (#247) |
| D-24g | The desktop revealed: the wallpaper zooms back under the blurred curtain, the windows reappear one by one | Done |
| Q-61, Q-62 | The keyboard and the form on the screen that shows it, the form follows the pointer's screen | Done |
| D-49 | Reopen the last session's applications | Done (#672) |
| D-24h | A way back from the password to the choice of the user | Done (#686) |
| D-24i | The login screen writes to the journal, as `sherlockos-greeter` | Done (#710) |
| D-24j | A commit drawn once its GPU work is done (the login screen frozen until the mouse moved) | Done (#721) |
| D-24m | Switching user starts our login screen on a free console from 8 to 12 (ADR 0056) | Done (#731) |
| D-24n to D-24r | "Switch user" from the lock screen and the bar, back to one's session, an administrator's password to power off with two sessions (`docs/greeter.md`, ADR 0056) | Done (#745) |
| Q-106, Q-107 | The lock screen checks the password through Arch's `system-auth`, shows the account's full name | Done |

### Bar and notifications

| ID | Item | State |
| --- | --- | --- |
| D-36a to D-36d | Global menu (DBusMenu, registrar), Sherlock menu wired to Control Room, lock and power | Done |
| D-36e | Global menu of GTK applications (`org.gtk.Menus`, `gtk_shell1`) | Done (#676) |
| D-45, D-45a, D-45b, D-45c | Notification area behind a chevron, our own StatusNotifierWatcher and host, tray menus, icons kept by drag and drop, old X11 icons through `xembedsniproxy` | Done |
| Q-27, Q-48, Q-49, Q-59b | Bar icons sized alike, tray clicks and chevron fixed, no first call lost by the tray watcher | Done |
| D-20e, D-20f, D-20g, Q-72 | Control centre: Wi-Fi passwords asked again and hidden networks, Control Room opened on the right page, sound outputs, inputs and microphone | Done |
| D-23c to D-23f | Notification bubbles: texts and actions inside, close and swipe, piles by application, notification centre, Do not disturb, the macOS « × » badge | Done |
| D-32 | Battery, brightness and power profiles: in the bar, and Control Room's « Énergie » page | Done |

### Dock

| ID | Item | State |
| --- | --- | --- |
| D-21c1 | One icon per application, window list, "New window" | Done |
| D-21e | A fullscreen window covers the bar and the dock | Done |
| D-21g | A hidden dock reserves no space | Done |
| D-21d | Several windows of one application, reveal over fullscreen, pinning by drag with a "poof" | Done |
| D-21c2 | App Expose from the dock | Done |
| D-21f | The gap below the dock is part of it (Fitts's law) | Done |
| D-21h | Sherlock moves and leaves the dock like any pinned application, the dock's own menu | Done |
| D-21i | The dock's menu has its options, Hide and Force quit | Done |
| D-48 | App Expose with minimized windows and other workspaces; one dot per window, three at most | Done (#670) |
| D-21n, D-21o | Files dropped on the dock; a click on Sherlock asks the resident launcher | Done (#601, #719) |
| D-50, D-50b | Previews of an application's windows above its icon, when the pointer rests on it | Done (#690, #725) |
| D-51, D-52 | The dock reachable over the launcher; a click on the downloads stack opens it, the next folds it back | Done (#689, #692) |
| D-21j, D-21k, D-21k2a to D-21k2d | The trash and the downloads stack at the end of the dock, as macOS's: menu, stack icon, fan, grid or list, drag out of the stack | Done |
| D-21l, D-21m | Icons shrink when they do not fit, a click on Sherlock opens the launcher | Done |
| Q-60, Q-69, Q-73 | The dock's saver, theme icons for the trash and the stack, the downloads as a fan whatever their count | Done |

### Launcher and applications view

| ID | Item | State |
| --- | --- | --- |
| D-41a, D-41b | Applications view: dock button, F4, search, "Keep in Dock" | Done |
| P-02a, P-02b | Launcher and applications view kept resident, open in about 10 ms | Done |
| Q-21 | Launcher centered | Done |
| P-02c, P-02d, P-02e | Blurred wallpaper, zoom in and out, launcher results slide, the panel fits every screen above the dock | Done |
| D-41c | Four-finger pinch opens the applications view | Done |
| D-41d | Drag an icon from the view or the launcher to the dock | Done |
| UI-15 | The applications view as macOS Tahoe's Apps: a floating glass panel, category chips, recent applications, a grid or a list | Done |

### Compositor

| ID | Item | State |
| --- | --- | --- |
| D-29, D-29b | Clipboard between Wayland and X11: images, large data, primary selection, bounded pastes | Done |
| Q-22 | Touchpad scrolling stops cleanly | Done |
| Q-26 | Fix of the XWayland test | Done |
| D-19c, D-19d, D-19e | A window raised from behind comes forward with an animation; the genie with the real dock, into the edge of a hidden dock | Done |
| D-37a, D-37b | Blur behind glass, asked with `ext-background-effect-v1` (ADR 0027); blur everywhere translucent, `org_kde_kwin_blur`, "Reduce transparency" | Done |
| D-28b, D-28c | Screen and window capture for screen sharing, `ext-image-copy-capture-v1`, cursor, dmabuf (ADR 0028) | Done |
| D-28d1 to D-28d4, D-28f, D-28g | Our own screen-sharing portal: PipeWire, our picker, « Arrêter le partage » in the bar, stale portals restarted | Done |
| D-29c | Drag and drop between X11 and Wayland (XDND) | Done |
| D-35e1 to D-35e3 | Screenshot v2: area, window or screen, timer, magnifier, handles, floating thumbnail | Done |
| D-42a to D-42d | Clipboard history with Super+V: search, pins, privacy, its Control Room page (ADR 0030) | Done |
| D-42e | Clipboard history: the marks of a secret read from X11 applications too, `org.nspasteboard.AutoGeneratedType`, no item of a password manager ever shown, even read back from disk | Done (#674) |
| D-33b to D-33f | Mission Control: workspace strip and gesture, titles and close button, workspaces added and removed, three-finger swipe | Done |
| Q-31 | Super+comma opens Control Room | Done |
| Q-52 to Q-52d | An application brings its window forward (`xdg-activation-v1`, `_NET_ACTIVE_WINDOW`), else asks for attention; launches carry the click's token | Done |
| Q-57, Q-58, Q-63, Q-65 | Popups: the room around a menu kept clear, menus closing on a click elsewhere, one Wayland connection per application, a popup going away keeps the bar | Done |
| UI-14a, UI-14b | Continuous corners, in the compositor and in every component | Done |
| Q-35 | Check and fix: invisible but clickable X11 windows (a still pointer follows the windows), Super+click through the top layer (bar and dock only) | Done (#666) |
| D-24k, D-24l, Q-143 | Windows' menus over the bar and the dock and on their own screen; minimize, maximize and close on windows that draw their own title bar | Done (#722, #730, #734) |
| - | Text input method and accent input beyond dead keys | Open question |
| - | GlobalShortcuts portal (push-to-talk) and key forwarding to XWayland applications | Planned (with J-16) |

### Evidence

| ID | Item | State |
| --- | --- | --- |
| E-01a, E-01b | Multiple selection drawn as one block, right-click menu | Done |
| E-02a to E-02c | Menus, submenus, completion lists and tooltips as real popups on Wayland (ADR 0029) | Done |
| E-03 | Drag and drop out of and into Evidence, copy and paste of files between applications | Done |
| E-04a to E-04d | Path bar: breadcrumb, field with completion, "Go to folder", folded folders | Done |
| E-05 to E-12 | Folding columns, safer files, network servers through gvfs, preview, folder watching, undo and redo, copies with progress, Quick Look | Done |
| D-27b | Tabs and more views | Done |
| E-13a to E-13d, E-14 | Icons, columns, gallery and list views remembered per folder, thumbnails in the freedesktop cache | Done |
| E-15a, E-15b | Search tokens; group and sort from a « Présentation » menu | Done (#429, #430) |
| E-16a to E-16c | Filled folders, file-type icons from the theme, SherlockOS's theme first | Done (#470, #473, #487) |
| E-17a, E-17b | Primary selection in Evidence's and Control Room's fields | Done |
| E-18a, E-18b | Colour tags as the Finder's, in the sidebar and the search | Done (#545, #546) |
| E-19 | Drag and drop everywhere: onto the sidebar, through the document portal | Done (#594) |
| E-20 to E-20d | SherlockOS's own icons for the file types, places and states; the author's icons in Control Room; Sherlock's application tile and desktop entry | Done (#625, #713, #724, #754) |
| E-21, E-22 | A press takes an item, the lasso on the background only, Evidence's own log; the sidebar's edge on the window's body | Done (#706, #738) |
| UI-12a, UI-12b | Blur behind Evidence's popups, sidebar and sheets | Done |

### Control Room

| ID | Item | State |
| --- | --- | --- |
| D-26a, D-26a2 | Appearance, touchpad, sound, lock, default applications; every setting survives a restart | Done |
| D-26a3, D-26b1 to D-26b5 | Displays page: resolution, scale, refresh rate, layout, a change undone after 15 s, through `wlr-output-management` (ADR 0025) | Done |
| D-26c1, D-26c2 | Keyboard page (layout, repeat) and gesture settings | Done |
| D-26p, D-26q | Accessibility page: reduce motion and transparency, contrast, "Visual effects" (full, reduced, none); light mode by itself on a slow machine | Done |
| D-26d, D-26i, D-26j | Changes made elsewhere followed, files off the interface thread, search that scrolls to the setting | Done |
| D-26n1 to D-26n3, D-26o1, D-26o2 | Network and Bluetooth pages, shared with the bar through `system-services` | Done |
| CR-01a to CR-01c | Control Room on `iced_exwlshell` under Wayland: one connection, dropdown lists as popups, blur behind its lists and sidebar | Done |
| D-26l | « Dock »: size, magnification, hiding and edge moved from « Apparence », Sherlock and the downloads stack, how it opens, shows and sorts | Done |
| D-26e, D-26h | « À propos »: version, codename, build, kernel, release notes, model, processor, memory, graphics cards, disk | Done |
| D-26k1 to D-26k6 | « Mises à jour »: the state of `sherlockos-update`, « Rechercher », « Installer maintenant », « Redémarrer », the progress of a run, what is coming (security fixes first, ours, Arch's, drivers, firmware with consent, Flatpak's applications), the settings, the snapshot to go back to, the history | Done |
| D-26r | « Utilisateurs » on AccountsService: the accounts, a new one, a name, a picture, a password, a removal | Done (#742) |
| D-26s | « Barre » (date, seconds, battery percentage, followed live by the bar), « Conteneurs » (Docker through its socket: service, containers started and stopped, disk space), « Jeu et carte graphique » (cards, drivers, sleep, screens, NVIDIA's modules installed, the card that draws the desktop) | Done (#751) |
| D-26t | The sidebar in sections (« Connexions », « Écrans et son », « Personnalisation », « Saisie », « Sécurité et comptes », « Système »), each page declaring its own | In review (#756) |
| D-26u | « Utilisateurs »: an existing account made an administrator or a standard one, never the last administrator | Done (#757) |

### Design system and icons

| ID | Item | State |
| --- | --- | --- |
| UI-01 to UI-09 | Toggles, ellipsis, pointer shapes, panels under the bar, animated menus and panels, smooth icons, panels that fit the screen, GPU rendering on Intel and NVIDIA | Done |
| UI-11 | An overlay scrollbar in the manner of macOS, in every scroll area | Done |
| UI-12c | Blur behind the clipboard panel and the screen-share picker | Done |
| UI-13, UI-13b, UI-13c | SherlockOS's icon theme from 1024-pixel sources, the author's 49 icons, the desktop's continuous corners | Done |
| UI-13d | The icon theme made at the build, sources optimized without loss | Done (#540) |
| UI-13e | The developer file icons, their aliases and types | Done (#596) |

### Sherlock's mascot

| ID | Item | State |
| --- | --- | --- |
| D-30a to D-30d | `sherlock-3d`: glTF, wgpu, clips, gaze driven by code, one eye open, lights (ADR 0024) | Done |
| D-30e | Softer lights, the face no longer turns white | Done |
| Q-33, Q-50 | The still fallback picture stays in its frame; the eyes turn together | Done |
| M-01 | Sherlock's eyes and head follow the pointer, then rest and glance around | Done (#581) |
| M-02 | Seasonal outfits chosen by the local date: the ten of the model's repository, Christmas in the winter one until its own exists, « Tenues de saison » in Control Room | In review |

### Hardware

| ID | Item | State |
| --- | --- | --- |
| D-15 | Explicit synchronization and direct scan-out in fullscreen | Done |
| D-16 | Several GPUs: the HDMI screen on the NVIDIA card drawn on the AMD chip, the card opened only while a screen is plugged in | Done |
| D-39, D-39b | Super+P projection picker, remembered per screen; notifications only on the laptop while presenting | Done |
| D-40 | NVIDIA as the main card | Done |
| Q-67, Q-68 | The projection picker and each screen's frames in the log, tests of duplicated screens | Done |
| UI-09 | GPU rendering of the shell on Intel and NVIDIA chips | Done |
| D-26q | Performance detection for older PCs: the light mode by itself | Done |

### Quality and project

| ID | Item | State |
| --- | --- | --- |
| Q-18 to Q-30, Q-30b | Flaky tests fixed at their cause, made-up user name in tests, hotfixes, CI duration | Done |
| Q-32 | Investigate a dock panic at start without a screen | Done |
| Q-34 | The Arch Linux base decision: ADR 0040, ADRs 0002 and 0013 amended, plan | Done |
| Q-36, Q-36b | Public repository: README, license, roadmap, contributing, code of conduct, security policy | Done |
| Q-37 to Q-46 | Bounded reading of every file and stream, one atomic writer, nothing on the interface threads, fixes of the lock's input and the launcher's field | Done |
| Q-53 to Q-56, Q-59, Q-70, Q-71, Q-74, Q-75, Q-77 | `sherlock-ui` without iced checked in CI, ADRs accepted, every CI test bounded to five minutes, tests without timing the machine | Done |
| Q-76 | The rules gathered in `CONTRIBUTING.md`, identity and design in `docs` | Done (#544) |
| Q-78 | The preview tested without timing the machine | Done (#557) |
| Q-79 to Q-148 | The roadmap following `main`, the CI on the author's runners and GitHub's, heavy jobs only where needed, flaky tests fixed at their cause, the session's `PATH` and folders | Done |
| Q-110 | The user's journey on the installed disk: login with the keyboard, lock, every application of the menu | Done (#699) |
| I-01a, I-01b | Translations: ADR 0047 and their infrastructure, Evidence in French and English | Done (#554, #556) |
| I-02a to I-10 | The dock, the bar, the launcher, the compositor, the lock, Control Room, the notifications and Sherlock in French and English; the language and the keyboard chosen on the login screen; « Langue et région » in Control Room | Done |
| W-01 | The project's site, built and published with GitHub Pages | Not merged (#548, #549 closed) |

---

## J4: Sherlock v1 (nearly done)

Every lot of the milestone is in `main` but the real trials (A-25); the "restart front-next"
scenario passes end to end against a fake Docker daemon, and is to be tried with the real Claude
Code and Docker.

| ID | Item | State |
| --- | --- | --- |
| A-10 | `sherlockd`: agent loop, MCP client, model provider interface (ADR 0015) | Done |
| A-10b | The model provider drives the real Claude Code with the user's subscription (ADR 0016) | Done |
| A-11a to A-11d | Consent broker: three levels (read, act, destructive), window drawn by the compositor, append-only journal, end to end (ADR 0031) | Done |
| A-12 | MCP server: windows, through a private socket of the compositor | Done |
| A-13 | MCP server: files, limited to the allowed folders | Done |
| A-14 | MCP server: containers, on the Docker API; the "restart front-next" scenario | Done |
| A-15 | MCP server: packages (read, plan, apply through polkit) (ADR 0038) | Done |
| A-15p | The packages server on pacman, the system updated whole by sherlockos-update; the updates watcher on its state (ADR 0057, proposed) | Done |
| A-16 | MCP server: services and system logs | Done |
| A-17 | MCP server: settings, network, sound | Done |
| A-18 | MCP server: games, and the compositor's activation token (ADR 0044) | Done |
| A-19a to A-19e2 | "Ask Sherlock" panel in the launcher: the conversation, the plan and the state of its steps, the journal | Done |
| A-20a to A-20g | Security review: a corpus of hidden instructions, the consent window's arguments, consent fatigue, sessions in the journal | Done |
| A-21 | One plan, one consent: the whole plan shown once, each destructive step held on its own (ADR 0031 amended) | Done |
| A-22a to A-22c | Useful alerts only: full disk, failed unit, worn battery, updates waiting; set in Control Room's Sherlock page | Done |
| A-23 | Local memory: a file of the user's, a fact kept with a consent on its exact sentence (ADR 0041) | Done |
| A-24a, A-24b | Sherlock's single state, published by `sherlockd`; his head in the bar shows it | Done (#491, #492) |
| A-24 | The mascot's other presences: animated in the panel, a small companion on screen, each with its switch in Control Room | Done (A-24c to A-24e; #593, #669) |
| A-25 | Real trials on the laptop: Claude Code, Docker (front-next), pacman, games, the showcase scenarios | Planned (the companion off by default until then, #647) |
| A-27 | MCP server: notifications, the recent ones read and one sent as Sherlock, each with a consent (ADR 0054, proposed) | Done (#667) |
| A-29 | MCP server: sandboxes, throwaway, under bubblewrap: sealed by default, a folder or the network only with a consent, each command of an open one asked (ADR 0061, accepted) | Done |
| A-26 | Sherlock searches the clipboard history, with a consent each time (ADR 0053, proposed) | Done |
| A-23b, A-23c | Control Room's page to see, change and erase Sherlock's memory, on the Sherlock page; a change made on the file as it is, a fact kept meanwhile left | Done |
| A-28 | Sherlock's application: conversations kept and searched, attached files, projects, the hand-over from the launcher (ADR 0058, accepted) | Done (A-28a to A-28f, #704 to #733) |
| P-03 | The Sherlock panel measured: his words as they are written, his frames spared at rest | Done (#718) |

## J5 and J6: our own base

The base is Arch Linux (ADR 0040; kernels, NVIDIA modules and boot in ADR 0042, network in
ADR 0043): Arch's packages as they are, read from the Arch Linux Archive at a pinned date; our
programs in our own signed pacman repository `[sherlockos]`, listed before Arch's; the image
built with archiso and started in the QEMU bench of Q-04. It amends ADR 0002 (no more
rebuilding the system from source) and ADR 0013 (the editor and the browser are Arch
packages). The lots below follow that decision.

J5 is nearly done: the image and the disk build in CI and boot in the bench; the signed
repository, the update service, the desktop's packages and the upgrade test are in `main`;
multilib and Docker are in review, held for the base and its modules (S-30, ADR 0060).

| ID | Item | State |
| --- | --- | --- |
| S-10 | Base system: reduced to the package list of the image profile (Arch's `base`, `linux`) | Paused (taken by S-15) |
| S-11, S-11a, S-11b | Kernels: Arch's `linux` and `linux-lts` as the fallback; the disk of an installed system with GRUB, btrfs and snapper, booted with each kernel (ADR 0042) | Done |
| S-11c, S-11d | `/` from the default btrfs subvolume so that a snapper rollback boots; the disk image and the download retries fixed | Done (#525, #551) |
| S-12 | Our pacman repository: recipes of our programs, built in CI in an `archlinux` container | Done |
| S-12b, S-12c | `sherlockos-keyring` and ADR 0045: the signed repository published as a GitHub release, behind a signed index | Done (#502, #505) |
| S-37 | Only what changed is published: a package that installs what the published one does keeps its version and signature | Done (#746) |
| S-39 | `broadcom-wl` reproducible: the kernel set's modules built at the set's date, so that the publication keeps them | In review (#758) |
| S-13 | NetworkManager (ADR 0043), the account, wheel administrators, French and AZERTY by default | Done |
| S-14 | `sherlockos-desktop`: the graphics stack, PipeWire, the portals and the fonts | Done (#517) |
| S-15 | Image factory with archiso: minimal install key, built in CI and booted in the bench | Done |
| S-16 | Multilib: Arch's `[multilib]` repository, on the key and on installed systems (migration `0010-multilib`), no 32-bit package installed until Steam (J-12) | In review |
| S-17a, S-17b | Our desktop in packages: greeter and mascot packaged, greetd set up, `/usr/lib/sherlockos`; the key and the disk boot to our login screen | Done (#519, #520) |
| S-18 | Docker Engine, Compose and Buildx started with the system, cgroups v2, the administrators in the group `docker` | In review (#682), held for the modules (ADR 0060) |
| S-19a to S-19d | Automatic updates: `sherlockos-update` follows the signed index, installs at the time set with snapshots before and after, its service and notifications, the weekly move of the Arch archive date | Done (#509, #510, #511, #521) |
| S-25c to S-25j | Updates without installing again: the installed system follows `[sherlockos]`, migrations of what no package owns, the upgrade test from the last preview, GRUB written again, Flatpak, `.pacnew` files, firmware told (ADR 0052, proposed) | Done (#636 to #644) |
| S-26 | The everyday programs with the desktop: a browser, a terminal, Flatpak and printing | Done (#648) |
| S-22 | Laptop: the lid and the power button through logind, a sleep and wake-up checked in the CI; what the reference laptop is to try (`docs/laptop.md`) | Done (#685) |
| S-23a | Generic hardware: microcode, firmware, sound, Bluetooth, power profiles, fwupd; `asusctl` and `supergfxctl` on ASUS machines | Done (#552) |
| S-23b | The machine's drivers (NVIDIA's modules, ASUS's tools) installed by the installer from the key; proposed in the session to a system installed without them | Done (#681) |
| S-35 | `sherlockos-hardware report` (the machine, its devices and drivers, the firmware not found, nothing personal) and a notification of the devices without a driver, which saves the report | Done (#728) |
| S-24 | `sherlockos-release`: `os-release` (« SherlockOS », `ID_LIKE=arch`) and the logo, kept over Arch's by a pacman hook; the releases of versions (betas, release candidates) with the ISO of a green `main` | Done (#637) |
| S-27 | Each release opens with its presentation, the pull requests folded below | Done (#654) |
| S-25 | Version numbers YEAR.MAJOR.MINOR (ADR 0046): `VERSION` 2027.0.0, `os-release` « 2027.0.0 (Lisbon) » | Done |
| S-32 | Wider hardware: NVIDIA cards before Turing left on nouveau with its firmware, Broadcom's `wl` built in the kernel set for the cards only it runs, Marvell's Wi-Fi firmware; TI and Awinic amplifiers, AIC8800 keys | Done (#707) |
| S-33 | The NVIDIA modules' version follows both kernels | Done (#709) |
| S-34, S-36 | The installer explains Intel's RAID mode (RST, VMD) when it hides the NVMe disk: AHCI in the BIOS, and how to keep Windows starting; the installation tested on NVMe, SATA and USB disks and with virtio-gpu | Done (#743) |
| D-25k | Hardening: `kernel.yama.ptrace_scope=1`, in `/usr/lib/sysctl.d` with `sherlockos-compositor` | Done |

## J7 and J8: NVIDIA, Steam and game mode

| ID | Item | State |
| --- | --- | --- |
| J-10 | NVIDIA modules without DKMS: `nvidia-open` and `nvidia-open-lts` built by our CI for both kernels, published in `[sherlockos]` with their kernel only after the boot test, kernels, modules and `nvidia-utils` locked together (ADR 0042) | Done (#508) |
| J-11 | Compositor on NVIDIA: explicit sync, variable refresh rate, switching between cards | Planned |
| J-12 | Steam: package, gamepad rules, user namespaces | Planned |
| J-13 | Proton: test matrix, shader cache | Planned |
| J-14 | Games app, library: Steam files, covers, launch, gamepad navigation | Planned |
| J-15 | Games app, catalog: Steam store read-only, purchase sent to Steam | Planned |
| J-16 | Game mode session: fullscreen, notifications off, containers paused, frame limiter; voice chat overlay | Planned |
| J-17 | NVIDIA profile: driver settings, power, Proton options, measured before and after | Planned |
| J-18 | Power: the NVIDIA card sleeps outside games | Planned |
| J-19 | sched_ext: game mode switches `scx_lavd` on and off when it ends; Arch's `scx-scheds` in the image (ADR 0042) | Done (#522) |

## J9: Lab

| ID | Item | State |
| --- | --- | --- |
| L-10 | Lab app: shell and navigation | Planned |
| L-11 | Containers: list, start, stop, logs | Planned |
| L-12 | Sandboxes: create, freeze, throw away, network cut | Planned |
| L-13 | Tools: Rust, Java, Node and Python, a version per project | Planned |
| L-14 | Project templates | Planned |
| L-15 | Inquiry, the terminal: segmented prompt, command blocks, project recipes, Sherlock's help on errors | Planned |

## J10 and J11: the first public beta (`2027.0.x`), boot and installer

| ID | Item | State |
| --- | --- | --- |
| - | Dual-boot install, updates, hardware tests | In progress (beta 1) |
| S-19 | Boot menu theme: SherlockOS's GRUB theme at two scales, the other systems, the firmware's settings, the menu hidden after a good boot | Done (#561) |
| S-31b | GRUB's theme on machines without a serial port | Done (#714) |
| S-20 | Boot splash: SherlockOS's on two-step, the maker's logo kept, from the boot to the login screen and at shutdown | Done (#563) |
| S-21 | Installer: the engine and its automated install, tested in the CI (S-21a, S-21b); the window, beside Windows, LUKS2, Wi-Fi, keyboard, English first (S-21c to S-21m, S-21s, S-21x) | Done |
| S-28, S-29 | The install key opens the installer without a login; the encrypted volume closed whatever held it | Done (#679, #684) |
| S-31 | The installed initramfs holds the machine's drivers, the rescue kernel's every one | Done (#711) |
| S-31c | No serial console on installed systems | Done (#747) |
| S-31d | linux's initramfs is systemd's, the disk's question in the splash; GRUB in the system's language | In review (#752) |
| S-38 | The presentation of beta 2 | In review (#755) |
| S-21n to S-21v | One install key per release, from the network, in one file: the installer alone in kiosk mode, GRUB in SherlockOS's theme, a key under 2 GiB (ADR 0055) | In review (#744) |
| - | Secure Boot with the machine's own keys (`sbctl`), the encrypted disk unlocked by the TPM2 | Planned (beta 2) |
| S-30 | A base and modules (Office, Gaming, Development, Creation), chosen at the installation and changed in Control Room (ADR 0060) | ADR in `main` (#712); the lots planned |

## Beyond the first beta

- **Local AI.** Sherlock running on the machine, on the NPU or the GPU: offline and private.
  Today's NPUs are not there yet, so Sherlock uses the cloud meanwhile; the model provider
  stays an interface so that a local one can be added without a rewrite. A "local AI" module
  will detect the NPU, pick a model for the memory, switch between local and cloud, with a
  setting in Control Room.
- **Other model providers**, after checking their terms.
- **Postponed**: fine game tuning on AMD and Intel cards, HDR, ARM, buying games
  in our interface, games with kernel anti-cheat, a home-made browser and code editor (existing
  ones are packaged).
