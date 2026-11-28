# ADR 0044: The games server, from the launchers' own files, a game launched by its launcher

- Status: accepted (2026-11-28)
- Date: 2026-11-28
- Lot: A-18

## Context

The plan's criterion for A-18 is that Sherlock launches a game and reads its Proton logs. The
Games app (J-14) does not exist yet, so nothing in the desktop reads Steam's library. ADR 0008
keeps Steam as the engine behind our interface, its files read in an isolated module, with a
fall back on Steam's client. Lutris and Heroic hold the games Steam does not. Launching a game
is a program started on the user's behalf: what starts must be what the user agreed to, and an
identifier from the model must never become a path, an option or another URL.

## Decision

**Read from the launchers' own data, bounded**: Steam's KeyValues files (`libraryfolders.vdf`,
`appmanifest_*.acf`, `localconfig.vdf` for the play time), parsed by a small reader of ours
(depth and size bounded), native or Flatpak; Heroic's JSON (Legendary's and GOG's installed
games, its play times); Lutris by its own listing, `lutris --list-games --installed --json`,
rather than its SQLite database (no new dependency, no schema to follow). Steam's tools (Proton,
its runtimes) are not games. The graphics cards come from `/sys/class/drm`, the light mode from
`appearance.conf`. Proton's log is `~/steam-<appid>.log`, which Proton writes with
`PROTON_LOG=1`; its end is read, masked, as data.

**Launch by the launcher's URL**, never by a path: `steam steam://rungameid/<appid>`, `lutris
lutris:rungame/<slug>`, `heroic --no-gui heroic://launch?appName=…&runner=…` (or `flatpak run
<id> …`). The identifier is checked (`steam:<digits>`, `lutris:<[a-z0-9-]>`,
`heroic:<legendary|gog>:<[A-Za-z0-9_-]>`) and must name a game found installed now, and the call
gives the game's name too, checked against the launcher's: the consent window (the action level)
shows which game starts. The launcher gets an emptied environment (the session's folders,
display, bus and language only), its own process group, and an activation token that the
compositor gives `sherlockd` on its windows socket (op `token`), granted like a click's, once.

**No installation nor removal of games here**: Steam's `steam://install` and `uninstall` open
Steam's own dialogs, and Steam itself is a package (the packages server, A-15).

## Consequences

- A change of Steam's or Heroic's formats empties that launcher's list; the others stay.
- The token is good for `RECENT` (10 s) in the compositor: a game whose window comes later asks
  for attention instead of taking the keyboard. Steam already running hands the URL over to its
  client, which starts the game: the token does not reach the game itself.
- Proton's log exists only when the user set `PROTON_LOG=1 %command%` in the game's launch
  options; Sherlock says how when it is missing.

## What would make us reconsider

- The Games app (J-14) reading Steam's library: one module for both.
- A launcher that exposes installing and removing games through an interface of its own.
- Lutris without its command line in a Flatpak sandbox, or a need for its database.
