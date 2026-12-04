# Quality audit, beta 3

Lot QUALITY-AUDIT. Scope: Control Room (every page), bar, control centre, Sherlock menu, dock,
launcher, Applications view, notifications, lock and login screens, Evidence, installer,
`sherlock-app`. Sources: the code («desktop/*», «desktop/sherlock-ui/locales/{fr,en}/*.ftl») and the
captures in `desktop/visual-check/references` and «docs/*/». Nothing was run on a machine: what is
said about timing (a spinner missing "sometimes") comes from reading which states have a visible
indicator in the code, not from a recording.

Grid, per screen: (1) action in progress is visible, then a clear end state; (2) errors say what
happened and what to do; (3) depth; (4) transitions; (5) texts; (6) icons.

Priorities: P1 breaks the feeling of a finished system (invisible action, useless or misleading
text), P2 is visible polish, P3 is later.

## 1. Findings that cross every screen

### 1.1 Progress is almost never drawn
`ui::spinner` and `ui::progress` exist (`sherlock-ui/src/controls.rs`), but the only Control Room
user of the spinner is the update installation (`pages/updates.rs`). Everywhere else a running
action is a disabled button or a grey sentence ending with "…", so the author sees nothing move.
Details per page in section 2. The fix is one shared "busy line" (spinner + sentence) and one
shared "error line" (warning icon + salmon sentence), used by every page.

### 1.2 Errors say "what" but not "what to do"
«Refusé.», «Échec», «Refusé : rien n'a changé.», «Docker a refusé.», «Le Bluetooth n'a pas
répondu.», «Ça n'a pas marché.» appear as plain secondary-grey text, the same colour as a help
line, so an error does not look like one. Several give no next step. (Texts in section 3.)

### 1.3 Cards are flat
`ui::card` (`theme::card`) is a fill and a 1 px border with no shadow and no elevation step. Dark
theme: card «#152238» on page «#0F1A2B», almost the same value (see `control-room-sound-wide-dark.png`).
The only elevated things are menus, floating panels and dialogs (`surface::shadowed`). Result:
Control Room, Evidence's side panels and the installer look flat next to the bar and the control
centre. Fix: an `Elevation::Card` (soft, short shadow, 1 px top highlight in dark) in
`sherlock-ui`; it changes every reference capture at once, so it ships alone.

### 1.4 No end-state feedback
After a setting is written there is no confirmation; after a failure the line stays until the
next action. A short "done" state (check icon, green, fades after 3 s) for actions that take time
(join Wi-Fi, pair, install, add a module, change a password) is missing everywhere except the
update page.

### 1.5 Transitions
Page fade and sidebar fade exist (`cr::PAGE_FADE`, `SIDEBAR_FADE`). Missing: appearance and
disappearance of the sentences under a row (they pop), forms opening in Network and Users
(they pop), cards re-flowing when a list grows. P2.

## 2. Per screen

### Control Room
| Page | (1) Progress | (2) Errors | (3) Depth | (5) Texts |
| --- | --- | --- | --- | --- |
| Network | P1: join, scan, toggle and forget set `busy`, which only greys the buttons. No spinner, no «Connexion à X…», no "Recherche…" while scanning. | «Échec : le réseau n'a pas pu être rejoint.» grey, no next step | flat card | «Autre réseau…» ok; «Refusé : tu n'as pas le droit…» says what, not who to ask |
| Bluetooth | P1: «Recherche…» is text on the card header, no spinner; pairing/connecting is the text «Connexion…» replacing the device line. | «Refusé.» and «Le Bluetooth n'a pas répondu.» no next step, grey | flat | `Appairer`/`Appairage` vs `Associer` fine; icon of a speaker is a headset |
| Sound | volume fine; device change is silent | «Le son ne répond pas pour l'instant.» ok | flat | ok |
| Displays | confirmation with countdown exists (good) | «L'écran a refusé ce réglage : rien n'a changé.» ok | flat | «Recherche des écrans…» text only |
| Energy | brightness `busy` handled, no indicator | «La luminosité n'a pas pu être changée.» | flat | «Lecture…» text only on 3 pages |
| Updates | spinner + steps exist (reference) | «Refusé : la demande n'a pas pu être lancée.» | flat | long; «tu seras prévenu» is masculine |
| Modules | step text and progress share; planning is the text «Calcul de ce qui change…» | good, specific | flat | «Ça n'a pas abouti.», hard-coded «WPS Office» in a Flathub failure sentence |
| Security | P1: «En cours…» text only while TPM/Secure Boot actions run (can take 10+ s with a password prompt) | «Ça n'a pas marché.» informal, no next step beyond one | flat | «Rien n'a changé : le mot de passe administrateur n'a pas été donné.» ok |
| Graphics | P1: NVIDIA install: the button is disabled, no spinner, no text (a driver install is minutes long) | «L'installation n'a pas abouti.» no next step | flat | ok |
| Containers | P1: Start/Stop disables the button only; Docker service start (password) shows nothing | «Docker a refusé.» and «Docker n'a pas démarré.» no why, no action | flat | «Lecture…» |
| Users | P1: add, remove, password change set `busy`, buttons grey, nothing else | «Le changement n'a pas pu être fait.» | flat | ok |
| Others (Appearance, Dock, Bar, Keyboard, Touchpad, Lock, Clipboard, Accessibility, Language, Default apps, Sherlock, About) | instant writes, fine; «Lecture…» states are text | «Ce fichier de réglages ne peut pas être modifié.» no path nor next step | flat | mixed apostrophes (see 3.3) |

Sidebar and chrome: icons are uneven in size and weight («Dock», «Mises à jour», «Presse-papiers»)
tiny or generic, see section 4). The active item is a flat tint with no accent bar.

### Bar and control centre (`bar`, `panel.ftl`)
- (1) Wi-Fi and Bluetooth connecting: text «Connexion…»/«Appairage…», no spinner (P1, but the
  control centre bottom row and bar menu are the MENU lot: not edited here).
- (2) «Refusé», «Échec», «Bloqué», «Service absent» are one-word states with no cause nor action (P1).
- (3) Panels are shadowed and glass: fine. Tiles are flat (P2).
- (5) «Ne pas dé…» is truncated in the capture (tile label too long, P1 visual). «Bientôt : tes
  rendez-vous du jour ici.» is a useless sentence (P1): remove the agenda row until it exists.
  «panel-loading = …» is a bare ellipsis.

### Sherlock menu (top-left)
No icons, no hierarchy between the identity block and the actions, no shortcut on three of five
entries (P2). Part of the MENU lot.

### Dock
Bounce on launch exists (good). Missing: no running-state feedback for a failed launch (the icon
stops bouncing and nothing is said, P1); «Reclique pour vider» is odd French («Clique encore pour
vider», P2). Trash and stack icons: fine in the captures.

### Launcher and Applications view
- Launcher: «Sherlock réfléchit…» is the only progress and is text (P1: use the Sherlock lines
  animation, owned by A-31). «Bientôt» entry (`launcher-soon`) is a placeholder shown to the
  user (P1: remove). `launcher-sherlock-subtitle` is a marketing sentence: «Il agit … par ses
  serveurs MCP» talks to the user about MCP (P2).
- Applications view: no empty/loading state when the desktop entries are still read (P2).

### Notifications
Cards have the right depth. Missing: no action-progress variant (e.g. a download or an update as a
notification with a bar, P2). Texts of the system ones: «Capture d'écran copiée» / «Elle est dans
le presse-papiers.» fine.

### Lock and login screens
- (1) Password check: a spinner exists (`lock.rs`, `greeter/app.rs`), good. «Vérification encore
  en cours. Réessaie dans un instant.» (`lock-busy`) is a state the user should not need to read:
  keep the field disabled with the spinner instead (P2).
- (5) `greeter-game-soon` = «Le mode jeu arrive bientôt» is a placeholder (P1: hide the entry
  until game mode lands, A-lot of game mode). «Verr. Maj activé» is abbreviated (P3).
  `lock-switch-no-room`: fine.
- (3) The login card: glass over wallpaper, fine.

### Evidence
Transfer progress exists (`transfer_job.rs`). To verify on the machine (not seen in captures):
progress of a trash/delete of many files, the mounting of a device (`udisks`), and the
«Lecture…» listing state. Error texts in `evidence.ftl` are specific (good). P2: the side panel
and the file area are flat in the same way as Control Room cards.

### Installer
Network and disk steps have spinners (`installer/src/network.rs`). The write-system step has a
progress fraction. Texts in `installer.ftl` are long and addressed with `tu`; to review during the
installer pass (P3). No visual references exist in `visual-check/references` for the installer:
only `captures-installateur` outside the repository (P3: add them).

### sherlock-app
Thinking state is text («Sherlock réfléchit…»); the lines animation is the A-31 lot. «Sherlock
répond déjà à trois demandes : attends qu'une se termine.» is clear. Delete confirmation exists.
Placeholders: `sherlock-app-from-launcher = lanceur` is an internal label shown to the user (P2).

## 3. Texts

### 3.1 Rules proposed
Sober, one idea per sentence, no «Bientôt», no marketing, no internal names (MCP, sherlockd,
AccountsService, journalctl) in the main sentence. An error says what happened, then what to do,
in that order, in the salmon colour with the warning icon. A progress says what it is doing, with
the object: «Connexion à Maison…». A success says what is now true.

### 3.2 Examples to change (French is the reference, English follows)
| Key | Now | Better |
| --- | --- | --- |
| `cr-bluetooth-refused` | «Refusé.» | «Le Bluetooth a refusé : réessaie, ou active-le dans les Réglages.» |
| `cr-bluetooth-failed` | «Le Bluetooth n'a pas répondu.» | «L'appareil n'a pas répondu. Rapproche-le et réessaie.» |
| `cr-network-failed` | «Échec : le réseau n'a pas pu être rejoint.» | «Connexion impossible. Vérifie le réseau et réessaie.» |
| `cr-network-refused` | «Refusé : tu n'as pas le droit de changer ce réglage.» | «Le système a refusé : seul un administrateur peut changer le Wi-Fi.» |
| `cr-docker-start-refused` | «Docker n'a pas démarré.» | «Docker n'a pas démarré. Vérifie le mot de passe et réessaie.» |
| `cr-container-failed` | «Docker a refusé.» | «Le conteneur n'a pas changé d'état. Réessaie.» |
| `cr-install-failed` | «L'installation n'a pas abouti.» | «L'installation a échoué. Rien n'a été modifié : réessaie.» |
| `cr-security-failed` | «Ça n'a pas marché. Rien n'a été changé dans le firmware.» | «L'opération a échoué. Rien n'a été changé dans le firmware.» |
| `cr-tpm-failed` | «Ça n'a pas marché : vérifie le mot de passe du disque.» | «L'opération a échoué. Vérifie le mot de passe du disque.» |
| `cr-module-failed` | «Ça n'a pas abouti. Le journal en dit plus : journalctl -u …» | «L'opération a échoué. Détail : journalctl -u …» |
| `cr-module-failed-flathub` | «… WPS Office n'est pas installé …» | the module's own name instead of a hard-coded product |
| `cr-users-failed` | «Le changement n'a pas pu être fait.» | «Le changement a échoué. Réessaie.» |
| `cr-update-installing-help` | «…tu seras prévenu à la fin.» | «…tu seras prévenu·e… -> Tu peux continuer à travailler : une notification te dira quand c'est fini.» |
| `cr-docker-absent` | long, mentions git and compilers | «Docker n'est pas installé. Il vient avec le module Développement.» |
| `cr-locked-file` | «Ce fichier de réglages ne peut pas être modifié.» | «Les réglages sont en lecture seule : le fichier n'est pas modifiable.» |
| `panel-agenda-soon` | «Bientôt : tes rendez-vous du jour ici.» | (remove the row) |
| `greeter-game-soon`, `launcher-soon` | «Bientôt» | (hide the entry) |
| `launcher-sherlock-journal-read` | «A lu : { $tool }» | «{ $tool } : lu» |
| `dock-empty-trash-confirm`, `lock-confirm`, `panel-confirm` | «Reclique pour …» | «Clique encore pour confirmer» |
| `panel-refused`, `panel-failed` | «Refusé / Échec» | «Refusé par le système / Impossible : with a next step in the detail» |

### 3.3 Typography
The same file mixes the typographic apostrophe «’» and the straight «'» (`control-room.ftl` from
`cr-battery-health-help` on is «’», the beginning is «'»). Pick one (the straight one, as the
rest of the locales) and enforce it with `check-language.py` (P2).

### 3.4 English
`en/control-room.ftl` mirrors French line by line (879 lines each). Errors should be re-read
after the French change; no machine-translated tone problem was found in the sample read.

## 4. Icons

Style is consistent in the library (24 grid, 1.7 stroke). Problems:
- The drawn pictures (`Dock`, `Update`, `Shield`, `Chip`, `Package`, `History`, `Bar`) are PNGs
  tinted by alpha: they look heavier and smaller than the path icons in the sidebar (see `Dock` in
  `control-room-sound-wide-dark.png`, about 60 % of the height of its neighbours). P2: normalise
  their optical size when rasterised (crop to the artwork box, then fit to 18 px).
- Page icons that reuse another meaning: Clipboard uses `Document`, Appearance uses `Image`,
  Network and Wi-Fi share one icon, Sherlock memory has none, Bluetooth devices (speaker, headset)
  share the headset glyph.
- Spinner is a 3/4 ring path: fine. A check/done state icon exists (`Check`).
- Missing: see `sherlockOs-icones-lot-7.md` (delivered to the author).
- Sherlock menu, bar and control-centre tiles use few icons; the menu has none (MENU lot).

## 5. Prioritised fixes

### P1 (Control Room and texts: done in Q-170)
1. A shared busy line (spinner + sentence) and error line (warning + salmon) in Control Room.
2. Use them on Network (join, scan, forget), Bluetooth (search, connect, pair), Security,
   Graphics (NVIDIA install), Containers (start/stop, Docker start), Users (add, remove,
   password), Modules planning.
3. Rewrite the error texts of 3.2 for Control Room (fr and en), and use the straight apostrophe in the Control Room files. The `bar`/`panel`/`greeter`/`launcher` rows of 3.2 are left to their owners.

### P1 (other zones: listed, not edited here)
- Bar / control centre / Sherlock menu (MENU lot): spinner on Wi-Fi and Bluetooth connecting;
  «Refusé»/«Échec» states with a cause; tile label «Ne pas dé…» truncated; remove the agenda
  placeholder; menu icons.
- Launcher and `sherlock-app` (A-31): animated Sherlock lines while thinking; remove «Bientôt»;
  no MCP in user-facing subtitles; `lanceur` label.
- Login (greeter): hide the game-mode entry until it exists.
- Dock (previews lot): feedback when a launch fails.
- Game mode, terminal, boot/GRUB, search synonyms, Recommendations page: no P1 found from the
  code; to review once those lots land.
- Installer and Evidence: nothing P1; see sections above.

### P2
- `Elevation::Card` and a visible active state in the sidebar (reference captures change).
- Optical size of the drawn icons; page icons that reuse another meaning.
- Straight apostrophes everywhere, and a check for it.
- Success state (check, 3 s) after long actions; transitions for rows and forms that pop.
- Evidence and installer flatness; Applications view empty state; `lock-busy` wording.

### P3
- Notification variant with a progress bar; installer visual references in the repository;
  installer texts pass; «Verr. Maj».
