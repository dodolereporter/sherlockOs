# What Sherlock can do, and what he cannot yet

Sherlock acts only through the tools of his own MCP servers (`sherlock/sherlockd`, one module
per server, `docs/sherlockd.md`), each call checked by the consent broker: a read is free and
journaled, an action asks the user in the compositor's window, a destructive call asks with the
reinforced consent. This page lists what the servers give him today, then what he should be able
to do and cannot, ranked by how often a user of SherlockOS would ask for it (lot A-31, beta 3).

## Today

| Server | What Sherlock does with it |
| --- | --- |
| files | Lists, reads, searches by name, creates, writes, renames, moves, copies, trashes and deletes, in the folders the user allowed only |
| containers | Lists containers, images and Compose projects; reads a container's state and logs; starts, stops, restarts a container or a Compose service; deletes a container, an image, a volume |
| packages | Lists installed packages, searches the repositories, reads a package; plans an install, a removal or the update, then applies the plan |
| services | Lists systemd units, reads a unit's state and journal; starts, stops, restarts the user's units, and the system's with polkit |
| settings | Reads every domain of Control Room; changes a setting, the volume and the sound devices, Wi-Fi and Bluetooth on or off; forgets a Wi-Fi network |
| notifications | Reads the latest notifications; sends one, as Sherlock |
| windows | Lists the windows; focuses, maximizes, minimizes, snaps, arranges, moves to a desktop or a screen, closes |
| games | Lists the launchers and the games, reads the graphics cards and a game's Proton log; starts a game |
| memory | Reads what the user asked him to remember; remembers a fact, for a project or for all |
| clipboard | Reads and searches the clipboard history |
| sandboxes | Creates a throwaway sandbox, gives it a folder or the network, runs a command in it, reads and writes its files, throws it away |
| system (lot A-31b) | Reads the machine's state (uptime, load, memory, batteries, free space) and the heaviest programs; stops a program of the user |

## Missing, the most useful first

| Rank | What the user asks | What is missing | Level | Size |
| --- | --- | --- | --- | --- |
| 1 | « Mon PC rame, pourquoi ? » | The machine's memory, load and the heaviest programs | read | small: **done in A-31b** (`etat_systeme`, `lister_processus`) |
| 2 | « Ferme ce qui bloque » | Stopping a program that hangs or eats the memory, not only a window | destructive | small: **done in A-31b** (`arreter_processus`) |
| 3 | « Il me reste combien de batterie, de place ? » | Batteries and free space | read | small: **done in A-31b** (`etat_systeme`) |
| 4 | « Pourquoi mon PC a planté ? » | The errors of this boot and of the last one in the whole journal (`journalctl -p err -b`), not only one unit's | read | small: services server |
| 5 | « Où ai-je parlé de Traefik ? » | Searching the content of files, not only their names, in the allowed folders | read | small: files server |
| 6 | « Ouvre le terminal », « ouvre ce PDF » | Starting an application, opening a file or a web page with its application | action | medium: desktop entries, a systemd scope, the activation token |
| 7 | « Rappelle-moi dans 20 minutes » | A notification sent later, a reminder | action | medium: a user timer (`systemd-run --user --on-active`) |
| 8 | « Passe en mode performance » | The energy profile (power-profiles-daemon), read and changed | action | small: settings server, a new domain |
| 9 | « Connecte-toi au Wi-Fi du bureau » | Listing the networks in range and joining one (NetworkManager), the password typed by the user only | action | medium |
| 10 | « Connecte mon casque » | Pairing and connecting a Bluetooth device | action | medium |
| 11 | « Lance la stack du projet » | `docker compose up` and `down` of a whole project, pulling an image | action | medium: containers server |
| 12 | « Où en est ce dépôt ? » | The git state of a project folder: branch, changes, last commits | read | small: files server |
| 13 | « Mon firmware est à jour ? » | Firmware updates from LVFS (fwupd), read then applied | read, then destructive | medium |
| 14 | « Vide la corbeille » | Emptying the trash | destructive | small: files server |
| 15 | « Règle la luminosité » | The screen's brightness and the night light | action | small: settings server |

## Left out on purpose

- **A shell on the machine.** A command runs in a sandbox only (lot A-29): a risky command is
  tried there first, as the agent's rules want.
- **Seeing the screen, the keyboard and the mouse.** Sherlock never simulates input and never
  reads the screen: what a window shows comes through its server, as data.
- **The kernel, the drivers, root rights.** No tool touches them; the system's services and
  packages go through polkit, which asks the user's password.
