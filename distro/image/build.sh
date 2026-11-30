#!/usr/bin/env bash
# Builds the SherlockOS install key with mkarchiso, from the profile of distro/image/profile and
# the [sherlockos] repository of distro/output/repo, in the privileged Arch container
# (distro/arch/container.sh --privileged, as root). Called by `just image` and by the CI.
# How to use it: docs/image.md.
#
# Writes distro/output/image/sherlockos-<version>-x86_64.iso, an ISO that is also a disk image, and
# for the boot test of the fallback kernel: fallback/vmlinuz-linux-lts, initramfs-linux-lts.img and
# cmdline.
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

# The kernels, their NVIDIA modules and NVIDIA's libraries come from the kernel set, in our
# repository: Arch's kernel never gets in first (ADR 0042). The CI's repository has it already.
"$repo/distro/kernels/merge.sh"

# The version and the date of the image are those of the commit, as for the packages.
git=(git -c safe.directory="$repo" -C "$repo")
# shellcheck source=distro/packages/version.sh
. "$repo/distro/packages/version.sh"
SHERLOCKOS_VERSION="$(version_build "$repo")" || fail "VERSION is not YEAR.MAJOR.MINOR[-beta.N]"
SOURCE_DATE_EPOCH="$("${git[@]}" log -1 --format=%ct HEAD)"
export SHERLOCKOS_VERSION SOURCE_DATE_EPOCH
printf 'image: version %s\n' "$SHERLOCKOS_VERSION"

rm -rf "$work"
install -d "$work"
cp -a "$repo/distro/image/profile" "$work/profile"

# The system the installer writes (docs/installer.md): the btrfs partition of the disk that
# distro/disk/build.sh made, when it was built first (just disk). The key carries it as a file,
# which squashfs keeps sparse.
disk_image="$repo/distro/output/disk/sherlockos.img"
if [[ -f "$disk_image" ]]; then
    read -r start sectors < <(sfdisk --dump "$disk_image" |
        sed -n 's/.*start= *\([0-9]*\), size= *\([0-9]*\),.*name="SherlockOS".*/\1 \2/p') || true
    [[ -n "${sectors:-}" ]] || fail "no partition named SherlockOS in $disk_image"
    system="$work/profile/airootfs/usr/share/sherlockos/installer/system.img"
    install -d "$(dirname "$system")"
    dd if="$disk_image" of="$system" bs=4M iflag=skip_bytes,count_bytes skip=$((start * 512)) \
        count=$((sectors * 512)) conv=sparse status=none
    printf 'image: the installer carries the system of %s (%s bytes)\n' "$disk_image" "$((sectors * 512))"
    # And the drivers it adds on a machine that needs them, without a network (lot S-23b).
    [[ -f "${disk_image%/*}/drivers/nvidia-open.list" ]] || fail "no drivers beside $disk_image: just disk again"
    cp -r "${disk_image%/*}/drivers" "${system%/*}/drivers"
    printf 'image: the installer carries the drivers %s\n' "$(du -sh "${system%/*}/drivers" | cut -f1)"
else
    printf 'image: no disk in distro/output/disk (just disk first): the installer has nothing to write\n'
fi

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

# As distro/disk/build.sh: our packages come from this repository only, not from a file of the
# same name in the shared package cache, built and signed by another run; and a repository signed
# on main is read with the project's key known here (TrustAll trusts a known key, never an unknown
# one). A development build of a pull request has no signatures.
for package in "$packages"/*.pkg.tar.*; do
    rm -f "/var/cache/pacman/pkg/${package##*/}" "/var/cache/pacman/pkg/${package##*/}.sig"
done
trusted="$(sed -n 's/^\([0-9A-F]\{40\}\):4:$/\1/p' "$repo/distro/packages/sherlockos-keyring/sherlockos-trusted" | head -n 1)"
if ! pacman-key --add "$repo/distro/packages/sherlockos-keyring/sherlockos.key" >/dev/null 2>&1 ||
    ! pacman-key --lsign-key "$trusted" >/dev/null 2>&1; then
    fail "the project's key cannot be trusted for the build"
fi

rm -rf "$output"
mkarchiso -v -w "$work/build" -o "$output" "$work/profile"

# Our packages must be in the image, at the version of the repository.
pkglist="$(find "$work/build" -name 'pkglist.x86_64.txt' -print -quit)"
[[ -n "$pkglist" ]] || fail "mkarchiso wrote no package list"
grep -E '^(sherlockos-|sherlockd )' "$pkglist" || fail "none of our packages is in the image"
# And the NVIDIA modules of both kernels, which the boot marker tries with each (docs/kernels.md).
for module in nvidia-open nvidia-open-lts; do
    grep -E "^$module " "$pkglist" || fail "$module is not in the image"
done

# For the boot test of the fallback kernel, the second boot entry, started by QEMU without
# systemd-boot, as for the disk: its kernel, its initramfs, and the command line of its entry as
# mkarchiso wrote it (with the key's folder and the UUID its initramfs searches for).
lts="$(find "$work/build" -name vmlinuz-linux-lts -print -quit)"
[[ -n "$lts" && -f "${lts%/*}/initramfs-linux-lts.img" ]] || fail "mkarchiso left no linux-lts to start"
entry="$(find "$work/build" -path '*/loader/entries/02-sherlockos-fallback.conf' -print -quit)"
[[ -n "$entry" ]] || fail "mkarchiso wrote no entry for the fallback kernel"
install -d "$output/fallback"
cp "$lts" "${lts%/*}/initramfs-linux-lts.img" "$output/fallback/"
sed -n 's/^options *//p' "$entry" >"$output/fallback/cmdline"
grep -q 'archisosearchuuid=[0-9]' "$output/fallback/cmdline" ||
    fail "the fallback kernel's command line has no UUID: $(cat "$output/fallback/cmdline")"

rm -rf "$work"
printf 'image: written in distro/output/image:\n'
ls -l "$output"
