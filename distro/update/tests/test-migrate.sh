#!/usr/bin/env bash
# Tests sherlockos-migrate with migrations of its own in a throwaway folder, on any machine with
# bash and the coreutils: the order, once each, a failure that stops the next ones, the state, a
# new system marked applied, names that are not migrations, two of one number. `just test-update`,
# and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
migrate="$here/../sherlockos-migrate"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
export SHERLOCKOS_MIGRATIONS="$root/migrations" SHERLOCKOS_MIGRATE_STATE="$root/state" \
    SHERLOCKOS_MIGRATE_LOG="$root/log/migrations.log"
mkdir -p "$SHERLOCKOS_MIGRATIONS"
not() {
    ! "$@" >/dev/null 2>&1
}
# migration NAME [STATUS]: a migration that writes its name and its folder in $root/ran, then
# exits with STATUS (0 by default).
migration() {
    # shellcheck disable=SC2016 # expanded by the migration.
    printf '#!/bin/sh\necho "$SHERLOCKOS_MIGRATION $(pwd)" >>"%s/ran"\necho "said by %s"\nexit %s\n' \
        "$root" "$1" "${2:-0}" >"$SHERLOCKOS_MIGRATIONS/$1"
    chmod 755 "$SHERLOCKOS_MIGRATIONS/$1"
}
ran() {
    cut -d ' ' -f 1 "$root/ran" 2>/dev/null | tr '\n' ' '
}

check "nothing shipped: nothing pending" test "$("$migrate" status)" == applied=0000
check "and a run applies nothing" "$migrate" run

migration 0002-second
migration 0001-first
migration 0010-tenth
check "a system that never migrated: every one pending, in order" test "$("$migrate" status)" == \
    "$(printf 'applied=0000\npending=0001-first\npending=0002-second\npending=0010-tenth')"
"$migrate" run >"$root/out"
check "in the order of their numbers" test "$(ran)" == "0001-first 0002-second 0010-tenth "
check "each from /" test "$(cut -d ' ' -f 2 "$root/ran" | sort -u)" == /
check "the state holds the last one" test "$(cat "$root/state/migration")" == 0010
check "what a migration says is in the journal, after its name" \
    grep -q ' 0002-second: said by 0002-second$' "$root/log/migrations.log"
check "and on the standard output" grep -q '^0002-second: said by 0002-second$' "$root/out"
check "nothing pending after" test "$("$migrate" status)" == applied=0010
"$migrate" run >/dev/null
check "a second run applies nothing again" test "$(ran)" == "0001-first 0002-second 0010-tenth "

migration 0011-broken 3
migration 0012-after
check "a migration that fails: the run fails" not "$migrate" run
check "the next ones are not applied" test "$(ran)" == "0001-first 0002-second 0010-tenth 0011-broken "
check "the state stays at the last one that passed" test "$(cat "$root/state/migration")" == 0010
check "the one that failed is named" test "$(cat "$root/state/migration-failed")" == 0011-broken
check "and its status is in the journal" grep -q '0011-broken: failed (status 3)' "$root/log/migrations.log"
migration 0011-broken
check "fixed: the run applies it and the next one" "$migrate" run
check "in order" test "$(ran)" == "0001-first 0002-second 0010-tenth 0011-broken 0011-broken 0012-after "
check "the failure is forgotten" test ! -e "$root/state/migration-failed"

: >"$SHERLOCKOS_MIGRATIONS/0013-not-executable"
printf '#!/bin/sh\n' >"$SHERLOCKOS_MIGRATIONS/README.md"
chmod 755 "$SHERLOCKOS_MIGRATIONS/README.md"
check "a file that is not a migration is ignored" test "$("$migrate" status 2>/dev/null)" == applied=0012
check "and said" grep -q 'README.md is not a migration: ignored' "$root/log/migrations.log"

rm -f "$root/state/migration"
check "a new system: baseline marks every migration applied" "$migrate" baseline
check "up to the last one" test "$(cat "$root/state/migration")" == 0012
check "and nothing is pending" test "$("$migrate" status 2>/dev/null)" == applied=0012

rm -f "$root/state/migration"
check "baseline --through: marked up to the number given" "$migrate" baseline --through 0010
check "  the state holds it" test "$(cat "$root/state/migration")" == 0010
check "  the next ones are pending" test "$("$migrate" status 2>/dev/null)" == \
    "$(printf 'applied=0010\npending=0011-broken\npending=0012-after')"
check "baseline --through a number after the last: up to the last" "$migrate" baseline --through 0099
check "  the state holds the last one" test "$(cat "$root/state/migration")" == 0012
check "baseline --through without four digits: refused" not "$migrate" baseline --through 12
check "baseline with another option: refused" not "$migrate" baseline --upto 0010

migration 0012-twin
check "two migrations of one number: refused" not "$migrate" status
check "and nothing runs" not "$migrate" run
rm "$SHERLOCKOS_MIGRATIONS/0012-twin"
echo 12 >"$root/state/migration"
check "a state that is not a number of four digits: refused" not "$migrate" run
check "an unknown command: refused" not "$migrate" apply

# Migrations of a module (ADR 0060): run only where the module's meta-package is installed, marked
# applied elsewhere. pacman stood in for, with the module Office installed.
echo 0012 >"$root/state/migration"
mkdir -p "$root/bin"
# shellcheck disable=SC2016 # $1 and $2 are the fake pacman's own.
printf '#!/bin/sh
[ "$1" = -Q ] && [ "$2" = sherlockos-module-office ]
' >"$root/bin/pacman"
chmod 755 "$root/bin/pacman"
migration 0014-gaming
sed -i '1a # module: gaming' "$SHERLOCKOS_MIGRATIONS/0014-gaming"
migration 0015-office
sed -i '1a # module: office' "$SHERLOCKOS_MIGRATIONS/0015-office"
migration 0016-every-system
: >"$root/ran"
PATH="$root/bin:$PATH" "$migrate" run >"$root/out"
check "a module's migration runs where the module is installed, the others everywhere" \
    test "$(ran)" == "0015-office 0016-every-system "
check "one of a module not installed is marked applied" test "$(cat "$root/state/migration")" == 0016
check "and said skipped" grep -q '0014-gaming: skipped: module gaming not installed' "$root/out"
PATH="$root/bin:$PATH" "$migrate" run >/dev/null
check "the module added later: it is not run then" test "$(ran)" == "0015-office 0016-every-system "
checks_end
