//! Folder icons, filled in the manner of the Finder (lot E-16): a body in the blue of
//! SherlockOS over a lighter back with its tab, and for the folders of the user (Documents,
//! Downloads, Pictures…) and the trash, their pictogram engraved on the body. Same in both
//! themes, as a folder is an object rather than a line of the interface. Drawn at any size,
//! centered in its square, the shape keeping the same place at every scale.

use std::cell::RefCell;
use std::collections::HashMap;

use iced::widget::svg;
use iced::{Element, Length};

use crate::color::{self, Color};
use crate::icon::Icon;
use crate::metrics;

/// Side of the drawing grid of a folder.
pub const GRID: f32 = 32.0;
/// Back and tab: the light blue.
pub const BACK: Color = color::BLUE_LIGHT;
/// Body: the bright blue of SherlockOS.
pub const BODY: Color = color::BLUE_BRIGHT;
/// The pictogram engraved on the body, and its light edge below.
pub const ENGRAVING: Color = color::BLUE_DARK;
pub const ENGRAVING_ALPHA: f32 = 0.85;
pub const ENGRAVING_EDGE_ALPHA: f32 = 0.45;
/// Side of the pictogram on the 32 grid.
pub const PICTOGRAM: f32 = 11.0;

/// The folders with a face of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Folder {
    Plain,
    Home,
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Music,
    Videos,
    Trash,
}

impl Folder {
    pub const ALL: [Self; 9] = [
        Self::Plain,
        Self::Home,
        Self::Desktop,
        Self::Documents,
        Self::Downloads,
        Self::Pictures,
        Self::Music,
        Self::Videos,
        Self::Trash,
    ];

    /// The pictogram engraved on the body, none on a plain folder.
    pub fn pictogram(self) -> Option<Icon> {
        Some(match self {
            Self::Plain => return None,
            Self::Home => Icon::Home,
            Self::Desktop => Icon::Desktop,
            Self::Documents => Icon::Document,
            Self::Downloads => Icon::Download,
            Self::Pictures => Icon::Image,
            Self::Music => Icon::Music,
            Self::Videos => Icon::Video,
            Self::Trash => Icon::Trash,
        })
    }

    /// Its name in an icon theme (the Icon Naming specification's `Places`): SherlockOS's
    /// theme may hold a picture of its own, shown in place of the drawing.
    pub fn theme_name(self) -> &'static str {
        match self {
            Self::Plain => "folder",
            Self::Home => "user-home",
            Self::Desktop => "user-desktop",
            Self::Documents => "folder-documents",
            Self::Downloads => "folder-download",
            Self::Pictures => "folder-pictures",
            Self::Music => "folder-music",
            Self::Videos => "folder-videos",
            Self::Trash => "user-trash",
        }
    }

    /// The drawing, without the `<svg>` around it, on the 32 grid: to lay inside another
    /// drawing (the picture of a drag).
    pub fn shapes(self) -> String {
        let fill = |c: Color| format!("rgb({},{},{})", c.r, c.g, c.b);
        // The back, its tab on the left, a little higher than the body.
        let back = "M2.5 7.5A1.5 1.5 0 0 1 4 6h7.6a1.5 1.5 0 0 1 1.1.5L14.6 8.5H28a1.5 1.5 0 0 1 \
                    1.5 1.5V25H2.5z";
        // The body, a rounded rectangle in front, with a thin light line along its top.
        let body = "M2.5 12.5A1.5 1.5 0 0 1 4 11h24a1.5 1.5 0 0 1 1.5 1.5v12A1.5 1.5 0 0 1 28 \
                    26H4a1.5 1.5 0 0 1-1.5-1.5z";
        let mut out = format!(
            "<path d=\"{back}\" fill=\"{back_fill}\"/><path d=\"{body}\" fill=\"{body_fill}\"/>\
             <path d=\"M4 11.6h24\" stroke=\"#fff\" stroke-opacity=\"0.35\" stroke-width=\"0.8\"/>",
            back_fill = fill(BACK),
            body_fill = fill(BODY),
        );
        if let Some(icon) = self.pictogram() {
            let scale = PICTOGRAM / metrics::ICON_GRID;
            // Centered on the body (x 2.5–29.5, y 11–26).
            let (x, y) = (16.0 - PICTOGRAM / 2.0, 18.5 - PICTOGRAM / 2.0);
            let stroke = metrics::ICON_STROKE * 1.25;
            let path = icon.path();
            let glyph = |dy: f32, color: Color, alpha: f32| {
                format!(
                    "<path transform=\"translate({x} {y}) scale({scale})\" d=\"{path}\" \
                     fill=\"none\" stroke=\"{stroke_color}\" stroke-opacity=\"{alpha}\" \
                     stroke-width=\"{stroke}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                    y = y + dy,
                    stroke_color = fill(color),
                )
            };
            // Engraved: a light edge just below, the cut in the dark blue over it.
            out.push_str(&glyph(0.5, Color::rgb(255, 255, 255), ENGRAVING_EDGE_ALPHA));
            out.push_str(&glyph(0.0, ENGRAVING, ENGRAVING_ALPHA));
        }
        out
    }

    /// The full SVG document.
    pub fn svg(self) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {GRID} {GRID}\">{}</svg>",
            self.shapes()
        )
    }

    /// The SVG handle, made once per folder.
    pub fn handle(self) -> svg::Handle {
        thread_local! {
            static MADE: RefCell<HashMap<Folder, svg::Handle>> = RefCell::new(HashMap::new());
        }
        MADE.with(|made| {
            made.borrow_mut()
                .entry(self)
                .or_insert_with(|| svg::Handle::from_memory(self.svg().into_bytes()))
                .clone()
        })
    }
}

/// The folder icon in a square of `size`, in its own colors.
pub fn icon<'a, Message: 'a>(folder: Folder, size: f32) -> Element<'a, Message> {
    svg(folder.handle())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_folder_is_filled_and_the_special_ones_carry_their_pictogram() {
        for folder in Folder::ALL {
            let svg = folder.svg();
            assert!(svg.contains(&format!("rgb({},{},{})", BODY.r, BODY.g, BODY.b)));
            assert!(svg.contains(&format!("rgb({},{},{})", BACK.r, BACK.g, BACK.b)));
            assert_eq!(
                folder.pictogram().is_some(),
                svg.contains(&format!(
                    "rgb({},{},{})",
                    ENGRAVING.r, ENGRAVING.g, ENGRAVING.b
                )),
                "{folder:?}"
            );
            if let Some(icon) = folder.pictogram() {
                assert!(svg.contains(icon.path()), "{folder:?}");
            }
        }
    }

    // The pictogram is drawn inside the body.
    const _: () = assert!(16.0 - PICTOGRAM / 2.0 > 2.5 && 18.5 + PICTOGRAM / 2.0 + 0.5 < 26.0);
}
