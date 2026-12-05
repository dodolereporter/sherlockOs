# The top bar (lot I-02c): its date, its Sherlock menu, the names of the keys of shortcuts, its
# notification area.

bar-weekday-short = { $weekday ->
    [1] lun.
    [2] mar.
    [3] mer.
    [4] jeu.
    [5] ven.
    [6] sam.
   *[7] dim.
}
bar-date = { $weekday } { $day } { $month }
bar-session-open = Session ouverte
bar-ask-sherlock = Demander à Sherlock
bar-sherlock-alert = Sherlock a repéré un souci
bar-about = À propos de cet ordinateur
bar-settings = Réglages
bar-updates = Mises à jour
bar-lock = Verrouiller
bar-game-mode = Mode jeu
bar-game-mode-ask = Tes fenêtres ouvertes vont se fermer.
bar-game-mode-go = Passer en mode jeu
bar-game-mode-cancel = Annuler
bar-switch-user = Changer d'utilisateur
bar-log-out = Se déconnecter
bar-reboot = Redémarrer
bar-power-off = Éteindre
bar-key-shift = Maj
bar-key-return = Entrée
bar-key-delete = Suppr
bar-key-backspace = Retour arrière
bar-key-escape = Échap
bar-key-space = Espace
bar-tray-chevron = Icônes de la zone de notification
bar-tray-empty =
    Glisse une icône ici
    pour la ranger
bar-layout = { $layout ->
    [fr] Français
    [us] Anglais (États-Unis)
    [gb] Anglais (Royaume-Uni)
    [de] Allemand
    [ch] Suisse
    [be] Belge
    [ca] Canadien
    [es] Espagnol
    [it] Italien
    [pt] Portugais
    [nl] Néerlandais
   *[other] { $layout }
}
bar-layout-variant = { $name } – { $variant }
