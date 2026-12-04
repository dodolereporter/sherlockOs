# Games: Steam behind our interface

The game mode (ADR 0062) shows Steam's library in our own interface, with Steam's client running
without a window behind it. The `games` crate (`desktop/games`) is the part that reads and
changes Steam's files; the interface itself is lot J-24.

## What is read

| File | What it gives |
| --- | --- |
| `~/.local/share/Steam`, `~/.steam/steam`, the Flatpak's `~/.var/app/com.valvesoftware.Steam/.local/share/Steam` | The client, native first |
| `steamapps/libraryfolders.vdf` | The libraries (16 at most), their labels; each library's free space from `statvfs` |
| `steamapps/appmanifest_<appid>.acf` | An installed game: its folder, `StateFlags`, size, the bytes of its download |
| `config/loginusers.vdf` | The account signed in last, and whether it signs in by itself |
| `userdata/<account>/config/localconfig.vdf`, `userdata/<account>/7/remote/sharedconfig.vdf`, `appcache/librarycache` | The apps the account has a trace of: its games not installed |
| `appcache/appinfo.vdf` | Binary KeyValues, versions 27 to 29: the name, type, install folder and size of those apps, decoded only for them |
| `appcache/librarycache` | The covers (`library_600x900`), heroes, headers and logos, in the flat layout (`<appid>_library_600x900.jpg`) and the newer folders (`<appid>/…`, `<appid>/<checksum>/…`) |
| `~/.steam/registry.vdf` | `RunningAppID`: the game running now |
| `steamapps/common/Proton*`, `compatibilitytools.d/*/compatibilitytool.vdf` | The Proton versions: Valve's (`proton_experimental`, `proton_9`…) and the others (GE-Proton) |
| `config/config.vdf` | `CompatToolMapping`: the version chosen per game, `0` for the default |

Every text file is read within 32 MiB, KeyValues within 32 levels and 200 000 entries; an app of
`appinfo.vdf` beyond 64 MiB stops the reading. A manifest whose `installdir` is a path is left out.

A game's state comes from its `StateFlags`: installed, downloading, paused, waiting (a manifest
written, an update not started), verifying, uninstalling, damaged (files missing or corrupt).
The progress is `BytesDownloaded` and `BytesStaged` against `BytesToDownload` and `BytesToStage`.

The size of a game not installed is the sum of its public depots in `appinfo.vdf`: those for
Linux when it has some, for Windows otherwise, in English or for every language, without the
depots of a DLC. It is shown as « environ ».

## What is changed

Always with the client stopped (`steam -shutdown`, then waiting for `~/.steam/steam.pid` to
name no process), and the client started again after (`steam -silent -cef-disable-gpu`, with the
dedicated card's variables so that its games get them):

- **install**: a manifest written in the chosen library, `StateFlags` 1026 (update required,
  update started), the game's `installdir`; the client downloads it once started again. Not a
  contract of Valve's: ADR 0062 says what happens if a client ignores it;
- **remove**: the game's folder, its partial download and its manifest; its prefix and shader
  cache stay;
- **move**: a rename on the same file system, a copy then the removal otherwise, the manifest
  last;
- **Proton**: `CompatToolMapping/<appid>` written as the client writes it (`name`, `config`,
  `priority` 250), or removed for Steam's default;
- **repair**: `compatdata/<appid>` renamed `<appid>.sherlockos-<date>`, never removed here.

Every file is written to a temporary file then renamed over the old one.

## The prefix's Documents

Before a game starts, `compatdata/<appid>/pfx/drive_c/users/steamuser/Documents` becomes a link
to the user's documents folder (`XDG_DOCUMENTS_DIR`). What the prefix held moves first: a folder
merges into the one of the same name, a file identical to the user's goes, a different one is kept
beside it as `<name> (<appid>).<ext>`. The folder is replaced by the link only once empty. Les
Sims 4 then keeps its saves and mods in `~/Documents/Electronic Arts/Les Sims 4`.

## The sources of games (lot J-26)

The Games interface and Sherlock's games server never read a launcher's files themselves: they
talk to the `Source` trait of `games::source`, one implementation per launcher, each in its own
module. `source::discover` returns the sources installed for the session when it is called, so
a launcher installed later shows at the next reading.

| Source | Module | Ids | What it can do |
| --- | --- | --- | --- |
| Steam | `source/steam.rs` | `steam:<appid>` | Everything below: the account's games, install, remove, move, verify, pause, Proton per game, repair a prefix, launch, Proton's log |
| Lutris | `source/lutris.rs` | `lutris:<slug>` | Its installed games (`lutris --list-games --installed --json`), launch |
| Heroic | `source/heroic.rs` | `heroic:legendary:<appName>`, `heroic:gog:<appName>` | Its installed games (Epic through Legendary, GOG), play time, launch |

A game's `Id` starts with its source's key, as ADR 0044 named them; `Id::parse` asks the source
whether the rest is one of its names (`steam`: 1 to 10 digits; `lutris`: `[a-z0-9-]`, not
starting with `-`; `heroic`: `legendary` or `gog`, then `[A-Za-z0-9_-]`), so that no id reaches a
launcher as an option, a path or another kind of URL.

`Capabilities` says what a source does; the interface offers only those actions for a game, and
every other method answers `Error::Unsupported`. `Source::launch` returns the program and its
arguments (`steam://rungameid/…`, `lutris:rungame/…`, `heroic://launch?…`, through
`flatpak run` for a Flatpak): the caller spawns it with the environment it chooses (the games
server empties it and adds the compositor's activation token).

### Adding a source of games

1. A module `desktop/games/src/source/<name>.rs` with its key (`pub const KEY`), a `valid`
   function for the names after the key (short, no `/`, no leading `-`, no `&` or `?`), and a
   type that implements `Source`: `games`, `launch` and `capabilities` at least.
2. Its `find(places)`, which returns it only when its files or its program are there (native,
   then Flatpak through `Places::flatpak`), and a line in `discover` and in `Id::parse`.
3. Its files read within bounds (a size, a count), never through a link where the user's
   folders are concerned; what it prints or writes is data, never a command.
4. Tests on a temporary home: its listing, its ids, the hostile names it leaves out.

Planned next, each as a module: Heroic's installs and removals (`legendary` and `gogdl`), Prism
Launcher (Minecraft) from its instances, Battle.net and Star Citizen through Lutris, and a game
added by hand (a program and a picture chosen by the user).

## « Rendre compatible » (lot J-30)

When a game fails, `games::compat` says why and what to try; the Games interface and Sherlock's
games server call the same functions: `diagnose(source, id, places)` returns a `Diagnosis`
(`causes`, `steps`, `verdict`), and `apply(source, id, &fix, places)` makes one of its steps,
only after the user's consent. `facts` gathers what is read and `judge` decides from it alone,
so that a `Facts` written by hand tests every case.

What is read: the end of Proton's log (`Source::log`, 4000 lines), the tools installed and the
one chosen (`Source::tools`, `Source::chosen_tool`), and for a Steam game: whether
`compatdata/<appid>/pfx` exists and its Documents is a link, the manifests of Steam's runtimes of
Easy Anti-Cheat (appid 1826330) and BattlEye (1161040), the anti-cheat files in the game's folder
(20 000 entries, 4 levels, links not followed), the size of `steamapps/shadercache/<appid>`, the
launch options of the account's `localconfig.vdf`; two cards with one NVIDIA's in `/sys/class/drm`;
`protontricks`, native or Flatpak.

| Cause (`Kind::key`) | Seen as | Fixes offered |
| --- | --- | --- |
| `no-log` | no `~/steam-<appid>.log` | `options:log` (`PROTON_LOG=1`) |
| `vc-runtime`, `dotnet`, `d3dcompiler` | `MSVCP140`, `VCRUNTIME140`, `mscoree`, `d3dcompiler_47` beside an error (not a `+loaddll` line) | `redist:vcrun2022`, `redist:dotnet48`, `redist:d3dcompiler_47` by protontricks, or how to get it |
| `dxvk`, `vkd3d` | `DXVK: No adapters`, `vkd3d … failed`, `VK_ERROR_` | `options:wined3d`, another Proton (`tool:<name>`), `options:dx11` |
| `vulkan-loader` | `libvulkan.so.1` not loaded | none: outside the game (verdict `outside`) |
| `wrong-gpu` | an AMD, Intel or llvmpipe device and no NVIDIA, with two cards | `options:offload` (the PRIME variables) |
| `anticheat-runtime` | `EasyAntiCheat*` or BattlEye files, the runtime not installed | `runtime:eac`, `runtime:battleye` (`steam://install/<appid>`) |
| `anticheat-blocked` | a kernel anti-cheat (`vgk.sys`, `mhyprot*`, XIGNCODE, nProtect GameGuard), or EAC/BattlEye saying « not supported » with its runtime installed | none, verdict `blocked` |
| `broken-prefix` | `could not load kernel32.dll`, `wineserver: failed` | `prefix` (destructive), another Proton |
| `documents-link` | the prefix's Documents is not a link | `documents` |
| `shader-cache` | a cache over 8 GiB (a heuristic), or a cache read as corrupt | `shader-cache` |
| `crash` | `Unhandled exception`, `err:seh` | another Proton, `options:no-sync` |

The rules:

- **An anti-cheat is never bypassed.** A kernel anti-cheat, or Easy Anti-Cheat and BattlEye that
  refuse Linux with their runtime installed, make the verdict `blocked` and the diagnosis offers no
  step at all. Steam's runtimes are offered because a developer enables them for their game.
  Nothing here disables, patches or spoofs an anti-cheat.
- **Every change can be undone or is said not to be** (`Fix::reversible`). Launch options are
  written in `localconfig.vdf` with the client stopped, the game's own kept: the first preset
  saves them to `~/.local/share/sherlockos/games/launch-options/<appid>`, and `options:restore`
  puts them back. A shader cache and a prefix are renamed `<name>.sherlockos-<seconds>`, never
  removed. Protontricks' components and the Documents' link are not undone.
- **Levels**: `prefix` is destructive (the game loses its saves until it is put back); the
  protontricks hint is a read; every other fix is an action.
- **Public reports** (ProtonDB-style) are not fetched: no network in this module. The hook is
  `Facts::reports`: a reader of reports adds its causes there before `judge`; they get the same
  fixes and can neither add nor lift a block.

The texts of each cause, fix and verdict are in `sherlock_ui::games_compat`
(`locales/<lang>/games-compat.ftl`), by the keys above.

## Integrate, never restrict (ADR 0062, amended by lot J-32)

The game mode leads to the games; it never stands in front of them.

- **The launchers as they are**: a « Lanceurs » shelf on the home opens a launcher (Modrinth App,
  Prism Launcher, Heroic, Lutris, RSI Launcher, Steam's own interface) full screen inside our
  frame; the Quick Access menu stays reachable and the left stick drives a virtual pointer.
- **A shortcut, not a gate**: the library reads what the launchers create (a Modrinth App profile
  is an entry with its cover). Each game has « Jouer », direct with the launcher hidden, and
  « Ouvrir dans <lanceur> »; each source a setting « Lancer via le lanceur ».
- **Never their data**: profiles, mods and accounts are the launcher's. The only files of Steam
  we change are those of « What is changed » above.
- **The desktop** shows the games and the launchers only with « Afficher les jeux et lanceurs
  sur le Bureau », off by default.
- **Hidden windows** only for a direct « Jouer »; a launcher opened by the user always shows.
- **Look**: one artwork for every source (SteamGridDB when the source has none), a badge of the
  source on each cover, our launch screen (blurred art, logo, the state read from the launcher's
  logs), and what a launcher asks of the user as a card in our frame with our hints.

| Part | When |
| --- | --- |
| « Lanceurs » shelf, « Ouvrir dans Steam », hidden windows only for « Jouer », the desktop setting, for Steam | Beta 3, where it costs little |
| The other sources' entries (Modrinth App, Prism, Heroic, Lutris, RSI), SteamGridDB, the launch screen, the virtual pointer | Beta 4 |

## Tests

`cargo test -p games`: the ids of every source and the hostile ones refused, Lutris' listing
after its log, Heroic's Epic and GOG games, Steam as a source (its games, a download's progress,
Proton's log, its launch); KeyValues read and written back, `appinfo.vdf` of versions 27, 28 and 29,
a whole Steam folder made in a temporary home (two libraries, a game installed, one downloading,
an owned game, tools, covers in both layouts, an account), the manifest written for an install,
the moves, removals and repairs, the Documents' merge with every conflict; « Rendre compatible »
on fake logs (each cause, the kernel anti-cheats that block every fix, Easy Anti-Cheat refused
with its runtime, the launch options joined, saved and restored, a shader cache put aside). Nothing here was run
against the reference laptop's Steam yet (unreachable while the lot was written).

## The interface (lot J-24)

`sherlockos-games` (crate `desktop/games-app`) is the Games interface. The game mode's session
starts it with `--session` (lot J-23); started from a terminal it is an ordinary window. It
follows the « Mode jeu » board (`docs/design/planches/Jeu.dc.html`); sizes, colors and texts are
in `sherlock_ui::games` and `locales/*/games.ftl`.

- **Header**: « Bureau » (in the session: `sherlockos-mode desktop`; otherwise the window
  closes), the tabs « Bibliothèque », « Récents », « Favoris » and « Téléchargements » (with the
  number under way), « Mode jeu actif » and the time. The board's « Manettes » comes with the
  controller lot (J-28).
- **Home** (« Bibliothèque »): « Reprendre », the last game played that is installed, over its
  hero picture, with « Jouer » and « Options » and the chips « Proton » or « Natif », « Carte
  NVIDIA » (the dedicated card's maker) and « Manette prête »; « Pendant que tu joues » with the
  notifications, the containers paused while a game runs, the two cards (the dedicated one, on
  which the games run, in cream) and Sherlock's word; then the grid of covers, six per line, its
  first line under the hero and the next one peeking, with the state beside each name
  (« Proton » or « Natif », the percentage of a download, with its bar on the cover,
  « En attente », « Pas installé »…).
- **« Récents », « Favoris »**: their grid. « Favoris » is ours
  (`$XDG_CONFIG_HOME/sherlockos/games-favorites`, one id per line): a game of any source can be
  one, from « Ajouter aux favoris » on its page.
- **A game's page**: its sharp picture across the top, melting into the page, its logo (its
  title without one), its chips, its figures (« Temps de jeu », « Dernière partie », « Taille »,
  « Compatibilité » for a Proton game), its state, the progress of its download with the speed and the time left
  (the bytes of its manifest read every second, the speed smoothed), and its actions: « Jouer »,
  « Installer », « Mettre en pause » or « Reprendre », « Annuler », « Vérifier les fichiers »,
  « Déplacer », the Proton version, « Réparer », « Désinstaller ». Removing and repairing ask
  first.
- **Install**: a sheet lists the libraries with their free space against the game's estimated
  size; a library without room cannot be chosen. One download at a time: the next install waits
  in the interface's queue and starts when Steam downloads nothing.
- **Pause**: stops Steam's client, which pauses every download (said under the progress);
  « Reprendre » starts it again.
- **Starting a game**: the prefix's Documents are linked first (`documents`), then
  `steam://rungameid/<appid>`. While Steam's `RunningAppID` names a game, the power profile is
  performance (`powerprofilesctl`) and the running containers are paused (`docker pause`); both
  go back as found when it ends (lot J-25, `surroundings.rs`). The session runs no notification
  daemon: nothing pops up.
- **Steam's client** starts with the interface in the session, silent, with the dedicated card's
  variables (`offload.rs`, from `/sys/class/drm`) and the environment the interface was started
  with (`gpu::for_child`, ADR 0018). Without an account signed in, a screen asks to sign in once:
  it creates `$XDG_RUNTIME_DIR/sherlockos-steam-signin`, which lets the compositor show Steam's
  sign-in window (lot J-23), and removes it once `loginusers.vdf` names an account that signs in
  by itself. Without Steam installed, a screen says to add the Game module.

**Controller.** The event devices udev marks `ID_INPUT_JOYSTICK` are read directly
(`pad.rs`, found again every 2 s): the cross and the left stick move the focus (the stick with a
band so that it moves once per push), the bottom button chooses, the right one goes back, the
left and top ones open the game's page, Start too, the shoulders change tab, the guide button
opens the Quick Access menu (lot J-29). The arrows, Enter, Escape and Page Up/Down do the same on a keyboard.
A keyboard arrow within 150 ms of the same move of a controller is Steam's copy of it (its
desktop configuration) and is left out. Every part reachable has a ring of the accent when
focused (`focus.rs`: rows of parts, up and down keep the column).

**Controllers by their maker** (lot J-28): each controller is told by its vendor (`id/vendor`
of its event device) and its name: Sony's are PlayStation, Nintendo's and 8BitDo's Nintendo,
Microsoft's, Logitech's, PowerA's, PDP's and Valve's Xbox, an unknown one Xbox. The hints at the
bottom draw the marks of the controller used last: A B X Y and LB RB on Xbox, ✕ ◯ □ △ (drawn,
not a font's) and L1 R1 on PlayStation, Nintendo's swapped letters (B at the bottom, A on the
right) and L R. The buttons are read by their place, as the Linux gamepad specification names
them: the bottom one always chooses.

- **« Manettes »**: the controllers plugged in or paired, their maker, their charge when the
  driver gives it (`power_supply/*/capacity` of the HID device), and « Tester la vibration »
  when they can vibrate (`EV_FF` in their capabilities).
- **Vibration**: a rumble effect uploaded (`EVIOCSFF`) and played (an `EV_FF` event) on the
  event device, opened writable when the session may; a short one when a held action is done.
- **Held to confirm**: « Désinstaller » and « Réparer » are confirmed by holding the bottom
  button 1.2 s (or Enter, or the pointer): the frame fills as it is held, letting go before
  does nothing.
- **On-screen keyboard** (`osk.rs`): « Rechercher » in the header opens it over the page: AZERTY
  as the system's default, digits, French accents on their own keys, capitals, space, erase.
  The bottom button types, X or Y erase, Start validates, B closes it keeping the text; a
  physical keyboard types into it too. The search filters « Bibliothèque » as it is typed,
  without case nor accents; the Quick Access menu's Wi-Fi password will use it.

## Look and movement (lot J-27)

The interface talks to the sources of games only (`games::source`): Steam's client is configured
through `Source::configure` (the dedicated card's variables), a game's Proton or native state and
its Documents' link come from `Source::details`, read with the library.

- **Behind everything**, the focused game's hero picture, small (320 pixels wide) and blurred,
  under a scrim of the page's own color that darkens downwards; it crosses to the next game's in
  420 ms when the focus moves, and slides 6 pixels per column of the focus (parallax, 500 ms).
- **The focused cover** grows to 107 % in 150 ms over its neighbours, with a ring of the accent
  over its picture and a green glow under it. A new screen comes in from 18 pixels lower under a
  veil that fades in 260 ms. Every movement is an eased tween read at the frame's time; frames
  are asked for only while something moves.
- **Scrolling**: the grid is a scrollable without bars that the focus moves (a 220 ms slide,
  `iced::widget::operation::scroll_to`), so that its lines are laid out whole and clipped; the hero
  leaves room once the focus is below the grid's first line.
- **Loading**: until the library is read once, placeholders of the hero, the panel and a line of
  covers breathe between two opacities.
- **Pictures** are cropped to the box they fill, with their corners rounded, by the interface
  itself (`picture.rs`): the renderers neither crop nor round a picture.
- **Size**: the board's sizes, scaled with the screen (at 1920 by 1080, 1.2: read from a sofa),
  never below 1 nor above 2. Texts of 14 to 16 pixels, titles of 20 to 44.

**Captures** (`src/captures.rs`, fictional games drawn as discs on a color, no game's real art):
`games-home-dark`, `games-home-light`, `games-grid-dark`, `games-grid-light`, `games-page-dark`,
`games-page-light`, `games-recent-dark`, `games-downloads-dark`, `games-page-to-install-dark`,
`games-uninstall-dark`, `games-home-1280x720`, `games-loading-1280x720`, and since J-28
`games-keyboard-dark`, `games-search-dark`, `games-controllers-playstation`,
`games-controllers-nintendo`, `games-uninstall-held`, written to
`target/tmp/`. The first six are visual references (`desktop/visual-check/references`).

## The Quick Access menu (lot J-29)

Over a game, the guide button of a controller (Xbox, PS, Home) or Super + G opens the Quick
Access menu: the compositor starts `sherlockos-games --quick-access`, which hands the toggle to
the running interface through its single-instance service (`launcher::service`, socket
`sherlockos-games` in `$XDG_RUNTIME_DIR`); the controllers are read by the interface itself, the
game holding the keyboard or not. The menu is a surface of the overlay layer covering the screen,
in front of a game in full screen (the compositor composes the frame while it is open), the game
dimmed behind it and the menu on the right; it takes the keyboard while it is open only, and
closing it gives the game its focus back. B, the guide button or Super + G close it.

| Part | What it does | Through |
| --- | --- | --- |
| « Son » | The default output's volume, by 5 %; A mutes | `pactl` or `wpctl` (`system-services`) |
| « Luminosité » | The screen's brightness, by 5 %, never below 5 % | logind |
| « Wi-Fi » | On, off; A lists the networks around, a secured one asks its password on the on-screen keyboard | NetworkManager |
| « Bluetooth » | On, off | BlueZ |
| « Limite d'images » | None, 30, 40, 60, 90, 120 frames per second, at once in the game running | MangoHud |
| « Énergie » | « Économie », « Équilibré », « Performance » | power-profiles-daemon |
| « Capture » | The menu closes, then a screenshot of the screen, as Print Screen | the compositor |
| « Discord » | Opens Discord over the game; absent, installs its Flatpak from Flathub first | `flatpak` |
| « Terminal » | Opens SherlockOS's terminal when it is there (`sherlockos-terminal`), the session's otherwise, over the game | — |
| « Revenir au bureau » | `sherlockos-mode desktop` | the session |
| « Quitter le jeu » | Held 1.2 s: Steam's `reaper` of the game (`SteamLaunch AppId=<appid>`) is told to end, as Steam's « Arrêter » | `Source::stop` |

The battery and the time are in its header; « Notifications coupées pendant le jeu » at its
bottom (the game mode runs no notification daemon).

- **Frame limit**: the gaming module brings MangoHud (`mangohud`, `lib32-mangohud`). Steam's
  client starts with `MANGOHUD=1` and `MANGOHUD_CONFIGFILE=$XDG_RUNTIME_DIR/sherlockos-mangohud.conf`
  (`no_display`, `fps_limit=…`), which its games inherit: MangoHud's overlay stays hidden, and it
  reads the file again when the menu changes it. Without MangoHud, the row says to add it.
- **Discord**: never bundled. Its Flatpak (`com.discordapp.Discord`, user installation from
  Flathub) or the distribution's `discord`. Its window opens over the game like any other and
  stays open behind it, the voice chat with it. For the games' « Rich Presence », the Flatpak's
  sockets (`$XDG_RUNTIME_DIR/app/com.discordapp.Discord/discord-ipc-N`) are linked at the top of
  the runtime folder, where the games look for them; Steam's container for Linux games shares
  that folder.
- **Screenshot**: the menu writes `$XDG_RUNTIME_DIR/sherlockos-screenshot-request` 350 ms after
  closing; the compositor of the game mode takes it within half a second and removes the file.

**Not verified on a machine** (the reference laptop was not used): Steam's client also opens
its own overlay on the guide button when Steam Input handles the controller; MangoHud reading
its file again under Proton; the Rich Presence of a Proton game through the link; Discord's
window over a game in full screen and the focus coming back to the game when it closes.

## Sherlock and « Prêt à jouer » in the Games interface (lot J-31)

- **« Y Appeler Sherlock »**, the board's hint: the top face button (Y on Xbox, △ on PlayStation,
  X on Nintendo; `pad::key_of` follows each driver's naming) on a game, or « Demander à Sherlock »
  on its page, opens Sherlock's sheet over the page. His steps come one after the other (« Je
  lis le journal Proton », « Je regarde la version de Proton », « Je cherche un anti-triche »,
  « Je vérifie le préfixe et les Documents ») while `games::compat::diagnose` runs off the
  interface thread (lot J-30), then what he found (each cause with its first line of log as
  data), his verdict, and the fixes to choose. Nothing changes before the user chooses one;
  remaking the prefix is held. An anti-cheat that refuses Linux leaves no fix at all.
- **« Prêt à jouer »**: « Jouer » first checks the game's disk (less than 2 GB free: its saves
  could fail), the dedicated card's driver (a card the games should run on, without its driver),
  and files to verify. Nothing found: the game starts at once. Otherwise a sheet « Avant de
  jouer » says what it found, with « Jouer quand même ».
- The Quick Access menu's word becomes « Si le jeu plante, reviens dans Jeux et appuie sur Y : je
  lis son journal. »

Captures: `games-sherlock-looking`, `games-sherlock-fixes`.

## The launchers as they are, for Steam (lot J-33)

The first part of « Integrate, never restrict » (ADR 0062, amended by lot J-32):

- **« Lanceurs »**, after the grid of « Bibliothèque »: one tile per source whose launcher opens
  its own interface (`Source::launcher`): Steam (`steam://open/games`), Heroic and Lutris (their
  program, native or Flatpak). Opening one shows the real launcher, its windows over our frame.
- **« Ouvrir dans Steam »** on a Steam game's page (`Source::open_in_launcher`,
  `steam://nav/games/details/<appid>`).
- **Steam's windows** are hidden only for a direct « Jouer » now: opening Steam from the
  interface creates `$XDG_RUNTIME_DIR/sherlockos-steam-shown`, which lets the compositor map
  Steam's windows (as the sign-in mark does); the next « Jouer » and the next start of the
  interface remove it.
- Left for beta 4: the other sources' entries, the desktop setting « Afficher les jeux et
  lanceurs sur le Bureau », the virtual pointer on the stick, the launch screen.

## The first start: the onboarding (lot J-34)

At the first start of the game mode's session (`--session`), the Games interface shows its
onboarding before the library, driven by the controller like the rest. Every step has
« Plus tard »; « Plus tard » on the welcome skips the whole of it. It shows by itself only once:
leaving it, done or skipped, writes `done=1` to `$XDG_STATE_HOME/sherlockos/games-onboarding`
(`~/.local/state` by default), with the library chosen (`library=<path>`). The person icon of
the header, « Comptes et services », opens it again from « Tes comptes »; B there goes back to
the library.

| Step | What it shows |
| --- | --- |
| Welcome | Sherlock's tile and his sentence, « Commencer », « Plus tard » |
| « Tes comptes » | A card per service: its name (no maker's logo, our generic icons), its state, its action. Steam and Discord now; Epic Games, GOG, Battle.net, EA app, Ubisoft Connect and Minecraft listed under « Bientôt », without a button (their sources come with beta 4) |
| « Ta manette » | The controller seen last, its charge, « Tester la vibration », and its buttons in its own marks, lit once tried: a button's first press there only lights it (B tried does not leave the step) |
| « Où installer tes jeux » | Steam's libraries with their free space; « Continuer » keeps the one chosen, which the install sheet then focuses first |
| « Prêt » | Steam signed in, a controller, the card the games run on (or the dedicated card without its driver), the free space where they install; « Aller à la bibliothèque » |

**Signing in never goes through us.** No field of ours asks for an identifier or a password:
« Se connecter » opens the service's own window, and our interface draws only the frame around
it, over the desktop's discs: « Connexion à Steam — une seule fois », what to do (the QR code of
the service's phone app, or its own sign-in), the place the compositor centers the window on,
that SherlockOS does not see the password, and B to cancel.

| Service | State read | « Se connecter » |
| --- | --- | --- |
| Steam | `config/loginusers.vdf`: the last account (`MostRecent`) that signs in by itself is « Connecté »; the folder or the program `steam` alone is « Non connecté »; neither is « Pas installé » | Creates `$XDG_RUNTIME_DIR/sherlockos-steam-signin` (the compositor then maps Steam's windows, lot J-23), and `Source::sign_in(true)`: Steam's client stopped if it runs without an account (its sign-in window was hidden when it mapped) and started again, silent, so that only its sign-in window shows. Never started before: `steam -silent`, its first start making its folder. The interface reads the services every second; once signed in, the mark goes, the frame fades out, the card glows and says « Connecté », and the library is read (the sources found again when Steam had no folder). Cancelled: `Source::sign_in(false)` stops the client without an account, its window with it. « Installer »: Control Room's Modules page (the Gaming module brings Steam) |
| Discord | Installed (`quick::discord`), « Ouvert » when one of its sockets (`discord-ipc-N`, native or the Flatpak's) is there. Whether an account is signed in is never read: Discord keeps it with a token | Opens Discord (its window is an ordinary one, over our frame); « Terminé » or B end the frame. « Installer »: its Flatpak from Flathub (`--user`), then opened |

The window chosen for Steam is its desktop sign-in dialog, not Big Picture's (`-gamepadui`):
both show the QR code of the Steam app, but Big Picture takes the whole screen and would hide our
frame. With the controller, the QR code needs no input; Steam Input's desktop configuration moves
the pointer for the other way.

The header makes room for its icon: narrower than 1400 pixels at its scale (1280 by 720), it
leaves the « Mode jeu actif » pill out; focused, its hint says « Comptes et services ».

Without any source of games but with the program `steam`, the interface shows the sign-in screen
(not « Steam n'est pas installé »), whose button opens the same frame.

**Captures** (`captures_of_the_onboarding`): `games-onboarding-<screen>-<theme>-<size>`, the
screens `welcome`, `accounts`, `connect-steam`, `accounts-connected`, `connect-discord`,
`controller`, `library`, `ready`, in `dark` and `light`, at `1080p` (laid out at 1600 by 900, the
interface's scale of 1.2) and `720p`. The references are those of the welcome, « Tes comptes »,
« Ta manette » and « Prêt ».

**Tests**: the steps' state machine (`onboarding.rs`: forward, back, « Plus tard », opened
again, the buttons tried), the state file, Steam read from a fake home (no folder, the program
alone, an account that asks each time, one that signs in by itself), Discord from a fake home and
runtime folder (absent, Flatpak alone, installed, its socket); in the interface, a whole
onboarding with Steam's frame cancelled, then signed in under it, Discord's « Terminé », and the
header's entry.

**Not verified on a machine** (the reference laptop was off): Steam's desktop sign-in window
under the game mode's compositor (its size, its place over our frame, the QR code in it), the
client stopped and started again for it, Steam Input's pointer in it, Discord's window over our
frame and its socket as the sign of it open.
