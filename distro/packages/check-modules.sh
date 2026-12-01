#!/usr/bin/env bash
# Checks that the base and the modules of ADR 0060 resolve, in the Arch container, against the
# repository just built and Arch's archive at the date of distro/arch/snapshot, on an empty system:
# the base alone, the base with each module, every module together, with [multilib] on; and the
# meta-package of transition, sherlockos-desktop, with [multilib] off, as the update of a system
# installed before the modules resolves it (its old pacman.conf has no [multilib]). Nothing is
# installed: pacman prints the transaction (-Sp). Run by distro/packages/build.sh after the
# repository; docs/packages.md.
#
#   check-modules.sh <folder of the repository>
set -euo pipefail

repository="${1:?usage: check-modules.sh <folder of the repository>}"
modules=(office gaming development creation)
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

fail() {
    printf 'check-modules: %s\n' "$*" >&2
    exit 1
}

# conf FILE MULTILIB: a pacman.conf reading our repository, then Arch's at the container's date.
conf() {
    {
        printf '[options]\nArchitecture = auto\nSigLevel = Never\n\n'
        printf '[sherlockos]\nServer = file://%s\n\n' "$repository"
        printf '[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n'
        if [[ "$2" == yes ]]; then
            printf '\n[multilib]\nInclude = /etc/pacman.d/mirrorlist\n'
        fi
    } >"$1"
}

conf "$work/multilib.conf" yes
conf "$work/plain.conf" no
for name in multilib plain; do
    install -d "$work/$name.db"
    pacman --config "$work/$name.conf" --dbpath "$work/$name.db" -Sy >/dev/null
done

# resolve NAME CONF PACKAGE...: what pacman would install on an empty system, or the failure.
resolve() {
    local label="$1" config="$2" count
    shift 2
    if ! count="$(pacman --config "$work/$config.conf" --dbpath "$work/$config.db" -Sp \
        --print-format '%n' --noconfirm "$@" 2>"$work/error" | wc -l)"; then
        sed 's/^/check-modules: /' "$work/error" >&2
        fail "$label does not resolve"
    fi
    [[ "$count" -gt 0 ]] || fail "$label: pacman names no package"
    printf 'check-modules: %s: %s packages\n' "$label" "$count"
}

resolve base multilib sherlockos-base
all=()
for module in "${modules[@]}"; do
    resolve "module $module" multilib sherlockos-base "sherlockos-module-$module"
    all+=("sherlockos-module-$module")
done
resolve "every module" multilib sherlockos-base "${all[@]}"
resolve "the transition, without [multilib]" plain sherlockos-desktop
resolve "the base, without [multilib]" plain sherlockos-base
