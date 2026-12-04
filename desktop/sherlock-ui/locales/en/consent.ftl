# Texts of Sherlock's consent window (lot A-21b). Plain, warm and direct English, sentence case.

consent-unknown-tool = Use the tool { $tool }
consent-title = Sherlock would like to…
consent-summary = { $steps ->
    [one] One step
   *[other] { $steps } steps
}{ $irreversible ->
    [0] {""}
    [one] { $steps ->
        [one] , which can't be undone
       *[other] , one of which can't be undone
    }
   *[other] , { $irreversible } of which can't be undone
}
consent-allow = Allow
consent-deny = Deny
consent-hold = Hold
consent-approved = Approved
consent-details = Details
consent-read-only = Read only
consent-irreversible = Can't be undone
consent-hint-action = This action changes your system.
consent-hint-destructive = Hold “Allow” for a second and a half to confirm.
consent-hint-plan = “Allow” accepts the whole plan.
consent-hint-plan-hold = Hold “Hold” on each step that can't be undone, then “Allow”.

## One sentence per tool of Sherlock's servers: each value between braces is shown in its
## own pill, never as words.
consent-dossiers-autorises = See the folders you allowed
consent-lister-dossier = Look at what's in { $chemin }
consent-lire-fichier = Read { $chemin }
consent-chercher-fichiers = Search for { $motif } in { $chemin }
consent-creer-dossier = Create the folder { $chemin }
consent-creer-fichier = Create the file { $chemin }
consent-ecrire-fichier = Replace the contents of { $chemin }
consent-renommer = Rename { $chemin } to { $nouveau_nom }
consent-deplacer = Move { $chemin } to { $destination }
consent-copier = Copy { $chemin } to { $destination }
consent-mettre-a-la-corbeille = Move { $chemin } to the Trash
consent-supprimer-definitivement = Delete { $chemin } for good
consent-lister-lanceurs = See your game launchers
consent-lister-jeux = See your installed games
consent-etat-graphique = See the graphics card's state
consent-journal-proton = Read the Proton log of { $jeu }
consent-lancer-jeu = Launch { $nom }
consent-diagnostiquer-jeu = Find out why { $jeu } does not work
consent-corriger-jeu = Fix { $nom }: { $correctif }
consent-refaire-prefixe-jeu = Put the prefix of { $nom } aside and make a new one
consent-lister-unites = See the computer's services
consent-etat-unite = See the state of the service { $unite }
consent-journal-unite = Read the log of the service { $unite }
consent-demarrer-unite-utilisateur = Start your service { $unite }
consent-arreter-unite-utilisateur = Stop your service { $unite }
consent-redemarrer-unite-utilisateur = Restart your service { $unite }
consent-demarrer-unite-systeme = Start the system service { $unite }
consent-arreter-unite-systeme = Stop the system service { $unite }
consent-redemarrer-unite-systeme = Restart the system service { $unite }
consent-lister-conteneurs = See your containers
consent-lister-images = See your Docker images
consent-lister-projets-compose = See your Compose projects
consent-etat-conteneur = See the state of the container { $conteneur }
consent-journaux-conteneur = Read the logs of the container { $conteneur }
consent-demarrer-conteneur = Start the container { $conteneur }
consent-arreter-conteneur = Stop the container { $conteneur }
consent-redemarrer-conteneur = Restart the container { $conteneur }
consent-demarrer-service = Start the service { $service } of the project { $projet }
consent-arreter-service = Stop the service { $service } of the project { $projet }
consent-redemarrer-service = Restart the service { $service } of the project { $projet }
consent-supprimer-conteneur = Delete the container { $conteneur }
consent-supprimer-image = Delete the image { $image }
consent-supprimer-volume = Delete the volume { $volume } and its data
consent-lire-notifications = Read your latest notifications
consent-envoyer-notification = Send you the notification { $titre }: { $texte }
consent-lister-paquets-installes = See the installed packages
consent-chercher-paquets = Search for packages: { $texte }
consent-details-paquet = See the details of the package { $paquet }
consent-mises-a-jour-disponibles = See the available updates
consent-planifier-installation = Prepare installing { $paquets }
consent-planifier-suppression = Prepare removing { $paquets }
consent-planifier-mise-a-jour = Prepare updating the packages
consent-appliquer-plan = Apply the prepared package plan { $plan }
consent-lister-fenetres = See your open windows
consent-activer-fenetre = Bring the window { $fenetre } to the front
consent-agrandir-fenetre = Maximize the window { $fenetre }
consent-reduire-fenetre = Minimize the window { $fenetre }
consent-caler-fenetre = Snap the window { $fenetre } to the { $cote ->
        [left] left
       *[other] right
    }
consent-deplacer-vers-bureau = Move the window { $fenetre } to the desktop { $bureau }
consent-deplacer-vers-ecran = Move the window { $fenetre } to the screen { $ecran }
consent-ranger-fenetres = Tidy up your windows
consent-fermer-fenetre = Close the window { $fenetre }
consent-lire-reglages = Read the { $domaine } settings
consent-changer-reglage = Set { $reglage } ({ $domaine }) to { $valeur }
consent-changer-reglage-de-securite = Set { $reglage } ({ $domaine }) to { $valeur }, a security setting
consent-regler-son = Set the volume of the { $appareil ->
        [micro] microphone
       *[other] sound output
    }
consent-choisir-appareil-son = Use { $nom } as the { $appareil ->
        [micro] microphone
       *[other] sound output
    }
consent-activer-wifi = Turn Wi-Fi { $actif ->
        [true] on
       *[other] off
    }
consent-activer-bluetooth = Turn Bluetooth { $actif ->
        [true] on
       *[other] off
    }
consent-oublier-reseau = Forget the Wi-Fi network { $ssid } and its password
consent-lire-memoire = Read back what you asked me to remember
consent-retenir = { $portee ->
        [projet] Remember for this project
        [general] Remember for every conversation
       *[other] Remember
    }: { $phrase }
consent-lire-presse-papiers = Read the last things you copied
consent-chercher-presse-papiers = Search for { $texte } in what you copied
consent-lister-bacs = List Sherlock's sandboxes
consent-creer-bac = Create a closed sandbox, without the network or any folder of yours
consent-donner-dossier-bac = Give your folder { $projet } to the sandbox { $bac }, { $ecriture ->
        [true] which it may change
       *[other] read only
    }
consent-donner-reseau-bac = Give the Internet and the machine's network to the sandbox { $bac }
consent-executer-dans-bac = Run { $commande } in the closed sandbox { $bac }
consent-executer-dans-bac-ouvert = Run { $commande } in the sandbox { $bac }, which has your folder or the network
consent-lire-fichier-bac = Read { $chemin } in the sandbox { $bac }
consent-ecrire-fichier-bac = Write { $chemin } in the sandbox { $bac }
consent-jeter-bac = Throw away the sandbox { $bac }
consent-etat-systeme = See the state of the machine: memory, batteries, free space
consent-lister-processus = See the programs running
consent-arreter-processus = Stop the program { $nom } (no. { $pid }): what it did not save may be lost
