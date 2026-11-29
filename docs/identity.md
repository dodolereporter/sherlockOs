# Visual identity

A dark night-blue theme, drawn from the colors of Sherlock: the blue of his cap, the green of his
scarf, the cream of his body. The values below come from the design boards (`docs/design/`).
They live in the library `desktop/sherlock-ui`, and no component writes a color of its own.

## Colors

| Role | Value | Use |
| --- | --- | --- |
| Desktop background | `#0E1A2E` | Wallpaper, with large discs `#132A49`, `#16314F` and `#1B3F63` |
| System screens background | `#0A1424` | Login, boot, installer |
| Darkest background | `#0B1220` | Terminal, code areas. Also the text on the green |
| Window | `#0F1828` | Body of opaque windows |
| Title bar | `#131E32` | Top of windows |
| Side panel | `#111B2E` | Navigation on the left, preview on the right |
| Card | `#152238` | Cards in a window. `#101B2E` for the blocks of the terminal |
| Glass | `rgba(16,26,44,0.82)` | Floating panels, with a 24 px blur and a border `rgba(255,255,255,0.10)` |
| Menu glass | `rgba(22,34,56,0.96)` | Menus and submenus, 28 px blur |
| Dock glass | `rgba(244,235,227,0.17)` | Dock, 30 px blur, border `rgba(255,255,255,0.26)` |
| Main text | `#EEF2F7` | Titles and content |
| Secondary text | `#C5CEDB` | Descriptions, values |
| Tertiary text | `#A9B4C6` | Labels, shortcuts. `#8492A8` for line numbers |
| Green, accent | `#85C595` | Main action, active state, success |
| Blues | `#2B5F86`, `#326D93`, `#5BA3D0`, `#8FC1E8` | Icons, folders, selection, code keywords |
| Cream | `#F4EBE3` | Everything that comes from Sherlock or the consent system: bubbles, the consent window, the active choice. Text on it `#14233B` |
| Amber | `#F0C48A` | Waiting for a consent, warning |
| Salmon | `#F6B5A6` | Error, destructive action |

The selected row of a list or a menu takes `rgba(91,163,208,0.26)`. The active entry of a
navigation takes `rgba(133,197,149,0.16)`. The light theme is described in
`docs/design/THEME-CLAIR.md` and `docs/sherlock-ui.md`.

## Typography

| Use | Font | Size |
| --- | --- | --- |
| Interface | Inter | 13 px, 14 to 15 px on the system screens |
| Titles | Space Grotesk, weight 600 | From 17 to 44 px |
| Code and terminal | JetBrains Mono | 12 to 12.5 px, line height 20 px |
| Section labels | Inter, weight 600, capitals, letter spacing 0.06 em | 11 to 11.5 px |

## Dimensions

| Element | Value |
| --- | --- |
| Reference screen | 1440 by 900 |
| Top bar | 36 px high, margins of 12 px on the sides and 10 px at the top, radius 12 |
| Window | Radius 16, title bar of 40 px, border of 1 px `rgba(255,255,255,0.10)`, shadow `0 28px 70px rgba(3,8,18,0.55)` |
| Window buttons | Minimize, maximize, close: three buttons of 28 by 24 in a pill, right of the title |
| Floating panel | Radius 20 |
| Menu | Radius 12, inner margin 6, entries of 30 px with radius 7, shortcut aligned right, submenu opened on the right |
| Button | Height of 28 to 36 px, radius of 8 to 10. Main in green, secondary with a border `rgba(255,255,255,0.18)` |
| Switch | 44 by 26, green when on |
| Dock | Bar of 76 px, radius 22, icons of 52 px with a radius of 27 %, 8 px between them |
| Dock magnification | Factor 1.7 at most, bell curve over 1.2 icons, 150 ms transition with a slight overshoot |

Corners are continuous (superellipses), from one token: see "Continuous corners" in
`docs/sherlock-ui.md`.

## Rules

- No emoji. Icons are line icons, stroke 1.6 to 1.7 on a 24 grid, round caps.
- No logo nor graphic element of another brand: no redrawn Steam, Docker or NVIDIA logo, no copy
  of macOS.
- No decorative gradient. Depth comes from blur, shadows and flat colors.
- Animations use springs. A hover lasts 110 to 150 ms. Nothing blinks.
- A contrast of at least 4.5 to 1 on every text. Everything works from the keyboard. An icon on
  its own always has a label for screen readers.
- Interface texts are in French, addressing the user as "tu", short. Sherlock proposes, then
  asks: « Le conteneur front-next est arrêté. Je le relance ? »

## The design boards

The sixteen boards are in `docs/design/planches/`. They are HTML files with inline styles: the
exact colors, sizes and spacings are read there. For the appearance, the board is the
reference; for the behavior, the documentation of each component is.

| File | Screen | What it shows |
| --- | --- | --- |
| `Main.dc.html` | Desktop | Top bar, code editor, Containers window, Sherlock's panel, dock |
| `Dock.dc.html` | Dock | The nine icons, magnification on hover, the label, the dots of open applications |
| `Sherlock.dc.html` | Sherlock, the agent | The request, the plan in steps with the MCP servers, the consent window, the log |
| `Labo.dc.html` | Lab | Sandboxes, installed tools, project templates |
| `docs/design/planches/Fichiers.dc.html` | Files | List with git state, preview, right-click menu and its submenu |
| `Terminal.dc.html` | Terminal | Tabs, segmented prompt, command blocks, Sherlock's help, the project's recipes |
| `Reglages.dc.html` | Settings | Navigation, and the Game and graphics card page |
| `Menus.dc.html` | Menus | Sherlock menu, Window menu and submenu, right click on the desktop, right click in the dock |
| `Panneaux.dc.html` | Panels | Launcher, notification center, quick settings |
| `docs/design/planches/Connexion.dc.html` | Login | Sherlock in the middle, Desktop or Game mode, password |
| `Jeu.dc.html` | Game mode | Resume the last game, in-game settings, library |
| `MenuBoot.dc.html` | GRUB menu | The six boot entries and the countdown |
| `Demarrage.dc.html` | Boot screen | Sherlock and the progress bar |
| `InstalleurDisque.dc.html` | Installer, step 2 | Choice of the disk mode |
| `InstalleurProfil.dc.html` | Installer, step 4 | Development, Game and NVIDIA driver profiles |
| `InstalleurInstallation.dc.html` | Installer, step 6 | Progress and task list |

The boards hold sample data (container names, files, times): never hard-code them. A mention in
brackets, such as `[NOM DE L'OS]`, marks something that did not exist yet when the board was
drawn.

Some screens have no board: the battery indicator, steps 1, 3 and 5 of the installer, the lock
screen, the other pages of the settings. For a screen without a board, follow the rules of this
page and say so in the pull request.

## Sherlock, the mascot

Sherlock is a small light-beige character with big black eyes, wearing a blue detective cap with
flaps, and a green scarf in winter. He is everywhere: login, dock, panels, terminal, installer.

**The files.** The 3D model is in the public repository `dodolereporter/sherlock`. The file
`sherlock.glb` holds the model, a skeleton of 30 bones and 30 animations; `animations.json`
describes them. Ten seasonal variants exist in `saisons/`. These files are produced by Blender
scripts in their own repository: never change them here.

**The animations.**

- **Looping states**: `repos`, `reflechit`, `enquete`, `parle`, `inquiet`, `dort`, `souleve`.
<!-- check-language: allow-next-line -->
- **Ins and outs**: `<state>_entree` and `<state>_sortie` for each state; for `souleve`, the way out is `atterrit`.
- **Reactions**: `salut`, `reussite`, `alerte`, `desole`, `idee`, `ploc`.
<!-- check-language: allow-next-line -->
- **Variants**: `repos_variante_1`, `repos_variante_2`.
- **Face layers**: `cligne`, `yeux_fermes`, `bouche_parle`.

**How to play them**, as the model's repository says:

- From one state or reaction to another, a 0.25 s crossfade.
- Face layers play over the current action. Never crossfade to a layer alone, or the body falls
  back to its rest pose.
- `yeux_fermes` ends with the eyes closed: hold the last frame, then crossfade back.
- Start `repos` as soon as the model is loaded. Without a body action, every accessory shows at
  once.
- The bones `eye_L` and `eye_R` are animated by no clip: the code drives them to direct the gaze,
  towards the pointer for instance.
- Soft shadows are baked into the vertex colors: there is no lighting to tune.

**Which clip for which state of the agent.**

| State | Clip |
| --- | --- |
| At rest | `repos`, with its variants now and then and `cligne` over it |
| Preparing a plan | `reflechit` |
| Reading or searching | `enquete` |
| Answering | `parle`, with `bouche_parle` |
| Asking for a consent | `alerte` |
| Done | `reussite` |
| Error | `inquiet`, or `desole` if the error is his |
| Spontaneous suggestion | `idee` |
| Session opening | `salut` |
| Game mode, sleep | `dort` |
| Caught with the mouse | `souleve`, then `atterrit` |

The still pictures of the boards are cut from a sheet of the model's repository. In the OS, the
mascot is rendered in 3D from the `.glb` file (`docs/sherlock-3d.md`). The use of the name, the
logo and the mascot is described in `TRADEMARKS.md`.
