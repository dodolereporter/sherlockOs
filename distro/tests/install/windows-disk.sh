#!/usr/bin/env bash
# Makes the disk of a fake Windows for the installation test beside Windows (ADR 0049,
# docs/installer.md): GPT with Windows' partitions as a laptop has them, an EFI partition whose
# boot manager is a small GRUB image that writes WINDOWS-OK on the serial port, an empty NTFS
# volume, a recovery partition at the end. Runs in the Arch container (distro/arch/container.sh),
# mounts nothing.
#
#   windows-disk.sh [output]    distro/tests/output/install-beside/windows.img by default
set -euo pipefail

repo=/repo
output="${1:-$repo/distro/tests/output/install-beside/windows.img}"
work=/var/tmp/sherlockos-windows-disk

# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
arch_setup ntfsprogs dosfstools mtools grub util-linux

give_back() {
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$(dirname "$output")" 2>/dev/null || true
}
trap give_back EXIT

rm -rf "$work"
install -d "$work" "$(dirname "$output")"

# Windows' boot manager, faked: it says it started, then stops the machine.
cat >"$work/fake.cfg" <<'CFG'
serial --unit=0 --speed=115200
# The serial port alone, and a line ending first: the marker alone on its line once, after the
# escape sequences GRUB's menu left on the port.
terminal_output serial
echo ""
echo WINDOWS-OK
sleep 2
halt
CFG
grub-mkstandalone -O x86_64-efi -o "$work/bootmgfw.efi" "boot/grub/grub.cfg=$work/fake.cfg"

# Sizes in MiB: 40 GiB, as a small laptop disk.
disk_mib=40960 efi_mib=100 msr_mib=16 recovery_mib=600
ntfs_mib=$((disk_mib - 1 - efi_mib - msr_mib - recovery_mib - 1))

mkfs.fat -F 32 -n SYSTEM -C "$work/efi.img" $((efi_mib * 1024)) >/dev/null
mmd -i "$work/efi.img" ::/EFI ::/EFI/Microsoft ::/EFI/Microsoft/Boot ::/EFI/Boot
mcopy -i "$work/efi.img" "$work/bootmgfw.efi" ::/EFI/Microsoft/Boot/bootmgfw.efi
mcopy -i "$work/efi.img" "$work/bootmgfw.efi" ::/EFI/Boot/bootx64.efi

truncate -s "${ntfs_mib}M" "$work/ntfs.img"
mkntfs --quick --force --label Windows "$work/ntfs.img" >/dev/null

rm -f "$output"
truncate -s "${disk_mib}M" "$output"
sfdisk --quiet "$output" <<TABLE
label: gpt
start=1MiB, size=${efi_mib}MiB, type=uefi, name="EFI system partition"
size=${msr_mib}MiB, type=E3C9E316-0B5C-4DB8-817D-F92DF00215AE, name="Microsoft reserved partition"
size=${ntfs_mib}MiB, type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7, name="Basic data partition"
size=${recovery_mib}MiB, type=DE94BBA4-06D1-4D40-A16A-BFD50179D6AC, name="Recovery"
TABLE
dd if="$work/efi.img" of="$output" bs=1M seek=1 conv=notrunc,sparse status=none
dd if="$work/ntfs.img" of="$output" bs=1M seek=$((1 + efi_mib + msr_mib)) conv=notrunc,sparse status=none

rm -rf "$work"
printf 'windows-disk: %s\n' "$output"
