# Writing style of the interface

Rules for every text a user reads: the `.ftl` files in `desktop/sherlock-ui/locales/`, the
notifications of shell scripts (`distro/`), the messages of the daemons. French is the reference
(ADR 0047, `docs/i18n.md`); English follows it message for message. Sherlock's own lines (what he
says in his panel, in the consent window and in his views) keep his personality: apply the rules
below to their clarity only.

The tone is the one of the settings of macOS or Windows: sober, precise, a system speaking. Not a
friend chatting, not a marketing page.

## Rules

1. **Say what is, then what to do.** An error names what failed and what the user can do:
   « Impossible d'installer le module Jeux. Réessaie dans un instant. » Never a bare
   « Refusé. », « Échec. » or « Erreur ».
2. **One idea per sentence.** Short sentences, no semicolon chains, no « : » used as a connector
   between two ideas. Two ideas, two sentences.
3. **No chatter.** No « pour l'instant », « un peu », « tout simplement », « bien sûr »,
   exclamation marks, jokes, metaphors or « Voilà ». No reassurance that adds nothing.
4. **No redundant subtitle.** A page or card subtitle (`*-about`, `*-help`) adds what the title
   does not hold: what it changes, when it applies, what it costs. If it only restates the title,
   reduce it to the useful fact.
5. **Say the consequence.** When an action is not automatic, not immediate or not reversible, say
   so and say where to do it. « Mise à jour du firmware disponible. Elle n'est pas installée
   automatiquement : installe-la avec fwupd. » beats « Mise à jour du firmware disponible. »
6. **Speak of the system, not of the program.** Write « Impossible de lister les changements du
   module Jeux. » and not « Ce qui change n'a pas pu être calculé. » Name the thing (the module,
   the network, the disk), never the internals (« calcul », « lecture », « requête », « ne répond pas »
   without saying which service and what to do).
7. **« tu » in French**, imperative for instructions (« Redémarre », « Choisis »), never the
   third person (« l'utilisateur »). English uses « you » and the imperative.
8. **Labels are short.** Buttons and menu items: an infinitive verb, no period (« Installer »,
   « Redémarrer »). Field labels and titles: a noun, no period. A full sentence ends with a
   period. A help line is a sentence.
9. **Progress is a noun phrase with an ellipsis**: « Recherche de mises à jour… »,
   « Chargement… ». Not « Lecture de… » for something the user did not ask to read.
10. **Numbers and units**: a figure, a space, the unit (« 80 % », « 50 Go »). Plurals stay in the
    message, on CLDR categories (`docs/i18n.md`).
11. **English**: sentence case, plain and direct, same structure as the French. No « please »,
    « oops », « successfully ».
12. **Typography**: French quotes « … »; ellipsis `…`; the straight apostrophe `'` everywhere,
    as in the rest of the project. Never touch an id, a `{ $placeable }` or a Fluent selector.

## Glossary

The same word for the same thing, everywhere. The first column is the one to use.

| Use (fr) | Use (en) | Never |
| --- | --- | --- |
| « mise à jour » | update | « upgrade, maj » |
| « installer » | install | « déployer, appliquer (a driver, a package) » |
| « redémarrer » | restart | « rebooter » |
| « ordinateur » | computer | « machine, PC, poste » |
| « session » | session |  |
| « compte » | account | « profil (reserved to the installer profiles) » |
| « mot de passe » | password | « code » |
| « point de retour » | restore point | « snapshot (the boot menu entry « Instantanés » stays) » |
| « pilote » | driver |  |
| « firmware » | firmware | « micrologiciel » |
| « paquet » | package |  |
| « module » | module | « extension, plugin » |
| « bureau » | desktop |  |
| « bureau virtuel » | workspace | « espace » |
| « barre » | top bar |  |
| « Dock » | Dock | « barre des tâches » |
| « réglage » | setting | « paramètre, préférence » |
| « appairer » | pair | « coupler, associer » |
| « Wi-Fi » | Wi-Fi | « wifi, WiFi » |
| « écran » | display | « moniteur (except in search words) » |
| « carte graphique » | graphics card | « GPU, carte vidéo » |
| « fichier, dossier » | file, folder | « répertoire » |
| « Corbeille » | Trash | « poubelle » |
| « bac à sable » | sandbox | « conteneur jetable » |
| « accord (of Sherlock) » | consent | « permission, autorisation » |

Product and feature names are not translated and are written as here: Control Room, Evidence,
Mission Control, Dock, Super, Bluetooth, fwupd, NetworkManager. Search keywords (`*-words`) keep
their synonyms and stay lowercase.

## Before and after

| Before | After |
| --- | --- |
| « Ce qui change n'a pas pu être calculé. » | « Impossible de lister les changements du module Jeux. Réessaie dans un instant. » |
| « Mise à jour du firmware disponible. » | « Mise à jour du firmware disponible. Elle n'est pas installée automatiquement : installe-la avec fwupd. » |
| « Refusé : rien n'a été installé. » | « L'installation a été refusée. Rien n'a été installé. » |
| « Le gestionnaire de réseau ne répond pas. » | « NetworkManager ne répond pas. Vérifie que le service est démarré. » |
| « Comment tes doigts cliquent, glissent et défilent. » | « Clic, défilement et gestes. » |

## How to apply

- Rewrite in `fr`, then bring `en` in line, key by key. The two files keep the same ids in the
  same order.
- A new key follows these rules from the start. `python3 distro/tests/check-language.py` and the
  i18n tests check that both languages hold the same ids and placeables.
- A text in a shell script or a daemon follows the same rules and the same glossary.
