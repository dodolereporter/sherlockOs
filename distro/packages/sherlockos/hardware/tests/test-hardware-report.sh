#!/usr/bin/env bash
# Tests sherlockos-hardware and sherlockos-hardware-notify against a fake /sys and kernel log, with
# notify-send, pacman, xdg-user-dir and sherlockos-hardware-packages stood in for, on any machine
# with sh (lot S-35): the devices without a driver of the kinds that need one, not the others; the
# firmware the kernel did not find; a report with each section and nothing personal; a
# notification that names the devices, once for the same list, never on the key, and saves the
# report when asked. `just test-update`, and the `scripts` job of the CI.
# shellcheck disable=SC2016 # The stand-ins' code expands when they run.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
sys="$root/sys"
bin="$root/bin"
log="$root/log"
install -d "$bin" "$root/home/Documents"

fail() { printf 'test-hardware-report: %s\n' "$*" >&2; exit 1; }
check() {
    local what="$1"
    shift
    "$@" || fail "$what"
    printf 'test-hardware-report: %s\n' "$what"
}

# pci ADDRESS CLASS VENDOR DEVICE [DRIVER]
pci() {
    local device="$sys/bus/pci/devices/$1"
    install -d "$device"
    printf '%s\n' "$2" >"$device/class"
    printf '%s\n' "$3" >"$device/vendor"
    printf '%s\n' "$4" >"$device/device"
    if [[ -n "${5:-}" ]]; then
        install -d "$sys/bus/pci/drivers/$5"
        ln -s "$sys/bus/pci/drivers/$5" "$device/driver"
    fi
}
# usb DEVICE VENDOR PRODUCT INTERFACE_CLASS [DRIVER]
usb() {
    local device="$sys/bus/usb/devices/$1"
    install -d "$device" "$device:1.0"
    printf '%s\n' "$2" >"$device/idVendor"
    printf '%s\n' "$3" >"$device/idProduct"
    printf 'Some device\n' >"$device/product"
    printf '%s\n' "$4" >"$device:1.0/bInterfaceClass"
    if [[ -n "${5:-}" ]]; then
        install -d "$sys/bus/usb/drivers/$5"
        ln -s "$sys/bus/usb/drivers/$5" "$device:1.0/driver"
    fi
}

install -d "$sys/class/dmi/id" "$sys/class/net/wlan0" "$sys/firmware/efi"
printf 'Apple Inc.\n' >"$sys/class/dmi/id/sys_vendor"
printf 'MacBookPro11,1\n' >"$sys/class/dmi/id/product_name"
printf 'C02SERIAL1234\n' >"$sys/class/dmi/id/product_serial"
printf '00:11:22:33:44:55\n' >"$sys/class/net/wlan0/address"
# A host bridge and an SMBus without a driver: usual. A Broadcom Wi-Fi card without one, a NVMe
# controller with its own, a card reader without one.
pci 0000:00:00.0 0x060000 0x8086 0x0d04
pci 0000:00:1f.3 0x0c0500 0x8086 0x8c22
pci 0000:03:00.0 0x028000 0x14e4 0x43a0
pci 0000:04:00.0 0x010802 0x144d 0xa808 nvme
pci 0000:05:00.0 0x080501 0x14e4 0x16bc
ln -s "$sys/bus/pci/devices/0000:03:00.0" "$sys/class/net/wlan0/device"
# USB: Bluetooth without a driver, a keyboard with its own, a fingerprint reader of its maker's
# class (ff) without one.
usb 1-3 05ac 828f e0
usb 1-4 05ac 0262 03 usbhid
usb 1-5 06cb 00bd ff
printf '%s\n' '[    2.1] bluetooth hci0: Direct firmware load for brcm/BCM.hcd failed with error -2' \
    '[    2.2] amdgpu 0000:05:00.0: firmware: failed to load amdgpu/psp_14_0_0_ta.bin (-2)' \
    '[    2.3] usb 1-4: new full-speed USB device' >"$root/kernel.log"
export SHERLOCKOS_SYS="$sys" SHERLOCKOS_KERNEL_LOG="$root/kernel.log"

unbound="$(sh "$here/../sherlockos-hardware" unbound)"
expected='pci 0000:03:00.0 0280 14e4:43a0
pci 0000:05:00.0 0805 14e4:16bc
usb 1-3 e0 05ac:828f'
check "the devices without a driver, of the kinds that need one" test "$unbound" == "$expected"

stub() { printf '#!/bin/sh\nprintf "%%s\\n" "%s $*" >>"%s"\n%s\n' "$1" "$log" "${2:-}" >"$bin/$1"; chmod +x "$bin/$1"; }
stub sherlockos-hardware-packages 'echo broadcom-wl; echo broadcom-wl-lts'
stub pacman '[ "$2" = broadcom-wl ]'
stub notify-send "case \"\$*\" in *--wait*) cat $root/answer ;; esac"
stub xdg-user-dir "echo $root/home/Documents"
printf '#!/bin/sh\nexec sh %s "$@"\n' "$here/../sherlockos-hardware" >"$bin/sherlockos-hardware"
chmod +x "$bin/sherlockos-hardware"
export PATH="$bin:$PATH" HOME="$root/home" XDG_STATE_HOME="$root/state" SHERLOCKOS_KEY="$root/no-key"

report="$(sherlockos-hardware report)"
for heading in "PCI devices" "USB devices" "Devices without a driver" \
    "Firmware the kernel did not find" "Packages this machine needs" "Network cards"; do
    check "the report has « $heading »" grep -qxF "## $heading" <<<"$report"
done
check "it names the machine" grep -q 'Machine: Apple Inc. MacBookPro11,1' <<<"$report"
check "it says UEFI" grep -qx 'Boot: UEFI' <<<"$report"
check "the firmware not found" grep -qx 'brcm/BCM.hcd' <<<"$report"
check "the optional firmware too" grep -qx 'amdgpu/psp_14_0_0_ta.bin' <<<"$report"
check "an installed package" grep -qx 'broadcom-wl (installed)' <<<"$report"
check "a package to install" grep -qx 'broadcom-wl-lts (not installed)' <<<"$report"
check "the Wi-Fi card and its driver" grep -qx 'wlan0 ' <<<"$report"
check "no serial number" bash -c '! grep -q C02SERIAL1234 <<<"$1"' _ "$report"
check "no network address" bash -c '! grep -q 00:11:22:33:44:55 <<<"$1"' _ "$report"
check "no name of the computer" bash -c '! grep -qF "$2" <<<"$1"' _ "$report" "$(uname -n)"

notify() { : >"$log"; printf '%s\n' "$1" >"$root/answer"; sh "$here/../sherlockos-hardware-notify"; }
SHERLOCKOS_KEY="$root" notify later
check "nothing on the key" test ! -s "$log"
notify later
check "the notification names the Wi-Fi card" grep -q 'ta carte Wi-Fi (14e4:43a0)' "$log"
check "the card reader" grep -q 'ton lecteur de cartes (14e4:16bc)' "$log"
check "and Bluetooth" grep -q 'un adaptateur Bluetooth (05ac:828f)' "$log"
check "nothing saved after « Plus tard »" test ! -e "$root/home/Documents/rapport-materiel.txt"
notify save
check "silent for the same list" test ! -s "$log"
rm "$root/state/sherlockos/hardware-unbound"
notify save
check "the report saved when asked" grep -qxF '## PCI devices' "$root/home/Documents/rapport-materiel.txt"
check "and said where" grep -q 'Documents/rapport-materiel.txt' "$log"
rm -rf "$sys/bus/usb/devices/1-3" "$sys/bus/usb/devices/1-3:1.0" \
    "$sys/bus/pci/devices/0000:03:00.0" "$sys/bus/pci/devices/0000:05:00.0"
check "nothing without a driver: nothing said" test -z "$(sherlockos-hardware unbound)"
printf 'test-hardware-report: passed\n'
