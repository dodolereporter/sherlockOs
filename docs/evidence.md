# Evidence

Evidence is the file manager of the desktop (lot D-27). It browses folders, copies, moves,
renames, sends to the trash and restores, previews files, shows the git state of each file,
and lists disks, USB keys and cards. The design board `docs/design/planches/Fichiers.dc.html` is the
reference for its look. Its interface texts are French and live in `sherlock_ui::texts::evidence`.

```sh
cargo run --release -p evidence            # opens the home folder
cargo run --release -p evidence -- ~/Projets   # opens a folder
```

Use `--release`: in a debug build, iced and tiny-skia are not optimised and the software
renderer is several times slower (see Performance). Evidence logs the renderer it chose at start
(ADR 0018); `ICED_BACKEND=tiny-skia` forces software rendering.

## Runtime (ADR 0029, lot E-02a)

On Wayland (`WAYLAND_DISPLAY` set), Evidence runs on `iced_exwlshell`, like the shell programs.
Its window is an `xdg_toplevel` made with `NewBaseWindow` (app id `evidence`, client-side
decorations, title « Evidence »), and its daemon starts in `StartMode::Background`, without any
layer surface. This is what lets its menus be real `xdg_popup`s.

The right-click menu and its submenu are popups of their own (lot E-02b), so they leave the
window, as on macOS. The menu's popup is larger than the menu by the room of its shadow, its input
region the menu only. Every surface of Evidence starts transparent (`shell::surface_style`, lot
Q-57): iced's default fills a surface with the theme's background, which painted the room of
the shadow around the menu black. The window paints its own body instead (`theme::window`,
the same color, so it looks the same, under winit too). A capture of the menu's popup on a
transparent background checks that its corner stays clear and the menu itself is painted. Its anchor rectangle is chosen so that the menu's corner lands on the
clicked point both ways: below right, or above left when the compositor flips it at the
screen's edge (`flip_x`, `flip_y`, `slide_x`, `slide_y`). The submenu is a child popup anchored
beside its entry, which the compositor flips to the left the same way. The popups grab the
pointer and the keyboard: the arrows, Enter and Escape drive the menu as before, and a click
outside closes it (`popup_done`). The menu unfolds and folds back inside its popup, which goes
once it has faded out. Under winit, both are still drawn inside the window. The menu of the folders folded behind
« … » in the path bar is a popup the same way, under « … » (lot E-04d): a click outside closes
it at once, Escape or a choice let it fade out first. Under X11, it keeps iced's own runtime on winit. The title
bar's buttons work on both: moving, maximizing and minimizing become `xdg_toplevel` requests, and
closing the window, from its button or from the compositor, ends the program.

The path field's completion list and the tooltips of the toolbar's buttons (back, forward,
search, preview) are popups too (lot E-02c), but without a grab: they leave the keyboard where it
is, so the field keeps typing, Tab, the arrows and Escape while the list follows what is typed.
This uses the `grab` option of `IcedNewPopupSettings`, which the published `iced_exwlshell`
lacks: the repository carries a patched copy in `third_party/iced_exwlshell/`, through
`[patch.crates-io]` (`third_party/iced_exwlshell/SHERLOCKOS.md` says what changed; the change is
proposed upstream). The list's popup is made again when its number of rows or its width changes.
A tooltip waits 600 ms under the pointer, fades in, and goes when the pointer leaves its button;
its input region is empty, so it never takes the hover. Under winit, both stay drawn inside the
window; the other tooltips (title bar, sidebar, tabs) are still iced's, inside the window.

Before choosing, Evidence reads the compositor's globals: `iced_exwlshell` needs `xdg_wm_base` 2
at least, and an older compositor (WSLg's Weston offers version 1) gets the winit runtime
instead, rather than a crash at start.

In SherlockOS's compositor (nested, software rendering): ![](evidence/exwlshell-nested.png)

Differences with winit, found while moving (the ADR's spike): `iced_exwlshell` 0.21.4 sets no
smallest size on the window (`xdg_toplevel.set_min_size`), so `MIN_WINDOW` holds only under
X11, and it has no resize from the edges of a client-side decorated window
(`xdg_toplevel.resize`); winit had none either for a window without decorations.


Glass blurred behind (lot UI-12a): Evidence takes sherlock-ui's `layer-shell` feature, so that
its glass asks the compositor for the blur behind it (`ext_background_effect_v1`, lot D-37):
every popup over its shadow (the right-click menu and its submenu, the menu of « … », the
completion list) and the tooltips' popups, over their rounded shape; and the sidebar, glass of
the palette (`theme::sidebar_glass`) over the desktop blurred behind the window, as the
Finder's: the window's body is painted around it, not under it. With « Réduire la
transparence », without alpha (software rendering) or on a chip too slow, the glass is opaque or
the compositor lays its veil, as everywhere. The sheets and dialogs (connection, « Aller
au dossier », copy conflicts, emptying the trash, « Autre application… », Quick Look) are, on
Wayland, a popup as large as the window, over it (lot UI-12b): their veil darkens the window and
their glass asks for the window blurred behind it, as macOS's sheets. The popup takes the
keyboard (a grab), as a modal sheet; it is made again when the window's size changes, goes
with the last sheet, and a click in another application (`popup_done`) closes the sheets as
« Annuler » would. Under winit they are drawn in the window. Test:
`the_sheets_are_a_popup_over_the_window` (captures of the sheet's popup at 1366 × 768 and
720 × 460). Test:
`the_sidebar_and_the_popups_ask_for_the_blur` (the regions declared, captures at 1366 × 768 and
720 × 460).
## Architecture

| Module | Role | iced |
| --- | --- | --- |
| `listing` | Reads a folder, kind of each entry (folder, file, link, special), labels of each row (date, size, kind), sort by column | no |
| `ops` | Copy, move, rename, duplicate, new folder, on raw (`OsStr`) names. Never overwrites, even in a race; typed errors with French messages | no |
| `trash` | freedesktop Trash 1.0 in `$XDG_DATA_HOME/Trash`: put, list, restore, remove | no |
| `git` | Runs `git status --porcelain=v2` with a locked-down configuration and reads it | no |
| `preview` | First lines of a text file with light highlighting, decoded image, or information | no |
| `devices` | Reads UDisks2 objects, chooses and names volumes, `DeviceSource` trait | no |
| `udisks` | The real `DeviceSource`: UDisks2 on the system bus through zbus, and its watcher | no |
| `icons` | Application icons (hicolor, pixmaps, absolute paths), decoded off the interface thread | no |
| `places` | Favourites from `user-dirs.dirs` | no |
| `clock` | Local time (`localtime_r`, `mktime`) | no |
| `probe` | `--measure`: smoothness measurement | no |
| `log_file` | Its own log beside the session's, `evidence.log`, moved aside past 2 MiB (lot E-21) | no |
| `selection` | Selected items, cursor and anchor; clicks with Ctrl and Shift, ranges, the lasso and its scrolling at the edges | no |
| `app` | State, messages, keyboard, commands, animations | yes |
| `view` | The window, after the design board | yes |
| `scenarios` | End-to-end tests driven by the keyboard, headless capture | tests |

Started with `trash:///` as its argument (what the dock's trash asks, lot D-21j), Evidence opens
on the trash instead of a folder.

Installed applications, file types and default applications come from the workspace crate
`mime-apps` (`docs/mime-apps.md`), which Control Room will reuse.

No file system access runs in `update` or `view`. Reading a folder (with one `stat` per
entry and the item count of each subfolder), checking which favourites exist, the git
state, the preview (text read and image decoding), the trash listing, copies, moves,
renames, new folders, restoring, emptying the trash, launching programs, reading the
applications and their icons, writing `mimeapps.list` and every device action are tasks on
iced's thread pool. A folder read carries a generation number, so a slow read overtaken by a
newer navigation is dropped. `view` only reads what those tasks cached.

The list is virtualised: only the visible rows and four more above and below are in the
widget tree, between two spacers. Row labels are computed once when the folder is read, icons
are built once (`sherlock_ui::component::icon` caches the SVG handles).

## Safety

- **Special files.** A named pipe, a socket or a device is listed as « Fichier spécial » and
  never opened: the preview opens regular files only, checks the type again on the open
  descriptor, opens with `O_NONBLOCK`, and gives up after 2 s on its own thread. A copy
  recreates named pipes (`mkfifo`) without reading them, and leaves sockets and devices aside
  with a message.
- **git.** Listing a folder must not run code, even from a repository found on a USB key or
  in an archive. Evidence runs git with `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`,
  none of the caller's `GIT_*` variables, `--no-optional-locks`, and forced settings that win
  over the repository's `.git/config` and the files it includes: `core.fsmonitor=false`,
  `core.untrackedCache=false`, `core.hooksPath=/dev/null`, no pager, no ask-pass, no external
  diff. It first reads (without running anything) the filter drivers the repository declares,
  then empties each one (`filter.<name>.clean=`, `.smudge=`, `.process=`, `.required=false`),
  which git treats as no filter. Submodules, each with its own configuration, are not entered
  (`--ignore-submodules=all`). A test builds a trapped repository (fsmonitor, clean and process
  filters, an included file) and checks that no command ran while the state is still read.
  Asking the user to trust each repository was the alternative; it adds a question for every
  project folder, for no more safety once the configuration is locked down.
- **No overwrite, even in a race.** Copies create files with `create_new`; renames and moves
  use `renameat2(RENAME_NOREPLACE)` (a plain check then rename on filesystems without it).
- **Failures clean up.** A copy, or a move between disks, that fails removes what it created
  at the destination; the source is untouched. Modification times are kept from one disk to
  another.
- **The path field.** Completion and the check of a typed path run on a thread of their own,
  never on the interface thread nor on iced's pool: a folder that hangs (a network share
  gone) holds that thread only, and no more than four such threads run. A completion reads at
  most 20 000 entries within 500 ms, offers 200 folders at most, and leaves out names that are
  not UTF-8 or hold a control character. A stale read, overtaken by a newer one, is dropped.
  A typed path longer than 4096 bytes, or with a control character, is refused.
- **Images.** The preview reads an image's size from its header before decoding it: beyond
  32 million pixels or 16 384 on a side, only its information shows (a 420 KB PNG can hold
  12000 × 12000 pixels, 430 MB decoded). The decoder may hold 192 MB at most. A decode that is
  no longer the last one asked for, or that ran out of time, stops at its next read, so that
  images run through with the arrows never pile up. That read fails with an error no reader
  retries; `Interrupted` was retried, and the decode spun on its thread (lot Q-91). Application icons: 1 MB per file, 1024
  pixels on a side.
- **Disguised files.** The preview reads the first bytes of the selected file. A program (ELF,
  Windows, `#!`) named like a document, or an image, PDF or ZIP named as another of these
  kinds, gets a warning in salmon above the preview: « Attention : malgré son nom en .pdf, ce
  fichier est un programme. »
- **No program through xdg-open.** A file opened without an application chosen for its type
  goes to `xdg-open`, which on some desktops runs launchers. An executable file, a `.desktop`
  launcher, or a file that starts like a binary or a script, is never handed to it: Evidence
  says it does not run programs. A file that cannot be read in time counts as one.
- **Copies drop setuid and setgid**, as `cp` without `-p` does; the sticky bit of a folder
  stays.
- **Small files stay small.** Trash records and `user-dirs.dirs` are read up to 64 KB, a named
  pipe in their place is never waited on.
- **Renames refuse control characters** (a line feed, an escape, a tab), as they refuse « / ».
- **Names shown safely.** In the listing, the preview and the breadcrumb, a control character
  of a name shows as its picture (␊ for a line feed, ␛ for an escape) and a direction mark
  (U+202E and its kin, which can make a name read « exe.txt » for an `.exe`) as �.
- **Names are bytes.** Copy, move and conflict names keep the exact bytes of a name that is not
  UTF-8; only the display is lossy.

## Languages

Evidence speaks French and English (ADR 0047, lot I-01b): the session's language, French
otherwise, its dates and numbers in the region's formats. Its texts are in
`desktop/sherlock-ui/locales/{fr,en}/evidence.ftl`; see `docs/i18n.md`.

## What it does

- Sidebar: Favourites (home, Desktop, Documents, Downloads, Projets when `~/Projets` exists,
  Pictures, from xdg-user-dirs), Devices, System (system disk, trash). The favourite that
  contains the current folder is active; Home only for the home folder itself.
- Folders are filled (lot E-16, `sherlock_ui::folder`), everywhere: grid, list, columns,
  gallery, preview, sidebar, the completions and the folded crumbs of the path bar, the picture
  of a drag. The home, the folders of xdg-user-dirs (desktop, documents, downloads, pictures,
  music, videos, `places::faces`) and the trash carry their pictogram engraved; any
  other folder is plain. Same square as the glyph they replace, centered, at every scale.
  When SherlockOS's icon theme (lot UI-13) holds a picture of the folder (`folder`,
  `user-home`, `user-desktop`, `folder-documents`, `folder-download`, `folder-pictures`,
  `folder-music`, `folder-videos`, `user-trash`: `Folder::theme_name`), that picture is shown
  instead; no other theme is looked in (lot E-20). They are looked up once per catalog read, off
  the interface thread.
- Colour tags, as the Finder's (lot E-18, `src/tags.rs`): seven colours (red, orange, yellow,
  green, blue, purple, grey), each with a name (by default the colour's, in French). A file's
  tags are names, kept in the extended attribute `user.xdg.tags`, a list separated by commas,
  as the freedesktop "Common Extended Attributes" say: Dolphin and other file managers read
  them. A file system without extended attributes (`ENOTSUP`, `EPERM`) gets them in
  Evidence's file instead, `$XDG_DATA_HOME/evidence/tags` (a path, a tab, the tags). The names
  of the colours are in `$XDG_CONFIG_HOME/evidence/tags`, one per line; a name is trimmed,
  without a comma, 40 characters at most. The tags are read with each item, off the
  interface thread. The menu of the selection has a row of seven dots, before « Mettre à la
  corbeille »: a dot gives its tag to every selected item, or takes it from them all when each
  has it (the Finder's rule); its ring says so. The items change at once, the files are written
  off the interface thread; those that refuse are said in the status bar. An item's tags show
  as dots, overlapping, ringed in the window's colour: after the name in the list, the columns
  and the gallery, before it in the grid.
  The sidebar's « Étiquettes » section (lot E-18b) lists the seven colours, a dot and a name
  each: a click searches the tag through the home folder and its subfolders (the search of lot
  E-15, scope « Sous-dossiers aussi », with the tag's token); the walk reads a file's tags
  before reading the file, so that its bounds keep the tagged items. A right click renames the
  colour in place: the name is checked (no comma, not another colour's), kept, and the files under
  the home folder that had the old name get the new one, off the interface thread. The search's
  « Étiquette » token keeps the items with one of the colours chosen, from a row of dots as
  the menu's. Tags given by another program under a name that is not a colour's are kept on
  the file but not shown. The sidebar scrolls when the sections no longer fit.
- Files show the icon of their type (lot E-16b): the type comes from the name
  (shared-mime-info, as « Ouvrir avec »), the icon from SherlockOS's theme alone
  (`icon_theme::sherlockos::lookup`, lot E-20), in its `MimeTypes` folders: never Adwaita's,
  breeze's or the theme chosen in GTK's or Plasma's settings, even installed.
  The names tried, in order (`MimeDb::icon_names`): the type's own icon (`mime/icons`, else
  `application-pdf` for `application/pdf`), the same for each type it derives from
  (`text/x-csrc`, then `text/plain`), then its generic icon (`mime/generic-icons`, else
  `text-x-generic`, `image-x-generic`, `audio-x-generic`, `video-x-generic`), the first the theme
  has, else its `unknown` (`sherlockos::find_first`). A `.desktop` file shows its application's
  icon (its `Icon` key, `Applications` folders of SherlockOS's theme, then `hicolor`, then the
  user's theme). Until the
  icon is known, the glyph of the family (picture, music, video, else a page). The thumbnails of the
  grid and the gallery (E-14) still come first. Everywhere a file shows: grid, list, columns,
  gallery and its strip, preview tile, front card of a drag. The type of each name and the icon
  of each type are found off the interface thread, 2000 names a pass (`app/type_icons.rs`), and
  kept for the window's life: one file read per type, not per file. A picture icon is decoded
  to 160 px at most, with the bounds of the application icons, once per picture: the types that
  share one (`unknown`) share its handle. The lookup lists each folder of the theme once and
  keeps its answers (`docs/icon-theme.md`, lot E-20).
- Toolbar: back, forward, path bar, git branch, search in the current folder, and at its right
  end the button of the preview (lot E-08). The button, Ctrl+Alt+P (the Finder's Alt+Cmd+P)
  or « Aperçu » in the bar's menu hide the preview and show it again: it slides out to the right
  edge and back in 220 ms, the button lit while it shows. The choice is remembered in
  `$XDG_CONFIG_HOME/evidence/settings` (`preview=on` or `off`), written whole to a temporary
  file then renamed, off the interface thread, and read before the first frame.
- Path bar (lot E-04, after Finder and Nautilus): a breadcrumb as wide as the toolbar allows;
  each segment opens its folder. A name wider than `CRUMB_MAX_WIDTH` keeps its start and its end
  around « … » (`sherlock_ui::ellipsis::fit_middle`); when the segments do not fit the bar,
  those after the first fold behind « … » until the rest fits, so the bar follows the window's
  width; « … » opens the deepest folded folder. Back and forward: the buttons, Alt+← and Alt+→,
  the side buttons of the mouse; parent folder: Alt+↑ or Backspace.

  Ctrl+L, a click on the empty part of the bar, or typing « / » or « ~ » in the listing turn
  it into a text field, the current folder selected (empty in the trash); Maj+Ctrl+G
  (« Aller » menu, « Aller au dossier… ») opens the same field in a sheet under the toolbar, as
  on macOS. In the field:
  - the subfolders that complete the name being typed show in a list under it (hidden ones
    once a dot is typed or when the listing shows them; case ignored); Tab completes to the
    picked one, the only one, or as far as they all agree; the arrows pick; a click opens;
  - `~` is the home folder, a relative path starts from the current folder, `.` and `..` fold,
    a pasted `file://` link is decoded and the blanks around a paste are dropped;
  - Enter opens a folder; a file opens in its default application and is selected in its
    folder;
  - a path that leads nowhere, or where Evidence may not go, shakes the field (450 ms, three
    swings that die out) and says why in the status bar; the field stays open;
  - Escape, a click in the listing, or a navigation give the breadcrumb back.

  « … » opens a menu of the folders it folds, as Finder's path bar does. The sheet lists the
  last 10 folders reached by the field while nothing completes (for the session). The arrows
  scroll the completion list to keep the picked folder in sight. Below 1000 px, the search
  folds to its icon until it is used (a click, or Ctrl+F); Escape or a new folder folds it
  back, and the path bar takes its room (lot E-04c).

  The breadcrumb and the field cross-fade (160 ms each way); the list fades and slides in and
  out; the sheet comes down and fades, over a dimmed window.

  | 1920 × 1080 | Smallest window |
  | --- | --- |
  | ![](evidence/path-field-1080p.png) | ![](evidence/path-field-small.png) |
  | ![](evidence/path-sheet-1080p.png) | ![](evidence/path-sheet-small.png) |

  | 1920 × 1080 | Smallest window | In a WSLg window |
  | --- | --- | --- |
  | ![](evidence/path-crumbs-1080p.png) | ![](evidence/path-crumbs-small.png) | ![](evidence/path-wslg.png) |
- The window follows its width (lot E-05, after the Finder and Nautilus). The name of a file
  always keeps `NAME_MIN_WIDTH` (220): when the room runs short, the Git column folds first,
  then Type, the preview, Size, Modified, and last the sidebar (`layout::Panes`). The preview
  folds at half a 1080p screen; « Aperçu » brings it back at that width, and the columns fold
  instead. Names, the origin of a trash item and the preview's title end with « … » where the
  shaped text stops fitting (`sherlock_ui::ellipsis`), not after an estimated count of
  characters.

  | 720 × 460 | 944 × 1048 (half of 1080p) | 1366 × 768 | 1920 × 1080 |
  | --- | --- | --- | --- |
  | ![](evidence/width-720.png) | ![](evidence/width-944.png) | ![](evidence/width-1366.png) | ![](evidence/width-1920.png) |
- List: name with an icon per kind, modified date, size (item count for folders), kind, git
  state (modified, new, ignored). Click a column header to sort, again to reverse. Folders
  stay first. Hidden files with Ctrl+H. A double click opens an item, selected or not: the
  application recognises it (`sherlock_ui::click`, within `decorations::DOUBLE_CLICK`, 400 ms,
  and 6 px), not the row widget, whose state iced drops when the first click reshapes the view
  (the selection highlight wraps the rows in a stack). Lot Q-13.
- Title bar: the icon of Evidence (`sherlock_ui::app_icon`, D-03) at 18 px, where the design
  board has its badge (it was a plain tile until Q-13): `docs/evidence/header-dark.png` and
  `header-light.png`.
- Preview: header with tile, size and git state; first lines of a text file in JetBrains Mono
  with keywords and comments coloured (Dockerfile, Rust, TOML, shell, Python); PNG and JPEG
  images; date, kind and place for the rest. Buttons: Open, Copy path (Restore in the trash).
- Activation token (lot Q-52d): everything Evidence starts (opening a file, « Ouvrir avec », the
  terminal, xdg-open) gets the `xdg-activation-v1` token of the click, in
  `XDG_ACTIVATION_TOKEN` and `DESKTOP_STARTUP_ID`, so that an application already open brings
  its window forward. On Wayland Evidence runs on `iced_exwlshell`, whose runtime asks for one on
  any of its surfaces, the window included (`RequestActivationToken`, with the serial of the
  last press). Under X11 there is no surface to ask on: the program starts at once, without
  one. Without a token (no protocol, the window gone) it starts all the same.
- « Demander à Sherlock » (lot A-32), a submenu under « Ouvrir avec » on a selection: « Expliquer
  ce fichier », « Résumer » (when a document is selected: pdf, txt, md, rtf, doc, docx, odt, epub,
  html, ods, odp), « Ranger ce dossier » (one folder), « Renommer la sélection », « Convertir… »
  (files), « Trouver les doublons ». Each opens Sherlock's panel with the request written in its
  field and the paths named in it (`sherlock_ui::ask::About`, `src/ask.rs`); nothing is read or
  changed by Evidence, and nothing is done before the user sends the request and accepts the plan
  in the consent window (`docs/sherlock-everywhere.md`).
- Context menu as on the design board. « Ouvrir avec » lists the installed applications that open the
  file's type (from their `.desktop` files, with their icon, the default first and checked),
  then « Terminal, dans ce dossier », « Autre application… » (a chooser of every application, with
  a search), and the switch "Toujours ouvrir ce type ainsi". With the switch on, the chosen
  application becomes the default in `~/.config/mimeapps.list` (and in `kde-mimeapps.list`
  when that file already names a default for the type); opening a file then uses the default
  application of its type (xdg-open when there is none). The switch applies to one choice
  only: it goes back off after that choice, and when the menu or the chooser closes, so an
  "open once with" never changes the defaults shared with the desktop. `Terminal=true`
  applications open in the terminal (see `docs/mime-apps.md`). In the trash: restore, empty.
  On a device: open or mount, unmount, eject.
  The chooser keeps its rows whole (lot E-01, the author found it « toute écrasée dans
  certains cas »): every row is one line of `MENU_ITEM_HEIGHT`, a long name ends with « … »
  (`sherlock_ui::ellipsis`), an application without an icon gets an empty square of the icon's
  size so that names line up, icons of any size are drawn at 16 px; the list scrolls, as high
  as the design (300) or as the window allows, never less than four rows. « Ouvrir avec »
  lists no more applications than the window's height holds. The window cannot be made
  smaller than 720 × 460 (`sherlock_ui::evidence::MIN_WINDOW`), where the menu and the
  chooser fit.

  | 30 applications | Long names, light | Smallest window | « Ouvrir avec » in a corner |
  | --- | --- | --- | --- |
  | ![](evidence/chooser-many.png) | ![](evidence/chooser-long-light.png) | ![](evidence/chooser-small.png) | ![](evidence/open-with-small.png) |
- The menu, as in Finder and Dolphin (lot E-01). On an item or a selection: « Ouvrir »,
  « Ouvrir avec » (for several files of one type, the application gets them all), « Copier »,
  « Couper », « Coller », « Renommer », « Dupliquer », « Compresser », « Copier le chemin »,
  « Propriétés », « Mettre à la corbeille ». On the background: « Nouveau dossier », « Coller »,
  « Fichiers cachés » (checked when shown), « Trier par » (name, modified, size, kind, git; the
  checked one again reverses the order, like a column header), « Vue » (« Liste » checked).
  « Coller » is greyed while nothing is copied. **Greyed because Evidence cannot do it yet**:
  « Compresser », « Propriétés », and the « Grille » and « Colonnes » views.
  The keyboard passes over greyed entries. A submenu opens on the left when the window has no
  room on the right, and moves up to stay inside; the menu stays inside the window. A right
  click while the menu is open opens it again on the row or background under the pointer
  (it used to close only).

  | Dark | Light |
  | --- | --- |
  | ![Menu on three items](evidence/menu-selection-dark.png) | ![Menu on three items, light](evidence/menu-selection-light.png) |
  | ![Menu on the background, Trier par open](evidence/menu-background-dark.png) | ![Menu on the background, light](evidence/menu-background-light.png) |

  Halfway through unfolding, software renderer: ![Menu unfolding](evidence/menu-opening.png)
- Tabs (lot D-27b), as in the Finder. Ctrl+T opens a tab on the folder shown; Ctrl+W closes
  the active one (the last one closes the window); Ctrl+Tab and Ctrl+Maj+Tab go from tab to
  tab; the middle button on a folder opens it in a tab behind; Enter on several folders opens
  each in a tab, the first shown. From two tabs on, a bar under the toolbar shows them, coming in
  and out with a fade and its height: each with its folder's name (« … » when long) and a close
  button; a press shows a tab and drags it over the others to reorder them; the middle button
  closes it. Each tab keeps its folder, its history, its selection and its search; one listing
  is live, the active tab's, and switching reads the other folder again off the interface
  thread. At most 24 tabs.
- Undo and redo (lot E-10, `undo`): Ctrl+Z undoes the last rename, move, move to the trash,
  new folder, copy or duplicate; Ctrl+Maj+Z (or Ctrl+Y) redoes it; both are in the bar's
  « Édition » menu, greyed when there is nothing to do. Each step undone gives the step that
  redoes it: a rename or a move goes back, an item from the trash comes back to its place, and
  what Evidence made goes to the trash, never deleted for good (without a trash it is not
  undone). A new step forgets what was undone. Each list keeps 50 steps, for the session; the
  work runs off the interface thread, and the items concerned are selected afterwards.
- The folder shown is watched (lot E-09, `watch`): inotify on the folder, on a thread of its
  own, so that a file downloaded, made in a terminal or removed by another program shows or goes
  without F5. Changes closer than 100 ms are one, and the folder is read again at most every
  400 ms, so that a build or a download never floods the interface. The selection is kept; while
  a menu, a rename or a lasso is under way, the reading waits for it to end.
- Space opens a large preview of the item under the cursor, after the Finder's Quick Look
  (lot E-12): its name and its content (the text, the picture fitted to the room, or its
  information) on a glass panel of 80 % of the window, over a dimmed window. It zooms in from
  0.85 and fades in 200 ms, and zooms out the same way. The arrows go to the item before or
  after, and the preview follows; Space, Escape or a click outside close it. It opens on one
  item only. The side panel is shown or hidden from « Aperçu » in the bar's menu.

  ![](evidence/quick-look.png)
- Copies and moves (lot E-11, `transfer_job`): a paste first looks, off the interface
  thread, for the names already taken where it goes. If any, a dialog asks once for all of them:
  « Remplacer » (the item there goes to the trash, never deleted for good), « Garder les deux »
  (« nom (copie) »), « Ignorer », or « Annuler ». While it runs, the status bar shows its share
  done and an « Arrêter » button: the size is counted first (200 000 entries at most), the
  files are copied by chunks of 1 MB that count and check for a stop, and a copy stopped or
  failed leaves nothing half-written behind.
- Views (lot E-13a), as in the Finder: four buttons of icons in the toolbar, after back and
  forward (« Icônes », « Liste », « Colonnes », « Galerie », a thumb sliding to the one
  shown), the « Vue » submenu, and Ctrl+1 to Ctrl+4 choose how the folder shows. The grid of
  icons lays out tiles (the icon over its name, cut with « … ») as many on a line as the
  listing's width holds, at the size of the slider above it (« Taille des icônes », 32 to 128
  pixels), where the list has its column headers; only the lines in sight are built. In the
  grid the arrows go from tile to tile and a line up or down, the lasso selects the tiles it
  crosses, a right click or a drop hits the tile under the pointer. A new view fades in. The
  view is remembered for each folder, the most recent 512, and the icons' size once, in
  `$XDG_CONFIG_HOME/evidence/views` (`views`): read with a bound before the first frame,
  written atomically off the interface thread; a folder whose name holds a tab or a line break
  is not remembered. The trash always shows the list.
  The columns (lot E-13b) show, from the left, the folders above the one shown, as many as
  fit, each with the way down lit, then the folder shown, then what its item selected alone
  holds: a folder's content, or the file's preview (the preview's pane slides away, its
  content is in the last column). A click in a column above opens a folder there, or shows a
  file selected in its folder; Right opens the folder selected, Left goes up. Every column but
  the folder shown is read off the interface thread, its first 500 items. While browsing in
  the columns, a folder without a view of its own keeps them.
  The gallery (lot E-13c) shows the item selected large (an image fitted, a text's first
  lines, else its icon), its name and kind under it, over a strip of every item that scrolls
  sideways (the wheel, the arrows; no bar, as the Finder's), of which only the tiles in sight
  are built. It always shows an item: the first when none is selected. Left and Right go from
  item to item; a click on a tile shows it; the lasso does nothing there. The preview's pane
  slides away, as in the columns.
  In the list (lot E-13d), a folder has a triangle before its icon: pressed, the folder
  unfolds, its items show under it a step to the right, read off the interface thread (its
  first 2000, 16 levels at most), and pressed again it folds, its unfolded subfolders with it.
  Right unfolds the folder selected alone, Left folds it, or goes up to the folder an item is
  in. The items unfolded are items like the others: selected, opened, copied, dragged. They
  show in the list only, not while searching, and fold when another folder opens; a refresh
  reads them again. Captures:
  `the_grid_renders_headless`, `the_columns_render_headless`,
  `the_gallery_renders_headless` and `the_unfolded_list_renders_headless`, at 1366 × 768 and
  720 × 460.
- Search tokens (lot E-15a, `filter`, `app/search`), as the Finder's: while searching, a bar
  under the toolbar offers « Type » (« Images », « Documents », « Vidéos », « Audio », « Archives »,
  « Dossiers », by
  extension, several at once: its menu stays open while they are checked), « Date »
  (aujourd'hui from local midnight, 7 or 30 days, 12 months) and « Taille » (under 1 MB, 1 to
  100 MB, over 100 MB, files only), each a chip whose label says what it keeps and whose menu
  is the right-click menu's (a popup on Wayland), « Effacer », and where the search looks:
  « Ce dossier » or « Sous-dossiers aussi ». The name typed filters as it is typed, and the
  tokens with it. Through the subfolders, a walk runs off the interface thread: 50,000 items
  looked at, 12 levels, 2000 results and 5 s at most, links never followed, hidden items only
  when shown; a new letter stops the walk still running and starts another. Escape, or
  another folder, forgets the search and its tokens.
- « Présentation » (lot E-15b): a toolbar button, after the views, opens a menu of « Trier
  par » (the columns, as the background's menu), « Grouper par » and « Vue ». Grouped by kind
  (the « Type » token's kinds, folders first, then « Autres »), by date (« Aujourd'hui »,
  « Hier », 7 and 30 days, « Plus ancien ») or by size (folders, then the three sizes), the
  list shows each group under a header row, sorted inside as chosen; a header takes a row's
  place, so the rows, the selection's blocks (split by a header), the highlight, the lasso and
  the hit tests count the headers above. The grid, the columns and the gallery show the folder
  without groups; folders do not unfold while grouped.
- Thumbnails (lot E-14, `thumbs`, `app/thumbnails`): the grid's tiles and the gallery's
  strip show a picture of what a file holds instead of its icon. Pictures (PNG, JPEG, WebP,
  GIF) are decoded with the bounds of the preview (lot E-06: size read from the header first,
  sides, pixels and allocation limited); a PDF's first page comes from `pdftoppm` (Poppler) and
  a video's frame from `ffmpegthumbnailer`, when they are installed, else the icon stays;
  each outside tool gets 5 s, writes into a folder of its own that is removed after, and its
  picture is decoded with the same bounds. Thumbnails are kept in the freedesktop cache shared
  with Nautilus, Dolphin and the others, `$XDG_CACHE_HOME/thumbnails/large/<MD5 of the
  URI>.png` (256 pixels), with `Thumb::URI` and `Thumb::MTime`: a kept one is used while the
  file's date is the same, a new one is written beside then renamed, readable by its owner
  only (0600, folders 0700). Files of the cache itself are never kept again. They are made off
  the interface thread, three at a time, for the items in sight first (the grid's lines and
  the strip's tiles in sight, nearest first); what scrolled away is not asked. The last 600
  stay in memory; a file whose date changes gets a new one.
- Network (lot E-07): a « Réseau » section of the sidebar lists the file servers of the local
  network, found without any tool installed (`network`): a multicast DNS question for
  `_smb._tcp.local` (Samba, macOS and NAS boxes, announced by Avahi or mDNSResponder) and a
  WS-Discovery probe (Windows computers, Samba with wsdd). Each listening lasts 2.5 s, on a
  thread of its own, again every 2 minutes; at most 256 answers of 9000 bytes are read and 64
  servers kept; a compression loop or a cut packet names nothing; names are shown safely. A
  click mounts the server as a guest through gvfs (`gio mount --anonymous smb://host/`, `smb`),
  without root, off the interface thread with a 30 s limit, then opens the folder gvfs shows it
  in (`gio info`, « local path »); an eject button beside it unmounts it. Without gvfs, the
  status bar says so. A server that wants a name and a password opens a sheet that asks for them
  (name, optional domain, hidden password, Enter sends, Escape closes); with « Retenir dans le
  trousseau » on, a connection that works keeps them in the Secret Service keyring (GNOME
  Keyring, KWallet, KeePassXC), under the schema gvfs and Nautilus use
  (`org.gnome.keyring.NetworkPassword`, protocol `smb`, the server), so that they share them;
  the next connection reads them first (lot E-07b, `keyring`). Without a keyring, or with a
  locked one, nothing is kept and the sheet asks again; every call to the keyring has a 5 s
  limit and runs off the interface thread. The password never reaches a log.
  « Se connecter en tant que… » (lot Q-56), in a server's right-click menu (with « Ouvrir » and,
  once connected, « Éjecter ») and as the button beside it, opens the sheet even when the guest
  gets in; a guest connection is closed first, since gvfs would keep it. The sheet also opens
  when a folder of a connected server cannot be read (a share the guest may not open), and the
  refusals `gio mount` reports are read in the words of more versions of gvfs and Samba: the
  question it could not ask on its closed input (« User [ »), an NT status
  (`NT_STATUS_ACCESS_DENIED`, `NT_STATUS_LOGON_FAILURE`), « Operation not permitted », a refused
  anonymous access.
- Trash: deleting moves to the freedesktop trash (shared with Plasma, GNOME, `gio trash`).
  The trash view lists the original name, the deletion date read from the record, and the
  origin. Emptying asks first and deletes only what was listed when the question was asked.
  Long names are cut in the record's name, never refused; no empty record is left behind.
- Operations: copy, cut, paste, duplicate, rename in place, new folder (named right away).
  Pasting a copy over a taken name makes "name (copie).ext"; a move or rename onto a taken
  name is refused with a message. Copying a folder into itself is refused.
- Devices: internal data partitions (mounted or not, even when UDisks marks them
  `HintSystem`), USB keys, external disks, memory cards, optical discs, from UDisks2. Name:
  volume label, else UDisks' name hint, else model and size, else "Volume de 32 Go". Icon by
  kind. Free space when mounted. A click mounts (through `Filesystem.Mount`, so polkit asks
  when needed) then opens. Unmount and eject in the menu, eject button beside removable media.
  A medium plugged in or pulled out shows up or goes away at once (UDisks2 signals watched on a
  thread). Hidden: what UDisks marks `HintIgnore`; anything mounted at `/`, `/boot`, `/efi`,
  `/usr`, `/var` or `/home`; unmounted EFI, extended boot, BIOS boot, Microsoft reserved,
  Windows recovery and swap partitions (by partition type) and blocks without a mountable
  filesystem; blocks without a drive (loop devices, zram). LUKS volumes show locked. Eject is
  refused when no drive can be found for the volume.

## Drag and drop and the clipboard of files (lot E-03)

winit, under iced, neither starts a drag nor receives a drop on Wayland, and iced's clipboard
only knows text. Evidence speaks `wl_data_device` itself (`src/dnd.rs`), on the window's own
Wayland connection (`Backend::from_foreign_display`, from the window's raw handles), with an
event queue of its own in a thread: its own `wl_seat`, `wl_pointer` (the serial of the press
that starts a drag), `wl_keyboard` (the serial of the key that copies) and data device. The
interface sends it commands and gets events back (`app/drag.rs`). Under X11 (the author's Plasma
session), none of this starts: Evidence keeps its own clipboard.

Sandboxed applications and the sidebar (lot E-19). A Flatpak application (Vesktop, Zen…) cannot
open a path of the host it gets in `text/uri-list`: Evidence also offers
`application/vnd.portal.filetransfer`, in a drag and on the clipboard, as GNOME Files and Dolphin
do. When the other application asks for it, Evidence gives the files to the document portal as
descriptors (`org.freedesktop.portal.FileTransfer`: `StartTransfer`, read only and stopping once
read, then `AddFiles`, `src/portal.rs`) and writes the key; the other application gets the files
in its sandbox with `RetrieveFiles`. Received, the lists of paths come first; when a list names
no file of this machine (a sandbox's own paths) and the offer has the portal's key, the key is
read and the portal gives the files, and a document of the portal (`/run/user/<uid>/doc/…`) is
always copied, never moved. The session starts `xdg-document-portal` (`sherlockos-session`).
The sidebar's favourites and the trash take drops: their rows are found by id when a drag comes
in (an iced operation), a drop on a favourite moves (or copies, with Ctrl) into it, on the trash
puts in the trash, undone by Ctrl+Z. Each step goes to the log at the `info` level (`drag out`,
`drag started` with the types offered, `drag entered the window`, `drop` with the type chosen,
`files dropped on the window` with the action and the place, `drag ended`), so that
`session.log` tells where a drag stopped; « drag not started: no press seen » says the press did
not reach the thread (a drag right after the window opened). Lot E-21 adds what was missing on
the author's laptop, where a drag seemed to select instead: the thread says once what the
compositor offers (`drag and drop ready`, with the seat, the data device and the primary
selection), and warns when there is no data device, when the interface has no thread to send
the drag to (not on Wayland), or when the thread is gone. These lines go to its own log (see
"Log"), and to the journal when the session started it (`journalctl --user -t evidence`, lot
D-53).

The thread is the interface's from the start (lot Q-87): the application takes its link as it is
built, not once the window's `Opened` has come back with the window's handles. The compositor
shows the window at its first frame, and on a slow machine (software rendering) `Opened`, then
the handles, came back well after: a press in between was not a press that may drag, and the
drag never began, with nothing in the log (`a_file_is_dragged_onto_a_place_of_the_sidebar`
failing in CI). Before the window's surface reaches the thread, a drag starts from the surface
the button was pressed on, which the thread's own `wl_pointer` knows from its `enter`.

One connection on Wayland (lot Q-63). Under `iced_exwlshell` (lot E-02a), Evidence opens the
Wayland connection itself and gives it to the runtime (`ExWlSettings::with_connection`); the
thread of the drag and drop reads it on a queue of its own, as one state of the protocol. The
text clipboard of the fields and of « Copier le chemin » is served by the same thread
(`dnd::SessionText`, through `iced_exwlshell::set_text_clipboard`, a patch of
`third_party/iced_exwlshell`) instead of smithay-clipboard. Before, the thread
(`from_foreign_display`) and smithay-clipboard each read the runtime's socket with a state of
their own and a data device each: on the author's laptop, a `wl_data_offer` the compositor
created (another application's clipboard, a copy) reached a state that did not expect it
(`not a valid new object id`), the connection broke, and Evidence stopped; the drag and drop
did not work either. The primary selection (lot E-17) is served by the same thread, with
`zwp_primary_selection_v1` on the same connection: the text selected in a field (the path field,
the search, a sheet's fields) is copied as the primary selection, and the middle button pastes
another application's selection into the field under it, where it is pressed
(`sherlock_ui::primary` around each window's view, `Command::SelectText` and `ReadSelected`). It
is set with the serial of the last key or button. On winit (an old compositor), the thread still
uses `from_foreign_display`.

Tests: `tests/wayland.rs` runs the real program against the compositor without a screen and
another application: a selection the compositor offers, then Ctrl+C on a PDF and « Copier le
chemin » read back through the compositor; another application owning the clipboard with five
types, three times while Evidence takes the focus, then Ctrl+V; a PDF dragged onto the other
window and a file of the other dragged into Evidence's folder; Ctrl+L, whose selected folder
becomes the primary selection, and another application's selection pasted into the path field
with the middle button (lot E-17). The laptop's failure did not show
in the headless session, before the change either: the tests guard the paths, the single state
of the protocol removes its cause.

- **Dragging out.** A press on an item, anywhere on its row, its tile or its line in the
  columns (lot E-21), moved by more than `drag::THRESHOLD` (6 px), takes it: the whole
  selection if the item is part of it, the item alone if not. A plain press on an item of a
  multiple selection, or a Ctrl press on a selected item, keeps the selection until the
  release, so that a drag carries it whole, and acts as a click only if the pointer did not
  move, as in the Finder; Shift and a Ctrl press on another item act at once, and their
  selection is dragged. A press on an item never starts a lasso (see "Selection"). It offers
  `x-special/gnome-copied-files`, `text/uri-list` and the paths as text, to copy or move. The
  picture under the pointer (`src/drag_image.rs`) stacks the cards of the first three files,
  fanned and turned, the front one showing its icon or the thumbnail of a photo (PNG or JPEG of
  24 MB at most), with the count in a pill past one file; drawn at scale 2 by resvg, in the drag
  thread. The compositor draws it under the pointer and, if the drop is refused or cancelled
  (Escape), glides it back (lot D-29c): Evidence keeps the picture `drag::RETURN` for that.
  Discord and the other X11 applications receive it through the compositor's XDND bridge.
- **Dropping in.** Files dragged over the window light up the folder row under the pointer, or
  the whole listing for the folder shown (`drag::target`). A drop moves the files there, or
  copies them with Ctrl held (`Prefer`), off the interface thread (`ops::move_into`,
  `ops::copy_into`). A folder that keeps the pointer `drag::SPRING_DELAY` (0.8 s) blinks twice,
  then opens, as the Finder's spring-loaded folders. Refused: the trash, a folder dragged onto
  itself, files dropped back where they are.
- **The clipboard.** Ctrl + C and Ctrl + X also put the files on the session's clipboard
  (`copy` or `cut` in `x-special/gnome-copied-files`, `text/uri-list`, the paths as text).
  Ctrl + V reads the session's clipboard first: files copied in Dolphin, Nautilus or another
  Evidence are pasted, and cut ones moved. With no files there, Evidence's own clipboard.
- **Security.** What comes from another application is read off the interface thread, 4 MiB
  and 10,000 files at most, each piece awaited 5 s at most; only local `file://` addresses are
  kept, absolute and without `..` (`src/transfer.rs`).

## Keyboard

Everything works from the keyboard. Arrow keys and shortcuts act on the list unless a text
field has the focus.

| Keys | Action |
| --- | --- |
| Up, Down, Home, End | Move the selection |
| Shift+Up, Shift+Down, Shift+Home, Shift+End | Extend the selection from its anchor, or shrink it back |
| Enter | Open (folder: enter it; file: `xdg-open`) |
| Backspace, Alt+Up | Parent folder, with the folder you came from selected |
| Alt+Left, Alt+Right | Back, forward |
| Ctrl+C, Ctrl+X, Ctrl+V | Copy, cut, paste |
| Ctrl+D | Duplicate |
| Ctrl+Shift+C | Copy the path |
| F2 | Rename (Enter confirms; Escape leaves the field, a second Escape cancels) |
| Ctrl+Shift+N | New folder |
| Delete | Move to the trash |
| Ctrl+H | Show or hide hidden files |
| Ctrl+A | Select all |
| Ctrl+F | Search |
| F5, Ctrl+R | Reload |
| Space | Show or hide the preview |
| Menu key, Shift+F10 | Context menu; arrows, Right for the submenu, Enter, Escape |
| Tab, Shift+Tab | Move the focus through buttons and fields |
| Escape | Clear the search and the selection |

## Menus in the bar (lot D-36c)

Under SherlockOS, Evidence's menus go to the bar, after its name, like those of Qt
applications (`docs/bar.md`, "Global menu"). `menubar.rs` exports them with
`com.canonical.dbusmenu` on the session bus, at `/MenuBar`, then calls `RegisterWindow` of
`com.canonical.AppMenu.Registrar` when the session has one; the compositor gives the menu to
Evidence's window by its process. Without a registrar they are only exported, and Evidence
keeps its shortcuts and its right-click menu either way.

| Menu | Entries |
| --- | --- |
| « Fichier » | « Nouveau dossier », « Ouvrir », « Terminal, dans ce dossier », « Renommer », « Dupliquer », « Copier le chemin », « Mettre à la corbeille », « Restaurer », « Vider la corbeille » |
| « Édition » | « Couper », « Copier », « Coller », « Tout sélectionner » |
| « Présentation » | « Fichiers cachés » and « Aperçu » (check marks), « Actualiser » |
| « Aller » | « Précédent », « Suivant », « Dossier parent », the favourites of the sidebar, « Corbeille » |
| « Fenêtre » | « Réduire », « Agrandir », « Fermer la fenêtre » |

Each entry runs what its shortcut or the right-click menu runs, and shows that shortcut.
Entries are enabled as the right-click menu's are: « Copier » needs a selection, « Coller » and
« Nouveau dossier » a folder rather than the trash, « Restaurer » and « Vider la corbeille »
the trash, « Précédent » and « Suivant » a history. When one of these changes, the bar is told
(`LayoutUpdated`) and reads them again; the ids of the entries never change. A click in the bar
comes back as an `Event` « clicked », which only runs an entry that is enabled.

## Selection

As in Finder and Dolphin (lot E-01). The logic is in `selection`, without iced.

| Mouse | Action |
| --- | --- |
| Click | Selects the item alone; it becomes the anchor |
| Ctrl+click | Adds or removes the item; it becomes the anchor |
| Shift+click | Selects the range from the anchor to the item, alone. Another Shift+click starts again from the same anchor |
| Ctrl+Shift+click | Adds that range to the selection |
| Drag on an item (its row, its tile) | Takes it, with the selection it is part of (see "Dragging out") |
| Drag on the background | Lasso: selects the rows the rectangle crosses. With Ctrl or Shift held, adds them to the selection |
| Double click | Opens the item (unchanged, `sherlock_ui::click`) |

The lasso starts once the pointer is 4 px away from the press, so a click that slips stays a
click. It starts on the background only, as in the Finder and the Explorer (lot E-21): the
space under the last row and the margins of the list, the gaps between the grid's tiles. It
used to start on a row past its name too, as in Dolphin's details view, but the end of the name
was estimated from its number of letters, and a press near the end of a real name started a
lasso: on the author's laptop, dragging files selected rows instead of taking them. Held in the row-high band along the top or bottom edge of the listing (or past
it), it scrolls the listing, faster the deeper the pointer, up to 1,000 px per second whatever
the frame rate, and goes on selecting. The left button going up anywhere ends it (a subscription
to the window's events, since the pointer may be outside the listing by then).

The pointer is read by the view (a `mouse_area` around the window, `on_move`), not from a
subscription: a subscription's message arrives after the messages of the widgets for the same
batch of events, so a press right after a move used the previous position. The right-click
menu opened where the pointer had been before.

With several items selected, the preview shows nothing, Delete moves them all to the trash,
Ctrl+C, Ctrl+X and Ctrl+D act on them all, and F2 renames the item under the cursor alone.

**Drawing.** Selected items that follow each other form one block, rounded only at the top of the
first and the bottom of the last, without a seam between rows: the selection is drawn as one
rounded rectangle per run, in a layer under the rows, not as a rounded background per row. An
item selected alone keeps its gliding highlight. Only the rows built (visible, plus four) are
drawn; a run cut there has its end among the rows built out of sight. Evidence has no grid or
column view yet: when they come, the grid should merge the selected items of a row the same
way.

| Dark | Light |
| --- | --- |
| ![Two runs selected](evidence/selection-dark.png) | ![Two runs selected, light](evidence/selection-light.png) |

## Animations

Built on `sherlock_ui::motion`. The application subscribes to window frames only while one of
its animations runs (or during `--measure`), never at rest.

| What | How |
| --- | --- |
| Hover of rows, menu entries, sidebar entries, icon and secondary buttons | 150 ms fade of the hover veil (`sherlock_ui::animated::Hoverable`, which requests its own frames) |
| Selection | The highlight of an item selected alone glides from row to row on `PREVIEW_SPRING`; several items are drawn at once |
| Opening a folder | The rows rise 8 px and fade in over 150 ms |
| Context menu | Unfolds from its corner and folds back when it closes (lot E-01): scale from `panels::OPEN_SCALE` to 1 on `panels::OPEN_SPRING`, and a 150 ms fade, like the bar's panels. Its last entries are drawn while it folds back, without answering |
| Preview | Fades in over 150 ms when its content arrives |

iced 0.14 has no group opacity. A fade is a veil of the background colour laid over the
content and fading out. The context menu cannot use that trick (it floats over the list):
since lot E-01 it fades with `sherlock_ui::animated::Reveal` and `color::with_opacity`, which
the bar's panels use.

It used to open from its corner on a spring (`Scaled`, a transformation). Review 3 showed it
broken in a real window: a black rounded block with a greenish halo hid every entry but the
first, and cut the submenu. The cause is iced 0.14's software renderer: a quad's blurred
shadow is drawn as a separate image, computed in screen pixels and painted without the
current transformation and without the clip mask of the area being redrawn. Under the scale
transformation, the menu's shadow (`0 22px 54px`) came out as a large opaque block drawn over
the menu. Checked in an isolated Xephyr: with the scale removed and the blurred shadow kept,
the menu draws correctly. Two changes, for safety beyond this case:

- the menu has no scale animation any more (and `Scaled` is gone from sherlock-ui); lot E-01
  brings one back through `Reveal`, now that no menu shadow is an iced shadow in software: a
  capture halfway through unfolding, in the software renderer, checks that it has no black
  block (`menu_captures`);
- menus and floating panels no longer use iced shadows at all: `sherlock_ui::surface::Shadowed`
  draws a crisp, light shadow as a few plain offset rounded rectangles (ordinary quads,
  clipped and transformed like everything else), close to the design board's.
  Since D-02 this crisp shadow is only the software one: on the GPU, `Shadowed` draws the
  design board's blurred shadow (ADR 0018).

Nothing blinks.

## Start

Lot E-01, after Evidence took more than 10 s to show its window in the author's session.

- **Nothing on D-Bus before the window.** UDisks2 used to be reached while the application
  was built, before its window: a system bus slow to answer held the window back. `UDisks`
  now opens its connection on first use, off the interface thread, and every call runs on a
  thread of its own and gives up after `sherlock_ui::evidence::BUS_READ_TIMEOUT` (5 s, as the
  bar) for a read, `BUS_ACTION_TIMEOUT` (120 s, polkit may ask for a password) for a mount,
  unmount or eject. A bus that never answers leaves the devices out; the window and the folder
  come at once. The watcher thread waits for the bus as long as it takes, holding nothing
  else. Evidence reaches no other bus (the session bus is not used).
- **Each step logs when it ends**, in the log (see "Log"): `renderer chosen`,
  `theme read`, `configuration read`, `application built`, `first view`, `window opened`,
  `folder listed`, `applications read`, `devices read`, counted from the start of the
  process (`startup`). In a hidden window on the reference laptop, debug build: first view at
  202 ms, window at 396 ms, folder and applications at 500 ms.
- Test: a bus socket that takes connections and never says a word, given up after 5 s; the
  application and its first view are ready before the bus is given up, the devices still
  unknown, and the devices are left out after the delay
  (`a_silent_bus_never_delays_the_first_view`). It does not depend on the machine's speed
  (lot Q-75): a first view that waited for the bus could not come before its delay.

The start in the author's session also had Mesa's shader cache threads (`disk`) running: if
the log shows the time going between `first view` and `window opened`, the renderer (wgpu
on the AMD chip) is the next suspect, not D-Bus.

## Log

Lot E-21. Evidence writes its log to `$XDG_STATE_HOME/sherlockos/evidence.log`
(`~/.local/state/sherlockos/evidence.log`), beside the session's `session.log`, as well as to
its standard error: the dock and the launcher used to throw that away, and Evidence's lines
never reached the session's log. Since lot D-53 the standard error of an Evidence the session
started is in the user's journal (`journalctl --user -t evidence`, `docs/app-logs.md`). Without `RUST_LOG`, the filter is `warn,evidence=info`: the start's
steps, each step of a drag and drop, what failed. The file is kept from one start to the next,
created readable by its owner only (it names files); past 2 MiB (`log_file::MAX`) it moves to
`evidence.log.old` and starts again, at a start as along the way. A panic is logged there before
its usual message. To follow a drag: `tail -f ~/.local/state/sherlockos/evidence.log`.

## Performance

`evidence --measure <folder> [--maximized]` opens the folder, scrolls the list continuously
for 3 s, then moves the selection one row every 9 frames for 3 s, and logs each phase
(`RUST_LOG=evidence=info`). Frames are counted from iced's frame events: an interval longer
than 16.7 ms is a frame that misses 60 per second. Reference laptop, Plasma X11, 144 Hz
screen, release build, a folder of 5,000 files.

| Step | Open | Scroll | Selection animation |
| --- | --- | --- | --- |
| Before (first version) | 258 ms | 6.3 fps, p95 170 ms | 24 fps, p95 47 ms |
| Background reading, virtual list, cached labels | 46 ms | 12 fps, p95 96 ms | 108 fps, p95 49 ms |
| No clipped container per row | 49 ms | 12 fps | 110 fps |
| Window body drawn as the renderer's clear colour | 49 ms | 95 fps, p95 11 ms | 267 fps, p95 10 ms |
| Evidence, 1300 × 676 | 61 ms | 101 fps, p95 10.5 ms, 5 late frames | 285 fps, p95 9.9 ms, none late |
| Evidence, maximised (1920 × 1080 screen) | 49 ms | 50 fps, p95 21.8 ms, 148 late of 152 | 159 fps, p95 23 ms, 32 late |

What the profile showed (stack samples with gdb during the scroll): almost all the time is in
tiny-skia. iced's software renderer redraws, for every damaged rectangle of a frame and every
layer, every quad of that layer, through a clip mask as large as the window. A quad as large
as the window (the window body) was therefore filled again many times per frame; it is now
the clear colour of the renderer (`sherlock_ui::theme::window_theme`). Each clipped
container or extra stack layer also costs a full-window mask: rows do not clip (long names
are cut with "…" from an estimate of the width), and the code block does not clip (lines are
cut to the panel width).

Limit of the engine: in a maximised window, scrolling stays around 50 frames per second
(about 20 ms per frame), below the 60 required, with the software renderer imposed by
ADR 0014. The remaining cost is tiny-skia's: the sidebar and preview backgrounds and the title
bar are still quads, redrawn for every damaged rectangle. This lot does not change the engine.
The question of a GPU renderer (wgpu on the AMD chip) is for the author, as a revision of
ADR 0014: ADR 0018 (lot D-02) renders Evidence with wgpu on the AMD chip, and keeps tiny-skia
when there is none. Its measurements are in the ADR.

`cargo test --release -p evidence frame_cost -- --ignored` writes the headless cost of a frame
(view, layout, render) to `target/tmp/frame_cost.txt`.

## Comparing with the design board

1. Render the design board once, from a copy of `docs/design/planches/Fichiers.dc.html` saved as
   `board.html`: replace `/_blob/5a8a…` with `docs/design/images/sherlock-tete.png`, drop the
   `support.js` line, then
   `chromium --headless --disable-gpu --hide-scrollbars --window-size=1440,900 --screenshot=board.png board.html`.
   Crop the window: `(70, 64)` to `(1370, 740)`, 1300 × 676.
2. `cargo test -p evidence window_renders_headless` (see `scenarios.rs`) writes
   `target/tmp/evidence-tiny-skia.png`, at scale 2: the same folder as the design board (a git repo
   with a modified `src`, a new `Dockerfile`, an ignored `target`), Dockerfile selected, menu
   and submenu open where the design board has them. Scale it down to 1300 × 676.
3. Put the two side by side. The pair of this lot is in `docs/evidence/`.

The context menu was also checked in a real window, in an isolated Xephyr (`Xephyr :7 -screen
1300x676`), Evidence started with `DISPLAY=:7`, temporary `HOME`/XDG directories and neutral
fake applications, the pointer driven by XTest on `:7` only: `docs/evidence/menu-xephyr.png`
(menu open), `open-with-xephyr.png` (submenu open) and `open-with-xephyr-2s.png` (the same
two seconds later, pointer still).

On the author's laptop: `cargo run --release -p evidence -- <a git project>`, then compare
with the design board at 1440 × 900 (the window is 1300 × 676, as on the design board).

On the GPU (ADR 0018), the same capture rendered by wgpu on the AMD chip
(`ICED_TEST_BACKEND=wgpu` with the variables of ADR 0018): the menu and its submenu are drawn
whole, over the design board's blurred shadow.

![Context menu and submenu rendered on the GPU](evidence/menu-gpu.png)

## Gaps with the design board

- No grid or column views: list only.
- No drag and drop of files, inside Evidence or to other applications. No renaming of several
  items at once.
- No "Ask Sherlock" button, Sherlock bubble, "Build the image" or "Run in a sandbox"
  buttons, no Dev section (Docker volumes, sandboxes): out of this lot's scope.
- « Ouvrir avec » is wider than the design board's submenu (280 instead of 216): application names
  and the "always" switch. The design board's « Éditeur » entry is the list of installed
  applications; its « Bac à sable » entry is out of scope.
- The open submenu entry uses the selection token at 0.26 (the design board has 0.30; see
  `docs/sherlock-ui.md`).
- A selected row's git badge sits on the darkest background: the design board's veil would fall
  under 4.5:1 contrast on the selection.
- The search field has no clear button. Column header letter spacing is not supported by iced.
- The sort arrow next to the sorted column is an addition, and so are Copier and Couper in
  the context menu.
- The design board has no Devices section: its entries use the sidebar's style, with an eject
  button in the style of sherlock-ui's icon buttons.
- No board draws the menu on the background with « Trier par » and « Vue », nor greyed
  entries: they take the style of the other entries and of a disabled control.

## Limits

- No folder watching: the list reloads after each operation, with F5 or Ctrl+R.
- The clipboard is internal: copy and cut between Evidence and another application are not
  shared (the path is copied to the system clipboard with Ctrl+Shift+C).
- Copy progress is a message in the status bar, without a percentage; a copy cannot be
  cancelled.
- The trash handles the home trash only: a file on another disk is refused with a message.
  `directorysizes` is not maintained yet (the specification makes it optional).
- Encrypted volumes show locked; unlocking them is not done yet.
- File types come from names (`globs2`); content sniffing (`magic`) is not done.
- Application icons are looked up in hicolor and pixmaps only, not in the current icon theme.
  Applications with `Terminal=true` are started directly, not in a terminal.
- Long names are cut from an estimated character width, not measured text.
- Accessibility: iced 0.14 exposes nothing to screen readers (ADR 0014).
- Left for later, from the second review: `type_of` (a walk over the `globs2` patterns, about
  0.3 ms in a debug build) still runs in `update` when the « Ouvrir avec » submenu opens; moving a
  folder across disks drops the sockets and devices it contains (with the "left aside"
  message); a dark trace of the menu shadow was seen under the menu in Xephyr.

## Tests

`just verify` runs them without a screen, on temporary folders. The trash, the XDG
directories and `mimeapps.list` used by the tests are in the temporary folder, never the
user's; no test calls the real UDisks.

- `scenarios::the_files_show_the_icon_of_their_type` (lot E-16b): a MIME database and a
  hicolor theme of the bench; a PDF, a text, a C source (through `text/plain` to
  `text-x-generic`) and a `.desktop` file find their icon, an MP3 without one shows the music
  glyph; SherlockOS's theme wins where it has the icon (the text, the music folder), the others
  answer where it has none (the PDF), and a folder it lacks stays drawn, even when another
  theme has one; captures `target/tmp/types-{grid,list}-{1366,720}-tiny-skia.png`.
- `tags::tests` (the names kept and checked, the tags on the attribute or in the file) and
  `scenarios::a_colour_tag_is_given_shown_and_taken_away` (lot E-18): two tags given from the
  menu's dots, read back from the file and with the folder, drawn in the grid and the list,
  dark and light, at 1366 × 768 and 720 × 460 (`target/tmp/tags-*`), then taken away.
- `scenarios::the_tags_are_searched_filtered_and_renamed` (lot E-18b): the sidebar's red
  finds a red file two folders down, the token keeps a folder's red item, a colour renamed
  keeps its file's tag; captures of the sidebar, dark and light, at 1366 × 768 and 720 × 460
  (`target/tmp/tags-sidebar-*`).
- `scenarios::the_folders_are_filled_with_their_face` (lot E-16): the faces of the folders of
  xdg-user-dirs, the folders filled in the grid and the list; captures
  `target/tmp/folders-{grid,list}-{1366,720}-tiny-skia.png`.
- `ops`: copy (with links), named pipes recreated and never read, names that are not UTF-8,
  modification times kept, a failed copy that leaves nothing, no-replace rename, duplicate and
  name conflicts, folder into itself, move and refused move, rename and invalid names, new
  folder.
- `trash`: put and restore (folder recreated), two items with the same name, refused restore,
  emptying only the listed items, long names, orphan items, the deletion date from the record,
  path encoding.
- `git`: porcelain v2 parsing (renames, spaces, root prefix, whole ignored folder), a real
  repository, and a trapped repository that must run nothing.
- `listing`, `preview` (named pipe never opened, image decoded, broken image), `places`,
  `clock`, `icons`, `devices` (filtering, internal data partitions, naming, kinds, free space
  and errors from UDisks2 objects recorded with `busctl --json`, made anonymous, plus a USB key,
  an SD card and a LUKS disk in the same format).
- `scenarios`: keyboard navigation, copy/cut/paste and conflicts, rename and new folder, trash
  with restore and confirmed emptying, context menu from the keyboard, devices through a fake
  source, « Ouvrir avec » with fake applications and a default written to a temporary
  `mimeapps.list`, a headless capture of the window, double clicks on a selected or
  unselected item, slow clicks and clicks on two items, and captures of the title bar in
  `target/tmp/evidence-header-dark.png` and `-light.png` with the icon in its badge.
- The menu (lot E-01): its entries on an item, on several items and on the background, Coller
  greyed then not, the keyboard passing over greyed entries, « Trier par » and « Vue », a right
  click with the menu open, unfolding and folding back, the submenu on the left near the right
  edge, and captures in `target/tmp/evidence-menu-selection-dark-tiny-skia.png`, `-light-`,
  `evidence-menu-background-dark-` and `-light-` (« Trier par » open), and
  `evidence-menu-opening-` (halfway through unfolding).
- `selection` and its scenarios (lot E-01): clicks with Ctrl, Shift and both, ranges from the
  anchor, Shift and the arrows, select all, the lasso (threshold, rows crossed, Ctrl, the
  scroll at the edges, release, none from a row), Delete and F2 on several items,
  and captures of two selected runs in `target/tmp/evidence-selection-dark-tiny-skia.png` and
  `-light-` with pixels checked: no seam inside a run, rounded corners at its ends only.
- `a_press_on_an_item_takes_it_and_the_background_lassoes` and
  `without_drag_and_drop_a_press_on_an_item_never_lassoes` (lot E-21): in the list, a press on
  a row, on its name or in its date's column, then a move, sends a drag of that item to a thread
  of the test, never a lasso; the selection whole from one of its items, an item outside it
  alone, a slip under the threshold nothing, a plain or Ctrl press without a move acting on the
  release, Ctrl and Shift presses adding to what is dragged; the background under the rows
  lassoes; a tile of the grid and a line of the columns are taken, the grid's background
  lassoes; without a thread, a press on a row selects it alone. Both failed before the lot.
- `log_file` (lot E-21): the log's place in the state folder, kept from one start to the next,
  readable by its owner only, moved aside past its size, at a start as along the way.
- `sherlock_ui::animated`: the hover fade, and a reused row that starts from rest;
  `sherlock_ui::component`: no hover on a disabled control.
- `mime-apps`: see `docs/mime-apps.md`.

- **Menus in the bar** (`tests/menubar.rs`, `menubar.rs`): on a private bus with a fake
  registrar, the menus registered at `/MenuBar`, read as the bar reads them (the five menus,
  the favourites under « Aller »), « Nouveau dossier » clicked coming back as its command, a
  disabled « Copier » doing nothing until a selection enables it, which sends `LayoutUpdated`;
  without a registrar, the menus are only exported. The entries follow the state, and a layout
  carries labels, check marks and shortcuts.

## Theme

Evidence reads the theme of the appearance file before its first frame, then follows it live
and fades from one theme to the other (D-05b, see
"Following the theme" in `docs/sherlock-ui.md`): its iced theme is `window_theme()`, read again
at every redraw, and its view reads `color::palette()`. The capture test also writes
`target/tmp/evidence-light-tiny-skia.png`, to compare with the light Files board,
`docs/design/planches-clair/FichiersClair.dc.html`.

![Evidence in the light theme](evidence/evidence-light.png)

## Installing

`just install-evidence` builds Evidence in release and installs it for the user, without root:
`~/.local/bin/evidence`, and `desktop/evidence/evidence.desktop` in
`~/.local/share/applications` (or `$XDG_DATA_HOME/applications`) with that absolute path in
`Exec`, quoted as the desktop entry specification asks (a home folder with a space works), so
that it starts even when `~/.local/bin` is not in the `PATH` of the session. It takes the build
from `$CARGO_TARGET_DIR` when that variable is set. The dock
then pins it in place of the file manager of another desktop (`docs/dock.md`), and the launcher
lists it. The packages of the OS will install both in `/usr`.

## Manual procedure

On the author's laptop, Plasma X11:

1. `cargo run --release -p evidence -- <a git project>`. Check the list, the git badges, the
   branch, the preview of a text file and of an image.
2. Hover rows and buttons (150 ms fade), move with the arrows (the highlight glides), open a
   folder (rows rise and fade in), right-click (the menu scales in), hover « Ouvrir avec ».
3. In a scratch folder: copy, cut, paste, Ctrl+D, F2, Ctrl+Shift+N, Delete, then the trash:
   restore, then empty (the question appears; Escape cancels).
4. Right-click a text file, hover « Ouvrir avec »: the editors installed on the laptop are
   listed with their icon. Turn on "Toujours ouvrir ce type ainsi", pick one: it opens, and
   `~/.config/mimeapps.list` gains it under `[Default Applications]` (back the file up first;
   the other lines stay as they were). Enter on another file of the same type opens it with
   that application. « Autre application… » lists every application, with a search.
5. Plug in a USB key: it appears under Appareils. Click it: Plasma's polkit agent may ask for
   the password, then the key opens. Right-click: « Démonter », « Éjecter ». Click the eject button:
   the key disappears from the list and the status bar says it can be removed. With a file of
   the key open in another program, « Démonter » shows the "busy" message.
6. `RUST_LOG=evidence=info cargo run --release -p evidence -- --measure <folder of 5,000
   files> --maximized` and read the three `measure:` lines.
