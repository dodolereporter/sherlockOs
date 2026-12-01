#!/usr/bin/env bash
# Builds the kernel set of [sherlockos] (ADR 0042) in the Arch container (distro/arch/container.sh,
# as root): downloads Arch's kernels and NVIDIA's libraries at the versions of distro/kernels/set,
# checks Arch's signatures, then builds our nvidia-open and nvidia-open-lts, broadcom-wl and
# broadcom-wl-lts for those two kernels. Called by `just kernels` and by the CI. How to use it:
# docs/kernels.md.
#
# Writes distro/output/kernels/: the packages, with Arch's signatures beside its own. Nothing is
# published from here: the CI adds them to the repository only once the images boot with them.
set -euo pipefail

repo=/repo
output="$repo/distro/output/kernels"
recipes="$repo/distro/packages"
work=/home/builder/kernels
archive=https://archive.archlinux.org/packages

# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"

fail() {
    printf 'kernels: %s\n' "$*" >&2
    exit 1
}

[[ -f "$recipes/nvidia-open/PKGBUILD" ]] || fail "run in the Arch container, repository on /repo (just kernels)"

give_back() {
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$repo/distro/output" /var/cache/pacman/pkg \
        2>/dev/null || true
}
trap give_back EXIT

# The set: name=version lines, nothing else.
declare -A set=()
while IFS='=' read -r name version; do
    [[ "$name" =~ ^(linux|linux_lts|nvidia|broadcom_wl)$ && "$version" =~ ^[0-9A-Za-z.:+_-]+$ ]] ||
        fail "distro/kernels/set: unexpected line \"$name=$version\""
    set[$name]="$version"
done < <(grep -v '^#' "$repo/distro/kernels/set" | grep -v '^$')
for name in linux linux_lts nvidia broadcom_wl; do
    [[ -n "${set[$name]:-}" ]] || fail "distro/kernels/set has no $name"
done
printf 'kernels: linux %s, linux-lts %s, nvidia %s, broadcom-wl %s\n' "${set[linux]}" \
    "${set[linux_lts]}" "${set[nvidia]}" "${set[broadcom_wl]}"

arch_setup dkms

# Arch's packages of the set, from the archive, which keeps every version. lib32-* need
# [multilib] to be installed (S-16): they are carried, not installed by the images yet.
rm -rf "$output"
install -d "$output"
fetched=(
    "linux:${set[linux]}" "linux-headers:${set[linux]}"
    "linux-lts:${set[linux_lts]}" "linux-lts-headers:${set[linux_lts]}"
    "nvidia-utils:${set[nvidia]}" "opencl-nvidia:${set[nvidia]}"
    "lib32-nvidia-utils:${set[nvidia]}" "lib32-opencl-nvidia:${set[nvidia]}"
    "nvidia-open-dkms:${set[nvidia]}" "broadcom-wl-dkms:${set[broadcom_wl]}"
)
for entry in "${fetched[@]}"; do
    name="${entry%%:*}"
    file="$name-${entry#*:}-x86_64.pkg.tar.zst"
    for suffix in "" .sig; do
        curl --fail --silent --show-error --location --retry 5 \
            --output "$output/$file$suffix" "$archive/${name:0:1}/$name/$file$suffix"
    done
    pacman-key --verify "$output/$file.sig" "$output/$file" >/dev/null 2>&1 ||
        fail "$file: Arch's signature does not match"
    printf 'kernels: %s, signed by Arch\n' "$file"
done

# The headers of both kernels, NVIDIA's and Broadcom's sources, to build against; dkms only runs
# here, in the container, never on a machine.
pacman -U --noconfirm --needed --asdeps "$output"/linux-headers-*.pkg.tar.zst \
    "$output"/linux-lts-headers-*.pkg.tar.zst "$output"/nvidia-utils-*.pkg.tar.zst \
    "$output"/nvidia-open-dkms-*.pkg.tar.zst "$output"/broadcom-wl-dkms-*.pkg.tar.zst

# The date the modules are built at (lot S-39): the newest build date of the Arch packages they
# are built from, so the same for the same set. Broadcom's sources print __DATE__ and __TIME__,
# which GCC takes from SOURCE_DATE_EPOCH; with makepkg's default (now), each build of the same set
# gave a different wl.ko, and the publication republished it under the same version (S-37).
epoch="$(for package in "$output"/linux-headers-*.pkg.tar.zst \
    "$output"/linux-lts-headers-*.pkg.tar.zst "$output"/nvidia-open-dkms-*.pkg.tar.zst \
    "$output"/broadcom-wl-dkms-*.pkg.tar.zst; do
    bsdtar -xOf "$package" .PKGINFO | sed -n 's/^builddate = //p'
done | sort -n | tail -n 1)"
[[ "$epoch" =~ ^[0-9]+$ ]] || fail "no build date in Arch's packages of the set"
printf 'kernels: built as of %s (SOURCE_DATE_EPOCH=%s)\n' "$(date -u -d "@$epoch" '+%F %T')" "$epoch"

# Only build dependencies: not published.
rm -f "$output"/nvidia-open-dkms-* "$output"/broadcom-wl-dkms-*

for recipe in nvidia-open broadcom-wl; do
    rm -rf "${work:?}/$recipe"
    install -d -o builder -g builder "$work" "$work/$recipe"
    install -m 644 -o builder -g builder "$recipes/$recipe/PKGBUILD" "$work/$recipe/"
    (cd "$work/$recipe" && runuser -u builder -- env SOURCE_DATE_EPOCH="$epoch" \
        SHERLOCKOS_LINUX="${set[linux]}" \
        SHERLOCKOS_LINUX_LTS="${set[linux_lts]}" SHERLOCKOS_NVIDIA="${set[nvidia]}" \
        SHERLOCKOS_BROADCOM_WL="${set[broadcom_wl]}" makepkg --force --noconfirm --nodeps)
    cp "$work/$recipe"/*.pkg.tar.zst "$output/"
done

printf 'kernels: the set in distro/output/kernels:\n'
ls -l "$output"
