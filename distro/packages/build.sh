#!/usr/bin/env bash
# Builds our packages and the [sherlockos] pacman repository from the commit checked out, in the
# Arch container (distro/arch/container.sh, as root). Called by `just packages` and by the CI.
# How to use it: docs/packages.md.
#
# Writes distro/output/repo/: the packages, the database sherlockos.db, and the file
# DEVELOPMENT, which says that the repository is not signed. distro/packages/sign.sh signs it.
set -euo pipefail

repo=/repo
output="$repo/distro/output/repo"
recipe="$repo/distro/packages/sherlockos"
work=/home/builder/sherlockos

# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
# shellcheck source=distro/packages/version.sh
. "$repo/distro/packages/version.sh"

fail() {
    printf 'packages: %s\n' "$*" >&2
    exit 1
}

[[ -f "$recipe/PKGBUILD" ]] || fail "run in the Arch container, repository on /repo (just packages)"

# The files written in the repository go back to the host user, whatever happens.
give_back() {
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$repo/distro/output" /var/cache/pacman/pkg \
        2>/dev/null || true
}
trap give_back EXIT

arch_setup git namcap

git=(git -c safe.directory="$repo" -C "$repo")
if [[ "$("${git[@]}" rev-parse --is-shallow-repository)" == true ]]; then
    fail "the clone is shallow: the version counts the commits (fetch-depth: 0 in the CI)"
fi
# The version (ADR 0046): VERSION, checked by its tests and against the workspace's; the packages
# of a commit tagged v<VERSION> carry it alone, the others <version>.r<commits>.g<commit>, which
# grows with every commit, so that pacman -Syu takes the new build.
"$repo/distro/tests/versions.sh" >/dev/null || fail "the tests of the version numbers fail: distro/tests/versions.sh"
SHERLOCKOS_VERSION="$(<"$repo/VERSION")"
version_check "$SHERLOCKOS_VERSION" || fail "VERSION is not YEAR.MAJOR.MINOR[-beta.N]: $SHERLOCKOS_VERSION"
workspace="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml")"
[[ "$workspace" == "$SHERLOCKOS_VERSION" ]] ||
    fail "the workspace's version ($workspace) is not the one of VERSION ($SHERLOCKOS_VERSION)"
commit="$("${git[@]}" rev-parse --short=10 HEAD)"
SHERLOCKOS_PKGVER="$(version_build "$repo")"
export SHERLOCKOS_VERSION SHERLOCKOS_PKGVER
# The mascot's model: the revision and the checksum the justfile pins (`just mascot`).
SHERLOCKOS_MASCOT_REVISION="$(sed -n 's/^mascot_revision := "\(.*\)"$/\1/p' "$repo/justfile")"
SHERLOCKOS_MASCOT_SHA256="$(sed -n 's/^mascot_sha256 := "\(.*\)"$/\1/p' "$repo/justfile")"
[[ "$SHERLOCKOS_MASCOT_REVISION" =~ ^[0-9a-f]{40}$ && "$SHERLOCKOS_MASCOT_SHA256" =~ ^[0-9a-f]{64}$ ]] ||
    fail "the justfile has no mascot_revision or mascot_sha256"
# Its seasonal outfits (lot M-02): `<name>=<SHA-256>` for each line of assets/mascot/seasons.sha256.
SHERLOCKOS_MASCOT_SEASONS="$(sed -n 's/^\([0-9a-f]\{64\}\)  sherlock-\([a-z_]*\)\.glb$/\2=\1/p' \
    "$repo/assets/mascot/seasons.sha256" | tr '\n' ' ')"
[[ -n "$SHERLOCKOS_MASCOT_SEASONS" ]] || fail "assets/mascot/seasons.sha256 lists no outfit"
export SHERLOCKOS_MASCOT_REVISION SHERLOCKOS_MASCOT_SHA256 SHERLOCKOS_MASCOT_SEASONS
printf 'packages: version %s\n' "$SHERLOCKOS_PKGVER"
if [[ -n "$("${git[@]}" status --porcelain --untracked-files=no)" ]]; then
    printf 'packages: changes not committed are left out, the build takes commit %s\n' "$commit"
fi

# The recipe, its install scripts and the source archive of the commit, in the builder's home.
rm -rf "$work"
install -d -o builder -g builder "$work"
install -m 644 -o builder -g builder "$recipe/PKGBUILD" "$recipe"/*.install "$work/"
"${git[@]}" archive --format=tar.gz --prefix="sherlockos-$SHERLOCKOS_PKGVER/" \
    --output="$work/sherlockos-$SHERLOCKOS_PKGVER.tar.gz" HEAD
chown builder:builder "$work/sherlockos-$SHERLOCKOS_PKGVER.tar.gz"

# A cargo target kept from the builds before (container.sh, ARCH_CARGO_TARGET): the builder's.
if [[ -n "${SHERLOCKOS_CARGO_TARGET_DIR:-}" ]]; then
    chown builder:builder "$SHERLOCKOS_CARGO_TARGET_DIR"
    printf 'packages: cargo target kept from the builds before, %s\n' \
        "$(du -sh "$SHERLOCKOS_CARGO_TARGET_DIR" 2>/dev/null | cut -f1)"
fi

# makepkg does not run as root: the build dependencies of the recipe are installed here, from
# its .SRCINFO, then the builder builds without makepkg checking them again.
as_builder() {
    runuser -u builder -- env CARGO_HOME=/cache/cargo SHERLOCKOS_PKGVER="$SHERLOCKOS_PKGVER" \
        SHERLOCKOS_CARGO_TARGET_DIR="${SHERLOCKOS_CARGO_TARGET_DIR:-}" \
        SHERLOCKOS_VERSION="$SHERLOCKOS_VERSION" \
        SHERLOCKOS_MASCOT_REVISION="$SHERLOCKOS_MASCOT_REVISION" \
        SHERLOCKOS_MASCOT_SHA256="$SHERLOCKOS_MASCOT_SHA256" \
        SHERLOCKOS_MASCOT_SEASONS="$SHERLOCKOS_MASCOT_SEASONS" "$@"
}
mapfile -t needed < <(cd "$work" && as_builder makepkg --printsrcinfo |
    sed -n 's/^\tmakedepends = //p')
[[ ${#needed[@]} -gt 0 ]] || fail "no makedepends read from the recipe"
pacman -S --noconfirm --needed --asdeps "${needed[@]}"

(cd "$work" && as_builder makepkg --force --noconfirm --nodeps)

rm -rf "$output"
install -d "$output"
cp "$work"/*.pkg.tar.zst "$output/"

# The other programs we package, from their authors' sources at a pinned version (one folder each
# in distro/packages, beside sherlockos). Never our own recipes, which other scripts build:
# sherlockos-* (this script above, build-any.sh, build-keyring.sh), nvidia-open and broadcom-wl
# (the kernel set, distro/kernels).
for other in "$repo"/distro/packages/*/PKGBUILD; do
    folder="$(dirname "$other")"
    name="$(basename "$folder")"
    case "$name" in sherlockos | sherlockos-* | nvidia-open | broadcom-wl) continue ;; esac
    rm -rf "${work:?}-$name"
    install -d -o builder -g builder "$work-$name"
    # The whole folder: a recipe may come with its .install or other local files.
    cp -a "$folder/." "$work-$name/"
    chown -R builder:builder "$work-$name"
    mapfile -t needed < <(cd "$work-$name" && as_builder makepkg --printsrcinfo |
        sed -n 's/^\tmakedepends = //p')
    if [[ ${#needed[@]} -gt 0 ]]; then
        pacman -S --noconfirm --needed --asdeps "${needed[@]}"
    fi
    (cd "$work-$name" && as_builder makepkg --force --noconfirm --nodeps)
    cp "$work-$name"/*.pkg.tar.zst "$output/"
done
(cd "$output" && repo-add --quiet sherlockos.db.tar.zst ./*.pkg.tar.zst)
# pacman reads sherlockos.db: plain files rather than repo-add's links, which some uploads lose.
for link in sherlockos.db sherlockos.files; do
    cp --remove-destination "$output/$link.tar.zst" "$output/$link"
done
printf '%s\n' "Development build of commit $commit, not signed: never publish it as the" \
    "release repository (docs/packages.md)." >"$output/DEVELOPMENT"

# Advice of namcap on each package, for the log: missing or useless dependencies.
for package in "$output"/*.pkg.tar.zst; do
    namcap "$package" || true
done
# The base and the modules resolve, each alone and together; the transition without [multilib]
# (ADR 0060).
"$repo/distro/packages/check-modules.sh" "$output"
printf 'packages: repository in distro/output/repo:\n'
ls -l "$output"
