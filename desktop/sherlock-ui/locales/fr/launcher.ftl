# The texts of the launcher and of its panel « Demande à Sherlock » (lot I-03). French is the
# reference language: the user is addressed as « tu ».

launcher-placeholder = Rechercher ou lancer
launcher-key-escape = Échap
launcher-key-enter = Entrée
launcher-applications = Applications
launcher-nothing = Aucun résultat
launcher-calculator = Calculatrice
launcher-system = Système
launcher-files = Fichiers
launcher-sherlock = Sherlock
launcher-copy = Entrée pour copier le résultat
launcher-copied = Copié
# The words that find a system command: folded, without accents, separated by spaces. The
# English ones stay, as before the translation.
launcher-lock = Verrouiller
launcher-lock-line = Verrouille ta session
launcher-lock-words = verrouiller verrou lock
launcher-log-out = Se déconnecter
launcher-log-out-line = Ferme ta session
launcher-log-out-words = deconnexion deconnecter logout quitter
launcher-reboot = Redémarrer
launcher-reboot-line = Redémarre l'ordinateur
launcher-reboot-words = redemarrer reboot restart
launcher-power-off = Éteindre
launcher-power-off-line = Éteins l'ordinateur
launcher-power-off-words = eteindre arreter shutdown poweroff
launcher-game-mode = Mode jeu
launcher-game-mode-line = Tes fenêtres ouvertes vont se fermer.
launcher-game-mode-words = jeu jeux game games steam gaming
launcher-confirm = Appuie encore sur Entrée pour confirmer
launcher-home = Dossier personnel
launcher-ask = Demander à Sherlock
launcher-ask-line = Tab pour envoyer la recherche à Sherlock
launcher-soon = Bientôt

## The panel « Demande à Sherlock »

launcher-sherlock-title = Demande à Sherlock
launcher-sherlock-subtitle = Sherlock agit sur le système et te demande ton accord avant toute modification.
launcher-sherlock-field = Ta demande
launcher-sherlock-empty = Pose ta question à Sherlock. Échap pour revenir.
launcher-sherlock-thinking = Sherlock réfléchit…
launcher-sherlock-plan = Le plan de Sherlock
launcher-sherlock-planned = Prévue
launcher-sherlock-waiting = Attend ton accord
launcher-sherlock-free = Libre
launcher-sherlock-consented = Avec ton accord
launcher-sherlock-refused = Refusée
launcher-sherlock-failed = Échouée
# A step done, after the level it ran at (« Libre », « Avec ton accord »).
launcher-sherlock-done = { $level } · fait
launcher-sherlock-offline = Aucune connexion à Internet. Sherlock en a besoin pour répondre. Connecte-toi, puis réessaie.
launcher-sherlock-no-sherlockd = Impossible de joindre Sherlock. Le service sherlockd est introuvable.
launcher-sherlock-failed-answer = Sherlock n'a pas pu répondre. Réessaie dans un instant.
launcher-sherlock-not-installed = Claude Code n'est pas installé. Installe-le (https://code.claude.com/docs/en/setup), lance `claude`, puis connecte-toi avec /login.
launcher-sherlock-not-logged-in = Claude Code n'est pas connecté. Lance `claude` dans un terminal, puis connecte-toi avec /login. Sherlock ne se connecte jamais à ta place.
launcher-sherlock-journal = Journal
launcher-sherlock-journal-subtitle = Toutes les actions de Sherlock sont enregistrées.
launcher-sherlock-conversation = Conversation
launcher-sherlock-this-conversation = Cette conversation
launcher-sherlock-everything = Tout
launcher-sherlock-journal-empty = Le journal est vide.
launcher-sherlock-continue = Continuer dans Sherlock
# The lines of the journal: $tool is the name of the tool Sherlock called.
launcher-sherlock-journal-read = Lecture : { $tool }
launcher-sherlock-journal-consented = { $tool }, avec ton accord
launcher-sherlock-journal-refused = { $tool } : refusé
launcher-sherlock-journal-timed-out = { $tool } : refusé, sans réponse
launcher-sherlock-journal-nobody = { $tool } : refusé, personne pour donner l'accord
# A line of the journal whose call then failed.
launcher-sherlock-journal-error = { $line } (erreur)
