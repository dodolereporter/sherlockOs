#!/usr/bin/env bash
# Tests sherlockos-grub-install with grub-install, sherlockos-grub-config and efibootmgr stood in
# for, in throwaway folders, on any machine with bash: the installer's options found on the EFI
# partition, nothing done without GRUB of SherlockOS, and GRUB of
# before put back when grub-install, the menu or the check fails. `just test-update`, and the
# `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../../tests/fake-repo.sh"
script="$here/../sherlockos-grub-install"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
not() {
    ! "$@" >/dev/null 2>&1
}
export SHERLOCKOS_GRUB_ESP="$root/efi" SHERLOCKOS_GRUB_LIB="$root/lib" \
    SHERLOCKOS_GRUB_BACKUP="$root/backup" SHERLOCKOS_GRUB_EFIVARS="$root/efivars" FAKE_ROOT="$root" \
    SHERLOCKOS_GRUB_NOT_FALLBACK="$root/not-fallback"
install -d "$root/bin" "$root/lib"
echo "normal 2.14" >"$root/lib/normal.mod"
# grub-install: its options logged; writes the binary and copies the package's modules, as the real
# one does; broken on demand.
cat >"$root/bin/grub-install" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$FAKE_ROOT/calls"
[[ ! -e "$FAKE_ROOT/broken-install" ]] || exit 1
for option in "$@"; do
    case "$option" in
        --efi-directory=*) esp="${option#*=}" ;;
        --boot-directory=*) boot="${option#*=}" ;;
        --bootloader-id=*) file="EFI/${option#*=}/grubx64.efi" ;;
        --removable) file=EFI/BOOT/BOOTX64.EFI ;;
    esac
done
mkdir -p "$(dirname "$esp/$file")" "$boot/grub/x86_64-efi"
echo new >"$esp/$file"
cp "$SHERLOCKOS_GRUB_LIB/normal.mod" "$boot/grub/x86_64-efi/normal.mod"
STUB
cat >"$root/bin/sherlockos-grub-config" <<'STUB'
#!/usr/bin/env bash
[[ ! -e "$FAKE_ROOT/broken-menu" ]] || exit 1
echo "menu new" >"$1"
STUB
# efibootmgr: the firmware's entries of $root/entries.
# shellcheck disable=SC2016 # expanded by the stub.
printf '#!/bin/sh\ncat "$FAKE_ROOT/entries" 2>/dev/null\n' >"$root/bin/efibootmgr"
chmod +x "$root/bin/"*
export PATH="$root/bin:$PATH"

# A partition as the installer leaves it: the entry, the fallback, the modules and menu on it.
layout() {
    rm -rf "${root:?}/efi" "${root:?}/calls"
    mkdir -p "$root/efi/EFI/SherlockOS" "$root/efi/EFI/BOOT" "$root/efi/grub/x86_64-efi"
    echo old >"$root/efi/EFI/SherlockOS/grubx64.efi"
    echo old >"$root/efi/EFI/BOOT/BOOTX64.EFI"
    echo "normal 2.12" >"$root/efi/grub/x86_64-efi/normal.mod"
    echo "menu old" >"$root/efi/grub/grub.cfg"
    echo "snapshots" >"$root/efi/grub/grub-btrfs.cfg"
}

layout
check "the installer's layout: written again" "$script"
check "the firmware's entry, with the installer's options" grep -qx -- \
    "--target=x86_64-efi --efi-directory=$root/efi --boot-directory=$root/efi --bootloader-id=SherlockOS --no-nvram" "$root/calls"
check "and the fallback path" grep -qx -- \
    "--target=x86_64-efi --efi-directory=$root/efi --boot-directory=$root/efi --removable" "$root/calls"
check "the binaries are new" test "$(cat "$root/efi/EFI/SherlockOS/grubx64.efi" "$root/efi/EFI/BOOT/BOOTX64.EFI")" == $'new\nnew'
check "the modules are the package's" cmp -s "$root/efi/grub/x86_64-efi/normal.mod" "$root/lib/normal.mod"
check "the menu is written again" test "$(cat "$root/efi/grub/grub.cfg")" == "menu new"
check "grub-btrfs's entries stay" test -f "$root/efi/grub/grub-btrfs.cfg"

layout
mkdir "$root/efivars"
"$script" >/dev/null
check "variables writable, no entry « SherlockOS »: it is made" grep -q -- "--bootloader-id=SherlockOS$" "$root/calls"
layout
printf 'BootCurrent: 0001\nBoot0001* SherlockOS\tHD(1,GPT)/File(\\EFI\\SherlockOS\\grubx64.efi)\n' >"$root/entries"
"$script" >/dev/null
check "the entry exists: left as it is" grep -q -- "--bootloader-id=SherlockOS --no-nvram$" "$root/calls"
rm -r "$root/efivars" "$root/entries"

layout
rm -r "$root/efi/EFI/SherlockOS"
"$script" >/dev/null
check "the fallback path alone: no firmware's entry made" not grep -q bootloader-id "$root/calls"

# Beside Windows: EFI/BOOT/BOOTX64.EFI is Windows' fallback, marked by the installer.
layout
echo windows >"$root/efi/EFI/BOOT/BOOTX64.EFI"
touch "$root/not-fallback"
"$script" >/dev/null
check "beside Windows: its fallback path is never written" not grep -q -- --removable "$root/calls"
check "and stays Windows'" test "$(cat "$root/efi/EFI/BOOT/BOOTX64.EFI")" == windows
check "the entry « SherlockOS » is written again" grep -q -- "--bootloader-id=SherlockOS" "$root/calls"
rm "$root/not-fallback"


layout
rm -r "$root/efi/EFI/SherlockOS" "$root/efi/EFI/BOOT"
check "no GRUB of SherlockOS: nothing done" "$script"
check "grub-install is not run" test ! -e "$root/calls"
rm -r "$root/efi/EFI"
check "no EFI partition: nothing done" "$script"

for broken in install menu; do
    layout
    touch "$root/broken-$broken"
    check "$broken fails: refused" not "$script"
    check "the binaries of before are back" test "$(cat "$root/efi/EFI/SherlockOS/grubx64.efi" "$root/efi/EFI/BOOT/BOOTX64.EFI")" == $'old\nold'
    check "the modules and the menu of before too" test "$(cat "$root/efi/grub/grub.cfg" "$root/efi/grub/x86_64-efi/normal.mod")" == $'menu old\nnormal 2.12'
    rm "$root/broken-$broken"
done
layout
echo "normal 2.15" >"$root/lib/normal.mod.next"
# The package's modules change under the run: the check after sees modules that are not its own.
cat >"$root/bin/sherlockos-grub-config" <<'STUB'
#!/usr/bin/env bash
echo "menu new" >"$1"
mv "$SHERLOCKOS_GRUB_LIB/normal.mod.next" "$SHERLOCKOS_GRUB_LIB/normal.mod"
STUB
check "modules that are not the package's: refused" not "$script"
check "GRUB of before is back" test "$(cat "$root/efi/grub/grub.cfg")" == "menu old"
checks_end
