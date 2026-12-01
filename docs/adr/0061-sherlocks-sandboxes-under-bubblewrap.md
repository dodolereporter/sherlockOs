# ADR 0061: Sherlock's sandboxes: throwaway, under bubblewrap, opened only with a consent

- Status: accepted
- Date: 2026-12-01
- Lot: A-29

## Context

J4 plans a sandboxes MCP server, and the context's rule says a risky command is tried in a
sandbox first. Sherlock needs a place to run a command (build a project, try a script, read a
tool's output) without it touching the user's files, secrets, session or network. ADR 0009 says
the Lab's sandboxes are built on Docker; Docker is the Development module's (ADR 0060), not on
every system, and a container per command is heavy for an agent that runs many short ones.
bubblewrap (`bwrap`) is on every SherlockOS system, as flatpak's dependency: unprivileged user
namespaces, no daemon, a process per command.

What attacks it: the model, obeying an instruction hidden in what it read, choosing the command;
a link or a `..` planted by a command to reach out of the sandbox through the file tools; a
folder swapped for a link between a check and a mount; a command that never ends, forks without
end, fills the memory or the disk, prints without end.

## Decision

**bubblewrap, for Sherlock's own sandboxes.** The Lab's sandboxes (L-12) stay on Docker (ADR
0009); these are Sherlock's, kept in `$XDG_CACHE_HOME/sherlock/sandboxes`, 8 at most, thrown
away after a day unused.

**Sealed by default.** Every namespace is new (user, PID, network, IPC, UTS, cgroup), nested user
namespaces are refused, every capability dropped, the environment emptied. The system's
programs are read only (`/usr`, a short list of `/etc`, a `passwd` of its own), the root is read
only, `/proc` shows only the sandbox's processes; no home folder, no `/run` (no session bus, no
Wayland, no Docker socket), no network but its own loopback. The only place it writes is its
folder of work, `/bac`, and a `/tmp` of its own.

**Opened only with a consent.** Two tools at the action level: `donner_dossier_bac` mounts one of
the user's folders at `/projet`, read only or writable (its `.git` stays read only: no hook
planted), and `donner_reseau_bac` gives the machine's network. A folder must lie in the home
folder, out of the places of secrets (`folders::Places::forbidden`, the files server's) and of
the sandboxes' own place; it is checked when given and before each command, opened without
following any link, and bubblewrap mounts that descriptor (`--bind-fd`), never a path that could
be swapped meanwhile.

**Levels measure what a call changes out of the sandbox** (ADR 0015 read that way). Creating a
sealed sandbox, running a command in a sealed one (a folder read only is still sealed), reading
and writing its files and throwing it away change nothing of the user's: reads, run freely and
journaled with their outcome, the command in the journal's arguments. A sandbox with the
network or a writable folder is open: a command there goes through `executer_dans_bac_ouvert`,
an action asked each time (or covered by the plan the user accepted), shown whole in the window
(a longer call is refused); the read-level tool refuses an open sandbox.

**Bounded.** A delay (60 s by default, 600 at most), then the whole process group is killed and
the PID namespace with it; a command's leftover processes die when it ends. The memory and the
processes by a scope of the user's systemd (`MemoryMax`, `MemorySwapMax=0`, `TasksMax`) when the
kernel enforces it (checked once, by reading the scope's `memory.max` from inside), otherwise by
`prlimit` (address space, the user's processes). A file of 1 GiB at most, 1024 open files, no
core; a folder of work over 2 GiB is thrown away. 16 KiB of each stream kept, the rest read and
dropped. What a command prints is data, given as one line of JSON after a sentence that says so,
every hidden character escaped, what looks like a secret masked.

## Consequences

- A command chosen by a hidden instruction can, in a sealed sandbox, only spend its time and
  memory and print: no file of the user's, no secret, no network.
- Once the user gave the network, a command reaches what the machine reaches, its local services
  included (the network namespace is the machine's, its abstract Unix sockets too, Xwayland's
  among them); once they gave a writable folder, it may change anything there but `.git` — a
  build script, a `Makefile` run later outside. Hence a consent for each such command.
- A script written to the sandbox by the read-level file tool, then run in an open sandbox,
  shows only its name in the window, not its content.
- Programs installed in the home folder (`~/.local/bin`, a version manager) are not in the
  sandbox; the system's are.
- Without a systemd scope (no user manager, cgroups v1), the address space bound may be too tight
  for runtimes that reserve much (V8, the JVM).
- The CI installs bubblewrap and lets unprivileged user namespaces be made, for the tests.

## What would change our mind

- A network namespace of its own with a user-mode stack (`pasta`) on the system: the network
  given without the machine's local services.
- Landlock's scoping of abstract Unix sockets (Linux 6.12) applied before bubblewrap, or a
  seccomp filter as flatpak's, if a sandbox needs to be tighter.
- The Lab's sandboxes, if they move off Docker, could share this server.
- Folders outside the home folder (another disk) if the user keeps projects there.
