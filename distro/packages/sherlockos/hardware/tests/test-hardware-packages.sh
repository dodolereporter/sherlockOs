#!/usr/bin/env bash
# Tests sherlockos-hardware-packages against fake /sys folders, on any machine with sh: nothing
# proposed to a machine of no known maker without an NVIDIA card (the QEMU bench, an AMD or Intel
# machine alone), the ASUS tools to an ASUS machine, the NVIDIA modules of the kernel set to a
# machine with an NVIDIA graphics card from Turing on only, nouveau's firmware to an older one,
# never anything for another NVIDIA device (its sound chip); Broadcom's wl to the cards only it
# runs, Marvell's firmware to Marvell's Wi-Fi on PCI or USB (lot S-32). `--all` names each of them
# (the key carries them for the installer, lot S-23b), `--missing` only those not installed.
# Lot H-10 (ADR 0063): the rules are data (rules.d/*.tsv), so the tests also try each way of
# matching (a range, a mask, DMI globs, an ACPI and a WMI device), the proposals the key does not
# carry (OpenRGB for a USB keyboard, Framework's tool), a rule giving way to another, and the
# shape of every rule.
# `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$here/../sherlockos-hardware-packages"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

# machine NAME VENDOR [PCI_VENDOR:CLASS[:DEVICE] | usb:VENDOR[:PRODUCT] | wmi:GUID | acpi:ID]...: a
# fake /sys.
machine() {
    local sys="$root/$1" vendor="$2" device number=0 folder
    shift 2
    install -d "$sys/class/dmi/id" "$sys/bus/pci/devices" "$sys/bus/usb/devices"
    printf '%s\n' "$vendor" >"$sys/class/dmi/id/sys_vendor"
    for device in "$@"; do
        if [[ "$device" == usb:* ]]; then
            folder="$sys/bus/usb/devices/1-$number"
            install -d "$folder"
            IFS=: read -r usb_vendor usb_product <<<"${device#usb:}"
            printf '%s\n' "$usb_vendor" >"$folder/idVendor"
            [[ -z "${usb_product:-}" ]] || printf '%s\n' "$usb_product" >"$folder/idProduct"
        elif [[ "$device" == wmi:* ]]; then
            install -d "$sys/bus/wmi/devices/${device#wmi:}"
        elif [[ "$device" == acpi:* ]]; then
            install -d "$sys/bus/acpi/devices/${device#acpi:}:00"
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
# Lot H-10: the ways of matching.
# A range: BCM4321's IDs 4328 to 432b, not their neighbours; a mask: 4358 and 4359 (fffe), not 435a.
for id in 0x4328 0x432b 0x432c 0x432d 0x4358 0x4359; do
    machine "bcm-$id" "Dell Inc." "0x14e4:0x028000:$id"
    expect "bcm-$id" broadcom-wl broadcom-wl-lts
done
for id in 0x4327 0x432e 0x435a 0x4357; do
    machine "bcm-$id" "Dell Inc." "0x14e4:0x028000:$id"
    expect "bcm-$id"
done
# The edges of NVIDIA's generations: 1dff is nouveau's, 1e00 NVIDIA's, and each generation after.
machine edge-1dff "Acme" 0x10de:0x030000:0x1dff
expect edge-1dff linux-firmware-nvidia
for id in 0x1e00 0x1fff 0x2000 0x20b0 0x25ff 0x2684 0x28a0 0x2b85 0x2f04 0x3100 0xffff; do
    machine "nv-$id" "Acme" "0x10de:0x030000:$id"
    expect "nv-$id" nvidia-open nvidia-open-lts
done
# A card whose device ID cannot be read counts as an old one.
machine nv-unreadable "Acme" 0x10de:0x030000:zzzz
expect nv-unreadable linux-firmware-nvidia
# The class matters: a bridge, a network card or an audio chip of NVIDIA's are not a graphics card.
machine nv-bridge "Acme" 0x10de:0x060400:0x2520 0x10de:0x020000:0x2520
expect nv-bridge
# Marvell's Wi-Fi by class, not its SATA; its USB key with a product ID.
machine marvell-key "Acme" usb:1286:2046
expect marvell-key linux-firmware-marvell
# DMI: a glob and the case; ASUS by the vendor, by the WMI interface of asus-wmi (a rebranded
# machine) and by an ACPI hotkey device (the ID is read before the colon of its instance).
machine asus-lower "asustek computer inc."
expect asus-lower sherlockos-hw-asus
machine asus-board "To Be Filled By O.E.M." wmi:97845ED0-4E6D-11DE-8A39-0800200C9A66
expect asus-board sherlockos-hw-asus
machine asus-wmi-suffix "To Be Filled By O.E.M." wmi:97845ED0-4E6D-11DE-8A39-0800200C9A66-1
expect asus-wmi-suffix sherlockos-hw-asus
machine asus-acpi "To Be Filled By O.E.M." acpi:ATK4001
expect asus-acpi sherlockos-hw-asus
machine other-wmi "LENOVO" wmi:05901221-D566-11D1-B2F0-00A0C9062910 acpi:PNP0C0A
expect other-wmi
# The proposals the key does not carry come with --missing (pacman stood in for, with every
# package in its databases and none installed) and --why, with the reason.
install -d "$root/bin-all"
cat >"$root/bin-all/pacman" <<'PACMAN'
#!/bin/sh
case "$1" in -Si) exit 0 ;; esac
exit 1
PACMAN
chmod +x "$root/bin-all/pacman"
propose() { PATH="$root/bin-all:$PATH" OPTION=--missing expect "$@"; }
# Framework: its tool, not in the key; a laptop of another maker, nothing.
machine framework "Framework" 0x8086:0x030000:0xa7a0
expect framework
propose framework framework-system
# OpenRGB for a USB keyboard it drives (a Wooting One, 03eb:ff01) or a mouse (a Razer, 1532:0043)
# the key does not carry; for another device of the same maker, nothing.
machine rgb-keyboard "Acme" usb:03eb:ff01
expect rgb-keyboard
propose rgb-keyboard openrgb
machine rgb-mouse "Acme" usb:1532:0043 usb:03eb:ff01
propose rgb-mouse openrgb
machine rgb-other "Acme" usb:03eb:0001 usb:8087:0024
propose rgb-other
# OpenRGB is proposed once, with the NVIDIA modules and the ASUS tools beside it on a machine that
# needs them; the keyboard of an ASUS laptop (ASUS Aura Core, 0b05:1866) is asusd's, not OpenRGB's,
# while a mouse of ASUS's on an ASUS machine (0b05:1845, ROG Gladius II) is OpenRGB's.
machine asus-keyboard "ASUSTeK COMPUTER INC." 0x10de:0x030200:0x2520 usb:0b05:1866
propose asus-keyboard sherlockos-hw-asus nvidia-open nvidia-open-lts
machine asus-with-mouse "ASUSTeK COMPUTER INC." usb:0b05:1866 usb:0b05:1845
propose asus-with-mouse sherlockos-hw-asus openrgb
machine aura-keyboard-alone "Acme" usb:0b05:1866
propose aura-keyboard-alone openrgb
# --why: the package, a tab, the reason.
got="$(SHERLOCKOS_SYS="$root/framework" sh "$script" --why)"
[[ "$got" == "framework-system"$'\t'"Framework laptop (DMI vendor)" ]] || {
    printf 'test-hardware-packages: --why gave "%s"\n' "$got" >&2
    exit 1
}
# The rules of another folder (SHERLOCKOS_RULES), as the installed package has them.
install -d "$root/rules"
printf 'dmi sys_vendor=Acme*\tacme-tools\tAn Acme machine\tkey\n' >"$root/rules/10.tsv"
got="$(SHERLOCKOS_RULES="$root/rules" SHERLOCKOS_SYS="$root/rgb-keyboard" sh "$script")"
[[ "$got" == "acme-tools" ]] || { printf 'test-hardware-packages: own rules gave "%s"\n' "$got" >&2; exit 1; }
# No rules: an error, not an empty answer that would look like a machine that needs nothing.
install -d "$root/no-rules"
if SHERLOCKOS_RULES="$root/no-rules" sh "$script" 2>/dev/null; then
    printf 'test-hardware-packages: no rules, no error\n' >&2
    exit 1
fi
# The shape of every rule: a known kind, packages and a reason, only the options known, a package
# per word; each rule of the key lists packages `--all` names.
for file in "$here"/../rules.d/*.tsv; do
    awk -F '\t' -v file="$file" '
        /^#/ || /^[ \t]*$/ { next }
        {
            split($1, match_words, " ")
            kind = match_words[1]
            if (kind !~ /^(pci|usb|dmi|wmi|acpi)$/ || NF < 3 || NF > 4 || $2 == "" || $3 == "") bad = 1
            if (kind ~ /^(pci|usb)$/ && match_words[2] !~ /^[0-9a-f]{4}:([0-9a-f]{4}|\*|[0-9a-f]{4}-[0-9a-f]{4}|[0-9a-f]{4}\/[0-9a-f]{4})$/) bad = 1
            if ($2 !~ /^[a-z0-9@._+-]+( [a-z0-9@._+-]+)*$/) bad = 1
            if (NF == 4 && $4 !~ /^(key|unless=[a-z0-9@._+-]+|key unless=[a-z0-9@._+-]+)$/) bad = 1
            if (bad) { printf "test-hardware-packages: %s: bad rule: %s\n", file, $0 > "/dev/stderr"; exit 1 }
        }' "$file"
done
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
