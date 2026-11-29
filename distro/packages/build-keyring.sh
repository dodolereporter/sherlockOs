#!/usr/bin/env bash
# Builds the sherlockos-keyring package and adds it to distro/output/repo, after build.sh, in the
# Arch container (distro/arch/container.sh, as root). Called by `just packages` and by the CI.
# Without the public key (sherlockos-keyring/sherlockos.key) it builds nothing and says so: the
# repository is then never published (docs/publishing.md).
set -euo pipefail

repo=/repo
output="$repo/distro/output/repo"
recipe="$repo/distro/packages/sherlockos-keyring"
work=/home/builder/sherlockos-keyring

fail() {
    printf 'keyring: %s\n' "$*" >&2
    exit 1
}

[[ -f "$recipe/PKGBUILD" ]] || fail "run in the Arch container, repository on /repo (just packages)"
[[ -f "$output/sherlockos.db.tar.zst" ]] || fail "no repository in distro/output/repo: build.sh first"
if [[ ! -f "$recipe/sherlockos.key" ]]; then
    printf 'keyring: no public key in %s yet: no sherlockos-keyring package\n' \
        "distro/packages/sherlockos-keyring/sherlockos.key"
    exit 0
fi

# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
give_back() {
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$repo/distro/output" /var/cache/pacman/pkg \
        2>/dev/null || true
}
trap give_back EXIT
arch_setup gnupg

rm -rf "$work"
install -d -o builder -g builder "$work"
install -m 644 -o builder -g builder \
    "$recipe/PKGBUILD" "$recipe/sherlockos-keyring.install" "$recipe/sherlockos.key" \
    "$recipe/sherlockos-trusted" "$recipe/sherlockos-revoked" "$work/"
(cd "$work" && runuser -u builder -- makepkg --force --noconfirm --nodeps)

cp "$work"/sherlockos-keyring-*.pkg.tar.zst "$output/"
(cd "$output" && repo-add --quiet sherlockos.db.tar.zst ./sherlockos-keyring-*.pkg.tar.zst)
for link in sherlockos.db sherlockos.files; do
    cp --remove-destination "$output/$link.tar.zst" "$output/$link"
done
printf 'keyring: %s added to the repository\n' "$(basename "$work"/sherlockos-keyring-*.pkg.tar.zst)"
