# swash 0.2.10, patched for SherlockOS

This is the published crate `swash` 0.2.10 (MIT or Apache-2.0, `LICENSE-MIT` and
`LICENSE-APACHE`, https://github.com/dfrg/swash), without its `Cargo.toml.orig` and `Cargo.lock`. The root
`Cargo.toml` uses it through `[patch.crates-io]`. iced reaches it through cosmic-text, which
rasterizes every glyph with it. One change:

- **The variation coordinates of the previous font (lot Q-158).** A `ScaleContext` keeps one
  vector of variation coordinates for every scaler it builds, and `ScalerBuilder::new` did not
  empty it. `variations` only sets the axes it names, and leaves the others as they were; a
  font without axes kept all of them. So a glyph came out with the settings of the font drawn
  before it: after a title in Space Grotesk, its weight became the optical size (`opsz`) of
  Inter, and the hinting of the small text moved by a pixel ("Les" read "I es", the foot of the
  L gone, the tops of t and b cut, accents shifted). iced's GPU renderer keeps one context for
  all the text of a program and puts each glyph in its atlas the first time it is shown, so the
  text was right when a program started and went wrong once other pages had been opened. The
  software renderer takes a new context for each text, and was not affected. The fix:
  `context.coords.clear()` in `ScalerBuilder::new`, in `src/scale/mod.rs`. The test is
  `desktop/sherlock-ui/tests/glyph_raster.rs`.

`Cargo.toml` asks for `skrifa` 0.44 instead of the published range `>= 0.31.1, <= 0.44`: with
the range, Cargo would take the 0.37 that cosmic-text uses, a change of font reader that this
patch does not need. 0.44 is the version the lock had.

Upstream (`main` on 2026-12-02) has the same code. When swash is updated, apply the change
again, or remove this folder and its `[patch.crates-io]` entry if upstream clears the
coordinates.
