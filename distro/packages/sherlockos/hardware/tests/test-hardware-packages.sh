#!/usr/bin/env bash
# Tests sherlockos-hardware-packages against fake /sys folders, on any machine with sh: nothing
# proposed to a machine of no known maker without an NVIDIA card (the QEMU bench, an AMD or Intel
# machine alone), the ASUS tools to an ASUS machine, the NVIDIA modules of the kernel set to a
# machine with an NVIDIA graphics card only, never for another NVIDIA device (its sound chip);
# `--all` names each of them (the key carries them for the installer, lot S-23b), `--missing` only
# those not installed. `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$here/../sherlockos-hardware-packages"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

# machine NAME VENDOR [PCI_VENDOR:CLASS]...: a fake /sys.
machine() {
    local sys="$root/$1" vendor="$2" device number=0
    shift 2
    install -d "$sys/class/dmi/id" "$sys/bus/pci/devices"
    printf '%s\n' "$vendor" >"$sys/class/dmi/id/sys_vendor"
    for device in "$@"; do
        install -d "$sys/bus/pci/devices/0000:0$number:00.0"
        printf '%s\n' "${device%%:*}" >"$sys/bus/pci/devices/0000:0$number:00.0/vendor"
        printf '%s\n' "${device#*:}" >"$sys/bus/pci/devices/0000:0$number:00.0/class"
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

# QEMU's q35: Intel's host bridge, a virtio card, a standard VGA (1234:0300).
machine qemu QEMU 0x8086:0x060000 0x1af4:0x020000 0x1234:0x030000
expect qemu
# An AMD laptop alone, then the reference laptop: AMD chip, RTX 3060 (3D controller) and its
# HDMI sound (an NVIDIA device of class 04).
machine amd "LENOVO" 0x1002:0x030000 0x1002:0x040300
expect amd
machine reference "ASUSTeK COMPUTER INC." 0x1002:0x030000 0x10de:0x030200 0x10de:0x040300
expect reference sherlockos-hw-asus nvidia-open nvidia-open-lts
# A desktop with an NVIDIA card only, as a VGA controller; its sound chip alone proposes nothing.
machine desktop "Micro-Star International Co., Ltd." 0x10de:0x030000 0x10de:0x040300
expect desktop nvidia-open nvidia-open-lts
machine sound-only "Dell Inc." 0x8086:0x030000 0x10de:0x040300
expect sound-only
# No /sys to read: nothing.
expect nowhere
# Every package a machine above was given is one the key carries.
all=" $(sh "$script" --all | tr '\n' ' ')"
for package in sherlockos-hw-asus nvidia-open nvidia-open-lts; do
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
