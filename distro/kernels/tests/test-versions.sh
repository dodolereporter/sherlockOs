#!/usr/bin/env bash
# Tests the versions of the modules the kernel set builds (lot S-33), in the Arch container for
# pacman's vercmp: whichever line of distro/kernels/set moves, alone or with others, each package
# gets a newer version, so that pacman installs the module built for the new kernel with it; and
# it still depends on the exact versions it was built for. `just test-update`, and the `scripts`
# job of the CI.
# shellcheck disable=SC2030,SC2031 # Each version is read in a subshell of its own, on purpose.
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
failed=0

# version RECIPE LINUX LINUX_LTS OTHER: the full version (pkgver-pkgrel) the recipe gives.
version() {
    (
        export SHERLOCKOS_LINUX="$2" SHERLOCKOS_LINUX_LTS="$3" SHERLOCKOS_NVIDIA="$4"
        # shellcheck source=/dev/null
        . "$repo/distro/packages/$1/PKGBUILD"
        # shellcheck disable=SC2154 # Set by the recipe.
        printf '%s-%s\n' "$pkgver" "$pkgrel"
    )
}

# newer RECIPE WHAT OLD... -- NEW...: the version of NEW is above that of OLD.
newer() {
    local recipe="$1" what="$2" old new
    old="$(version "$recipe" "$3" "$4" "$5")"
    new="$(version "$recipe" "$6" "$7" "$8")"
    if [[ "$(vercmp "$new" "$old")" == 1 ]]; then
        printf 'test-versions: %s: %s: %s after %s\n' "$recipe" "$what" "$new" "$old"
    else
        printf 'test-versions: %s: %s: %s is not newer than %s\n' "$recipe" "$what" "$new" "$old" >&2
        failed=1
    fi
}

# The recipes of distro/packages the kernel set builds.
recipes=(nvidia-open)
for recipe in "${recipes[@]}"; do
    newer "$recipe" "linux moves alone" 7.3.6.arch1-1 6.18.65-1 620.73.04-1 \
        7.3.7.arch1-1 6.18.65-1 620.73.04-1
    newer "$recipe" "linux-lts moves alone" 7.3.6.arch1-1 6.18.65-1 620.73.04-1 \
        7.3.6.arch1-1 6.18.66-1 620.73.04-1
    newer "$recipe" "a kernel's rebuild alone" 7.3.6.arch1-1 6.18.65-1 620.73.04-1 \
        7.3.6.arch1-2 6.18.65-1 620.73.04-1
    newer "$recipe" "the module moves alone" 7.3.6.arch1-1 6.18.65-1 620.73.04-1 \
        7.3.6.arch1-1 6.18.65-1 620.84.01-1
    newer "$recipe" "everything moves" 7.3.6.arch1-1 6.18.65-1 620.73.04-1 \
        7.4.1.arch1-1 6.18.70-1 625.10-1
    newer "$recipe" "a kernel's first point release" 7.4.arch1-1 6.18.65-1 620.73.04-1 \
        7.4.1.arch1-1 6.18.65-1 620.73.04-1
    newer "$recipe" "a minor kernel moves past a major one's digits" 7.3.9.arch1-1 6.18.65-1 \
        620.73.04-1 7.3.10.arch1-1 6.18.65-1 620.73.04-1
done
# From the versions published before lot S-33, NVIDIA's alone with ".1" for ours.
old=620.73.04-1.1
new="$(version nvidia-open 7.3.6.arch1-1 6.18.65-1 620.73.04-1)"
if [[ "$(vercmp "$new" "$old")" == 1 ]]; then
    printf 'test-versions: nvidia-open: %s after the published %s\n' "$new" "$old"
else
    printf 'test-versions: nvidia-open: %s is not newer than the published %s\n' "$new" "$old" >&2
    failed=1
fi
# Still the exact versions it was built for: each package function sets its dependencies, then
# calls _package_for, which prints them here.
deps="$(
    export SHERLOCKOS_LINUX=7.3.6.arch1-1 SHERLOCKOS_LINUX_LTS=6.18.65-1 SHERLOCKOS_NVIDIA=620.73.04-1
    # shellcheck source=/dev/null
    . "$repo/distro/packages/nvidia-open/PKGBUILD"
    # shellcheck disable=SC2154,SC2317 # Set by the package's function, which calls it.
    _package_for() { printf '%s %s\n' "$2" "${depends[*]}"; }
    package_nvidia-open
    package_nvidia-open-lts
)"
for expected in "nvidia-open linux=7.3.6.arch1-1 nvidia-utils=620.73.04 libglvnd" \
    "nvidia-open-lts linux-lts=6.18.65-1 nvidia-utils=620.73.04 libglvnd"; do
    if grep -qxF "$expected" <<<"$deps"; then
        printf 'test-versions: %s\n' "$expected"
    else
        printf 'test-versions: expected "%s", got:\n%s\n' "$expected" "$deps" >&2
        failed=1
    fi
done
[[ "$failed" == 0 ]] || exit 1
printf 'test-versions: passed\n'
