# icon-theme

`desktop/icon-theme` finds the file of an icon from its name (the `Icon` key of a desktop
entry), as the freedesktop Icon Theme specification describes it. It is meant for every
program of the desktop that shows icons: the launcher since D-22b, the dock since D-03, the
bar's notification area, the Applications view, and Evidence since UI-13 (and for the file
types and the folders since E-16). It depends on the standard library only (the generator below adds `image`,
behind the feature `render`).

## API

```rust
let data: Vec<PathBuf> = dirs.data().cloned().collect();       // $XDG_DATA_HOME first
let theme = icon_theme::user_theme(&dirs.config_home);          // GTK's, else Plasma's
let apps = icon_theme::session_lookup(&data, Some(&home), theme.as_deref())
    .context("Applications");                                   // SherlockOS, hicolor, user's
let file = apps.find("kitty", 30, 2);                           // Option<PathBuf>
let types = icon_theme::sherlockos::lookup(&data, Some(&home)).context("MimeTypes");
let names = ["text-x-python", "text-x-generic"];                // MimeDb::icon_names
let file = icon_theme::sherlockos::find_first(&types, names, 64, 2); // …else `unknown`
```

- `Lookup::new(data_dirs, home, theme)` reads the `index.theme` of the chosen theme, of the
  themes it inherits from (depth first, in the order of `Inherits`), and of `hicolor`, which
  always comes last. A theme that is not installed is skipped; a loop of `Inherits` ends. A
  theme name or a `Directories` entry holding `..` or starting with `/` is refused: the lookup
  never leaves the base folders.
- `context(name)` keeps only the folders of that `Context`: an application icon is then looked
  for in some forty folders instead of the eight hundred of `hicolor`.
- `find(name, size, scale)` returns the file. An absolute name is taken as it is when the file
  exists; a name written with its extension (`kitty.png`) is looked up without it; a name with a
  `/` in it finds nothing.
- `user_theme(config_home)`: `gtk-icon-theme-name` of `gtk-3.0/settings.ini` (then `gtk-4.0`),
  which Plasma writes too, else `Theme` in the `[Icons]` group of `kdeglobals`.
- `Lookup::only(data_dirs, home, theme)`: that theme alone, without what it inherits, `hicolor`
  or the last resorts.
- `probes()`: the disk accesses the lookup and its copies made (folders listed, times of change
  read, absolute paths checked), for the tests.

### Which icons come from where (lot E-20)

The desktop draws its own file types, places (folders, drives, the trash), actions and states:
those come from **SherlockOS's theme alone**, never from another theme, even installed.
Only the **applications'** icons may come from elsewhere: `hicolor`, where an application
installs its own icon, then the theme of its desktop when only that theme draws it (on Plasma,
Dolphin, Kate, Konsole and KCalc install no icon of their own: breeze has them), the base
folders and `pixmaps`, an absolute path, or a tray item's own folder (`IconThemePath`).

- `sherlockos::lookup(data_dirs, home)`: SherlockOS's theme alone. Evidence's file types and
  folders, the dock's trash and downloads.
- `sherlockos::find_first(lookup, names, size, scale)`: the first of `names` the theme has (a
  type's own icon, the types it derives from, its generic family as shared-mime-info's
  `generic-icon` or `text-x-generic`, `image-x-generic`, `package-x-generic`…), else
  `unknown`. A rare type thus shows SherlockOS's generic sheet, not breeze's drawing of it.
- `session_lookup(data_dirs, home, user)`: the applications' icons in the bar, the dock, the
  launcher, the Applications view, the notifications and Evidence. SherlockOS's theme first,
  then `hicolor`, then the user's theme `user` and what it inherits, then the base folders and
  `pixmaps` (`Lookup::first` puts SherlockOS before the chain without following its
  `Inherits`). `hicolor` comes before the user's theme so that an application shows its own
  icon rather than the theme's drawing of it (breeze redraws Firefox's). Only with the
  `Applications` context, or for a tray item: Evidence's types and folders, the dock's places,
  the notifications' states never use it. Before this lot, Evidence looked its types up in it,
  and in a Plasma session the user's theme is breeze: a type SherlockOS's theme lacked showed
  breeze's drawing of it.

Both at once, rather than one of them: the index of the theme names `hicolor` alone
(`Inherits=hicolor`, which the specification requires last anyway), for the programs that read
it themselves; and the session's programs never follow `Inherits` of SherlockOS's index, so that
an index installed before this lot (which named Adwaita and breeze) brings no other theme back,
and the generic icon of a family is chosen inside SherlockOS's theme, which no index can say.

## SherlockOS's theme

Made by `just icons` in `target/icons/sherlockos/` from the sources of `assets/icons/source/`,
installed as `<data dir>/icons/SherlockOS` (`install.sh` of the session puts it in
`/usr/local/share/icons`, the package `sherlockos-themes` in `/usr/share/icons`), lot UI-13. Only
the sources are committed (lot UI-13d): the package makes the theme at its build, and the tests
that need it make what they need. A freedesktop theme: `apps`
(`Applications`: the applications, `view-app-grid`, and the pages of Control Room, `cr-*`),
`places` (`Places`), `mimetypes` (`MimeTypes`) and `status` (`Status`: `avatar-default`), each at 16, 24, 32, 48, 64,
128, 256 and 512 pixels, at scale 1 and 2 (`48x48@2`), and `scalable`. Its index `Inherits`
hicolor alone (lot E-20, above). The names it is to hold are in
`icon_theme::sherlockos::CONTEXTS`: a name without a picture yet falls back to the generic icon
of its family (`find_first`), or for an application to hicolor.

Its pictures are made, never drawn by hand: one source per icon, `assets/icons/source/<name>.png`,
a square on a transparent ground (1024 pixels, or any side from 512 to 4096, with or without a
margin: the drawing is measured), named after the freedesktop name (`folder-documents.png`),
with `<name>.svg` beside it when there is one. The sources are drawn edge to edge; `just icons`
leaves them as they are and first brings each drawing (what is not transparent) to the room of its
family on the grid of the theme, centred, as macOS sizes its icons on a canvas of 1024
(`sherlockos::Family`, lot UI-13b), so that they look the same size side by side:

| Family | Icons | Room |
| --- | --- | --- |
| Rounded square | the applications, `view-app-grid`, the pages of Control Room (`cr-*`) | 824 × 824 |
| Folder | `folder*`, `user-home`, `user-desktop` | 880 wide |
| Sheet | the file types | 720 × 880 |
| Object | the drives, the media, `network-server`, the trash | 820 × 820 |
| Round | `avatar-default` | 900 × 900 |

An SVG source (the applications') is placed the same way, in a new root. Then each picture is
reduced to every size, at scale 1 and 2 (Lanczos, then a light unsharp mask up to 64 pixels, where
a reduced picture blurs), compressed as much as the PNG encoder can, and `index.theme` is written;
the result goes to `target/icons/sherlockos`. 512 has no scale 2: it would be the source itself, 27 MB for the theme,
and nothing shows an icon that big. `icon-sizes report` prints each drawing and where it goes;
`icon-sizes board` draws the board below. A source whose name the theme does not expect, or that
is not square, is refused. 121 names are expected and all 121 have their picture, which a test
checks. The second lot of the author (the `cr-*` pages, four folders, `text-markdown`,
`application-json`, `image-svg+xml`, then `application-x-appimage`, `text-calendar` and
`application-x-sqlite3`) comes from his originals of 1254 pixels with a margin. His third lot
redraws the 23 documents (the `mimetypes` sheets) with a thin slate outline, so that they stay
visible on the light desktop at 16 and 24 pixels (`board-small.png` below); its removable drive
was not taken, the first one stays.

**The fifth lot** (lot E-20b): six sheets in the style of `application-pdf`, each with its badge,
for common files that showed `unknown` or a blank sheet: `application-x-qemu-disk` (a disk of a
virtual machine, `.qcow2`), `application-x-bittorrent` (`.torrent`), `application-pgp-encrypted`
(`.gpg`, `.pgp`), `x-office-address-book` (a contact card, `.vcf`), `message-rfc822` (a mail
saved, `.eml`) and `application-epub+zip` (a book, `.epub`). Taken as the author drew them, the
theme only reduces them. Their aliases (`sherlockos::ALIASES`): the disks of VirtualBox and
VMware (`.vmdk`, `.vdi`, `.vhd`, `.vhdx`, under shared-mime-info's names and their aliases) and
macOS's disk images (`.dmg`) take QEMU's disk; `application-pgp` the encrypted file; and
`text-vcard`, `text-x-vcard`, `text-directory` the contact card: a contact card is `text/vcard`,
which derives from `text/plain`, so without them its type's own name missed and its parent's
generic sheet came before its family's. A `.gpg` or a `.pgp` is also a key or a signature for
shared-mime-info, at the same weight: the first pattern of its database wins (the encrypted file
on Debian's 2.4), and a key keeps `application-pgp-keys`.

![Before: unknown or a blank sheet](evidence/types-before-e20b.png)
![After: each file with its badge](evidence/types-after-e20b.png)

**The sixth lot** (lot E-20d): `sherlock-app`, the tile of Sherlock's application (his head on a
blue rounded square, as `evidence` and `control-room`), in `apps` and the squircle family: its
desktop entry names it, and hicolor keeps Sherlock's drawing under the same name for a session
without SherlockOS's theme (`docs/sherlock-ui.md`). The six other pictures of the lot are
interface icons of sherlock-ui, not of the theme.

**The developer's files** (lot UI-13e): the author's fourth lot, 40 icons on the same sheet,
each with a badge: a language, a format or a tool (Java, `.class`, `.jar`, Kotlin, Gradle,
Maven, Rust, C, C++, headers, Go, C#, the shell, Make, CMake, WebAssembly, patches, logs,
JavaScript, TypeScript, JSX, TSX, CSS, SCSS, Vue, Svelte, Python, PHP, Ruby, SQL, YAML, TOML,
XML, CSV, Jupyter, `.env`, lock files, Git's files, certificates, keys). Each is named after
its shared-mime-info type (`text-x-java`, `application-x-yaml`…), and the theme links the other
names of the same type to it (`sherlockos::ALIASES`: `application-yaml`, `text-x-python3`,
`text-x-c`, `application-javascript`, `text-x-sh`…), in every folder (`make::link_aliases`).
The types shared-mime-info lacks are SherlockOS's own, given by `mime_apps::mime`'s patterns
(`SHERLOCKOS_GLOBS`, read after the database's): `application/x-typescript` (`*.ts`, above
MPEG-TS; `*.mts` stays a video), `text/tsx` (above Tiled's tilesets), `text/jsx`, `text/x-vue`, `text/x-svelte`,
`text/x-dotenv` (`.env`, `.env.*`), `text/x-lock` (`*.lock`, `package-lock.json`),
`text/x-gitignore` (`.gitignore`, `.gitattributes`, `.gitmodules`), `application/x-pem-key`
(`*.key`, above Keynote's). Evidence names a file's icon after its type (lot E-16b), so a `.py`, a `pom.xml`, a
`Makefile`, a `.env` or a `.key` take theirs. The traced logos are credited in
`THIRD_PARTY.md`.

The rounded squares are then cut again with the continuous corners of the desktop (lot UI-13c,
`sherlock_ui::corner`, `CORNER_SMOOTHING`): the author drew circular arcs. The radius of each is
measured where its diagonals cross half coverage (an arc of radius `r` crosses at `r (1 − 1/√2)`
from the corner), and the superellipse of the same apparent radius replaces the arc. Each pixel
of a corner takes the colour of the point of the old shape as far from its edge, on the same ray
from the centre, over the outer 40 pixels (`WARPED`, the shift fading out over that band): where
the new corner goes past the old one it is filled with the colour of the edge, and the rim, the
light and the gradient follow the new edge; deeper, the drawing stays in place. The edge is
anti-aliased from the exact distance to the new shape. A shape that is not a rounded square (its
sides not drawn, or corners as big as a disc's) is left as drawn. The rounded rectangles of the
SVG sources become paths with the same corners. `icon-sizes corner <source> <output>` draws a
corner before and after:

![A corner of Evidence before and after, enlarged three times](icon-theme/corner-evidence.png)
![A corner of the network page, its gradient kept](icon-theme/corner-cr-network.png)

**The sources** (lot UI-13d) went once through `oxipng` 9.1.5 (`-o 4 --strip safe`), a lossless
optimization: 59 MB became 42 MB, their pixels the same. `assets/icons/source/pixels.txt` records
the SHA-256 of each source's pixels (`just icons-manifest` writes it again after a source is
added or changed), and a test checks the sources against it; the theme made from the optimized
sources is the one made before, byte for byte. Zopfli (`-Z`) saved 0.2 % more for a hundred times
the time: not used.

![Every icon at 64 and 32 pixels, on the dark and the light desktop](icon-theme/board.png)

At 24 and 16 pixels (`board-small.png`): the rounded squares, the folders and the objects
read; on the sheets, the badges (PDF, script, font, package, executable) blur at 16, and the
blank sheets (`text-x-generic`, `unknown`) barely stand out on the light desktop. Drawings made
for 16 and 24, as macOS has, would fix it.

![The same at 24 and 16 pixels](icon-theme/board-small.png)

## Lookup

As `FindIcon` in the specification, without the cache file:

1. In each theme of the chain, `LookupIcon`: the first folder whose size matches exactly
   (`DirectoryMatchesSize`: the same `Scale`, the size within `Fixed`, `Scalable` or
   `Threshold` bounds) wins; else the folder at the smallest `DirectorySizeDistance`, in device
   pixels (size times scale), the first one written between equals. `ScaledDirectories` are
   read with `Directories`.
2. Then the base folders themselves (`$HOME/.icons`, `<data dir>/icons`) and every
   `<data dir>/pixmaps`.

Base folders: `$HOME/.icons`, then `icons` in each data directory. In each folder, `png` then
`svg`. XPM is left out: nothing in the desktop draws it.

The theme indexes are parsed once in `Lookup::new`. Each folder of a theme is listed (one
`stat` for its time of change, one `getdents`) the first time a lookup looks in it, and every
answer is kept by name, size and scale (4096 at most), so that asking again reads nothing (lot
E-20). Before, each `find` made one `stat` per folder of the context, per base folder and per
extension until a match: a type absent from SherlockOS's theme walked its folders, then
Adwaita's and breeze's, then hicolor's, several times per type (its own name, its parents',
its generic one). The copies of a lookup share what it read; `context` and `first` start
afresh. An icon installed while a program runs: once `RECHECK` (5 s) has passed, the next
lookup reads the time of change of each folder listed, lists again those that changed and
forgets the answers.


## Measures (lot E-20)

`icon_bench::measure_type_icons` in Evidence (ignored by default) opens a folder of 200, then
2000, files of 80 types common and rare on the headless bench, with the themes of a session
with Plasma: SherlockOS's, Adwaita 48, breeze 6 (`kf6-breeze-icon-theme`), hicolor and
the system's shared-mime-info, breeze chosen in GTK's settings:

```sh
EVIDENCE_ICON_BENCH=<data folder with mime/ and icons/> EVIDENCE_ICON_BENCH_OUT=<folder> \
    cargo test -p evidence --lib icon_bench -- --ignored --nocapture
```

`EVIDENCE_ICON_BENCH_NAMES=debian.qcow2,contact.vcf,…` captures a folder of those files instead
(lot E-20b: the captures of the fifth lot, with the theme made before and after it).

On the WSL machine of the lots, debug build, warm disk cache, the median of three runs (the
time of the same folder without any icon theme taken off, to keep the icons' share):

| | Before | After |
| --- | --- | --- |
| Icons from another theme, 200 files | 95 (breeze) | 0 |
| Icons' share of the folder's opening, 200 files | 110 ms | 50 ms |
| Icons' share of the folder's opening, 2000 files | 500 ms | 50 ms |
| Disk accesses per icon looked up the first time (`stat`, `getdents`) | 54 | 2.1 |
| Disk accesses for a name asked again of the same lookup | 54 | 0 |

The accesses were counted with `strace -c`, the run with the themes less the run without. A
cold disk cache, as at the first window of a session, makes each access dearer, which is where
the delay the author saw came from. The pictures were already read and decoded off the
interface thread, the family's glyph shown meanwhile; they are now decoded once per file
rather than once per type.

Before, then after, a folder of common and rare types:

![Before: breeze's icons for half the types](evidence/types-before-e20.png)
![After: SherlockOS's only, its generic icon of the family where it has none of its own](evidence/types-after-e20.png)

## Tests

`cargo test -p icon-theme`, on a fake theme written in a temporary folder: the chosen theme
before its parent before `hicolor` before `pixmaps`, a loop of `Inherits`, an exact size before
a closer one, the `@2` folder at scale 2, a scalable folder's range, the closest fixed size, a
context narrowing the folders, theme names and folders climbing out refused, absolute names, names with an extension, `$HOME/.icons` first, a
missing theme. Lot E-20: with fake Adwaita and breeze themes holding the icon, and an old index
of SherlockOS's naming them, a type takes SherlockOS's generic icon, else its `unknown`, and an
application keeps hicolor's (`a_type_takes_sherlockos_generic_icon_never_another_themes`); the
disk accesses are counted, not timed: each folder read once, nothing for an answer known, a
folder that changed read again (`the_disk_is_read_once_per_folder_and_never_for_an_answer_known`).

`tests/sherlockos.rs`: the sources have the pixels of `pixels.txt`; each type of the fifth lot
takes its icon, by its type and, with shared-mime-info on the machine, by its file's name
(`the_fifth_lot_types_find_their_icons`, lot E-20b); one icon of each family is
made at two sizes, with its sides, the same bytes twice, its index the one `index_theme`
writes; and with that theme installed each name resolves in it first, at 48 @2 and at a size past the fixed ones (its SVG); a
missing place takes SherlockOS's generic folder, never the other theme's, and a missing
application hicolor's (the terminal).

## Limits

- No `icon-theme.cache`: the folders are listed instead, once each.
- No XPM.
- Evidence still has its own copy for the applications of « Ouvrir avec » (see above).
