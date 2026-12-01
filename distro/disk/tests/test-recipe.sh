#!/usr/bin/env bash
# Tests the recipe of an installed system (distro/disk/sherlockos-install-recipe, ADR 0055) on a
# root made of files, arch-chroot stood in for: what it writes, what it runs in the system, and
# what it refuses. And the files it puts (recipe-files.sh): the key's own left out. Runs on the
# host, as any user (`just test-recipe`).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
disk="$here/.."
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0

check() {
    local what="$1"
    shift
    if "$@" >/dev/null 2>&1; then
        printf 'ok   %s\n' "$what"
    else
        printf 'FAIL %s\n' "$what"
        failures=$((failures + 1))
    fi
}
mode() {
    [[ "$(stat -c %a "$1")" == "$2" ]]
}

# The files: the key's settings shared with an installed system, then the disk's own.
files="$work/files"
"$disk/recipe-files.sh" "$files"
for path in etc/locale.gen etc/vconsole.conf etc/sudoers.d/10-wheel usr/local/bin/sherlockos-boot-marker \
    etc/mkinitcpio.conf.d/sherlockos.conf etc/conf.d/snapper; do
    check "the files hold $path" test -e "$files/$path"
done
check "the files keep the links of the units" test -L "$files/etc/systemd/system/multi-user.target.wants/NetworkManager.service"
for path in etc/shadow etc/mkinitcpio.conf.d/archiso.conf etc/pacman.d/hooks \
    usr/share/polkit-1/rules.d/49-sherlockos-live.rules etc/sysusers.d/sherlockos-live.conf \
    etc/systemd/system/display-manager.service etc/fstab \
    etc/systemd/system/systemd-networkd-wait-online.service; do
    check "the files leave out the key's $path" test ! -e "$files/$path"
done

# A root as pacstrap leaves it, for what the recipe reads.
root="$work/root"
install -d "$root/etc/sudoers.d" "$root/etc/snapper/configs" "$root/etc/default/grub-btrfs" \
    "$root/usr/bin" "$root/usr/share/snapper/config-templates" "$root/usr/lib/sherlockos"
printf '#!/bin/sh\n' >"$root/usr/bin/bash"
printf '#!/bin/sh\n' >"$root/usr/lib/sherlockos/sherlockos-migrate"
chmod 755 "$root/usr/bin/bash" "$root/usr/lib/sherlockos/sherlockos-migrate"
printf 'root:!*:20000::::::\nbench-system:!*:20000::::::\n' >"$root/etc/shadow"
printf '[options]\nHoldPkg = pacman glibc\n\n[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n\n#[multilib]\n#Include = /etc/pacman.d/mirrorlist\n' \
    >"$root/etc/pacman.conf"
printf 'SUBVOLUME="/home"\nTIMELINE_CREATE="yes"\n' >"$root/usr/share/snapper/config-templates/default"
printf '#GRUB_BTRFS_SUBMENUNAME="Arch Linux snapshots"\n#GRUB_BTRFS_GRUB_DIRNAME="/boot/grub"\n#GRUB_BTRFS_GBTRFS_DIRNAME="/boot/grub"\n#GRUB_BTRFS_SNAPSHOT_KERNEL_PARAMETERS="rd.live.overlay.overlayfs=1"\n' \
    >"$root/etc/default/grub-btrfs/config"

# arch-chroot stood in for: each command it is given, one line.
install -d "$work/bin"
printf '#!/bin/sh\nshift\necho "$*" >>%q\n' "$work/chroot.log" >"$work/bin/arch-chroot"
chmod 755 "$work/bin/arch-chroot"
recipe=(env PATH="$work/bin:$PATH" "$disk/sherlockos-install-recipe" --files "$files")

check "prepare puts the initramfs's settings" "${recipe[@]}" prepare "$root"
check "  the same file as the disk's" cmp "$disk/rootfs/etc/mkinitcpio.conf.d/sherlockos.conf" \
    "$root/etc/mkinitcpio.conf.d/sherlockos.conf"
check "configure refuses a date that is not YYYY/MM/DD" bash -c '! "$@"' _ "${recipe[@]}" configure "$root" 2026-11-27
check "configure refuses a folder without a system" bash -c '! "$@"' _ "${recipe[@]}" configure "$work/files" 2026/11/27
check "configure passes" "${recipe[@]}" configure "$root" 2026/11/27

check "/etc/shadow stays pacstrap's" grep -q '^bench-system:' "$root/etc/shadow"
check "  readable by root only" mode "$root/etc/shadow" 400
check "the key's settings are put" cmp "$files/etc/locale.gen" "$root/etc/locale.gen"
check "sudoers.d is 750" mode "$root/etc/sudoers.d" 750
check "10-wheel is 440" mode "$root/etc/sudoers.d/10-wheel" 440
check "the boot marker runs" test -x "$root/usr/local/bin/sherlockos-boot-marker"
# shellcheck disable=SC2016 # $repo and $arch are pacman's variables.
check "the mirrorlist is Arch's archive at the date" grep -qx 'Server = https://archive.archlinux.org/repos/2026/11/27/$repo/os/$arch' \
    "$root/etc/pacman.d/mirrorlist"
check "[sherlockos] comes before [core]" bash -c "grep -n '^\[' '$root/etc/pacman.conf' | sed -n 2p | grep -q sherlockos"
check "  signed" grep -qx 'SigLevel = Required DatabaseRequired' "$root/etc/pacman.conf"
check "Arch's repositories read the mirrors of the index" bash -c "! grep -q '/etc/pacman.d/mirrorlist' '$root/etc/pacman.conf'"
check "  [multilib] turned on, through the same mirrors" bash -c "sed -n '/^\\[multilib\\]\$/{n;p}' '$root/etc/pacman.conf' | grep -qx 'Include = /etc/pacman.d/sherlockos-mirrors/arch'"
check "the mirrors link to the folder 0" test "$(readlink "$root/etc/pacman.d/sherlockos-mirrors")" = sherlockos-mirrors.d/0
check "  no release named yet" bash -c "! grep -q '^Server' '$root/etc/pacman.d/sherlockos-mirrors.d/0/sherlockos'"
check "  Arch at the date" grep -q 'repos/2026/11/27/' "$root/etc/pacman.d/sherlockos-mirrors.d/0/arch"
check "snapper's root configuration is of /" grep -qx 'SUBVOLUME="/"' "$root/etc/snapper/configs/root"
submenu=Snapshots
# The submenu of a French system (check-language: allow-next-line)
if grep -q '^LANG=fr' "$files/etc/locale.conf"; then submenu="Instantanés"; fi
check "grub-btrfs's submenu in the system's language" grep -qx "GRUB_BTRFS_SUBMENUNAME=\"$submenu\"" \
    "$root/etc/default/grub-btrfs/config"
check "grub-btrfs writes in /efi/grub" grep -qx 'GRUB_BTRFS_GRUB_DIRNAME="/efi/grub"' "$root/etc/default/grub-btrfs/config"
check "a snapshot starts with systemd's layer in memory (S-31d)" \
    grep -qx 'GRUB_BTRFS_SNAPSHOT_KERNEL_PARAMETERS="systemd.volatile=overlay"' "$root/etc/default/grub-btrfs/config"
check "the kernel's command line names no subvolume nor console" grep -qx 'rw' "$root/etc/kernel/cmdline"
for command in 'passwd -l root' locale-gen '/usr/lib/sherlockos/sherlockos-migrate baseline' \
    'systemctl enable snapper-timeline.timer snapper-cleanup.timer grub-btrfsd.service greetd.service'; do
    check "runs in the system: $command" grep -qxF "$command" "$work/chroot.log"
done

: >"$work/chroot.log"
check "configure refuses a migration that is not NNNN" bash -c '! "$@"' _ "${recipe[@]}" configure "$root" 2026/11/27 12
check "configure with the last migration the recipe knows" "${recipe[@]}" configure "$root" 2026/11/27 0002
check "  marks those up to it only" grep -qxF '/usr/lib/sherlockos/sherlockos-migrate baseline --through 0002' "$work/chroot.log"

if [[ "$failures" -gt 0 ]]; then
    printf 'test-recipe: %d failure(s)\n' "$failures"
    exit 1
fi
printf 'test-recipe: passed\n'
