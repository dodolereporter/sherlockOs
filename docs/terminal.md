# Inquiry, the terminal

Lots T-01 and T-02. `desktop/terminal`, binary `sherlockos-terminal`, package `sherlockos-terminal`. The
interface is ours, in iced with `sherlock-ui` like the other applications; the terminal engine is
[alacritty_terminal](https://crates.io/crates/alacritty_terminal) (pinned `=0.26.0`): the
escape-sequence parser, the grid with its scrollback, the selection, the regex search, the
pseudo-terminal and the thread that reads it. We do not write a VT engine.

![Inquiry, its blocks](terminal/terminal-blocks-dark.png)

## Command blocks (lot T-02)

As on the Terminal board, each command and its output is a block: a header with the folder, the
git branch, the command, its status (« réussi en 12 s », « code 1, après 2 s ») and « Copier » /
« Relancer »; its output under it, folded when long (« Afficher les 38 lignes repliées »: past 12
rows a success keeps its last row, a failure its last 8). The prompt is a card at the bottom: the
folder, the branch and what differs (« main, 2 modifiés, 1 à pousser »), the toolchain found in
the folder (Rust and its channel, Node, Java, Go, Python…), the running containers of the
folder's compose file, the time; then the line being typed, with the history's suggestion after
it (« Flèche droite pour accepter »; fish suggests by itself, so not there).

- **Shell integration.** The blocks come from the marks a shell writes around its prompt and its
  commands (OSC 133 `A`, `B`, `C;cmdline_url=…`, `D;<code>`, and OSC 7 for its folder). Inquiry
  loads ours by itself in a new tab's shell: bash through `--rcfile` (which still reads
  `/etc/bash.bashrc`, then `~/.bashrc`), zsh through `ZDOTDIR` (the user's files are read first),
  fish through `XDG_DATA_DIRS` (`vendor_conf.d`). The snippets are in `desktop/terminal/shell/`
  and installed in `/usr/share/sherlockos/inquiry/` for a shell started elsewhere.
  `INQUIRY_SHELL_INTEGRATION=0` turns them off; `INQUIRY_KEEP_PROMPT=1` keeps the user's prompt
  (by default it is empty: the card draws its own).
- **How.** Alacritty's reading loop parses whole reads; ours (`reader.rs`) stops at each mark to
  note it where the cursor stands (`blocks::Tracker`). At the end of a command its rows are
  copied out of the grid into the block; at the next prompt the grid moves up so that the prompt
  is its first row and its history is emptied: the live grid holds only the prompt or the running
  command, whatever the length of the session.
- **Classic mode.** Without marks (another shell, a program run with `-e`, `ssh` to another
  machine), and on the other screen (vim, htop), the pane is the classic grid.
- **Sherlock under a failed block.** A short word at once, read on the machine from the error
  (a missing command, a refused access, libseat's seat group, a taken port, Docker not answering,
  a failed build or tests…), with « Corriger » and « Expliquer ». Nothing goes to Sherlock before
  a click. « Expliquer » opens his explanation in the panel; « Corriger » asks him for one command,
  which shows in the block and runs only when the user clicks « Lancer », typed in his own shell
  as a new block. A command that may erase data or change the system (`sudo`, `rm`, `reset
  --hard`, `docker … down`…) shows a warning first. Ctrl+C (code 130) asks nothing.
- **Recipes and containers.** The sidebar (Ctrl+Shift+B, or the title bar's button) lists the
  recipes of the folder's `justfile`, else its `Makefile`, else its `package.json` scripts, read up
  to the project's root; a click runs one in a new block (in a new tab when a command runs). Then
  the services of its compose file and their state; « Ouvrir un terminal dedans » opens a tab in a
  running container. The sidebar shows when the folder has recipes or containers.
- **Tabs** are named by their project (the root of the git repository, else the folder), a
  container's or sandbox's by it (« bac à sable : essai-smithay », with the flask). A middle click
  closes a tab.
- **Palette** (Ctrl+K at the prompt): the recipes and the window's actions, filtered as typed.
  **History** (Ctrl+R at the prompt): the shell's history, searched; Enter puts the command on the
  line without running it. **Ctrl+Shift+S**: a question to Sherlock, with the folder and the last
  block. Out of the prompt (a program running), Ctrl+K and Ctrl+R go to the program.
- **Menus in the bar**: « Fichier », « Édition », « Affichage », « Fenêtre », exported with
  `com.canonical.dbusmenu` as Evidence's (`menubar.rs`).

![Sherlock's fix, waiting for « Lancer »](terminal/terminal-fix.png)

![Inquiry, classic grid](terminal/terminal-dark.png)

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
| Ctrl+K / Ctrl+R (at the prompt) | Command palette / history |
| Ctrl+Shift+S | Ask Sherlock |
| Ctrl+Shift+B | Project sidebar |
| Right arrow (at the end of the line) | Accept the history's suggestion |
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

- **Nothing runs by itself.** Sherlock is asked to explain and to propose, not to act. Among
  blocks, « Corriger » proposes his command in the block, run only on « Lancer » (above).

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
sherlockos-terminal [--working-directory <folder>] [--sandbox <name>] [-e <program> [arguments…]]
```

`--sandbox <name>` names the tab after a Lab sandbox (« bac à sable : <name> »).

`-x`, `--` and `--command` are taken as `-e`; `-d` and `--dir` as `--working-directory`.

## Drawing

The grid is one widget (`grid.rs`). Each line costs a few texts, not one per cell: the cells of
one style and plain ASCII make one run, drawn without shaping (no ligature ever joins two cells);
other characters are drawn one by one, with shaping and font fallback, at their own cell, two
cells for a wide one. The text is JetBrains Mono at 12.5 on lines of 20 pixels, as the board's
blocks; the cell's width is the advance the renderer measures (0.6 em). The backgrounds of a line
are merged where they agree. The whole box-drawing block (U+2500–U+257F: light, heavy, double,
dashed lines, rounded corners) and the block elements (U+2580–U+259F: halves, eighths,
quadrants, shades) are drawn, not taken from the font, each cell snapped to whole pixels so that
two neighbours share their edge exactly: no seam, no doubled line (lot T-02). Bold and italic are
JetBrains Mono's own faces, bundled with the program (`typography::CODE_FACES`). Bold draws the first eight colors in their bright version, as xterm. The cursor
is a green block, hollow in a pane without the keyboard; it never blinks (identity rules).

The reading thread (`reader.rs`, after alacritty's own loop) changes the grid under a lock and tells the window through a channel, one
wake-up waiting at most: a flood of output costs a frame, not a message per read. The answers the
programs ask for (cursor position, colors, size) are written back on the reading thread.

## Colors

`sherlock_ui::terminal::{DARK, LIGHT}`: the sixteen colors come from the identity (the green,
amber, salmon, blues, cream); every color a program writes text in keeps a contrast of 4.5 to 1
on the background, in both themes (a test checks it). The 256 colors are xterm's cube and greys.

![Inquiry, light](terminal/terminal-light.png)

## Tests

`cargo test -p terminal`: the keys and shortcuts, the paste, the mouse reports, the colors, the
links, the command line, the last command and its masking, the marks (split across reads,
other sequences left alone), the blocks a session makes, the folding, Sherlock's first words and
the command of his answer, the recipes (justfile, Makefile, package.json), the history (bash, zsh,
fish), git's status, the toolchain, compose; the snippets in a real bash; the menus; and captures
drawn without a screen (`tests/render.rs`: the board's blocks in both themes, an unfolded output,
a fix waiting for « Lancer », the palette, the history, a running command with drawn frames,
colors and styles, wide characters, a selection, the search, tabs, split panes, the menu,
Sherlock's panel, a real bash making its blocks). Four captures are visual references
(`desktop/visual-check/references/terminal-*.png`).

## Not yet

- A block's output keeps the width it was written at: after a narrower resize its rows are cut,
  not rewrapped. A running command shows its screen; its whole output is in its block once done.
- The board writes the typed line at 14 pixels; it is the grid's 12.5 here (same cells as the
  output). The app's name stays « Inquiry » where the board says « Terminal ».
- zsh and fish integration is tested by its scripts only when the shells are installed (the CI
  has bash). The diagonals `╱╲╳` and Powerline glyphs come from the font.
- The kitty keyboard protocol, the input method's preedit (compose works), images, ligatures.
- Opening `file://` links (only the web and mail open).
