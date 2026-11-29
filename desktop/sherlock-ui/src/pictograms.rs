//! The pictograms of the projection chooser (lot D-39c): a laptop and a screen, as SVG documents
//! the compositor draws. Apart from `projection.rs`, whose interface text is checked by
//! `tests/i18n.rs`: these strings are markup, not text.

use crate::color::Color;

/// The four choices, as their pictograms draw them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    Laptop,
    Duplicate,
    Extend,
    Second,
}

/// The pictogram of a choice: a laptop and a screen, drawn as vectors on a grid of
/// `projection::PICTOGRAM_WIDTH` × `PICTOGRAM_HEIGHT`, symmetric so that its centre is the grid's. Lit in
/// `lit` (filled with `glow`), off in `off`. With « Dupliquer » both show the same window; with
/// « Étendre » one window spans both.
pub fn pictogram(picture: Picture, lit: Color, glow: Color, off: Color) -> String {
    let hex = |c: Color| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    let (laptop_on, second_on) = match picture {
        Picture::Laptop => (true, false),
        Picture::Second => (false, true),
        Picture::Duplicate | Picture::Extend => (true, true),
    };
    let screen = |x: f32, on: bool| {
        let (stroke, fill, opacity) = match on {
            true => (hex(lit), hex(glow), glow.a),
            false => (hex(off), String::from("none"), 0.0),
        };
        format!(
            "<rect x=\"{x}\" y=\"8\" width=\"44\" height=\"30\" rx=\"4\" fill=\"{fill}\" \
             fill-opacity=\"{opacity}\" stroke=\"{stroke}\" stroke-width=\"2\"/>"
        )
    };
    // The laptop: its base; the screen: its foot. Each the same width as its screen, so that
    // the whole is symmetric around the middle of the grid.
    let laptop_base = format!(
        "<path d=\"M4 44h44l-4 6H8z\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" \
         stroke-linejoin=\"round\"/>",
        hex(if laptop_on { lit } else { off })
    );
    let second_foot = format!(
        "<path d=\"M78 38v8M68 50h20\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" \
         stroke-linecap=\"round\"/>",
        hex(if second_on { lit } else { off })
    );
    let window = |x: f32, w: f32| {
        format!(
            "<rect x=\"{x}\" y=\"16\" width=\"{w}\" height=\"14\" rx=\"2\" fill=\"{}\"/>",
            hex(lit)
        )
    };
    let windows = match picture {
        Picture::Laptop => window(14.0, 24.0),
        Picture::Second => window(66.0, 24.0),
        Picture::Duplicate => window(14.0, 24.0) + &window(66.0, 24.0),
        // One window across both screens: its two halves.
        Picture::Extend => window(34.0, 14.0) + &window(56.0, 14.0),
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 104 64\">\
         <g transform=\"translate(0 3)\">{}{laptop_base}{}{second_foot}{windows}</g></svg>",
        screen(4.0, laptop_on),
        screen(56.0, second_on),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pictogram_is_symmetric_around_its_middle() {
        // The two screens and their feet: from x = 4 to 100 on a grid of 104.
        for picture in [
            Picture::Laptop,
            Picture::Duplicate,
            Picture::Extend,
            Picture::Second,
        ] {
            let svg = pictogram(
                picture,
                Color::rgb(1, 2, 3),
                Color::rgb(4, 5, 6),
                Color::rgb(7, 8, 9),
            );
            assert!(svg.contains("x=\"4\"") && svg.contains("x=\"56\""), "{svg}");
        }
    }
}
