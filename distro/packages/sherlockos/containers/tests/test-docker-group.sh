#!/usr/bin/env bash
# Tests sherlockos-docker-group with getent, id and gpasswd stood in for, on a group file of its
# own: the administrators put in docker once each, the others never; one taken out afterwards
# stays out; nothing without the group docker. `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$here/../sherlockos-docker-group"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

# The stand-ins read and write $root/group, as /etc/group.
install -d "$root/bin"
cat >"$root/bin/getent" <<'STUB'
#!/bin/sh
[ "$1" = group ] || exit 2
grep "^$2:" "$FAKE_GROUP"
STUB
cat >"$root/bin/id" <<'STUB'
#!/bin/sh
# Every account exists, but ghost.
[ "$1" = -nG ] || { [ "$1" != ghost ]; exit; }
awk -F: -v user="$2" '{ n = split($4, m, ","); for (i = 1; i <= n; i++) if (m[i] == user) printf "%s ", $1 }' "$FAKE_GROUP"
echo
STUB
cat >"$root/bin/gpasswd" <<'STUB'
#!/bin/sh
[ "$1" = -a ] || exit 2
awk -F: -v OFS=: -v user="$2" -v group="$3" '$1 == group { $4 = ($4 == "" ? user : $4 "," user) } { print }' \
    "$FAKE_GROUP" >"$FAKE_GROUP.new"
mv "$FAKE_GROUP.new" "$FAKE_GROUP"
echo "$*" >>"$FAKE_CALLS"
STUB
chmod 755 "$root/bin/"*
export PATH="$root/bin:$PATH" FAKE_GROUP="$root/group" FAKE_CALLS="$root/calls"
export SHERLOCKOS_DOCKER_GROUP_STATE="$root/state/docker-group"

check() {
    local what="$1"
    shift
    if ! "$@"; then
        printf 'test-docker-group: FAILED: %s\n' "$what" >&2
        exit 1
    fi
    printf 'test-docker-group: %s\n' "$what"
}
members() {
    sed -n "s/^$1:[^:]*:[^:]*://p" "$FAKE_GROUP"
}

# Without the group docker (Docker not installed): nothing.
printf 'wheel:x:998:dodo\n' >"$FAKE_GROUP"
sh "$script"
check "nothing without the group docker" test ! -e "$FAKE_CALLS"

# Two administrators, one already in docker, and an account that is not one.
printf 'wheel:x:998:dodo,alice\ndocker:x:970:alice\nusers:x:984:bob\n' >"$FAKE_GROUP"
sh "$script" >"$root/out"
check "the administrators are in docker" test "$(members docker)" == alice,dodo
check "dodo added, once" test "$(cat "$FAKE_CALLS")" == "-a dodo docker"
check "and said" grep -qx 'dodo added to the group docker' "$root/out"
check "both are done" test "$(cat "$SHERLOCKOS_DOCKER_GROUP_STATE")" == "$(printf 'dodo\nalice')"

# Taken out by hand: the next boot leaves it out; an administrator added later gets it; a name
# left in wheel without its account is passed over.
printf 'wheel:x:998:dodo,ghost,alice,carol\ndocker:x:970:alice\nusers:x:984:bob\n' >"$FAKE_GROUP"
sh "$script"
check "one taken out stays out, a new one is added" test "$(members docker)" == alice,carol
sh "$script"
check "a second run changes nothing" test "$(members docker)" == alice,carol
check "bob, no administrator, is never added" test "$(grep -c bob "$FAKE_CALLS")" == 0
check "nor ghost, without an account" test "$(grep -c ghost "$FAKE_CALLS")" == 0
printf 'test-docker-group: passed\n'
