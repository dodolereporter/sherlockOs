#!/usr/bin/env bash
# Adds the kernel set of distro/output/kernels (distro/kernels/build.sh) to the repository of
# distro/output/repo (distro/packages/build.sh), in the Arch container, as root, before it is
# signed (distro/packages/sign.sh). Called by the CI's job `repository`, and by the image and disk
# builds, for which it does nothing when the repository has the set already. See docs/kernels.md.
set -euo pipefail

repo=/repo
packages="$repo/distro/output/repo"
kernels="$repo/distro/output/kernels"

fail() {
    printf 'kernels: %s\n' "$*" >&2
    exit 1
}

[[ -f "$packages/sherlockos.db" ]] || fail "no repository in distro/output/repo: just packages first"

shopt -s nullglob
set_files=("$kernels"/*.pkg.tar.zst)
if [[ ${#set_files[@]} -eq 0 ]]; then
    # The CI's repository, downloaded with its set (and its signatures, on main).
    in_repository=("$packages"/nvidia-open-[0-9]*.pkg.tar.zst "$packages"/nvidia-open-lts-[0-9]*.pkg.tar.zst)
    [[ ${#in_repository[@]} -eq 2 ]] ||
        fail "no kernel set in distro/output/kernels nor in the repository: just kernels first"
    printf 'kernels: the repository has the set already\n'
    exit 0
fi
missing=()
for file in "${set_files[@]}"; do
    cmp -s "$file" "$packages/${file##*/}" || missing+=("$file")
done
if [[ ${#missing[@]} -eq 0 ]]; then
    printf 'kernels: the repository has the set already\n'
    exit 0
fi
# repo-add would drop the database's signature: the set goes in before sign.sh.
[[ ! -f "$packages/sherlockos.db.sig" ]] ||
    fail "the repository is signed already: add the set before signing it (docs/kernels.md)"

# Only the packages: Arch's signatures stay in distro/output/kernels, where build.sh checked them.
# In the repository, every package is signed by the project's key, Arch's copies too (sign.sh).
cp "${missing[@]}" "$packages/"
(cd "$packages" && repo-add --quiet sherlockos.db.tar.zst "${missing[@]##*/}")
for link in sherlockos.db sherlockos.files; do
    cp --remove-destination "$packages/$link.tar.zst" "$packages/$link"
done
chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$packages" 2>/dev/null || true
printf 'kernels: the set is in distro/output/repo\n'
