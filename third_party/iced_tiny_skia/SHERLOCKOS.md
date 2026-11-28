# iced_tiny_skia 0.14.1, patched for SherlockOS

This is the published crate `iced_tiny_skia` 0.14.1 (MIT, `LICENSE` from the `iced` crate,
https://github.com/iced-rs/iced). The root `Cargo.toml` uses it through `[patch.crates-io]`. One
change, the software side of `third_party/iced_wgpu`'s:

- **Continuous corners (lot UI-14b).** In `src/engine.rs`, `rounded_rectangle` builds each
  corner of a quad as the superellipse of `sherlock_ui::corner` (12 segments per corner), and
  `rounded_box_sdf`, used by the shadows, measures the same shape. A circular arc is kept where
  the smoothing gives way: pills and discs. The smoothing is the constant `CORNER_SMOOTHING` of
  that file; a test of sherlock-ui (`tests/quad_corner.rs`) checks that it equals
  `sherlock_ui::corner::CORNER_SMOOTHING`.

This is the renderer of the shell without a usable GPU nor lavapipe, and of every capture made
with `iced_test` (the screenshots of the dock, the bar, Control Room…).

Files changed: `src/engine.rs` (`rounded_rectangle`, `rounded_box_sdf`, and the new
`continuous_corner`, `corner_to`). Everything else is the published crate as is. When iced is
updated, apply the same change again, or remove this folder and its `[patch.crates-io]` entry if
upstream offers corner smoothing.
