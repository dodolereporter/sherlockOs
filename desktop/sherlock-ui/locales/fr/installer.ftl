# L'installeur de SherlockOS (lot S-21). Au tutoiement, phrases courtes.

installer-back = Retour
installer-install = Installer
installer-restart = Redémarrer
installer-skip = Continuer sans réseau
installer-retry = Réessayer

installer-language-fr = Français
installer-language-en = English

installer-welcome-title = Bienvenue sur SherlockOS
installer-welcome-text = Choisis ta langue pour commencer.
installer-sherlock-welcome = Salut ! Je suis Sherlock. Je t'accompagne jusqu'au bout.

installer-keyboard-title = Est-ce le bon clavier ?
installer-keyboard-text = Choisis la disposition de ton clavier, puis essaie-la.
installer-keyboard-try = Essaie ton clavier ici
installer-sherlock-keyboard = Tape quelques lettres pour vérifier, comme « azerty ».
installer-keyboard-fr = Français (AZERTY)
installer-keyboard-us = Anglais (États-Unis, QWERTY)
installer-keyboard-gb = Anglais (Royaume-Uni)
installer-keyboard-de = Allemand (QWERTZ)
installer-keyboard-be = Belge (AZERTY)
installer-keyboard-ch-fr = Suisse romand
installer-keyboard-es = Espagnol
installer-keyboard-it = Italien

installer-network-title = Connecte-toi à Internet
installer-network-text = Choisis ton réseau Wi-Fi, ou branche un câble réseau. Tu peux aussi installer sans réseau.
installer-network-text-required = Choisis ton réseau Wi-Fi, ou branche un câble réseau : l'installation télécharge le système.
installer-network-wired = Tu es connecté à Internet par câble.
installer-network-wireless = Tu es connecté à Internet par le Wi-Fi.
installer-network-required = Il faut une connexion à Internet pour installer SherlockOS.
installer-network-searching = Je cherche les réseaux Wi-Fi…
installer-network-unavailable = Le Wi-Fi ne répond pas. Branche un câble réseau.
installer-network-no-wifi = Cet ordinateur n'a pas de Wi-Fi utilisable. Branche un câble réseau.
installer-network-hardware-off = Le Wi-Fi est coupé par un bouton ou une touche de l'ordinateur. Rallume-le.
installer-network-wifi-off = Le Wi-Fi est éteint.
installer-network-wifi-on = Allumer le Wi-Fi
installer-network-connected = Connecté
installer-network-joining = Connexion…
installer-network-open = Ouvert, sans mot de passe
installer-network-protected = Protégé par un mot de passe
installer-network-enterprise = Réseau d'entreprise
installer-network-password = Mot de passe du Wi-Fi
installer-network-show = Afficher le mot de passe
installer-network-hide = Masquer le mot de passe
installer-network-cancel = Annuler
installer-network-join = Se connecter
installer-network-hidden = Réseau masqué…
installer-network-hidden-name = Nom du réseau
installer-network-hidden-password = Mot de passe (vide si le réseau est ouvert)
installer-network-wrong-password = Mot de passe incorrect. Vérifie les majuscules, puis réessaie.
installer-network-short-password = Un mot de passe Wi-Fi a au moins 8 caractères.
installer-network-enterprise-refused = Ce réseau demande un identifiant d'entreprise, que l'installeur ne gère pas. Choisis un autre réseau, ou branche un câble.
installer-network-refused = Le système a refusé la connexion.
installer-network-timed-out = Le réseau ne répond pas. Réessaie dans un instant.
installer-network-failed = La connexion a échoué. Rapproche-toi de la box, puis réessaie.
installer-sherlock-network = Le réseau sert pour les mises à jour. On peut s'en passer pour installer.
installer-sherlock-network-required = Sans réseau, je ne peux pas télécharger le système. Un câble, ou ton Wi-Fi ?

installer-disk-title = Comment veux-tu installer SherlockOS ?
installer-disk-text = Choisis le disque, puis la façon de l'installer.
installer-disk-none = Aucun disque utilisable n'a été trouvé.
installer-disk-windows = Windows est installé sur ce disque.
installer-disk-blank = Disque vide
installer-disk-removable = Disque amovible
installer-disk-partitions = { $count ->
    [one] 1 partition
   *[other] { $count } partitions
}
installer-disk-before = Avant
installer-disk-after = Après
installer-disk-too-small = Ce disque est trop petit : il faut au moins { $size }.
installer-disk-choose = Choisis un disque pour continuer.
installer-sherlock-disk = Vérifie bien le disque : je n'efface rien avant ton accord.

installer-account-title = Qui va utiliser cet ordinateur ?
installer-account-text = Ce compte administre l'ordinateur. Tu pourras en créer d'autres.
installer-account-full-name = Nom complet
installer-account-user = Nom d'utilisateur
installer-account-password = Mot de passe
installer-account-confirm = Confirme le mot de passe
installer-account-no-name = Écris ton nom.
installer-account-bad-user = Lettres minuscules, chiffres et tirets, en commençant par une lettre.
installer-account-short = Au moins 6 caractères.
installer-account-differ = Les deux mots de passe ne sont pas les mêmes.
installer-sherlock-account = Garde ce mot de passe en tête : il te sera demandé à chaque connexion.

installer-summary-title = Tout est prêt ?
installer-summary-text = Vérifie avant d'installer. Rien n'a encore été écrit.
installer-summary-destructive = Ce qui sera effacé
installer-summary-erase = Toutes les partitions de { $disk } seront supprimées.
installer-summary-settings = Réglages
installer-summary-language = Langue
installer-summary-keyboard = Clavier
installer-summary-account = Compte
installer-summary-disk = Disque
installer-sherlock-summary = Dernière vérification. Ensuite, je m'occupe de tout.

installer-installing-title = Installation de SherlockOS
installer-installing-text = SherlockOS s'installe. Ne débranche pas l'ordinateur.
installer-step-check = Vérification du disque
installer-step-shrink = Réduction de Windows pour faire de la place
installer-step-partition = Création des partitions
installer-step-format-efi = Préparation du démarrage
installer-step-write-system = Copie du système
installer-step-identity = Identité du système
installer-step-mount = Montage du disque
installer-step-configure = Langue, clavier et fuseau horaire
installer-step-account = Création de ton compte
installer-step-keyring = Clés de mise à jour
installer-step-initramfs = Préparation du noyau
installer-step-bootloader = Installation du menu de démarrage
installer-step-finish = Finalisation
installer-failed = L'installation s'est arrêtée : { $message }
installer-sherlock-installing = J'installe tout. Ça prend quelques minutes.
installer-sherlock-failed = Désolé, quelque chose a coincé. Le journal est dans /var/log/sherlockos-install.log.

installer-done-title = C'est prêt !
installer-done-text = SherlockOS est installé. Retire la clé, puis redémarre.
installer-sherlock-done = Bravo ! On se retrouve après le redémarrage.

# La mise en page de la première mise en route (lot S-21d).
installer-next = Suivant
installer-yes = Oui
installer-language-fr-detail = Français — France
installer-language-en-detail = English — United States
installer-disk-mode-erase = Tout effacer
installer-disk-mode-beside = À côté de Windows
installer-disk-erase-windows = Windows et tous ses fichiers seront effacés.
installer-disk-erase-data = Tout ce que contient ce disque sera effacé.
installer-disk-legend = { $name } · { $size }
installer-disk-free = Libre
installer-disk-other = Autre
installer-disk-windows-system = Windows (système)

# À côté de Windows (lot S-21f, ADR 0049).
installer-beside-probing = Je regarde l'état de Windows…
installer-beside-failed = Impossible de lire Windows : { $message }
installer-beside-bitlocker = Windows est chiffré par BitLocker. Dans Windows, suspends BitLocker, puis relance l'installation.
installer-beside-hibernated = Windows est en veille prolongée ou utilise le démarrage rapide. Dans Windows, désactive le démarrage rapide, puis éteins-le complètement.
installer-beside-unclean = Windows doit d'abord vérifier son disque. Dans Windows, lance chkdsk, puis éteins-le complètement.
installer-beside-no-room = Il n'y a pas assez de place à côté de Windows pour SherlockOS.
installer-beside-no-size = Choisis la place laissée à Windows.
installer-beside-sizes = Windows : { $windows } · SherlockOS : { $sherlockos }
installer-beside-advised = Conseillé : { $size } pour SherlockOS.
installer-beside-shrink = La partition Windows sera réduite à { $size }. Sauvegarde tes fichiers importants avant. Au prochain démarrage de Windows, il vérifiera son disque une fois : c'est normal.
installer-summary-shrink = La partition Windows sera réduite à { $size }.

# Le chiffrement (lot S-21g, ADR 0050).
installer-encrypt = Chiffrer le disque
installer-encrypt-why = Protège tes fichiers si l'ordinateur est perdu ou volé.
installer-encrypt-on = Protège tes fichiers si l'ordinateur est perdu ou volé. Ton mot de passe sera demandé à chaque démarrage, et une clé de récupération te sera donnée à la fin.
installer-summary-encryption = Chiffrement
installer-summary-encrypted = Oui, avec ton mot de passe
installer-summary-not-encrypted = Non
installer-step-encrypt = Chiffrement du disque
installer-recovery-title = Ta clé de récupération
installer-recovery-text = Note-la et garde-la en lieu sûr, loin de l'ordinateur : elle ouvre le disque si tu oublies ton mot de passe. Elle ne sera plus jamais affichée.
