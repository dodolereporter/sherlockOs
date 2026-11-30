#!/bin/bash
# Given by the upgrade test (distro/tests/upgrade.sh) through QEMU's fw_cfg, run as root by the
# boot marker: what a system updated from a preview must share with a new installation, one
# `sherlockos-state: <what> <value>` line each, what differs from machine to machine left out
# (UUIDs, snapshots). distro/tests/upgrade.sh compares them.
set -u
state() {
    sed "s|^|sherlockos-state: $1 |"
}
uuids() {
    sed -E 's/[0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}/<uuid>/g; s/\b[0-9A-F]{4}-[0-9A-F]{4}\b/<uuid>/g'
}
pacman -Q | state package
systemctl list-unit-files --state=enabled --no-legend --plain | awk '{ print $1 }' | state enabled
systemctl list-units --state=active --type=service,socket,timer,path --no-legend --plain |
    awk '{ print $1 }' | grep -vE '^(user@|user-runtime-dir@|session-|run-|systemd-fsck@)' | state active
btrfs subvolume list / | awk '{ print $NF }' | grep -v '^@snapshots/' | state subvolume
btrfs subvolume get-default / | awk '{ print $NF }' | state default-subvolume
grep -v '^#' /etc/fstab | grep . | uuids | state fstab
state cmdline </etc/kernel/cmdline
# shellcheck disable=SC1090,SC1091 # mkinitcpio's own files, read as mkinitcpio reads them.
(. /etc/mkinitcpio.conf; for file in /etc/mkinitcpio.conf.d/*.conf; do [[ -f "$file" ]] && . "$file"; done
    printf '%s\n' "${HOOKS[*]}") | state hooks
grep -v '^#' /etc/os-release | state os-release
state migration 2>/dev/null </var/lib/sherlockos/migration
# GRUB on the EFI partition: its files, whether its modules are those of the grub package
# installed, and its menu.
(cd /efi && find . -type f ! -name grubenv ! -name 'grub-btrfs.cfg' | sort) | state esp-file
for modules in /efi/grub/x86_64-efi /boot/grub/x86_64-efi; do
    [[ -d "$modules" ]] || continue
    if cmp -s "$modules/normal.mod" /usr/lib/grub/x86_64-efi/normal.mod; then
        echo "$modules current"
    else
        echo "$modules stale"
    fi
done | state grub-modules
for menu in /efi/grub/grub.cfg /boot/grub/grub.cfg; do
    [[ -f "$menu" ]] && uuids <"$menu" | state "grub-cfg $menu"
done
exit 0
