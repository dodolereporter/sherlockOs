#!/usr/bin/env bash
# The upgrade test (lot S-25, docs/updates.md): a system installed from the last preview is updated
# by its own sherlockos-update to the packages of this run, restarts through its boot menu, and
# must then be the system a new installation of this run gives. Runs in the build container, as
# install.sh, after distro/tests/upgrade/prepare.sh has made the drive in the Arch container.
#
#   upgrade.sh <iso> <drive> [previous iso]
#
# Without a previous preview, the system installed from <iso> itself is updated: the update, its
# migrations, the restart and the comparison are tested, not a change of release. A previous
# network key (ADR 0055) installs from previous-drive.img beside <drive>, which prepare.sh makes of
# the release of the packages it was published with (lot S-24c); beta 1's key carries its system.
#
# Environment variables: BOOT_MEMORY and INSTALL_TIMEOUT as for install.sh, and
#   UPGRADE_TIMEOUT  seconds given to the update, 1800 by default
#   UPGRADE_OUTPUT   folder of the logs and disks, distro/tests/output/upgrade
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[[ $# -ge 2 && $# -le 3 ]] || { printf 'upgrade: usage: upgrade.sh <iso> <drive> [previous iso]\n' >&2; exit 2; }
iso="$1"
drive="$2"
previous="${3:-}"
[[ -f "$iso" && -f "$drive" ]] || { printf 'upgrade: %s or %s not found\n' "$iso" "$drive" >&2; exit 2; }
[[ -z "$previous" || -f "$previous" ]] || { printf 'upgrade: %s not found\n' "$previous" >&2; exit 2; }
output="${UPGRADE_OUTPUT:-$here/output/upgrade}"
mkdir -p "$output"

# boot DISK NAME SCRIPT [VARIABLE=VALUE...]: the installed DISK boots with SCRIPT given to its boot
# marker; its serial log is $output/NAME/serial.log.
boot() {
    local disk="$1" name="$2" script="$3"
    shift 3
    env BOOT_OUTPUT="$output/$name" BOOT_FW_CFG_SCRIPT="$script" BOOT_NETWORK=1 \
        BOOT_TIMEOUT="${BOOT_TIMEOUT:-300}" "$@" "$here/boot.sh" "$disk"
}
# state NAME: the lines of guest-state.sh in the serial log of NAME, those that may differ removed.
state() {
    tr -d '\r' <"$output/$1/serial.log" | sed -n 's/^sherlockos-state: //p' |
        grep -vE -f <(grep -v '^#' "$here/upgrade/expected-differences" | grep .) | sort
}

printf 'upgrade: a new installation of this run, the reference\n'
# This run's key installs from the network, here the drive's mirror (ADR 0055).
INSTALL_MIRROR="$drive" INSTALL_OUTPUT="$output/new" "$here/install.sh" "$iso"
boot "$output/new/disk.qcow2" new-state "$here/upgrade/guest-state.sh"

if [[ -n "$previous" ]]; then
    printf 'upgrade: the system of the last preview (%s)\n' "$(basename "$previous")"
    previous_drive="$(dirname "$drive")/previous-drive.img"
    if [[ -f "$(dirname "$previous")/packages" ]]; then
        [[ -f "$previous_drive" ]] ||
            { printf 'upgrade: FAILED, no %s for the network key of the last preview\n' "$previous_drive"; exit 1; }
        printf 'upgrade: it installs %s\n' "$(sed -n 's/^tag=//p' "$(dirname "$previous")/packages")"
        INSTALL_MIRROR="$previous_drive" INSTALL_OUTPUT="$output/previous" "$here/install.sh" "$previous"
    else
        INSTALL_OUTPUT="$output/previous" "$here/install.sh" "$previous"
    fi
    system="$output/previous/disk.qcow2"
else
    printf 'upgrade: no preview published yet: the system installed from this run is updated to itself\n'
    system="$output/self.qcow2"
    rm -f "$system"
    qemu-img create -q -f qcow2 -b "$output/new/disk.qcow2" -F qcow2 "$system"
fi

printf 'upgrade: sherlockos-update installs this run, with its migrations\n'
boot "$system" update "$here/upgrade/guest-upgrade.sh" BOOT_PERSIST=1 BOOT_DRIVE="$drive" \
    BOOT_TIMEOUT="${UPGRADE_TIMEOUT:-1800}"
printf 'upgrade: the updated system restarts through its boot menu\n'
# With the drive still there: the system follows the release it holds, as a real machine still
# reaches its mirrors after an update; the boot marker mounts it before its check of the updates.
boot "$system" updated-state "$here/upgrade/guest-state.sh" BOOT_DRIVE="$drive"

state new-state >"$output/new.state"
state updated-state >"$output/updated.state"
[[ -s "$output/new.state" && -s "$output/updated.state" ]] ||
    { printf 'upgrade: FAILED, a system wrote no state\n'; exit 1; }
if ! diff -u "$output/new.state" "$output/updated.state" >"$output/differences.txt"; then
    printf 'upgrade: FAILED, the updated system differs from a new installation (- new, + updated):\n'
    grep -E '^[-+][^-+]' "$output/differences.txt"
    exit 1
fi
printf 'upgrade: passed, the updated system is a new installation of this run (%s lines compared)\n' \
    "$(wc -l <"$output/new.state")"
