#!/usr/bin/env bash
# Tests the sherlockos-keyring recipe with a throwaway key, in the Arch container: the package
# holds the keyring files, and installing it makes pacman trust the key. `just test-keyring`, and
# the `scripts` job of the CI.
set -euo pipefail

repo=/repo
here="$repo/distro/packages/tests"
# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/fake-repo.sh"
arch_setup gnupg >/dev/null

not() {
    ! "$@" >/dev/null 2>&1
}
root="$(mktemp -d)"
chmod 755 "$root"
trap 'rm -rf "$root"' EXIT
make_key "$root"

build="$root/build"
install -d "$build"
cp "$repo/distro/packages/sherlockos-keyring/PKGBUILD" \
    "$repo/distro/packages/sherlockos-keyring/sherlockos-keyring.install" "$build/"
cp "$KEY_PUBLIC" "$build/sherlockos.key"
printf '%s:4:\n' "$KEY_PRIMARY" >"$build/sherlockos-trusted"
: >"$build/sherlockos-revoked"
chown -R builder:builder "$build"
(cd "$build" && runuser -u builder -- makepkg --noconfirm --nodeps >/dev/null)
package="$(ls "$build"/sherlockos-keyring-*-any.pkg.tar.zst)"
contents="$(bsdtar -tf "$package")"

check "the package holds the key" grep -qx usr/share/pacman/keyrings/sherlockos.gpg <<<"$contents"
check "the trusted keys" grep -qx usr/share/pacman/keyrings/sherlockos-trusted <<<"$contents"
check "the revoked keys" grep -qx usr/share/pacman/keyrings/sherlockos-revoked <<<"$contents"
check "the primary key is the one trusted" \
    test "$(bsdtar -xOf "$package" usr/share/pacman/keyrings/sherlockos-trusted)" == "$KEY_PRIMARY:4:"
bsdtar -xOf "$package" usr/share/pacman/keyrings/sherlockos.gpg >"$root/keyring.gpg"
printf 'test\n' >"$root/data"
gpg --batch --detach-sign --local-user "$KEY_ID!" --output "$root/data.sig" "$root/data"
check "gpgv checks a signature of the subkey with the key as packaged" \
    gpgv --keyring "$root/keyring.gpg" "$root/data.sig" "$root/data"

check "the package installs" pacman -U --noconfirm "$package"
validity="$(gpg --homedir /etc/pacman.d/gnupg --with-colons --list-keys "$KEY_PRIMARY" 2>/dev/null |
    awk -F: '$1 == "pub" { print $2; exit }')"
check "pacman trusts the key fully once it is installed" test "$validity" == f

# The project's own key, as committed: its trusted file matches it, and its signing subkey is
# valid. A package signed by that subkey is checked on main, once the CI has signed
# (test-signed-repo.sh).
real="$root/real"
install -d "$real"
cp "$repo/distro/packages/sherlockos-keyring/"{PKGBUILD,sherlockos-keyring.install,sherlockos.key,sherlockos-trusted,sherlockos-revoked} "$real/"
chown -R builder:builder "$real"
check "the project's keyring builds" \
    bash -c "cd '$real' && runuser -u builder -- makepkg --noconfirm --nodeps >/dev/null"
real_keys="$(gpg --batch --with-colons --show-keys "$repo/distro/packages/sherlockos-keyring/sherlockos.key")"
# shellcheck disable=SC2016 # awk's fields.
check "its primary key certifies only" \
    awk -F: '$1 == "pub" && $5 == "3376EEDF02A88EAA" && $12 ~ /^c[A-Z]*$/ { found = 1 } END { exit !found }' <<<"$real_keys"
# shellcheck disable=SC2016 # awk's fields.
check "its subkey signs and has not expired" \
    awk -F: -v now="$(date +%s)" '$1 == "sub" && $12 ~ /s/ && ($7 == "" || $7 > now) { found = 1 } END { exit !found }' <<<"$real_keys"
check "the trusted file names its primary key" \
    grep -qx 'B613F8D08D736C7439BB44E13376EEDF02A88EAA:4:' "$repo/distro/packages/sherlockos-keyring/sherlockos-trusted"
wrong="$root/wrong"
cp -r "$real" "$wrong"
rm -f "$wrong"/*.pkg.tar.zst
printf '%s:4:\n' "$KEY_PRIMARY" >"$wrong/sherlockos-trusted"
chown -R builder:builder "$wrong"
check "a trusted file that does not match the key is refused" \
    not bash -c "cd '$wrong' && runuser -u builder -- makepkg --noconfirm --nodeps"
checks_end
