#!/usr/bin/env bash
# Builds the SherlockOS install key with mkarchiso, from the profile of distro/image/profile and
# the [sherlockos] repository of distro/output/repo, in the privileged Arch container
# (distro/arch/container.sh --privileged, as root). Called by `just image` and by the CI.
# How to use it: docs/image.md.
#
# Writes distro/output/image/sherlockos-<version>-x86_64.iso, an ISO that is also a disk image.
set -euo pipefail

repo=/repo
packages="$repo/distro/output/repo"
output="$repo/distro/output/image"
work=/var/tmp/sherlockos-image

# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"

fail() {
    printf 'image: %s\n' "$*" >&2
    exit 1
}

[[ -f "$repo/distro/image/profile/profiledef.sh" ]] ||
    fail "run in the Arch container, repository on /repo (just image)"
[[ -f "$packages/sherlockos.db" ]] || fail "no repository in distro/output/repo: just packages first"

give_back() {
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$repo/distro/output" /var/cache/pacman/pkg \
        2>/dev/null || true
}
trap give_back EXIT

arch_setup archiso git

# The kernels, their NVIDIA modules and NVIDIA's libraries come from the kernel set, added to
# our repository: Arch's never get in first (ADR 0042).
"$repo/distro/kernels/merge.sh"

# The version and the date of the image are those of the commit, as for the packages.
git=(git -c safe.directory="$repo" -C "$repo")
workspace="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml")"
SHERLOCKOS_VERSION="$workspace.r$("${git[@]}" rev-list --count HEAD).g$("${git[@]}" rev-parse --short=10 HEAD)"
SOURCE_DATE_EPOCH="$("${git[@]}" log -1 --format=%ct HEAD)"
export SHERLOCKOS_VERSION SOURCE_DATE_EPOCH
printf 'image: version %s\n' "$SHERLOCKOS_VERSION"

rm -rf "$work"
install -d "$work"
cp -a "$repo/distro/image/profile" "$work/profile"

# Our repository first, so that a package of ours wins over one of Arch with the same name. It is
# the one this build has just made, read from the disk: its signatures, if any, add nothing here.
section="[sherlockos]
SigLevel = Optional TrustAll
Server = file://$packages"
if [[ -f "$packages/DEVELOPMENT" ]]; then
    printf 'image: the repository is a development build, not signed\n'
fi
with_repository() {
    local file="$1" line
    while IFS= read -r line; do
        if [[ "$line" == '#SHERLOCKOS-REPOSITORY#' ]]; then
            printf '%s\n' "$section"
        else
            printf '%s\n' "$line"
        fi
    done <"$file"
}
with_repository "$repo/distro/image/profile/pacman.conf" |
    sed "/^\[options\]/a $SHERLOCKOS_XFER" >"$work/profile/pacman.conf"
grep -q '^\[sherlockos\]$' "$work/profile/pacman.conf" || fail "pacman.conf lost its #SHERLOCKOS-REPOSITORY# line"

# The booted system reads Arch at the same date as the build: `pacman -Syu` brings it to the date
# of the next image, never further.
install -D -m 644 /etc/pacman.d/mirrorlist "$work/profile/airootfs/etc/pacman.d/mirrorlist"

rm -rf "$output"
mkarchiso -v -w "$work/build" -o "$output" "$work/profile"

# Our packages must be in the image, at the version of the repository.
pkglist="$(find "$work/build" -name 'pkglist.x86_64.txt' -print -quit)"
[[ -n "$pkglist" ]] || fail "mkarchiso wrote no package list"
grep -E '^(sherlockos-|sherlockd )' "$pkglist" || fail "none of our packages is in the image"

rm -rf "$work"
printf 'image: written in distro/output/image:\n'
ls -l "$output"
