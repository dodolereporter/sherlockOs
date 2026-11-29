#!/usr/bin/env bash
# Installation test (lot S-21, docs/installer.md): boots the install key in QEMU beside a blank
# virtual disk, with a plan given through fw_cfg, and waits for INSTALL-OK; then boots the
# installed disk alone and waits for its BOOT-OK. Runs in the build container, as boot.sh.
#
#   install.sh <iso> [plan]     the plan is distro/tests/install/erase.json by default
#
# Environment variables: BOOT_MEMORY and BOOT_TIMEOUT (the boot of the installed disk) as for
# boot.sh, and
#   INSTALL_TIMEOUT    seconds given to the installation, 900 by default
#   INSTALL_DISK_SIZE  size of the blank disk, 24G by default
#   INSTALL_OUTPUT     folder of the logs, screenshots and disk, distro/tests/output/install
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

[[ $# -ge 1 && $# -le 2 ]] || { printf 'install: usage: install.sh <iso> [plan]\n' >&2; exit 2; }
iso="$1"
plan="${2:-$here/install/erase.json}"
[[ -f "$iso" && -f "$plan" ]] || { printf 'install: %s or %s not found\n' "$iso" "$plan" >&2; exit 2; }
output="${INSTALL_OUTPUT:-$here/output/install}"
mkdir -p "$output"
disk="$output/disk.qcow2"
rm -f "$disk"
qemu-img create -q -f qcow2 "$disk" "${INSTALL_DISK_SIZE:-24G}"

printf 'install: the key installs SherlockOS on a blank disk (%s)\n' "$plan"
BOOT_MARKER=INSTALL-OK BOOT_DRIVE="$disk" BOOT_FW_CFG="$plan" \
    BOOT_TIMEOUT="${INSTALL_TIMEOUT:-900}" BOOT_OUTPUT="$output/key" "$here/boot.sh" "$iso"

printf 'install: the installed disk boots alone\n'
BOOT_OUTPUT="$output/installed" "$here/boot.sh" "$disk"
