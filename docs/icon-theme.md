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
let lookup = icon_theme::Lookup::new(&data, Some(&home), theme.as_deref())
    .context("Applications");                                   // optional
let file = lookup.find("kitty", 30, 2);                         // Option<PathBuf>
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

- `session_lookup(data_dirs, home, user)` (lot UI-13): what the session's programs use.
  SherlockOS's theme first, then the user's theme `user` and what it inherits, then `hicolor`
  (`Lookup::first` puts a theme before the chain without following its own `Inherits`). Without
  a chosen theme: SherlockOS's and what its index inherits. Not installed, it is skipped and
  everything is found as before.

## SherlockOS's theme

Made by `just icons` in `target/icons/sherlockos/` from the sources of `assets/icons/source/`,
installed as `<data dir>/icons/SherlockOS` (`install.sh` of the session puts it in
`/usr/local/share/icons`, the package `sherlockos-themes` in `/usr/share/icons`), lot UI-13. Only
the sources are committed (lot UI-13d): the package makes the theme at its build, and the tests
that need it make what they need. A freedesktop theme: `apps`
(`Applications`: the applications, `view-app-grid`, and the pages of Control Room, `cr-*`),
`places` (`Places`), `mimetypes` (`MimeTypes`) and `status` (`Status`: `avatar-default`), each at 16, 24, 32, 48, 64,
128, 256 and 512 pixels, at scale 1 and 2 (`48x48@2`), and `scalable`. Its index `Inherits`
Adwaita, then breeze, then hicolor, for the programs that read it themselves; the session's own
put the user's theme right after it instead. The names it is to hold are in
`icon_theme::sherlockos::CONTEXTS`: a name without a picture yet falls back to the themes after
it.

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
is not square, is refused. 114 names are expected and all 114 have their picture, which a test
checks. The second lot of the author (the `cr-*` pages, four folders, `text-markdown`,
`application-json`, `image-svg+xml`, then `application-x-appimage`, `text-calendar` and
`application-x-sqlite3`) comes from his originals of 1254 pixels with a margin. His third lot
redraws the 23 documents (the `mimetypes` sheets) with a thin slate outline, so that they stay
visible on the light desktop at 16 and 24 pixels (`board-small.png` below); its removable drive
was not taken, the first one stays.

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

The theme indexes are parsed once in `Lookup::new`; the icon files are looked for with one
`stat` each at every `find`. A program that shows the same icon often caches the answer (the
launcher does, by icon name).

## Tests

`cargo test -p icon-theme`, on a fake theme written in a temporary folder: the chosen theme
before its parent before `hicolor` before `pixmaps`, a loop of `Inherits`, an exact size before
a closer one, the `@2` folder at scale 2, a scalable folder's range, the closest fixed size, a
context narrowing the folders, theme names and folders climbing out refused, absolute names, names with an extension, `$HOME/.icons` first, a
missing theme, and the user's theme from GTK then from Plasma.

`tests/sherlockos.rs`: the sources have the pixels of `pixels.txt`; one icon of each family is
made at two sizes, with its sides, the same bytes twice, its index the one `index_theme`
writes; and with that theme installed each name resolves in it first, at 48 @2 and at a size past the fixed ones (its SVG); a
missing one falls back to the user's theme (the trash), then to hicolor (the terminal).

## Limits

- No `icon-theme.cache`: the files are looked for directly.
- No XPM.
- Evidence still has its own copy for the applications of « Ouvrir avec » (see above).
