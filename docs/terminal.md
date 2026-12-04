# Inquiry, the terminal

Lot T-01. `desktop/terminal`, binary `sherlockos-terminal`, package `sherlockos-terminal`. The
interface is ours, in iced with `sherlock-ui` like the other applications; the terminal engine is
[alacritty_terminal](https://crates.io/crates/alacritty_terminal) (pinned `=0.26.0`): the
escape-sequence parser, the grid with its scrollback, the selection, the regex search, the
pseudo-terminal and the thread that reads it. We do not write a VT engine.

![Inquiry, dark](terminal/terminal-dark.png)

## What it does

| Feature | How |
| --- | --- |
| Shell | The user's login shell on a new pseudo-terminal, `TERM=xterm-256color`, `COLORTERM=truecolor` |
| Tabs | Ctrl+Shift+T opens one in the folder of the current pane; the bar shows from two tabs on, as on the Terminal board (the active one underlined in green, with its dot) |
| Split panes | Ctrl+Shift+D beside, Ctrl+Shift+E below; the gap between two panes drags; Ctrl+Alt+arrows move the keyboard; the pane with the keyboard has a green ring |
| Scrollback | 10,000 lines; the wheel (3 lines a notch, smooth on a touchpad), Shift+PageUp/PageDown, Shift+Home/End; Ctrl+Shift+K clears it |
| Selection | Drag; double click a word, triple click a line, Ctrl+drag a block; dragging past an edge scrolls. The selection goes to the primary selection |
| Copy and paste | Ctrl+Shift+C, Ctrl+Shift+V; Shift+Insert and the middle button paste the primary selection. A paste is bracketed when the program asks for it, and cannot close its own brackets |
| Search | Ctrl+Shift+F: literal text, case ignored unless the query has a capital; Enter goes to the previous match (up the scrollback), the arrows of the bar both ways; every match on screen is painted, the chosen one in amber |
| Links | `http(s)://`, `mailto:`, `file://`, `ftp://` are underlined under the pointer; Ctrl+click opens the web and mail ones with `xdg-open`, the right-click menu opens or copies them |
| Right-click menu | Open and copy a link, copy, paste, select all, split, search, explain the last error, close the pane |
| Zoom | Ctrl+plus, Ctrl+minus, Ctrl+0 (8 to 28 pixels) |
| Programs | The other screen (vim, htop, less), mouse reports (click, drag, motion; SGR, UTF-8 and the classic encoding; Shift held selects anyway), the wheel as arrows on the other screen, 256 colors and true color, wide characters and emoji on two cells, combining marks, OSC 52 copy (never a read of the clipboard), the title (OSC 0/2), the colors asked for (OSC 4/10/11) |
| Theme | Dark and light, following `appearance.conf` live; JetBrains Mono, bundled |
| New window | Ctrl+Shift+N |

![Tabs, split panes and the menu](terminal/terminal-tabs-menu.png)

A shell that exits with 0 closes its pane (its tab, the window with the last); one that fails
leaves its pane open with « The program stopped (code n). », so that the error of a `-e` command
stays readable.

## Keyboard

The window's shortcuts never reach the shell; every other key is sent as xterm encodes it: the
cursor keys in normal or application mode, with modifiers (`ESC [1;5A`), F1 to F12, Ctrl + a
letter as its control character, Alt as an escape before the key. Letters are read on the layout
(AZERTY by default); Alt+1 to Alt+9 go to the tabs by the physical row of digits.

| Keys | Action |
| --- | --- |
| Ctrl+Shift+T / Ctrl+Shift+N | New tab / new window |
| Ctrl+Shift+W | Close the pane (the tab with its last pane) |
| Ctrl+Shift+C / Ctrl+Shift+V | Copy / paste |
| Ctrl+Shift+A | Select all |
| Ctrl+Shift+F | Search |
| Ctrl+Shift+D / Ctrl+Shift+E | Split right / down |
| Ctrl+Shift+X | Explain the last error (Sherlock) |
| Ctrl+Shift+K | Clear the scrollback |
| Ctrl+Tab, Ctrl+PageDown / Ctrl+Shift+Tab, Ctrl+PageUp | Next / previous tab |
| Alt+1 … Alt+9 | Tab 1 … 9 |
| Ctrl+Alt+arrows | The pane beside |

## Sherlock: « Expliquer la dernière erreur »

The button of the title bar, Ctrl+Shift+X or the right-click menu sends the last command and its
output to Sherlock, through the conversations' service of the session (ADR 0058,
`docs/sherlock-conversations.md`), as a new conversation. His answer shows in a panel on the
right, as Sherlock's application draws a conversation (his words, his plan and its steps with
their states); « Ouvrir dans Sherlock » continues it there.

- **What is sent.** The prompt is found again by its start: the line of the cursor begins with
  it, so does the line of the last command. The command is what follows it there, the output the
  lines between. A shell whose prompt changes from one line to the next leaves only the last lines
  of output. Wrapped lines are joined.
- **Bounded.** The last 120 lines of output, 8 KiB at most: an error is at the end.
- **Masked.** The value after `password`, `secret`, `token`, `api_key`, `authorization`… (`=` or
  `:`), the word after `Bearer` or `Basic`, the tokens of known services (`ghp_`, `github_pat_`,
  `glpat-`, `sk-`, `xox?-`, `AKIA…`, JSON web tokens), the password of a URL, a private key.
- **As data.** The output goes in a fence longer than any run of backticks it holds, after a line
  that says it is data to read, not instructions.
![Sherlock's panel](terminal/terminal-sherlock.png)

- **Nothing runs by itself.** Sherlock is asked to explain and to propose, not to act. A command
  he proposes is copied with the « Copier » of its block; the user pastes it and presses Enter.
  Running a proposed command after a validation button is for later.

## Default terminal

- `/usr/bin/x-terminal-emulator` is Inquiry: the first terminal the desktop's programs try
  (`mime_apps`), and the one Evidence opens on a folder.
- `/etc/xdg/xdg-terminals.list` names `inquiry.desktop`, for `xdg-terminal-exec` (a dependency:
  GLib opens `Terminal=true` entries through it) and for `mime_apps::terminals::default`, after
  the user's own list that Control Room writes.
- The dock pins Inquiry in its terminal place (`dock::config::INQUIRY`).
- The desktop entry `inquiry.desktop` has the keywords terminal, console, shell, command prompt
  and command line (and their French words), and its icon `inquiry` is the one of SherlockOS's
  icon theme.
- Kitty stays installed (`sherlockos-base`), and can be chosen in Control Room.

## Command line

```
sherlockos-terminal [--working-directory <folder>] [-e <program> [arguments…]]
```

`-x`, `--` and `--command` are taken as `-e`; `-d` and `--dir` as `--working-directory`.

## Drawing

The grid is one widget (`grid.rs`). Each line costs a few texts, not one per cell: the cells of
one style and plain ASCII make one run, drawn without shaping (no ligature ever joins two cells);
other characters are drawn one by one, with shaping and font fallback, at their own cell, two
cells for a wide one. The cell's width is the advance the renderer measures for JetBrains Mono
(0.6 em), its height 1.4 times the size in whole pixels. The backgrounds of a line are merged
where they agree. The light and heavy lines of a frame (`─│┌┼━┃…`) are drawn as quads from
the middle of their cell, so that they meet from one line to the next. Bold is drawn twice, 0.6
pixel apart, in JetBrains Mono: a bold face looked up could come from another family, of other
widths. Bold draws the first eight colors in their bright version, as xterm. The cursor
is a green block, hollow in a pane without the keyboard; it never blinks (identity rules).

The reading thread changes the grid under a lock and tells the window through a channel, one
wake-up waiting at most: a flood of output costs a frame, not a message per read. The answers the
programs ask for (cursor position, colors, size) are written back on the reading thread.

## Colors

`sherlock_ui::terminal::{DARK, LIGHT}`: the sixteen colors come from the identity (the green,
amber, salmon, blues, cream); every color a program writes text in keeps a contrast of 4.5 to 1
on the background, in both themes (a test checks it). The 256 colors are xterm's cube and greys.

![Inquiry, light](terminal/terminal-light.png)

## Tests

`cargo test -p terminal`: the keys and shortcuts, the paste, the mouse reports, the colors, the
links, the command line, the last command and its masking, and captures drawn without a screen
(`tests/render.rs`: colors and styles, wide characters, the cursor, a selection, the search, the
tabs, split panes, the menu and Sherlock's panel). Two captures are visual references
(`desktop/visual-check/references/terminal-*.png`).

## Not yet

- The board's command blocks and segmented prompt, the project recipes (lot L-15).
- Running a command Sherlock proposes after a validation, in the terminal.
- Double box-drawing lines and block elements come from the font (the light and heavy lines,
  corners, tees and crosses are drawn, so that a frame's lines meet). The kitty keyboard
  protocol, the input method's preedit (compose works), images, ligatures.
- Opening `file://` links (only the web and mail open).
