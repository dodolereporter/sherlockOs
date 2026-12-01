#!/usr/bin/env bash
# Tests sherlockos-installer-update (ADR 0055) in the Arch container, against a fake signed
# repository of a throwaway key, on a root of its own: a newer installer installed, the same one
# left, never one older, never one that asks for a newer key, an index not signed or missing
# refused, and the state the window reads. `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

repo=/repo
# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$repo/distro/packages/tests/fake-repo.sh"
arch_setup gnupg >/dev/null

not() {
    ! "$@" >/dev/null 2>&1
}
work="$(mktemp -d)"
chmod 755 "$work"
trap 'rm -rf "$work"' EXIT
update="$repo/distro/packages/sherlockos/installer/sherlockos-installer-update"

make_key "$work" 2>/dev/null
gpg --batch --export "$KEY_PRIMARY" >"$work/test.gpg"
make_package "$work/v1" sherlockos-installer 1.0
make_package "$work/v2" sherlockos-installer 2.0

# The key's running system: version 1.0 installed.
root="$work/root"
install -d "$root/var/lib/pacman"
pacman --root "$root" --dbpath "$root/var/lib/pacman" -U --noconfirm "$work"/v1/*.pkg.tar.zst >/dev/null 2>&1
printf '# generation\n1\n' >"$work/generation"

# release VERSION INSTALLER_KEY [KEY_ID]: the release holds that installer, behind an index asking
# for that generation, signed by the test key (or another).
release() {
    # The release's folder is named by the index's tag: the script reads releases_url/<tag>.
    local tag=repo-2026.11.30-1
    rm -rf "$work/mirror"
    install -d "$work/mirror/$tag" "$work/mirror/repo-current"
    cp "$work/v$1"/*.pkg.tar.zst "$work/mirror/$tag/"
    sign_repo "$work/mirror/$tag" >/dev/null
    printf 'format=1\nserial=20261130000000\ntag=%s\ncommit=0\narch_snapshot=2026/11/27\ninstaller_key=%s\n' "$tag" "$2" |
        gpg --batch --yes --clearsign --local-user "${3:-$KEY_ID}!" --output "$work/mirror/repo-current/sherlockos-index.asc"
}
cat >"$work/source.conf" <<EOF
index_url=file://$work/mirror/repo-current/sherlockos-index.asc
releases_url=file://$work/mirror
keyring=$work/test.gpg
trust_key=$KEY_PUBLIC
trust_fingerprint=$KEY_PRIMARY
EOF
run() {
    SHERLOCKOS_SOURCE_CONF="$work/source.conf" SHERLOCKOS_INSTALLER_KEY="$work/generation" \
        SHERLOCKOS_INSTALLER_ROOT="$root" SHERLOCKOS_INSTALLER_STATE="$work/state" \
        SHERLOCKOS_INSTALLER_WORK="$work/run" "$update" >"$work/out" 2>&1
    local code=$?
    # What the script said, for the log of a failing check.
    sed 's/^/      | /' "$work/out"
    return "$code"
}
result() {
    grep -qx "result=$1" "$work/state"
}
installed() {
    [[ "$(pacman --root "$root" --dbpath "$root/var/lib/pacman" -Q sherlockos-installer | awk '{ print $2 }')" == "$1" ]]
}

release 2 1
check "a newer installer: the script passes" run
check "  it is installed" installed 2.0-1
check "  the state says updated" result updated
check "  and the version that will run" grep -qx 'version=2.0-1' "$work/state"

check "the same installer: the script passes" run
check "  the state says current" result current

release 1 1
check "an older installer: the script passes" run
check "  it is never installed" installed 2.0-1
check "  the state says current" result current

pacman --root "$root" --dbpath "$root/var/lib/pacman" -U --noconfirm "$work"/v1/*.pkg.tar.zst >/dev/null 2>&1
release 2 2
check "an installer for a newer key: the script passes" run
check "  it is not installed" installed 1.0-1
check "  the state says a newer key exists" result newer-key

make_key "$work/other" 2>/dev/null
release 2 1 "$KEY_ID"
check "an index of another key: the script passes" run
check "  nothing is installed" installed 1.0-1
check "  the state says it failed" result failed

sed -i 's|repo-current/sherlockos-index.asc|nowhere/sherlockos-index.asc|' "$work/source.conf"
check "no index: the script passes" run
check "  the state says offline" result offline

rm -f "$work/generation"
check "a key without its generation: the script passes" run
check "  the state says it failed" result failed
checks_end
