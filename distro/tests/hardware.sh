#!/usr/bin/env bash
# Tests of sherlockos-hardware-packages (lot S-23b): what it proposes for fake machines, built as
# folders shaped like /sys. Needs nothing but a shell: distro/packages/build.sh runs it first.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
detector="$here/../packages/sherlockos/hardware/sherlockos-hardware-packages"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

# machine NAME VENDOR [VENDOR:CLASS]...: a fake /sys with this maker and these PCI devices.
machine() {
    local name="$1" vendor="$2" device index=0
    shift 2
    install -d "$root/$name/class/dmi/id" "$root/$name/bus/pci/devices"
    printf '%s\n' "$vendor" >"$root/$name/class/dmi/id/sys_vendor"
    for device in "$@"; do
        index=$((index + 1))
        install -d "$root/$name/bus/pci/devices/0000:00:0$index.0"
        printf '%s\n' "${device%%:*}" >"$root/$name/bus/pci/devices/0000:00:0$index.0/vendor"
        printf '%s\n' "${device#*:}" >"$root/$name/bus/pci/devices/0000:00:0$index.0/class"
    done
}

failures=0
check() {
    local got
    got="$(SHERLOCKOS_SYSFS="$root/$1" sh "$detector" | tr '\n' ' ')"
    if [[ "$got" == "$2" ]]; then
        printf 'ok      %s\n' "$1"
    else
        printf 'FAILED  %s: "%s", expected "%s"\n' "$1" "$got" "$2"
        failures=$((failures + 1))
    fi
}

# The author's laptops, a QEMU machine, an NVIDIA card that is not a display (a compute card
# counts: class 0x0302), an NVIDIA audio function alone, another maker.
machine g14-2024 "ASUSTeK COMPUTER INC." 0x1002:0x030000 0x10de:0x030000 0x10de:0x040300
machine g713im "ASUSTeK COMPUTER INC." 0x1002:0x030000 0x10de:0x030200
machine qemu QEMU 0x1234:0x030000 0x1af4:0x020000
machine nvidia-audio-only "Example Inc." 0x10de:0x040300
machine desktop-nvidia "Example Inc." 0x8086:0x060000 0x10de:0x030000
machine nothing ""

check g14-2024 "sherlockos-hw-asus nvidia-open nvidia-open-lts nvidia-utils "
check g713im "sherlockos-hw-asus nvidia-open nvidia-open-lts nvidia-utils "
check qemu ""
check nvidia-audio-only ""
check desktop-nvidia "nvidia-open nvidia-open-lts nvidia-utils "
check nothing ""

printf 'hardware: %s failure(s)\n' "$failures"
((failures == 0))
