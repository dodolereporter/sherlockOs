#!/usr/bin/env bash
# Adds the kernel set of distro/output/kernels (distro/kernels/build.sh) to the repository of
# distro/output/repo (distro/packages/build.sh), in the Arch container, as root. Called by the
# image and disk builds, and by the CI before it publishes the repository: the set only reaches
# [sherlockos] together with the images that booted with it. See docs/kernels.md.
set -euo pipefail

repo=/repo
packages="$repo/distro/output/repo"
kernels="$repo/distro/output/kernels"

fail() {
    printf 'kernels: %s\n' "$*" >&2
    exit 1
}

[[ -f "$packages/sherlockos.db" ]] || fail "no repository in distro/output/repo: just packages first"
compgen -G "$kernels/nvidia-open-*.pkg.tar.zst" >/dev/null ||
    fail "no kernel set in distro/output/kernels: just kernels first"

# Arch's packages keep Arch's signature beside them; ours have none until sign.sh.
cp "$kernels"/*.pkg.tar.zst "$packages/"
cp "$kernels"/*.pkg.tar.zst.sig "$packages/"
(cd "$packages" && repo-add --quiet sherlockos.db.tar.zst ./*.pkg.tar.zst)
for link in sherlockos.db sherlockos.files; do
    cp --remove-destination "$packages/$link.tar.zst" "$packages/$link"
done
chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$packages" 2>/dev/null || true
printf 'kernels: the set is in distro/output/repo\n'
