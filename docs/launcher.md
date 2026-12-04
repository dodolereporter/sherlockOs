# Launcher

`desktop/launcher` is the desktop's application launcher: a search field that finds the
installed applications and starts them from the keyboard. It is a separate program, resident:
started with the session and kept in memory, its surface shown and hidden at once (lot P-02, see
Resident service), above everything with layer-shell (ADR 0005), written with iced 0.14 and
`iced_exwlshell` 0.21.4 like the bar (`docs/bar.md`) and the dock (`docs/dock.md`). Batch
D-22a builds its core from the launcher of `Panneaux.dc.html`; D-22b adds the application
icons, the calculator, the system commands, the files and « Demander à Sherlock ». The crate,
the binary and the layer-shell namespace are all `launcher`. Its texts stay in French, from
`sherlock-ui`.

![The launcher just opened](../desktop/launcher/screenshots/launcher-empty.png)

![Results for « te »](../desktop/launcher/screenshots/launcher-results.png)

![Nothing found](../desktop/launcher/screenshots/launcher-nothing.png)

![Every section for « re »](../desktop/launcher/screenshots/launcher-sections.png)

![The calculator](../desktop/launcher/screenshots/launcher-calculator.png)

![An application icon from its theme](../desktop/launcher/screenshots/launcher-icon.png)

These come from the headless rendering tests (`tests/launcher.rs`, `tests/sources.rs`), at
scale 2, from the fixtures in `desktop/launcher/fixtures` and a fake personal folder. The
first three show the applications alone, as in D-22a.

## What it shows

| Element | Board | Launcher |
| --- | --- | --- |
| Panel | 600 wide, 150 below the screen top, padding 8, radius 20, glass `rgba(16,26,44,0.88)`, border `rgba(255,255,255,0.12)`, shadow `0 32px 80px` | Same, centered across the screen; blur and shadow are the compositor's job, as for the dock |
| Search row | 52 high, green magnifier of 20, query at 18, « Échap » key cap, line `rgba(255,255,255,0.08)` under it | Same; the board's hidden label « Rechercher ou lancer » is the placeholder |
| Section label | « Applications », « Réglages », « Fichiers », « Sherlock », 11 px semibold capitals, tertiary text, padding 10 10 4 | Same, with « Calculatrice » and « Système » (see Sections); letter spacing is a known gap of iced 0.14 (`docs/sherlock-ui.md`) |
| Result | 46 high, radius 10, tile of 30 at radius 8, name in medium weight, a 12 px line under it | Same; the line of an application is its `GenericName`; the selected row takes the selection blue and the « Entrée » key cap |
| Application icon | A line icon on a blue tile (« Conteneurs ») | The application's own icon, 30 px, from its icon theme (`icon-theme`); its initial on the blue tile when it has none |
| Other tiles | Settings: a cream glyph on `#3A4A63`; files: a cream document on `#2B5F86` | System commands on the settings tile, files and folders on the files tile, the calculator on the application tile; glyphs of 16 on the grid of `sherlock_ui::icon` |
| « Demander à Sherlock » | Cream row, Sherlock, title semibold `#14233B`, line `#2B3A54` « Tab pour lui passer la recherche » | Same, with the logo (see Sherlock); a blue ring of 2 when selected, which the board does not show |
| Nothing found | Not on the board | « Aucun résultat » in secondary text, one row high; it only shows without the Sherlock source, which always answers |

The light theme takes the light board's values: white glass at 0.88, night blue veils at the
same opacity. The launcher reads the theme of the appearance file (`appearance-config`, ADR
0019) before its first frame, then follows it: a resident launcher lives as long as the session.

## Architecture

| Module | Role |
| --- | --- |
| `main.rs` | The press handed to the service, renderer choice, logs, single instance, then `run` |
| `lib.rs` | Layer-shell surface, iced settings, theme, locales, sources, startup |
| `app.rs` | State (`Launcher`), messages, keys, update, view |
| `source.rs` | The `Source` trait, `Query`, `Hit`, `Tile`, `Action`, `Command`, `Power`, sections |
| `apps.rs` | The installed applications and their icons, a `Source` |
| `calc.rs` | The calculator: tokens, parser, writing a result, a `Source` |
| `system.rs` | The session commands, the `Session` trait and `Systemd`, a `Source` |
| `files.rs` | The walk of the personal folder in the background, a `Source` |
| `ask.rs` | « Demander à Sherlock », a `Source` |
| `search.rs` | Folding (case, accents), scoring a term, `Haystack` |
| `launch.rs` | Starting a program without a shell |
| `instance.rs` | The lock file that keeps one launcher at a time, without the service |
| `service.rs` | The resident service: its socket, its lock, the requests (lot P-02) |
| `startup.rs` | The timing of the start, of each opening and of the animations, in the log |

Every color, size and text comes from `sherlock_ui::launcher` (one new file and a `pub mod`
line): the geometry, `panel_height`, the launcher's own colors for each theme (`Colors::DARK`,
`Colors::LIGHT`), the styles `panel`, `divider`, `key`, `tile`, `row`, `query`, and the texts.
The rest comes from the palette of the active theme (`color::palette()`).

### Data: `mime-apps`, not the dock's reader

Both read desktop entries. `mime-apps` (D-27) is the one meant to be shared, the dock plans to
move onto it (`docs/dock.md`), and it already did more of what the launcher needs: folders
under `applications/` (`kde/org.kde.konsole.desktop`), localized names for the locales of
`LC_ALL`, `LC_MESSAGES` or `LANG`, `Hidden` entries masking the same id further down, `TryExec`,
and `Terminal=true` entries run in a terminal (left out when there is none). It lacked
`GenericName`, `Keywords` and `Path`: this batch adds them to its `DesktopEntry` (localized like
the name), and nothing else changes there. The launcher leaves out `NoDisplay` entries.

### Surface

**Resident, on the GPU** (lot P-02): the surface covers the screen, anchored to its four edges,
transparent, layer `Overlay`, exclusive zone -1, the keyboard `Exclusive`. The panel sits at the
same place as below, centred, 150 below the top. A click anywhere beside the panel, on the
desktop, a window or the bar, closes the launcher with its closing animation, and goes no
further: the surface takes it, as Spotlight does. Its input region is the whole screen; the
panel's own room (its padding, its labels) is not « beside ». The dock is the exception (lot
D-51): the compositor keeps it in front of the launcher's surface, so it magnifies under the
pointer, and a press on it hides the launcher (`hide` to the service) while its click acts as
usual, as a click on the Dock does under Spotlight. A click on Sherlock in the dock opens
Sherlock's panel, or closes it (`sherlock`, lot D-21o). A surface drawn in software has no
alpha (ADR 0018): there the launcher keeps the surface below, the panel alone, and a click
beside it does nothing. Which one a service uses is known before the first opening, from the
surface that readies the renderer (see Resident service).

**Otherwise**: anchored to the top only, so the compositor centers it, with a top margin of 150 and an
exclusive zone of -1: the panel sits at the board's place whatever the bar reserves. Layer
`Overlay`, above the bar, the dock and the windows. The keyboard is `Exclusive`: the launcher
gets every key as soon as it maps, and the search field takes the focus at once. The surface is
exactly the panel: 600 wide, as high as `launcher::panel_height(sections, rows)`, and it is
resized (`LayoutChange`) when the number of results changes.

**Every screen** (lot P-02e, L-1). The board's numbers (600 wide, 150 from the top, 9 results)
are for the 1440 by 900 reference screen. The launcher learns the logical size of the screen of
its surface from iced_exwlshell (`ShellEvent::WindowOutputChanged`) and `launcher::fit` places
the panel there:

- width: 600 at most, the screen's width less 16 on each side (`SCREEN_GUTTER`);
- top: 150 at most, a sixth of the screen's height on a smaller one (`TOP_SHARE`, 150 / 900);
- results: as many as fit, every section shown, between the top and the dock's room plus the
  gutter, 9 at most and 1 at least. The dock's room (`launcher::dock_room`) follows the icon size
  of `dock.conf`, read when the screen is learnt. On a screen too small even for one result, the
  panel climbs toward the gutter.

| Logical screen | Width | Top | Results |
| --- | --- | --- | --- |
| 1920 × 1080 (also 4K at 2) | 600 | 150 | 9 |
| 1440 × 900 (reference) | 600 | 150 | 9 |
| 1536 × 864 (1920 × 1080 at 1.25) | 600 | 144 | fewer |
| 1366 × 768 | 600 | 128 | fewer |
| 1280 × 720 (1920 × 1080 at 1.5) | 600 | 120 | fewer |
| 853 × 533 (1280 × 800 at 1.5) | 600 | 89 | fewer |

A new screen, or a new size, moves and resizes the panel (`LayoutChange` and `MarginChange` on
its own surface, the padding of the full screen surface otherwise) and searches again with the
new number of results. Until the screen is known, the board's place is used.

Titles and subtitles of the results stay on one line, ending with « … » when they are too long
(`ui::ellipsis`, L-2): a long file name or path never wraps in its 46 high row nor pushes the
« Entrée » key cap out.

![1920 × 1080](../desktop/launcher/screenshots/launcher-1920x1080.png)
![1366 × 768: seven results, above the dock](../desktop/launcher/screenshots/launcher-1366x768.png)
![1280 × 800 at 1.5 (853 × 533): three results](../desktop/launcher/screenshots/launcher-853x533.png)

### Search

Every key typed in the field searches again: the first one already filters. An empty query (or
spaces only) shows no result, no section at all. A query is folded (lower case, accents removed: « É » is « e », « œ » is « oe ») and
split into terms; every term must be found. Each term is scored where it fits best:

| Where | Score |
| --- | --- |
| The whole name | 1000 |
| Start of the name | 900 |
| Start of a word of the name | 800 |
| Inside the name | 600 |
| The letters in order in the name (fuzzy) | 400, less 10 per letter skipped, 100 at least, plus 50 when the first starts a word |
| `GenericName` | The same, 100 less, only from the start of a word (800 and up) |
| `Keywords` | The same, 200 less, only from the start of a word |

| Synonyms (`synonyms.rs`, lot D-73) | The same, 250 less, only from the start of a word |

**Synonyms and uses** (lot D-73). Besides the name, the generic name and the keywords of the
desktop file, every installed application answers to a small dictionary of what people type,
in French and in English whatever the session's language: « navigateur » and « browser » for a
web browser, « musique », « vidéo », « photos », « mail », « fichiers » and « explorateur » (and
« finder »), « console », « shell » and « invite de commandes » for a terminal, « réglages »,
« paramètres » and « settings », « calculatrice », « agenda », « jeux », « archives »,
« bureautique », and « store », « boutique », « magasin », « installer une appli » for the store
to come (Supplies). An application belongs to a group of the dictionary by one of its
`Categories` (`WebBrowser`, `Audio`, `TerminalEmulator`, `FileManager`, `Settings`…) or by a word
of its name, generic name, keywords or desktop id; it then answers to every term of the group.
The desktop files of the shell carry their own keywords too (`Keywords=` of Evidence, Control
Room, Sherlock, in both languages). Both the launcher and the Applications view use it
(`Haystack::with_synonyms`). The name always comes first: a synonym scores 250 less than the
same match in the name, so « files » shows the application called Files before Evidence.

Scattered letters only count in the name: in the longer generic names and keywords they matched
almost anything. A result's score is the sum over the terms. The order is stable and total:
score, then folded name, then desktop id. The files' order never matters (tested by reading
them backwards). Searching 500 applications takes well under 50 ms (tested in a debug build, best of 5 runs).

## Sections

The sources answer in this order, each under its title (`launcher::arrange`):

| Section | Source | When |
| --- | --- | --- |
| « Calculatrice » | `calc.rs` | The query is an expression with at least one operation |
| « Applications » | `apps.rs` | As above |
| « Système » | `system.rs` | The query starts the command's name, or is one of its keywords in full |
| « Fichiers » | `files.rs` | Every term is inside the file's name |
| « Système » | `system.rs` | The same section, here when the commands are found by a keyword only |
| « Sherlock » | `ask.rs` | Always, last, when the query is not empty |

The board orders « Applications », « Réglages », « Fichiers », « Sherlock ». It has neither the
calculator nor the system commands: the calculator comes first, its single result being the
most precise answer to a query that is a calculation (and an expression rarely matches
anything else); the system commands take the place of the board's « Réglages », which have no
source yet. A command found only by a keyword (`logout`) is a weaker guess than a file whose
name holds the query: its section then comes after the files. A section gives 5 results at most (`launcher::SECTION_RESULTS`), and the panel 9 in
all (`launcher::MAX_RESULTS`) on the reference screen, fewer on a smaller one (see Surface,
`launcher::fit`), which keeps it clear of the dock with every section (tested). Sherlock's row is reserved: the sources before it never
take it (`Source::reserved`).

### Calculator

`+ - * / ^ %`, parentheses, `×` and `÷`, decimals with a comma or a point (`1,5` and `1.5`).
Usual priorities, `^` to the right and above a unary minus (`-2^2` is -4). `%` is a modulo
between two operands (`7 % 3`) and a percent after one (`200 * 15%` is 30). A lone number is
no calculation; a division or modulo by zero, an invalid expression or a result out of range
give no result at all. Results have 12 significant digits, no trailing zeros, and an exponent
beyond 10¹⁵ or below 10⁻⁶; the separator is a comma, or a point when the query used one. The
parser is written by hand (recursive descent, 200 characters and 32 levels at most): no
dependency for so small a grammar.

Enter copies the result as shown:

- **With `wl-copy`** (`wl-clipboard`, looked up in `PATH` at start): run without a shell as
  `wl-copy -- <result>`, then the launcher closes. `wl-copy` stays in the background and keeps
  offering the text, so it can be pasted after the launcher is gone.
- **Without it**, iced's clipboard. On Wayland a selection lives as long as the program that
  offers it: the launcher stays open, the row says « Copié », until Escape. A clipboard manager
  (Klipper) takes the text over meanwhile.

### System commands

« Verrouiller », « Se déconnecter », « Redémarrer » and « Éteindre ». A command is offered
only when the query (folded, its words joined by one space) starts its name as shown (« se d »,
« étein », « Redém ») or is one of its keywords in full (`deconnexion`, `logout`, `quitter`,
`reboot`, `shutdown`…). A query that only looks like one, « logo », « déco » or « quit », offers
nothing: these commands must never sit first on an ordinary search. The launcher hands them to a `Session` (`system.rs`), never to the
program starter. `Systemd`, the real one, runs without a shell:

| Command | Program |
| --- | --- |
| « Verrouiller » | `loginctl lock-session <id>` |
| « Se déconnecter » | `loginctl terminate-session <id>` |
| « Redémarrer » | `systemctl reboot` |
| « Éteindre » | `systemctl poweroff` |

`<id>` is `$XDG_SESSION_ID`, or an empty argument, which `loginctl` reads as the caller's
session. `Systemd` reads the exit code for 300 ms (`REFUSAL_WAIT`, Q-43): a refusal of logind
or polkit is a `LaunchError::Refused` with its reason (the bar shows « Refusé »; the launcher
stays open and logs it); a command still running then is reaped by a thread. Locking only asks logind to lock: the session needs a locker that listens (the lock
screen is a later batch). Everything but locking loses unsaved work, so « Se déconnecter »,
« Redémarrer » and « Éteindre » ask for confirmation: the first Enter (or click) turns their
line into « Appuie encore sur Entrée pour confirmer »; a second one runs the command, if it is
a new press at least 400 ms later (`launcher::CONFIRM_DELAY`). A held Enter repeats nothing
(the compositor repeats keys after 200 ms: a repeated Enter is ignored altogether), and a
double click or a key bounce only arms the command. Moving the selection, typing, or the end of
the files' walk cancels it. Without a session given (tests, or
`Launcher::new` alone), `NoSession` refuses every command and the launcher stays open.

« Mode jeu » (ADR 0062, lot J-22) is a fifth command, found by `jeu`, `jeux`, `game`, `games`,
`steam` and `gaming` (or by its name, « mode »). It runs `sherlockos-mode game` from
`$SHERLOCKOS_BIN` (`system::game_mode_program`); when that script is not installed, the command is
not offered. It asks for the second Enter like the others, and its line says why: « Tes fenêtres
ouvertes vont se fermer. » The games and their launchers are not among the applications found
(`Apps::new` drops what `mime_apps::games::is_game_related` names, `docs/apps.md`), and an entry
with `PrefersNonDefaultGPU=true` starts through `sherlockos-gpu-run` (`docs/hardware.md`) on a
machine with a dedicated card.

### Files

The personal folder (`$HOME`) is walked once, on a thread of its own, as the launcher opens:
breadth first, 4 levels and 20 000 entries at most (the shallow ones first), leaving out hidden
entries (`.git`, `.cache`…) and the folders `node_modules`, `target`, `__pycache__`, `venv` and
`site-packages`; a symbolic link is listed, never followed, and so is a folder on another
device (`st_dev` differs from the personal folder's: a USB disk, a network share that may
hang). A folder is read no further than the room left under the 20 000 entries. The MIME catalog of `mime-apps` is
read on the same thread. When the walk is done, the query is searched again
(`Message::Refresh`), so typing never waits for it. A file counts when every term is inside its
name (accents and case ignored, no scattered letters); the best score first, then the
shallowest. Its line is its folder under the personal one, « Projets, compositeur, src », or
« Dossier personnel ». Enter opens it with the default application of its type
(`Catalog::default_for`), a folder with the folder application; a type nobody opens is shown,
disabled. A real index (watching changes, more folders) is a later batch.

### Sherlock

« Demander à Sherlock » is always the last row when the query is not empty, its line « Tab
pour lui passer la recherche ». Tab in the field, or the row chosen, opens the panel « Demande à
Sherlock » in place of the results (lot A-19, `sherlock.rs`, after the Sherlock board): the panel
grows to its height (560 at most, less on a short screen), the query is the first request.

- **Header**: Sherlock in his small round bubble, in 3D on the GPU (`sherlock_3d::Sherlock3d`,
  the model read on the pool at the first opening), the still picture in software. His mood
  follows Sherlock's single state (lot A-24e, `sherlock::panel_mood`), as the companion and the
  head in the bar do: the panel follows `$XDG_RUNTIME_DIR/sherlock/state` while he shows
  (`sherlock::follow_state`, a thread that reads it every 250 ms and ends with the panel), and
  shows `thinking`, `waiting-consent` and `alert` (curious and a bit worried, `Peek`: he waits
  for the consent window or an alert came), `success` and `failure` with the moods of
  `docs/companion.md`. When the state only says `rest` or `listening` (or cannot be read), the
  conversation's own mood shows: he thinks while a request runs, is happy after an answer and
  sorry after a failure, 2.5 s, then rests. Under « Réduire les animations » he holds still
  (`paused`), his head too.

  ![Thinking](../desktop/sherlock-3d/screenshots/panel-thinking.png)
  ![Waiting for the consent](../desktop/sherlock-3d/screenshots/panel-waiting-consent.png)
  ![Done](../desktop/sherlock-3d/screenshots/panel-success.png)

  The frames of `sherlock-3d`'s captures (`tests/captures.rs`, 170 px, dark), as the panel's
  bubble draws them on the GPU.
  With `panel = off` in `sherlock.conf` (Control Room's Sherlock page, lot A-24c), read off
  the interface thread each time the panel opens, the title shows alone and the model is never
  read (`app::panel_mascot`; an unreadable file keeps him).
- **The conversation**, scrolled to its end: each request in a soft accent bubble on the right,
  Sherlock's texts as they come, « Le plan de Sherlock » with each step (its number, the tool,
  its arguments ending with « … », the state as the board says it: « Attend ton accord »,
  « Libre », « Avec ton accord », « … · fait », « Refusée », « Erreur »), then the answer, or why
  there is none. Claude Code streams its last message, then gives it again as the result: the
  texts the answer repeats (the last one, or the last few together) are dropped, so that it is
  said once (lot Q-112). « Sherlock réfléchit… » while it runs. Each part fades in and rises by 8 as
  it comes, over 220 ms (lot A-19c, `sherlock::shown`): frames are asked for only that long.
- **The plan announced first** (lot A-19e): when sherlockd hands the plan Sherlock announced
  before acting (its `plan` event), « Le plan de Sherlock » lists its steps as on the board:
  number, title, description and tool, then the state of the call that took the step
  (« Prévue » before one does). The calls outside the plan come after it, as before.
- **The field** « Ta demande » at the bottom: Enter asks the next request, once the one running
  has ended. Escape comes back to the search, the conversation kept for the next opening.

- **The journal** (lot A-19d, `journal.rs`; its reading is `sherlock_conversations::journal` since lot A-28e, shared with Sherlock's application), from the header's « Journal » button, as on the
  board: « Tout ce que Sherlock fait est noté ». The consent broker's journal
  (`$XDG_STATE_HOME/sherlock/journal.jsonl`) is read on the pool, its last 256 KiB at most (the
  line cut by the start of the reading left out), 60 entries at most, newest first, again when a
  request ends: the time, then « A lu : tool », « tool, avec ton accord », « tool : refusé »
  (« pas de réponse », « personne pour donner l'accord »), « (erreur) » after a failed outcome.
  Each outcome goes to the last decision of its call in its session (the numbers start again
  with each). A conversation has a session of its own (lot A-20e): since lot A-28h its id in
  the store of conversations, which the service hands `sherlockd --ask` with each request, and
  sherlockd to the proxy that writes the journal: « Cette
  conversation » shows the lines of that session, even when two conversations run at once
  (older lines, without one, by their time), « Tout » all of them; « Conversation » comes back.

**On the conversations' service** (lot A-28h, ADR 0058): the panel is a client of
`sherlock-conversations --serve` (`docs/sherlock-conversations.md`), started when nobody answers
as the application does. Its first request makes a conversation of the store, source
`launcher`: kept in the history of Sherlock's application, marked « lanceur », and named after
that request. Each request runs on a thread of its own (`sherlock::run`): the conversation
followed past what the store kept, then asked, its live events handed to the panel until its
end. The service runs `sherlockd --ask` and builds its recap from the store; the panel keeps
its last 20 exchanges. It only shows the states the consent broker decided: the consent window
stays the compositor's. Without the service: « Les conversations ne répondent pas… »; three
requests running, a conversation too long or newer: the application's words; without
sherlockd: « Sherlock ne répond pas : son service (sherlockd) est introuvable. »; offline:
« Pas de connexion à Internet… »; without Claude Code or its login, sherlockd's own words.

**The steps** (lot A-31): the plan and the calls of a request show as one block of short
lines, the same as in Sherlock's application (`docs/sherlock-app.md`, « The steps as a
stream »): an icon for the state (spinner, lock in amber while the consent window is open,
check, cross) and a sentence in the first person. « Sherlock réfléchit… » has a spinner, and
shows only while no step runs. An answer that comes in one block types itself in, 360
characters a second; words already written as they came do not type in again. It shows as
compact Markdown (lot A-31c), by the application's renderer (`sherlock_ui::sherlock::markdown`):
emphasis, lists, inline code, code blocks without « Copier »; a link opens in the browser on
a click, the web and mail only, and the launcher closes.

**To Sherlock's application** (ADR 0058, section 6, as lot A-31 changed it): the answer stays in
the panel. **« Continuer dans Sherlock »**, in the panel's header as soon as the conversation is in
the store, starts `sherlock-app --open <id>` (beside the session's programs, or in the `PATH`),
with the activation token of the last press when the compositor grants one, and closes. A
running application gets `open <id>` from that start and opens the conversation; a request
still running keeps running in the service, and its consents in the compositor's window.

### Keyboard

| Key | Action |
| --- | --- |
| Letters | Typed in the field, results filtered |
| Down, Up | Next, previous result; they stop at both ends; they cancel a confirmation |
| Enter | Runs the selected result (starts, opens, copies, runs the session command), then the launcher closes; « Redémarrer » and « Éteindre » want a second Enter |
| Escape | Closes the launcher |

Every opening fades the panel in from a scale of 0.96, around the middle of its top edge
(`launcher::OPEN_SCALE`, `OPEN_SPRING`), and every closing, whatever its cause (Escape, a start,
a click beside, the shortcut again, the applications view opening), fades it out the same way
before the surface goes. Frames are asked for only while it moves.

The results move too (lot P-02d), on one spring without overshoot (`launcher::LIST_SPRING`,
`motion::LIST_SPRING`, ratio 0.97, settled in about 250 ms), so that a row never passes its place
nor the panel its height:

| What | How |
| --- | --- |
| A result still there after a key | Slides from where it is drawn to its new place: nothing jumps when the results reorder |
| A new result, a new section label | Fades in over 160 ms (`APPEAR`, `motion::LIST_APPEAR`) while it comes down 8 pixels to its place (`APPEAR_OFFSET`) |
| A result gone | Leaves at once: the rows that stay slide over its place |
| The panel | Its height follows the rows, growing or shrinking, its content cut to it |
| The selection | A veil under the rows (`launcher::selection`) that slides from one row to the next, with the arrows and when the results move |

Each item of the list is known by its section and its title (and its rank among the results of
the same title), so a result is followed from one query to the next. An opening starts at rest:
an empty search, the panel at its height, the selection on the first row. Frames are asked for
while a row, the panel or the selection moves, never at rest. In software (the panel's own
surface, see Surface) the surface takes its new height at once: a panel growing animates, a
panel shrinking is cut to its new height at once.

The first result is selected after every key. The keys are read with `event::listen_with`,
whatever the field did with them: iced's text field takes Escape for itself. A click on a result
starts it too.

« ki » then Enter starts Kitty: three keys after opening. The test types the two letters into
the field through the headless simulator, then sends Enter. Another test checks that every
application of the fixtures is the first result for two letters of its name.

### Keeping an application in the dock

A right click on an application opens its menu inside its row, on the right, so that it never
leaves the panel: « Garder dans le Dock », or « Retirer du Dock » when it is pinned (D-41).
Pinning goes through `dock::pins`, as in the applications view (`docs/apps.md`). Any other key
or click closes the menu; Escape closes it alone.

![The menu of an application](../desktop/launcher/screenshots/launcher-menu.png)

### Starting a program

As in the dock: the `Exec` line is split and expanded by `mime-apps` (no files given, so file
field codes disappear), run without a shell, with the environment the launcher started with
minus its renderer choice (`sherlock_ui::gpu::for_child`, ADR 0018), in its own process group,
in its own systemd scope with its output in the user's journal (`docs/app-logs.md`, lot D-53),
in the entry's `Path` when it has one. `Terminal=true` entries run
in the terminal `mime-apps` picks (`$TERMINAL`, then the usual ones). The launcher closes
right after, and ignores any further Enter or click meanwhile, so a repeated key starts nothing
twice. The program starts once the compositor gave the `xdg-activation-v1` token of the click
or key (lot Q-52), in `XDG_ACTIVATION_TOKEN` and, for X11 programs, `DESKTOP_STARTUP_ID`: an
application already open that gets the launch brings its window forward with it. Without a
token (none given, the request dropped), it starts all the same. The launcher closes
meanwhile: a start that fails is only logged; a `Path` that is not a folder is logged as such,
apart from a missing program.

### Resident service

Starting a program on each press cost about 200 ms before the panel showed, most of it in the
renderer (Vulkan, wgpu, its pipelines) and the fonts (see Performance). So the session starts
`launcher --resident` with the bar and the dock, and starts it again if it stops, as it does for
them (`sherlockos-session`). The service:

- takes `$XDG_RUNTIME_DIR/launcher.service.lock` (one service at a time, dropped by the kernel
  with its holder) and listens on `$XDG_RUNTIME_DIR/launcher.sock`, replacing a socket left by
  a service that died; the runtime folder is the user's alone (0700);
- opens no panel, but draws once a surface of one pixel, on the background layer, without input
  nor keyboard, then removes it: the renderer, its pipelines, the fonts and the SVG renderer are
  ready before the first press, and the service knows whether the GPU draws;
- shows the panel on `toggle` when it is hidden, and hides it otherwise (`hide` only hides); the
  process, the renderer and the fonts stay;
- creates its surface at the first opening; once the panel faded out, parks it rather than
  removing it: one transparent pixel in a corner, on the background layer, without the keyboard,
  its text field let go (its caret would blink, and draw the surface again). Its renderer keeps
  what it drew: glyphs, shaped texts, layout. Shown again, the surface is anchored back to the
  four edges, on the `Overlay` layer, with the keyboard: its first frame comes about 10 ms after
  the press, where a new surface took 75 ms. In software the panel's own surface is removed, as
  before, since a parked pixel would show black;
- opens with an empty search, the first result selected, no menu, no confirmation armed, as a
  new launcher would; it reads the applications again and walks the files again at each opening,
  on a thread of the pool (the first opening uses those read at start);
- asks the applications view's service to hide as it opens (`hide`), and the view does the same:
  two overlays never fight for the keyboard.
- on `ask <request>` (lot A-22), opens Sherlock's panel, shown first if it was hidden, with
  `<request>` written in its field and not sent: the action « Sherlock peut s'en occuper » of
  an alert of sherlockd. The request is one plain line of 1024 bytes at most (`MAX_ASK`, `sherlock_ui::ask`), without
  control characters; anything else is refused (`unknown`). `launcher --ask <request>` sends that
  line and leaves (lot A-32): what the shell scripts use. Evidence, Control Room, the watchers and
  the update notifier ask it too (`docs/sherlock-everywhere.md`).
- on `sherlock` (lot A-24c), opens Sherlock's panel the same way, its field as it was left: a
  click on Sherlock's head in the bar, or on Sherlock in the dock (lot D-21o). Asked again while
  the panel shows Sherlock, it closes, as the shortcut does.

The compositor's shortcut, **Super + Space** (Alt + Space in nested mode, where the host keeps
Super), still starts `launcher`. Right after choosing its renderer (ADR 0018: a few files of
`/sys`, under a millisecond) and before anything that costs, that program connects to the socket, sends `toggle`, waits for `ok` (1 s at most) and stops. Without a service
listening, it runs on its own, as below.

iced_exwlshell 0.21 reports no keyboard focus to the program: the launcher cannot see it leave.
With its surface over the screen and the keyboard `Exclusive`, only the compositor can take it
away: the lock screen (which hides everything anyway), or the applications view, which hides the
launcher as it opens.

### One launcher at a time, without the service

Without a service (another compositor, a session started by hand), the launcher is started on
demand. Started again while open, it closes the open one: pressing the shortcut twice toggles it. The compositor starts
`$SHERLOCKOS_BIN/launcher` when that file exists, `launcher` in the session's `PATH` otherwise,
with its Wayland socket and X11 display (`compositor/src/launcher.rs`, lot C-01). The shortcut
does not open Mission Control: the gesture key is no longer alone when it is released.

- The first launcher opens `$XDG_RUNTIME_DIR/launcher.lock` (without following a symbolic
  link), takes an exclusive `flock` on it without waiting, and writes its process id in it. It
  keeps the file open while it runs, and empties it when it closes normally (Escape, a start).
- A second one cannot take the lock. It reads the process id and checks that it is a launcher
  before sending anything: it pins the process with `pidfd_open`, compares its program
  (`/proc/<id>/exe`) with its own (`/proc/self/exe`), and only then sends `SIGTERM` through the
  pidfd (`pidfd_send_signal`). It then stops without showing anything.
- Why the check: a launcher closed by `SIGTERM` leaves its id in the file, and a second launcher
  may read the file before a new first one rewrote it. That id may belong to another process by
  now: it is never signalled. Should the id be reused between the check and the signal, the
  pidfd still names the dead process and nothing is sent. Only an id above 1 and other than its
  own is considered.
- A launcher whose program file was replaced since it started (a new build) reads as another
  program: the second start then does nothing and the open launcher stays until Escape.
- The kernel drops the lock when its holder ends, crash included: a stale file never blocks
  the next start. The file is opened close-on-exec, so started programs never inherit the lock:
  a test starts a program as the launcher does, closes the launcher, and a new one takes the
  lock while that program still runs (lot Q-91).
- Without `XDG_RUNTIME_DIR` (or with a relative one, which the XDG specification ignores), or
  when the file cannot be opened, the launcher runs without the lock and logs a warning.

## Languages (I-03)

The launcher and its panel « Demande à Sherlock » speak the session's language (ADR 0047,
`docs/i18n.md`): `main` calls `sherlock_ui::i18n::init()` before anything is drawn. Their texts
are `desktop/sherlock-ui/locales/{fr,en}/launcher.ftl` (`launcher-…` keys); `launcher::text` and
`launcher::sherlock::text` hold `Tr` constants.

- The words that find a system command are a message per language, separated by spaces: the
  French list keeps the English words it already had (`logout`, `shutdown`).
- The journal's lines are whole sentences around the tool's name
  (`sherlock::journal_line`), and their time follows the region's clock (« 21:46 », "9:46 PM").
- The calculator writes its result with the separator of the query, the region's when the
  query has none.
- The names of applications come from their `.desktop` files, in the session's locale, as before.
- `tests/languages.rs` captures the results, a system command, the plan and the journal in
  both languages and both themes: `target/tmp/launcher-i18n-{fr,en}-{dark,light}-*`.

## Performance

Lot P-02, after the author found the launcher slow to appear. Measured on the reference laptop
(Ryzen 7, AMD Renoir chip, Vulkan through RADV), release builds, in a headless KWin 6.3
(`kwin_wayland --virtual`, 1920 × 1080) inside `bwrap` with a `/dev/dri` holding only the AMD
render node, a D-Bus of its own and a temporary home: nothing reached the author's screen, and no
NVIDIA device existed in the sandbox. The applications are the author's (203 desktop entries,
the `kora` icon theme). A frame is shown when the program commits a buffer to its surface, read
from `WAYLAND_DEBUG` (whose printing slows the program a little); other builds ran on the machine
meanwhile.

| From the press to the first frame | Before: a new program | After: the resident service |
| --- | --- | --- |
| First press | 274 ms | 83 ms (the surface created) |
| Next presses | 205 to 218 ms, median 208 ms (5 runs) | 8.7 to 19 ms, median 10.2 ms (7 runs, the surface parked) |

The first frame is drawn transparent, at the start of the opening: the panel shows from the next
one, 17 ms later.

Where the 208 ms went, from the program's own log (`startup.rs`) and the `startup` example of
sherlock-ui (`cargo run --release -p sherlock-ui --example startup`):

| Step | Time |
| --- | --- |
| Start of the process to the renderer choice | 0.3 ms |
| Desktop entries read (`mime-apps`) | 20 to 22 ms |
| Vulkan instance | 14 to 18 ms |
| Adapter | 4 to 5 ms |
| Device | 14 to 15 ms (172 ms the first time after the machine started) |
| iced's pipelines (shaders) | 28 to 29 ms |
| System fonts, read by iced's text (2,694 faces here), then again by its SVG renderer | 64 ms, twice |
| The process started to its first view (Wayland, all of the GPU steps) | 134 ms |
| First view to first frame (fonts, layout, drawing) | 73 ms |

The GPU steps and the fonts come from the `startup` example, without a window, 3 runs; the
others from the launcher's own log, 5 runs.

The service pays all of it once, at the start of the session: its surface of one pixel is drawn
280 ms after the process starts (6.4 s once, on a machine busy with other builds: the start does
not block the session). An opening then only brings its surface back and draws it.

| Animation, frames | Median interval | 95th percentile | Longest |
| --- | --- | --- | --- |
| Opening (18 to 23 frames, 8 runs) | 16.5 to 16.8 ms | 17.3 to 17.8 ms | 23.4 ms |
| Closing (22 to 23 frames, 8 runs) | 16.5 to 16.9 ms | 17.2 to 17.6 ms | 17.9 ms |

At rest, hidden: no frame and no CPU time in 5 s. Shown and still, the text field's caret
blinks: iced draws the surface again twice a second for it. Memory of the service, hidden:
87 MiB resident, 64 MiB proportional (shared libraries counted in part); a launcher started on
demand took 74 to 80 MiB while it was open, and nothing once closed.

The same figures come into the session's log: `start` lines (each step, `took_ms`, `at_ms`) and,
after each opening or closing, a `frames` line (frame count, median, 95th percentile, longest).

### The panel « Demande à Sherlock » (lot P-03)

The author found the panel slow. Measured on the development PC (WSL, 24 threads), release
build, without a screen: `tests/sherlock_frames.rs`, ignored by default since it times the
machine (`cargo test --release -p launcher --test sherlock_frames -- --ignored --nocapture`;
`ICED_TEST_BACKEND=wgpu` for the GPU renderer, here lavapipe, Mesa's Vulkan on the processor;
the mascot's model from `just mascot`). Exchanges as long as real ones: three texts, a plan of
four steps and their calls, an answer of a few paragraphs.

| A frame of the panel, median of 31 | 1 exchange | 5 | 20 |
| --- | --- | --- | --- |
| View built and laid out again, its tree kept (each message) | 0.01 ms | 0.03 ms | 0.13 ms |
| An event of sherlockd: update, then the same | 0.61 ms | 0.58 ms | 0.77 ms |
| Drawn, without the mascot, wgpu on lavapipe | 2.5 ms | 2.9 ms | 2.8 ms |

| Sherlock in his bubble, 5 exchanges, wgpu on lavapipe | Before | After |
| --- | --- | --- |
| Time to his next frame, at rest | 33 ms (30 a second) | 100 ms (10 a second) |
| Time to his next frame, a request running | 33 ms | 33 ms |
| A frame of the panel with him | 19 ms | 17 ms |

What redraws: the view is rebuilt on each message (an event of sherlockd, a key, a frame of an
animation) and costs well under a millisecond, whatever the length of the conversation. Each
frame of the mascot draws the whole panel again, without a rebuild: 30 a second while the panel
showed, even with nothing happening, each costing six times a frame without him. At rest he now
asks for 10 frames a second (`sherlock_ui::launcher::sherlock::IDLE_PACE`, through
`Sherlock3d::pace`), 30 again as soon as he acts (thinking, waiting for a consent, answering,
an alert). The caret of the field adds its two frames a second.

What made the panel feel slow is the wait for the first word: until now, nothing showed before
Claude Code had written its whole text. Timed with Claude Code 2.1.332 and a short question
(five sentences, its smallest model): its start 325 ms, the first words at 1.18 s, the whole
text at 2.14 s; a longer answer or a larger model widens the gap. The panel now shows the
`delta` events of sherlockd (lot A-28c) as they come, then the text in their place, without
fading the same words in twice (`Exchange::writing`, `answer_at`). Each request logs where its
time went: `sherlock request` with `first_event_ms` (sherlockd and Claude Code started),
`first_words_ms`, `ended_ms` and the count of events, so that the author's own log tells it on
the laptop.

## Running it

```sh
cargo run -p launcher                 # in a Wayland session with layer-shell
cargo run -p launcher -- --resident   # the service, hidden; `launcher` then shows or hides it
RUST_LOG=launcher=debug cargo run -p launcher
```

## Limits

- The icons are looked up for 30 px at scale 2 (sharp on the author's screen); an XPM icon is
  not drawn, the initial shows instead.
- The files come from a bounded walk, not an index: past 4 levels or 20 000 entries, a file is
  not found.
- Without `wl-copy`, a copied result lives while the launcher is open, unless a clipboard
  manager takes it; since the launcher keeps the keyboard, it cannot be pasted elsewhere
  meanwhile. `wl-clipboard` is not yet a package of the image (`distro/`): to add with the
  system track.
- The settings of the board's « Réglages » section have no source yet (Control Room).
- `OnlyShowIn` and `NotShowIn` are not checked (a limit of `mime-apps`).
- In software (no GPU, or a compositor without `linux-dmabuf`), or without the service, the
  surface is only the panel: a click outside it does nothing, and the launcher keeps the
  keyboard until Escape or a start.
- The loss of the keyboard focus is not seen (iced_exwlshell does not report it); see Resident
  service.
- The `Comment` key is not read: the line under a name is its `GenericName`.
- Folding knows the composed accented letters only: a name written with combining accents
  (`e` then U+0301) is not folded. Desktop entries and typed text hardly use them.
- No real session was run for this batch: the author's machine rules forbade opening a window.
  The checks of the next section are still to do.

## Checks in a session

1. `cargo run -p launcher`: the panel appears 150 below the top, centered, above everything,
   and typing goes into the field without a click.
2. Type « ki », Enter: Kitty starts, the launcher closes.
3. Start it twice: the second start closes the first.
4. Escape closes it. `kill -9` it, start it again: it opens (the lock was released).

## Tests

`cargo test -p launcher`, on the fixtures only:

- applications: `NoDisplay`, `Hidden` and missing `TryExec` left out, `Terminal=true` only with
  a terminal, localized names, a subfolder;
- search: folding, the order of the tiers, the synonyms dictionary (`synonyms.rs`, `applications_are_found_by_what_they_do_in_both_languages`), the name before the generic name and the keywords,
  every term required, a stable order whatever the file order, the first key filtering, 500
  applications under 50 ms;
- keyboard: « ki » typed into the field then Enter starts Kitty and closes the launcher; every
  fixture reachable with two letters; arrows stop at the ends; a new query selects the first
  result; Escape closes; a click starts its result in its `Path`;
- start: no shell (a `;` in an argument stays in the file name), the working directory, a
  missing program and a missing working directory told apart, a second Enter or click after a
  start starting nothing;
- layout: the panel height for each state, the texts drawn, the surface's place, and three
  screenshots in `target/tmp`;
- motion (`the_results_slide_into_place_and_the_panel_follows`): the first letter makes the
  panel grow from its empty height, partway after 60 ms, at its height and at rest after; an
  arrow slides the selection, then rest; fewer results shrink the panel gently, then rest;
- the board of the typing (`the_typing_board`, ignored, slow: `cargo test -p launcher --test
  launcher -- --ignored board`): the opening, then « e », « ed » and an arrow down, frames 0,
  40, 80 and 240 ms after, in both themes, in `target/tmp/launcher-board.png`;
- sources (`tests/sources.rs`): the order of the sections (applications, system, files,
  Sherlock last; the calculator first), an empty query showing nothing, 5 results a section and
  9 in all with Sherlock's row kept, a disabled Sherlock doing nothing; « Se déconnecter »,
  « Éteindre » and « Redémarrer » waiting for a second Enter at least 400 ms later, an arrow
  cancelling it, « Verrouiller » at once, a held Enter (`repeat`) and a double click never
  confirming, all through a fake session, the program starter never called; « logo », « déco »,
  « quit » offering no command, a command found by its name before the files and by a keyword
  after them; the
  `loginctl` and `systemctl` commands built and never run, a launcher without a session
  refusing them; the copy through `wl-copy -- <result>` (recorded) or iced's clipboard; files
  with accents, hidden and heavy folders, level 5 and links left out, the open command of a
  file and of a folder, a type nobody opens disabled; the walk stopped at 20 000, never
  entering another device, and run in the background; an application's icon from a fake `hicolor`, Evidence's from the hicolor theme of sherlock-ui (D-03); three more screenshots;
- calculator (`calc.rs`): priorities, `^` to the right, unary minus, modulo and percent, comma
  and point, division by zero, invalid expressions, a lone number, deep nesting, the writing of
  results;
- « Demander à Sherlock » (`ask.rs`): the query as typed. The panel (`sherlock.rs`, lot A-19):
  the events fill an exchange and Sherlock's mood follows; the reasons without an answer, the
  service's words included; the conversation of the store as the journal's session, a step
  still waiting stopped by the end. `tests/conversations.rs` (lot A-28h), on a real service
  answered by a fake `sherlockd`: a question kept with the source `launcher`, a follow-up in the
  same conversation with its recap, « Continuer dans Sherlock » drawn and starting
  `sherlock-app --open <id>`; a request with a plan answering in the panel, nothing opened by
  itself (lot A-31). `tests/launcher.rs`: Tab opens the panel, which
  says when the service is not there, then
  the plan and its states as injected events tell them (`launcher-sherlock`,
  `launcher-sherlock-1366`); `tests/sources.rs`: Enter on Sherlock's row opens it, Escape comes
  back. Never the real sherlockd nor Claude Code.
- single instance: the lock taken, our own id never signalled, a stand-in launcher (a copy of
  the test program) closed by `SIGTERM`, the file emptied by a normal close and the lock free
  again, a live `sleep` and a dead id never signalled, a linked lock file refused, odd file
  contents signalling nobody.

- resident service (`tests/service.rs`, `service.rs`): a toggle shows then hides the panel and
  each opening starts with an empty search; Escape and a start hide it without ending the
  program; a click beside the panel closes it and a click on it does not, on three screens; the
  program started by the shortcut hands its press to the service and ends; an opening, from the
  press sent to the panel laid out, under 100 ms (best of 5, in a debug build); the session
  starts the service again when it stops (the real `sherlockos-session`, with fake programs);
  requests acknowledged, a second service refused, a stale socket replaced, an unknown line
  refused.

`cargo test -p sherlock-ui launcher`: contrast of the texts on the panel, on the selected row
and on Sherlock's row in both themes, of the glyphs on their tiles, the glyphs inside the grid,
and the panel height with five sections.

## Open questions

- **Icons.** `desktop/icon-theme` (D-22b, `docs/icon-theme.md`) is the shared lookup; the dock
  and Evidence should move onto it in a batch of their own (they were being changed by another
  batch meanwhile).
- **Locales.** `launcher::locales` repeats the function Evidence keeps private; it could move to
  `mime-apps` with that same batch.
