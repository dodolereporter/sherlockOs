# Sherlock's conversations

`sherlock/sherlock-conversations` holds what Sherlock's application, the launcher and the
service of the session share about the conversations (ADR 0058). Lot A-28b1 lays the store;
the service that runs the requests, and is the store's only writer, comes with lot A-28b2.

## The store

Under Sherlock's data folder, `$XDG_DATA_HOME/sherlock` (`~/.local/share/sherlock` by default):

| Path | Content |
| --- | --- |
| `conversations/<id>.jsonl` | A first line `{"v": 1, "id", "created", "source", "project"}`, then one event per line, each with its time `at` (seconds since 1970), appended whole |
| `conversations/index.json` | `{"v": 1, "conversations": [...]}`: each conversation's id, title, creation, last activity, project and source (`app` or `launcher`) |

- **An id** is 16 random bytes from `/dev/urandom` in lower-case hexadecimal (`Id`): a name read
  back is taken only when it is exactly that, so that it never names another file. It is also
  the conversation's session in the consent journal (lot A-20e).
- **The events** are those of `sherlockd --ask` (`docs/sherlockd.md`, « The shell's
  conversation »), plus `request` (the user's text), `stopped`, `title` (a rename) and
  `project` (a move). The words streamed are not stored, only the ended texts.
- **The title** is the first request on one line, cut to 120 bytes, until the user renames the
  conversation. A rename and a move are events of the file, so the list can always be made
  again from the files.
- **The index** is written whole: a new file, then renamed over the old one. Missing,
  unreadable or of another version, it is rebuilt from the files. Only a request, an end, a
  rename or a move writes it.
- **Folders 0700, files 0600**, never opened through a link (a link planted in place of a
  conversation is refused, one in place of the index is replaced), never a pipe.
- **Bounds**: 8 MiB a conversation (`Full` beyond: it takes no more requests), an event of
  256 KiB, 2,000 conversations (`TooMany`), an index read within 4 MiB.
- **Versions**: `v` is checked; a file of a newer version is never written to (`Newer`). A
  later change of format ships its migration here, with a test of the upgrade.
- **Not encrypted by Sherlock**: the encryption of the disk covers it (ADR 0050, the author's
  answer in ADR 0058). The files server refuses whatever starts with `sherlock` in the data
  folder (ADR 0033): Sherlock's tools never read the conversations.

| Function | What it does |
| --- | --- |
| `Store::open(root)` | The store, its folders created 0700, a folder replaced by a link refused |
| `create(source, project, now)` | A new conversation |
| `append(id, event, now)` | One event at the end, with its time |
| `events(id)` | Its events, in order |
| `list()` | The conversations, the most recent first |
| `rename(id, title, now)`, `delete(id)`, `delete_all()` | As the user asks |
| `purge(age, now)` | Deletes those untouched for `age` seconds: the automatic purge, off by default |
| `search(query)` | Every word, without case nor accents, in the titles, the requests and Sherlock's words; 50 results, each with the line where the first word is |
| `recap(id)` | The requests and their final answers that fit in 64 KiB, the newest, for sherlockd's recap |

## Tests

`cargo test -p sherlock-conversations`: the events kept and the first request naming the
conversation, the modes; the list rebuilt from the files (rename and project included) when the
index is broken, missing or of another version, a file whose name is no id left aside; a
conversation full, a newer one never written, links never followed; the search without case nor
accents and its excerpt; the recap's newest exchanges within its bound; deleted, purged and all
erased.
