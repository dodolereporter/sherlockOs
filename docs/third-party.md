# Crates vendored in third_party/

Three crates of iced, and swash, the glyph rasterizer under iced's text, are vendored with
patches of ours and used through `[patch.crates-io]` in the root `Cargo.toml`. Each folder's `SHERLOCKOS.md` says what we changed and why.

| Crate | Version | Our patches |
| --- | --- | --- |
| `iced_exwlshell` | 0.21.4 | A popup without `xdg_popup.grab` (E-02c), proposed and merged upstream (waycrate/exwlshelleventloop#459); the text clipboard on the runtime's own connection (Q-63), ours |
| `iced_wgpu` | 0.14.0 | Continuous corners in `quad.wgsl` (UI-14b), ours |
| `iced_tiny_skia` | 0.14.1 | Continuous corners in `engine.rs` (UI-14b), ours |
| `swash` | 0.2.10 | `ScalerBuilder::new` clears the variation coordinates left by the previous font (Q-158), ours; its `skrifa` held at 0.44, the version the lock had |

## The watch

`.github/workflows/third-party-watch.yml` runs each Monday, and by hand (« Run workflow »), on
`ubuntu-24.04`. `third_party/watch.py check` reads each folder's `Cargo.toml` and asks crates.io
for the latest stable release of the crate, with a generic client name (`User-Agent`) and no
personal data. When one is newer, it downloads that release and looks, for each of our patches,
for the text only that patch puts in the crate (`PATCHES` in `watch.py`): there, upstream
carries it and our patch is no longer needed; missing, it must be applied again. The workflow
then opens one issue, « third_party : mises à jour disponibles », or updates the open one: the
version, the link to the changelog, and each patch's state. It never opens a pull request.

## Updating a vendored crate

1. `just third-party-diff <crate>`: our patches, as `diff -ru` between the published crate of the
   vendored version (downloaded from crates.io) and `third_party/<crate>`.
2. Replace the folder with the new release (its `.crate` from crates.io, extracted), keep
   `SHERLOCKOS.md`, and apply again the patches the issue says are missing, from the diff.
3. Update the version in `SHERLOCKOS.md`, in this page and, for a new patch, `PATCHES` in
   `third_party/watch.py` (its marker: a text only the patch puts in the crate).
4. A patch that upstream now carries goes; with no patch left, the folder and its
   `[patch.crates-io]` entry go too.
5. A version of iced moves the three crates together (`iced`, `iced_wgpu`, `iced_tiny_skia`,
   and the `iced_exwlshell` that follows it): one lot.
