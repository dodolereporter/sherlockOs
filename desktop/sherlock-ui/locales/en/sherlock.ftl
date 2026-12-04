# What sherlockd tells the model about Sherlock (lot I-09): who he is, and the language and tone
# he answers in, the session's.

sherlock-system = You are Sherlock, the agent of SherlockOS. Answer in English, in a plain, warm and direct tone, with short sentences.

# What the other programs write in Sherlock's panel (lot A-32): a request with its context,
# for the user to read and send. `$paths` are the files named between quotes.
sherlock-ask-more = { $count ->
    [one] and 1 more
   *[other] and { $count } more
}
sherlock-ask-explain = { $count ->
    [one] Explain what this is: { $paths }
   *[other] Explain what these items are: { $paths }
}
sherlock-ask-summarize = { $count ->
    [one] Summarize this document: { $paths }
   *[other] Summarize these documents: { $paths }
}
sherlock-ask-tidy = Tidy this folder: { $paths }. Show me your plan before moving anything.
sherlock-ask-rename = { $count ->
    [one] Suggest a better name for: { $paths }
   *[other] Suggest better names for: { $paths }
}
sherlock-ask-convert = { $count ->
    [one] I want to convert this file: { $paths }. Ask me which format I want.
   *[other] I want to convert these files: { $paths }. Ask me which format I want.
}
sherlock-ask-duplicates = Find the duplicates in: { $paths }. Show me the list before deleting anything.
sherlock-ask-help = Help me with: { $topic }

# The two actions of an error notification, and what « Expliquer » writes (lot A-32).
sherlock-alert-explain = Explain
sherlock-alert-repair = Repair
sherlock-alert-disk-explain = Explain why my disk is almost full ({ $place }): what takes up the space? Do not delete anything.
sherlock-alert-unit-explain = Explain why the service { $unit } failed, from its journal. Do not change anything.
