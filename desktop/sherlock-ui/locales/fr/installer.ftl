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

installer-keyboard-title = Disposition du clavier
installer-keyboard-text = Choisis la disposition de ton clavier, puis tape quelques lettres pour la vérifier.
installer-keyboard-try = Essaie ton clavier ici
installer-sherlock-keyboard = Tape quelques lettres pour vérifier, comme « azerty ».
installer-keyboard-fr = Français (AZERTY)
installer-keyboard-us = Anglais (États-Unis, QWERTY)
installer-keyboard-gb = Anglais (Royaume-Uni)
installer-keyboard-de = Allemand (QWERTZ)
installer-keyboard-be = Belge (AZERTY)
installer-keyboard-ch-fr = Suisse (français)
installer-keyboard-es = Espagnol
installer-keyboard-it = Italien

installer-network-title = Connecte-toi à Internet
installer-network-text = Choisis ton réseau Wi-Fi, ou branche un câble réseau. Tu peux aussi installer sans réseau.
installer-network-text-required = Choisis ton réseau Wi-Fi ou branche un câble réseau. L'installation télécharge le système.
installer-network-wired = Connecté à Internet par câble.
installer-network-wireless = Connecté à Internet par Wi-Fi.
installer-network-required = Une connexion à Internet est nécessaire pour installer SherlockOS.
installer-network-searching = Recherche des réseaux Wi-Fi…
installer-network-unavailable = Impossible d'utiliser le Wi-Fi. Branche un câble réseau.
installer-network-no-wifi = Cet ordinateur n'a pas de Wi-Fi utilisable. Branche un câble réseau.
installer-network-hardware-off = Le Wi-Fi est désactivé par un interrupteur ou une touche de l'ordinateur. Réactive-le.
installer-network-wifi-off = Le Wi-Fi est désactivé.
installer-network-wifi-on = Activer le Wi-Fi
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
installer-network-short-password = Le mot de passe Wi-Fi doit contenir au moins 8 caractères.
installer-network-enterprise-refused = L'installeur ne prend pas en charge les réseaux d'entreprise. Choisis un autre réseau ou branche un câble.
installer-network-refused = Connexion refusée par le système. Réessaie.
installer-network-timed-out = Le réseau ne répond pas. Réessaie dans un instant.
installer-network-failed = Connexion impossible. Rapproche-toi du routeur, puis réessaie.
installer-sherlock-network = Le réseau sert aux mises à jour. Tu peux t'en passer pour installer.
installer-sherlock-network-required = Sans réseau, je ne peux pas télécharger le système. Un câble, ou ton Wi-Fi ?

installer-disk-title = Où installer SherlockOS ?
installer-disk-text = Choisis le disque, puis efface-le entièrement ou garde Windows à côté.
installer-disk-none = Aucun disque disponible pour installer SherlockOS. La clé d'installation n'est jamais proposée.
installer-disk-raid = Le disque NVMe n'apparaît pas ? Le mode RAID d'Intel (RST ou VMD) le masque à Linux.
installer-disk-raid-fix = Redémarre l'ordinateur et ouvre les réglages du BIOS (souvent F2 ou Suppr au démarrage). Règle « SATA Mode » sur AHCI ou désactive « VMD Controller ». Enregistre, puis redémarre sur la clé.
installer-disk-raid-windows = Windows est installé ? Prépare-le avant, sinon il ne démarrera plus : suspends BitLocker s'il est actif, puis tape { "bcdedit /set {current} safeboot minimal" } dans un terminal administrateur. Change le réglage, laisse Windows démarrer en mode sans échec, tape { "bcdedit /deletevalue {current} safeboot" } et redémarre.
installer-disk-windows = Windows est installé sur ce disque.
installer-disk-blank = Disque vide
installer-disk-removable = Disque amovible
installer-disk-partitions = { $count ->
    [one] 1 partition
   *[other] { $count } partitions
}
installer-disk-before = Avant l'installation
installer-disk-after = Après l'installation
installer-disk-too-small = Ce disque est trop petit : il faut au moins { $size }.
installer-disk-choose = Choisis un disque pour continuer.
installer-sherlock-disk = Rien n'est effacé maintenant : je te redemande avant d'écrire quoi que ce soit.

installer-account-title = Qui va utiliser cet ordinateur ?
installer-account-text = Ce compte administrateur peut installer des logiciels et modifier les réglages. Tu pourras créer d'autres comptes plus tard.
installer-account-full-name = Nom complet
installer-account-user = Nom d'utilisateur
installer-account-password = Mot de passe
installer-account-confirm = Confirmation du mot de passe
installer-account-no-name = Saisis ton nom.
installer-account-bad-user = Le nom d'utilisateur doit contenir des lettres minuscules sans accent, des chiffres ou des tirets, et commencer par une lettre.
installer-account-short = Le mot de passe doit contenir au moins 6 caractères.
installer-account-differ = Les mots de passe ne correspondent pas.
installer-sherlock-account = Retiens bien ce mot de passe : il ouvre ta session et protège les réglages importants.

installer-summary-title = Prêt à installer ?
installer-summary-text = Vérifie ces informations avant de lancer l'installation. Rien n'a encore été modifié sur le disque.
installer-summary-destructive = Ce qui sera effacé
installer-summary-erase = Tout le disque { $disk } sera effacé, avec tous ses fichiers et systèmes.
installer-summary-settings = Réglages
installer-summary-language = Langue
installer-summary-keyboard = Clavier
installer-summary-account = Compte
installer-summary-disk = Disque
installer-sherlock-summary = Dernière vérification. Ensuite, je m'occupe de tout.

installer-installing-title = Installation de SherlockOS
installer-installing-text = L'installation prend quelques minutes. Ne retire pas la clé et n'éteins pas l'ordinateur.
installer-step-check = Vérification du disque
installer-step-index = Vérification du dépôt signé de SherlockOS
installer-step-shrink = Réduction de Windows pour faire de la place
installer-step-partition = Création des partitions
installer-step-format-efi = Préparation du démarrage
installer-step-write-system = Installation du système
installer-step-identity = Identification du disque
installer-step-mount = Montage du nouveau système
installer-step-configure = Langue, clavier et fuseau horaire
installer-step-account = Création de ton compte
installer-step-keyring = Clés de sécurité des mises à jour
installer-step-drivers = Pilotes de l'ordinateur
installer-step-initramfs = Préparation du démarrage du système
installer-step-bootloader = Installation du menu de démarrage
installer-step-finish = Finalisation
installer-failed = L'installation s'est arrêtée. { $message }
installer-sherlock-installing = J'installe tout. Ça prend quelques minutes.
installer-sherlock-failed = Désolé, l'installation a échoué. Le journal est dans /var/log/sherlockos-install.log.

installer-done-title = Installation terminée
installer-done-text = SherlockOS est installé. Clique sur « Redémarrer », puis retire la clé quand l'écran s'éteint.
installer-sherlock-done = Bravo ! On se retrouve après le redémarrage.

# La mise en page de la première mise en route (lot S-21d).
installer-next = Suivant
installer-yes = Oui
installer-language-fr-detail = Français — France
installer-language-en-detail = English — United States
installer-disk-mode-erase = Effacer tout le disque
installer-disk-mode-beside = Garder Windows à côté
installer-disk-erase-windows = Windows et tous les fichiers de ce disque seront effacés. Sauvegarde tes fichiers avant de continuer.
installer-disk-erase-data = Tout ce qui est sur ce disque sera effacé : fichiers, photos, autres systèmes. Sauvegarde tes fichiers avant de continuer.
installer-disk-legend = { $name } · { $size }
installer-disk-free = Libre
installer-disk-other = Autres données
installer-disk-windows-system = Windows (système)

# À côté de Windows (lot S-21f, ADR 0049).
installer-beside-probing = Analyse de Windows…
installer-beside-failed = Impossible d'analyser Windows. { $message }
installer-beside-bitlocker = Windows est chiffré par BitLocker. Dans Windows, suspends BitLocker, puis relance l'installation.
installer-beside-hibernated = Windows est en veille prolongée ou utilise le démarrage rapide. Dans Windows, désactive le démarrage rapide, puis éteins-le complètement.
installer-beside-unclean = Windows doit d'abord vérifier son disque. Dans Windows, lance chkdsk, puis éteins-le complètement.
installer-beside-no-room = Il n'y a pas assez de place à côté de Windows pour SherlockOS.
installer-beside-no-size = Choisis la place laissée à Windows.
installer-beside-sizes = Windows : { $windows } · SherlockOS : { $sherlockos }
installer-beside-advised = Conseillé : { $size } pour SherlockOS.
installer-beside-shrink = La partition Windows sera réduite à { $size }. Sauvegarde tes fichiers importants avant. Au prochain démarrage, Windows vérifiera son disque. C'est normal.
installer-summary-shrink = La partition Windows sera réduite à { $size }.

# Le chiffrement (lot S-21g, ADR 0050).
installer-encrypt = Chiffrer le disque
installer-encrypt-why = Protège tes fichiers en cas de perte ou de vol. Sans ton mot de passe, personne ne peut les lire.
installer-encrypt-on = Les fichiers restent illisibles sans ton mot de passe, même si le disque est retiré. Tu devras le saisir à chaque démarrage. À la fin, tu recevras une clé de récupération à noter, au cas où tu l'oublierais.
installer-summary-encryption = Chiffrement
installer-summary-encrypted = Oui, avec ton mot de passe
installer-summary-not-encrypted = Non
installer-step-encrypt = Chiffrement du disque
installer-recovery-title = Ta clé de récupération
installer-recovery-text = Note-la et garde-la en lieu sûr, loin de l'ordinateur. Elle déverrouille le disque si tu oublies ton mot de passe. Elle ne sera plus affichée.

# Le nom de l'ordinateur et les textes relus (lot S-21k).
installer-install-erase = Effacer et installer
installer-account-hostname = Nom de l'ordinateur
installer-account-hostname-help = Nom de l'ordinateur sur le réseau. Lettres minuscules sans accent, chiffres et tirets.
installer-account-bad-hostname = Le nom de l'ordinateur doit contenir au plus 63 lettres minuscules sans accent, chiffres ou tirets, sans tiret au début ni à la fin.
installer-summary-hostname = Ordinateur
