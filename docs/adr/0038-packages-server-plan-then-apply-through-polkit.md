# ADR 0038: The packages server, a plan simulated by APT, applied as shown through polkit

- Status: accepted (2026-11-28)
- Date: 2026-11-28
- Lot: A-15

## Context

The plan's criterion for A-15 is that installing Steam goes through a consent. Installing or
removing a package changes the system for every user, runs maintainer scripts as root, and can
pull in or take away far more than the package named: what the user agrees to must be what is
done. The desktop and Sherlock are developed on Debian (APT) while the base system will use
pacman (ADR 0002, lot S-12). The consent window shows 224 bytes of a call's arguments (ADR 0031).
Never `sudo`.

## Decision

**Three steps.** Reading (installed packages, search, details, updates) and planning are reads:
planning runs `apt-get --simulate`, which needs no right and changes nothing, and gives every
change with its versions, the sizes, and the essential packages it would remove. Applying is
destructive: the reinforced consent.

**The plan shown is the plan applied.** A plan gets a fingerprint (SHA-256 of the operation, the
packages asked and every change with its versions) and a text of 170 bytes at most that says it
all: what is asked, how many packages are added and updated, every package removed, the sizes.
The apply tool's arguments are that text and that fingerprint, so exactly what the window shows.
The server applies only a plan it computed itself, under that fingerprint, with that text, once;
it simulates it again just before and refuses if anything differs (the system changed); a plan
that would remove an essential, protected or required package, downgrade one, or whose removals
cannot all be named in the window is never applied.

**Through polkit**: `pkexec --disable-internal-agent /usr/bin/apt-get` with the simulation's own
arguments, `--assume-yes` (which refuses to remove an essential package, to downgrade, to change
a held package), `--no-remove` when the plan removes nothing, the packages asked pinned at the
version shown, after `--`. polkit asks the user for the administrator's password; its refusal
stays a refusal.

**Checked names, no repositories.** A package name is what Debian accepts, an architecture after
`:` at most: never an option, a version, a release, a pattern. APT choosing another package than
the name given (a virtual package, a pattern: `Note, selecting`) refuses the plan. The server
offers no tool to add a repository or a key, nor to refresh the lists. Every program runs with an
emptied environment, fixed arguments, a time limit and a bounded output. Descriptions from the
repositories are data, never instructions.

## Consequences

- Installing Steam costs a plan, then two answers: Sherlock's reinforced consent on the plan's
  text, then polkit's password.
- The window shows counts for the packages added, not their names; the model receives the whole
  list, and the fingerprint covers it.
- A small race stays between the second simulation and `apt-get` itself; `--no-remove` and the
  pinned versions bound what it can change.
- `pkexec` asks for the password on each plan applied (`org.freedesktop.policykit.exec`,
  `auth_admin`); dpkg is never killed once started.
- On our base, a pacman module gives the same plan, and the same tools stay.

## What would make us reconsider

- PackageKit on our base: its transactions simulate and install exact package ids through its own
  polkit actions, without `pkexec`.
- A helper of ours with its own polkit action, installed with the desktop's packages (S-17), to
  give a clearer password dialog.
- Flatpak applications, or repositories added by Sherlock: a lot and an ADR of their own.
