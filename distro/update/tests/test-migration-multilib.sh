#!/usr/bin/env bash
# Tests the migration 0004-multilib on a throwaway folder standing for /, on any machine with sh
# and sed: [multilib] turned on in the pacman.conf the disk's build wrote, nothing else changed, run
# twice; one already on, or changed by its user, left. `just test-update`, and the `scripts` job of
# the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
migration="$here/../migrations/0004-multilib"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
export SHERLOCKOS_ROOT="$root"
conf="$root/etc/pacman.conf"
mkdir -p "$root/etc"

# The end of Arch's pacman.conf as distro/disk/build.sh left it before lot S-16.
installed() {
    cat >"$conf" <<'CONF'
[sherlockos]
SigLevel = Required DatabaseRequired
Include = /etc/pacman.d/sherlockos-mirrors/sherlockos

[core]
Include = /etc/pacman.d/sherlockos-mirrors/arch

[extra]
Include = /etc/pacman.d/sherlockos-mirrors/arch

# If you want to run 32 bit applications on your x86_64 system,
# enable the multilib repositories as required here.

#[multilib-testing]
#Include = /etc/pacman.d/sherlockos-mirrors/arch

#[multilib]
#Include = /etc/pacman.d/sherlockos-mirrors/arch

# An example of a custom package repository.  See the pacman manpage for
# tips on creating your own repositories.
#[custom]
#SigLevel = Optional TrustAll
#Server = file:///home/custompkgs
CONF
    cp "$conf" "$root/before"
}

installed
sh "$migration" >"$root/out"
check "[multilib] turned on, through the update service's mirrorlist" test \
    "$(sed -n '/^\[multilib\]$/{n;p}' "$conf")" == 'Include = /etc/pacman.d/sherlockos-mirrors/arch'
check "only its two lines changed" test "$(diff "$root/before" "$conf" | grep -c '^[<>]')" == 4
check "[multilib-testing] left off" grep -qx '#\[multilib-testing\]' "$conf"
check "and said" grep -q 'turned on' "$root/out"
check "the file's mode kept" test "$(stat -c %a "$conf")" == 644
cp "$conf" "$root/first"
sh "$migration" >"$root/out"
check "a second run changes nothing" cmp -s "$root/first" "$conf"
check "and says nothing" test ! -s "$root/out"

# Turned on by its user, with Arch's mirrorlist: left.
installed
sed -i 's/^#\[multilib\]$/[multilib]/; $a Include = /etc/pacman.d/mirrorlist' "$conf"
cp "$conf" "$root/user"
sh "$migration"
check "one turned on by its user is left" cmp -s "$root/user" "$conf"

# Its lines changed or removed by its user: left, and said.
installed
sed -i '/^#\[multilib\]$/{n;s|.*|#Include = /etc/pacman.d/mirrorlist|}' "$conf"
cp "$conf" "$root/user"
sh "$migration" >"$root/out"
check "another mirrorlist of its user's: left" cmp -s "$root/user" "$conf"
check "and said" grep -q 'left as it is' "$root/out"
installed
sed -i '/multilib\]$/,+1d' "$conf"
cp "$conf" "$root/user"
sh "$migration" >/dev/null
check "lines removed by its user: left" cmp -s "$root/user" "$conf"

rm -f "$conf"
check "no pacman.conf: nothing" sh "$migration"
checks_end
