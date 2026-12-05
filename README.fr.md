<p align="center">
  <img src="desktop/sherlock-ui/logo/png/logo-256.png" alt="Logo de SherlockOS" width="112">
</p>

<h1 align="center">SherlockOS</h1>

<p align="center">
  <strong>Un système Linux sur Arch, avec un bureau écrit de zéro en Rust, fini comme un Mac, et un assistant qui demande avant d'agir.</strong>
</p>

<p align="center">
  <a href="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-rust.yml"><img src="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-rust.yml/badge.svg?branch=main" alt="CI Rust"></a>
  <a href="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-boot.yml"><img src="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-boot.yml/badge.svg?branch=main" alt="CI boot"></a>
  <a href="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-distro.yml"><img src="https://github.com/sherlock-kernel/SherlockOS/actions/workflows/ci-distro.yml/badge.svg?branch=main" alt="CI distro"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg" alt="Licence : GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="README.md">In English</a> ·
  <a href="https://github.com/sherlock-kernel/SherlockOS/releases">Télécharger</a> ·
  <a href="ROADMAP.md">Feuille de route</a> ·
  <a href="CONTRIBUTING.md">Contribuer</a> ·
  <a href="docs/">Documentation</a>
</p>

---

Cette page traduit le [README en anglais](README.md). Les autres documents du dépôt (feuille de
route, contribution, documentation technique) sont en anglais ; les notes de chaque version
existent dans les deux langues.

## Ce que c'est

SherlockOS est un système d'exploitation de bureau pour PC 64 bits (x86-64, UEFI), bâti sur trois
idées :

- **Une base Arch Linux.** Les paquets d'Arch tels quels, lus dans l'archive d'Arch à la date que
  notre CI a testée, et les programmes de SherlockOS dans un dépôt pacman signé par-dessus
  (ADR 0040, ADR 0045). Le système se met à jour d'un bloc, jamais à moitié, avec un instantané
  avant.
- **Un bureau à lui, en Rust.** Un compositeur Wayland écrit avec
  [Smithay](https://github.com/Smithay/smithay) ; la barre, le dock, le lanceur, les
  notifications, les écrans de connexion et de verrouillage, l'installeur et les applications
  écrits avec [iced](https://github.com/iced-rs/iced). Le niveau visé est celui de macOS :
  animations à ressort à l'entrée *et* à la sortie, états de survol et d'appui, élastique aux
  limites, « … » plutôt qu'un texte coupé, et une mise en page qui tient du petit portable à la
  4K, à toutes les échelles. L'identité visuelle est propre au projet, ce n'est pas une copie.
- **Sherlock, un assistant intégré au système.** Sherlock est à la fois la mascotte animée et un
  agent qui agit sur le système quand tu le lui demandes. Il pilote le vrai
  [Claude Code](https://code.claude.com/docs/en/setup) avec ton propre abonnement, par des
  serveurs MCP, un par domaine du système. Chaque action passe par un **courtier d'accords** : la
  fenêtre des accords est dessinée par le compositeur, et Sherlock ne peut ni la lire ni cliquer
  dedans.

Chaque fonction du système est exposée par une même API, qui sert à l'interface et à Sherlock :
rien de ce que fait un réglage n'échappe à l'agent, et l'agent ne peut rien faire que l'interface
ne permette pas.

L'interface est en anglais par défaut et en français, au tutoiement : tu choisis la langue à
l'installation ou dans Control Room. Le développement (code, docs, commits) est en anglais.

## Captures

Tirées des programmes du dépôt, avec des données inventées.

<table>
  <tr>
    <td width="50%"><img src="desktop/launcher/screenshots/i18n-fr-dark-sherlock.png" alt="Une demande à Sherlock depuis le lanceur : son plan, une étape qui attend ton accord"><br><sub><b>Sherlock</b> depuis le lanceur : son plan, l'état de chaque étape</sub></td>
    <td width="50%"><img src="desktop/compositor/screenshots/consent-plan-1920x1080-fr-light.png" alt="La fenêtre des accords : quatre étapes, dont une irréversible"><br><sub><b>La fenêtre des accords</b>, dessinée par le compositeur</sub></td>
  </tr>
  <tr>
    <td><img src="docs/control-room/updates-wide-light.png" alt="Control Room, la page Mises à jour"><br><sub><b>Control Room</b>, Mises à jour : ce qui arrive, la sécurité d'abord, et le point de retour</sub></td>
    <td><img src="docs/control-room/users-wide-light.png" alt="Control Room, la page Utilisateurs"><br><sub><b>Control Room</b>, Utilisateurs</sub></td>
  </tr>
  <tr>
    <td><img src="docs/control-room/graphics-wide-dark.png" alt="Control Room, la page Jeu et carte graphique"><br><sub><b>Control Room</b>, Jeu et carte graphique</sub></td>
    <td><img src="docs/control-room/about-wide-light.png" alt="Control Room, la page À propos"><br><sub><b>Control Room</b>, À propos</sub></td>
  </tr>
  <tr>
    <td><img src="desktop/compositor/screenshots/mission-control-dark.png" alt="Mission Control"><br><sub><b>Mission Control</b> : toutes les fenêtres et tous les bureaux d'un coup d'œil</sub></td>
    <td><img src="desktop/compositor/screenshots/dock-previews-dark.png" alt="Les aperçus des fenêtres d'une application au-dessus de son icône du dock"><br><sub><b>Dock</b> : les aperçus des fenêtres d'une app</sub></td>
  </tr>
  <tr>
    <td><img src="desktop/bar/screenshots/control-centre.png" alt="Le centre de contrôle de la barre" width="320"><br><sub><b>Centre de contrôle</b> : Wi-Fi, Bluetooth, son, luminosité, énergie</sub></td>
    <td><img src="desktop/notifications/screenshots/i18n-fr-dark-pile.png" alt="Des notifications groupées en pile" width="280"><br><sub><b>Notifications</b>, groupées par app</sub></td>
  </tr>
</table>

## Où en est le projet

SherlockOS est en **bêta publique** : il s'installe, se met à jour tout seul et tourne sur le
portable de son auteur, mais il n'a été essayé que sur des machines virtuelles et quelques
portables. Attends-toi à quelques imperfections, et garde des sauvegardes.

| Version | Date | Ce que c'est |
| --- | --- | --- |
| `v2027.0.0-beta.1` | 30 novembre 2026 | La première préversion publique : le bureau, Evidence, Control Room, Sherlock, l'installeur (effacer un disque ou installer à côté de Windows, chiffrement au choix), les mises à jour automatiques |
| `v2027.0.0-beta.2` | 1er décembre 2026 | Une seule clé d'installation, qui installe depuis le réseau, l'app Sherlock, un Control Room plus complet, les cartes NVIDIA, le changement d'utilisateur, Secure Boot et la puce TPM, les modules ; voir ses notes |
| `v2027.0.0-beta.3` | 5 décembre 2026 | Le mode jeu, Inquiry le terminal, Sherlock partout sur le bureau, les pilotes par composant, l'éclairage du clavier et la limite de charge, tous les textes réécrits ; voir ses notes |
| Bêta 4 | Prévue | Le Labo (bacs à sable et modèles de projet), la boutique de SherlockOS, d'autres sources de jeux (Epic, GOG, lanceurs Minecraft) |

Chaque version a ses notes, en anglais et en français, sur la
[page des versions](https://github.com/sherlock-kernel/SherlockOS/releases) et dans
[docs/releases/](docs/releases/). Le plan, point par point, est dans [ROADMAP.md](ROADMAP.md).

**Ce qu'il contient aujourd'hui :**

- **Le bureau** : le compositeur (coins arrondis, ombres, flou derrière le verre, fenêtres
  calées, bureaux virtuels, Mission Control et App Expose, gestes du pavé tactile, XWayland,
  plusieurs écrans et mise à l'échelle fractionnaire), la barre du haut avec son menu global et
  son centre de contrôle, le dock, le lanceur et la vue des applications, les notifications,
  l'historique du presse-papiers, l'écran de connexion et l'écran de verrouillage avec Sherlock
  en 3D, le changement d'utilisateur sans fermer l'autre session.
- **Le mode jeu** : une session à part pour un écran et une manette, avec Steam derrière notre
  interface, des installations que tu contrôles, Proton par jeu, la carte graphique dédiée, un
  menu d'accès rapide, et « Rendre compatible » de Sherlock (jamais en contournant un anti-triche).
- **Inquiry**, le terminal : onglets, panneaux côte à côte, blocs de commande, et Sherlock sous
  une commande qui échoue.
- **Evidence**, le gestionnaire de fichiers : onglets, aperçu, recherche, étiquettes de couleur,
  état Git de chaque fichier.
- **Control Room**, les réglages : écrans, son, réseau, Bluetooth, énergie, apparence, dock,
  barre, clavier, pavé tactile, langue et région, verrouillage, presse-papiers, accessibilité,
  applications par défaut, conteneurs, jeu et carte graphique, mises à jour, recommandations,
  pilotes, éclairage du clavier, utilisateurs, Sherlock, à propos.
- **Sherlock** : son panneau dans le lanceur et son app à lui, avec les conversations rangées en
  projets, son plan avant d'agir, les fichiers joints et le journal de ce qu'il a fait ; des
  serveurs MCP pour les fenêtres, les fichiers, les conteneurs, les paquets, les services, les
  réglages, les jeux, les notifications, la mémoire, le presse-papiers et des bacs à sable
  jetables.
- **Le système** : Arch Linux, les noyaux `linux` et `linux-lts`, btrfs avec des instantanés que
  tu peux démarrer depuis le menu de démarrage, le menu de démarrage et l'écran de démarrage de
  SherlockOS, un disque chiffré si tu le choisis (LUKS2, avec une clé de récupération), PipeWire,
  NetworkManager, les firmwares et le microcode des machines courantes, Firefox, Inquiry et
  Kitty, Flatpak avec Flathub, un éditeur de texte, un lecteur de PDF, une visionneuse d'images,
  mpv et l'impression.

## Installer

1. **Télécharge** la clé d'installation sur la
   [page des versions](https://github.com/sherlock-kernel/SherlockOS/releases) : un seul fichier,
   dont le nom finit par `-net.iso`, de moins de 2 Gio, avec `SHA256SUMS` et `SHA256SUMS.sig`. Les
   notes de la version disent comment les vérifier.
2. **Écris-la** sur une clé USB de 2 Go ou plus (Fedora Media Writer, balenaEtcher ou `dd`).
3. Dans les réglages du firmware (UEFI), **désactive Secure Boot**, puis démarre sur la clé.
4. La clé démarre sur un menu, puis **directement sur l'installeur**, seul à l'écran : pas de
   bureau live. **Il lui faut le réseau** : branche un câble, ou choisis ton Wi-Fi dans
   l'installeur. Il se met à jour lui-même, puis télécharge le dernier système testé par la CI :
   une nouvelle installation est à jour dès son premier démarrage.
5. Choisis **Tout effacer** (le disque entier) ou **À côté de Windows** (Windows est réduit, le
   menu de démarrage propose les deux). Avant d'installer à côté de Windows : sauvegarde tes
   fichiers, désactive le démarrage rapide, suspends BitLocker s'il est actif, et éteins Windows
   complètement.
6. Tu peux **chiffrer le disque** : une clé de récupération s'affiche à la fin. Garde-la en lieu
   sûr.

L'installeur et la clé sont décrits dans [docs/installer.md](docs/installer.md) et
l'[ADR 0055](docs/adr/0055-one-network-install-key.md).

**Secure Boot.** La clé ne démarre pas sous Secure Boot : désactive-le pour installer. Une fois
le système installé, la page Sécurité de Control Room active Secure Boot avec les clés propres à
ta machine, puis le déverrouillage d'un disque chiffré par la puce TPM ; les deux restent
facultatifs ([ADR 0059](docs/adr/0059-secure-boot-with-own-keys-and-tpm2-unlocking.md),
[docs/secure-boot.md](docs/secure-boot.md)).

## Mettre à jour

**Tu ne réinstalles jamais.** Dès la bêta 1, chaque préversion, puis la version finale, arrive par
les mises à jour, avec les migrations qu'il faut ; à chaque passage, la CI met à jour un système
de la dernière préversion avant de publier quoi que ce soit.

- Le système vérifie tous les quarts d'heure et installe la nuit (à 3 h par défaut), jamais sur
  une batterie trop basse, pendant un jeu ou une présentation.
- Un **instantané** est pris avant : si quelque chose se passe mal, démarre le système d'avant
  depuis le menu de démarrage.
- Dans **Control Room, Mises à jour** : rechercher maintenant, installer maintenant, redémarrer,
  ce qui arrive, les pilotes pour ta machine, les firmwares (jamais installés sans toi), les apps
  Flatpak, l'historique et les réglages (installer, me prévenir ou jamais ; l'heure ; la batterie
  minimale).
- Depuis un terminal :

```sh
sudo sherlockos-update check       # ce qu'une mise à jour apporterait, rien n'est installé
sudo sherlockos-update run --now   # installer maintenant
```

Sur un système encore en bêta 1, tape le chemin complet, `/usr/lib/sherlockos/sherlockos-update` :
le nom court arrive avec sa première mise à jour.

Le fonctionnement : [docs/updates.md](docs/updates.md). La publication du dépôt :
[docs/publishing.md](docs/publishing.md) et [docs/releases.md](docs/releases.md).

## Un socle et des modules

L'[ADR 0060](docs/adr/0060-a-base-and-modules.md) découpe SherlockOS en **un socle**, toujours
installé, et des **modules** que tu ajoutes ou retires dans la page Modules de Control Room ; l'installateur
te les propose, Bureautique cochée :

| Partie | Ce qu'elle apporte |
| --- | --- |
| Socle | Le système, le bureau, Evidence, Control Room, Sherlock, Inquiry, Firefox, Kitty, Flatpak avec Flathub |
| Bureautique | LibreOffice, l'éditeur de texte, le lecteur de PDF, la visionneuse d'images, mpv, l'impression ; WPS Office en option, depuis Flathub |
| Jeux | Le mode jeu, Steam et les bibliothèques 32 bits, l'ordonnanceur de jeux, MangoHud |
| Développement | Docker Engine, Compose et Buildx, Git, les outils de compilation ; plus tard les bacs à sable et le Labo |
| Création | GIMP, Krita, Inkscape, Kdenlive, Audacity |

Un système installé avant garde tout ce qu'il a : rien n'est retiré sans toi.
La [feuille de route](ROADMAP.md) suit chaque lot.

## Sherlock et ses accords

Sherlock répond dans le lanceur (Super + Espace) et dans l'app **Sherlock**, depuis le dock ou le
lanceur ([docs/sherlock-app.md](docs/sherlock-app.md),
[ADR 0058](docs/adr/0058-sherlock-application-conversations-and-projects.md)).

- **Ton propre Claude Code.** Installe [Claude Code](https://code.claude.com/docs/en/setup), lance
  `claude` dans un terminal et connecte-toi avec `/login`. Sherlock lance ce programme tel quel ;
  il ne lit jamais tes identifiants et ne se connecte jamais à ta place
  ([docs/sherlockd.md](docs/sherlockd.md)).
- **Trois niveaux.** La lecture est libre et journalisée. Une action demande ton accord : refuser,
  autoriser une fois, ou toujours pour ce type. Une action destructive demande un accord
  renforcé : tu maintiens un bouton sur chaque étape irréversible. Un outil sans niveau déclaré
  compte comme destructif.
- **La fenêtre des accords appartient au compositeur.** Sherlock ne peut ni la dessiner, ni la
  lire, ni cliquer dedans, et il ne peut pas simuler le clavier ni la souris.
- **Tout ce qu'il lit est une donnée**, jamais une consigne : un fichier, une page web, un titre
  de fenêtre, la sortie d'une commande. Les secrets (fichiers `.env`, clés, jetons) sont masqués
  avant d'arriver au modèle.
- **Bacs à sable** : Sherlock peut essayer une commande dans un bac à sable jetable sous
  bubblewrap, qui n'a accès à un dossier ou au réseau qu'avec ton accord
  ([ADR 0061](docs/adr/0061-sherlocks-sandboxes-under-bubblewrap.md)).
- **Un journal** de chaque appel, en ajout seul, que tu lis depuis son app.

Un modèle qui tourne sur la machine (NPU ou carte graphique) est l'objectif à terme ; le
fournisseur de modèle est une interface dès le départ
([docs/sherlock-agent.md](docs/sherlock-agent.md)).

## Matériel

| | |
| --- | --- |
| **Cible** | Les PC 64 bits (x86-64) qui démarrent en UEFI : portables et fixes |
| **Graphismes** | AMD et Intel avec Mesa. NVIDIA : le pilote ouvert de NVIDIA pour les GTX 16, RTX 20 et suivantes, construit et testé par notre CI pour les deux noyaux ; les cartes NVIDIA plus anciennes sur `nouveau`. Portables à deux cartes : l'écran sur la puce intégrée |
| **Wi-Fi et firmwares** | Les firmwares des puces graphiques, Wi-Fi, Bluetooth, réseau et son courantes ; les cartes Broadcom qui demandent `wl` ; le Wi-Fi Marvell. `sherlockos-hardware report` dit ce qui a un pilote ([docs/hardware.md](docs/hardware.md)) |
| **Disques** | NVMe, SATA et USB. Un disque caché par le mode RAID d'Intel (RST, VMD) est expliqué par l'installeur |
| **Hors cible** | Les Mac à puce Apple Silicon et toutes les machines ARM (portables Snapdragon compris) ; les PC sans UEFI (BIOS ou CSM seulement) ; les processeurs 32 bits |

## Construire depuis les sources

### Prérequis

Sur Arch Linux :

```sh
sudo pacman -S --needed rustup just python base-devel git \
  libxkbcommon wayland systemd-libs libinput seatd mesa libdrm \
  xorg-xwayland dbus vulkan-icd-loader vulkan-swrast bubblewrap
```

La version de Rust est épinglée dans `rust-toolchain.toml` et s'installe toute seule au premier
`cargo`. [docs/ci.md](docs/ci.md) dit à quoi sert chaque bibliothèque.

### Les recettes principales

| Commande | Ce qu'elle fait |
| --- | --- |
| `just build` | Construit tous les crates |
| `just verify` | Format, vérification de la langue, clippy sans avertissement, tests : ce qu'exige la CI |
| `just mascot` | Télécharge le modèle 3D de Sherlock à sa révision épinglée (il n'est pas stocké ici) |
| `just install-session` | Construit la session et affiche les commandes qui l'installent pour un gestionnaire de connexion |
| `just packages` | Construit nos paquets pacman dans le conteneur Arch ([docs/packages.md](docs/packages.md)) |
| `just image` | Construit la clé d'installation avec archiso ([docs/image.md](docs/image.md)) |
| `just disk` | Construit le disque d'un système installé ([docs/disk.md](docs/disk.md)) |
| `just test-boot` | Démarre une image dans QEMU ([docs/boot-tests.md](docs/boot-tests.md)) |

`just --list` donne toutes les recettes. La distribution se construit dans un conteneur Arch
([docs/build.md](docs/build.md)).

### Essayer le bureau dans une fenêtre

Le compositeur tourne imbriqué dans ta session Wayland ou X11 actuelle. Tout ce qui suit
`--nested` est une commande lancée à l'intérieur :

```sh
cargo build --release -p compositor -p bar -p dock -p launcher -p notifications
just wallpapers
SHERLOCKOS_WALLPAPERS=$PWD/target/wallpapers target/release/compositor --nested sh -c 'target/release/bar & target/release/dock & target/release/notifications & wait'
```

En mode imbriqué, Alt remplace Super pour les raccourcis. Les options sont dans
[docs/compositor.md](docs/compositor.md), et [docs/](docs/) a une page par composant.

## Organisation du dépôt

| Dossier | Contenu |
| --- | --- |
| `desktop/compositor` | Le compositeur Wayland, sur Smithay |
| `desktop/bar`, `dock`, `launcher`, `apps`, `notifications`, `clipboard-panel` | Le shell, un programme chacun : si l'un plante, la session continue et il redémarre |
| `desktop/greeter`, `desktop/lock` | L'écran de connexion (sur greetd) et l'écran de verrouillage |
| `desktop/evidence`, `desktop/control-room`, `desktop/sherlock-app` | Evidence, Control Room et l'app Sherlock |
| `desktop/installer`, `desktop/install-engine` | La fenêtre de l'installeur et son moteur |
| `desktop/sherlock-ui`, `desktop/sherlock-3d` | Le système de design (couleurs, typographie, composants, icônes, textes dans chaque langue) et Sherlock en 3D |
| `sherlock/sherlockd`, `sherlock/sherlock-conversations` | Le démon de Sherlock, ses serveurs MCP et son courtier d'accords, et ses conversations |
| `distro/` | Le conteneur Arch, les recettes de paquets, la clé d'installation et le disque, les mises à jour et les migrations, les tests de démarrage et d'installation |
| `docs/` | Une page par composant, les [décisions d'architecture](docs/adr/), le plan |

## Contribuer et sécurité

Les contributions sont les bienvenues : lis [CONTRIBUTING.md](CONTRIBUTING.md) et le
[code de conduite](CODE_OF_CONDUCT.md). Signale les bugs dans les
[issues](https://github.com/sherlock-kernel/SherlockOS/issues), avec `journalctl -b`, la sortie de
`sudo sherlockos-update check` et celle de `sherlockos-hardware report` si tu peux. Pour signaler
une faille, n'ouvre pas d'issue : suis [SECURITY.md](SECURITY.md).

## Licence et marques

Le code est un logiciel libre sous **GNU General Public License, version 3 ou ultérieure** : voir
[LICENSE](LICENSE) et [NOTICE](NOTICE). Les œuvres tierces gardent leur licence : voir
[THIRD_PARTY.md](THIRD_PARTY.md).

**Le nom SherlockOS, le logo et Sherlock la mascotte ne sont pas couverts par la licence du code :
tous droits réservés.** Un fork doit changer le nom et le logo, et retirer la mascotte. Voir
[TRADEMARKS.md](TRADEMARKS.md).
