//! Applications view (lots D-41, UI-15): every installed application in a floating glass
//! panel, after the Apps of macOS Tahoe, the « Applications » mode of the launcher. No design
//! board draws it: the panel takes the launcher's glass, search row and rows
//! (`crate::launcher`), the values below follow the identity rules of `docs/identity.md`.

use crate::color::{self, Color, Palette};
use crate::launcher;
use crate::motion::{self, Spring};

// Geometry, in logical pixels: the panel keeps its sizes on every screen, as the launcher's;
// only its number of columns and its height follow the screen (`Layout::fit`).

/// The panel: the launcher's radius, padding and search row.
pub const RADIUS: f32 = launcher::RADIUS;
pub const PADDING: f32 = launcher::PADDING;
pub const SEARCH_HEIGHT: f32 = launcher::SEARCH_HEIGHT;
/// The panel is never taller than this, nor closer to the screen's edges than
/// `launcher::SCREEN_GUTTER`, nor over the dock (`launcher::dock_room`).
pub const MAX_HEIGHT: f32 = 720.0;
/// The chips of the categories: height, side padding, gap between them, room around their rows.
pub const CHIP_HEIGHT: f32 = 28.0;
pub const CHIP_PADDING: f32 = 12.0;
pub const CHIP_GAP: f32 = 6.0;
pub const CHIPS_PADDING: f32 = 10.0;
/// Side of an application icon in the grid, and the side and scale its file is looked up for.
pub const ICON: f32 = 64.0;
pub const ICON_LOOKUP: u32 = ICON as u32;
pub const ICON_SCALE: u32 = 2;
/// The rounded square of an application icon on its canvas: 824 of 1024, as macOS sizes its
/// icons and SherlockOS's theme draws them (lot UI-13b). The tile of an application without
/// icon takes the same room, so that it looks the same size beside the others.
pub const ICON_BODY: f32 = 824.0 / 1024.0;
/// Tile of an application without icon: radius as a share of the icon, initial as a share.
pub const TILE_RADIUS_RATIO: f32 = crate::metrics::DOCK_ICON_RADIUS_RATIO;
pub const LETTER_RATIO: f32 = 0.42;
/// A cell of the grid: its width, the padding around the icon and its name, the gap between
/// them, its radius.
pub const CELL_WIDTH: f32 = 112.0;
pub const CELL_PADDING: f32 = 8.0;
pub const LABEL_GAP: f32 = 6.0;
pub const CELL_RADIUS: f32 = 14.0;
/// Height of the line of a name.
pub const LABEL_HEIGHT: f32 = crate::typography::UI_SIZE * crate::typography::LINE_HEIGHT;
/// Room on the sides of the grid, inside the panel.
pub const GRID_PADDING: f32 = 6.0;
/// Columns of the grid: one at least, seven at most.
pub const MIN_COLUMNS: usize = 1;
pub const MAX_COLUMNS: usize = 7;
/// The list: the launcher's rows, its application icon.
pub const ROW_HEIGHT: f32 = launcher::ROW_HEIGHT;
pub const ROW_PADDING: f32 = launcher::ROW_PADDING;
pub const LIST_ICON: f32 = launcher::APP_ICON;
/// Room kept above a cell the keyboard brings into view, so that its label shows too.
pub const REVEAL_MARGIN: f32 = CELL_PADDING;
/// The menu of an application: the dock menu's width, and its least distance from the screen
/// edges.
pub const MENU_WIDTH: f32 = crate::dock::MENU_WIDTH;
pub const MENU_MARGIN: f32 = 8.0;

/// Height of a cell: its padding, the icon, the gap, one line of name.
pub fn cell_height() -> f32 {
    2.0 * CELL_PADDING + ICON + LABEL_GAP + LABEL_HEIGHT
}

/// Width of the name under an icon, cut with « … » past it.
pub fn label_width() -> f32 {
    CELL_WIDTH - 2.0 * CELL_PADDING
}

/// Radius of the tile of an application without icon of side `side`, and its initial's size.
pub fn tile_radius(side: f32) -> f32 {
    side * TILE_RADIUS_RATIO
}

pub fn letter_size(side: f32) -> f32 {
    crate::typography::at_least_a_pixel((side * LETTER_RATIO).round())
}

/// The panel laid out on a screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// Columns of the grid.
    pub columns: usize,
    /// Size of the panel, and its distance from the top of the screen.
    pub width: f32,
    pub height: f32,
    pub top: f32,
}

impl Layout {
    /// The panel on a screen `width` by `height` logical pixels, whatever its scale, above a
    /// dock whose icons are `dock_icon` wide: as many columns as fit within the gutters, seven
    /// at most; as tall as fits between the top gutter and the dock, `MAX_HEIGHT` at most, and
    /// centered in that room.
    pub fn fit(width: f32, height: f32, dock_icon: f32) -> Self {
        let gutter = launcher::SCREEN_GUTTER;
        let frame = 2.0 * (PADDING + crate::metrics::BORDER_WIDTH + GRID_PADDING);
        let room = (width - 2.0 * gutter - frame).max(0.0);
        let columns =
            ((room / CELL_WIDTH).floor().max(0.0) as usize).clamp(MIN_COLUMNS, MAX_COLUMNS);
        let tall = (height - gutter - launcher::dock_room(dock_icon) - gutter).max(1.0);
        let panel_height = tall.min(MAX_HEIGHT);
        Self {
            columns,
            width: (columns as f32 * CELL_WIDTH + frame).min(width).max(1.0),
            height: panel_height,
            top: gutter + (tall - panel_height) / 2.0,
        }
    }
}

// The backdrop of a surface drawn in software, which has no alpha (ADR 0018): the wallpaper,
// blurred and darkened (lot P-02c). On the GPU the compositor blurs behind the glass instead.

/// Width of the blurred copy of the wallpaper, whatever the screen: the GPU stretches it.
pub const BACKDROP_WIDTH: u32 = 480;
/// Blur of that copy, in its pixels (a Gaussian's sigma): about 50 pixels of a 1920 screen.
pub const BACKDROP_BLUR: f32 = 12.0;
/// Every wallpaper is darkened this much at least (its channels multiplied)...
pub const BACKDROP_DIM: f32 = 0.85;
/// ... and more if needed, so that no point is brighter than this relative luminance.
pub const BACKDROP_MAX_LUMINANCE: f32 = 0.11;

// Motion.

/// The glass arrives from this scale, fading in, and leaves towards it, on a spring.
pub const OPEN_SCALE: f32 = 0.94;
pub const OPEN_SPRING: Spring = motion::OPEN_SPRING;
/// The panel is open, or gone, within this share of its run.
pub const OPEN_PRECISION: f64 = 0.01;

// Colors.

/// The view's own colors; the panel, its texts, its rows and chips come from the launcher and
/// the palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    /// Laid over the desktop by a surface drawn in software, without a wallpaper to blur.
    pub veil: Color,
    /// Tile of an application without icon, and its initial.
    pub tile: Color,
    pub tile_letter: Color,
}

impl Colors {
    pub const DARK: Self = Self {
        veil: Color::rgba(6, 12, 24, 0.70),
        tile: color::BLUE_BRIGHT,
        tile_letter: color::DEEPEST,
    };

    pub const LIGHT: Self = Self::DARK;

    /// The colors that go with `palette`: the light ones under dark text, so that the light
    /// theme's opaque glass (a renderer without alpha) or its increased contrast stay light.
    pub fn of(palette: &Palette) -> &'static Self {
        if palette.text_primary.luminance() < 0.5 {
            &Self::LIGHT
        } else {
            &Self::DARK
        }
    }
}

/// Texts of the view (`locales/<lang>/apps.ftl`, ADR 0047).
pub mod text {
    use crate::i18n::Tr;

    /// Placeholder of the search field.
    pub const PLACEHOLDER: Tr = Tr("apps-placeholder");
    /// The row of the applications started lately, and the label of the grid under it.
    pub const RECENT: Tr = Tr("apps-recent");
    pub const APPLICATIONS: Tr = Tr("apps-applications");
    /// The two presentations, the tooltips of their toggle.
    pub const GRID: Tr = Tr("apps-grid");
    pub const LIST: Tr = Tr("apps-list");
    /// Nothing matches the search.
    pub const NOTHING: Tr = Tr("apps-nothing");
    /// The right-click menu of an application: pinning to the dock (`dock::text::KEEP`,
    /// `UNPIN`), then showing its desktop file in the file manager.
    pub const SHOW: Tr = Tr("apps-show");
    /// The chips of the categories (lot UI-15), in their order.
    pub const ALL: Tr = Tr("apps-all");
    pub const PRODUCTIVITY: Tr = Tr("apps-productivity");
    pub const CREATIVITY: Tr = Tr("apps-creativity");
    pub const DEVELOPMENT: Tr = Tr("apps-development");
    pub const INTERNET: Tr = Tr("apps-internet");
    pub const GAMES: Tr = Tr("apps-games");
    pub const MULTIMEDIA: Tr = Tr("apps-multimedia");
    pub const UTILITIES: Tr = Tr("apps-utilities");
    pub const SYSTEM: Tr = Tr("apps-system");
    pub const OTHER: Tr = Tr("apps-other");
}

#[cfg(feature = "iced")]
pub use styles::*;

#[cfg(feature = "iced")]
mod styles {
    use iced::widget::{button, container};
    use iced::{Background, Border, Element, Length, Theme, border};

    use super::*;
    use crate::component::Control;
    use crate::theme;

    fn colors(theme: &Theme) -> &'static Colors {
        Colors::of(theme::palette(theme))
    }

    fn fill(c: Color, edge: Border) -> container::Style {
        container::Style {
            background: Some(Background::Color(c.into())),
            border: edge,
            ..container::Style::default()
        }
    }

    /// The veil of a surface drawn in software.
    pub fn veil(theme: &Theme) -> container::Style {
        fill(colors(theme).veil, Border::default())
    }

    /// A cell of the grid or a row of the list: the selection blue when the keyboard chose it,
    /// a veil under the pointer, a denser one while pressed.
    pub fn cell(selected: bool, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, status| {
            let p = theme::palette(theme);
            let tint = match status {
                _ if selected => Some(p.selected_row),
                button::Status::Hovered => Some(p.hover),
                button::Status::Pressed => Some(p.pressed),
                _ => None,
            };
            button::Style {
                background: tint.map(|c| Background::Color(c.into())),
                text_color: p.text_primary.into(),
                border: border::rounded(radius),
                ..button::Style::default()
            }
        }
    }

    /// Tile of an application without icon, with its initial, rounded by `radius`.
    pub fn tile(radius: f32) -> impl Fn(&Theme) -> container::Style {
        move |theme| {
            let c = colors(theme);
            container::Style {
                text_color: Some(c.tile_letter.into()),
                ..fill(c.tile, border::rounded(radius))
            }
        }
    }

    /// A chip of the categories: the palette's chip, the accent green when chosen.
    fn chip_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
        move |theme, status| {
            let p = theme::palette(theme);
            let (rest, hover, pressed, text) = if active {
                (p.accent, p.accent_hover, p.accent_pressed, p.text_on_accent)
            } else {
                (p.chip, p.chip_hover, p.pressed, p.text_primary)
            };
            let tint = match status {
                button::Status::Hovered => hover,
                button::Status::Pressed => pressed,
                _ => rest,
            };
            button::Style {
                background: Some(Background::Color(tint.into())),
                text_color: text.into(),
                border: border::rounded(CHIP_HEIGHT / 2.0),
                ..button::Style::default()
            }
        }
    }

    /// A chip of the categories, with its hover and press fading, the focus ring and the
    /// pointing hand of every control.
    pub fn chip<'a, Message: Clone + 'a>(
        label: &'a str,
        active: bool,
        on_press: Message,
    ) -> Element<'a, Message> {
        let font = if active {
            crate::typography::UI_SEMIBOLD
        } else {
            crate::typography::UI
        };
        let content = container(crate::component::body(label).font(font)).center_y(Length::Fill);
        let mut control = Control::new(content, chip_style(active), Some(on_press), CHIP_HEIGHT);
        control.button = control
            .button
            .height(CHIP_HEIGHT)
            .padding([0.0, CHIP_PADDING]);
        control.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_and_chips_read_on_the_glass() {
        for palette in [&Palette::DARK, &Palette::LIGHT] {
            let glass = launcher::Colors::of(palette).panel;
            // The glass over the brightest and the darkest desktop.
            for below in [Color::rgb(255, 255, 255), Color::rgb(0, 0, 0)] {
                let panel = glass.over(below);
                for veil in [palette.hover, palette.selected_row, palette.chip] {
                    let on = veil.over(panel);
                    assert!(palette.text_primary.contrast(on) >= 4.5, "{on:?}");
                }
                let active = palette.accent.over(panel);
                assert!(palette.text_on_accent.contrast(active) >= 4.5);
            }
            let colors = Colors::of(palette);
            assert!(colors.tile_letter.contrast(colors.tile) >= 4.5);
        }
    }

    #[test]
    fn the_panel_fits_every_screen() {
        // Logical sizes: 2560 × 1600 at 1.5 and 1.25, 3840 × 2160 at 2 (1920 × 1080), 1920 ×
        // 1080 at 1.25 and 1.5, a small laptop, a projector, a phone-sized window.
        let screens = [
            (1366.0, 768.0),
            (1440.0, 900.0),
            (1920.0, 1080.0),
            (2560.0 / 1.5, 1600.0 / 1.5),
            (2560.0 / 1.25, 1600.0 / 1.25),
            (1920.0 / 1.25, 1080.0 / 1.25),
            (1280.0, 720.0),
            (1024.0, 768.0),
            (800.0, 600.0),
            (3840.0, 2160.0),
            (360.0, 640.0),
        ];
        let dock = crate::metrics::DOCK_ICON;
        for (width, height) in screens {
            let l = Layout::fit(width, height, dock);
            assert!((MIN_COLUMNS..=MAX_COLUMNS).contains(&l.columns), "{l:?}");
            let gutter = launcher::SCREEN_GUTTER;
            assert!(
                l.width <= width - 2.0 * gutter + 0.01 || l.columns == 1,
                "{l:?}"
            );
            assert!(l.top >= gutter, "{l:?}");
            let bottom = height - launcher::dock_room(dock) - gutter;
            assert!(
                l.top + l.height <= bottom + 0.01,
                "{width} × {height}: {l:?}"
            );
            assert!(l.height <= MAX_HEIGHT);
            // Centered across, by the view, and down in its room.
            assert!(((l.top - gutter) - (bottom - l.top - l.height)).abs() < 0.5);
        }
        // Seven columns from the small laptop up, a narrower panel on a small screen.
        assert_eq!(Layout::fit(1366.0, 768.0, dock).columns, MAX_COLUMNS);
        assert_eq!(Layout::fit(1920.0, 1080.0, dock).columns, MAX_COLUMNS);
        assert!(Layout::fit(800.0, 600.0, dock).columns < MAX_COLUMNS);
        assert_eq!(Layout::fit(1920.0, 1080.0, dock).height, MAX_HEIGHT);
        assert!(label_width() < CELL_WIDTH);
    }
}
