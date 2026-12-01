#!/usr/bin/env bash
# The Secure Boot test (ADR 0059, docs/secure-boot.md): the disk of an installed system starts on
# OVMF's Secure Boot firmware in Setup Mode, `sherlockos-secure-boot setup` makes its keys, signs
# GRUB and what it reads, and enrolls them; the disk then starts again with Secure Boot on, through
# GRUB with its key, which checks every file it reads, to BOOT-OK. Runs in the build container, as
# boot.sh.
#
#   secure-boot.sh <disk>       the raw disk of distro/disk/build.sh
#
# Environment variables: BOOT_MEMORY and BOOT_TIMEOUT as for boot.sh, and
#   SECURE_BOOT_OUTPUT  folder of the logs, the disk's layer and the firmware's variables,
#                       distro/tests/output/secure-boot by default
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[[ $# -eq 1 && -f "$1" ]] || { printf 'secure-boot: usage: secure-boot.sh <disk>\n' >&2; exit 2; }
output="${SECURE_BOOT_OUTPUT:-$here/output/secure-boot}"
rm -rf "$output"
mkdir -p "$output"
# The disk is left as it is: both starts write on a layer above it.
layer="$output/disk.qcow2"
qemu-img create -q -f qcow2 -F raw -b "$(realpath "$1")" "$layer"

cat >"$output/setup.sh" <<'EOF'
#!/bin/bash
set -u
sherlockos-secure-boot status | sed 's/^/sherlockos-sb: before /'
sherlockos-secure-boot setup || exit 1
sherlockos-secure-boot status | sed 's/^/sherlockos-sb: after /'
EOF
cat >"$output/check.sh" <<'EOF'
#!/bin/bash
set -u
sherlockos-secure-boot status | sed 's/^/sherlockos-sb: /'
sherlockos-secure-boot status | grep -qx secure_boot=on || exit 1
# grub-btrfs's menu, written again for the boot marker's snapshot, is signed by a path unit.
sherlockos-secure-boot check || { sleep 10; sherlockos-secure-boot check; } || exit 1
# The kernel started through the firmware's LoadImage, which checked it against db.
printf 'sherlockos-sb: kernel lockdown %s\n' "$(cat /sys/kernel/security/lockdown 2>/dev/null)"
EOF

boot() {
    local name="$1" script="$2"
    env BOOT_OUTPUT="$output/$name" BOOT_FW_CFG_SCRIPT="$script" BOOT_SECURE_BOOT=1 \
        BOOT_VARS="$output/vars.fd" BOOT_PERSIST=1 BOOT_TIMEOUT="${BOOT_TIMEOUT:-300}" \
        "$here/boot.sh" "$layer"
}

printf 'secure-boot: Setup Mode, the keys made and enrolled\n'
boot setup "$output/setup.sh"
printf 'secure-boot: Secure Boot on, every file checked by GRUB\n'
boot on "$output/check.sh"
tr -d '\r' <"$output/on/serial.log" | grep -a '^sherlockos-sb: ' || true
printf 'secure-boot: passed\n'
