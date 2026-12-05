# The steps of Sherlock's work (lot A-31), one short line each, in his application and in the
# launcher's panel: what he does, in the first person. Each value between braces is a value of
# the call, never words of the model.

## The state of a line, when its icon is not enough.
sherlock-steps-waiting = Attend ton accord
sherlock-steps-refused = Refusée
sherlock-steps-failed = N'a pas abouti
sherlock-steps-stopped = Interrompue

## One line per tool of Sherlock's servers.
sherlock-step-unknown-tool = J'utilise l'outil { $tool }
sherlock-step-dossiers-autorises = Je regarde les dossiers que tu m'as ouverts
sherlock-step-lister-dossier = Je regarde ce que contient { $chemin }
sherlock-step-lire-fichier = Je lis { $chemin }
sherlock-step-chercher-fichiers = Je cherche { $motif } dans { $chemin }
sherlock-step-creer-dossier = Je crée le dossier { $chemin }
sherlock-step-creer-fichier = Je crée le fichier { $chemin }
sherlock-step-ecrire-fichier = J'écris dans { $chemin }
sherlock-step-renommer = Je renomme { $chemin } en { $nouveau_nom }
sherlock-step-deplacer = Je déplace { $chemin } vers { $destination }
sherlock-step-copier = Je copie { $chemin } vers { $destination }
sherlock-step-mettre-a-la-corbeille = Je mets { $chemin } à la corbeille
sherlock-step-supprimer-definitivement = Je supprime { $chemin } définitivement
sherlock-step-lister-lanceurs = Je cherche tes lanceurs de jeux
sherlock-step-lister-jeux = Je regarde tes jeux installés
sherlock-step-etat-graphique = Je regarde la carte graphique
sherlock-step-journal-proton = Je lis le journal Proton de { $jeu }
sherlock-step-lancer-jeu = Je lance { $nom }
sherlock-step-diagnostiquer-jeu = Je cherche pourquoi { $jeu } ne marche pas
sherlock-step-corriger-jeu = Je corrige { $nom }
sherlock-step-refaire-prefixe-jeu = Je refais le préfixe de { $nom }
sherlock-step-lister-unites = Je regarde les services de la machine
sherlock-step-etat-unite = Je regarde le service { $unite }
sherlock-step-journal-unite = Je lis le journal de { $unite }
sherlock-step-demarrer-unite-utilisateur = Je démarre { $unite }
sherlock-step-arreter-unite-utilisateur = J'arrête { $unite }
sherlock-step-redemarrer-unite-utilisateur = Je redémarre { $unite }
sherlock-step-demarrer-unite-systeme = Je démarre le service système { $unite }
sherlock-step-arreter-unite-systeme = J'arrête le service système { $unite }
sherlock-step-redemarrer-unite-systeme = Je redémarre le service système { $unite }
sherlock-step-lister-conteneurs = Je regarde tes conteneurs
sherlock-step-lister-images = Je regarde tes images Docker
sherlock-step-lister-projets-compose = Je regarde tes projets Compose
sherlock-step-etat-conteneur = Je regarde le conteneur { $conteneur }
sherlock-step-journaux-conteneur = Je lis les journaux de { $conteneur }
sherlock-step-demarrer-conteneur = Je démarre { $conteneur }
sherlock-step-arreter-conteneur = J'arrête { $conteneur }
sherlock-step-redemarrer-conteneur = Je relance { $conteneur }
sherlock-step-demarrer-service = Je démarre le service { $service }
sherlock-step-arreter-service = J'arrête le service { $service }
sherlock-step-redemarrer-service = Je relance le service { $service }
sherlock-step-supprimer-conteneur = Je supprime le conteneur { $conteneur }
sherlock-step-supprimer-image = Je supprime l'image { $image }
sherlock-step-supprimer-volume = Je supprime le volume { $volume }
sherlock-step-lire-notifications = Je lis tes dernières notifications
sherlock-step-envoyer-notification = Je t'envoie une notification
sherlock-step-lister-paquets-installes = Je regarde les paquets installés
sherlock-step-chercher-paquets = Je cherche des paquets : { $texte }
sherlock-step-details-paquet = Je regarde le paquet { $paquet }
sherlock-step-mises-a-jour-disponibles = Je cherche les mises à jour
sherlock-step-planifier-installation = Je prépare l'installation de { $paquets }
sherlock-step-planifier-suppression = Je prépare la suppression de { $paquets }
sherlock-step-planifier-mise-a-jour = Je prépare la mise à jour
sherlock-step-appliquer-plan = J'applique le plan de paquets
sherlock-step-lister-fenetres = Je regarde tes fenêtres
sherlock-step-activer-fenetre = Je mets la fenêtre { $fenetre } au premier plan
sherlock-step-agrandir-fenetre = J'agrandis la fenêtre { $fenetre }
sherlock-step-reduire-fenetre = Je réduis la fenêtre { $fenetre }
sherlock-step-caler-fenetre = Je cale la fenêtre { $fenetre } { $cote ->
        [left] à gauche
       *[other] à droite
    }
sherlock-step-deplacer-vers-bureau = J'envoie la fenêtre { $fenetre } sur le bureau { $bureau }
sherlock-step-deplacer-vers-ecran = J'envoie la fenêtre { $fenetre } sur l'écran { $ecran }
sherlock-step-ranger-fenetres = Je range tes fenêtres
sherlock-step-fermer-fenetre = Je ferme la fenêtre { $fenetre }
sherlock-step-lire-reglages = Je regarde les réglages { $domaine }
sherlock-step-changer-reglage = Je change le réglage { $reglage }
sherlock-step-changer-reglage-de-securite = Je change le réglage de sécurité { $reglage }
sherlock-step-regler-son = Je règle le volume { $appareil ->
        [micro] du micro
       *[other] du son
    }
sherlock-step-choisir-appareil-son = Je choisis { $nom } { $appareil ->
        [micro] comme micro
       *[other] comme sortie son
    }
sherlock-step-activer-wifi = { $actif ->
        [true] J'allume
       *[other] J'éteins
    } le Wi-Fi
sherlock-step-activer-bluetooth = { $actif ->
        [true] J'allume
       *[other] J'éteins
    } le Bluetooth
sherlock-step-oublier-reseau = J'oublie le réseau { $ssid }
sherlock-step-lire-memoire = Je relis ce que tu m'as demandé de retenir
sherlock-step-retenir = Je retiens : { $phrase }
sherlock-step-lire-presse-papiers = Je lis ce que tu as copié
sherlock-step-chercher-presse-papiers = Je cherche { $texte } dans ce que tu as copié
sherlock-step-lister-bacs = Je regarde mes bacs à sable
sherlock-step-creer-bac = Je crée un bac à sable
sherlock-step-donner-dossier-bac = Je donne { $projet } au bac à sable { $bac }
sherlock-step-donner-reseau-bac = J'ouvre le réseau au bac à sable { $bac }
sherlock-step-executer-dans-bac = J'exécute { $commande } dans le bac à sable
sherlock-step-executer-dans-bac-ouvert = J'exécute { $commande } dans le bac à sable
sherlock-step-lire-fichier-bac = Je lis { $chemin } dans le bac à sable
sherlock-step-ecrire-fichier-bac = J'écris { $chemin } dans le bac à sable
sherlock-step-jeter-bac = Je jette le bac à sable { $bac }
sherlock-step-etat-systeme = Je regarde l'état de la machine
sherlock-step-lister-processus = Je regarde les programmes qui tournent
sherlock-step-arreter-processus = J'arrête le programme { $nom }
