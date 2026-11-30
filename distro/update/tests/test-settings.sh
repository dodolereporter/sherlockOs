#!/usr/bin/env bash
# Tests sherlockos-update-settings on a throwaway update.conf, on any machine with bash and the
# coreutils: each key changed in its line, the comments and the other lines kept, a key added,
# a value or a key refused leaving the file as it was, the addresses never changed from there,
# and the file written read back by sherlockos-update's own rules. `just test-update`, and the
# `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
settings="$here/../sherlockos-update-settings"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
export SHERLOCKOS_UPDATE_CONF="$root/etc/update.conf"
not() {
    ! "$@" >/dev/null 2>&1
}

check "no file yet: it is made" "$settings" mode=notify
check "with that key only" test "$(cat "$SHERLOCKOS_UPDATE_CONF")" == mode=notify

cp "$here/../update.conf" "$SHERLOCKOS_UPDATE_CONF"
before="$(cat "$SHERLOCKOS_UPDATE_CONF")"
check "the installed file: three keys at once" "$settings" mode=never time=04:30 min_battery=25
after="$(cat "$SHERLOCKOS_UPDATE_CONF")"
check "each in its line" test "$(grep -c -E '^(mode|time|min_battery)=' <<<"$after")" == 3
check "the mode" grep -qx mode=never <<<"$after"
check "the time" grep -qx time=04:30 <<<"$after"
check "the battery" grep -qx min_battery=25 <<<"$after"
check "the comments stay, in their place" \
    test "$(grep '^#' <<<"$before")" == "$(grep '^#' <<<"$after")"
check "as many lines as before" test "$(wc -l <<<"$before")" == "$(wc -l <<<"$after")"
check "readable by everyone, as the package installs it" test "$(stat -c %a "$SHERLOCKOS_UPDATE_CONF")" == 644

printf 'mode=auto\n# mine\nfuture=1\nmode = notify\n' >"$SHERLOCKOS_UPDATE_CONF"
"$settings" mode=never >/dev/null
check "the last line of a key, the one that counts, is replaced" \
    test "$(cat "$SHERLOCKOS_UPDATE_CONF")" == "$(printf 'mode=auto\n# mine\nfuture=1\nmode=never')"
"$settings" time=22:00 >/dev/null
check "a key the file lacks is added at the end" \
    test "$(tail -n 1 "$SHERLOCKOS_UPDATE_CONF")" == time=22:00

kept="$(cat "$SHERLOCKOS_UPDATE_CONF")"
for refused in mode=sometimes time=24:00 time=3:00 min_battery=101 min_battery=-1 \
    index_url=https://example.org/index.asc releases_url=file:///tmp archive_url=x "mode=auto never" \
    mode time=; do
    check "refused: $refused" not "$settings" "$refused"
done
check "a valid pair beside a refused one: nothing written" not "$settings" mode=auto time=99:99
check "nothing written by any of them" test "$(cat "$SHERLOCKOS_UPDATE_CONF")" == "$kept"
check "nothing to change: refused" not "$settings"
check "more than the three keys: refused" not "$settings" mode=auto time=01:00 min_battery=1 mode=auto

# What it writes, sherlockos-update reads without a warning (its rules, as root only: read here
# by the same expressions).
cp "$here/../update.conf" "$SHERLOCKOS_UPDATE_CONF"
"$settings" mode=notify time=00:00 min_battery=0 >/dev/null
check "sherlockos-update's own rules accept every line" \
    not grep -v -E '^(#.*|$|mode=(auto|notify|never)|time=([01][0-9]|2[0-3]):[0-5][0-9]|min_battery=[0-9]{1,3})$' \
    "$SHERLOCKOS_UPDATE_CONF"
checks_end
