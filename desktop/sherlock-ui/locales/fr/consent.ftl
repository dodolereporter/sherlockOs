# Texts of Sherlock's consent window (lot A-21b). French is the reference language: the user
# is addressed as « tu ».

consent-unknown-tool = Utiliser l'outil { $tool }
consent-title = Sherlock voudrait…
consent-summary = { $steps ->
    [one] Une étape
   *[other] { $steps } étapes
}{ $irreversible ->
    [0] {""}
    [one] { $steps ->
        [one] , irréversible
       *[other] , dont une irréversible
    }
   *[other] , dont { $irreversible } irréversibles
}
consent-allow = Autoriser
consent-deny = Refuser
consent-hold = Maintenir
consent-approved = Accord donné
consent-details = Détails
consent-read-only = Lecture seule
consent-irreversible = Irréversible
consent-hint-action = Cette action modifie ton système.
consent-hint-destructive = Maintiens « Autoriser » une seconde et demie pour confirmer.
consent-hint-plan = « Autoriser » accepte tout le plan.
consent-hint-plan-hold = Maintiens « Maintenir » sur chaque étape irréversible, puis « Autoriser ».

## One sentence per tool of Sherlock's servers: each value between braces is shown in its
## own pill, never as words.
consent-dossiers-autorises = Voir les dossiers que tu m'as autorisés
consent-lister-dossier = Regarder ce que contient { $chemin }
consent-lire-fichier = Lire { $chemin }
consent-chercher-fichiers = Chercher { $motif } dans { $chemin }
consent-creer-dossier = Créer le dossier { $chemin }
consent-creer-fichier = Créer le fichier { $chemin }
consent-ecrire-fichier = Remplacer le contenu de { $chemin }
consent-renommer = Renommer { $chemin } en { $nouveau_nom }
consent-deplacer = Déplacer { $chemin } vers { $destination }
consent-copier = Copier { $chemin } vers { $destination }
consent-mettre-a-la-corbeille = Mettre { $chemin } dans la Corbeille
consent-supprimer-definitivement = Supprimer { $chemin } définitivement
consent-lister-lanceurs = Voir tes lanceurs de jeux
consent-lister-jeux = Voir tes jeux installés
consent-etat-graphique = Voir l'état de la carte graphique
consent-journal-proton = Lire le journal Proton de { $jeu }
consent-lancer-jeu = Lancer { $nom }
consent-diagnostiquer-jeu = Chercher pourquoi { $jeu } ne marche pas
consent-corriger-jeu = Corriger { $nom } : { $correctif }
consent-refaire-prefixe-jeu = Mettre de côté le préfixe de { $nom } et en refaire un
consent-lister-unites = Voir les services de l'ordinateur
consent-etat-unite = Voir l'état du service { $unite }
consent-journal-unite = Lire le journal du service { $unite }
consent-demarrer-unite-utilisateur = Démarrer ton service { $unite }
consent-arreter-unite-utilisateur = Arrêter ton service { $unite }
consent-redemarrer-unite-utilisateur = Redémarrer ton service { $unite }
consent-demarrer-unite-systeme = Démarrer le service système { $unite }
consent-arreter-unite-systeme = Arrêter le service système { $unite }
consent-redemarrer-unite-systeme = Redémarrer le service système { $unite }
consent-lister-conteneurs = Voir tes conteneurs
consent-lister-images = Voir tes images Docker
consent-lister-projets-compose = Voir tes projets Compose
consent-etat-conteneur = Voir l'état du conteneur { $conteneur }
consent-journaux-conteneur = Lire les journaux du conteneur { $conteneur }
consent-demarrer-conteneur = Démarrer le conteneur { $conteneur }
consent-arreter-conteneur = Arrêter le conteneur { $conteneur }
consent-redemarrer-conteneur = Redémarrer le conteneur { $conteneur }
consent-demarrer-service = Démarrer le service { $service } du projet { $projet }
consent-arreter-service = Arrêter le service { $service } du projet { $projet }
consent-redemarrer-service = Redémarrer le service { $service } du projet { $projet }
consent-supprimer-conteneur = Supprimer le conteneur { $conteneur }
consent-supprimer-image = Supprimer l'image { $image }
consent-supprimer-volume = Supprimer le volume { $volume } et ses données
consent-lire-notifications = Lire tes dernières notifications
consent-envoyer-notification = T'envoyer la notification { $titre } : { $texte }
consent-lister-paquets-installes = Voir les paquets installés
consent-chercher-paquets = Chercher des paquets : { $texte }
consent-details-paquet = Voir le détail du paquet { $paquet }
consent-mises-a-jour-disponibles = Voir les mises à jour disponibles
consent-planifier-installation = Préparer l'installation de { $paquets }
consent-planifier-suppression = Préparer la suppression de { $paquets }
consent-planifier-mise-a-jour = Préparer la mise à jour des paquets
consent-appliquer-plan = Appliquer le plan de paquets préparé { $plan }
consent-lister-fenetres = Voir tes fenêtres ouvertes
consent-activer-fenetre = Mettre la fenêtre { $fenetre } au premier plan
consent-agrandir-fenetre = Agrandir la fenêtre { $fenetre }
consent-reduire-fenetre = Réduire la fenêtre { $fenetre }
consent-caler-fenetre = Caler la fenêtre { $fenetre } { $cote ->
        [left] à gauche
       *[other] à droite
    }
consent-deplacer-vers-bureau = Déplacer la fenêtre { $fenetre } vers le bureau virtuel { $bureau }
consent-deplacer-vers-ecran = Déplacer la fenêtre { $fenetre } vers l'écran { $ecran }
consent-ranger-fenetres = Ranger tes fenêtres
consent-fermer-fenetre = Fermer la fenêtre { $fenetre }
consent-lire-reglages = Lire les réglages { $domaine }
consent-changer-reglage = Régler { $reglage } ({ $domaine }) sur { $valeur }
consent-changer-reglage-de-securite = Régler { $reglage } ({ $domaine }) sur { $valeur }, un réglage de sécurité
consent-regler-son = Régler le volume { $appareil ->
        [micro] du micro
       *[other] de la sortie son
    }
consent-choisir-appareil-son = Utiliser { $nom } { $appareil ->
        [micro] comme micro
       *[other] comme sortie son
    }
consent-activer-wifi = { $actif ->
        [true] Allumer
       *[other] Éteindre
    } le Wi-Fi
consent-activer-bluetooth = { $actif ->
        [true] Allumer
       *[other] Éteindre
    } le Bluetooth
consent-oublier-reseau = Oublier le réseau Wi-Fi { $ssid } et son mot de passe
consent-lire-memoire = Relire ce que tu m'as demandé de retenir
consent-retenir = { $portee ->
        [projet] Retenir pour ce projet
        [general] Retenir pour toutes les conversations
       *[other] Retenir
    } : { $phrase }
consent-lire-presse-papiers = Lire les derniers éléments que tu as copiés
consent-chercher-presse-papiers = Chercher { $texte } dans ce que tu as copié
consent-lister-bacs = Lister les bacs à sable de Sherlock
consent-creer-bac = Créer un bac à sable fermé, sans réseau ni dossier à toi
consent-donner-dossier-bac = Donner ton dossier { $projet } au bac à sable { $bac }, { $ecriture ->
        [true] qu'il pourra modifier
       *[other] en lecture seule
    }
consent-donner-reseau-bac = Donner Internet et le réseau de l'ordinateur au bac à sable { $bac }
consent-executer-dans-bac = Exécuter { $commande } dans le bac à sable fermé { $bac }
consent-executer-dans-bac-ouvert = Exécuter { $commande } dans le bac à sable { $bac }, qui a ton dossier ou le réseau
consent-lire-fichier-bac = Lire { $chemin } dans le bac à sable { $bac }
consent-ecrire-fichier-bac = Écrire { $chemin } dans le bac à sable { $bac }
consent-jeter-bac = Supprimer le bac à sable { $bac }
consent-etat-systeme = Voir l'état de la machine : mémoire, batteries, espace libre
consent-lister-processus = Voir les programmes qui tournent
consent-arreter-processus = Arrêter le programme { $nom } (n° { $pid }) : ce qu'il n'a pas enregistré peut être perdu
