# The steps of Sherlock's work (lot A-31), one short line each, in his application and in the
# launcher's panel: what he does, in the first person. Each value between braces is a value of
# the call, never words of the model.

## The state of a line, when its icon is not enough.
sherlock-steps-waiting = Waiting for your permission
sherlock-steps-refused = Refused
sherlock-steps-failed = Did not work
sherlock-steps-stopped = Interrupted

## One line per tool of Sherlock's servers.
sherlock-step-unknown-tool = I use the tool { $tool }
sherlock-step-dossiers-autorises = I look at the folders you opened to me
sherlock-step-lister-dossier = I look inside { $chemin }
sherlock-step-lire-fichier = I read { $chemin }
sherlock-step-chercher-fichiers = I look for { $motif } in { $chemin }
sherlock-step-creer-dossier = I create the folder { $chemin }
sherlock-step-creer-fichier = I create the file { $chemin }
sherlock-step-ecrire-fichier = I write to { $chemin }
sherlock-step-renommer = I rename { $chemin } to { $nouveau_nom }
sherlock-step-deplacer = I move { $chemin } to { $destination }
sherlock-step-copier = I copy { $chemin } to { $destination }
sherlock-step-mettre-a-la-corbeille = I move { $chemin } to the trash
sherlock-step-supprimer-definitivement = I delete { $chemin } for good
sherlock-step-lister-lanceurs = I look for your game launchers
sherlock-step-lister-jeux = I look at your installed games
sherlock-step-etat-graphique = I look at the graphics card
sherlock-step-journal-proton = I read the Proton log of { $jeu }
sherlock-step-lancer-jeu = I start { $nom }
sherlock-step-diagnostiquer-jeu = I look for why { $jeu } does not work
sherlock-step-corriger-jeu = I fix { $nom }
sherlock-step-refaire-prefixe-jeu = I make a new prefix for { $nom }
sherlock-step-lister-unites = I look at the machine's services
sherlock-step-etat-unite = I look at the service { $unite }
sherlock-step-journal-unite = I read the log of { $unite }
sherlock-step-demarrer-unite-utilisateur = I start { $unite }
sherlock-step-arreter-unite-utilisateur = I stop { $unite }
sherlock-step-redemarrer-unite-utilisateur = I restart { $unite }
sherlock-step-demarrer-unite-systeme = I start the system service { $unite }
sherlock-step-arreter-unite-systeme = I stop the system service { $unite }
sherlock-step-redemarrer-unite-systeme = I restart the system service { $unite }
sherlock-step-lister-conteneurs = I look at your containers
sherlock-step-lister-images = I look at your Docker images
sherlock-step-lister-projets-compose = I look at your Compose projects
sherlock-step-etat-conteneur = I look at the container { $conteneur }
sherlock-step-journaux-conteneur = I read the logs of { $conteneur }
sherlock-step-demarrer-conteneur = I start { $conteneur }
sherlock-step-arreter-conteneur = I stop { $conteneur }
sherlock-step-redemarrer-conteneur = I restart { $conteneur }
sherlock-step-demarrer-service = I start the service { $service }
sherlock-step-arreter-service = I stop the service { $service }
sherlock-step-redemarrer-service = I restart the service { $service }
sherlock-step-supprimer-conteneur = I delete the container { $conteneur }
sherlock-step-supprimer-image = I delete the image { $image }
sherlock-step-supprimer-volume = I delete the volume { $volume }
sherlock-step-lire-notifications = I read your latest notifications
sherlock-step-envoyer-notification = I send you a notification
sherlock-step-lister-paquets-installes = I look at the installed packages
sherlock-step-chercher-paquets = I look for packages: { $texte }
sherlock-step-details-paquet = I look at the package { $paquet }
sherlock-step-mises-a-jour-disponibles = I look for updates
sherlock-step-planifier-installation = I prepare the installation of { $paquets }
sherlock-step-planifier-suppression = I prepare the removal of { $paquets }
sherlock-step-planifier-mise-a-jour = I prepare the update
sherlock-step-appliquer-plan = I apply the package plan
sherlock-step-lister-fenetres = I look at your windows
sherlock-step-activer-fenetre = I bring the window { $fenetre } to the front
sherlock-step-agrandir-fenetre = I maximize the window { $fenetre }
sherlock-step-reduire-fenetre = I minimize the window { $fenetre }
sherlock-step-caler-fenetre = I snap the window { $fenetre } to the { $cote ->
        [left] left
       *[other] right
    }
sherlock-step-deplacer-vers-bureau = I send the window { $fenetre } to desktop { $bureau }
sherlock-step-deplacer-vers-ecran = I send the window { $fenetre } to the screen { $ecran }
sherlock-step-ranger-fenetres = I arrange your windows
sherlock-step-fermer-fenetre = I close the window { $fenetre }
sherlock-step-lire-reglages = I look at the { $domaine } settings
sherlock-step-changer-reglage = I change the setting { $reglage }
sherlock-step-changer-reglage-de-securite = I change the security setting { $reglage }
sherlock-step-regler-son = I set the volume of the { $appareil ->
        [micro] microphone
       *[other] sound
    }
sherlock-step-choisir-appareil-son = I choose { $nom } as the { $appareil ->
        [micro] microphone
       *[other] sound output
    }
sherlock-step-activer-wifi = I turn Wi-Fi { $actif ->
        [true] on
       *[other] off
    }
sherlock-step-activer-bluetooth = I turn Bluetooth { $actif ->
        [true] on
       *[other] off
    }
sherlock-step-oublier-reseau = I forget the network { $ssid }
sherlock-step-lire-memoire = I read back what you asked me to remember
sherlock-step-retenir = I remember: { $phrase }
sherlock-step-lire-presse-papiers = I read what you copied
sherlock-step-chercher-presse-papiers = I look for { $texte } in what you copied
sherlock-step-lister-bacs = I look at my sandboxes
sherlock-step-creer-bac = I create a sandbox
sherlock-step-donner-dossier-bac = I give { $projet } to the sandbox { $bac }
sherlock-step-donner-reseau-bac = I open the network to the sandbox { $bac }
sherlock-step-executer-dans-bac = I run { $commande } in the sandbox
sherlock-step-executer-dans-bac-ouvert = I run { $commande } in the sandbox
sherlock-step-lire-fichier-bac = I read { $chemin } in the sandbox
sherlock-step-ecrire-fichier-bac = I write { $chemin } in the sandbox
sherlock-step-jeter-bac = I throw away the sandbox { $bac }
sherlock-step-etat-systeme = I look at the state of the machine
sherlock-step-lister-processus = I look at the programs running
sherlock-step-arreter-processus = I stop the program { $nom }
