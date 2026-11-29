# Migrations

The changes an update makes to what no package owns, on systems already installed: one executable
file per migration, named `NNNN-name` (the next number, four digits, then lower case letters,
digits and `-`), shipped in `/usr/lib/sherlockos/migrations` by `sherlockos-update` and run once by
`sherlockos-migrate` after the packages of an update. How to write one: `docs/updates.md`.
