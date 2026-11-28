# iced_wgpu 0.14.0, patched for SherlockOS

This is the published crate `iced_wgpu` 0.14.0 (MIT, `LICENSE` from the `iced` crate of the
same release, https://github.com/iced-rs/iced). The root `Cargo.toml` uses it through
`[patch.crates-io]`. One change:

- **Continuous corners (lot UI-14b).** `rounded_box_sdf` in `src/shader/quad.wgsl` draws the
  corners of every quad as the superellipses of `sherlock_ui::corner`, not as circular arcs:
  backgrounds, borders and shadows of every component of the shell. The smoothing is the
  constant `CORNER_SMOOTHING` of that file. A test of sherlock-ui (`corner::tests`) checks that
  it equals `sherlock_ui::corner::CORNER_SMOOTHING`. Only the pixels inside a corner's square
  compute the powers.

Files changed: `src/shader/quad.wgsl`. Everything else is the published crate as is. The
software renderer has the same change (`third_party/iced_tiny_skia/SHERLOCKOS.md`). When iced is
updated, apply the same change to its `quad.wgsl` again, or remove
this folder and its `[patch.crates-io]` entry if upstream offers corner smoothing.
