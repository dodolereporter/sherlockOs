//! The colors of a cell: the theme's sixteen and their 256, the true colors a program gives,
//! and those it changed with OSC 4, 10 or 11; then bold, dim, inverse and hidden.

use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::color::Colors as Changed;
use alacritty_terminal::vte::ansi::{Color as Ansi, NamedColor, Rgb};
use sherlock_ui::color::Color;
use sherlock_ui::terminal::{self as look, Colors};

/// How much a dim text keeps of its color, over the background.
const DIM: f32 = 0.66;

fn from_rgb(rgb: Rgb) -> Color {
    Color::rgb(rgb.r, rgb.g, rgb.b)
}

fn to_rgb(tint: Color) -> Rgb {
    Rgb {
        r: tint.r,
        g: tint.g,
        b: tint.b,
    }
}

/// The color of `named` in the theme.
fn named(theme: &Colors, named: NamedColor) -> Color {
    let index = named as usize;
    match named {
        NamedColor::Foreground | NamedColor::BrightForeground => theme.foreground,
        NamedColor::Background => theme.background,
        NamedColor::Cursor => theme.cursor,
        NamedColor::DimForeground => theme.foreground.mix(theme.background, 1.0 - DIM),
        _ if index < 16 => theme.ansi[index],
        // The dim eight, from `DimBlack` on.
        _ => {
            let base = index - NamedColor::DimBlack as usize;
            theme.ansi[base.min(7)].mix(theme.background, 1.0 - DIM)
        }
    }
}

/// `color` as the theme and the program's changes give it.
pub fn resolve(theme: &Colors, changed: &Changed, color: Ansi) -> Color {
    match color {
        Ansi::Spec(rgb) => from_rgb(rgb),
        Ansi::Indexed(index) => match changed[usize::from(index)] {
            Some(rgb) => from_rgb(rgb),
            None => look::indexed(theme, index),
        },
        Ansi::Named(name) => match changed[name] {
            Some(rgb) => from_rgb(rgb),
            None => named(theme, name),
        },
    }
}

/// The text and background colors of a cell, its flags applied.
pub fn cell(theme: &Colors, changed: &Changed, fg: Ansi, bg: Ansi, flags: Flags) -> (Color, Color) {
    let mut fg = match fg {
        // Bold text of the first eight colors in their bright version, as xterm draws it.
        Ansi::Named(name) if flags.contains(Flags::BOLD) && (name as usize) < 8 => {
            resolve(theme, changed, Ansi::Named(name.to_bright()))
        }
        other => resolve(theme, changed, other),
    };
    let mut bg = resolve(theme, changed, bg);
    if flags.contains(Flags::DIM) {
        fg = fg.mix(bg, 1.0 - DIM);
    }
    if flags.contains(Flags::INVERSE) {
        std::mem::swap(&mut fg, &mut bg);
    }
    if flags.contains(Flags::HIDDEN) {
        fg = bg;
    }
    (fg, bg)
}

/// The color a program asks for (OSC 4, 10, 11, 12): what the theme draws it in.
pub fn requested(index: usize) -> Rgb {
    let theme = look::colors();
    let tint = match index {
        0..=255 => look::indexed(theme, index as u8),
        256 => theme.foreground,
        257 => theme.background,
        258 => theme.cursor,
        _ => theme.foreground,
    };
    to_rgb(tint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_the_program_s_changes_and_true_colors() {
        let theme = &look::DARK;
        let mut changed = Changed::default();
        let red = Ansi::Named(NamedColor::Red);
        assert_eq!(resolve(theme, &changed, red), theme.ansi[1]);
        assert_eq!(resolve(theme, &changed, Ansi::Indexed(9)), theme.ansi[9]);
        let spec = Rgb { r: 1, g: 2, b: 3 };
        assert_eq!(
            resolve(theme, &changed, Ansi::Spec(spec)),
            Color::rgb(1, 2, 3)
        );
        changed[NamedColor::Red] = Some(spec);
        assert_eq!(resolve(theme, &changed, red), Color::rgb(1, 2, 3));
        let fg = Ansi::Named(NamedColor::Foreground);
        assert_eq!(resolve(theme, &changed, fg), theme.foreground);
    }

    #[test]
    fn bold_brightens_inverse_swaps_hidden_hides() {
        let theme = &look::LIGHT;
        let changed = Changed::default();
        let fg = Ansi::Named(NamedColor::Green);
        let bg = Ansi::Named(NamedColor::Background);
        let bold = cell(theme, &changed, fg, bg, Flags::BOLD);
        assert_eq!(bold, (theme.ansi[10], theme.background));
        let inverse = cell(theme, &changed, fg, bg, Flags::INVERSE);
        assert_eq!(inverse, (theme.background, theme.ansi[2]));
        let hidden = cell(theme, &changed, fg, bg, Flags::HIDDEN);
        assert_eq!(hidden.0, hidden.1);
        let dim = cell(theme, &changed, fg, bg, Flags::DIM);
        assert_ne!(dim.0, theme.ansi[2]);
    }

    #[test]
    fn a_question_is_answered_in_the_theme() {
        sherlock_ui::color::set_active(sherlock_ui::color::Theme::Dark);
        assert_eq!(requested(257), to_rgb(look::DARK.background));
        assert_eq!(requested(4), to_rgb(look::DARK.ansi[4]));
    }
}
