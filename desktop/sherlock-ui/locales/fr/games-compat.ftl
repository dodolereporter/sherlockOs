# « Rendre compatible » (lot J-30): why a game fails under Proton, and the fixes Sherlock offers.
# French is the reference: « tu ».

games-compat-cause-no-log = Il n'y a pas de journal Proton : on ne sait pas encore pourquoi le jeu échoue.
games-compat-cause-vc-runtime = Il manque les bibliothèques Visual C++ de Microsoft.
games-compat-cause-dotnet = Il manque .NET Framework.
games-compat-cause-d3dcompiler = Il manque le compilateur de shaders de DirectX (d3dcompiler_47).
games-compat-cause-dxvk = DXVK n'arrive pas à utiliser la carte graphique.
games-compat-cause-vkd3d = VKD3D, la couche DirectX 12, échoue.
games-compat-cause-vulkan-loader = Vulkan n'est pas installé sur le système.
games-compat-cause-wrong-gpu = Le jeu tourne sur la puce intégrée au lieu de la carte NVIDIA.
games-compat-cause-anticheat-runtime = L'anti-triche du jeu a besoin d'un module de Steam qui n'est pas installé.
games-compat-cause-anticheat-blocked = L'anti-triche de ce jeu refuse Linux. Le contourner mettrait ton compte en danger.
games-compat-cause-broken-prefix = Le dossier Windows du jeu (son préfixe Proton) est abîmé.
games-compat-cause-documents-link = Les Documents du jeu ne sont pas reliés à ton dossier Documents.
games-compat-cause-shader-cache = Le cache de shaders du jeu est très gros ou abîmé.
games-compat-cause-crash = Le jeu plante pendant qu'il tourne.

games-compat-fix-tool = Essayer une autre version de Proton
games-compat-fix-runtime = Installer le module anti-triche officiel de Steam
games-compat-fix-options-wined3d = Utiliser WineD3D au lieu de DXVK
games-compat-fix-options-no-sync = Couper esync et fsync
games-compat-fix-options-dx11 = Lancer le jeu en DirectX 11
games-compat-fix-options-offload = Lancer le jeu sur la carte NVIDIA
games-compat-fix-options-log = Écrire le journal Proton au prochain lancement
games-compat-fix-options-restore = Remettre les options de lancement d'avant
games-compat-fix-redist-vcrun2022 = Installer Visual C++ dans le préfixe du jeu
games-compat-fix-redist-dotnet48 = Installer .NET Framework 4.8 dans le préfixe du jeu
games-compat-fix-redist-d3dcompiler-47 = Installer d3dcompiler_47 dans le préfixe du jeu
games-compat-fix-protontricks = Installer protontricks, qui ajoute ce qui manque au préfixe
games-compat-fix-shader-cache = Mettre le cache de shaders de côté
games-compat-fix-prefix = Refaire le préfixe, l'ancien gardé de côté
games-compat-fix-documents = Relier les Documents du jeu aux tiens

games-compat-verdict-fixable = Des correctifs peuvent aider. Rien ne change sans ton accord.
games-compat-verdict-outside = Le problème vient du système, pas du jeu.
games-compat-verdict-blocked = Ce jeu ne peut pas tourner sous Linux à cause de son anti-triche.
games-compat-verdict-unknown = Je ne trouve pas de cause connue.
