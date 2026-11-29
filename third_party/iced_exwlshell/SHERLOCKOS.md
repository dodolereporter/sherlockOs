# iced_exwlshell 0.21.4, patched for SherlockOS

This is the published crate `iced_exwlshell` 0.21.4 (MIT, `LICENSE`, from
https://github.com/waycrate/exwlshelleventloop), used through `[patch.crates-io]` in the root
`Cargo.toml`. Two changes:

- `IcedNewPopupSettings::grab` (and its builder `grab(bool)`), `true` by default. With `false`,
  `NewPopUp` creates the popup without `xdg_popup.grab`, so that it leaves the keyboard to its
  parent: Evidence's completion list under the path field, and its tooltips (lot E-02c).

- `set_text_clipboard` and the trait `TextClipboard` (lot Q-63): an application may serve the
  text clipboard itself, on the runtime's own Wayland connection, instead of smithay-clipboard,
  which reads the same socket with a second state of the protocol (`from_foreign_display`).
  Evidence does, since its own data device carries the files (it had both on one socket, and
  lost the connection when the compositor's offers reached them).

The first change is merged upstream (waycrate/exwlshelleventloop#459), not yet in a release; `.github/workflows/third-party-watch.yml` says when one carries it (`docs/third-party.md`). Files changed:
`src/actions.rs` (with a test), `src/window.rs`, `src/clipboard.rs`, `src/lib.rs`. Everything
else is the published crate as is. Remove this folder and the `[patch.crates-io]` entry once a
release carries what Evidence needs.
