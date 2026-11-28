# ADR 0013 : L'éditeur, le navigateur et le moteur de terminal sont empaquetés

- Statut : accepté ; amendé par l'ADR 0040 (`0040-arch-linux-base.md`, proposé) : « empaqueté »
  veut dire pris dans les dépôts d'Arch Linux
- Date : 2026-11-24
- Lot : plan, tableau « Décisions figées »

## Contexte

Un éditeur de code, un navigateur et un émulateur de terminal complets représentent chacun des années de travail. Ils ne servent pas l'objectif de la 0.1.

## Décision

On empaquette un éditeur et un navigateur existants. Le terminal a une interface maison, mais son moteur d'émulation est repris d'un projet existant.

## Conséquences

- La fenêtre Éditeur du design est une illustration, pas un lot.
- Le lot L-15 choisit le moteur d'émulation et le justifie.

## Ce qui ferait changer d'avis

- Aucun moteur d'émulation existant ne permet les blocs de commandes et l'invite à segments de la planche Terminal.

## Amendement (lot Q-34, 2026-11-28, ADR 0040 proposé)

La base étant Arch Linux, l'éditeur et le navigateur sont les paquets des dépôts d'Arch,
installés par l'image ou l'installeur : on n'écrit pas leur recette. Le moteur d'émulation du
terminal reste une bibliothèque reprise d'un projet existant (L-15). Détails :
`0040-arch-linux-base.md`.
