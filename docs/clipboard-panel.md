# Clipboard history panel (Super + V)

Lot D-42. Crate `desktop/clipboard-panel`, binary `sherlockos-clipboard`. What was copied, in
Wayland and X11 applications, as the compositor keeps it (see "Clipboard history" in
`docs/compositor.md`), in a glass panel in the middle of the screen, like Windows' Win + V and
macOS's Maccy or Raycast.
The panel asks the compositor for the blur behind its glass, as the launcher (lot UI-12).

## Opening and closing

- Super + V (Alt + V in a nested compositor) starts `sherlockos-clipboard`, found in
  `$SHERLOCKOS_BIN` then in the `PATH`. Started again while open, it closes the open one (the
  launcher's single instance, `$XDG_RUNTIME_DIR/clipboard.lock`): the same keys open and close
  it. Nothing opens while the session is locked: the compositor takes no shortcut then.
- It opens with a fade and a light scale-up, and closes the opposite way, on the launcher's
  spring (`sherlock_ui::clipboard::OPEN_SPRING`).
- Escape, Super + V again, or Enter on an item close it.

## What it shows

- A search field that has the keyboard at once: typing filters the items, by every word,
  without case nor accents, in the preview and the application's name.
- The items: pinned first, then the newest. Each row has the thumbnail of a picture or the
  glyph of its kind (text, link, files), two lines of preview ending with « … » when cut, and
  the application it was copied from with the time (« il y a 3 min »). Files show their names.
- The selected row has its pin and its remove button; a pinned item always shows its pin.
- The footer says what Enter does, « Entrée pour copier, puis Ctrl + V pour coller », and holds
  « Tout effacer » (the pinned items stay), disabled when there is nothing to clear.
- Instead of the items: « Rien n'a encore été copié », « Aucun résultat », the history turned off
  (with where to turn it on), or a session without the history (another compositor).

## Keys and pointer

| Key | Action |
| --- | --- |
| Up, Down, the wheel | Move the selection; the rows follow it |
| Enter, a click | Put the item back on the clipboard and close (ADR 0030) |
| Delete | Remove the selected item |
| Escape | Close |

Enter never pastes by itself: the keyboard goes back to the window that had it, and the user
pastes there (ADR 0030).

## Screen sizes

The surface is the panel alone, in the middle of the screen, as high as its rows. The panel
reads the screens' modes and scales on its shell connection and shows as many rows as the
smallest screen has room for (5 at most, `rows_for_screen`); the surface follows the rows the
search finds. Escape or Super + V close it; a click beside it does not, since the surface stops
at the panel's edge (drawn in software, a surface has no alpha).

## How it talks to the compositor

`sherlock_clipboard_history_v1` (`desktop/shell-protocol/protocol/sherlock-clipboard-v1.xml`),
only on the shell socket (ADR 0021): a thread reads the items and their thumbnails (a PNG in a
file, 1 MiB at most) and hands the panel each consistent state at `done`; the requests (`paste`,
`set_pinned`, `remove`, `clear`) leave from the interface's thread without waiting.

## Sherlock (lot A-26)

Sherlock reads and searches the same history, through the same protocol, only with the user's
consent each time, and never puts an item back (`docs/sherlockd.md`, « The clipboard server »;
ADR 0053).

## Languages (I-10)

The panel speaks the session's language (ADR 0047): `main` calls `sherlock_ui::i18n::init()`,
and its texts are `desktop/sherlock-ui/locales/{fr,en}/clipboard.ftl` (`clipboard-…` keys), the
age of an item included (« il y a 2 h », "2 h ago"). The previews and the names of applications
are what was copied, untranslated. `the_panel_speaks_french_and_english_in_both_themes` captures
the items and the history turned off in both languages and both themes
(`<target>/tmp/clipboard-i18n-*`).

## Tests

`cargo test -p clipboard-panel`: the order and the search (`items.rs`), the selection that
follows the keys and stays on its item when the history changes, the previews, the messages,
the thumbnail limits (`app.rs`, `history.rs`). The protocol itself is tested from the
compositor's side, in `desktop/compositor/tests/clipboard.rs`.

## Layer-shell on the shell socket (lot D-46)

Once lot D-46 (#164) offers layer-shell on the shell socket only, the panel takes the shell
connection the way the other programs of the shell do: `with_connection:
Some(shell_protocol::connect.into())` in its `ExWlSettings`. Until then it opens its surface on
the session's socket, and reads the history on the shell socket.
