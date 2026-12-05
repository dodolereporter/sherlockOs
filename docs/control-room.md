# Control Room

Control Room is the settings application of the desktop (lot D-26a). Each setting is written to
the file that its program already reads and follows live: nothing has to be restarted, and every
setting survives a restart. It opens from « Réglages » in the bar's Sherlock menu, or with
Super + comma (lot Q-31). The look follows the « Réglages » board
(`docs/design/planches/Reglages.dc.html`): a sidebar of 240 with the search on top, the page on
the right in cards. Its sizes, motions and French texts are in `sherlock_ui::control_room`.

```sh
cargo run --release -p control-room
just install-control-room   # binary in ~/.local/bin, desktop entry, icon
```

To try it without touching your own settings, give it a configuration folder of its own:
`XDG_CONFIG_HOME=$(mktemp -d) cargo run --release -p control-room`.


## Languages

Control Room speaks French and English (ADR 0047, lot I-06): the session's language, French
otherwise, its numbers and hours in the region's formats (« 59,95 Hz » or "59.95 Hz", the
hours of the themes on the region's clock). Its texts are in
`desktop/sherlock-ui/locales/{fr,en}/control-room.ftl`; the search finds a setting by its
name and words in the language shown. The keyboard layouts keep their xkb names and get a
translated name each. See `docs/i18n.md`; the captures are `control-room-i18n-{fr,en}-*`.

## Runtime (lot CR-01)

On Wayland, Control Room runs on `iced_exwlshell`, as Evidence since lot E-02a (ADR 0029,
`src/shell.rs`): at launch, a probe looks for a compositor with an `xdg_wm_base` of version 2 at
least; its window is then an `xdg_toplevel` made with `NewBaseWindow` (app id `control-room`,
client-side decorations). Under X11, or on an older compositor (WSLg's Weston), iced's own
runtime on winit runs it as before. The title bar's buttons act on the window of either runtime;
closing it, from its button or from the compositor, ends the program once the settings still
waiting are written. The runtime offers no smallest size: the pages fold their columns, as
before.

One Wayland connection for the whole program, as Evidence's since lot Q-63: Control Room opens
it and gives it to the runtime (`ExWlSettings::with_connection`), and its text clipboard (the
search field, the text fields of the pages) is served on it by a thread with a data device of its
own (`src/clipboard.rs`, through `iced_exwlshell::set_text_clipboard`), instead of
smithay-clipboard, which would read the same socket with a second state of the protocol. The
same thread serves the primary selection (lot E-17, `zwp_primary_selection_v1`): the text
selected in a field is copied, the middle button pastes another application's selection where it
is pressed (`sherlock_ui::primary` around each window's view); it sets it with the serial of the
last key or button. Test: `the_primary_selection_goes_both_ways` in `tests/wayland.rs`. The
screens page keeps
its own connection for `wlr-output-management`, a client of its own (ADR 0025).

The dropdowns' lists are popups of their own on Wayland (lot CR-01b, `src/lists.rs`, sherlock-ui's
`list_button`): a press on the closed field (the chosen value and a chevron, as the `pick_list`
it replaces) gives the list and where the field is; the list opens under it in an `xdg_popup`,
its menu over its shadow, flipped above it or slid at the screen's edges by the compositor,
twelve rows at most before they scroll. The popup takes the keyboard (a grab); a choice sets the
value and closes it, as Escape and a click elsewhere do. The surfaces start transparent and the
window paints its body, as Evidence's (lot Q-57). Under winit the dropdowns stay iced's
`pick_list`. Test: `a_dropdown_opens_its_list_in_a_popup` (the field pressed, the list opened,
a choice, the compositor's dismissal; captures of the list at two widths).

Glass blurred behind (lot CR-01c, as Evidence's in lot UI-12a): Control Room takes sherlock-ui's
`layer-shell` feature, so that its lists' popups ask the compositor for the blur behind their menu
(`ext_background_effect_v1`), and the wide window's sidebar is glass of the palette
(`theme::sidebar_glass`) over the desktop blurred behind the window, as the Finder's: the window's
body is painted beside it, not under it. Folded over the page in a narrow window, the sidebar
stays opaque (the page is under it, not the desktop). Control Room has no sheet. With « Réduire la
transparence », without alpha or on a chip too slow, the glass is opaque or veiled, as everywhere.
Test: `the_sidebar_and_the_lists_ask_for_the_blur` (the regions declared, captures of the window
wide and narrow).

Test: `tests/wayland.rs` runs the real program against the compositor without a screen and
another application: the search field's text goes to the clipboard (Ctrl+A, Ctrl+C) and comes
back read by the compositor; another application's text comes into the field (Ctrl+V).

## Pages

D-26a1 brought the appearance and touchpad pages; D-26a2 sound, lock and default applications;
D-26b the screens; D-26c the keyboard page and the gestures of the touchpad page.

Every page has a button « Demander à Sherlock » at the right of its title (lot A-32): it opens
Sherlock's panel with « Aide-moi avec : <page> » written in it (`sherlock_ui::ask`,
`docs/sherlock-everywhere.md`), to send or not.

### Sections of the sidebar (lot D-26t)

The sidebar groups its pages in sections, as the settings of macOS and Windows do, each under
its title in small grey capitals (sherlock-ui's `nav_section`, the one of Evidence's
« Favoris »). The Reglages board has no sections (its twelve pages are flat): the grouping
follows the rules of the board.

| Section | Pages |
| --- | --- |
| « Connexions » ("Connections") | « Réseau », « Bluetooth » |
| « Écrans et son » ("Displays and sound") | « Écrans », « Son » |
| « Personnalisation » ("Personalization") | « Apparence », « Dock », « Barre » |
| « Saisie » ("Input") | « Clavier », « Éclairage du clavier » (only with a lit device, below), « Pavé tactile et souris », « Langue et région », « Accessibilité » |
| « Sécurité et comptes » ("Security and accounts") | « Utilisateurs », « Verrouillage », « Sécurité », « Presse-papiers » |
| « Système » ("System") | « Recommandations », « Énergie », « Mises à jour », « Modules », « Applications par défaut », « Jeu et carte graphique », « Conteneurs », « Sherlock » |
| no title, at the bottom | « À propos » |

Each page says its section (`search::Page::section`, a `match` the compiler wants whole), and
`Page::ALL` holds the pages in the sidebar's order, section by section: a new page is a variant,
its place in `Page::ALL` and its arm in `section`. `Page::sections()` gives the sidebar, a section
without a page left out. The titles are `cr-section-*` in `control-room.ftl`. The search is
unchanged: while a query is typed, the sidebar shows its results, without sections. The titles
take no focus: Tab goes down the entries in the order shown. The sidebar scrolls when the window
is shorter than it, which the default window is.

![Sections, in French](control-room/sections-fr.png)
![Sections, in English](control-room/sections-en.png)

Each page has its line icon in the sidebar (`search::Page::icon`); « Dock » and « À propos » take
the author's pictures, `Icon::Dock` and `Icon::Information` (lot E-20c, see `docs/sherlock-ui.md`).
« Conteneurs » and « Jeu et carte graphique » take the Reglages board's cube and gamepad
(`Icon::Cube`, `Icon::Gamepad`, the gamepad of the Panels board). « Barre » and « Mises à jour »
take the author's sixth lot (lot E-20d): `Icon::Bar`, a screen with its bar, and `Icon::Update`,
a circular arrow, also at the head of « Mises à jour »; « Modules » (S-30e) its parcel,
`Icon::Package`. The rows that list what an update brings
have the lot's pictures before their name (`view::row_icon`): the shield for « Sécurité », the
parcel for « SherlockOS », « Arch Linux » and « Applications », the chip for « Pilotes »,
« Firmwares » and « Pilote NVIDIA » (« Jeu et carte graphique »); « Historique » has the clock.

| Page | Setting | File | Read by |
| --- | --- | --- | --- |
| « Écrans » | Arrangement (dragged), resolution, refresh, scale (100 to 200 %), rotation, main screen, on or off | `$XDG_CONFIG_HOME/sherlockos/displays.conf`, per screen (EDID), written by the compositor | « Compositor », « through `wlr-output-management` (ADR 0025) » |
| « Apparence » | Theme: Sombre, Clair, Auto, and the hours of Auto (half-hour steps) | `$XDG_CONFIG_HOME/appearance/appearance.conf` | « Every program (`appearance-config`) » |
| « Apparence » | Wallpaper among the installed ones, « Suivre le thème » | `$XDG_CONFIG_HOME/sherlockos/wallpaper.conf` | « Compositor » |
| « Dock » | Size, magnification and its strength, hiding, edge (on « Apparence » until D-26l); Sherlock in the dock; the downloads stack in the dock, how it opens (fan, grid, list, automatic), shows (its files stacked or the folder) and sorts | `$XDG_CONFIG_HOME/dock/dock.conf` (`IconSize`… `ShowSherlock`, `Stack`, `StackView`, `StackDisplay`, `StackSort`) | « Dock », « live » |
| « Barre » | The date before the time, the seconds, the battery's percentage (D-26s) | `$XDG_CONFIG_HOME/bar/bar.conf` (`[Bar]`: `ShowDate`, `ShowSeconds`, `BatteryPercent`) | « Bar », « live (500 ms) » |
| « Jeu et carte graphique » | The card that draws the desktop (on « Écrans » until D-26s) | `$XDG_CONFIG_HOME/sherlockos/graphics.conf` (`main-card`) | « Compositor », « at the next session (D-40) » |
| « Clavier » | Layout (a menu of common xkb layouts, or « Celle du système »), delay before repetition (150 to 1000 ms) and repeats per second (2 to 50), a field to try them, the desktop's shortcuts listed | `$XDG_CONFIG_HOME/sherlockos/keyboard.conf` | « Compositor » |
| « Pavé tactile et souris » | Right click: « Appuyer à deux doigts » (default) or « Coin en bas à droite »; tap to click; natural scrolling; speed; off while typing | `$XDG_CONFIG_HOME/sherlockos/touchpad.conf` | « Compositor » |
| « Pavé tactile et souris » | Gestures: three fingers down (« Rien » or « Réduire la fenêtre »), tap and drag, drag lock; the gestures that do not change are listed | `$XDG_CONFIG_HOME/sherlockos/touchpad.conf` | « Compositor » |
| « Pavé tactile et souris » | « Montrer les clics » | `$XDG_CONFIG_HOME/sherlockos/pointer.conf` | « Compositor » |
| « Langue et région » | Language of the interface, region of the formats (an example under it), the keyboards in their order (added, moved, removed, `MAX_KEYBOARDS` at most), the time zone, found by a city or a country | `$XDG_CONFIG_HOME/locale.conf`, `$XDG_CONFIG_HOME/sherlockos/keyboard.conf`; the zone through `timedated` | « The session (at the next login) », « the compositor », « the system » |
| « Son » | Output and microphone to use, the volume of each | PipeWire, through `pactl` | « Every application » |
| « Verrouillage » | Delay before the lock: 1 to 60 minutes, or never; « Prévenir avant de verrouiller »: 5, 10, 15 or 30 s of darkened screens with a countdown, or « Non » (D-25o) | `$XDG_CONFIG_HOME/sherlockos/lock.conf` (`idle-minutes`, `warn-seconds`) | « Compositor (D-25a », « D-25o) » |
| « Énergie » | When the screens go off without input: 1 to 60 minutes, or never (D-32); the brightness, the energy profile and the battery are not files (below) | `$XDG_CONFIG_HOME/sherlockos/power.conf` (`screen-off-minutes`) | « Compositor (D-38) » |
| « Presse-papiers » | Clipboard history on or off, kept on disk or in memory (lot D-42) | `$XDG_CONFIG_HOME/sherlockos/clipboard.conf` (`history`, `keep-on-disk`) | « Compositor (D-42) » |
| « Sherlock », « Présences » | Where Sherlock shows itself (lot A-24c): in its panel, the companion on the screen, its head in the bar, each on or off; « Tenues de saison », his outfit by the date (lot M-02) | `$XDG_CONFIG_HOME/sherlockos/sherlock.conf` (`panel`, `companion`, `bar`, `seasons`) | « the launcher as its panel opens », « the companion », « the bar within 250 ms », « the outfit when the model is read next » |
| « Sherlock » | Its alerts (lot A-22): disk almost full and its threshold (5 to 25 % free), failed service, worn battery and its threshold (50 to 80 % of its capacity), updates waiting, each on or off | `$XDG_CONFIG_HOME/sherlockos/alerts.conf` (`disk`, `disk-percent`, `units`, `battery`, `battery-percent`, `updates`) | « `sherlockd --watch` », « at its next round (A-22) » |
| « Sherlock », « Mémoire » | Sherlock's memory (lot A-23b): each fact read, changed in place (`sherlock_memory::sentence`'s rules: one line, 180 bytes, nothing hidden, no Markdown mark at its start, the reason shown otherwise) or forgotten, and « Tout oublier », pressed twice; read again each time the page opens, read and written off the interface thread; each change made on the file as it is when written, by the fact's text, so that a fact Sherlock kept meanwhile stays (lot A-23c) | `$XDG_STATE_HOME/sherlock/memoire.md` (`sherlock-memory`) | « sherlockd's memory server (A-23) » |
| « Mises à jour » | The mode of the automatic updates (« Installer », « Me prévenir », « Jamais »), their time (half-hour steps) and the least battery they install on (lot D-26k3) | `/etc/sherlockos/update.conf` (`mode`, `time`, `min_battery`), through `pkexec sherlockos-update-settings` | « `sherlockos-update` (S-19) » |
| « Applications par défaut » | Browser, mail, text editor, terminal, files, images, video, music | `$XDG_CONFIG_HOME/mimeapps.list`; the terminal in `xdg-terminals.list` | « Every program that opens a file or a link » |

A file is only written once a setting changes: until then, the programs keep their own
defaults. Writing never starts from what Control Room read when it opened: the file is read
again as it is on the disk, the change is made there, and only the line of the key that changed
is replaced (or added at the end of its group). Comments, blank lines, other groups, unknown keys,
lines the file gets wrong and the order all stay; an application pinned in the dock while
Control Room is open stays pinned. Every file goes through `mime_apps::write_atomically`: whole
or not at all, with the permissions it had (a 0600 file stays 0600), through its symbolic link
even when the link is still dangling, the folder flushed after the rename.

In a file that is read, a line that cannot be understood is left aside, goes to the log, and
the other lines count. A file that cannot be read (permissions) or that is not text (not UTF-8,
a NUL byte) is never written: its settings are shown disabled, with the sentence
« Ce fichier de réglages ne peut pas être modifié. ». A file that cannot be written becomes so
too.

A switch, a segmented control or a menu writes at once; a slider writes `SAVE_DELAY` (150 ms)
after its last step, and closing the window writes what waits, then closes. Reading, writing
and flushing the files to the disk never happen on the interface thread: a batch of changes
goes to a task (`Writes::run`), one batch at a time, in the order of the changes; the changes
made meanwhile wait for the next batch and stay shown. The wallpapers installed are found by
the same task that reduces their thumbnails, once: drawing the page never looks at the disk.

**Screens.** The page does not write a file: it is a client of `wlr-output-management`
(ADR 0025), on a Wayland connection of its own, in a thread that runs only while the page is
open or a change waits (`displays::run`). The compositor sends every screen with its modes and
state; what it sends is bounded (16 screens, 256 modes, names of 64 characters). Each change is
sent as a whole configuration and shown once the compositor has taken it. A change of
resolution, refresh, scale, rotation or of a screen on or off asks « Garder ces réglages
d'affichage ? » with « Revenir » and « Garder »; without an answer the previous configuration
comes back after `CONFIRM_DELAY` (15 seconds), as on macOS and Windows. Moving a screen needs no
confirmation. In the arrangement, the screens are drawn to scale; a screen dropped goes to the
nearest place along the edge of another, where it covers none (`arrangement::snap`), and the
main screen (the one at the origin, with the bar drawn on top) stays at the origin: dragging it
moves the others. « En faire l'écran principal » moves the origin to the chosen screen. The last
screen on cannot be switched off. The compositor keeps the setting of each screen under its
EDID names and gives it back when the screen comes back; it writes it only once a change has
held for 20 seconds, so that a change never confirmed is not kept. Under `--nested`, a screen
is a slice of the host window: its resolution cannot change and it cannot turn.

| Captures | |
| --- | --- |
| Wide, dark | ![Screens](control-room/displays-wide-dark.png) |
| Narrow, dark | ![Screens, narrow](control-room/displays-narrow-dark.png) |
| Waiting for « Garder », light | ![Confirmation](control-room/displays-confirm-light.png) |
| In the nested compositor, two screens of its window | ![Nested](control-room/displays-nested.png) |

**Network (lot D-26n).** The « Réseau » page switches the Wi-Fi on or off, lists the networks
around (read again every 5 seconds while the page is open, « Rechercher » asks for a new scan),
and joins one: an open network at once; a protected one through its saved connection, else
with the password asked under it; a network flagged WEP or 802.1X (WPA2 or WPA3 Enterprise, as
eduroam) with a form: WEP and its key, or « Entreprise » with PEAP or TTLS (MSCHAPv2 inside),
the identity, the password and the domain the server's certificate must name. « Autre
réseau… » joins a hidden network by its name. « Oublier » deletes the saved connection of the
network in use, with its secrets. Every call goes to NetworkManager on the system bus, off the
interface thread (`system_services::network`, shared with the bar), and polkit asks where its
policy wants it; the secrets are bounded (256 bytes, 32 for a name) and never logged.

**One window (lot D-26n).** `control-room --page <id>` opens a page: `displays`, `network`,
`bluetooth`, `energy`, `sound`, `appearance`, `dock`, `bar`, `keyboard`, `touchpad`, `lock`, `clipboard`, `accessibility`, `apps`, `containers`, `graphics`, `modules`, `about`, `updates`, `users`. The first Control Room listens on
`$XDG_RUNTIME_DIR/sherlockos-control-room.sock`; a second one hands it its page (one line of at
most 64 bytes) and leaves, and the window shows that page and takes the focus. The bar's
« Ouvrir les Réglages », under a network it cannot join, runs `control-room --page network`.

**Sound.** The page reads the outputs and the microphones with `pactl list sinks` and
`list sources` (the monitors of the outputs left out), their defaults and volumes, off the
interface thread (`system_services::audio`). Choosing a device runs `set-default-sink` or
`set-default-source`; PipeWire moves the sound to it. A volume is set once its slider rests.
The changes reach `pactl` one at a time, in the order they were made, through a queue that
keeps only the last volume of each device, as the media keys do.
Without `pactl`, the page says that the sound does not answer. `wpctl` alone is not enough to list
the devices: the media keys still fall back on it, this page does not.

**Keyboard.** The menu offers the layouts of `control_room::KEYBOARD_LAYOUTS`, each checked
against xkb by a test of the compositor. A layout written in the file by hand that the menu does
not offer shows as « Autre disposition » and is kept until another is chosen; « Celle du
système » empties the `layout` key. The two sliders write once they rest, as the others. The
field to try the keys keeps 200 characters at most and writes nothing. The shortcuts are a table
of `control_room::texts::SHORTCUT_LIST`, the ones `input.rs` and `capture.rs` take: it must
follow them. In nested mode Alt stands for Super, which the page says.

**Gestures.** « Toucher puis glisser » waits for « Toucher pour cliquer », and « Glissement
prolongé » for both: their switches are disabled otherwise. Three fingers up, left and right,
and two fingers pinched are listed under them, without a setting.

**Clipboard.** `clipboard.conf` is read by the compositor within a second of a change (see
"Clipboard history" in `docs/compositor.md`). « Historique du presse-papiers » off forgets
everything at once; « Garder après la déconnexion » is disabled while the history is off.

**Lock.** `lock.conf` is the file of D-25a, read by the compositor live; Control Room writes it
with `desktop_config::lock`.

**Default applications.** Each kind covers several types: the browser `x-scheme-handler/https`,
`http` and `text/html`; images PNG, JPEG, GIF and WebP; and so on (`apps::Kind::types`). The
menu offers the applications that declare the first type, and writes every type with
`mime_apps::set_default`, as Evidence's « Toujours ouvrir avec » does. Two choices made in a row
are written one after the other, each from the file as it is then. The terminal has no MIME
type: the page offers the entries of category `TerminalEmulator` and writes
`xdg-terminals.list`, the file of the proposed freedesktop specification that
`xdg-terminal-exec` reads (`mime_apps::terminals`). The desktop's own programs still pick their
terminal from `$TERMINAL` (`mime_apps::pick_terminal`).

The wallpaper picker shows the wallpapers of the collection (`sherlock_ui::wallpapers`) found in
the wallpaper folders (`desktop_config::wallpaper::dirs`), from the smallest variant of each,
reduced off the interface thread. An image of the user's (`path`) is named above the picker;
choosing a wallpaper replaces it.

### Bluetooth (D-26o)

« Bluetooth » goes through BlueZ on the system bus with the code of the bar's quick settings
(`system_services::bluetooth`, `src/bluetooth.rs`): a connection for reads (5 s at most per
call) and one for actions (60 s, for polkit to ask), each call in a task, never on the
interface thread. The page has:

- the switch of the adapter; a refusal or a failure says so in its help line;
- « Mes appareils », the paired devices, each with the glyph of its kind (headphones, mouse,
  keyboard, phone, computer, gamepad), its name with « … » when too long, « Connecté · 80 % »
  when BlueZ gives the battery, and « Connecter » or « Déconnecter », « Renommer » (a field,
  64 characters at most, BlueZ's `Alias`) and « Oublier » (asked again under the device);
- « Appareils à proximité », found by a scan that runs while the page is open and stops when
  it is left (« Recherche… » beside its title), each with « Appairer »;
- while a device pairs, the agent's question in a card: the code, « Confirmer » and
  « Annuler ». Leaving the page cancels the pairing.

One device at a time: its line says « Connexion… » or « Appairage… » and the other buttons wait.
The page follows what BlueZ announces (`bluetooth::changes`): another program connecting a
device, a battery level, a device found. `control-room --page bluetooth` opens it, as the
bar's « Réglages Bluetooth… » does.

### Dock (D-26l)

« Dock » gathers what `dock.conf` holds besides the pinned applications: the four settings that
were on « Apparence » (size, magnification and its strength, hiding, edge), « Afficher Sherlock
dans le Dock » (`ShowSherlock`), « Afficher les téléchargements dans le Dock » (`Stack`), and the
three choices of the stack's own menu (D-21k2), under the names that menu gives them:
« Présenter le contenu comme », « Afficher comme », « Trier par ». While the stack is out of
the dock, its three choices are disabled. The dock reads the file again within a moment of a
change, as for the other settings. The bar's own settings are on « Barre » (D-26s).

| Captures | |
| --- | --- |
| Wide, dark | ![Dock](control-room/dock-wide-dark.png) |
| Narrow, light | ![Dock, narrow](control-room/dock-narrow-light.png) |
| The stack out of the dock | ![Stack out](control-room/dock-stack-out-wide-dark.png) |

### Energy (D-32)

« Énergie » shows the machine's battery, its screen and its energy profile; a desktop without a
battery or a backlight shows neither. Everything is read in a task, off the interface thread,
as the page opens and every `energy::READ_EVERY` (5 s) while it stays open (`src/energy.rs`):

- « Batterie »: the charge and what the battery does (charging, on battery, charged, plugged in
  without charging), and its « Capacité maximale », the share of its design capacity it still
  holds, with its charge cycles when the kernel counts them. Read from
  `/sys/class/power_supply` (`system_services::battery`): the first battery of the machine, not
  a mouse's (scope `Device`); `energy_full` over `energy_full_design`, or the same in charge, as
  `sherlockd --watch` reads it for its alert of a worn battery (A-22).
- « Limite de charge » (lot H-10), in the same card, only where the firmware has one
  (`charge_control_end_threshold` of a battery, 20 to 100): « 60 % » (a battery kept at rest),
  « 80 % » (every day) and « 100 % », the one set marked. Where `asusd` answers (`asusctl battery
  info`), `asusctl battery limit N` sets it and asusd keeps it, as it keeps the rest of the
  ASUS machine's state; elsewhere `pkexec /usr/lib/sherlockos/sherlockos-charge-limit N` writes
  the file as root (polkit action `org.sherlockos.charge-limit`, which the active session may
  do without a password, as the brightness) and keeps the value in
  `/var/lib/sherlockos/charge-limit`, which `sherlockos-charge-limit.service` writes again at
  each start, many firmwares forgetting it. A limit another tool set (75 %) is said under the
  control, no step marked. Tests: `distro/packages/sherlockos/hardware/tests/test-charge-limit.sh`
  (`just test-update`) on a fake `/sys`, and the Energy scenario with fake `asusctl` and
  `pkexec`.
- « Écran »: the brightness, read from `/sys/class/backlight` and set through logind's
  `SetBrightness`, as the bar and the brightness keys do (`system_services::backlight`): one
  call at a time, the last value asked meanwhile next, so that a slider dragged never queues
  calls; a read never moves the slider while a value is on its way. « Éteindre l'écran
  après »: `power.conf`, which the compositor follows live (D-38). The lock's own delay stays on
  « Verrouillage ».
- « Consommation »: « Économie », « Équilibré », « Performance », through power-profiles-daemon
  on the system bus (`system_services::power`, moved out of the bar, which shares it); a
  profile the machine lacks cannot be chosen, a refusal says so under the control, and without
  the daemon the page says it does not answer.

Control Room itself never writes into sysfs: logind, the daemon and the helper of the charge limit
ask polkit where their policies want it (all three let the active session do it).

| Captures | |
| --- | --- |
| Wide, dark | ![Energy](control-room/energy-wide-dark.png) |
| Wide, light | ![Energy, light](control-room/energy-wide-light.png) |
| Narrow, dark | ![Energy, narrow](control-room/energy-narrow-dark.png) |
| In English | ![Energy, English](control-room/energy-en-wide-light.png) |
| A desktop: no battery, no backlight, no daemon | ![Energy, desktop](control-room/energy-desktop-wide-dark.png) |

### Keyboard lighting (H-10)

« Éclairage du clavier » is in the sidebar, under « Clavier », only when a lit device was found
at the start of the program (`App::sections`, `src/keylight.rs`); on a machine without one, the
page, its settings in the search and its entry do not exist (opened by its name,
`control-room --page keyboard-light`, it says « Aucun clavier lumineux n'a été trouvé »). A
device is found through the tool that drives it, nothing is installed by the page (the
packages are proposed, with the user's consent, by `sherlockos-hardware-offer`, ADR 0063):

- **`asusctl`** on an ASUS laptop: its `leds get` must answer, which it does only when `asusd`
  runs (the daemon's own udev rule starts it on ASUS machines). Effects: « Fixe » (`static`),
  « Respiration » (`breathe`, the colour and black), « Arc-en-ciel » (`rainbow-cycle`), « Vague
  arc-en-ciel » (`rainbow-wave`), « Impulsion » (`pulse`), at medium speed; strength « Éteint »,
  « Faible », « Moyen », « Fort » (`leds set`). asusd refuses an effect the keyboard lacks: the
  page says so under the colour.
- **OpenRGB** where `openrgb` is installed and `openrgb --list-devices` lists a keyboard, a
  keypad, a mouse, a mouse mat, a headset (or its stand) or a gamepad; its modes are the
  effects (`--mode`), the strength `--brightness`. Motherboards, memory and strips are not
  shown. The laptop's own « ASUS Aura » keyboard, which OpenRGB lists too, is left to `asusctl`
  (two cards for one keyboard would fight over it).

The colour is one for every device: eight dots (`sherlock_ui::control_room::KEYLIGHT_SWATCHES`)
and a hue slider that goes round the colour wheel (`hue_colour`), given to the tools as `RRGGBB`.
Choosing a colour plays the effect again; a program that fails or takes more than 20 s (it is
killed) is said under the colour, and nothing is kept by the page: asusd and OpenRGB keep the
last mode themselves. Tests: `scenarios/keylight.rs` with stand-ins for both programs; captures
`keylight-<size>-<theme>`, `keylight-en-wide-light`.

| Captures | |
| --- | --- |
| Wide, dark | ![Keyboard lighting](control-room/keylight-wide-dark.png) |
| Narrow, light | ![Keyboard lighting, narrow](control-room/keylight-narrow-light.png) |
| In English | ![Keyboard lighting, English](control-room/keylight-en-wide-light.png) |

### About (D-26e, D-26h)

« À propos » changes nothing: it says what the system and the machine are, read in a task as the
page opens (`src/about.rs`), each part left out when it cannot be read.

- The system, from `/etc/os-release` (written by `sherlockos-release`, ADR 0046): the version
  and, in its help line, the name of its major (« 2027.0.0 (Lisbon) » becomes « 2027.0.0 » and
  « Nom de code : Lisbon. »), the build (`BUILD_ID`, the version of the packages), the kernel
  (`/proc/sys/kernel/osrelease`). « Notes de version » opens `HOME_URL` followed by `/releases`
  with the default browser (`x-scheme-handler/https` of `mimeapps.list`, as « Applications par
  défaut » sets it), waited for on a thread of its own; without a browser or a home, the button
  is disabled.
- « Cet ordinateur »: the model from DMI (`/sys/class/dmi/id`: the maker as people say it, « Lenovo »
  for « LENOVO »; Lenovo's model is in `product_version`; what a firmware writes when nobody told
  it, « To Be Filled By O.E.M. », is left out), the processor and its logical cores
  (`/proc/cpuinfo`), the memory (`MemTotal`, in GiB rounded up), each graphics card
  (`/sys/class/drm/card*`, named by its PCI ids in hwdata's `pci.ids`, a dependency of the
  package: « NVIDIA GeForce RTX 3060 Mobile / Max-Q »; its ids without the file), and the system
  disk, its size and free room (`statvfs` of `/`).

| Captures | |
| --- | --- |
| Wide, dark | ![About](control-room/about-wide-dark.png) |
| Wide, light | ![About, light](control-room/about-wide-light.png) |
| Narrow, dark | ![About, narrow](control-room/about-narrow-dark.png) |
| In English | ![About, English](control-room/about-en-wide-light.png) |
### Updates (D-26k)

« Mises à jour » shows and drives what `sherlockos-update` does (`docs/updates.md`), read as the
page opens and every 5 s while it stays open (`src/updates.rs`, `src/pages/updates.rs`):

- **The head** says the state in a sentence: « Ton système est à jour », « 3 mises à jour
  disponibles » (when they install by themselves, or what they wait for: the mains, the end of a
  game, of a video or a presentation), « Mise à jour en attente du pilote » (a kernel held
  without its NVIDIA module), « Redémarrage nécessaire », « Installée, avec un problème »,
  « Mise à jour annulée », « La dernière mise à jour a échoué »; then « Dernière vérification ».
  Its buttons: « Rechercher des mises à jour » (`systemctl start --no-block
  sherlockos-update-check.service`), « Installer maintenant » when there is something to install
  (`sherlockos-update-now.service`), « Redémarrer » when a restart is asked (`systemctl
  reboot`). polkit's rule of the package lets the active user start the two units **without a
  password**, as the notification's « Installer » does: the author's choice, since only the
  project's signed updates are installed that way; the settings keep pkexec and the
  administrator's password; « Rechercher » and « Installer » then say « Recherche de mises à jour… » or
  « Installation en cours… » until the state says how it ended. A restart asked from another
  boot (`boot` of the state) is done, and no longer shown. A run under way, asked here or
  started by the timer, shows its step and a bar instead of the buttons: « Étape 4 sur 7 :
  installation des paquets » (check, download, snapshot, packages, migrations, checks,
  applications), read from `/var/lib/sherlockos-update/progress` while the process that wrote
  it runs (`/proc/<pid>`).
- **« Ce qui arrive »** (lot D-26k4), while an update waits: « Sécurité » first, marked
  « Important », the advisories of Arch's security tracker it fixes (package, severity, `AVG-…`);
  « SherlockOS », the packages of `[sherlockos]`; « Arch Linux », the others; each with its
  first five lines (`name old → new`) and how many more. « Firmwares » lists what fwupd offers,
  never installed by the service. Read from `plan`, `ours`, `security` and `firmware` beside
  the state (`docs/updates.md`). Lot D-26k6 adds: « Pilotes », what
  `sherlockos-hardware-packages --missing` names (lot S-23b), installed with « Installer » through
  `pkexec /usr/lib/sherlockos/sherlockos-hardware-install` (the administrator's password; status 3,
  a kernel would come with them, says to install the system's updates first); the firmware's
  « Installer… », which only arms: it says what happens (the machine's own at the next start,
  plugged in) and becomes « Confirmer l'installation », and only that second press runs
  `fwupdmgr update --assume-yes --no-reboot-check` (fwupd asks polkit), or, when the disk has a TPM2 token, `pkexec sherlockos-secure-boot firmware-update` (the same with a one-start bridge that keeps the TPM unlocking, `docs/secure-boot.md`); the text says the firmware installs at the next restart, not now; « Applications », those of
  Flatpak with a new version (`flatpak remote-ls --updates --app`), updated with the system. The
  drivers and the applications are read as the page opens and after an installation, not every
  5 s.
- **« Réglages »** (lot D-26k3): the mode, the time and the battery, written through `pkexec`
  (polkit asks the administrator's password, kept a few minutes); one change at a time, a
  refusal said under its row. « Installer sans interrompre » says when the service never installs: during a
  game, a video or a presentation, on battery under the least charge.
- **« Revenir en arrière »**: the snapshot taken before the last update, and how to start it
  from the boot menu (« Instantanés »). Going back for good stays `snapper rollback`, by hand
  (`docs/updates.md`, « Going back »): the page does not do it.
- **« Historique »** (lot D-26k5): the last five transactions of pacman, the latest first, read
  from the last 256 KiB of `/var/log/pacman.log` (readable by everyone): when, how many packages
  updated, added or removed, and the first five. A transaction never completed, or that changed
  nothing, is left out.

| Captures | |
| --- | --- |
| Wide, dark | ![Updates](control-room/updates-wide-dark.png) |
| Wide, light | ![Updates, light](control-room/updates-wide-light.png) |
| Narrow, light | ![Updates, narrow](control-room/updates-narrow-light.png) |
| In English | ![Updates, English](control-room/updates-en-wide-light.png) |
| A restart asked | ![Updates, restart](control-room/updates-restart-wide-dark.png) |
| A run under way | ![Updates, progress](control-room/updates-progress-wide-dark.png) |
| Drivers, firmware armed, applications | ![Updates, firmware](control-room/updates-firmware-wide-dark.png) |

### Users (D-26r)

« Utilisateurs » lists the accounts of the machine through AccountsService on the system bus
(`src/users.rs`), read in a task as the page opens and after each change: `ListCachedUsers`,
then each account's properties, its system accounts left out, 64 at most. Each shows its
picture (`IconFile`, read square off the interface thread, the person's glyph without one), its
full name, its username and whether it is an administrator (in `wheel`, `AccountType` 1).

- « Ton compte »: the full name (`SetRealName`; no `:` or `,`, which `/etc/passwd` keeps for
  itself), the picture (« Choisir… » asks the desktop's file chooser, the portal's `OpenFile`,
  for a PNG or a JPEG; the image is cropped square around its middle and brought to 256 pixels,
  written as PNG in `$XDG_RUNTIME_DIR` and given to `SetIconFile`, which copies it into
  `/var/lib/AccountsService/icons`, then removed; « Retirer » gives an empty path), and the
  password: the current one, the new one twice, through `passwd`, which asks the current one as
  pam_unix does (each answer written once its question shows, in the C locale): a wrong current
  password and a new one refused (too short) are said apart. « Type de compte » (lot D-26u):
  « Administrateur » or « Standard » (`SetAccountType`, 1 or 0: AccountsService adds the account
  to `wheel` or takes it out). Becoming standard is asked first, under the row (« Ne plus être
  administrateur ? »): only another administrator can give the rights back.
- « Autres comptes »: « Mot de passe… » gives another account a password (`SetPassword`, hashed
  first by `openssl passwd -6`, the password on its standard input only, as the installer does);
  « Rendre administrateur » or « Rendre standard » changes its type at once (`SetAccountType`,
  polkit asking); « Retirer… » asks whether to keep the home folder (`DeleteUser` with
  `removeFiles` false) or delete it. The user's own account and the last administrator cannot be
  removed, and the last administrator, the user or another, cannot be made standard: the button
  (or the segment) is disabled and the reason said; `Users::update` checks it again on what was
  read last.
- « Ajouter un compte »: full name, username (suggested from the first word of the name, without
  case nor accents, until typed; lowercase letters, digits, `-` and `_`, a letter first, 32 at
  most; one taken is said at once), the password twice, « Administrateur »: `CreateUser`, then
  `SetPassword` on the new account.

Every change of AccountsService is sent with the flag that lets polkit ask
(`ALLOW_INTERACTIVE_AUTHORIZATION`): the user's own name and picture need nothing (polkit's
`change-own-user-data`), anything else an administrator's password (`user-administration`,
asked by the session's polkit agent). A refusal is said under what it refused; nothing runs as
root. AccountsService is a dependency of `sherlockos-desktop`, started by D-Bus when first asked;
an account the installer made is read from `/etc/passwd` like any other.

| Captures | |
| --- | --- |
| Wide, dark | ![Users](control-room/users-wide-dark.png) |
| Wide, light | ![Users, light](control-room/users-wide-light.png) |
| Narrow, dark | ![Users, narrow](control-room/users-narrow-dark.png) |
| In English | ![Users, English](control-room/users-en-wide-light.png) |
| Another account's password | ![Password](control-room/users-password-wide-dark.png) |
| Adding an account | ![New account](control-room/users-add-wide-dark.png) |
| Removing an account | ![Removal](control-room/users-remove-wide-dark.png) |
| Becoming standard | ![Becoming standard](control-room/users-demote-wide-dark.png) |

### Bar (D-26s)

« Barre » sets what the top bar shows beside its icons, in `[Bar]` of `bar.conf`
(`dock_config::bar`), which the bar follows live (`docs/bar.md`): « Afficher la date » (the short
date before the time), « Afficher les secondes » (the clock ticks each second; the 12 or 24 hour
format follows the region), « Afficher le pourcentage de la batterie ». Only the key that changes
is written; the icons kept in the bar (`[Tray]`) stay as they are. A note says where the bar's
other settings are: an icon of the notification area is kept by dragging it into the bar,
Sherlock's head is on « Sherlock ».

| Captures | |
| --- | --- |
| Wide, dark | ![Bar](control-room/bar-wide-dark.png) |
| Narrow, dark | ![Bar, narrow](control-room/bar-narrow-dark.png) |
| In English | ![Bar, English](control-room/bar-en-wide-light.png) |

### Containers (D-26s)

« Conteneurs » reads Docker through the Engine API on the system's socket, `/run/docker.sock`
(group `docker`, #682), with a small HTTP/1.1 client of its own (`src/containers.rs`: one request
per connection, 5 s for a read, 40 s for a start or a stop, 60 s for the room taken, 8 MiB at
most, chunked answers read; the same bounds as sherlockd's containers server), in a task as the
page opens and every 5 s while it stays open. No `docker` command, no shell.

- « Service Docker »: its version and « En marche ». Docker missing is a state of its own (ADR
  0060), told apart: no `/usr/bin/dockerd`, « Docker n'est pas installé », with the module that
  brings it (Development); the socket absent or refusing, « Arrêté », and « Démarrer »
  (`systemctl start --no-block docker.service`, polkit asks an administrator's password); the
  socket closed to the user, « Sans accès »: the account is not in `docker`, or was added since
  the login.
- « Tes conteneurs »: every container (`GET /containers/json?all=1`, 256 at most), running ones
  first, each with its image, its Compose project (`com.docker.compose.project`) and its state;
  « Arrêter » (`POST /containers/<id>/stop?t=10`) or « Démarrer » (`…/start`). Only an id of 64
  hexadecimal digits Docker gave goes into a request. One container at a time; a refusal is said
  in salmon on its line.
- « Espace disque » (`GET /system/df`, read as the page opens): the images' layers, the
  containers' own layers, the volumes Docker could measure, the build cache not shared with an
  image, and their total. Nothing is deleted from here.
- « Documentation de Docker » opens `docs.docker.com/get-started` in the default browser.

The test answers as Docker on a socket of its own (`scenarios/containers.rs`).

| Captures | |
| --- | --- |
| Wide, dark | ![Containers](control-room/containers-wide-dark.png) |
| Narrow, light | ![Containers, narrow](control-room/containers-narrow-light.png) |
| In English | ![Containers, English](control-room/containers-en-wide-light.png) |
| Without the Development module | ![Containers, absent](control-room/containers-absent-wide-dark.png) |

### Games and graphics card (D-26s)

« Jeu et carte graphique » shows the graphics cards (`src/graphics.rs`), read from
`/sys/class/drm/card*` (never a render node, nothing that wakes a card), the one the firmware
booted on first: each named by hwdata's `pci.ids` as « À propos » names it, with its kernel driver
(`amdgpu`, `i915`, `xe`, `nvidia`, `nouveau`, or none), whether a dedicated card sleeps
(`power/runtime_status`: « En veille » or « Active »), and the screens plugged into it (its
connectors whose `status` is `connected`; `eDP`, `LVDS` and `DSI` are « Écran intégré »). The
cards are read again every 5 s while the page is open. With an NVIDIA card beside another chip,
« Carte graphique du bureau » (`graphics.conf`, D-40) moved here from « Écrans »: the compositor
does not say which card it renders on, so the page shows the setting and which card each screen
is plugged into.

« Pilote NVIDIA », with an NVIDIA card: the version of `nvidia-utils` when NVIDIA's modules are
installed (`pacman -Q`); else what `sherlockos-hardware-packages` names for the machine
(`docs/hardware.md`): NVIDIA's open modules for a card from Turing on, with « Installer », or
nouveau for an older card, with its firmware to install when missing. « Installer » runs the
helper the session's offer and « Mises à jour » run, `pkexec sherlockos-hardware-install`
(`updates::install_drivers`), which reads the list again itself; a refusal of polkit, a kernel
that would come with them (status 3) and the restart needed are said. Nothing of Steam or of the
game mode here yet: they come with J7.

| Captures | |
| --- | --- |
| Wide, dark: NVIDIA's modules offered | ![Graphics](control-room/graphics-wide-dark.png) |
| Narrow, dark | ![Graphics, narrow](control-room/graphics-narrow-dark.png) |
| In English | ![Graphics, English](control-room/graphics-en-wide-light.png) |
| NVIDIA's modules installed | ![Graphics, installed](control-room/graphics-installed-wide-dark.png) |

### Modules (S-30e)

« Modules », in « Système » after « Mises à jour », adds and removes the modules of ADR 0060
(`docs/modules.md`), through the one path
Sherlock takes too, `sherlockos-update module` (`src/modules.rs`). Nothing runs as root in
Control Room, and nothing is read off the interface thread.

- **The list**, as the page opens: `sherlockos-update module list` (the meta-packages installed are
  the only truth), the modules this Control Room knows in their order, WPS Office under Office.
  Each with its name and what it brings (sherlock-ui's `modules.ftl`, shared with the installer)
  and its size: what its own packages download when it is absent (`module plan add`, the packages
  already installed left out: they are the system's update), what removing it would free when it
  is there (`module plan remove`, installed sizes). Without a check of the updates yet, the plan
  cannot be made and the page says the size comes after one. WPS Office, from Flathub, has none.
- **« Ajouter… » or « Retirer… » first shows the plan**, under the module: the packages added and
  how much they download, the system's update made in the same transaction, what comes from
  Flathub, the services started or stopped, the packages removed and what they free, what stays
  (Docker's data, the Steam library), and that the administrator's password is asked. A removal
  pacman refuses, because another package requires one of the module (`sherlockos-desktop` of
  the transition on a system not migrated yet), says which and by what, in salmon, and offers no
  confirmation.
- **The confirmation** starts `sherlockos-module@<verb>-<id>.service` with
  `systemctl start --no-block`, as « Mises à jour » starts its units: its polkit rule asks the
  administrator's password (`auth_admin_keep`). A refusal is said on the module's line. The run
  is the system's: closing the window never stops pacman.
- **The run**, read every 5 s while the page is open from `/var/lib/sherlockos-update/module`:
  its step and a bar (« Ajout en cours. Étape 2 sur 3 : téléchargement. »), whoever started it
  (Sherlock too): nothing else is offered meanwhile. Its end, on its line: « Module ajouté. »,
  « Reconnecte-toi pour utiliser Docker » after Development, « Redémarre pour finir » with
  « Redémarrer » when the system's update made with it asks it, « Module retiré. Tes données
  restent. ». A failure in a sentence of its own: an update held back, no release followed yet,
  the download, no snapshot, pacman (with the snapshot to go back to), Flathub; else the unit's
  journal. A run said running whose unit is no longer active, or a unit that failed before it
  wrote anything, is said failed.

The search finds each module by its name and by what it brings (« steam », « docker », « gimp »).
The test answers as `sherlockos-update`, pacman and systemctl (`scenarios/modules.rs`).

| Captures | |
| --- | --- |
| Wide, dark | ![Modules](control-room/modules-wide-dark.png) |
| Narrow, light | ![Modules, narrow](control-room/modules-narrow-light.png) |
| In English | ![Modules, English](control-room/modules-en-wide-light.png) |
| The plan of an addition | ![Plan](control-room/modules-plan-wide-dark.png) |
| An addition under way | ![Progress](control-room/modules-progress-wide-dark.png) |
| A removal refused | ![Refused](control-room/modules-required-wide-dark.png) |
### Security (ADR 0059)

« Sécurité », in the section « Sécurité et comptes », shows how the machine starts and how its disk
opens, from `sherlockos-secure-boot
status` (`security.rs`, read as the page opens, after each action; `docs/secure-boot.md`). It
uses the sidebar's lock icon, as « Verrouillage » does: a shield is missing from the author's
icons.

| Row | What it says | What it offers |
| --- | --- | --- |
| Secure Boot | « Activé » with this machine's keys; « Activé, autres clés »; « Désactivé »; « Indisponible » without UEFI | Off in Setup Mode: « Activer », then « Confirmer » with what it changes (Microsoft's keys kept, BitLocker's recovery key asked once): `pkexec sherlockos-secure-boot setup`. Off or on with other keys outside Setup Mode, or our keys enrolled but Secure Boot still off: « Redémarrer dans le firmware » (`systemctl reboot --firmware-setup`), with what to do there |
| TPM unlocking (an encrypted disk only) | « Activé » or « Désactivé » | Secure Boot on with this machine's keys and a TPM 2.0: the disk's password and « Activer » (`pkexec sherlockos-secure-boot tpm-enroll`, the password on its standard input, never kept by the page); sealed: « Retirer » (`tpm-remove`). Otherwise why not |

A line under each card says that an action runs, then how it ended: done, refused by polkit
(the administrator's password not given), or failed (a wrong disk password says so). The TPM
card ends with a reminder of the recovery key (ADR 0050). Sherlock reaching the same actions,
the enrollment of keys with the reinforced consent (ADR 0059), comes with its MCP server.

### Recommendations (D-60)

« Recommandations », the first page of « Système », is the health of the system in a few checks
(`recommendations.rs`). Each is read off the interface thread by the program that knows it, and
answers on its own: its row spins until it does. They are read at the start (so that the sidebar
counts them whatever page is open), as the page opens, after an action, and by « Vérifier à
nouveau ». A check that cannot run on the machine (a tool missing, no battery, no UEFI) is left
out. The sidebar shows after the page's name how many checks ask for something, nothing when all
is well. Every row has a status (« OK », « À faire », « Attention »), one sentence and, when there is
something to do, one button.

| Check | Read from | « À faire » / « Attention » | Button |
| --- | --- | --- | --- |
| « Mises à jour à installer » | the state of `sherlockos-update` (updates, firmware, restart) | something waits, never checked; Attention: the last run failed | « Voir les mises à jour » opens « Mises à jour » |
| « Démarrage sécurisé » | `sherlockos-secure-boot status` | Secure Boot off; an encrypted disk a TPM could open (our keys) | « Ouvrir Sécurité » |
| « Point de retour récent » | `snapper --jsonout --utc -c root list` | none, or older than 14 days | « Créer un point de retour » (`pkexec snapper create`) |
| « Espace libre » | `statvfs` of `/` | under 15 %; Attention under 5 % or 1 GiB | « Voir le disque » opens « À propos » |
| « État de la batterie » | sysfs: capacity against design, `charge_control_end_threshold` | under 80 %; Attention under 60 % | « Voir l'énergie » |
| « Pilotes proposés » | `sherlockos-hardware-packages --missing` | the packages it names | « Voir les pilotes » opens « Mises à jour » |
| « Services en échec » | `systemctl --failed`, system and `--user` | Attention: any | « Relancer » (`systemctl restart`, through `pkexec` for the system's) |
| « Flathub » | `flatpak remotes` | no `flathub` remote | « Ajouter Flathub » (`flatpak remote-add --user`, no password) |

With every check green the page shows one sentence and no list: « Tout va bien : il n'y a rien à
faire pour le moment. » The charge limit is said in the battery's sentence when the machine has
one; Control Room does not set it yet. Snapper answers an ordinary user only when its
configuration allows them (`ALLOW_USERS`): when it does not, the check says nothing.

No button opens Sherlock with the row as context: no page of the desktop does yet (the
application takes `--new`, `--open` and `--attach` only), so the button is left for when that
exists. The page uses `Icon::Check` in the sidebar, the author's icons having none for health. Each
check is a setting of the search (`Setting::Check*`, with its words), so « flathub », « batterie »
or « snapper » find their row. The tests run the page on fake programs and a fake `/sys`
(`scenarios/recommendations.rs`); the free room of the disk is fixed by the test.

![Recommendations, dark](control-room/recommendations-wide-dark.png)
![Recommendations, narrow, light](control-room/recommendations-narrow-light.png)
![Everything green](control-room/recommendations-good-wide-dark.png)

### Language and region (I-07)

The page keeps the language apart from the formats (ADR 0047): the language goes to `LANG` and
`LANGUAGE`, the region to `LC_TIME`, `LC_NUMERIC` and the other formats, in `locale.conf`, which
the session reads at the next login (`docs/i18n.md`). The keyboards are xkb's lists in
`keyboard.conf` (`fr,us` with the variants `,`): the first is the one « Clavier » shows, the
others are added from the same menu of layouts, moved up and down, removed. No keyboard shortcut
switches them: with several, the bar's menu does, with a click (I-02); the login screen's choice
belongs to the greeter (I-05). The time zone is the system's: chosen in a menu of
`zone1970.tab`, set through `timedated` (polkit asks; a refusal says so in its help line). Each
zone shows its city and its main country in the interface's language, and its offset of now,
« Paris · France (UTC+1) »: the names come from the `places` messages of `sherlock-ui`
(`country-<code>`, and `city-<zone>` where the city's name differs from the zone's), the offset
from the zone's file (`system_services::time::offset`, its transitions then the rule of its
footer). The field above the menu keeps the zones whose city, countries or name hold every word
typed, accents and case left out: « danemark » finds Berlin, which tzdata gives Denmark. There is
no switch for an automatic zone: no service follows the computer's location yet, and a switch
that does nothing would mislead (`desktop_config::time` keeps the setting for that service).

![Language and region, dark](control-room/language-wide-dark.png)
![Language and region, light](control-room/language-wide-light.png)
![Language and region, narrow, dark](control-room/language-narrow-dark.png)
![Language and region, in English](control-room/language-en-wide-light.png)

## Changes made elsewhere

While Control Room is open, its files are looked at every `follow::FILES_EVERY` (2 seconds:
their modification time and length only, on a thread of their own), and `mimeapps.list` with
them. When one changes (by hand, or by its program: a pin in the dock), the settings are read
again off the interface thread and shown, unless a change of ours waits or is being written:
that one is read back once written. While the sound page is open, `pactl subscribe`
(`system_services::watch::sound`) tells when an output or the default changes: the devices
are read again, unless a change of ours is on its way to `pactl`. The appearance file is also
followed for the theme, as before.

## Search

The field on top of the sidebar finds a setting by its name, its page or the words people use
for it (`texts::*_WORDS`), without case nor accents. Every word typed must be found. Names that
start with the query come first. The part of the name that matched is drawn in green. Enter or a
click opens the page of the setting, and the setting is lit with the selection's blue, which
fades out over `SPOTLIGHT`. Escape empties the field. Ctrl+F puts the keyboard in it.

## Motion and sizes

- A new page comes up from 12 px below while it fades in, on the spring of an opening; the page
  left fades out under it over the same fade, rising a little, and takes no click.
- The results of the search come in one after the other, 30 ms apart, each fading in and coming
  up 6 px. A name too long for the sidebar is cut with « … » (its highlight is then left out).
- A setting opened from the search is scrolled to on the spring of an opening, a section's gap
  below the top of the page, unless it shows already (`scroll::find`: an operation finds the
  row by its id and the page's scrollable in the window laid out). Then it is lit.
- A choice of a list of radio buttons (a long sound output) is cut with « … ».
- A default application that could not be written says « Ce fichier de réglages ne peut pas
  être modifié. » under its menu, until it is written.
- The dropdown menus are iced's `pick_list`: they open and close without motion (not done).
- Switches, segmented controls, sliders and menus are those of sherlock-ui, with their own
  motion. The window's entrance and exit are the compositor's.
- Below 720 px of width, the sidebar folds away. The button on the left of the title bar slides
  it back over the page, which darkens. Choosing a page, a click on the page or Escape fold it.
- Below 560 px of page, a wide control (segmented control, slider, radio buttons) goes under its
  label, full width. The page is never wider than 760 px. The wallpapers fill each line of
  their card, from 128 to 176 px wide.

## Code

| Module | Role | iced |
| --- | --- | --- |
| `settings` | Where the files are, reading them all, writing one: the `settings-files` crate (lot A-17), shared with Sherlock's settings server, which sets a key the same way (`Settings::set_key`) | no |
| `search` | The pages and their sections, the settings of each, the search | no |
| `thumbnails` | The installed wallpapers and their thumbnails | no |
| `sound` | Outputs, microphones and volumes through `pactl` | no |
| `apps` | The kinds of default applications, their choices, writing them | no |
| `displays` | The compositor's screens through `wlr-output-management`, in a thread | no |
| `arrangement` | The screens drawn to scale, where a dropped screen lands | no |
| `containers` | « Conteneurs » (lot D-26s): Docker's Engine API on its socket, the containers, the room taken, a start or a stop, the service started through `systemctl` | yes (`Containers::update`) |
| `modules` | « Modules » (lot S-30e): `sherlockos-update module list` and `plan`, the module's packages told from the system's update, a removal pacman refuses, the unit started through `systemctl`, the state of the run | yes (`Modules::update`) |
| `graphics` | « Jeu et carte graphique » (lot D-26s): the cards of `/sys/class/drm`, their driver, sleep and screens; NVIDIA's modules from `sherlockos-hardware-packages` and pacman, installed through `pkexec` | yes (`Graphics::update`) |
| `about` | What « À propos » will show (lot D-26e): `os-release` (version, name of the major, build, home), the model (DMI, the maker's name as people say it, firmware placeholders left out), the processor and its logical cores, the memory in GiB rounded up, the graphics cards named by hwdata's `pci.ids` (a dependency of the package), the kernel, the system disk (`statvfs`, through rustix); the default browser launched on the release notes and waited for | no |
| `updates` | What « Mises à jour » shows and changes (lots D-26g, D-26k1 to D-26k6): `update.conf` read with the rules of `sherlockos-update` (a value out of bounds is its default), its state (`result`, `available`, `restart`, `snapshot`, `checked` as UTC), one setting changed with `pkexec sherlockos-update-settings key=value` (126 and 127, polkit's refusal, told apart from a failure), « Rechercher » and « Installer maintenant » as `systemctl start --no-block` of `sherlockos-update-check.service` and `sherlockos-update-now.service`, « Redémarrer » as `systemctl reboot`; a restart asked from another boot left out; what a waiting update waits for; the step of a run under way, while its process runs; the plan, ours told from Arch's, the advisories it fixes and the firmware offered; the history, from pacman's log; the drivers, the firmware's installation and Flatpak's applications | yes (`View::update`) |
| `users` | What « Utilisateurs » shows and changes (lot D-26r): the accounts of AccountsService and their pictures, the forms, the calls with polkit's flag, the portal's file chooser, the picture prepared, `openssl passwd -6` and `passwd` driven question by question | yes (`Users::update`) |
| `app` | State, messages, saving, animations | yes |
| `view` | Window, title bar, sidebar, page and its transition, cards and rows | yes |
| `pages` | One module per page | yes |
| `scenarios` | Tests: files, search, navigation, captures | tests |

Added to sherlock-ui: the `control_room` module, a dropdown menu (`component::dropdown`, on
iced's `pick_list`, with its styles in `theme` and in the contrast test), a picture to choose
(`component::picture_choice`, `theme::picture_ring`), and the icons `Bluetooth`, `Touchpad`,
`Grid` and `Sidebar`. `appearance-config` gains `to_text` and `TimeOfDay::minutes`,
`desktop-config` a writer for `pointer.conf`.

## Tests

`cargo test -p control-room` runs everything in temporary folders, never in the user's
configuration:

- every setting changed, written, then read back by the libraries of the programs, and found in
  the words each program reads;
- an unknown key, a wrong line and the comments stay; a file that cannot be read, or is not
  text, is never written and its settings are disabled; a 0600 file stays 0600 and a dangling
  link stays a link; an application pinned in the dock while Control Room is open stays pinned;
- the dock file keeps what Control Room does not show; a slider writes only once it rests; the
  two hours of the automatic theme never meet;
- the search, without case nor accents, its order and its marks; a setting opened from the
  search opens its page and lights it;
- the sidebar's sections and their order; in both languages, every title shown, one entry per
  page, focused down the sidebar in the order shown, each opening its page; the sidebar scrolls
  in the default window (`the_sidebar_shows_its_sections_and_tab_follows_them`, lot D-26t);
- a click in the sidebar opens a page; in a narrow window the sidebar is folded, its button
  unfolds it, choosing a page folds it;
- sound through a fake `pactl` that logs what it is asked: devices read without the monitors,
  default and volume set, one change at a time and in order; without `pactl`, the page says so;
- default applications written to a temporary `mimeapps.list` and `xdg-terminals.list`, then
  read back by `mime-apps`;
- the lock delay written and read back;
- the dock page: Sherlock and the stack's choices written in `dock.conf` with the keys of the
  stack's menu and read back by `dock-config`; its choices disabled while it is out of the dock;

- the energy page on a folder laid out as sysfs: the battery, its health and cycles, the
  backlight; the brightness sent one step at a time; only the profiles the machine has offered;
  the screens' delay written in `power.conf` and read back by `desktop-config`;

- « À propos » on a machine laid out as `/etc`, `/proc` and `/sys`: the version and its name,
  the model, the processor, the memory, the cards named by `pci.ids`, the kernel; the release
  notes opened with the default browser;
- the updates page with fake `systemctl` and `pkexec` that log what they are asked: the state
  read, the head's sentence and buttons for each result, « Installer maintenant » started once
  and shown until the state ends, « Redémarrer », a refusal of polkit said; a restart asked from
  another boot left out; a run under way shown at its step, without buttons; what is coming,
  by kind, the security fixes first; the history read from a pacman log; fake
  `sherlockos-hardware-packages`, `fwupdmgr` and `flatpak`: the drivers listed and installed
  through `pkexec`, the firmware installed only at the second press; a setting through
  `pkexec`, one at a time, a refusal under its row;
- « Utilisateurs » against a fake AccountsService and a fake file chooser portal on a private
  bus (`scenarios/users.rs`, its own `dbus-daemon`), with fake `openssl` and `passwd`: the
  accounts listed without the system ones, the full name, another's password (hashed, given on
  `openssl`'s input only), a new account (its username suggested, a taken one said), a removal
  with the folder, never the user's own nor the last administrator; a picture chosen, square
  and 256 pixels, its scratch file removed; the own password through `passwd` (a wrong current
  password, a short new one, then done); polkit's refusal said; every call with the flag that
  lets polkit ask; AccountsService absent; an account's type (lot D-26u): another made an
  administrator at once, the user made standard once asked (cancelled, then confirmed), never
  the last administrator, the user or another, a refusal of polkit said;
- the keyboard page: layout, delay and rate written, read back after the application is opened
  again (a restart), a hand-written layout kept, « Celle du système » emptying the key, the
  field to try bounded; the right click offers « Appuyer à deux doigts » first and the corner;
- captures of every page, dark and light, at 1920 by 1032 (a window maximized on a 1080p
  screen, under the bar) and 520 by 760, in `target/tmp/control-room-*.png`.

**Accessibility (lot D-26p).** « Réduire les animations », « Réduire la transparence » and
« Augmenter le contraste » (switches), and « Effets visuels » (« Complets », « Réduits », « Aucun »), in the
appearance file (`ReduceMotion`, `ReduceTransparency`, `IncreaseContrast`, `Effects`: see
`docs/appearance.md`). Every program that follows that file applies them to itself, live (on
a slow machine, the compositor sets « Réduits » by itself at the first session, unless one was
chosen: lot D-26q, "Light mode" in `docs/compositor.md`):

- reduce motion: `sherlock_ui::motion::set_reduced` (what only decorates jumps to its end), and
  in the compositor no opening or closing animation and no minimize effect;
- reduce transparency: every glass of the palette opaque, laid over the desktop color (the
  compositor has no blur to replace: the veil is the glass itself);
- increase contrast: the opaque glass, borders and dividers two and a half times as present,
  the secondary texts as the primary ones (`Palette::contrasted`);
- reduced effects, the light mode of the J3 plan: a shrink and fade instead of the genie,
  Sherlock as his still picture on the lock screen, Mission Control's thumbnails without their
  live windows; no effects: none of these animations at all.

## Captures

The accessibility page, wide in both themes and narrow:

![Accessibility, dark](control-room/accessibility-wide-dark.png)
![Accessibility, light](control-room/accessibility-wide-light.png)
![Accessibility, narrow, light](control-room/accessibility-narrow-light.png)

The appearance page, dark and light, in a wide window:

![Appearance, dark](control-room/appearance-wide-dark.png)
![Appearance, light](control-room/appearance-wide-light.png)

The touchpad page, dark and light:

![Touchpad, dark](control-room/touchpad-wide-dark.png)
![Touchpad, light](control-room/touchpad-wide-light.png)
![Keyboard, dark](control-room/keyboard-wide-dark.png)

Narrow window: one column, the sidebar folded, then unfolded over the page during a search:

![Appearance, narrow](control-room/appearance-narrow-dark.png)
![Touchpad, narrow, light](control-room/touchpad-narrow-light.png)
![Keyboard, narrow, light](control-room/keyboard-narrow-light.png)
![Sidebar unfolded](control-room/sidebar-narrow.png)

Sound, lock and default applications:

![Sound](control-room/sound-wide-dark.png)
![Lock, light](control-room/lock-wide-light.png)
![Default applications](control-room/default-apps-wide-dark.png)
![Default applications, narrow, light](control-room/default-apps-narrow-light.png)

Bluetooth (D-26o), a headset connected, a mouse paired, a speaker found; the question of a
pairing; and the narrow window, light:

![Bluetooth](control-room/bluetooth-wide-dark.png)
![Bluetooth, pairing](control-room/bluetooth-pairing-wide-dark.png)
![Bluetooth, narrow, light](control-room/bluetooth-narrow-light.png)

Search: the part of each name that matched, in green:

![Search](control-room/search.png)

## Gaps with the board

- The board's navigation entries are 34 high; `nav_item` keeps the 32 of Evidence.
- iced 0.14 has no elastic scrolling: a page stops dead at its ends.
- The dropdown menu is iced's `pick_list`: its list opens inside the window, not as a popup
  that can leave it (E-02).
- The board has no page of these settings: their layout follows its rules.
