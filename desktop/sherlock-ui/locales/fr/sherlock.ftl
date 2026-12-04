# What sherlockd tells the model about Sherlock (lot I-09): who he is, and the language and tone
# he answers in, the session's.

sherlock-system = Tu es Sherlock, l'agent de SherlockOS. Réponds en français, en tutoyant, par phrases courtes.

# What the other programs write in Sherlock's panel (lot A-32): a request with its context,
# for the user to read and send. `$paths` are the files named between quotes.
sherlock-ask-more = { $count ->
    [one] et 1 autre
   *[other] et { $count } autres
}
sherlock-ask-explain = { $count ->
    [one] Explique-moi ce que c'est : { $paths }
   *[other] Explique-moi ce que sont ces éléments : { $paths }
}
sherlock-ask-summarize = { $count ->
    [one] Fais-moi un résumé de ce document : { $paths }
   *[other] Fais-moi un résumé de ces documents : { $paths }
}
sherlock-ask-tidy = Range ce dossier : { $paths }. Montre-moi ton plan avant de déplacer quoi que ce soit.
sherlock-ask-rename = { $count ->
    [one] Propose-moi un meilleur nom pour : { $paths }
   *[other] Propose-moi de meilleurs noms pour : { $paths }
}
sherlock-ask-convert = { $count ->
    [one] Je veux convertir ce fichier : { $paths }. Demande-moi le format voulu.
   *[other] Je veux convertir ces fichiers : { $paths }. Demande-moi le format voulu.
}
sherlock-ask-duplicates = Trouve les doublons dans : { $paths }. Montre-moi la liste avant de supprimer quoi que ce soit.
sherlock-ask-help = Aide-moi avec : { $topic }

# The two actions of an error notification, and what « Expliquer » writes (lot A-32).
sherlock-alert-explain = Expliquer
sherlock-alert-repair = Réparer
sherlock-alert-disk-explain = Explique-moi pourquoi mon disque est presque plein ({ $place }) : qu'est-ce qui prend de la place ? Ne supprime rien.
sherlock-alert-unit-explain = Explique-moi pourquoi le service { $unit } est tombé en panne, d'après son journal. Ne change rien.
