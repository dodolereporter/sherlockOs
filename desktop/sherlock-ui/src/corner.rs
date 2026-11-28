//! Continuous corners (lot UI-14): the corners of the desktop are not circular arcs but
//! superellipses, as macOS and iOS draw them, so that the curvature grows from the straight
//! edge instead of jumping at the tangent point. One token, `CORNER_SMOOTHING`, shapes every
//! corner of the compositor (windows, shadows, glass, thumbnails) and of the components.
//!
//! A corner of radius `r` with the smoothing `s`:
//!
//! - spans `R = r × (1 + s)` along each edge (the corner starts further from the angle);
//! - follows the superellipse `|x / R|^n + |y / R|^n = 1`, `n = 2 + 2 s`, around the point at
//!   `R` from both edges;
//! - with `s = 0`, it is the circular arc of radius `r`, as before. With `s = 0.6`, the curve
//!   cuts the diagonal about where the arc of radius `r` did (0.31 r from the angle instead of
//!   0.29 r): the corner looks as big, only smoother.
//!
//! The smoothing gives way when the side lacks room: a pill (`r` half its height) or a disc
//! stays round, as Figma does.
//!
//! `GLSL` is the same function for the shaders.

use std::fmt::Write as _;

/// The smoothing of every corner: 0 for circular arcs, 1 the smoothest. 0.6 is iOS's.
pub const CORNER_SMOOTHING: f32 = 0.6;

/// A corner as drawn: its extent along each edge and the exponent of its superellipse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub extent: f32,
    pub exponent: f32,
}

/// The corner of radius `radius` and smoothing `smoothing` on a box whose shorter side is
/// `2 × half_min`.
pub fn corner(radius: f32, half_min: f32, smoothing: f32) -> Corner {
    let half_min = half_min.max(0.0);
    let r = radius.max(0.0).min(half_min);
    if r <= 0.0 {
        return Corner {
            extent: 0.0,
            exponent: 2.0,
        };
    }
    let s = smoothing.clamp(0.0, 1.0).min((half_min / r - 1.0).max(0.0));
    Corner {
        extent: r * (1.0 + s),
        exponent: 2.0 + 2.0 * s,
    }
}

impl Corner {
    /// How far from the side the edge is, at `along` from the edge the corner joins (0: on that
    /// edge, where the curve leaves it at `extent` from the side; `extent`: where the curve
    /// meets the side). Rows of a region, pictures, paths.
    pub fn inset(&self, along: f32) -> f32 {
        if self.extent <= 0.0 {
            return 0.0;
        }
        let t = ((self.extent - along) / self.extent).clamp(0.0, 1.0);
        let n = self.exponent;
        self.extent * (1.0 - (1.0 - t.powf(n)).max(0.0).powf(1.0 / n))
    }

    /// `steps + 1` points of the corner, from the end on the top edge to the end on the left
    /// edge, relative to the top left angle of the box.
    pub fn points(&self, steps: usize) -> Vec<(f32, f32)> {
        let (r, n) = (self.extent, self.exponent);
        let steps = steps.max(1);
        (0..=steps)
            .map(|i| {
                let angle = std::f32::consts::FRAC_PI_2 * i as f32 / steps as f32;
                let (sin, cos) = angle.sin_cos();
                // The superellipse around (r, r), from (r, 0) to (0, r).
                let x = r - r * sin.max(0.0).powf(2.0 / n);
                let y = r - r * cos.max(0.0).powf(2.0 / n);
                (x, y)
            })
            .collect()
    }
}

/// Signed distance from `p`, relative to the center of a box of half size `half`, to its edge
/// with corners of `radius` smoothed by `smoothing`: negative inside. Exact on the sides, and
/// along the corners within a few hundredths of a pixel at the sizes drawn.
pub fn signed_distance(p: (f32, f32), half: (f32, f32), radius: f32, smoothing: f32) -> f32 {
    let c = corner(radius, half.0.min(half.1), smoothing);
    let q = (p.0.abs() - half.0 + c.extent, p.1.abs() - half.1 + c.extent);
    if q.0 > 0.0 && q.1 > 0.0 && c.exponent > 2.0 {
        let n = c.exponent;
        let u = (q.0 / c.extent, q.1 / c.extent);
        let f = (u.0.powf(n) + u.1.powf(n)).powf(1.0 / n);
        let g = (
            (u.0 / f.max(1e-4)).powf(n - 1.0),
            (u.1 / f.max(1e-4)).powf(n - 1.0),
        );
        return (f - 1.0) * c.extent / g.0.hypot(g.1).max(1e-4);
    }
    let outside = q.0.max(0.0).hypot(q.1.max(0.0));
    outside + q.0.max(q.1).min(0.0) - c.extent
}

/// The outline of a `width` × `height` box at the origin with continuous corners, clockwise
/// from the top edge, `steps` segments per corner: for paths (tiny-skia, SVG).
pub fn outline(
    width: f32,
    height: f32,
    radius: f32,
    smoothing: f32,
    steps: usize,
) -> Vec<(f32, f32)> {
    let c = corner(radius, width.min(height) / 2.0, smoothing);
    outline_with(width, height, [c; 4], steps)
}

/// The outline of a `width` × `height` box at the origin whose corners are `corners`: top
/// right, bottom right, bottom left, top left, clockwise from the top edge.
pub fn outline_with(
    width: f32,
    height: f32,
    corners: [Corner; 4],
    steps: usize,
) -> Vec<(f32, f32)> {
    let mut points = Vec::with_capacity(4 * (steps + 1));
    // Top right, bottom right, bottom left, top left: the top left corner mirrored.
    let mirrors: [(bool, bool); 4] = [(true, false), (true, true), (false, true), (false, false)];
    for ((flip_x, flip_y), c) in mirrors.into_iter().zip(corners) {
        let corner = c.points(steps);
        // Each corner from the edge reached clockwise first.
        let ordered: Vec<(f32, f32)> = match flip_x == flip_y {
            true => corner.into_iter().rev().collect(),
            false => corner,
        };
        points.extend(ordered.into_iter().map(|(x, y)| {
            let x = if flip_x { width - x } else { x };
            let y = if flip_y { height - y } else { y };
            (x, y)
        }));
    }
    points
}

/// The SVG path data (`M … L … Z`) of a `width` × `height` box at (`x`, `y`) with continuous
/// corners of `radius` (`CORNER_SMOOTHING`): the dock's tiles drawn as SVG (lot UI-14b).
pub fn svg_path(x: f32, y: f32, width: f32, height: f32, radius: f32) -> String {
    let points = outline(width, height, radius, CORNER_SMOOTHING, 12);
    let mut path = String::new();
    for (i, (px, py)) in points.iter().enumerate() {
        let command = if i == 0 { 'M' } else { 'L' };
        let round = |v: f32| (v * 1000.0).round() / 1000.0;
        let (px, py) = (round(x + px), round(y + py));
        let _ = write!(path, "{command}{px} {py}");
    }
    path.push('Z');
    path
}

/// `signed_distance` for the shaders, as `float corner_box(vec2 p, vec2 half_size, float r)`
/// with a `uniform float smoothing`. Only the pixels of the corners pay for the powers.
pub const GLSL: &str = r#"
uniform float smoothing;

// Signed distance to the edge of a box centered on 0, of half size `half_size`, whose corners
// of radius `r` are continuous (superellipses, lot UI-14, `sherlock_ui::corner`): negative
// inside. With `smoothing` at 0, the circular arcs of radius `r`.
float corner_box(vec2 p, vec2 half_size, float r) {
    float half_min = min(half_size.x, half_size.y);
    r = clamp(r, 0.0, max(half_min, 0.0));
    float s = 0.0;
    if (r > 0.0) {
        s = clamp(min(smoothing, half_min / r - 1.0), 0.0, 1.0);
    }
    float big = r * (1.0 + s);
    vec2 q = abs(p) - half_size + big;
    if (q.x > 0.0 && q.y > 0.0 && s > 0.0) {
        float n = 2.0 + 2.0 * s;
        vec2 u = q / big;
        float f = pow(pow(u.x, n) + pow(u.y, n), 1.0 / n);
        vec2 g = pow(u / max(f, 0.0001), vec2(n - 1.0));
        return (f - 1.0) * big / max(length(g), 0.0001);
    }
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - big;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_smoothing_the_corner_is_the_circular_arc() {
        let c = corner(10.0, 50.0, 0.0);
        assert_eq!(
            c,
            Corner {
                extent: 10.0,
                exponent: 2.0
            }
        );
        for along in [0.0f32, 2.5, 5.0, 7.5, 10.0] {
            let dy = 10.0 - along;
            let arc = 10.0 - (100.0 - dy * dy).sqrt();
            assert!((c.inset(along) - arc).abs() < 1e-4, "{along}");
        }
        // The distance is the one of a rounded box.
        let d = signed_distance((50.0, 50.0), (50.0, 50.0), 10.0, 0.0);
        assert!((d - (10.0 * std::f32::consts::SQRT_2 - 10.0)).abs() < 1e-4);
    }

    #[test]
    fn a_smoothed_corner_starts_further_and_looks_as_big() {
        let c = corner(10.0, 50.0, CORNER_SMOOTHING);
        assert!((c.extent - 16.0).abs() < 1e-4);
        assert!((c.exponent - 3.2).abs() < 1e-4);
        // Where the curve cuts the diagonal, from the angle: close to the arc's 0.29 r.
        let diagonal = c.extent * (1.0 - 0.5f32.powf(1.0 / c.exponent));
        let arc = 10.0 * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
        assert!((diagonal - arc).abs() < 0.5, "{diagonal} {arc}");
        // The edge leaves the straight line gently: well inside where the arc already curves.
        assert!(c.inset(16.0 - 1.0) < 0.05);
        assert_eq!(c.inset(16.0), 0.0);
        assert!((c.inset(0.0) - 16.0).abs() < 1e-4);
        // On the curve, the distance is 0; inside negative, outside positive.
        let half = (50.0, 50.0);
        for along in [2.0f32, 6.0, 10.0, 14.0] {
            let x = -50.0 + c.inset(along);
            let y = -50.0 + along;
            let d = signed_distance((x, y), half, 10.0, CORNER_SMOOTHING);
            assert!(d.abs() < 0.05, "{along}: {d}");
            assert!(signed_distance((x + 1.0, y + 1.0), half, 10.0, CORNER_SMOOTHING) < -0.5);
            assert!(signed_distance((x - 1.0, y - 1.0), half, 10.0, CORNER_SMOOTHING) > 0.5);
        }
    }

    #[test]
    fn pills_and_discs_stay_round() {
        assert_eq!(corner(20.0, 20.0, CORNER_SMOOTHING).exponent, 2.0);
        assert_eq!(corner(40.0, 20.0, CORNER_SMOOTHING).extent, 20.0);
        // Some room left: some smoothing.
        let c = corner(10.0, 12.0, CORNER_SMOOTHING);
        assert!((c.extent - 12.0).abs() < 1e-4);
        assert_eq!(corner(0.0, 20.0, CORNER_SMOOTHING).extent, 0.0);
    }

    #[test]
    fn the_outline_goes_around_the_box_on_the_curve() {
        let points = outline(100.0, 60.0, 10.0, CORNER_SMOOTHING, 8);
        assert_eq!(points.len(), 4 * 9);
        for (x, y) in &points {
            let d = signed_distance((x - 50.0, y - 30.0), (50.0, 30.0), 10.0, CORNER_SMOOTHING);
            assert!(d.abs() < 0.05, "({x}, {y}): {d}");
        }
        // Starts on the top edge, near the right end; goes clockwise.
        assert!((points[0].1).abs() < 1e-3 && points[0].0 > 80.0);
        assert!(points[9].0 > 99.0 && points[9].1 > 30.0);
    }

    #[test]
    fn the_svg_path_goes_around_the_tile() {
        let path = svg_path(0.0, 0.0, 24.0, 24.0, 5.28);
        assert!(path.starts_with('M') && path.ends_with('Z'));
        assert_eq!(path.matches('L').count(), 4 * 13 - 1);
        let moved = svg_path(0.09, 0.09, 23.82, 23.82, 5.19);
        assert!(moved.starts_with("M"), "{moved}");
    }
}
