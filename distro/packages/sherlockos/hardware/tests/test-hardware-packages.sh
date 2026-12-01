#!/usr/bin/env bash
# Tests sherlockos-hardware-packages against fake /sys folders, on any machine with sh: nothing
# proposed to a machine of no known maker without an NVIDIA card (the QEMU bench, an AMD or Intel
# machine alone), the ASUS tools to an ASUS machine, the NVIDIA modules of the kernel set to a
# machine with an NVIDIA graphics card from Turing on only, nouveau's firmware to an older one,
# never anything for another NVIDIA device (its sound chip); Broadcom's wl to the cards only it
# runs, Marvell's firmware to Marvell's Wi-Fi on PCI or USB (lot S-32). `--all` names each of them
# (the key carries them for the installer, lot S-23b), `--missing` only those not installed.
# `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$here/../sherlockos-hardware-packages"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

# machine NAME VENDOR [PCI_VENDOR:CLASS[:DEVICE] | usb:VENDOR]...: a fake /sys.
machine() {
    local sys="$root/$1" vendor="$2" device number=0 folder
    shift 2
    install -d "$sys/class/dmi/id" "$sys/bus/pci/devices" "$sys/bus/usb/devices"
    printf '%s\n' "$vendor" >"$sys/class/dmi/id/sys_vendor"
    for device in "$@"; do
        if [[ "$device" == usb:* ]]; then
            folder="$sys/bus/usb/devices/1-$number"
            install -d "$folder"
            printf '%s\n' "${device#usb:}" >"$folder/idVendor"
        else
            folder="$sys/bus/pci/devices/0000:0$number:00.0"
            install -d "$folder"
            IFS=: read -r pci_vendor class id <<<"$device"
            printf '%s\n' "$pci_vendor" >"$folder/vendor"
            printf '%s\n' "$class" >"$folder/class"
            printf '%s\n' "${id:-0x0000}" >"$folder/device"
        fi
        number=$((number + 1))
    done
}

# expect NAME PACKAGES...: what the script proposes to that machine, in that order; OPTION, when
# set, is given to it.
expect() {
    local name="$1" got
    shift
    got="$(SHERLOCKOS_SYS="$root/$name" sh "$script" ${OPTION:+"$OPTION"} | tr '\n' ' ')"
    if [[ "$got" != "${*:+$* }" ]]; then
        printf 'test-hardware-packages: %s: proposed "%s", expected "%s"\n' "$name" "$got" "$*" >&2
        exit 1
    fi
    printf 'test-hardware-packages: %s: %s\n' "$name" "${*:-nothing}"
}

# QEMU's q35: Intel's host bridge, a virtio card, a standard VGA (1234:0300), a USB tablet.
machine qemu QEMU 0x8086:0x060000:0x29c0 0x1af4:0x020000:0x1000 0x1234:0x030000:0x1111 usb:0627
expect qemu
# An AMD laptop alone, then the reference laptop: AMD chip, RTX 3060 (GA106, 3D controller) and
# its HDMI sound (an NVIDIA device of class 04), MediaTek's Wi-Fi.
machine amd "LENOVO" 0x1002:0x030000:0x1636 0x1002:0x040300:0x1637
expect amd
machine reference "ASUSTeK COMPUTER INC." 0x1002:0x030000:0x1636 0x10de:0x030200:0x2520 \
    0x10de:0x040300:0x228e 0x14c3:0x028000:0x7961
expect reference sherlockos-hw-asus nvidia-open nvidia-open-lts
# A desktop with an NVIDIA card only, as a VGA controller; its sound chip alone proposes nothing.
machine desktop "Micro-Star International Co., Ltd." 0x10de:0x030000:0x2684 0x10de:0x040300:0x22ba
expect desktop nvidia-open nvidia-open-lts
machine sound-only "Dell Inc." 0x8086:0x030000:0x9a49 0x10de:0x040300:0x10f0
expect sound-only
# Turing's first and last: the TU102 (1e02) and a GTX 1650 (TU117, 1f82) get NVIDIA's modules; a
# GTX 1080 (Pascal, 1b80), a GT 1030 (1d01), a Titan V (Volta, 1d81) and a GTX 970 (Maxwell, 13c2)
# stay on nouveau, with its firmware; an old card beside a new one changes nothing.
machine titan-rtx "System manufacturer" 0x10de:0x030000:0x1e02
expect titan-rtx nvidia-open nvidia-open-lts
machine gtx-1650 "HP" 0x8086:0x030000:0x3e9b 0x10de:0x030200:0x1f82
expect gtx-1650 nvidia-open nvidia-open-lts
for card in 0x1b80 0x1d01 0x1d81 0x13c2; do
    machine "old-$card" "Gigabyte Technology Co., Ltd." "0x10de:0x030000:$card"
    expect "old-$card" linux-firmware-nvidia
done
machine two-cards "Gigabyte Technology Co., Ltd." 0x10de:0x030000:0x1b80 0x10de:0x030000:0x2504
expect two-cards nvidia-open nvidia-open-lts
# Broadcom: a MacBook's BCM4360 (43a0) and a BCM4352 (43b1) get wl; a BCM4350 (43a3, brcmfmac)
# and a BCM4313 (4727, brcmsmac) nothing; Broadcom's Ethernet (1687) nothing.
machine macbook "Apple Inc." 0x8086:0x030000:0x0d26 0x14e4:0x028000:0x43a0
expect macbook broadcom-wl broadcom-wl-lts
machine bcm4352 "Hewlett-Packard" 0x14e4:0x028000:0x43b1
expect bcm4352 broadcom-wl broadcom-wl-lts
machine brcmfmac "Dell Inc." 0x14e4:0x028000:0x43a3 0x14e4:0x028000:0x4727 0x14e4:0x020000:0x1687
expect brcmfmac
# Marvell: a Surface Pro's 88W8897 (11ab:2b38), a key on USB (1286); not Marvell's SATA (1b4b,
# class 0106).
machine surface "Microsoft Corporation" 0x8086:0x030000:0x5916 0x11ab:0x028000:0x2b38
expect surface linux-firmware-marvell
machine marvell-usb "LENOVO" 0x1b4b:0x010601:0x9215 usb:1286
expect marvell-usb linux-firmware-marvell
machine marvell-sata "LENOVO" 0x1b4b:0x010601:0x9215
expect marvell-sata
# No /sys to read: nothing.
expect nowhere
# Every package a machine above was given is one the key carries.
all=" $(sh "$script" --all | tr '\n' ' ')"
for package in sherlockos-hw-asus nvidia-open nvidia-open-lts linux-firmware-nvidia broadcom-wl \
    broadcom-wl-lts linux-firmware-marvell; do
    [[ "$all" == *" $package "* ]] || { printf 'test-hardware-packages: --all lacks %s\n' "$package" >&2; exit 1; }
done
# --missing, with pacman stood in for: the ASUS tools installed already, the modules not.
install -d "$root/bin"
cat >"$root/bin/pacman" <<'PACMAN'
#!/bin/sh
case "$1 $2" in "-Q sherlockos-hw-asus" | "-Si "*) exit 0 ;; esac
exit 1
PACMAN
chmod +x "$root/bin/pacman"
PATH="$root/bin:$PATH" OPTION=--missing expect reference nvidia-open nvidia-open-lts
PATH="$root/bin:$PATH" OPTION=--missing expect qemu
printf 'test-hardware-packages: passed\n'
