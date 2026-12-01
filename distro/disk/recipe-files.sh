#!/usr/bin/env bash
# Lays out the files of an installed SherlockOS that the recipe puts (distro/disk/sherlockos-install-recipe,
# ADR 0055): the settings shared with the install key (distro/image/profile/airootfs: language,
# keyboard, network, the administrators, the boot marker), without the key's own, then those of an
# installed system alone (distro/disk/rootfs). Run by distro/disk/build.sh, and by the recipe of
# the package sherlockos-installer into /usr/share/sherlockos/install-recipe/files.
#
#   recipe-files.sh OUT      OUT is made again
set -euo pipefail

[[ $# -eq 1 ]] || { printf 'recipe-files: usage: recipe-files.sh OUT\n' >&2; exit 2; }
out="$1"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
key="$here/../image/profile/airootfs"
[[ -d "$key" && -d "$here/rootfs" ]] || { printf 'recipe-files: run from the repository\n' >&2; exit 1; }

# The key's own: archiso's initramfs, the journal in memory, the pacman hooks of its build, its
# /etc/shadow (the installed system keeps the one of pacstrap), its `live` account and its session
# opened without a login (S-28: the installed system has greetd's file of the package, the login
# screen), its /etc/fstab (Docker's data in memory; an installed system's is the machine's) and its
# mask of systemd-networkd-wait-online (lot S-18: an installed system does not enable it).
key_only=(
    etc/shadow
    etc/fstab
    etc/systemd/system/systemd-networkd-wait-online.service
    etc/greetd/sherlockos.toml
    etc/mkinitcpio.conf.d/archiso.conf
    etc/pacman.d/hooks
    etc/systemd/journald.conf.d/volatile-storage.conf
    etc/sysusers.d/sherlockos-live.conf
    etc/tmpfiles.d/sherlockos-live.conf
    etc/sudoers.d/49-sherlockos-live
    usr/share/polkit-1/rules.d/49-sherlockos-live.rules
    etc/systemd/system/sherlockos-live-password.service
    etc/systemd/system/multi-user.target.wants/sherlockos-live-password.service
)

rm -rf "$out"
install -d "$out"
cp -a --no-preserve=ownership "$key/." "$out/"
for path in "${key_only[@]}"; do
    rm -rf "${out:?}/$path"
done
# Folders left empty by the key's own files.
find "$out" -mindepth 1 -type d -empty -delete
cp -a --no-preserve=ownership "$here/rootfs/." "$out/"
