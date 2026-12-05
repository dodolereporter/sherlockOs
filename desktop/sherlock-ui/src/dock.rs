//! Dock (batch D-21): the tokens, styles and texts the dock needs beyond `metrics::DOCK_*`.
//! Values from the Dock design board, `docs/design/planches/Dock.dc.html`, and from the dock
//! menu of the Menus board.

use std::time::Duration;

use crate::color::{Color, Palette};
use crate::motion::{self, Spring};

// Geometry, in logical pixels.

/// Inner padding of the dock bar: sides, bottom. The icons sit on the bottom padding and grow
/// upwards, past the top of the bar.
pub const PADDING: (f32, f32) = (12.0, 12.0);
/// Gap between the bottom of the screen and the bar (Main board: the dock frame has a bottom
/// padding of 8).
pub const MARGIN_BOTTOM: f32 = 8.0;
/// Dot below an open application: diameter, and distance from the icon bottom to the dot
/// bottom (`bottom: -9px` on the board).
pub const DOT: f32 = 5.0;
pub const DOT_OFFSET: f32 = 9.0;
/// One dot per window of the application, three at most (lot D-48), this far apart, edge to
/// edge: three dots and their two gaps (21) stay inside the narrowest icon.
pub const DOTS_MAX: usize = 3;
pub const DOT_GAP: f32 = 3.0;
/// Label next to the hovered icon: gap past the tallest magnified icon (the board puts it 108
/// above the bar bottom, 7 past an icon of 52 × 1.7 on the padding of 13), vertical and
/// horizontal padding, radius, text size.
pub const LABEL_GAP: f32 = 7.0;
pub const LABEL_PADDING: (f32, f32) = (3.0, 10.0);
pub const LABEL_RADIUS: f32 = 8.0;
pub const LABEL_SIZE: f32 = 12.0;
/// Room for the label beside the icons of a dock on the left or right edge.
pub const LABEL_SIDE_ROOM: f32 = 200.0;
/// Separator before the open applications that are not pinned (board, before « Réglages »): its
/// thickness, its length across the bar, its margin on each side.
pub const SEPARATOR: (f32, f32) = (1.0, 40.0);
pub const SEPARATOR_MARGIN: f32 = 2.0;
/// Room left on each side of the widest magnified dock, so that the label of an icon at the
/// edge still fits in the surface.
pub const SURFACE_SLACK: f32 = 52.0;
/// The dock fits its screen (lot D-21l), as on macOS: its icons shrink, down to `FIT_MIN_ICON`,
/// until the surface leaves `SCREEN_ROOM` at each end of the screen.
pub const FIT_MIN_ICON: f32 = 20.0;
pub const SCREEN_ROOM: f32 = 8.0;
/// Initial of an application without icon, as a share of the tile.
pub const LETTER_RATIO: f32 = 0.42;
/// Scale the icon files are looked up for, as in the launcher: a scalable icon is drawn at the
/// screen's own size, a fixed one is sharp on a scale 2 screen and scaled down on the others.
pub const ICON_SCALE: u32 = 2;

/// Dock menu (Menus board): width, gap above the bar, height of the header with the
/// application name.
pub const MENU_WIDTH: f32 = 240.0;
/// The dock's own menu, wider for « Afficher Sherlock dans le Dock » and its check mark.
pub const OWN_MENU_WIDTH: f32 = 290.0;
pub const MENU_GAP: f32 = 12.0;
pub const MENU_HEADER_HEIGHT: f32 = 28.0;

// Settings (`docs/dock.md`): bounds of what the configuration may ask, defaults in `metrics`.

/// Side of an icon at rest. A choice of D-21: from a small 32 to a large 96 on the 1440 × 900
/// reference screen.
pub const ICON_SIZE_MIN: f32 = 32.0;
pub const ICON_SIZE_MAX: f32 = 96.0;
/// Magnification factor, 1 for none.
pub const MAGNIFICATION_MIN: f32 = 1.0;
pub const MAGNIFICATION_MAX: f32 = 2.0;

const _: () = {
    assert!(
        ICON_SIZE_MIN <= crate::metrics::DOCK_ICON && crate::metrics::DOCK_ICON <= ICON_SIZE_MAX
    );
    assert!(MAGNIFICATION_MIN <= crate::metrics::DOCK_MAGNIFICATION);
    assert!(crate::metrics::DOCK_MAGNIFICATION <= MAGNIFICATION_MAX);
};

// Motion.

/// Magnification of the icons. The board uses `cubic-bezier(0.2, 0.9, 0.3, 1.25)` over 150 ms:
/// a peak of about 8 % past the target near 97 ms. This spring (damping ratio 0.63) peaks at
/// the same time with the same overshoot and is within 2 % of its target at 150 ms.
pub const SPRING: Spring = Spring::new(1740.0, 52.6);
/// Fade of the label (`opacity 120ms` on the board).
pub const LABEL_FADE_MS: u64 = 120;

// Motion of lot D-21c, after macOS: the dot of an application that opens or closes its last
// window fades, and the menu of an icon unfolds from the icon like the menus of the bar.

/// A swipe down over an icon opens App Expose once the scroll it sends goes this far down
/// (logical pixels; a notch of a mouse wheel is enough), each scroll coming within
/// `EXPOSE_SWIPE_GAP` of the previous one. A choice of D-21c2, to review on the machine.
pub const EXPOSE_SWIPE: f32 = 40.0;
pub const EXPOSE_SWIPE_GAP: Duration = Duration::from_millis(250);

/// The dot under an icon appearing or going: the fade of an icon arriving.
pub const DOT_FADE: Duration = ICON_FADE;
/// The menu of an icon opening and closing: the spring, fade and scale of the bar's panels.
pub const MENU_SPRING: Spring = crate::panels::OPEN_SPRING;
pub const MENU_FADE: Duration = crate::panels::OPEN_FADE;
pub const MENU_SCALE: f32 = crate::panels::OPEN_SCALE;

// Motion of batch D-21b. The board shows none of it: these follow macOS, with the springs and
// the fade of `motion`.

/// An icon arriving or leaving: its room in the bar and its scale, from 0 to 1 or back (the
/// spring of a window opening, overshoot of 2 %).
pub const ARRIVAL_SPRING: Spring = motion::OPEN_SPRING;
/// Fade of an icon arriving or leaving: the fade of a window opening.
pub const ICON_FADE: Duration = motion::FADE;
/// Icons moving aside or closing up, and a dropped icon flying to its place (the spring of a
/// window snapping, overshoot of 3 %).
pub const SHIFT_SPRING: Spring = motion::SNAP_SPRING;

/// Bounce of an icon while its application starts: height of a hop, as a share of the icon
/// side, and its duration. A choice of D-21b, close to macOS.
pub const BOUNCE_HEIGHT: f32 = 0.5;
pub const BOUNCE_PERIOD: Duration = Duration::from_millis(600);
/// The icon stops bouncing after this long even when no window of the application came.
pub const BOUNCE_TIMEOUT: Duration = Duration::from_secs(10);
/// Hops of an icon whose window asks for attention, refused the keyboard (lot Q-52): a few,
/// then it rests, as on macOS for a request that is not critical.
pub const ATTENTION_HOPS: u32 = 3;

/// Distance the pointer travels with the button held before the icon follows it: under it, a
/// press and a release make a click.
pub const DRAG_THRESHOLD: f32 = 4.0;
/// Opacity of an icon dragged out of the dock, where letting it go removes it.
pub const DRAG_OUT_OPACITY: f32 = 0.5;

/// A pinned application let go out of the dock goes up in a puff of smoke, as on macOS (lot
/// D-21d): its duration, its puffs set around the icon, how far they drift and how big they
/// grow, as shares of the icon side. Choices of D-21d, to review with the design.
pub const POOF_DURATION: Duration = Duration::from_millis(400);
pub const POOF_PUFFS: usize = 5;
pub const POOF_DRIFT: (f32, f32) = (0.10, 0.42);
pub const POOF_RADIUS: (f32, f32) = (0.20, 0.34);
/// An open application dragged across the separator changes side once the pointer is this
/// share of an icon past it: it does not flap back and forth on the line.
pub const CROSS_MARGIN: f32 = 0.25;

// Hiding (batch D-18c2): `AutoHide`, `docs/dock.md`.

/// Band along the screen edge where a hidden dock still takes the pointer, to come back.
pub const HIDE_STRIP: f32 = 2.0;
/// How long the pointer rests against that band before the dock comes back (lot D-21d): as on
/// macOS, a short wait, so that a pointer passing by the edge, or aiming at the bottom of a
/// fullscreen window, does not bring it out by mistake.
pub const REVEAL_DELAY: Duration = Duration::from_millis(150);
/// A dock that came back over a maximized window hides again this long after the pointer left
/// it.
pub const HIDE_DELAY: Duration = Duration::from_millis(300);
/// The dock sliding off the screen and back: it answers a window being maximized or restored,
/// like the top bar, so it moves with the same spring.
pub const HIDE_SPRING: Spring = motion::TOP_BAR_SPRING;

// Colors. The dock bar, its label, dots and separator take the palette shown
// (`theme::palette`); the tiles keep their colors in both themes (`docs/design/THEME-CLAIR.md`).

/// Tile of an application whose icon is not found, and its initial (the « Fichiers » tile of the board).
pub const FALLBACK_TILE: Color = Palette::DARK.blue_dark;
pub const FALLBACK_LETTER: Color = Palette::DARK.cream;

/// Dock texts, in French.
/// The dock's texts, translated (`locales/<lang>/dock.ftl`, lot I-02).
pub mod text {
    use crate::i18n::Tr;

    /// Name of the Sherlock icon, in its label and menu.
    pub const SHERLOCK: Tr = Tr("dock-sherlock");
    pub const OPEN: Tr = Tr("dock-open");
    pub const NEW_WINDOW: Tr = Tr("dock-new-window");
    /// « Lancer avec la carte graphique dédiée »: also in the menu of the applications view.
    pub const ON_DEDICATED_GPU: Tr = Tr("dock-on-dedicated-gpu");
    pub const KEEP: Tr = Tr("dock-keep");
    pub const UNPIN: Tr = Tr("dock-unpin");
    /// The button that opens the applications view (D-41), in its label and menu.
    pub const APPLICATIONS: Tr = Tr("dock-applications");
    // The trash at the end of the dock (D-21j).
    pub const TRASH: Tr = Tr("dock-trash");
    pub const EMPTY_TRASH: Tr = Tr("dock-empty-trash");
    pub const EMPTY_TRASH_CONFIRM: Tr = Tr("dock-empty-trash-confirm");
    // The downloads stack (D-21k).
    pub const OPEN_IN_EVIDENCE: Tr = Tr("dock-open-in-evidence");

    /// Over a fan that shows fewer than the folder holds (lot Q-73): « 12 de plus dans
    /// Evidence ».
    pub fn more_in_evidence(more: usize) -> String {
        crate::t!("dock-more-in-evidence", more = more)
    }
    pub const STACK_EMPTY: Tr = Tr("dock-stack-empty");
    // The menu of the stack, as macOS's (D-21k2): its headings, their choices.
    pub const SORT_BY: Tr = Tr("dock-sort-by");
    pub const SORT_NAME: Tr = Tr("dock-sort-name");
    pub const SORT_ADDED: Tr = Tr("dock-sort-added");
    pub const SORT_MODIFIED: Tr = Tr("dock-sort-modified");
    pub const SORT_CREATED: Tr = Tr("dock-sort-created");
    pub const SORT_KIND: Tr = Tr("dock-sort-kind");
    pub const DISPLAY_AS: Tr = Tr("dock-display-as");
    pub const DISPLAY_FOLDER: Tr = Tr("dock-display-folder");
    pub const DISPLAY_STACK: Tr = Tr("dock-display-stack");
    pub const VIEW_AS: Tr = Tr("dock-view-as");
    pub const VIEW_FAN: Tr = Tr("dock-view-fan");
    pub const VIEW_GRID: Tr = Tr("dock-view-grid");
    pub const VIEW_LIST: Tr = Tr("dock-view-list");
    pub const VIEW_AUTOMATIC: Tr = Tr("dock-view-automatic");
    pub const REMOVE_FROM_DOCK: Tr = Tr("dock-remove-from-dock");
    /// The dock's own menu: the stack back in the dock.
    pub const SHOW_DOWNLOADS: Tr = Tr("dock-show-downloads");
    /// « Ouvrir « Téléchargements » », with the folder's name.
    pub fn open_folder(name: &str) -> String {
        crate::t!("dock-open-folder", name = name)
    }
    pub const QUIT: Tr = Tr("dock-quit");
    // The options of an icon and the end of its menu (D-21i).
    pub const OPTIONS: Tr = Tr("dock-options");
    pub const OPEN_AT_LOGIN: Tr = Tr("dock-open-at-login");
    pub const SHOW_IN_EVIDENCE: Tr = Tr("dock-show-in-evidence");
    pub const HIDE: Tr = Tr("dock-hide");
    pub const FORCE_QUIT: Tr = Tr("dock-force-quit");
    /// App Expose (lot D-21c2): Mission Control on the windows of one application.
    pub const SHOW_ALL: Tr = Tr("dock-show-all");
    /// Title of the dock's own menu: a right click on its separator or between its icons.
    pub const DOCK: Tr = Tr("dock-dock");
    /// The entry of the dock's own menu that puts Sherlock back, or takes it out (checked).
    pub const SHOW_SHERLOCK: Tr = Tr("dock-show-sherlock");

    /// Number of open windows, at the top right of the menu, like « 3 en marche » on the board.
    pub fn windows(count: usize) -> String {
        crate::t!("dock-windows", count = count)
    }
}

/// The « Applications » button (D-41): nine squares on a slate tile, in the style of the
/// application icons of `app_icon` (24 grid, tile radius 5.28, faint white border).
pub fn applications_icon() -> String {
    const PLACES: [f32; 3] = [5.3, 10.3, 15.3];
    let squares: String = (0..9)
        .map(|n| {
            // The middle one in the accent green, the others cream.
            let fill = if n == 4 {
                hex(crate::color::ACCENT)
            } else {
                hex(crate::color::CREAM)
            };
            let (x, y) = (PLACES[n % 3], PLACES[n / 3]);
            format!(
                "<rect x=\"{x}\" y=\"{y}\" width=\"3.4\" height=\"3.4\" rx=\"1\" fill=\"{fill}\"/>"
            )
        })
        .collect();
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><defs><clipPath id=\"tile\">\
         <path d=\"{shape}\"/></clipPath></defs><g clip-path=\"url(#tile)\">\
         <rect width=\"24\" height=\"24\" fill=\"{tile}\"/>{squares}</g><path d=\"{edge}\" \
         fill=\"none\" stroke=\"white\" stroke-opacity=\".1\" stroke-width=\".18\"/></svg>",
        tile = hex(crate::color::TILE_APPLICATIONS),
        shape = tile_shape(),
        edge = tile_edge(),
    )
}

/// The trash of the dock (lot D-21j): a bin on the dock's tile, drawn with `Icon::Trash`'s
/// strokes in cream, and when it is full, sheets of paper in it.
pub fn trash_icon(full: bool) -> String {
    let papers = if full {
        format!(
            "<path d=\"M9.5 9.5l1 7M14.5 9.5l-1 7M12 9v7.5\" stroke=\"{}\" stroke-width=\"1.3\" \
             stroke-linecap=\"round\"/>",
            hex(crate::color::ACCENT)
        )
    } else {
        String::new()
    };
    stroked_tile(crate::icon::Icon::Trash.path(), &papers)
}

/// The icons of SherlockOS's own theme for the places of the dock (lot Q-69): `user-trash`,
/// `user-trash-full`, `folder-download`, as SVG documents compiled in. Looked up before the
/// installed icon theme. Empty until the files are drawn: add them under `assets/icons/` and
/// list them here, as `("user-trash", include_str!("../../../assets/icons/user-trash.svg"))`.
pub const PLACE_ICONS: &[(&str, &str)] = &[];

/// The SVG of SherlockOS's own icon `name` for a place of the dock, if it has one.
pub fn place_icon(name: &str) -> Option<&'static str> {
    PLACE_ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, svg)| *svg)
}

/// The downloads stack of the dock (lot D-21k): `Icon::Download`'s arrow over a folder.
pub fn stack_icon() -> String {
    let folder = crate::icon::Icon::Folder.path();
    let arrow = format!(
        "<g transform=\"translate(7.2 7.8) scale(.4)\" fill=\"none\" stroke=\"{}\" \
         stroke-width=\"3\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{}\"/></g>",
        hex(crate::color::ACCENT),
        crate::icon::Icon::Download.path()
    );
    stroked_tile(folder, &arrow)
}

/// A card of the stack of the downloads, as macOS draws a stack (lot D-21k2): a picture's PNG,
/// or the glyph of its kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PileCard {
    Png(Vec<u8>),
    Glyph(crate::icon::Icon),
}

/// The stack of the downloads as its newest items, up to three cards, the newest in front, the
/// others behind it, turned a little and shifted as a stack of photos.
pub fn stack_pile(cards: &[PileCard]) -> String {
    pile_document(cards, "")
}

/// `stack_pile` laid over the folder's icon (lot Q-69): smaller, low in the folder, so that
/// the folder still shows around it.
pub fn stack_pile_over_folder(cards: &[PileCard]) -> String {
    pile_document(cards, "translate(4.2 5.6) scale(.65)")
}

fn pile_document(cards: &[PileCard], transform: &str) -> String {
    // Back to front: the oldest of the three first.
    const PLACES: [(f32, f32, f32); 3] = [(-9.0, -1.2, 0.6), (7.0, 1.2, -0.2), (0.0, 0.0, 0.0)];
    let shown = &cards[..cards.len().min(3)];
    let start = PLACES.len() - shown.len();
    let mut body = String::new();
    for (card, (angle, dx, dy)) in shown.iter().rev().zip(&PLACES[start..]) {
        let inner = match card {
            PileCard::Png(bytes) => format!(
                "<image x=\"4.6\" y=\"4.6\" width=\"14.8\" height=\"14.8\" \
                 preserveAspectRatio=\"xMidYMid slice\" href=\"data:image/png;base64,{}\"/>",
                base64(bytes)
            ),
            PileCard::Glyph(icon) => format!(
                "<g transform=\"translate(6.6 6.6) scale(.45)\" fill=\"none\" stroke=\"{}\" \
                 stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\
                 <path d=\"{}\"/></g>",
                hex(crate::color::TILE_APPLICATIONS),
                icon.path()
            ),
        };
        body.push_str(&format!(
            "<g transform=\"translate({dx} {dy}) rotate({angle} 12 12)\"><rect x=\"4\" y=\"4\" \
             width=\"16\" height=\"16\" rx=\"2\" fill=\"{paper}\" stroke=\"black\" \
             stroke-opacity=\".18\" stroke-width=\".3\"/>{inner}</g>",
            paper = hex(crate::color::CREAM),
        ));
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><g transform=\"{transform}\">\
         {body}</g></svg>"
    )
}

/// Standard base64 of `bytes`, for a picture written in a document.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(TABLE[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The tile of the icons the dock draws, on their 24 grid: radius 5.28 as the application
/// icons, with the continuous corner of every surface (lot UI-14b).
fn tile_shape() -> String {
    crate::corner::svg_path(0.0, 0.0, 24.0, 24.0, 5.28)
}

/// Its faint white edge, half a stroke inside.
fn tile_edge() -> String {
    crate::corner::svg_path(0.09, 0.09, 23.82, 23.82, 5.19)
}

/// A dock tile with `path` stroked in cream over it, then `extra` (lots D-21j, D-21k).
fn stroked_tile(path: &str, extra: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path d=\"{shape}\" \
         fill=\"{tile}\"/><g transform=\"translate(2.4 2.4) scale(.8)\" \
         fill=\"none\" stroke=\"{ink}\" stroke-width=\"1.6\" stroke-linecap=\"round\" \
         stroke-linejoin=\"round\"><path d=\"{path}\"/></g>{extra}<path d=\"{edge}\" \
         fill=\"none\" stroke=\"white\" stroke-opacity=\".1\" stroke-width=\".18\"/></svg>",
        tile = hex(crate::color::TILE_APPLICATIONS),
        ink = hex(crate::color::CREAM),
        shape = tile_shape(),
        edge = tile_edge(),
    )
}

// The grid of a stack (lot D-21k), opened over the dock: columns, a cell and its icon, the gap
// between cells, the padding around them, the height of the button below.
pub const STACK_COLUMNS: usize = 4;
pub const STACK_CELL: (f32, f32) = (96.0, 88.0);
pub const STACK_ICON: f32 = 44.0;
pub const STACK_GAP: f32 = 4.0;
pub const STACK_PADDING: f32 = 12.0;
pub const STACK_FOOTER: f32 = 40.0;
/// Rows of the grid shown at once; past them it scrolls (lot D-21k2).
pub const STACK_ROWS: usize = 4;

// The fan of a stack, as macOS's (lot D-21k2): `FAN_MAX` items at most, rising in an arc over
// the icon, the first at the bottom: a row each, its icon, its name in a pill on its left. The
// arc leans `FAN_ARC` to the right at its top. The rows come out of the icon one after the
// other, `FAN_STAGGER` of the opening apart, on the spring of the menus.
pub const FAN_MAX: usize = 10;

/// An icon that refuses the files dragged over it (lot D-21n): dimmed to this opacity. One that
/// takes them wears the focus ring.
pub const DROP_REFUSED_OPACITY: f32 = 0.4;
pub const FAN_ROW: f32 = 56.0;
pub const FAN_ICON: f32 = 48.0;
/// Half the width of the fan: its surface is centred on the icon, the items' icons over it, their
/// names on the left, the arc on the right.
pub const FAN_HALF: f32 = 260.0;
/// Width of a name, at most: longer, it ends with « … ».
pub const FAN_LABEL_MAX: f32 = 200.0;
pub const FAN_ARC: f32 = 44.0;
pub const FAN_LABEL_GAP: f32 = 10.0;
pub const FAN_STAGGER: f32 = 0.07;

/// Size of the fan of `count` items: width, then height.
pub fn fan_size(count: usize) -> (f32, f32) {
    let rows = count.clamp(1, FAN_MAX) as f32;
    (
        2.0 * FAN_HALF,
        STACK_FOOTER + rows * FAN_ROW + STACK_PADDING,
    )
}

/// How far right the row `from_bottom` of `rows` sits, on the arc: nothing at the bottom,
/// `FAN_ARC` at the top, bending more as it rises.
pub fn fan_offset(from_bottom: usize, rows: usize) -> f32 {
    let top = rows.saturating_sub(1).max(1) as f32;
    let t = from_bottom as f32 / top;
    FAN_ARC * t * t
}

/// Size of the list of a stack of `count` items, as a menu: width, then height.
pub fn list_size(count: usize) -> (f32, f32) {
    let rows = (count + 1) as f32;
    let separator = crate::metrics::BORDER_WIDTH + 2.0 * crate::metrics::MENU_SEPARATOR_MARGIN.0;
    let height = 2.0 * crate::metrics::MENU_PADDING
        + MENU_HEADER_HEIGHT
        + rows * crate::metrics::MENU_ITEM_HEIGHT
        + separator;
    (OWN_MENU_WIDTH, height)
}

/// Size of the grid of a stack of `count` items: width, then height.
pub fn stack_size(count: usize) -> (f32, f32) {
    let columns = count.clamp(1, STACK_COLUMNS);
    // Past `STACK_ROWS` rows, the grid scrolls (lot D-21k2).
    let rows = count.div_ceil(STACK_COLUMNS).clamp(1, STACK_ROWS);
    let width =
        2.0 * STACK_PADDING + columns as f32 * STACK_CELL.0 + (columns - 1) as f32 * STACK_GAP;
    let height = 2.0 * STACK_PADDING
        + MENU_HEADER_HEIGHT
        + rows as f32 * STACK_CELL.1
        + (rows - 1) as f32 * STACK_GAP
        + STACK_FOOTER;
    // Wide enough for its header and its button.
    (width.max(MENU_WIDTH), height)
}

/// A cell of a stack's grid: `picture` over `name`, which ends with « … » when too long; a
/// hover veil and a press, as a menu entry.
#[cfg(feature = "iced")]
pub fn stack_cell<'a, Message: Clone + 'a>(
    picture: impl Into<iced::Element<'a, Message>>,
    name: &'a str,
    on_press: Message,
) -> iced::Element<'a, Message> {
    use iced::widget::column;
    // As wide as the name, at most the cell: centered, or ended with « … ».
    let name = crate::ellipsis::ellipsis(name).size(crate::typography::SMALL_SIZE);
    let name = iced::widget::container(name)
        .width(iced::Length::Fill)
        .align_x(iced::alignment::Horizontal::Center);
    let content = column![picture.into(), name]
        .spacing(crate::metrics::GAP_INLINE)
        .align_x(iced::Alignment::Center)
        .width(iced::Length::Fill);
    let mut cell = crate::component::Control::new(
        content,
        crate::theme::menu_item,
        Some(on_press),
        crate::metrics::MENU_ITEM_RADIUS,
    );
    cell.press_scale = crate::decorations::PRESS_SCALE;
    cell.button = cell
        .button
        .width(STACK_CELL.0)
        .height(STACK_CELL.1)
        .padding([10.0, 6.0]);
    cell.into()
}

fn hex(c: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

#[cfg(feature = "iced")]
pub use styles::*;

#[cfg(feature = "iced")]
mod styles {
    use iced::widget::container;
    use iced::{Background, Border, Theme, border};

    use super::*;
    use crate::metrics;
    use crate::theme::palette;

    fn fill(c: Color, edge: Border) -> container::Style {
        container::Style {
            background: Some(Background::Color(c.into())),
            border: edge,
            ..container::Style::default()
        }
    }

    /// Dock bar: dock glass, its border, radius 22. Blur and shadow are the compositor's job.
    pub fn bar(theme: &Theme) -> container::Style {
        let p = palette(theme);
        let edge = border::width(metrics::BORDER_WIDTH)
            .color(p.dock_border)
            .rounded(metrics::DOCK_RADIUS);
        fill(p.dock_glass, edge)
    }

    /// Tile behind an icon drawn by the dock, at the icon radius (27 % of its side).
    pub fn tile(tint: Color, side: f32) -> impl Fn(&Theme) -> container::Style {
        move |_| {
            fill(
                tint,
                border::rounded(side * metrics::DOCK_ICON_RADIUS_RATIO),
            )
        }
    }

    /// Label above the hovered icon, cream like Sherlock's bubbles, faded by `opacity`.
    /// The tile of an item of the fan (lot D-21k2): a card of glass under its glyph.
    pub fn fan_tile(theme: &Theme) -> container::Style {
        let p = crate::theme::palette(theme);
        container::Style {
            background: Some(Background::Color(p.card.into())),
            border: Border::default()
                .rounded(crate::metrics::CARD_RADIUS)
                .width(crate::metrics::BORDER_WIDTH)
                .color(p.card_border),
            ..container::Style::default()
        }
    }

    pub fn label(opacity: f32) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = palette(theme);
            let tint = Color {
                a: p.cream.a * opacity,
                ..p.cream
            };
            container::Style {
                text_color: Some(
                    Color {
                        a: opacity,
                        ..p.text_on_cream
                    }
                    .into(),
                ),
                ..fill(tint, border::rounded(LABEL_RADIUS))
            }
        }
    }

    /// Separator before the open applications that are not pinned.
    pub fn separator(theme: &Theme) -> container::Style {
        fill(palette(theme).dock_separator, Border::default())
    }

    /// Dot below an open application. The board draws no active application: the active one
    /// takes the green of the active state.
    /// Dot of an open application, green when it is in front, at `opacity` while it fades.
    pub fn dot(active: bool, opacity: f32) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let p = palette(theme);
            let tint = if active { p.accent } else { p.logo_dot };
            let tint = Color {
                a: tint.a * opacity.clamp(0.0, 1.0),
                ..tint
            };
            fill(tint, border::rounded(DOT / 2.0))
        }
    }

    /// A puff of the smoke of an unpinned application, at `opacity`: the secondary text color,
    /// light in the dark theme and dark in the light one, like a cloud over the desktop.
    pub fn poof(radius: f32, opacity: f32) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let tint = palette(theme).text_secondary;
            let tint = Color {
                a: tint.a * opacity.clamp(0.0, 1.0),
                ..tint
            };
            fill(tint, border::rounded(radius))
        }
    }

    /// Keyboard focus ring around an icon of `side`.
    pub fn ring(side: f32) -> impl Fn(&Theme) -> container::Style {
        move |theme| container::Style {
            border: border::width(metrics::FOCUS_RING_WIDTH)
                .color(palette(theme).focus_ring)
                .rounded(side * metrics::DOCK_ICON_RADIUS_RATIO + metrics::FOCUS_RING_GAP),
            ..container::Style::default()
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_fan_leans_right_as_it_rises_and_the_grid_scrolls_past_four_rows() {
        assert_eq!(super::fan_offset(0, 5), 0.0);
        assert_eq!(super::fan_offset(4, 5), super::FAN_ARC);
        assert!(
            super::fan_offset(2, 5) < super::FAN_ARC / 2.0,
            "bending as it rises"
        );
        assert_eq!(super::stack_size(48), super::stack_size(16));
        assert!(super::fan_size(3).1 < super::fan_size(10).1);
        assert_eq!(super::fan_size(30), super::fan_size(10));
    }

    #[test]
    fn a_picture_goes_in_base64_and_the_pile_has_three_cards_at_most() {
        assert_eq!(super::base64(b"Man"), "TWFu");
        assert_eq!(super::base64(b"Ma"), "TWE=");
        assert_eq!(super::base64(b"M"), "TQ==");
        let glyph = super::PileCard::Glyph(crate::icon::Icon::Document);
        let pile = super::stack_pile(&[glyph.clone(), glyph.clone(), glyph.clone(), glyph]);
        assert_eq!(pile.matches("<rect").count(), 3);
        let png = super::PileCard::Png(b"abc".to_vec());
        assert!(super::stack_pile(&[png]).contains("base64,YWJj"));
    }

    use super::*;
    use crate::motion::Animation;
    use std::time::Duration;

    #[test]
    fn the_spring_follows_the_board_transition() {
        let animation = Animation::new(SPRING, 0.0, 1.0, Duration::ZERO);
        let values: Vec<f64> = (0..=400)
            .map(|t| animation.value(Duration::from_millis(t)))
            .collect();
        let (peak_at, peak) = values
            .iter()
            .copied()
            .enumerate()
            .fold(
                (0, 0.0),
                |best, (t, v)| if v > best.1 { (t, v) } else { best },
            );
        // The board's cubic-bezier peaks near 97 ms, about 7.8 % past the target.
        assert!((90..=105).contains(&peak_at), "peak at {peak_at} ms");
        assert!(peak > 1.06 && peak < 1.09, "peak of {peak}");
        // Within 2 % at the 150 ms of the transition, settled to 1 % soon after.
        assert!((values[150] - 1.0).abs() < 0.02, "{}", values[150]);
        assert!(values[200..].iter().all(|v| (v - 1.0).abs() < 0.01));
    }

    #[test]
    fn the_window_count_agrees_in_number() {
        assert_eq!(text::windows(1), "1 fenêtre");
        assert_eq!(text::windows(3), "3 fenêtres");
    }

    #[test]
    fn the_label_and_the_dots_read_in_both_themes() {
        for p in [&Palette::DARK, &Palette::LIGHT] {
            assert!(p.text_on_cream.contrast(p.cream) >= 4.5);
            // The open dot, a non-text element, on the dock glass over the desktop.
            let glass = p.dock_glass.over(p.desktop);
            assert!(p.logo_dot.contrast(glass) >= 3.0, "{:?}", p.logo_dot);
        }
        assert!(FALLBACK_LETTER.contrast(FALLBACK_TILE) >= 4.5);
    }
}
