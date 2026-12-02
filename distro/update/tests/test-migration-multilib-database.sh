#!/usr/bin/env bash
# Tests the migration 0012-multilib-database on a throwaway folder standing for /, pacman stood
# in for: the databases downloaded when [multilib] is on and its database is not there; nothing
# done otherwise; a failing pacman said, never an error. `just test-update`, and the `scripts` job
# of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
migration="$here/../migrations/0012-multilib-database"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
export SHERLOCKOS_ROOT="$root" FAKE_LOG="$root/calls"
mkdir -p "$root/etc" "$root/bin" "$root/var/lib/pacman/sync"
cat >"$root/bin/pacman" <<'STUB'
#!/bin/sh
printf 'pacman %s\n' "$*" >>"$FAKE_LOG"
[ -z "${FAKE_PACMAN_FAILS:-}" ]
STUB
chmod 755 "$root/bin/pacman"
export PATH="$root/bin:$PATH"
conf="$root/etc/pacman.conf"
database="$root/var/lib/pacman/sync/multilib.db"

printf '[core]\nInclude = x\n\n[multilib]\nInclude = x\n' >"$conf"
: >"$FAKE_LOG"
sh "$migration" >"$root/out"
check "[multilib] on, its database missing: pacman -Sy" grep -qx 'pacman -Sy --noconfirm' "$FAKE_LOG"
check "and said" grep -q 'downloaded' "$root/out"

touch "$database"
: >"$FAKE_LOG"
sh "$migration" >/dev/null
check "its database there: nothing done" test ! -s "$FAKE_LOG"

rm -f "$database"
printf '[core]\nInclude = x\n\n#[multilib]\n#Include = x\n' >"$conf"
sh "$migration" >/dev/null
check "[multilib] off: nothing done" test ! -s "$FAKE_LOG"

printf '[multilib]\nInclude = x\n' >"$conf"
FAKE_PACMAN_FAILS=1 sh "$migration" >"$root/out"
check "pacman failing is no error" grep -q 'could not be downloaded' "$root/out"

rm -f "$conf"
check "no pacman.conf: nothing" sh "$migration"
checks_end
