struct Globals {
    transform: mat4x4<f32>,
    scale: f32,
}

@group(0) @binding(0) var<uniform> globals: Globals;

// SherlockOS (lot UI-14b): continuous corners, the superellipses of `sherlock_ui::corner`,
// instead of circular arcs. A corner of radius `r` spans `r * (1 + s)` along each edge and
// follows `|x|^n + |y|^n = R^n`, `n = 2 + 2 s`; the smoothing gives way when the side lacks
// room (pills and discs stay round). Must equal `sherlock_ui::corner::CORNER_SMOOTHING`, which
// a test of sherlock-ui checks.
const CORNER_SMOOTHING: f32 = 0.6;

fn rounded_box_sdf(p: vec2<f32>, size: vec2<f32>, corners: vec4<f32>) -> f32 {
    var box_half = select(corners.yz, corners.xw, p.x > 0.0);
    var r = select(box_half.y, box_half.x, p.y > 0.0);
    let half_min = min(size.x, size.y);
    r = clamp(r, 0.0, max(half_min, 0.0));
    var s = 0.0;
    if (r > 0.0) {
        s = clamp(min(CORNER_SMOOTHING, half_min / r - 1.0), 0.0, 1.0);
    }
    let corner = r * (1.0 + s);
    var q = abs(p) - size + corner;
    if (q.x > 0.0 && q.y > 0.0 && s > 0.0) {
        let n = 2.0 + 2.0 * s;
        let u = q / corner;
        let f = pow(pow(u.x, n) + pow(u.y, n), 1.0 / n);
        let g = pow(u / max(f, 0.0001), vec2(n - 1.0));
        return (f - 1.0) * corner / max(length(g), 0.0001);
    }
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - corner;
}
