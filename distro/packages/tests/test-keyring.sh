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

root="$(mktemp -d)"
chmod 755 "$root"
trap 'rm -rf "$root"' EXIT
make_key "$root"

build="$root/build"
install -d "$build"
cp "$repo/distro/packages/sherlockos-keyring/PKGBUILD" \
    "$repo/distro/packages/sherlockos-keyring/sherlockos-keyring.install" "$build/"
cp "$KEY_PUBLIC" "$build/sherlockos.key"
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
checks_end
