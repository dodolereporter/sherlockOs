#!/usr/bin/env bash
# Runs a command in the Arch Linux container, where our packages and the image are built
# (ADR 0040). Called by `just packages` and by the CI. How to use it: docs/packages.md.
#
#   container.sh [--privileged] [--signing-key] <command> [arguments]
#
# The repository is mounted on /repo. The command runs as root in the container: it is one of
# the scripts of distro/packages or distro/image, which drop to an unprivileged user to build.
# --privileged is for mkarchiso, which mounts file systems. --signing-key passes
# PACMAN_SIGNING_KEY and PACMAN_SIGNING_KEY_ID to the container, for sign.sh only.
#
# Environment variables:
#   ARCH_CACHE          folder of the pacman and cargo caches on the host,
#                       ${XDG_CACHE_HOME:-$HOME/.cache}/sherlockos/arch by default
#   ARCH_CARGO_TARGET   folder on the host kept as cargo's target folder by the packages' build,
#                       so that the next build only compiles what changed (the CI's runners,
#                       docs/packages.md); unset, each build starts from nothing
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
# archlinux:base-devel-20261122.0.629543, read on Docker Hub on 2026-11-28. The packages come
# from the archive at the date of distro/arch/snapshot, not from this image: it only needs pacman.
image="docker.io/library/archlinux:base-devel-20261122.0.629543@sha256:949ecb1661609ab7e8f6854ba03efd62792e7a796313738e94b040c095c20d91"
cache="${ARCH_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/sherlockos/arch}"

fail() {
    printf 'arch-container: %s\n' "$*" >&2
    exit 2
}

command -v docker >/dev/null || fail "docker not found, see docs/build.md"

options=(--rm --init --interactive --volume "$repo:/repo" --workdir /repo)
while [[ "${1:-}" == --* ]]; do
    case "$1" in
        --privileged) options+=(--privileged) ;;
        --signing-key) options+=(--env PACMAN_SIGNING_KEY --env PACMAN_SIGNING_KEY_ID) ;;
        *) fail "unknown option: $1" ;;
    esac
    shift
done
[[ $# -gt 0 ]] || fail "usage: container.sh [--privileged] [--signing-key] <command> [arguments]"

# The files written in the repository belong to the host user, never to root: the scripts give
# them back to this uid and gid, and build as a user with the same ones.
uid="$(id -u)"
gid="$(id -g)"
if [[ "$uid" == 0 ]]; then
    uid=1000
    gid=1000
fi
options+=(--env "HOST_UID=$uid" --env "HOST_GID=$gid")

# Downloaded packages and crates are kept between runs. Checked before creating the folder, so
# that nothing is left in the repository.
cache="$(realpath -m "$cache")"
case "$cache/" in
    "$(realpath "$repo")/"*) fail "the cache ($cache) must be outside the repository" ;;
esac
mkdir -p "$cache/pacman" "$cache/cargo"
options+=(--volume "$cache/pacman:/var/cache/pacman/pkg" --volume "$cache/cargo:/cache/cargo")
if [[ -n "${ARCH_CARGO_TARGET:-}" ]]; then
    target="$(realpath -m "$ARCH_CARGO_TARGET")"
    case "$target/" in
        "$(realpath "$repo")/"*) fail "the cargo target ($target) must be outside the repository" ;;
    esac
    mkdir -p "$target"
    options+=(--volume "$target:/cache/target" --env SHERLOCKOS_CARGO_TARGET_DIR=/cache/target)
fi

if [[ -t 0 && -t 1 ]]; then
    options+=(--tty)
fi

# The scripts give their files back at their end, but a container stopped from outside (a job
# cancelled, a timeout) never reaches it, and its root-owned files broke the next job's checkout
# on the same runner (lot Q-93). So, whatever ends the container: it is removed, then a second
# container gives distro/output and distro/tests/output back to this user.
name="sherlockos-arch-$$"
options+=(--name "$name")
# shellcheck disable=SC2317 # Called by the trap.
give_back() {
    docker rm --force "$name" >/dev/null 2>&1 || true
    for folder in distro/output distro/tests/output; do
        [[ -e "$repo/$folder" ]] || continue
        docker run --rm --user 0 --entrypoint chown --volume "$repo/distro:/distro" "$image" \
            -R "$(id -u):$(id -g)" "/$folder" >/dev/null 2>&1 || true
    done
}
trap give_back EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
status=0
docker run "${options[@]}" "$image" "$@" || status=$?
exit "$status"
