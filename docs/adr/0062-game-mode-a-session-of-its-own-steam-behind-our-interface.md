# ADR 0062: The game mode, a session of its own; Steam behind our interface

- Status: accepted (2026-12-02)
- Date: 2026-12-02
- Lots: J-20 to J-25 (milestones J7 and J8)

## Context

The plan's J7 wants three Proton games started on the NVIDIA card, J8 a path from the start of
the machine to a game with a controller only. ADR 0007 keeps the full screen in our compositor,
ADR 0008 keeps Steam's client running in the background without a window, ADR 0044 reads the
launchers' files for Sherlock. The login screen already draws « Bureau » and « Mode jeu », the
second grayed (`docs/greeter.md`).

What the author asked for, and validated on 2026-12-02:

- the desktop and the games are two environments: on the desktop, Steam, Heroic, Lutris and the
  games are not seen (dock, Applications view, launcher), one « Mode jeu » entry leads to them;
- the game mode is a session of its own, our full-screen Games interface only, driven by a
  controller, without desktop applications, with a way back to the desktop;
- Steam never shows a window: our interface shows the library, installs, removes, moves,
  verifies and starts the games;
- every game runs on the dedicated card, with the performance power profile, the notifications
  muted and the containers paused;
- Proton is chosen per game, a broken prefix is repaired, and the Windows « Documents » folder of
  every prefix is the user's own `~/Documents` (the saves and mods of Les Sims 4 in
  `~/Documents/Electronic Arts/Les Sims 4`).

Steam has no public interface for installing a game: `steam://install/<appid>` and
`steam://uninstall/<appid>` open the client's own dialogs (ADR 0044), and no URL pauses or
resumes a download. The client's web interface exposes everything (`SteamClient.Downloads`,
`SteamClient.Installs`) to a page that reaches it through Chromium's remote debugging port, as
Decky Loader does, but that port lets any program of the user drive the Steam account.

## Decision

**Two environments, one way between them.**

- The desktop hides the launchers and their games: an entry whose categories hold `Game` or a
  `*Game` category, the launchers by id (`steam`, `com.valvesoftware.Steam`, `lutris`,
  `net.lutris.Lutris`, `heroic`, `com.heroicgameslauncher.hgl`), and an entry that starts a
  launcher's URL (`steam://rungameid/`, `lutris:rungame/`, `heroic://launch`). The dock, the
  Applications view and the launcher's search leave them out; the pinned list keeps them, unseen,
  so that nothing is lost. One « Mode jeu » entry sits in the bar's Sherlock menu and in the
  launcher's results (« jeu », « steam », « game »).
- The game mode is the session `sherlockos-game` (`/usr/share/wayland-sessions`, « Mode jeu »):
  `sherlockos-session --game` starts our compositor with `sherlockos-games --session` only,
  started again when it stops. No bar, dock, launcher, Applications view, companion, Sherlock
  watchers nor notification daemon: a notification sent during the game mode is not shown. The
  Games interface has « Revenir au bureau ».
- Switching does not log out. `sherlockos-session` runs the compositor in a loop: `sherlockos-mode
  game` or `sherlockos-mode desktop` writes the mode asked for in
  `$XDG_RUNTIME_DIR/sherlockos-next-mode` and ends the compositor; the script starts it again in
  that mode, in the same logind session, without a password. The windows of the mode left are
  closed: the « Mode jeu » entry says so first when windows are open. The login screen's
  « Mode jeu » starts `sherlockos-game` directly.

**Steam stays the engine, never seen.**

- The Games interface starts the client as `steam -silent -cef-disable-gpu` (or its Flatpak).
  The compositor never maps a window of Steam (`steam` and `steamwebhelper`, by X11 class or
  Wayland app id), in either mode, unless `$XDG_RUNTIME_DIR/sherlockos-steam-signin` exists: the
  Games interface creates it while no account is signed in (no `AutoLoginUser` with a
  `MostRecent` entry in `loginusers.vdf`), and Steam's sign-in window (password, Steam Guard, QR
  code) then shows once, centered inside our frame. The file goes once an account is signed in.
- **The library** is read from Steam's files: `libraryfolders.vdf`, an `appmanifest_<appid>.acf`
  per installed game (state, size, bytes downloaded), the games owned but not installed from
  `localconfig.vdf` (the apps of the account) with their names and types from
  `appcache/appinfo.vdf` (Valve's binary KeyValues, versions 28 and 29, read within bounds),
  the covers from `appcache/librarycache`. Each library's free space comes from `statvfs`.
- **Installing without Steam's dialog**: the interface writes a minimal
  `appmanifest_<appid>.acf` (`StateFlags` 1026, update required, its `installdir` and the chosen
  library) in the library the user chose, then starts the client again (`steam -shutdown`, then
  the silent start): the client takes the manifest as a game to update and downloads it there.
  The interface shows the size against the library's free space before, then the progress, the
  speed and the time left from the manifest's `BytesDownloaded` and `BytesToDownload`. This is
  the method the community uses for games the client must find again; it is not a contract of
  Valve's, and it has not been tried on the reference laptop yet (unreachable while the lot was
  written): if the client ignores the manifest, the interface falls back on
  `steam://install/<appid>`, whose dialog the compositor then shows inside our frame, like the
  sign-in.
- **The queue is ours**: one download at a time in Steam, the next manifest written when the
  previous game is installed. « Pause » stops the client (`steam -shutdown`), which keeps the
  download's state in its manifest; « Reprendre » starts it again. Pausing therefore pauses the
  whole client, never one game while another downloads.
- **Removing, moving**: with the client stopped, the game's folder (`common/<installdir>`),
  its manifest and its partial download go, or move to another library (a rename on the same
  file system, a copy shown with its progress then the removal otherwise). Its Proton prefix
  (`compatdata/<appid>`) and its shader cache stay. **Verifying**: `steam://validate/<appid>`,
  which needs no confirmation; its window is hidden like the others and the manifest's state
  says when it ends. **Starting**: `steam://rungameid/<appid>` (ADR 0044).
- The client's remote debugging port (Decky Loader's way) is not used: it would hand the Steam
  account to any program of the user.

**Every game on the dedicated card.** A game inherits the environment of the client that starts
it, so in the game mode the client itself starts with the offload variables of the dedicated
card, and `-cef-disable-gpu` keeps its invisible web views off the card. The card is read from
`/sys/class/drm` as ADR 0018 does: a card bound to `nvidia` that does not drive the screen gives
`__NV_PRIME_RENDER_OFFLOAD=1 __VK_LAYER_NV_optimus=NVIDIA_only
__GLX_VENDOR_LIBRARY_NAME=nvidia`; another card that does not drive the screen gives
`DRI_PRIME=1`; a machine with one card gets nothing. A game's own launch options are never
changed. While a game runs (`RunningAppID` in Steam's `registry.vdf`), the interface sets the
power profile to performance (power-profiles-daemon), pauses the running containers (Docker's
API) and Sherlock's sandboxes, and puts each back as it found it when the game ends.

**Proton per game.** The tools offered are Valve's (`steamapps/common/Proton*`) and those of
`compatibilitytools.d` (GE-Proton when present). The choice is written, with the client stopped,
in `config.vdf`'s `CompatToolMapping` as the client writes it. « Réparer » renames
`compatdata/<appid>` to `compatdata/<appid>.sherlockos-<date>` (never removed by us) and Proton
makes a new prefix at the next start; Steam Cloud brings the cloud saves back.

**The Documents of every prefix are the user's.** Before a game starts and after it is
installed, `compatdata/<appid>/pfx/drive_c/users/steamuser/Documents` becomes a link to the
user's documents folder (`XDG_DOCUMENTS_DIR`). What the prefix already held moves into it first,
entry by entry: a folder merges into the folder of the same name, a file that would replace a
different one is kept beside it as `<name> (<appid>)`. Nothing is removed; the empty folder is
replaced by the link only once everything moved. Steam Cloud follows paths inside the prefix,
which resolve through the link.

**On the desktop, the dedicated card on demand.** `sherlockos-gpu-run <program> [arguments]`
starts a program with the same offload variables (like `prime-run`), and the Applications view
and the dock offer « Lancer avec la carte graphique dédiée » when the machine has such a card. An
entry with `PrefersNonDefaultGPU=true` starts that way by itself.

**Amended on 2026-12-04 (lot J-26): every launcher is a source.** Steam is the first source of
games, not the only one to come (Epic and GOG through Heroic, Battle.net and Star Citizen
through Lutris, Minecraft through Prism Launcher, a game added by hand). The `games` crate
therefore puts each launcher behind one `Source` trait (`games::source`): its games (installed,
and those of the account when it knows them), their art, a download's progress, the game
running, how to launch one, its log, and the changes it supports (install, remove, move,
verify, pause, compatibility tool, prefix repaired), each declared in its `Capabilities`. A
game's id starts with its source's key, as ADR 0044 named them (`steam:<appid>`,
`lutris:<slug>`, `heroic:<runner>:<appName>`), and each source checks the rest. The Games
interface and Sherlock's games server talk to the trait only; the sources are discovered at
run time, one module each. Steam implements all of it; Lutris and Heroic list and launch.

**Amended on 2026-12-04 (the author's decision, lot J-32): integrate, never restrict.** The game
mode is a better way to reach the games, never a gate in front of them.

1. **The launchers stay usable as they are**, in the game mode too: a « Lanceurs » shelf on the
   home (Modrinth App, Prism Launcher, Heroic, Lutris, RSI Launcher, and Steam's own interface).
   Opening one shows the real launcher full screen inside our frame, the Quick Access menu still
   reachable, the left stick driving a virtual pointer.
2. **Our library is a shortcut, not a gate.** We read what the launchers create (a Modrinth App
   profile becomes an entry of the library, with its cover); every game has « Jouer » (direct,
   the launcher hidden) and « Ouvrir dans <lanceur> »; each source has a setting « Lancer via le
   lanceur ».
3. **We never change a launcher's data**: its profiles, mods and accounts stay its own. (Steam's
   files that this record already changes for installs, moves and Proton are the exception it
   describes; nothing more.)
4. **On the desktop**, a setting « Afficher les jeux et lanceurs sur le Bureau », off by default:
   the two environments stay separate unless the user asks.
5. **Hiding a launcher's windows applies only to a direct « Jouer »**, never when the user opens
   the launcher himself.

Visually: one artwork for every source (SteamGridDB when the source has none), a small badge of
the source on each cover, our own launch screen (the blurred art, the logo, the state read from
the launcher's logs), and what a launcher needs from the user (a sign-in, a choice) shown as a
card in our frame, with our header and the controller's hints.

Calendar: (1), (2), (4) and (5) for Steam in beta 3 where they cost little; the other sources,
SteamGridDB and the launch screen in beta 4.

## Consequences

- J-20 is this record. J-21: the `games` crate's reading of Steam (KeyValues, binary
  `appinfo.vdf`, libraries, manifests, covers, Proton tools). J-22: the desktop's side (hidden
  launchers, « Mode jeu », `sherlockos-gpu-run` and the dedicated card action). J-23: the
  `sherlockos-game` session, `sherlockos-mode`, the login screen's « Mode jeu », the compositor
  hiding Steam. J-24: the Games interface (library, install, queue, Proton, Documents). J-25:
  the game's surroundings (power profile, containers, sandboxes).
- The Games interface needs Steam's client installed (the Game module, ADR 0060); without it,
  it says how to add the module.
- Pausing a download pauses all of them; a Steam restart (about ten seconds) comes with each
  install started, each pause and each Proton choice.
- Since lot J-26, `sherlockd`'s games server reads the games through the crate's sources: the
  same files are read once, by the same code.
- A game launched from Heroic or Lutris is shown and started (ADR 0044's URLs) but neither
  installed nor removed from our interface.

- Since the amendment of lot J-32, Steam's windows are hidden only while a game is started from
  our « Jouer »; the « Lanceurs » shelf shows Steam's own interface when the user opens it.

## What would make us reconsider

- The client ignores a written manifest on the reference laptop: installs go through Steam's
  dialog, shown in our frame.
- Valve gives the client an interface for downloads (a D-Bus service, a documented URL).
- gamescope stable on NVIDIA (ADR 0007): the game mode could run in it.
- The loss of open windows when switching is felt too often: the compositor would then hide the
  desktop's windows instead of closing them.
