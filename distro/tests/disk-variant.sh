#!/usr/bin/env bash
# Writes a copy of the disk image for the bench's screenshots (lots S-19, S-20): GRUB at another
# screen size, a stand-in Windows entry and a stand-in snapshot in the boot menu (so that the
# menu shows them, never booted), and the firmware's logo ignored by the kernel (bgrt_disable), so
# that the splash shows without it. Runs in the build container of the bench (mtools). docs/boot-theme.md.
#
#   disk-variant.sh <disk image> <copy> <WIDTHxHEIGHT>
set -euo pipefail

[[ $# -eq 3 && -f "$1" && "$3" =~ ^[0-9]+x[0-9]+$ ]] || {
    printf 'usage: disk-variant.sh <disk image> <copy> <WIDTHxHEIGHT>\n' >&2
    exit 2
}
image="$1"
copy="$2"
size="$3"
# The EFI partition starts at 1 MiB (distro/disk/build.sh).
esp="$copy@@1M"
temp="$(mktemp -d)"
trap 'rm -rf "$temp"' EXIT

cp --sparse=always "$image" "$copy"
mtype -i "$esp" ::/grub/sherlockos/settings.cfg | sed '/^set gfxmode=/d' >"$temp/settings.cfg"
# shellcheck disable=SC2016 # GRUB's variable.
printf 'set gfxmode=%s\nset sherlockos_splash="${sherlockos_splash} bgrt_disable"\n' "$size" \
    >>"$temp/settings.cfg"
cat >"$temp/other-systems.cfg" <<'CFG'
# A stand-in for the bench's screenshots: no Windows is on this disk.
set sherlockos_others=1
menuentry "Windows Boot Manager" --class boot-other-os --unrestricted {
    insmod chain
    search --no-floppy --file --set=root /EFI/Microsoft/Boot/bootmgfw.efi
    chainloader /EFI/Microsoft/Boot/bootmgfw.efi
}
CFG
# And a stand-in snapshot, so that the menu shows the snapshots' submenu, as once snapper took one.
cat >"$temp/grub-btrfs.cfg" <<'CFG'
submenu '2026-11-28 12:00:00 | single | boot-test' --unrestricted {
    menuentry '  "vmlinuz-linux" & "initramfs-linux.img"' --class snapshots --unrestricted {
        echo
    }
}
CFG
mcopy -o -i "$esp" "$temp/settings.cfg" ::/grub/sherlockos/
mcopy -o -i "$esp" "$temp/grub-btrfs.cfg" "$temp/other-systems.cfg" ::/grub/
printf 'disk-variant: %s at %s, with a Windows entry and a snapshot\n' "$copy" "$size"
