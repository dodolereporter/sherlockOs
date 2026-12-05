# sherlock-ui

`desktop/sherlock-ui` is the visual library of the desktop: the only place where colors, sizes,
fonts and interface texts are written. Lot D-01 fills it from the Visual identity section of
`docs/identity.md` and from the design boards, which are authoritative for the appearance. The
toolkit is iced 0.14 (ADR 0014), rendered on the AMD chip or in software (ADR 0018).

## Two layers

| Layer | Modules | Depends on |
| --- | --- | --- |
| Tokens | `color`, `metrics`, `motion`, `strings`, `typography`, `icon`, `app_icon`, `logo`, `window`, `decorations`, `click`, `gpu` | Nothing |
| iced | `theme`, `component`, `focus` | iced 0.14, behind the `iced` feature |

The gallery is not in the library: it lives in `examples/gallery/` and its tests include it.
The shell programs compile neither it nor its sample texts.

The `iced` feature is on by default, because every shell program wants it. The compositor,
which only reads tokens, turns it off with `default-features = false` and does not compile
iced. iced is compiled with both renderers, wgpu and tiny-skia: see Renderer.

## Renderer (D-02)

A program chooses its renderer first thing in `main`, before any thread exists (ADR 0018):

```rust
let renderer = sherlock_ui::gpu::Choice::detect();
// SAFETY: first statement of `main`, no other thread exists yet.
unsafe { renderer.apply() };
```

`Choice::detect` reads `/sys/class/drm` (never `lspci`, which wakes a sleeping card) and the
Vulkan loader's folders. It looks for the chip that drives the screen (`boot_vga`, or the only
chip). If its kernel driver is one the shell renders on, it renders with wgpu on Vulkan, the
loader seeing only the manifests of that chip's driver (`VK_DRIVER_FILES`, 32-bit ones left
out): `amdgpu` with RADV (`radeon_icd*`), `i915` or `xe` with ANV and HASVK (`intel_icd*`,
`intel_hasvk_icd*`), NVIDIA's own driver with `nvidia_icd*` (lot UI-09). A dedicated card that
does not drive the screen is never asked anything, nor is a second chip of the same family
(an APU and a Radeon card: RADV would open both). It also unsets `VK_ADD_DRIVER_FILES`,
`__NV_PRIME_RENDER_OFFLOAD` and `DRI_PRIME`, and sets Mesa's
`vk_wsi_force_bgra8_unorm_first=true`, for 8-bit alpha (see ADR 0018).

Otherwise (no chip, nouveau, a virtual GPU, two chips of one family, the driver missing) it
renders with wgpu on Mesa's Vulkan driver on the processor, lavapipe (`lvp_icd*`), when it is
installed: the glass stays translucent, the corners round, and the panels and menus animate
(`Choice::Vulkan` with `software: Some(reason)`). Only without lavapipe does it fall back to
tiny-skia, whose buffers (softbuffer, `XRGB8888`) have no alpha: there, every glass of the
palette is laid over the theme's desktop color (`color::set_opaque_glass`, set by
`surface::Shadowed` when it sees the software renderer), so that the bar and the bubbles show
their color over the desktop instead of a mix with black; the corners outside the rounded
surfaces stay black, and the panels open without animation.
`ICED_BACKEND` set by the user wins (`ICED_BACKEND=tiny-skia bar` forces software); set to
`wgpu`, it is kept and the Vulkan restriction still applies where it can. If wgpu finds no
adapter that can present, iced falls back to tiny-skia by itself.

`apply` must be the first statement of `main`, while the process has one thread: no thread
before it, and no `#[tokio::main]` or similar attribute on that `main`.

A command the program starts goes through `gpu::for_child(&mut command)`, which gives it back
the environment the program was started with, unset variables included.

Every program of the workspace that draws with iced must do this: sherlock-ui compiles iced with
wgpu, and Cargo enables it for all of them. The test `tests/renderer_choice.rs` walks the
workspace members that depend on iced, on `iced_exwlshell` or on sherlock-ui with its `iced`
feature, and fails if one of their `main` (binaries and examples) does not start with
`gpu::Choice::detect()` and `apply()`. Only wgpu's Vulkan backend is compiled (`wgpu-bare` and a
`wgpu` dependency with `vulkan` alone): even a forgotten choice cannot load an EGL library.

`surface::gpu_drawn()` tells which renderer drew the last `surface::Shadowed`: a program that
sizes a surface for a blurred shadow (the bar's menu) learns it from its first frame.

Tests always render with tiny-skia: `.cargo/config.toml` sets `ICED_TEST_BACKEND=tiny-skia`.
`ICED_TEST_BACKEND=wgpu cargo test` tries the GPU, on the most powerful adapter: not on the
reference laptop, it wakes the NVIDIA card.

## Tokens

All tokens are named by their role, in English like the rest of the code.

- **`color`**: backgrounds (`DESKTOP`, `DESKTOP_DISCS`, `SYSTEM_SCREEN`, `DEEPEST`, `WINDOW`,
  `TITLE_BAR`, `SIDEBAR`, `CARD`, `TERMINAL_BLOCK`), glass (`GLASS`, `MENU_GLASS`,
  `DOCK_GLASS`), lines and veils (`BORDER`, `MENU_BORDER`, `CARD_BORDER`, `DOCK_BORDER`,
  `SECONDARY_BORDER`, `DIVIDER`, `FIELD`, `HOVER`, `PRESSED`, `DISABLED`, `TOGGLE_OFF`,
  `SHADOW`, `MENU_SHADOW`), texts (`TEXT_PRIMARY`, `TEXT_SECONDARY`, `TEXT_TERTIARY`,
  `TEXT_LINE_NUMBER`, `TEXT_ON_ACCENT`, `TEXT_ON_CREAM`), accents (`ACCENT` and its hover and
  pressed shades, the four blues, `CREAM`, `AMBER`, `SALMON`), states (`SELECTED_ROW`,
  `ACTIVE_ENTRY`, `FOCUS_RING`). `Color` can lay itself over a background (`over`, sRGB blending
  like the browser and tiny-skia) and compute a WCAG contrast (`contrast`).
- **`metrics`**: top bar, window, panel, menu, button, toggle, field, card, focus ring, icons,
  dock, spacings by role (`GAP_TIGHT`, `GAP_ICON`, `GAP_INLINE`, `GAP_SECTION`, `GAP_ROW`,
  `PAGE_PADDING`) and durations. The ranges of the design (button from 28 to 36, radius from 8
  to 10, icon stroke from 1.6 to 1.7…) are checked at compile time.
- **`typography`**: families, sizes, weights, and the three font files to load.
- **`strings`** (added by D-20): shared interface texts. Abbreviated days and months, short
  date (« mar. 24 nov. »), time, percentage with the narrow no-break space, workspace label
  (« 1 · Code ») and the Sherlock menu entries (`strings::top_bar`). D-09 adds the names
  of the GTK and KDE color themes, « SherlockOS sombre » and « SherlockOS clair »
  (`strings::toolkit_theme`).
- **Top bar** (D-20): `color::TOP_BAR_GLASS` and `TOP_BAR_BORDER` (Main board, slightly
  lighter than `GLASS` and `BORDER`), `CHIP` and `CHIP_HOVER` for the workspace chips;
  `metrics::TOP_BAR_*`, `SHERLOCK_*`, `CHIP_*`, `STATUS_*`, `MENU_AVATAR`,
  `MENU_HEADER_PADDING`; `color::TOP_BAR_BUTTON_OPEN` (veil of an open bar button); icons `NetworkOff`, `SoundMuted`, `Battery`, `BatteryCharging`;
  `color::TRANSPARENT` for the background of a shell surface, `metrics::EVENT_COALESCE_MS`
  (150 ms) and `EVENT_COALESCE_MAX_MS` (500 ms) for merging bursts of system events.
- **`window`**: grab band and snapping of windows, set by D-17 for the compositor, and
  `SNAP_GAP`, the 8 px margin around snapped windows (D-18c1).
- **`decorations`** (D-08): the title bar the compositor draws for the applications that leave
  it their decoration: `INSET` (42: border, bar of 40, divider), title, pill and buttons taken
  from `metrics` and `typography`, `RESTORE_ICON`, `DOUBLE_CLICK` (400 ms), and `Colors::of`, the
  colors of a palette, those of the title bar of Evidence.
- **`click`** (Q-13): `DoubleClick`, a double click recognised in the state of the
  application, two presses on one target within `decorations::DOUBLE_CLICK` and
  `DOUBLE_CLICK_DISTANCE` (6 px). A widget's own detection is lost when iced rebuilds its tree.
- **`metrics::DESKTOP_DISC_GEOMETRY`**: position and diameter of the three wallpaper discs on
  the reference screen (Main board), added by D-11.

## Motion

The `motion` module, added by D-11, holds the physics of the animations: pure computation,
without iced, that the compositor already uses and that the shell will take up. Time is a
`Duration` counted from an origin chosen by the caller: an animation is computed at any
instant, with no state that advances frame by frame.

| Type | Role |
| --- | --- |
| `Spring` | Damped spring of mass 1: stiffness (`stiffness`) and damping (`damping`). `damping_ratio` gives the damping ratio. `solve(offset, velocity, t)` returns the offset and the velocity after `t` seconds, by the exact solution (underdamped, critical or overdamped) |
| `Animation` | A value driven by a `Spring` from `from` to `to`. `value(now)`, `target()`, `is_done(now, precision)`. `retarget(now, to)` changes target while keeping value and velocity: nothing jumps. `with_velocity` starts it moving, as a gesture lets it go (lot D-31) |
| `Fade` | Fade over a fixed duration, brisk start and gentle arrival (cubic). `value(now)`, `is_done(now)`. `retarget(now, to, duration)` restarts from the current value, for the share of the run that is left |

| Token | Value | Use |
| --- | --- | --- |
| `SNAP_SPRING` | stiffness 500, damping 33.5 (ratio 0.75, overshoot of 3 %) | Snap, maximize, restore of a window |
| `OPEN_SPRING` | stiffness 450, damping 34 (ratio 0.80, overshoot of 2 %) | Arrival of a dock icon, of a notification |
| `WINDOW_OPEN_SPRING` | stiffness 625, damping 50 (ratio 1.0, no overshoot) | Scale of a window as it opens in the compositor (D-34) |
| `PREVIEW_SPRING` | stiffness 700, damping 42 (ratio 0.79) | Snap preview |
| `DECORATION_SPRING` | stiffness 700, damping 53 (ratio 1.0, no overshoot) | Corners, border and shadow of a window that becomes maximized or fullscreen, or leaves it (D-18c1) |
| `OPEN_SCALE` | 0.92 | Scale of a window at the start of its opening, and of the preview that appears |
| `FADE` | 150 ms, the top of `metrics::HOVER_MS` | Fade of appearing and clearing, hovers |
| `WINDOW_OPEN_FADE` | 200 ms | Fade of a window opening (D-34) |
| `WINDOW_CLOSE` | 150 ms | A window closing: its last image shrinks to `OPEN_SCALE` and fades out (D-34) |
| `FRAME_RATE` | 60 | Frame rate to hold, animations included (`docs/overview.md`) |
| `GEOMETRY_PRECISION` | 0.5 px | Offset below which an animated geometry is settled |
| `SCALE_PRECISION` | 0.001 | Offset below which an animated scale is settled |

`docs/identity.md` only says springs and a slight overshoot: the stiffnesses and dampings
are choices of D-11, to review with the design. The `motion` tests hold them: overshoot
between 0.5 and 4 %, 90 % of the run in less than 150 ms, settled within 1 % in less than
300 ms, fade within the range of a hover. Their use in the compositor is described in
`docs/compositor.md`, section Animations.

## Fonts

Inter (variable version), Space Grotesk (variable version) and JetBrains Mono Regular are
embedded in `desktop/sherlock-ui/fonts/`, each with its OFL 1.1 license. They come from their
authors' repositories: Inter 4.1 (`rsms/inter`), Space Grotesk (`google/fonts`, file
`SpaceGrotesk[wght].ttf`), JetBrains Mono 2.304. The variable versions avoid one file per
weight; cosmic-text, the text engine of iced, applies the requested `wght` axis. The internal
name of variable Inter is "Inter Variable": that is the one in `typography::UI_FAMILY`. A
program loads them at start-up: `typography::FONTS` passed to `application(..).font(..)`.

## Theme and components

`theme::theme()` builds the iced theme on the tokens. Each component has its style function
by state in `theme`, and its constructor in `component`:

| Component | Constructor | Design board |
| --- | --- | --- |
| Primary, secondary button | `primary_button`, `secondary_button` | Reglages, Panneaux |
| Icon-only button | `icon_button(icon, label, message)` | Title bar of Reglages |
| Toggle 44 by 26, animated (UI-01) | `toggle(value, message)` | Reglages |
| Text field | `text_field` | Search of Reglages |
| Menu entry, shortcut, submenu, check | `menu_item(label, Trailing, message)`, `open` | Menus |
| Menu, separator | `menu`, `menu_separator` | Menus |
| Setting row, line between two rows | `setting_row(label, help, control)`, `divider` | Reglages |
| Section label | `section_label` | Panneaux, Main |
| Card, glass panel | `card`, `glass_panel` | Reglages, Panneaux |
| Texts | `body`, `description`, `title`, `icon` | All |
| Line cut with « … » (UI-01) | `ellipsis(text)` | All |
| Workspace chip (D-20) | `chip(label, active, message)` | Main |
| Sherlock button, logo (D-20) | `sherlock_button(open, message)`, `logo`, `logo_square` | Main, Menus |
| Top bar indicator (D-20) | `status(icon, value, tint)` | Main |
| Menu header (D-20) | `menu_header(title, subtitle)` | Menus |

The design boards are the files of `docs/design/planches/`, named here without their
`.dc.html` extension.

A component without a message is disabled. Clickable components return a `Control`, which
becomes an `Element` and accepts `status(..)` and `focus_ring()` to force a state (gallery).

### Keyboard

iced 0.14 can only focus its text fields. `focus::Focusable` wraps the other components: it
registers with iced's focus operations, triggers the action on Enter or Space, and draws a
2 px light blue ring 2 px away from the edge. A key held down activates only once. A
component that becomes disabled loses the focus. A click clears the ring, like
`:focus-visible` in a browser. `id(..)` lets `widget::operation::focus` give it the focus;
`tab_stop(false)` keeps it enabled for the pointer while Tab and the focus operations pass it
by: a row of choices of which only the chosen one is a stop, the arrows moving the choice (the
pills of the users on the login screen, lot D-24h). The program moves the focus around:

```rust
fn subscription(&self) -> Subscription<Message> {
    keyboard::listen().filter_map(focus::tab).map(Message::Focus)
}
// in update: Message::Focus(direction) => return focus::advance(direction),
```

### Icons

An icon is an SVG path on the 24 grid (`icon::Icon::path`). The shared frame (1.7 stroke,
round caps and joins) comes from the tokens; `component::icon` draws it at the wanted size and
color. To add one: a variant of `Icon`, its path, a place in `Icon::ALL`. The test checks that
every path stays in the grid. A clickable icon on its own goes through `icon_button`, whose
label is mandatory.

**Picture icons** (lot E-20b): `Icon::Warning` (a triangle and its exclamation mark),
`Icon::Information` (an « i » in a circle) and `Icon::Dock` (a dock bar with three icons) are the
author's drawings, not paths. Their sources, `icons/interface/<name>.png`, are his 1024-pixel PNGs
on a transparent ground, as delivered; `just icons-interface` reduces them with the icon theme's
pipeline (`icon-sizes interface`: Lanczos, then the light unsharp mask, as drawn, without a
family's room) to `icons/interface/<side>/<name>.png` for each side of `icon::PICTURE_SIDES`
(24, 32, 48), committed because the library builds them in. A test of `icon-theme` makes them
again and compares the bytes. `Icon::svg_at(size)` writes the reduction of twice the size in a
document of the 24 grid (`data:` PNG, as the dock's stack); `component::icon` keeps one handle per
reduction and tints it as a path, its colour replaced and its alpha kept: they follow the theme
like the lines. Their `path` is empty: the compositor's drawings, which stroke paths, cannot use
them. `component::warning(line)` is a warning: the triangle and the line, both in the theme's
`salmon_text` (darker on the light theme, for its contrast), for the installer's and the
settings' warnings.

**The sixth lot** (lot E-20d): six more pictures of the author, reduced and tinted the same way:
`Icon::Update` (a circular arrow closing downwards: « Mises à jour » in Control Room's sidebar
and at the head of its page), `Icon::Shield` (the security fixes), `Icon::Chip` (the drivers, the
firmware, NVIDIA's driver), `Icon::Package` (the packages of an update, the applications, the
modules), `Icon::History` (the history of the updates) and `Icon::Bar` (a screen with a thin bar
at its top: « Barre », which took the lines of `Icon::Rows` until then).

Folders are not line icons (lot E-16): `folder::Folder` draws them filled, in the manner of the
Finder, on a 32 grid, a body in `BLUE_BRIGHT` over a back and its tab in `BLUE_LIGHT`, the same
in both themes. The folders of the user (home, desktop, documents, downloads, pictures, music,
videos) and the trash carry their glyph engraved on the body: the glyph of `Icon` at 11 units,
in `BLUE_DARK`, over a light edge half a unit lower. `folder::icon(face, size)` draws it in a
square of `size`, its SVG handle made once per face; `Folder::shapes` gives the drawing alone
for a larger picture (the drag). `component::nav_item_with` is a `nav_item` with such a
picture in place of the glyph. `Icon::Music` and `Icon::Video` are new for them.

The colour tags of Evidence (lot E-18): `evidence::TAG_COLORS`, seven colours in the Finder's
order, the same in both themes; `component::tag_dots(colors, size, ring)` draws an item's dots,
overlapping by `TAG_OVERLAP`, each ringed by `TAG_RING` so that they part; `TAG_DOT` beside a
name, `TAG_DOT_MENU` in the menu. The default names are `texts::evidence::TAG_NAMES`.

### Adding a component

1. Missing values first go into tokens, in `color` or `metrics`, named by role.
2. Its style function by state goes into `theme`, without a literal color or size.
3. Its constructor goes into `component`. If it is clickable, it returns a `Control` to get the
   keyboard focus and the ring.
4. Every text it lays on a background enters the contrast test of `theme`.
5. It takes a row in the table of states of the gallery (`examples/gallery/view.rs`).

## Logo

The logo has neither text nor name. It is redrawn by hand on a 512 grid, after the board the
author supplied, without automatic tracing:

| Shape | Value |
| --- | --- |
| Background square | 512, radius 96 |
| Ring | Center (256, 256), radius 140, width 36 |
| Tail | Arc of radius 80 and width 28, round caps, from (340, 368) on the ring to the dot |
| Dot | Center (308, 256), radius 22 |
| Version without square | Same drawing, framed on `96 96 320 320` |

The files are in `desktop/sherlock-ui/logo/`: `logo.svg` (green ring, cream dot, night blue
square), `logo-cream.svg` (cream on night blue), `logo-night.svg` (night blue on cream), each
also as `-transparent` (without the square) and, with the square, in the optical versions
`-32` and `-16`, and their PNGs at 16, 32, 64, 256 and 512 in `logo/png/`. The night blue is
`DESKTOP`, the green `ACCENT`, the cream `CREAM`; a test checks it. The SVGs and the PNGs are
written with `python3 export.py` from that folder (librsvg, already on the machine).

Deliberate gaps with the board: the tail of the board tapers to a point; here it keeps a
constant width, more legible when small. The dot has the same place in the three versions.

### Optical versions for 32 and 16 px

Drawn as is at 16 px, the ring of the version with a square is only one pixel and the tail
becomes a smudge. The logo with a square thus has two optical versions, written by the same
`export.py` (`logo-32.svg`, `logo-16.svg` and their cream and night equivalents): same
construction, symbol enlarged within the square, thicker ring, shorter and thicker tail.

| Shape | 32 px (1 px = 16 units) | 16 px (1 px = 32 units) |
| --- | --- | --- |
| Ring | Radius 175, width 50 (3 px) | Radius 180, width 56 (1.75 px) |
| Tail | From (361, 396), arc of radius 100, width 36 | From (364, 400), arc of radius 110, width 40 |
| Dot | Center (300, 248), radius 36 | Center (300, 252), radius 38 |
| Margin between the ring and the edge of the square | 31 units, 2 px | 20 units, 0.6 px |

The start of the tail stays on the ring, 53° below the horizontal (3-4-5 triangle); a test
checks it in every version. The 16 and 32 px PNGs with a square are taken from the optical
versions. In the code, `logo::Logo::square(size)` picks the right version. The version without
a square already fills its frame and reads at 16 px: it has no optical version.

Legibility board at 16 px, enlarged eight times without smoothing: the three versions drawn as
is, then the three optical versions.

![Legibility of the logo at 16 px](../desktop/sherlock-ui/logo/png/legibility-16.png)

The source board is not in the repository: it is irregular, weighs 760 KiB and
has no use left once the symbol is redrawn. Its measurements are in the table above.

## Application icons (D-03)

The author drew the icons of our applications: a glyph on a colored tile, on a 24 grid. They
are in `desktop/sherlock-ui/icons/apps/`, under the id of each application, copied as they are
from the author's set (v3):

| Id | Application | Tile | Token |
| --- | --- | --- | --- |
| `evidence` | Evidence, files | `#2B5F86` | `color::TILE_FILES` (`BLUE_DARK`) |
| `inquiry` | Inquiry, terminal | `#0B1220` | `color::TILE_TERMINAL` (`DEEPEST`) |
| `control-room` | Control Room, settings | `#3A4A63` | `color::TILE_SETTINGS` |
| `sherlock` | Sherlock | `#F4EBE3` | `color::TILE_SHERLOCK` (`CREAM`) |
| `lab` | Development environment | `#2F7A52` | `color::TILE_LAB` |
| `games` | Games | `#85C595` | `color::TILE_GAMES` (`ACCENT`) |
| `installer` | Installer | `#214762` | `color::TILE_INSTALLER` |

The names of the last three are not chosen yet: their icons are in the theme, and nothing shows
a name for them. Their ids follow the author's file names and will follow the names chosen.

**Tokens.** The three tiles that were outside the palette, and the light blue `#A6C4DD` of two
knobs of the settings icon (`color::TILE_KNOB`), are tokens; the four others were already. An
installed SVG is read by any program and cannot refer to a token: the files keep their values,
and the tests of `app_icon` fail when a tile differs from its token or when a line icon uses a
color that is not one. Sherlock is an illustration of the mascot: only its tile is checked.
`sherlock-app`, Sherlock's application (lot E-20d), takes his drawing in hicolor, under its own
name as its desktop entry wants it; SherlockOS's icon theme, which the session looks in first,
holds the author's tile for it (`docs/icon-theme.md`).
Like the dock tiles, the tiles keep their colors in both themes.

**In the code.** `app_icon::AppIcon` gives each icon's `id` (the `Icon` key and desktop file
id), its `tile`, its SVG (`svg`), its optical version when it has one (`optical`), and
`at(size, scale)`, which picks the optical version at 16 device pixels and below.

### Optical versions for 16 px

Drawn as they are at 16 px, Evidence and Control Room turn grey: their lines of 0.95 to 1.1
units are two thirds of a pixel, and smoothing spreads them over two. Their optical versions,
`evidence-16.svg` and `control-room-16.svg`, are drawn by hand on a 16 grid, every line one
whole pixel on whole pixels, so that nothing is smoothed (a test checks it):

- **Evidence**: the folder closed, without the slanted front of the open one, its tab a step of
  one pixel; the magnifier a ring of 5 by 5 pixels with a hole of 3 by 3, its handle a
  diagonal two pixels wide.
- **Control Room**: three slider lines running the whole width, one pixel thick and three
  apart, knobs of 2 by 3 pixels laid on them in the author's places and colors.

Both keep the author's tile, its radius and the hairline border, scaled to 16. The other five
read at 16 px as drawn: Inquiry, Lab, Games and Sherlock are bold enough; Installer is the
busiest of them (see open questions in the pull request).

The icon at 16 px as drawn, then its optical version, enlarged eight times without smoothing:

![Legibility at 16 px](../desktop/sherlock-ui/icons/legibility-16.png)

### The installable theme

`desktop/sherlock-ui/icons/hicolor/` is a hicolor theme, as the Icon Theme specification wants
an application to install its icons:

| Folder | Content |
| --- | --- |
| `scalable/apps/<id>.svg` | The author's SVGs |
| `32x32/apps/<id>.png` | The author's 32 px PNGs, as they are |
| `16x16/apps/<id>.png` | The author's 16 px PNGs, and the optical versions of Evidence and Control Room |

`python3 export.py`, from `icons/`, copies the SVGs into `scalable` and renders the optical
versions to their PNGs and the board above, with librsvg like the logo. The other PNGs are the
author's.

The theme has no `index.theme`: the system's hicolor one (Arch's package `hicolor-icon-theme`)
describes its folders. Ours would hide it: a lookup reads
the index of the first data folder that has one, and the other applications' icons in hicolor
would no longer be found.

**Installed.** `just install-session` prints a copy of the theme to
`/usr/local/share/sherlockos/icons/hicolor/`, and `sherlockos-session` puts
`/usr/local/share/sherlockos` first in `XDG_DATA_DIRS` (another folder with `SHERLOCKOS_DATA`, for
instance `SHERLOCKOS_DATA=$PWD/desktop/sherlock-ui` from the repository). Only the session sees it:
Plasma's own hicolor is not touched. `just install-evidence` also installs Evidence's icon in
`~/.local/share/icons/hicolor/`, beside its desktop entry, where the dock and the launcher of a
nested session find it.

**Found.** The dock and the launcher look icons up through `icon-theme`: SherlockOS's theme
first, then hicolor, then the user's theme (lot E-20), so a theme of the user that had an
`evidence` icon would not win. Both look up for a screen at scale 2; the scalable SVG wins at every size they
draw, and the renderer rasterizes it at the size and scale of the screen: sharp at any size and
scale. The 16 and 32 px PNGs serve the programs that ask for those sizes (file dialogs, task
bars of other desktops).

**Sherlock in the dock.** The dock's Sherlock button takes the author's Sherlock tile, from
`AppIcon::Sherlock` rather than from the theme: Sherlock has no desktop entry, and no theme of
the user can replace it. The Dock board draws Sherlock exactly so: the mascot on a cream tile,
cut by the bottom of the tile, with the other applications as glyphs on colored tiles. Until
D-03 the dock showed the logo on a night blue tile, which the board does not have.

![The dock with the application icons](../desktop/dock/screenshots/dock-app-icons.png)

These come from the headless test `desktop/dock/tests/app_icons.rs`, at scale 2: at rest, then
magnified over Sherlock, then at the smallest size the dock allows (32), then in the light
theme. Stand-in desktop entries name the icons; the applications without a chosen name get a
neutral one, never shown in a capture.

![Magnified over Sherlock](../desktop/dock/screenshots/dock-app-icons-hover.png)

![The smallest dock](../desktop/dock/screenshots/dock-app-icons-small.png)

![In the light theme](../desktop/dock/screenshots/dock-app-icons-light.png)

In the light theme, the cream Sherlock tile has no edge on the light dock glass: the tiles keep
their colors (`THEME-CLAIR.md`), and the author's hairline border is white. A border for the
light theme is for the author to choose.

Gaps with the boards: the author's tiles have a radius of 22 % (5.28 on 24), the Dock board 27 %;
the board's tiles have an inner light line at the top (`inset 0 1px 0`), the author's a hairline
border all around. The icons are kept as the author drew them.

## Gallery

```sh
cargo run -p sherlock-ui --example gallery
```

It shows each component in its five states (normal, hover, pressed, focus, disabled), on the
desktop background then on a glass panel: buttons, icon-only button, toggle on and off, menu
entry in its menu, empty and filled field. Then come the « Fenêtre » menu of the Menus board
and its submenu, two cards of the Reglages board, live buttons, and the logo in its three
versions, with a square then without, at 96, 64, 32 and 16 px (optical versions at 32 and 16).
Tab and Shift+Tab move the focus, Enter or Space activates.

The only sizes written in the gallery are those of its own layout, grouped in the `layout`
module of `examples/gallery/view.rs`: width of the table cells, names column, gap between
columns, display sizes of the logo. They are not values of the design.

Procedure to compare with the design boards, on the author's machine (Plasma X11):

1. Run the gallery. The window is 1440 by 900, like the design boards.
2. Open `docs/design/planches/Menus.dc.html` in an editor: the « Menu Fenêtre » menu reads in
   the inline styles. In the gallery, click « Déplacer vers le bureau ». Compare: menu 256
   wide, padding 6, entries of 30 and radius 7, shortcuts in `#A9B4C6` at 12 px, separators,
   submenu of 190 lined up with its entry and set 4 from the menu (`SUBMENU_GAP`), green check
   on « 1 · Code ».
3. Open `docs/design/planches/Reglages.dc.html` the same way. Compare the cards (`#152238`,
   radius 14, padding 16 and 18), the setting rows (13 px label weight 500, 12 px help in
   `#C5CEDB`, 48 high, `rgba(255,255,255,0.07)` line between two rows), the toggles (44 by 26,
   green, dark knob of 20), the secondary button 34 high, and the search field
   (`rgba(255,255,255,0.07)`, radius 9).
4. A pixel measurement is done on the snapshot of the test (below), at scale 2.

## Tests

`just verify` runs everything, without a screen:

- **Contrast** (`theme`): every text of every component, in each of its states, laid on every
  background where it can appear (desktop and its three discs, glass and menu laid on each,
  window, title bar, sidebar, card, system screen, code area, terminal block), must reach 4.5
  to 1. The computation reads the real styles, lays the translucent backgrounds and compares.
  Menu entries are checked inside menus. On top of that come the code texts (line numbers,
  blue keywords, green, amber, salmon) on the code backgrounds and the window, the texts on a
  selected row (`SELECTED_ROW`) in a window, a sidebar and a card, and on the active entry of a
  navigation (`ACTIVE_ENTRY`) on the sidebar. All pass without changing a token.
- **Token consistency**: design ranges checked at compile time, shades of the green, logo
  limited to the theme colors, icons inside their grid.
- **Gallery** (`tests/gallery.rs`): snapshot of the gallery render, submenu open, into
  `target/tmp/gallery-tiny-skia.png`, 2,400 high to hold everything; a click triggers its
  action; Tab walks the components skipping the disabled ones, Enter or Space activates them,
  a key held down activates only once, a disabled component loses the focus.

The snapshot is not compared with a reference image: it is written at each test run to be
looked at. A pixel-exact comparison would fail the CI at the slightest rendering change.

## Known gaps with the design boards

- **Blur**: the glass is only a translucent tint. The blur is the compositor's job.
- **Letter spacing**: iced 0.14 has none. Section labels are in uppercase without the 0.06 em
  of the board.
- **Menu selection**: the Menus board lays the open entry at 0.30 opacity, `docs/identity.md` says
  0.26. At 0.30, a shortcut in tertiary grey on that row drops to 4.46, against 4.81 at 0.26:
  the token keeps 0.26. A test shows it.
- **Text field**: the placeholder is in secondary grey, not tertiary: the tertiary drops to
  4.25 on the field laid over the lightest disc. The board does not show the search icon in
  the field: iced 0.14 only accepts a font icon in `text_input`.
- **States missing from the boards**: hover, pressed, focus and disabled are drawn nowhere.
  Choices made: hover of the green lightened by 18 %, pressed darkened by 14 %; white veil of 7
  and 12 % on the elements without background; light blue focus ring `#8FC1E8`; disabled
  without background, tertiary text, `DIVIDER` border. The toggle that is off has no board:
  white track at 18 %, light grey knob.
- **Border of the secondary button**: 0.20 in the Reglages board, 0.18 in `docs/identity.md` and in
  the « Panneaux » and « Fichiers » boards. The token keeps 0.18: it is the value of the reference text
  and of most boards.
- **Stroke of the menu icons**: the Menus board draws the chevron at 2 and the check at 2.4.
  The token keeps 1.7 for every icon: `docs/identity.md` sets a single range, from 1.6 to 1.7, and a
  shared stroke keeps the icons consistent. At 14 px, the difference is a third of a pixel.
- **Animations**: the hover and press veils fade (D-27, UI-01) and the toggle slides
  (UI-01); a filled button (primary, chip) still changes color at once.
- **Accessibility**: iced 0.14 exposes nothing to screen readers. The label of an icon-only
  button is mandatory in the API and shows as a tooltip on hover, until AccessKit (ADR 0014).
- **Text rendering**: cosmic-text antialiases in greyscale, without subpixel antialiasing; the
  600 weight comes out slightly bolder than in a browser (appendix of ADR 0014).

## Additions of D-27 (Evidence)

- **Tokens.** `metrics`: application window (`REFERENCE_WINDOW`, title bar paddings, app badge,
  window controls), toolbar, breadcrumb, branch chip, search field, status bar, sidebar and
  navigation entries, preview panel, code block, lists (`LIST_*`, column widths, overscan,
  slide), badges, dialog, context menu and submenu widths (236 and 216, « Fichiers » board).
  `color`: `TEXT_CODE`, `INSET`, `CONTROLS`, `SCRIM`, `AMBER_SOFT`, `ACCENT_SOFT`,
  `NEUTRAL_SOFT`, `ACCENT_BORDER`. `typography`: `CODE_SMALL_SIZE`, `COLUMN_HEADER_SIZE`,
  `BADGE_SIZE`, `UI_CHAR_WIDTH` (to cut names without shaping them).
- **Icons.** Back, sort arrows, minimise, maximise, home, desktop, document, download, folder,
  image, trash, cube (from the board); system disk (board); internal disk, USB key, external
  disk, card, optical disc, eject, lock (drawn for Evidence on the same grid and stroke).
  `component::icon` now builds each SVG handle once.
- **Texts.** New module `texts`: French interface texts and their formatting (`short_date`,
  `full_date`, `size`, `items`), and `texts::evidence` for the file manager.
- **Components.** `danger` (salmon menu entry), `danger_button`, `primary_block` and
  `secondary_block` (full width, centred label), `toolbar_button`, `search_field` (magnifier
  inside), `nav_item` and `nav_section`, `badge` (with `theme::Tone`), `branch_chip` (named
  apart from the bar's workspace `chip`), `window_controls`, `crumb`, `column_header`,
  `code_block` with `CodeRole` colouring.
  `theme::window_theme()` gives an application window whose body is the renderer's clear colour.
- **Animations.** `animated::Hoverable` fades a hover veil in and out over `motion::FADE` and
  requests its own frames while it runs. Every control without a resting background (menu
  entries, icon, secondary, window and navigation buttons) now uses it: its hover is animated.
  (`animated::Scaled`, which drew menus opening at a scale, was removed: see below.)
- **Shadows** (revised by D-02, see below). Menus and floating panels carry no iced shadow: iced
  0.14's software renderer paints a blurred quad shadow as a separate image, outside the redrawn
  area's clip and without the current transformation, which broke the context menu of Evidence.
  `surface::Shadowed` draws a crisp shadow instead, from `metrics::MENU_SHADOW_LAYERS` and
  `PANEL_SHADOW_LAYERS` (steps of offset, spread and opacity of `color::SHADOW_BASE`).
  `component::floating_menu` (a menu over a window, such as a context menu) and
  `component::floating_panel` (a glass panel of a given width: dialogs) use it;
  `component::menu`, which a surface of its own fills (the bar's menus), has no shadow. A test checks that no surface style has an iced shadow.
- **Tests.** The contrast test covers the new components, badges on a selected row, the code
  text, the destructive button (its pressed state keeps the hover veil: the lighter veil would
  drop the salmon to 4.39:1 on the lightest desktop disc). The gallery shows the destructive
  button, the toolbar button, the destructive menu entry and the navigation entries, and its
  snapshot is now 2,400 pixels high.

## Additions of D-02 (GPU rendering)

- **`gpu`**: the choice of the renderer, see Renderer. Tested without a GPU: the reference
  laptop picks RADV's 64-bit manifests only and unsets the PRIME variables; no AMD chip, a
  dedicated Radeon card (with an Intel chip, or with an APU) or no Mesa Vulkan driver gives
  software; a user's `ICED_BACKEND` wins, and `wgpu` keeps the restriction; chips are read from a
  fake `/sys/class/drm`; `apply` then `for_child` run end to end in a test without harness
  (`tests/gpu_apply.rs`, one thread); every iced program makes the choice
  (`tests/renderer_choice.rs`).
- **Shadows.** `surface::Shadowed` takes an `Elevation` (`Flat`, `Menu`, `Panel`). On the GPU it
  draws the design board's blurred shadow (`menu_shadow` or `shadow` of the active theme's
  palette, `metrics::MENU_SHADOW_OFFSET` and `_BLUR`, `SHADOW_OFFSET` and `_BLUR`); in software
  it keeps the crisp steps of D-27, in the palette's `shadow_base`, whose opacity scales each
  step. A test checks that the light theme gets its own shadow. `Elevation::margins` gives the
  room the blurred shadow takes around a surface. `Flat` draws nothing and only records the
  renderer.
- **Gallery test**: its renderer is created headless with tiny-skia named explicitly.

## Light theme (D-05a)

`color::Palette` holds every color of a theme by role; `Palette::DARK` and `Palette::LIGHT`
take the values of `docs/design/THEME-CLAIR.md` (decision: ADR 0019). The table gives the
backgrounds and texts; its rules give the rest: a white veil or border becomes
`rgba(20,35,59,A)`, capped at 0.16; a shadow keeps a third of its opacity; the fills of the
green, amber, salmon, cream and blues do not change, nor the selection, the active entry and
the soft badges, as in the light boards. Where a vivid color colors a text, the palette has a
role of its own: `accent_text`, `amber_text`, `salmon_text`.

A program sets its theme with `color::set_active` (at once) or a `color::ThemeFade` (with a
fade, see below) and returns `theme::theme()` from its iced `theme` function. The styles read
the palette of the iced theme they are given (`theme::palette`), the constructors of
`component` read `color::palette()`: no component tests the theme. The module constants of
`color` keep the dark values for the tests and the few tokens built on them; neither the shell
programs nor the compositor draw with them any more (lot D-05c). The file and the automatic mode are in
`docs/appearance.md`.

The gallery follows the appearance file live, and two chips, « Sombre » and « Clair », switch
it. Its test writes `gallery-tiny-skia.png` and `gallery-light-tiny-skia.png`.

![Gallery, dark theme](sherlock-ui/gallery-dark.png)
![Gallery, light theme](sherlock-ui/gallery-light.png)

To compare: the light « Réglages » board, rendered with chromium as `docs/evidence.md` describes.

![Light « Réglages » board](sherlock-ui/board-reglages-light.png)

Live switch, checked in a private Xephyr with a temporary `XDG_CONFIG_HOME`: the gallery starts
with `Theme=dark`, follows `Theme=light` written in place, then `Theme=auto` replaced by a
rename (dark at that hour), then switches to light by itself when the time reaches
`AutoLightFrom`, set one minute ahead.

![Live switch](sherlock-ui/live-switch.png)

Choices the table does not make:

| Role | Light value | Why |
| --- | --- | --- |
| `focus_ring` | `#1F64A0` | The light blue `#8FC1E8` reads at 1.9 to 1 on white: the dark variant of the table |
| Knob of a toggle that is on | `#F6F8FB` (`deepest`) | As in the light « Réglages » board |
| `toggle_off` | `rgba(20,35,59,0.12)` | 0.18 capped at 0.16 would equal its hover: one step below, the 0.12 of `pressed` (D-05b) |
| `toggle_off_hover` | `rgba(20,35,59,0.16)` | 0.26 capped at 0.16 |
| `shadow_base` | `rgba(20,35,59,0.33)` | Its opacity scales each step of `surface::Shadowed`'s crisp shadow (wired by D-02) |
| `logo_ring` | `#2E7D4F` | Ring of the color logo in the bar, the icon green of the table (author's decision) |
| `logo_dot` | `#14233B` | Dot of the bar logo and of an open application in the dock: cream reads at 1.1 to 1 on the light glass; the light text color (D-05b) |
| `dock_separator` | `rgba(20,35,59,0.16)` | The dark `rgba(255,255,255,0.28)` by the rule, as on the DockClair board |

### Contrasts of the light table

The contrast test runs on both palettes and requires 4.5 to 1 for every text, 3 to 1 for the
logo ring and dot, the tile icon and the focus ring. Other non-text elements are not checked:
the track of an off toggle reads at 1.26 to 1 at rest and 1.37 hovered in light, 1.75 in dark,
its knob carries the state. With
the values of the table, five text colors of the light theme stayed below 4.5 on some
backgrounds; the author chose darker values, listed in `docs/appearance.md`. The color logo of
the bar takes the icon green `#2E7D4F` for its ring in the light theme (`logo_ring`): the fill
green reads at 1.4 to 1 on the light bar.

Two light colors fail on a selected row: the green and the amber of texts (4.06 and 3.90 on a
card). No component lays them there, since badges move to the darkest background on a selected
row; a test keeps the gap visible, between 3.8 and 4.5. The day they pass, it asks for 4.5 in
both themes and for this paragraph to go.

The cream bubbles of Sherlock read at 1.01 to 1 on the light desktop: no bubble component
exists yet, to settle in D-05b or the lot of the bubble (a border or a shadow, for the author).

## Following the theme (D-05b)

The top bar, Evidence and the dock follow the appearance file live, mode `auto` included, and
fade from one theme to the other over `motion::THEME_FADE`, 250 ms: a choice of D-05b, the
0.25 s of the cross-fades between two animations of Sherlock, longer than a hover since every
surface changes at once.

- `color::ThemeFade` takes each theme of the file (`set`): the first one at once, the one the
  program starts in, the next ones with a fade that `tick` advances on each frame, as long as
  `running`. A fade turned back halfway comes back from where it stands.
- The palette shown is a step between the two (`color::set_mix`, `mix_step`), out of
  `color::MIX_STEPS`, 32: `Palette::at_step` builds each mixed palette once (`Palette::mix`,
  `Color::lerp`, opacity included), and `theme::theme()` and `window_theme()` return the iced
  theme of the step. `theme::palette` finds the step back by its text color, which differs
  at every step (tested). At rest, the step is 0 or 32: the exact palettes.
- Each program subscribes to `appearance_config::follow_themes`, asks for frames while the fade
  runs, and reads every color from the palette: `color::palette()` in its views, its styles
  through the iced theme. Evidence returns `window_theme()` from a closure, read again at every
  redraw.
- The Sherlock button draws the color logo with the ring and dot of the palette
  (`Logo::bare_in`): green ring and cream dot in dark, `#2E7D4F` and `#14233B` in light, as the
  light boards want a dark dot. The menu avatar and the dock tile keep the logo in its night
  blue square, the same in both themes.
- The dock styles (`dock::bar`, `label`, `separator`, `dot`, `ring`) read the palette of their
  iced theme. The tiles (`FALLBACK_TILE`, `FALLBACK_LETTER`, and since D-03 the application
  icons and Sherlock's) keep their colors:
  « les fonds colorés des icônes du dock » do not change (`THEME-CLAIR.md`).

Captures, rendered without a screen by the tests of each program, next to the light boards:
`desktop/bar/screenshots/bar-light.png` and `menu-light.png`,
`desktop/dock/screenshots/dock-hover-light.png` and `dock-menu-light.png`,
`docs/evidence/evidence-light.png`.

Differences with the light boards: the dot under an open application of the dock is cream on
DockClair, where it reads at 1.1 to 1; it takes `logo_dot`, night blue. The bar's Sherlock
button has no cream pill: as in the dark theme, the logo sits on the glass (D-20).

## Additions of UI-01

From the author's test on the reference laptop: toggles that did not move, texts cut in the
middle of a letter, small icons, and pointers that did not change.

- **Toggle** (`animated::Switch`, inside the button of `component::toggle`). Switched, the knob
  slides on `motion::TOGGLE_SPRING` (stiffness 600, damping 38: ratio 0.78, overshoot of 2 %,
  settled in about 220 ms) and the track mixes from its off colors to the green over
  `motion::FADE`; switched back halfway, it turns back from where it is, with its velocity.
  Hovered, the track lightens over the same fade; pressed, the knob stretches by
  `metrics::TOGGLE_KNOB_STRETCH` (4) over `motion::PRESS_FADE`. The first state shows at once,
  and it asks for frames only while something moves. Its colors are those of D-01:
  `toggle_off`, `toggle_off_hover`, `accent`, `accent_hover`, `accent_pressed`, knob in
  `text_secondary` then `deepest`. `theme::toggle_press` is the transparent button around it;
  `toggle_track` and `toggle_knob` are gone.
- **Press** (`animated::Hoverable`). A control without a background at rest now also fades its
  press veil (`pressed`, 90 ms, `motion::PRESS_FADE`, a choice of UI-01: under a hover's 110, so
  that the press answers at once), and the button draws neither. `Level` is the small state that
  fades between off and on, shared by the veils and the toggle. A bar button also shrinks to
  `panels::BAR_PRESS_SCALE` (0.94) while pressed, and keeps a veil (`top_bar_button_open`) and a
  green mark (`metrics::OPEN_MARK`, 14 by 2, in `accent_text`) while its panel is open, both
  faded in and out.
- **Ellipsis** (`ellipsis::Ellipsis`, `component::ellipsis`). One line of text that ends with
  « … » at the last whole character that fits, never in the middle of a letter. The text is
  shaped by the renderer, the cut found by a binary search over the character boundaries
  (`ellipsis::fit`, tested with a fake measure), computed again only when the text, its font,
  its size or its width changes. The cuts found are kept for the whole program (4,096 at most):
  a surface opened again by a resident program finds them without shaping (lot P-02). `Shrink` takes the text's width at most; `Fill` takes what its
  neighbours leave. Selectors get the whole text. Used by the menu entries (a Wi-Fi network),
  the quick tiles (the network in use), the Bluetooth devices, the name of the sound output, the
  user, the application name of the bar, and the application and title of a notification.
- **Pointer shapes** (`pointer`). Every clickable component asks for the pointing hand when it
  acts and the forbidden sign when it is disabled (`Focusable` decides, from `pointer::control`);
  iced's slider asks for the open hand on hover and the closed one while dragged, its text field
  for the text cursor. `pointer::disabled` gives the forbidden sign to what has no button: the
  faded rail of a slider without a service, a disabled text field. The compositor gets the shape
  through `wp_cursor_shape_v1`. `tests/interaction.rs` checks each component in each state.
- **Bar icons**: `metrics::STATUS_ICON`, 18 instead of the board's 16. Live icons drawn from
  their level: `icon::wifi_svg(level, WifiMark)`, `sound_svg(level, muted)`,
  `bluetooth_svg(Radio)`, with `wifi_level` and `sound_level`; the parts not lit are drawn at
  `icon::UNLIT` (0.3). `component::live_icon` shows them through `animated::GlyphFade`, which
  cross-fades a new document over `motion::GLYPH_FADE` and cycles several every
  `motion::PULSE` (400 ms), asking for the next step at its time; the battery uses it too.

### Audit of the design system (UI-01)

The boards draw few controls (buttons, toggles, a slider, a segmented control, menus, a field,
badges, progress bars); none draws a hover, a press or a motion. What the library had, what it
lacked, and what UI-01 did:

| Component | Before UI-01 | Missing | UI-01 |
| --- | --- | --- | --- |
| Toggle | `toggle`, state switched at once | Motion | Knob on a spring, track faded, hover, stretched knob on press (`animated::Switch`) |
| Check box | None | All | `checkbox`: box filling green, check fading in (`controls::check`) |
| Radio button | None | All | `radio`: ring filling green, dot growing (`controls::radio`) |
| Slider | In `panels` only | A component of its own, pointer shapes | `component::slider`, styles in `theme::slider` and `rail_off`; open then closed hand, forbidden sign disabled |
| Text field | `text_field`, `search_field` | Text cursor, forbidden sign disabled | Text cursor (iced); `pointer::disabled` for a disabled one |
| Buttons | Hover veil faded on ghost buttons only | Press, filled buttons, focus kept | Press faded (90 ms) on every button, filled ones (primary, chips, segments) fade from their color; focus ring unchanged; disabled: forbidden sign |
| Menu | `menu`, `menu_item`, submenu | Long labels, opening | Labels cut with « … »; the bar's menu unfolds and folds back (UI-01b) |
| Tooltip | Label of `icon_button`, iced's tooltip | Motion | Unchanged: iced 0.14's tooltip shows at once; a fade would need a tooltip of our own |
| Segmented control | In `panels`, chosen segment switched at once | Motion | `component::segmented`: the cream thumb slides on a spring (`controls::thumb`) |
| List | Evidence's rows, `nav_item` | A general entry | `list_item`: icon, title cut with « … », second line, trailing element |
| Badge | `badge`, three tones | Nothing | Unchanged |
| Progress bar | None (boards Demarrage, InstalleurInstallation) | All | `progress_bar`: the Demarrage board's 5 px rail, fill following its value on a spring |
| Loading indicator | None | All | `spinner`: a green arc turning once every 900 ms (`motion::SPIN`), the only control drawing while still |
| Text | `body`, clipped by its container | « … » | `ellipsis` (UI-01a) |

Each one in its states, dark then light (`tests/gallery.rs`, `each_component_renders_in_both_themes`):

| Component | Dark | Light |
| --- | --- | --- |
| Buttons | ![](sherlock-ui/components/buttons.png) | ![](sherlock-ui/components/buttons-light.png) |
| Toggles | ![](sherlock-ui/components/toggle.png) | ![](sherlock-ui/components/toggle-light.png) |
| Check boxes | ![](sherlock-ui/components/checkbox.png) | ![](sherlock-ui/components/checkbox-light.png) |
| Radio buttons | ![](sherlock-ui/components/radio.png) | ![](sherlock-ui/components/radio-light.png) |
| Sliders | ![](sherlock-ui/components/slider.png) | ![](sherlock-ui/components/slider-light.png) |
| Segmented control | ![](sherlock-ui/components/segmented.png) | ![](sherlock-ui/components/segmented-light.png) |
| Progress bars | ![](sherlock-ui/components/progress.png) | ![](sherlock-ui/components/progress-light.png) |
| Loading indicator | ![](sherlock-ui/components/spinner.png) | ![](sherlock-ui/components/spinner-light.png) |
| Text fields | ![](sherlock-ui/components/text-field.png) | ![](sherlock-ui/components/text-field-light.png) |
| Menu | ![](sherlock-ui/components/menu.png) | ![](sherlock-ui/components/menu-light.png) |
| List | ![](sherlock-ui/components/list.png) | ![](sherlock-ui/components/list-light.png) |
| Badges | ![](sherlock-ui/components/badges.png) | ![](sherlock-ui/components/badges-light.png) |
| Tooltip | ![](sherlock-ui/components/tooltip.png) | ![](sherlock-ui/components/tooltip-light.png) |
| Ellipsis | ![](sherlock-ui/components/ellipsis.png) | ![](sherlock-ui/components/ellipsis-light.png) |
| Picture icons (E-20b) | ![](sherlock-ui/components/pictures.png) | ![](sherlock-ui/components/pictures-light.png) |
| Picture icons (E-20d) | ![](sherlock-ui/components/pictures-e20d.png) | ![](sherlock-ui/components/pictures-e20d-light.png) |

The gallery shows the new components live (« Composants ajoutés par UI-01 »), and its table of
states gains the check box, the radio button and the workspace chip.

## Icons that fade (UI-04)

The author saw the control centre unfold on the GPU with its texts and tiles fading and its
icons at full strength. Cause: iced's renderers, wgpu and tiny-skia alike, take only the red,
green and blue of an SVG's color, never its alpha; `color::with_opacity`, which fades every
color, could not reach an icon. The transformation of `animated::Reveal` already moved and scaled
them (both renderers transform an SVG's bounds).

Now every icon the library draws takes its opacity from `color::icon_opacity(tint)`, the tint's
alpha times the opacity of the fade: `component::icon`, `logo`, `logo_square`, the Sherlock
button, the glyphs of the panels (built inside the fade, like the texts), and
`animated::GlyphFade` and the `controls` (drawn inside it). `tests/fade.rs` renders a square, an
icon and a glyph at half opacity, moved by a `Reveal`: the icons are no brighter than the square
and move with it.

## Smooth application icons (UI-05)

The author saw rough, « pixelisés » edges on the application icons of the dock and elsewhere, on
the GPU at scale 1. iced 0.14's wgpu renderer draws an SVG in three steps that each harm a
full-color icon (`iced_wgpu/src/image/vector.rs` and `image/mod.rs`):

- it uploads resvg's **premultiplied** pixels as they are and blends them as **straight**
  alpha (`SrcAlpha`, `OneMinusSrcAlpha`): an edge pixel at half alpha is darkened twice, and
  every antialiased edge gets a dark fringe, most visible on a light background;
- it rasterizes at the drawn size **rounded up** and samples that raster with its
  **nearest-neighbour** sampler: at a size that is not a whole number of pixels (the dock
  magnifying, a fractional scale), rows and columns are doubled or dropped;
- it rasterizes again at **every new size**: a magnifying dock rasterized every frame.

A single-color line icon escapes the first (its color replaces the premultiplied one) and is
left to iced. The software renderer has none of these defects.

`raster::icon(handle, side)` draws an application icon as an image instead: rasterized by the
same resvg, the alpha taken out of the colors and the color of the visible edge given to the
transparent pixels around it (the linear sampler mixes colors before alpha: a black transparent
pixel would darken the edge again), at twice its logical size rounded up to a step of
16 pixels (`raster::raster_side`, at most 512), so that it is never enlarged up to scale 2 and
every size of a magnification between two steps shares one raster; drawn with the linear
sampler; each raster kept by document and size (1,024 at most), so no frame rasterizes what an
earlier one did. The dock (at rest and magnified), the launcher, the Applications view and
Evidence's « Ouvrir avec » use it. iced's `image-without-codecs` feature and resvg were already
compiled by the workspace.

`tests/raster.rs` computes « before » exactly as the wgpu renderer does (premultiplied pixels at
the size rounded up, nearest sampling, straight blending) and « after » from `raster` (linear
sampling), for the Sherlock tile at a dock icon magnified 1.37 times, at scale 1, over the
desktop of each theme: before shows a dark fringe on the light desktop, after none. The corner
of the tile, enlarged four times:

![Edges before and after, dark](sherlock-ui/icon-edges.png)
![Edges before and after, light](sherlock-ui/icon-edges-light.png)

### Icon files from outside, read with bounds, drawn off the interface thread (S-DOCK-2)

Any application installs an icon, and `Icon=` may name any file. `raster` reads them with
bounds:

- an SVG file of 1 MiB at most (`MAX_SVG_BYTES`), a PNG file of 4 MiB at most
  (`MAX_PICTURE_BYTES`), each a regular file once its links are followed (a link to `/dev/zero`
  is refused);
- a PNG of 4,096 pixels a side at most (`MAX_PICTURE_SIDE`, read in its header before decoding);
- no compressed SVG (`.svgz`): usvg would inflate it whole, whatever its size;
- no `<image>` that names a file, absolute or relative: usvg's own resolver would read any file
  the program can. Only a PNG written in the document (`data:`) is drawn, with the same bound.
  A PNG icon file is drawn through a small document whose one image is that file's bytes, read
  above.

`rasterize_file(path, side)` does this for a file; `rasterize(document, side)` applies the same
options to a document in memory (Evidence's). A handle made with `svg::Handle::from_path` goes
through `rasterize_file`.

A program that calls `raster::draw_in_background()` before it starts (the dock and the launcher)
never rasterizes a file on its interface thread: the first time an icon file is asked at a size,
`raster::icon` draws it transparent and hands it to one worker thread, which keeps the result in
the same cache; `raster::drawn()` is a subscription that sends a message each time, so that the
program draws again and the icon appears. A file is asked once per size while it is pending.
Documents in memory (the program's own icons) are still drawn at once. Programs that do not call
it, and the tests, draw at once as before. The applications view draws its grid off the thread
already (`apps/src/icons.rs`), now with `rasterize_file`.

## Additions of D-26a (Control Room)

- **`control_room`**: sizes, motions and French texts of Control Room (`docs/control-room.md`).
- **Dropdown menu** (`component::dropdown`): iced's `pick_list`, drawn as a secondary button with
  its arrow in tertiary text, its choices in a menu's glass, the one under the pointer on the
  selection's blue (`theme::dropdown`, `theme::dropdown_menu`). Its texts are in the contrast
  test, on every surface and in its list over a window and a card. Its list opens inside the
  window; it is not in the gallery yet.
- **Picture to choose** (`component::picture_choice`, `theme::picture_ring`): a wallpaper of the
  picker, veiled on hover, ringed in green when chosen.
- **Icons**: `Bluetooth` (Reglages board), `Grid` (« Dock et barre » of the board), `Touchpad`
  and `Sidebar`, drawn on the same grid and stroke.

## Blur behind glass (D-37)

- **Tokens** (`blur`): `PASSES` and `OFFSET` set how much the compositor blurs, `SATURATION`
  how much livelier the blurred colors are, `VEIL_OPACITY` the veil of the desktop color laid
  behind glass where there is no blur. `rounded_region` cuts a rounded rectangle into the
  rectangles of a Wayland region: one band per row in the corners.
- **Component** (`glass`, feature `layer-shell`): `glass(content, radius)` draws its content as
  is and gives its rounded bounds to iced_exwlshell as the blur region of the surface
  (`ext_background_effect_v1`). The dock and its menu, the top bar, the notification bubbles and
  the launcher's panel are wrapped in it. The tint and the border stay the content's style.
- **Automatic** (lot D-37b): with `layer-shell`, `surface::shadowed` with the `Menu` or
  `Panel` elevation asks for the blur over its rounded bounds by itself: every menu, submenu,
  floating menu and panel of the shell. `Flat` does not: it only learns the renderer.
- **In motion** (lot D-42, ADR 0051): a glass declares itself where it is drawn, not where it
  is laid out. Each `animated::Reveal` lays its motion (scale around its origin, offset, cut,
  opacity) on `glass_motion` while its content is operated on; nested ones compose. A glass
  under it gives the region of its bounds moved, scaled (its radius too) and cut, and the
  opacity of the motion (`iced_exwlshell::BlurOpacity`), which goes to the compositor with
  `sherlock_glass_v1`, on the surfaces' own connection, before the commit of the frame. Until
  that protocol is bound (the first frames of a program, or another compositor), a glass that
  is not whole declares no blur: it would show whole. A
  `Reveal` taking no input (a page on its way out) still declares its glass. A content drawn
  moved by its parent (iced's `float`, the notification bubbles that slide) says so with
  `Reveal::drawn_at`.
- **Too slow** (lot D-37b): `LATE_AFTER` and `LATE_IN_A_ROW` say when the compositor gives up
  the blur for the veil. See "Blur behind glass" in
  `docs/compositor.md` and ADR 0027.

## The primary selection (E-17)

iced's fields know neither half of the primary selection of Linux desktops. `primary::primary`,
around a whole window's view, adds both: after a release of the left button or of a key, the
focused field's selection (read from the tree of widgets: `text_input::State::cursor`), when not
empty and changed, is written as `clipboard::Kind::Primary`; a press of the middle button over a
field reads `Kind::Primary` and, when it holds text, gives the field a click there then the text
as an input method's commit, each in a shell of its own (a widget skips an event already
captured), so that it lands where the button was pressed. A password's dots are never copied.
The clipboard is the runtime's: Evidence and Control Room serve it on Wayland. Tests:
`tests/primary.rs` (a selection copied, a paste over the field and none under it).

## Scroll areas (UI-11)

The author: « je n'aime pas les barres de défilement, elles ne font pas macOS ». iced's default
scrollbar is always there, on a visible rail that takes room from the content. Every scroll area
of the shell and the applications now goes through one component, `scroll::scroll(content)`,
which behaves like macOS Sequoia with « Afficher les barres de défilement : automatiquement »:

| What | How |
| --- | --- |
| Overlay | The scroller floats over the content: no rail at rest, no room taken. |
| At rest | Hidden. It fades in (`SHOW`, 100 ms) as soon as the area scrolls, whoever scrolls it (wheel, touchpad, keyboard, a program through `operation::scroll_to`), and fades out (`HIDE`, 300 ms) `LINGER` (1 s) after the last move. |
| Knob | A pill `THIN` (6 px) wide, 3 px from the edge and the ends, in the text color of the theme at 42 % (dark on light, light on dark), with a 1 px edge in the window color so that it shows on any background. Its length is the share of the content shown, never below `MIN_LENGTH` (24 px). |
| Hover | Over its zone (`ZONE`, the 16 px at the right edge) the knob widens to `WIDE` (10 px) over `EXPAND` (150 ms) and a faint rail appears, with a line on its left side. The content under the zone loses the pointer, which is the arrow. |
| Drag | The knob held follows the pointer, even off the zone, and stays wide. |
| Rail | A click above or below the knob jumps by a page: the height shown less `PAGE_OVERLAP` (24 px). |
| Limits | The wheel and the touchpad pulled past the start or the end stretch the content like a rubber band (`rubber`, the curve of macOS with `ELASTICITY` 0.55); it springs back (`BOUNCE_SPRING`, no overshoot) once they rest for `RELEASE` (80 ms). Meanwhile the knob shrinks against its end, down to a dot. |
| Touchpad | The fingers hold the stretch while they stay down, however slowly they push, and it springs back when they lift (`axis_stop`), `HELD` (600 ms) after their last move at most (lot Q-84). A quick lift glides on, slowing down (`GLIDE_DECAY` 0.33 s, from `MIN_GLIDE` 150 px/s); fingers down again, a click or a key stop it. A glide that meets a limit bounces off it, a little past and back, with half its speed (`BOUNCE_SHARE`, at most `MAX_BOUNCE_SPEED`). |
| Fits | Nothing shows, the wheel is left to whatever holds the area, and nothing stretches. |
| Reduce motion | `motion::set_reduced(true)` makes the scroller appear and vanish without fading or widening, and turns the stretch off. |

How it is built: `Scroll` wraps an iced `Scrollable` whose own scrollbar is hidden
(`Scrollbar::hidden()`: zero wide and floating, so it takes no room and catches no click). iced
keeps the offset, the clipping, `on_scroll` and the `id` that the programs' `scroll_to` reach.
The wrapper reads the offset through iced's scrollable operation at every event (an offset that
changed is a scroll, whoever made it), moves it through the same operation (drag, page jump),
draws the stretched content translated, and draws the scroller itself on a layer above. The
stretched content stays clipped to the area (lot Q-70): iced's clips do not nest, an inner one
replaces the outer one, and the wrapped scrollable clips to its bounds met with the viewport it
is given, moved with the content; so it is given the visible part of the area moved the other
way (`moved_viewport`, `clip_while_stretched`), never the window's, and nothing it draws reaches
the title bar, a toolbar or a sidebar. Its
state is pure and timed (`Presence`, `Stretch`, `knob`, `offset_at`, `rubber`), so the tests set
the time. Like `animated`, it asks for frames only while something moves, and for one frame at
the end of the linger.

Use it as iced's: `scroll(column).id(LIST).on_scroll(...).height(Length::Fill)`, and
`.anchor_bottom()` for a conversation;
`.elastic(false)` turns the stretch off for one area. It scrolls vertically only: no area of the
desktop scrolls sideways. The launcher's conversation and notes, the portal's chooser and the
bar's tray grid use it too: no vertical area keeps iced's own scrollable.

"Reduce motion": the desktop has no such setting yet. The switch is `motion::set_reduced`, one
per process, off by default; the program that will read the setting (from the appearance file,
as the theme) calls it at start-up and on change.

The touchpad (lot Q-84): the programs that scroll (Evidence, Control Room, Apps, the launcher)
turn on `ExWlSettings::gestures`, so that iced_exwlshell tells the source of each scroll and the
lift of the fingers (`gesture::current`, `GestureReceiver`). Each area claims the scrolls the
fingers make and takes their lift; the speed at the lift is reckoned in the compositor's
time of the moves (`Touch`), so a program that gets them late still glides as the fingers
went. Measured first on Evidence against the headless compositor: past the end, moves a tenth
of a second apart let the spring start between two of them, and the next one caught it (the
stretch shown went 3.3, 3.2, 3.1, 6.3 px...): the stutter. There was no relayout at the end.
The steps are traced at trace level (`sherlock_ui::scroll`: `layout`, `draw`, `spring`, `glide`,
`bounce`), which the test counts.

Tests: `scroll::tests` follow the scroller through time (hidden, shown, lingering, hidden; hover
and drag widen it; reduce motion switches at once), the knob's length and place (proportional,
minimum, absent when the content fits, squeezed by a stretch, the offset a drag gives back) and
the rubber band. `tests/scroll.rs` drives the widget headless: content that fits leaves the
wheel alone, the wheel stretches at the top then scrolls, a click in the rail jumps by a page,
the knob drags the content, the list stretched past its end then past its start, by wheel
notches and by touchpad pixels, never draws over the bars above and below its area (checked
pixel by pixel, captured as `bounce-*` at 400 × 400 and 1366 × 768), and the spring back comes
to its limit frame by frame without passing it. The touchpad model: a slow finger's stretch
only grows while held, then springs back once, smoothly; a lost lift springs back after `HELD`;
a quick lift glides as far as its speed takes it, slowing down; resting fingers give no glide;
a glide into a limit bounces a little (under 60 px) and comes back. Evidence's
`tests/wayland.rs` replays `wl_pointer.axis` from a finger through the compositor and counts
the traced steps, not the time: no relayout and no spring while held past the end, one spring
at the lift, a glide and one bounce after a flick into the end. And it captures a window with a sidebar and a page, each its own
scroll area, at rest, while scrolling and hovered, dark and light, at 1280 × 800 and
1920 × 1080, into `target/tmp/scroll/`.

| | Dark | Light |
| --- | --- | --- |
| Scrolling | ![](sherlock-ui/scroll/dark-scrolling.png) | ![](sherlock-ui/scroll/light-scrolling.png) |
| Hovered | ![](sherlock-ui/scroll/dark-hovered.png) | ![](sherlock-ui/scroll/light-hovered.png) |

A window with a sidebar and a page, each its own scroll area: the page scrolling at 1280 × 800,
then hovered at 1920 × 1080 (the sidebar, not scrolled, shows nothing):

![Scrolling, dark, 1280 × 800](sherlock-ui/scroll/dark-1280x800-scrolling.png)
![Scrolling, light, 1280 × 800](sherlock-ui/scroll/light-1280x800-scrolling.png)
![Hovered, dark, 1920 × 1080](sherlock-ui/scroll/dark-1920x1080-hovered.png)
![Hovered, light, 1920 × 1080](sherlock-ui/scroll/light-1920x1080-hovered.png)

## What the lot does not do

- The menu that opens as an `xdg_popup`: the gallery lays the submenu next to the menu, like
  the board.
- (D-20) layer-shell and the real placement of a menu live in the bar: see `docs/bar.md`,
  which also records what was learnt about `iced_exwlshell` 0.21. The bar components (`chip`,
  `sherlock_button`, `status`, `menu_header`) are not in the gallery: the bar has its own
  headless screenshot (`desktop/bar/tests/render.rs`).

## Continuous corners (UI-14)

The corners of the desktop are superellipses, not circular arcs: the curvature grows from the
straight edge instead of jumping where the arc starts, as on macOS and iOS. One token shapes them
all: `corner::CORNER_SMOOTHING` (0.6, iOS's; 0 gives the circular arcs back).

**The shape.** A corner of radius `r` and smoothing `s` spans `R = r × (1 + s)` along each edge
and follows `|x / R|^n + |y / R|^n = 1`, with `n = 2 + 2 s`. At 0.6 it cuts the diagonal about
where the arc of radius `r` did, so the radii of `metrics` keep their meaning: a corner looks as
big as before, only smoother. When the side lacks room, the smoothing gives way: a pill or a disc
stays round.

**One function, several uses** (`corner.rs`):

| Use | Function |
| --- | --- |
| A box's signed distance | `signed_distance` |
| The same distance in GLSL, for the compositor's shaders | `GLSL` |
| The rows of a region (`blur::rounded_region`, the glass of the blur) | `Corner::inset` |
| The outline of a path (tiny-skia, SVG) | `outline`, `outline_with` |

Lot UI-14a puts it in the compositor (see "Continuous corners" in `docs/compositor.md`).

**In iced (lot UI-14b).** iced draws every background, border and shadow of a component as a
quad, rounded with circular arcs. Its two renderers are patched copies in `third_party`, used
through `[patch.crates-io]` and described in each `SHERLOCKOS.md`:

- `iced_wgpu`: `rounded_box_sdf` of `quad.wgsl`;
- `iced_tiny_skia` (software, and every capture of `iced_test`): `rounded_rectangle` and the
  distance of its shadows.

Both hold a copy of the token, which `tests/quad_corner.rs` checks. So every component takes
the continuous corner with no change of its own: buttons, fields, menus, popups, panels,
notifications, dock tiles, the bar.

**Also on the curve:**

- the dock's tiles drawn as SVG (`dock::applications_icon`, the trash and the downloads), via
  `corner::svg_path`;
- the regions of the glass (`blur::rounded_region`).

**Tests.**

- `tests/quad_corner.rs` runs the patched WGSL with wgpu on the machine's Vulkan driver
  (lavapipe in the CI) and compares each pixel with `signed_distance`.
- `tests/corner_captures.rs` (ignored, `--ignored`) writes `screenshots/corners-<before|after>-
  <small|large>.png`: a card, a glass panel, a menu and a dock tile, at two sizes. « Before » is
  made on the main branch with `CORNERS_CAPTURE=before`.

**Not yet on the curve.** The application icons of `assets/icons/source` keep `rx="5.28"`:
their tile is still a circular arc.

## Sherlock's steps (A-31)

`sherlock::steps` is the stream of a request's steps that Sherlock's application and the
launcher's panel share (`docs/sherlock-app.md`, « The steps as a stream »). The model, `Steps`,
takes the conversation's `plan`, `step` and `state` events with the time they came live (none
for the stored ones) and holds no time of its own; `Steps::end` stops what still runs when the
request ends. `narrate` says a call in the first person from its tool and its arguments, with the
same templates and value cutting as the consent window (`consent_steps::narrate_in`, messages
`sherlock-step-<tool>` of `sherlock-steps.ftl`); a test checks every tool of `TEMPLATES` is said
in both languages. `view` draws the block (a quiet card on `neutral_soft`), each line in a
`Reveal` that the program's clock moves (`arrived`), a waiting line in amber; `typed` types an
answer in. No new icon: `Lock`, `Check`, `Close` and the spinner of `controls`.

`sherlock::markdown` (feature `markdown`, lot A-31c) is the renderer of Sherlock's words that the
application and the launcher share: `settings(compact)`, `view(items, compact)` and `openable`.
The program says what a link and a code block do through `Actions`; the launcher copies no
code block. `sherlock_app::conversation_row` is a row of the application's list, its title and a
quiet second line, on the navigation's veils.
