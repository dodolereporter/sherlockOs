#!/usr/bin/env bash
# Builds the SherlockOS install key with mkarchiso, from the profile of distro/image/profile and
# the [sherlockos] repository of distro/output/repo, in the privileged Arch container
# (distro/arch/container.sh --privileged, as root). Called by `just image` and by the CI.
# How to use it: docs/image.md.
#
# Writes distro/output/image/sherlockos-<version>-x86_64-net.iso, an ISO that is also a disk image,
# of one file under 2 GiB (ADR 0055).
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

arch_setup archiso git grub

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

# The key carries no image of the system: its installer downloads it from our signed repository
# and Arch's archive, at the date the CI tested (ADR 0055, docs/installer.md).
# Its generation, which the installers of the repository it may update to must not exceed.
generation="$(grep -v '^#' "$repo/distro/image/installer-key" | grep -m 1 -E '^[0-9]+$')" ||
    fail "distro/image/installer-key holds no generation"
printf '%s\n' "$generation" |
    install -D -m 644 /dev/stdin "$work/profile/airootfs/usr/share/sherlockos/installer-key"
printf 'image: a key of generation %s\n' "$generation"

# What the key takes of sherlockos-hardware without its services (ADR 0055): the firmware of the
# graphics, Wi-Fi and wired cards it lists, so that the network comes up under the key, and the
# script that names this machine's packages and its rules, which the installer downloads with the
# system.
hardware=("$packages"/sherlockos-hardware-[0-9]*.pkg.tar.zst)
[[ -f "${hardware[0]}" ]] || fail "no sherlockos-hardware in distro/output/repo"
bsdtar -xOf "${hardware[0]}" .PKGINFO | sed -n 's/^depend = \(linux-firmware-[a-z0-9-]*\).*/\1/p' |
    sort -u >"$work/firmware"
[[ -s "$work/firmware" ]] || fail "sherlockos-hardware lists no firmware"
{
    printf '# The firmware of sherlockos-hardware (image/build.sh).\n'
    cat "$work/firmware"
} >>"$work/profile/packages.x86_64"
install -d "$work/hardware"
bsdtar -xf "${hardware[0]}" -C "$work/hardware" usr/bin/sherlockos-hardware-packages \
    usr/share/sherlockos/hardware/rules.d
install -D -m 755 "$work/hardware/usr/bin/sherlockos-hardware-packages" \
    "$work/profile/airootfs/usr/bin/sherlockos-hardware-packages"
# Its rules (ADR 0063), which the script reads from ../share/sherlockos/hardware/rules.d.
install -d "$work/profile/airootfs/usr/share/sherlockos/hardware"
cp -r "$work/hardware/usr/share/sherlockos/hardware/rules.d" \
    "$work/profile/airootfs/usr/share/sherlockos/hardware/"
printf 'image: the firmware of %s\n' "$(tr '\n' ' ' <"$work/firmware")"
# The picture of the lock, behind the installer (the compositor's curtain, docs/lock.md).
install -D -m 644 -t "$work/profile/airootfs/usr/share/sherlockos/lock" \
    "$repo/assets/lock/lock-dark.jpg" "$repo/assets/lock/lock-light.jpg"

# The boot menu's theme, from this repository's sherlockos-boot-theme, beside GRUB's menu on the
# key (profile/grub/grub.cfg, docs/boot-theme.md). GRUB's messages stay in English, as the key.
theme_package=("$packages"/sherlockos-boot-theme-[0-9]*.pkg.tar.zst)
[[ -f "${theme_package[0]}" ]] || fail "no sherlockos-boot-theme in distro/output/repo"
install -d "$work/theme"
bsdtar -xf "${theme_package[0]}" -C "$work/theme" usr/share/sherlockos/boot-theme
cp -r "$work/theme/usr/share/sherlockos/boot-theme" "$work/profile/grub/sherlockos"
[[ -f "$work/profile/grub/sherlockos/theme.cfg" && -f "$work/profile/grub/sherlockos/1x/theme.txt" ]] ||
    fail "the boot theme of ${theme_package[0]##*/} is not whole"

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

# Our packages must be in the image, at the version of the repository, and never NVIDIA's
# driver, which the key does not load (ADR 0055).
pkglist="$(find "$work/build" -name 'pkglist.x86_64.txt' -print -quit)"
[[ -n "$pkglist" ]] || fail "mkarchiso wrote no package list"
grep -E '^sherlockos-(compositor|installer) ' "$pkglist" || fail "the installer is not in the image"
! grep -E '^(nvidia-open|nvidia-open-lts|nvidia-utils|linux-lts|sherlockos-desktop) ' "$pkglist" ||
    fail "the key holds packages ADR 0055 leaves out"

# One file under 2 GiB, which a release publishes whole (docs/releases.md).
iso=("$output"/*.iso)
[[ ${#iso[@]} -eq 1 && -f "${iso[0]}" ]] || fail "mkarchiso wrote no ISO"
size="$(stat -c %s "${iso[0]}")"
[[ "$size" -lt $((2 << 30)) ]] || fail "the key is $size bytes: 2 GiB or more, which no release holds"
mv "${iso[0]}" "${iso[0]%.iso}-net.iso"
printf 'image: the key is %s bytes (%s MiB)\n' "$size" "$((size >> 20))"

rm -rf "$work"
printf 'image: written in distro/output/image:\n'
ls -l "$output"
