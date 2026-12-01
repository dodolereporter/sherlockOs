#!/usr/bin/env bash
# Builds our packages of architecture `any` and adds them to distro/output/repo, after build.sh,
# in the Arch container (distro/arch/container.sh, as root). Called by `just packages` and by the
# CI:
#
# - sherlockos-update, from distro/update (docs/updates.md), at the version of our other packages;
# - sherlockos-keyring, once the public key is in sherlockos-keyring/sherlockos.key. Without it,
#   no keyring package, said, and the repository is never published (docs/publishing.md).
set -euo pipefail

repo=/repo
output="$repo/distro/output/repo"
packages="$repo/distro/packages"

fail() {
    printf 'packages-any: %s\n' "$*" >&2
    exit 1
}

[[ -f "$packages/sherlockos-update/PKGBUILD" ]] || fail "run in the Arch container, repository on /repo (just packages)"
[[ -f "$output/sherlockos.db.tar.zst" ]] || fail "no repository in distro/output/repo: build.sh first"

# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
give_back() {
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$repo/distro/output" /var/cache/pacman/pkg \
        2>/dev/null || true
}
trap give_back EXIT
arch_setup git

# The version of build.sh: <workspace version>.r<number of commits>.g<commit>.
git=(git -c safe.directory="$repo" -C "$repo")
workspace="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml")"
SHERLOCKOS_PKGVER="$workspace.r$("${git[@]}" rev-list --count HEAD).g$("${git[@]}" rev-parse --short=10 HEAD)"

# build NAME FILE...: the recipe of NAME with the files given beside it, built as the builder,
# then added to the repository.
build() {
    local name="$1" work="/home/builder/$1"
    shift
    rm -rf "$work"
    install -d -o builder -g builder "$work"
    install -m 644 -o builder -g builder "$packages/$name/PKGBUILD" "$@" "$work/"
    (cd "$work" && runuser -u builder -- env SHERLOCKOS_PKGVER="$SHERLOCKOS_PKGVER" \
        makepkg --force --noconfirm --nodeps)
    cp "$work/$name"-*.pkg.tar.zst "$output/"
    (cd "$output" && repo-add --quiet sherlockos.db.tar.zst ./"$name"-*.pkg.tar.zst)
    printf 'packages-any: %s added to the repository\n' "$(basename "$work/$name"-*.pkg.tar.zst)"
}

shopt -s nullglob
build sherlockos-update "$repo"/distro/update/{sherlockos-update,sherlockos-update-modules,sherlockos-update-notify,sherlockos-update-settings,sherlockos-migrate,sherlockos-pacnew} \
    "$repo"/distro/update/*.{service,timer,rules,policy} "$repo"/distro/update/update.{conf,schema.json} \
    "$repo"/distro/update/migrations/[0-9][0-9][0-9][0-9]-*
shopt -u nullglob
if [[ -f "$packages/sherlockos-keyring/sherlockos.key" ]]; then
    build sherlockos-keyring "$packages/sherlockos-keyring/"{sherlockos-keyring.install,sherlockos.key,sherlockos-trusted,sherlockos-revoked}
else
    printf 'packages-any: no public key in %s yet: no sherlockos-keyring package\n' \
        "distro/packages/sherlockos-keyring/sherlockos.key"
fi
for link in sherlockos.db sherlockos.files; do
    cp --remove-destination "$output/$link.tar.zst" "$output/$link"
done
