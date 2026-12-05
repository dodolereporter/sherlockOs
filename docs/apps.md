# Applications view

`desktop/apps` is the desktop's applications view, after the Apps of macOS Tahoe, which replaced
Launchpad: every installed application in a floating glass panel, centered on the screen, to
start one or to find it again. It is the « Applications » mode of the launcher (`docs/launcher.md`):
the same glass, the same search row, the blur of the desktop behind. A search field, chips of
categories, a row of the applications started lately, and a compact grid, or a list, that
scrolls. It is a separate program, resident: started with the session and kept in memory, its
surface shown and hidden at once (lot P-02, see Resident service), over the whole screen with
layer-shell (ADR 0005), written with iced 0.14 and `iced_exwlshell` 0.21.4 like the launcher,
whose reading of the applications, search, start, single instance and glass it reuses. The crate
is `apps`, the binary and the layer-shell namespace `sherlockos-apps`. Batch D-41a built the
view, D-41b its right-click menu, pinning to the dock, the dock's button and F4; lot UI-15 turns
the full-screen grid of pages, « too GNOME » for the author, into the panel of macOS Tahoe.
Its texts stay in French, from `sherlock-ui`.

![The view on a 1920 × 1080 screen](../desktop/apps/screenshots/apps-1920x1080.png)

![Many applications, with the icons of the SherlockOS theme](../desktop/apps/screenshots/apps-many.png)

These come from the headless rendering test (`tests/view.rs`), on the fixtures of
`desktop/apps/fixtures` and SherlockOS's icon theme (`assets/icons/sherlockos`), over the
desktop's background. The simulator draws at scale 2: a capture of 1920 × 1080 logical pixels
is the 3840 × 2160 screen at scale 2, pixel for pixel. The compositor's blur behind the glass is
not in them: the glass is dense (0.96) enough that it changes little.

| Screen | Dark | Light |
| --- | --- | --- |
| 1366 × 768, scale 1 | ![](../desktop/apps/screenshots/apps-1366x768.png) | ![](../desktop/apps/screenshots/apps-1366x768-light.png) |
| 1920 × 1080, scale 1, and 3840 × 2160, scale 2 | ![](../desktop/apps/screenshots/apps-1920x1080.png) | ![](../desktop/apps/screenshots/apps-1920x1080-light.png) |
| 2560 × 1600, scale 1.5 (1707 × 1067 logical) | ![](../desktop/apps/screenshots/apps-2560x1600.png) | ![](../desktop/apps/screenshots/apps-2560x1600-light.png) |
| A search, an arrow pressed (1920 × 1080) | ![](../desktop/apps/screenshots/apps-search.png) | ![](../desktop/apps/screenshots/apps-search-light.png) |
| The list, « Système » chosen, an arrow pressed (1366 × 768) | ![](../desktop/apps/screenshots/apps-list.png) | ![](../desktop/apps/screenshots/apps-list-light.png) |
| 800 × 600: six columns, the rest scrolls | ![](../desktop/apps/screenshots/apps-800x600.png) | |

## What it shows

No design board draws this view: it takes the launcher's panel (board `Panneaux.dc.html`), the
identity rules of `docs/identity.md` and the Apps of macOS Tahoe.

| Element | View |
| --- | --- |
| Panel | The launcher's glass: `launcher::panel` (`rgba(16,26,44,0.96)`, white at 0.96 in the light theme), its border, radius 20, padding 8; the shadow of floating panels (`Elevation::Panel`), which also asks the compositor for the blur behind it (ext-background-effect, D-37). Centered across the screen and down between the top and the dock |
| Search row | The launcher's: 52 high, green magnifier, query at 18, « Rechercher », the line under it. It has the keyboard from the start: the first letter typed searches |
| Grid and list toggle | At the end of the search row, the segmented control of Evidence's views (`icon_segmented`), « Grille » and « Liste » as tooltips |
| Chips | « Toutes », then each category that holds an application (see Categories): pills 28 high, the palette's chip, the accent green when chosen, with the hover and press fades, focus ring and pointing hand of every control. They wrap on as many rows as the panel's width asks |
| « Récentes » | In « Toutes », in the grid, without a search: a label, then one row of the applications started lately, then the label « Applications » over the grid |
| Grid | Cells of 112 by 108: an icon of 64, its name under it, centered and cut with « … » (`ellipsis`) past 96; up to 7 columns |
| List | The launcher's rows: 46 high, the icon at 30, the name in medium weight, the generic name (or the category) under it in secondary text |
| Hovered, pressed, selected cell or row | The palette's hover and press veils, the selection blue for the keyboard's; radius 14 for a cell, 10 for a row |
| Application without icon | Its initial on the launcher's blue tile, radius 27 % like the dock, as large as the theme's rounded squares, only when no theme has an icon for it (see Icons) |
| Nothing found | « Aucune application » in secondary text |
| Scrolling | The desktop's scroll area (`sherlock_ui::scroll`, lot UI-11): an overlay scroller, hidden at rest, shown while scrolling; a rubber band at the ends |
| Around the panel | The desktop, untouched; a click there closes the view and goes no further, as Spotlight does |

The texts are the palette's on the launcher's glass; `sherlock_ui::apps` tests that the names
read at 4.5 to 1 at least on it over a white or a black desktop, under the hover, the selection
and a chip, and that the chosen chip's text does on the green. Every color, size, duration and
text comes from `sherlock_ui::apps` and `sherlock_ui::launcher`.

### Backdrop, in software only

`backdrop.rs`. A surface drawn in software has no alpha (ADR 0018): around the panel, it would
show black. There, and only there (`surface::gpu_drawn`, learnt from the panel's shadow), the
wallpaper of the active theme, blurred and darkened, covers the screen behind the panel, as the
whole view did before UI-15 (lot P-02c). As the compositor picks it (`wallpaper.conf`), cut to
cover the screen, reduced to 480 wide (`BACKDROP_WIDTH`), blurred by a Gaussian of 12 of those
pixels (`BACKDROP_BLUR`) and darkened (`BACKDROP_DIM`, `BACKDROP_MAX_LUMINANCE`); computed once
per wallpaper and per screen, on the pool, and kept as a PNG in `$XDG_CACHE_HOME/sherlockos/`,
the six newest kept. A wallpaper read from the user is bounded as on the lock screen (a regular
file of 64 MiB at most, 16384 pixels on a side, 256 MiB to decode); anything unreadable leaves a
night blue veil, `rgba(6,12,24,0.70)`. On the GPU nothing of it is computed.

### Sizes

`apps::Layout::fit(width, height, dock_icon)` lays the panel out for the screen, in logical
pixels, so the scale only changes the sharpness. The panel keeps its sizes on every screen, as
the launcher's: only its number of columns and its height follow the screen. As many columns of
112 as fit within 16 of the screen's sides (`launcher::SCREEN_GUTTER`), from 1 to 7; as tall as
fits between 16 below the top and the dock's room plus 16 (`launcher::dock_room`, after the
icon size of `dock.conf`), 720 at most, and centered in that room.

| Screen (logical) | Columns | Panel | Top |
| --- | --- | --- | --- |
| 1366 × 768 | 7 | 814 × 652 | 16 |
| 1440 × 900 (reference) | 7 | 814 × 720 | 48 |
| 1536 × 864 (1920 × 1080 at 1.25) | 7 | 814 × 720 | 30 |
| 1707 × 1067 (2560 × 1600 at 1.5) | 7 | 814 × 720 | 131 |
| 1920 × 1080 (and 4K at 2) | 7 | 814 × 720 | 138 |
| 800 × 600 | 6 | 702 × 484 | 16 |
| 360 × 640 | 2 | 254 × 524 | 16 |

The test checks on eleven screens that the panel stays within the gutters, above the dock, 720
high at most, centered in its room.

## Architecture

| Module | Role |
| --- | --- |
| `main.rs` | The press handed to the service, renderer choice, logs, single instance, then `run` |
| `lib.rs` | Layer-shell surface, the applications of the session, startup |
| `catalog.rs` | The applications, sorted by name, their categories and icons, and the search |
| `categories.rs` | The categories of the view and their table of correspondence (UI-15) |
| `recents.rs` | The applications started lately, in their file (UI-15) |
| `reveal.rs` | Where the scroll area goes for the selected cell to show (UI-15) |
| `app.rs` | State (`View`), messages, keys, update, view |
| `icons.rs` | The icons drawn once at their size on the screen (lot P-02) |

**Reused from the launcher.** `launcher::apps::Apps` reads the desktop entries through
`mime-apps` and looks the icons up through `icon-theme`. This batch only opens it up:
`entries`, `start` (the command of an entry) and `icon` are public, and `with_icon_size` looks
the icons up larger than the launcher's 30. The search is `launcher::search::Haystack`, the
start `launcher::launch::spawn`, the single instance `launcher::instance::claim_named` (the
lock file now takes a name).

### Surface

Anchored to the four edges with a size of 0 (`LayerSize::FILL`): the compositor gives it the
whole screen. Layer `Overlay`, above the windows, the bar and the dock, exclusive zone -1. The
keyboard is `Exclusive`; the field takes the focus as the surface maps. iced_exwlshell reports
no size for a new surface: the view asks for it (`window::size`) as the surface maps, and
follows `window::Event::Resized` then. A resident view knows the screen before: the logical size
and scale of the screen its surfaces land on (`ExWlSettings::shell_broadcast`); without either,
the reference screen is assumed.

### Applications

The launcher's: every desktop entry of `$XDG_DATA_HOME/applications` then `$XDG_DATA_DIRS`,
subfolders included (`kde/org.kde.konsole.desktop`, id `kde-org.kde.konsole`), the first one of
an id hiding the others, even `Hidden` (how a user removes a system application); `NoDisplay`
entries and those whose `TryExec` is missing are left out, and `Terminal=true` ones without a
terminal. Names in the locale of `LC_ALL`, `LC_MESSAGES` or `LANG`. They are sorted by name,
case and accents ignored, then by desktop id: the order never depends on the files'.

**Games and launchers are not listed** (ADR 0062, lot J-22). The view reads its applications
through `launcher::apps::Apps`, which drops every entry that `mime_apps::games::is_game_related`
names: `Game` or a `*Game` category (`ActionGame`, `BoardGame`…), the launchers by id (`steam`,
`com.valvesoftware.Steam`, `lutris`, `net.lutris.Lutris`, `heroic`,
`com.heroicgameslauncher.hgl`), and an entry whose `Exec` has a launcher's URL
(`steam://rungameid/`, `lutris:rungame/`, `heroic://launch`). They belong to the game mode, which
the launcher and the bar's Sherlock menu offer. As the view then never holds a game, it has no
« Jeux » chip. The dock's file keeps a pinned game in its list, unseen.

### Search

The field is active from the start: the first letter typed already filters. The launcher's
fuzzy search (`docs/launcher.md`, Search): name, generic name, keywords and the synonyms
dictionary (« navigateur », « explorateur », « console », « boutique »…, lot D-73), accents and case
ignored, best score first, then by name, within the chosen category. A search hides the recent
ones, goes back to the top and selects its first result. A click on a chip, on the toggle or
on the panel gives the keyboard back to the field: typing always searches.

### Keyboard and pointer

| Input | Effect |
| --- | --- |
| Letters | Typed in the field, the applications filtered |
| Left, Right | Previous, next application, from a line to the next, the recent ones first |
| Up, Down | The line above, below, in the same column, or the last one of a shorter line; in the list, the previous and next row. The first arrow selects the first application |
| Tab, Shift+Tab | The next chip, the previous one, round |
| Enter | Starts the selected application, or the first result of a search |
| Escape | Closes the menu; empties the search; then closes |
| Click on an application | Starts it |
| Click on a chip, on « Grille » or « Liste » | Shows that category, that presentation, from the top |
| Click beside the panel | Closes, as Spotlight does |
| Wheel, touchpad | Scroll the applications; a rubber band at the ends (`sherlock_ui::scroll`) |

An arrow brings the selected application into view: an operation finds the scroll area and the
selected cell in the laid out view (`reveal.rs`, as Control Room brings a setting into view) and
scrolls just enough for it to show whole, 8 clear of the edge. The presentation chosen stays for
the next openings of the service; the category goes back to « Toutes ».

The keys are read with `event::listen_with`, whatever the field did with them. A held Enter
starts nothing more, and nothing starts twice: once an application started, the view only
fades out.

### Starting an application

As in the launcher: its `Exec` expanded by `mime-apps`, no shell, the environment without the
renderer choice (ADR 0018), its own process group, its own systemd scope with its output in
the user's journal (`docs/app-logs.md`, lot D-53), its `Path`, and the
activation token of the click (`XDG_ACTIVATION_TOKEN`, `DESKTOP_STARTUP_ID`, lot Q-52; see
`docs/launcher.md`). Then the view fades out and the program ends. A failed start is logged.
The application goes first among the recent ones (`recents::record`, on the pool).

### Menu of an application

A right click on an application opens its menu at the pointer, kept 8 away from the screen
edges, in the menu glass of the theme (`component::floating_menu`, 240 wide). The cell stays
lit under it.

| Entry | Effect |
| --- | --- |
| « Garder dans le Dock » | Pins the application at the end of the dock's list; the view stays open |
| « Retirer du Dock » | Instead of the first one when it is pinned |
| « Lancer avec la carte graphique dédiée » | Starts the application through `sherlockos-gpu-run` (`docs/hardware.md`), then the view fades out. Only on a machine with a dedicated graphics card (`sherlock_ui::gpu::dedicated`, read from `/sys/class/drm`); an entry with `PrefersNonDefaultGPU=true` always starts that way (`Apps::start`) |
| « Afficher dans Evidence » | Opens Evidence on the folder of its desktop file, then the view fades out; disabled when Evidence is not installed |

Pinning goes through `dock::pins`: the dock's file (`$XDG_CONFIG_HOME/dock/dock.conf`) gets the
list the dock shows, its defaults included when the file has none, plus or minus the
application; the dock reads it again at once. A click beside the menu, or Escape, closes it and
nothing else.

![The menu of an application](../desktop/apps/screenshots/apps-menu.png)
![The same in the light theme](../desktop/apps/screenshots/apps-menu-light.png)

**Dragging an icon to the dock: not done.** The view and the dock are two surfaces of two
programs, and the view covers the dock (layer `Overlay`). An icon drawn by the view cannot leave
its surface, and handing it to the dock would take a Wayland drag and drop
(`wl_data_device.start_drag`), which neither iced 0.14 nor `iced_exwlshell` 0.21 can start. The
pointer could be followed past the view's edge (the surface keeps it while the button is held),
but the dock is under the view: there is nothing to drop on. « Garder dans le Dock » does it.

### Opening it

| From | How |
| --- | --- |
| The dock | The « Applications » button, first on the left (`docs/dock.md`) |
| The keyboard | F4 alone, caught by the compositor (`docs/compositor.md`) |
| A terminal | `sherlockos-apps` |

Four fingers pinching in on the touchpad open the view, spreading out close it, as Launchpad
(lot D-41c): the compositor starts `sherlockos-apps --show` or `--hide`, which hand `show` or
`hide` to the service (`show` leaves an open view as it is; `--hide` starts nothing when no
service runs). The pinch acts once, as soon as the fingers pass 0.75 or 1.33 of their spread; the
view does not follow the fingers yet.

### Resident service

As the launcher (`docs/launcher.md`, Resident service), and for the same reason: the session
starts `sherlockos-apps --resident` and starts it again if it stops. The service listens on
`$XDG_RUNTIME_DIR/sherlockos-apps.sock`, draws its one-pixel surface once to ready the renderer,
and opens its surface at each `toggle`. Once the view faded out, the surface is parked rather
than removed: one transparent pixel in a corner, on the background layer, without the keyboard,
its text field let go (its caret would blink, and draw the surface again). Its renderer keeps
what it drew: the icons uploaded, the glyphs, the shaped names, the layout. Shown again, it is
anchored back to the four edges, on the `Overlay` layer, with the keyboard: its first frame comes
about 10 ms after the press, where a new surface took 75 ms. A surface drawn in software has no
alpha (ADR 0018): there it is removed, not parked, as the pixel would show black. Each opening starts
afresh: the search empty, « Toutes », the top, nothing selected, no menu, the recent ones read
again from their file; the applications are read
again on a thread of the pool (the first opening uses those read at start). The view hides the
launcher as it opens, and the launcher hides the view. F4, the dock's button and a terminal still
start `sherlockos-apps`, which hands the press to the service and stops.

### Icons

iced's SVG widget rasterizes an icon at the size it is drawn, and forgets what a frame did not
draw. The view's icons were therefore rasterized again at every frame of the opening (their scale
moves from 1.1 to 1), and a whole page of them each time a page came back on screen. Now each icon
is drawn once into pixels (`icons.rs`, with resvg, the renderer iced uses), at the grid's icon size
in the screen's pixels (its logical size times the surface's scale, `window::scale_factor`), on
four threads of the pool, and shown with iced's image widget: the GPU only scales that picture.
They are drawn again only when that size changes (another screen, another scale) or for the
applications installed meanwhile; until an icon is drawn, the SVG widget shows it.

### One view at a time, without the service

`$XDG_RUNTIME_DIR/sherlockos-apps.lock`, the launcher's mechanism (`docs/launcher.md`, One
launcher at a time): started again while open, the program closes the open view. The view
started by a key or a button toggles.

## Dragging an application to the dock (D-41d)

A press on a tile that moves past `dock::DRAG_THRESHOLD` drags the application out, as from
Launchpad: the tile under the pointer is followed (`Hover`), the press and its place too. The
view hands the desktop id to its Wayland thread (`dock::dnd`, on the surface's connection, as
Evidence does in E-03), which starts the drag with the icon drawn under the pointer (the icon
file rasterized there, off the interface thread), and empties the surface's input region so that
the pointer reaches the dock under it; the view fades out at once. Its surface stays until the
drag ends (dropped or not), then goes as usual, and takes the pointer again at its next
opening. Without Wayland (the tests), nothing starts and a click still starts the tile. The dock
side is in `docs/dock.md`.

## Categories, recent applications, icons (UI-15)

Lot UI-15 turns the view into the Apps of macOS Tahoe. Batch UI-15a reads what the panel shows;
UI-15b draws it.

**Categories** (`categories.rs`). Each application belongs to one category of the view,
read from the freedesktop `Categories` of its desktop entry by a table of correspondence
(`RULES`): the rules are tried in this order and the first one that names a category of the entry
wins, so that an audio editor (`AudioVideo;AudioVideoEditing`) is a creation tool. Names are compared exactly, as the
specification writes them; `X-…`, `Qt` or `GTK` are ignored.

| Chip | Freedesktop categories |
| --- | --- |
| « Développement » | `Development`, `IDE`, `Debugger`, `RevisionControl`, `Building`, `GUIDesigner`, `Profiling`, `Translation`, `WebDevelopment` |
| « Création » | `Graphics` and its kinds, `Photography`, `Publishing`, `Art`, `AudioVideoEditing`, `Midi`, `Mixer`, `Sequencer` |
| « Productivité » | `Office`, `WordProcessor`, `Spreadsheet`, `Presentation`, `Calendar`, `ContactManagement`, `Database`, `Dictionary`, `Chart`, `Finance`, `FlowChart`, `PDA`, `ProjectManagement` |
| « Internet » | `Network`, `WebBrowser`, `Email`, `Chat`, `InstantMessaging`, `IRCClient`, `Feed`, `FileTransfer`, `News`, `P2P`, `RemoteAccess`, `Telephony`, `VideoConference` |
| « Multimédia » | `AudioVideo`, `Audio`, `Video`, `Player`, `Recorder`, `Music`, `TV`, `DiscBurning` |
| « Système » | `System`, `Settings`, `DesktopSettings`, `HardwareSettings`, `Monitor`, `PackageManager`, `Security`, `Filesystem`, `TerminalEmulator` |
| « Utilitaires » | `Utility`, `Accessibility`, `Calculator`, `Clock`, `TextEditor`, `TextTools`, `Archiving`, `Compression`, `FileTools`, `FileManager` |
| « Autres » | Anything else (`Education`, `Science`…), and the entries without `Categories` |

« Toutes » comes first; only the categories that hold an application have a chip
(`Catalog::categories`). The search filters within the chosen category (`Catalog::filter`).

**Recent applications** (`recents.rs`). Neither the launcher nor the dock kept a list of the
applications started lately: the view keeps one, the desktop ids most recent first, one per line,
in `$XDG_STATE_HOME/sherlockos/recent-applications` (`~/.local/state/…`). Each start from the
view puts its application first, once; 16 are kept (`KEPT`). The file is written beside, then
renamed over the list. Read back, it is bounded: 16 KiB at most, only lines that read as desktop
ids (no `/`, no leading dot, no control character, 255 bytes at most), no repeat.

**Icons** (`Catalog::icon`). The SherlockOS theme only draws our own applications (`docs/icon-theme.md`):
Firefox, Kitty or a calculator take their icon from the themes after it: hicolor, where they
install it, then the user's theme (lot E-20). An application whose entry names no icon, or one no theme has, was shown as its
initial. Now it is looked up, in the session's themes, SherlockOS's first: by its desktop id
(`firefox`, then `konsole` for `org.kde.konsole`), then by the generic names of its precise
categories (`terminal` and `utilities-terminal` for a `TerminalEmulator`, `web-browser`,
`accessories-text-editor`, `accessories-calculator`, `system-file-manager`, `internet-mail`), in
the themes' `Applications` folders, then by its category's (`applications-games`…), in their
`Categories` folders. Its initial shows only when no theme has any of them. Each tile looks its
icon up once, off the interface's thread. In the captures, Kitty and Konsole, whose fixtures name
no icon, show the theme's `terminal` through their `TerminalEmulator`; Firefox, the calculator,
the editor, the package manager and `top` keep their initial, since the SherlockOS theme has none
of their names yet and the test reads no other theme. The initial's tile takes the room of an
icon's rounded square on its canvas, 824 of 1024 (`apps::ICON_BODY`, the grid of lot UI-13b), so
that it looks the same size beside the theme's icons.

## Languages (I-03)

The view speaks the session's language (ADR 0047): `main` calls `sherlock_ui::i18n::init()`, and
its texts, chips of the categories included, are `desktop/sherlock-ui/locales/{fr,en}/apps.ftl`
(`apps-…` keys). `the_view_speaks_english_when_the_session_does` captures the grid and the list
in English, in both themes (`apps-en-*`).

## Animations

After macOS. Everything is computed from the time, from the springs of `sherlock_ui::motion`.

| Moment | What moves | Token |
| --- | --- | --- |
| Opening | The glass comes from a scale of 0.94 to 1 around its center, fading in, on the spring of the shell's panels, a little past its size and back | `apps::OPEN_SCALE`, `OPEN_SPRING` (`motion::OPEN_SPRING`) |
| Closing (Escape, a click beside, the dock's button, F4, a start) | The reverse, towards 0.94, fading out | Same |
| « Réduire les animations » (Control Room, `appearance-config`) | Nothing moves: the glass is there, and gone, at once | `motion::reduced` |
| Scrolling | The scroller fades in and out; the rubber band at the ends | `sherlock_ui::scroll` |
| Hover, press | The veils of the cells, the chips and the toggle fade | `metrics::HOVER_MS` |

The board of the opening (`the_opening_board`, ignored, slow) draws six frames of it and the
view open, dark and light, at 1920 × 1080 and 1366 × 768.

**Nothing at rest.** Frames are asked for (`window::frames`) only while the view opens or
closes; typing, an arrow, a chip or a resize draw once, and the scroll area asks for its own.
Tested (`nothing_is_drawn_at_rest`).

## Performance

Lot P-02, after the author found the view « laggy », on the grid of pages before UI-15: not
measured again since. Measured as for the launcher
(`docs/launcher.md`, Performance): reference laptop, RADV on the AMD chip, release builds, a
headless KWin at 1920 × 1080 in `bwrap` with the AMD render node only, the author's 203
applications (189 shown) and his `kora` icon theme, frames read from `WAYLAND_DEBUG`.

| From the press to the first frame | Before: a new program | After: the resident service |
| --- | --- | --- |
| First press | 1,629 ms (the very first run) | 78 to 90 ms (the surface created) |
| Next presses | 222 to 632 ms, median 329 ms (5 runs) | 10 to 27 ms, median 13 ms (7 runs, the surface parked) |

The first frame is drawn transparent, at the start of the opening: the view shows from the next
one, 17 ms later.

The animations, from the `pages` example (`cargo run --release -p apps --example pages`: opens
the view, turned two pages forward and two back before UI-15, goes to the next chips and back
since; closes it, opens it again, by itself, and counts
the SVG pictures iced rasterizes, from iced_wgpu's own log). « Before » is the same program with
the icons drawn by the SVG widget (`PAGES_SVG=1`), as before this lot.

| Step | SVG rasterized, before → after | CPU time of the process, before → after |
| --- | --- | --- |
| Opening (from the start of the program) | 179 → 10 | 440 → 430 ms |
| First page turn | 65 → 0 | 100 → 70 ms |
| Second page turn | 33 → 0 | 70 → 60 ms |
| Turning back, twice | 0 → 0 | 70 + 50 → 80 + 50 ms |
| Closing | 318 → 12 | 170 → 60 ms |

The few left are the search field's magnifier, an SVG scaled with the view. Every animation kept
60 frames per second in both: 17 to 28 frames each, intervals of 16.4 to 16.8 ms (median), 17.2 to
19.4 ms (95th percentile); the longest, 33.6 ms, was at the opening with the SVG widget. In this
headless compositor the frames held before too: what the author saw comes from what this
measure leaves out, starting a program at each press above all (the first frame 222 to 632 ms
later, 1.6 s the first time) and the rasterizing it repeated at every opening and closing.

Drawing the 189 icons at 96 pixels takes 23 to 42 ms on four threads, once, as the service
starts; looking them up in the icon theme, 31 to 38 ms. The service, hidden: no frame and no CPU
time in 5 s, 90 MiB resident, 67 MiB proportional (the icons drawn: 189 × 96 × 96 × 4 bytes,
7 MiB, 28 MiB on a screen at scale 2).

## Tests

| Test | What it checks |
| --- | --- |
| `every_application_once_by_name_in_its_language` | Hidden, deleted, duplicate and masked entries, subfolders, French and English names, the terminal, the icons, the order |
| `the_search_filters_as_the_launcher_does` | Live filter, accents, generic name, scattered letters, nothing found, Escape |
| `the_keyboard_moves_on_the_lines_and_the_chips` | The recent ones still installed, arrows across lines and from the recent ones to the grid, a shorter last line, the list, Tab and Shift+Tab round the chips, a smaller screen |
| `enter_starts_the_first_result_once` | Enter, a second Enter and a click start nothing more |
| `a_click_starts_a_tile_and_a_click_beside_closes` | The pointer on three screens |
| `nothing_is_drawn_at_rest` | No frame at rest, frames while moving, the end after closing |
| `the_glass_springs_unless_motion_is_reduced` | The glass past its size and back, and at once with « Réduire les animations » |
| `the_view_renders_on_every_screen_in_both_themes` | The captures above, the recent ones, nothing found |
| `the_menu_pins_to_the_dock_and_shows_in_evidence` | The menu's entries, the file written, Escape, Evidence on the folder |
| `without_evidence_the_menu_cannot_show`, `a_right_click_opens_the_menu` | The disabled entry, the right click |
| `the_menu_renders_in_both_themes` | The menu's captures |
| `dock::pins::tests` | The list written, defaults included, other keys kept |
| `reveal::tests` | A cell below or above brought into view, one shown left alone, never past the ends |
| `sherlock_ui::apps::tests` | Contrasts on the glass over a white and a black desktop, the panel on eleven screens |
| `backdrop::tests` | The wallpaper cut to the screen, blurred, darkened enough, even a white one; computed once per wallpaper and screen, read from the cache, a new key for a new screen or wallpaper, a broken file leaving the veil |
| `the_opening_board` (ignored, slow) | The board of the opening: six frames and the view open, dark and light, 1920 × 1080 and 1366 × 768, in `target/tmp/apps-opening-board.png` |
| `a_resident_view_toggles_and_opens_afresh_on_all` | Hidden at first, shown and hidden by the service, the search empty and « Toutes » at each opening, nothing drawn while hidden, the launcher's opening hiding it |
| `the_icons_are_drawn_once_at_their_size_on_the_screen` | Every icon drawn at the grid's size in pixels of the screen (scale 1.5), none drawn twice |
| `icons::tests` | An SVG drawn in its proportions, centred, at its side in pixels |
| `categories::tests` | The table of correspondence: one category per entry, in the rules' order, exact names, the labels, the precise generic icons |
| `recents::tests` | The file in the state folder, a start put first once, 16 kept, a foreign file read with bounds |
| `the_icon_falls_back_to_the_id_then_to_generic_names` | Its desktop id, then a terminal's generic icon, then its category's, the initial only without any |
| `the_categories_come_from_the_entries` | The chips of the fixtures, a category with and without a search, the recent ones in their order |

## Running it

```sh
cargo run -p apps
cargo run -p apps -- --resident   # the service, hidden; `sherlockos-apps` then shows or hides it
```

In a Wayland session with layer-shell (our compositor, KWin). Run it again, or press Escape, to
close it.

## What this batch does not do

- Folders of applications, a later batch.
- The four finger pinch opens and closes the view, but the view does not follow the fingers.
- The recent applications are those started from this view: the launcher and the dock do not
  write them yet.
- The presentation chosen (grid or list) is kept while the service runs, not across sessions.
- A started application no longer flies to the dock: the glass closes, as Spotlight's.
