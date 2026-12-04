# Sherlock from every program (lot A-32)

Sherlock used to be reachable from the launcher, the dock and his application only. The other
programs now open him with a request already written, and the context of where it comes from.

| From | Entry | Request written in his panel |
| --- | --- | --- |
| Evidence, right click on files or folders | « Demander à Sherlock »: « Expliquer ce fichier », « Résumer », « Ranger ce dossier », « Renommer la sélection », « Convertir… », « Trouver les doublons » | One sentence each (`locales/*/sherlock.ftl`, `sherlock-ask-*`), the paths named between quotes |
| Control Room, every page | « Demander à Sherlock » beside the title | « Aide-moi avec : Réseau » |
| A failed unit or a full disk (`sherlockd --watch`) | « Expliquer », « Réparer » on the notification | Ask what happened without changing anything, or ask for a plan |
| A failed update (`sherlockos-update-notify`) | « Expliquer », « Réparer » | The same, from the update's journal |
| The bar's Sherlock menu | « Demander à Sherlock », first entry | His panel as it was left; the entry says what he is doing |

## How it works

`sherlock_ui::ask` (`desktop/sherlock-ui/src/ask.rs`) is the one client. It sends one line,
`ask <request>`, to the launcher's resident service (`$XDG_RUNTIME_DIR/launcher.sock`,
`docs/launcher.md`), which opens Sherlock's panel with the request in its field. The request is
one plain line of 1024 bytes at most: control characters (a new line in a file's name) become
spaces; paths are named as far as they fit, the others counted (« et 12 autres »). Shell scripts
use `launcher --ask <request>`. The call runs on a thread of its own: a click never waits.

## What does not change

- **The request is written, never sent.** The user reads it, edits it and sends it.
- **Nothing is executed without the consent window.** Reading the paths goes through Sherlock's
  existing tools (the files server and its rules, `docs/sherlockd.md`); every action he plans
  still asks the compositor's consent window. No entry point reads or changes a file itself.
- A file name is data: it is part of the request the user sends, so it takes the same care as
  anything the user types, and Sherlock treats what he reads as data.
- Without a launcher service (a session without it) the call fails and is logged; nothing opens.

## Tests

- `sherlock_ui::ask`: one plain bounded line, the paths named as far as they fit, every question
  names its paths, the service gets exactly one `ask` line.
- Evidence (`src/ask.rs`, `scenarios::ask_sherlock_names_the_selection_in_his_panel`): the entries
  offered by what is selected, and the request received by a fake service.
- Control Room: the button of the page sends « Aide-moi avec : <page> ».
- `sherlockd` (`tests/watch.rs`): an error has both actions, each writes its own request, the
  other alerts keep one; `distro/update/tests/test-package.sh`: the notifier's actions run
  `launcher --ask`.
- The bar: the first entry asks the launcher for his panel and closes the menu; its words follow
  his state.
