#!/usr/bin/env bash
# Tests sherlockos-pacnew with pacman and bsdtar stood in for, in throwaway folders, on any machine
# with bash and diff3: a .pacnew the same as the file removed, a file of ours not changed here
# replaced, changed here merged or left when the changes meet, the files of other packages left,
# the file of before kept. `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
pacnew="$here/../sherlockos-pacnew"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
etc="$root/etc"
export SHERLOCKOS_PACNEW_ETC="$etc" SHERLOCKOS_PACNEW_CACHE="$root/cache" \
    SHERLOCKOS_PACNEW_BACKUP="$root/backup" FAKE_ROOT="$root"
install -d "$root/bin" "$root/cache" "$etc"
# pacman: the group sherlockos, and the owner of a file from $root/owners ("path package" lines).
cat >"$root/bin/pacman" <<'STUB'
#!/usr/bin/env bash
case "$1" in
    -Qqg) printf 'sherlockos-greeter\nsherlockos-update\n' ;;
    -Qqo) awk -v path="$2" '$1 == path { print $2; found = 1 } END { exit !found }' "$FAKE_ROOT/owners" ;;
esac
STUB
# bsdtar -xOf ARCHIVE PATH: the file of the fake archive, a folder named ARCHIVE.d.
cat >"$root/bin/bsdtar" <<'STUB'
#!/usr/bin/env bash
cat "$2.d/$3"
STUB
chmod +x "$root/bin/"*
export PATH="$root/bin:$PATH"
printf 'sherlockos-greeter 1.0-1 1.1-1\nsherlockos-update 1.0-1 1.1-1\nnano 8.0-1 8.1-1\n' >"$root/plan"
# shipped PACKAGE VERSION PATH CONTENT: PATH as the cached package PACKAGE-VERSION holds it.
shipped() {
    local folder="$root/cache/$1-$2-any.pkg.tar.zst.d"
    mkdir -p "$(dirname "$folder/${3#/}")"
    printf '%s' "$4" >"$folder/${3#/}"
    : >"$root/cache/$1-$2-any.pkg.tar.zst"
}
# file PATH CONTENT NEW OWNER: the file installed, its .pacnew, and its owner.
file() {
    mkdir -p "$(dirname "$1")"
    printf '%s' "$2" >"$1"
    printf '%s' "$3" >"$1.pacnew"
    printf '%s %s\n' "$1" "$4" >>"$root/owners"
}

file "$etc/same.conf" $'a\n' $'a\n' sherlockos-update
file "$etc/greetd/sherlockos.toml" $'one\ntwo\n' $'one\nTWO\n' sherlockos-greeter
shipped sherlockos-greeter 1.0-1 "$etc/greetd/sherlockos.toml" $'one\ntwo\n'
file "$etc/sherlockos/update.conf" $'mode=notify\n\ntime=03:00\nmin_battery=40\n' \
    $'mode=auto\n\ntime=03:00\nmin_battery=30\n' sherlockos-update
shipped sherlockos-update 1.0-1 "$etc/sherlockos/update.conf" $'mode=auto\n\ntime=03:00\nmin_battery=40\n'
file "$etc/sherlockos/clash.conf" $'value=mine\n' $'value=new\n' sherlockos-update
shipped sherlockos-update 1.0-1 "$etc/sherlockos/clash.conf" $'value=old\n'
file "$etc/nanorc" $'mine\n' $'new\n' nano
file "$etc/sherlockos/nobase.conf" $'mine\n' $'new\n' sherlockos-greeter

"$pacnew" merge "$root/plan" >"$root/out"
check "the same content: the .pacnew is removed" test ! -e "$etc/same.conf.pacnew"
check "ours, not changed here: replaced" test "$(cat "$etc/greetd/sherlockos.toml")" == $'one\nTWO'
check "and its .pacnew gone" test ! -e "$etc/greetd/sherlockos.toml.pacnew"
check "ours, changed here on other lines: merged" \
    test "$(cat "$etc/sherlockos/update.conf")" == $'mode=notify\n\ntime=03:00\nmin_battery=30'
check "the file of before is kept" test "$(head -n 1 "$root/backup$etc/sherlockos/update.conf")" == mode=notify
check "ours, the same line changed here and in the package: left" \
    test "$(cat "$etc/sherlockos/clash.conf")" == value=mine
check "with its .pacnew" test -e "$etc/sherlockos/clash.conf.pacnew"
check "and named for the user" grep -qx "review $etc/sherlockos/clash.conf" "$root/out"
check "another package's file: left" test "$(cat "$etc/nanorc")" == mine
check "and named for the user" grep -qx "review $etc/nanorc" "$root/out"
check "ours, without the package of before in the cache: left" grep -qx "review $etc/sherlockos/nobase.conf" "$root/out"
check "three files for the user" test "$(grep -c '^review ' "$root/out")" == 3
check "each step said" grep -q "update.conf: the change made here and the version of sherlockos-update merged" "$root/out"
"$pacnew" merge "$root/plan" >"$root/out"
check "a second run changes nothing, and names the same files" test "$(grep -c '^review ' "$root/out")" == 3
checks_end
