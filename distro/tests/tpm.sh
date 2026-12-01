#!/usr/bin/env bash
# The TPM2 test (ADR 0059, docs/secure-boot.md): the disk of an encrypted installation (the one
# just test-install-encrypted leaves) starts on OVMF's Secure Boot firmware with a TPM2 emulated by
# swtpm. Secure Boot is set up from Setup Mode, the disk's key sealed to PCR 7 with
# `sherlockos-secure-boot tpm-enroll`; it then starts to BOOT-OK without any key pressed. With
# Secure Boot's state changed (the firmware's variables back to Setup Mode), PCR 7 differs: the
# splash asks for the password, typed by the bench. Runs in the build container, as boot.sh.
#
#   tpm.sh <disk> <passphrase>  the passphrase in lowercase letters and -, as install.sh types it
#
# Environment variables: BOOT_MEMORY and BOOT_TIMEOUT as for boot.sh, and
#   TPM_OUTPUT  folder of the logs, the disk's layer, the firmware's variables and the TPM's state,
#               distro/tests/output/tpm by default
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[[ $# -eq 2 && -f "$1" ]] || { printf 'tpm: usage: tpm.sh <disk> <passphrase>\n' >&2; exit 2; }
passphrase="$2"
[[ "$passphrase" =~ ^[a-z-]+$ ]] || { printf 'tpm: the bench types lowercase letters and - only\n' >&2; exit 2; }
output="${TPM_OUTPUT:-$here/output/tpm}"
rm -rf "$output"
mkdir -p "$output"
layer="$output/disk.qcow2"
qemu-img create -q -f qcow2 -F "$(qemu-img info --output=json "$1" | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["format"])')" \
    -b "$(realpath "$1")" "$layer"

# The keys of the passphrase on the plans' AZERTY keyboard (install.sh).
keys="$(bash -c ". <(sed -n '/^azerty_keys()/,/^}/p' '$here/install.sh'); azerty_keys '$passphrase'")"

cat >"$output/setup.sh" <<'EOS'
#!/bin/bash
set -u
sherlockos-secure-boot setup || exit 1
sherlockos-secure-boot status | sed 's/^/sherlockos-tpm: setup /'
EOS
cat >"$output/enroll.sh" <<EOS
#!/bin/bash
set -u
sherlockos-secure-boot status | grep -qx secure_boot=on || exit 1
printf '%s\n' '$passphrase' | sherlockos-secure-boot tpm-enroll || exit 1
sherlockos-secure-boot status | sed 's/^/sherlockos-tpm: enrolled /'
sherlockos-secure-boot status | grep -qx tpm2_token=yes
EOS
cat >"$output/alone.sh" <<'EOS'
#!/bin/bash
set -u
sherlockos-secure-boot status | sed 's/^/sherlockos-tpm: alone /'
# Not asked: the TPM2 opened the disk.
! dmesg | grep -q 'sherlockos-crypt-prompt: asked='
EOS
cat >"$output/asked.sh" <<'EOS'
#!/bin/bash
set -u
sherlockos-secure-boot status | sed 's/^/sherlockos-tpm: asked /'
dmesg | grep -q 'sherlockos-crypt-prompt: asked=plymouth '
EOS

# boot NAME SCRIPT [VARIABLE=VALUE...]
boot() {
    local name="$1" script="$2"
    shift 2
    env BOOT_OUTPUT="$output/$name" BOOT_FW_CFG_SCRIPT="$script" BOOT_SECURE_BOOT=1 BOOT_TPM="$output/swtpm" \
        BOOT_PERSIST=1 BOOT_TIMEOUT="${BOOT_TIMEOUT:-300}" "$@" "$here/boot.sh" "$layer"
}
# GRUB is there: its text menu on the serial port, or, once it is built with its key and draws its
# menu on the screen alone, its early configuration's line (sherlockos-secure-boot).
typed=(BOOT_KEYS="$keys" BOOT_KEYS_AFTER='GNU GRUB\|sherlockos-grub: prefix' BOOT_KEYS_DELAY=25 BOOT_KEYS_EVERY=20)

printf 'tpm: Setup Mode, Secure Boot set up (password typed)\n'
boot setup "$output/setup.sh" BOOT_VARS="$output/vars.fd" "${typed[@]}"
printf 'tpm: Secure Boot on, the disk sealed to PCR 7 (password typed)\n'
boot enroll "$output/enroll.sh" BOOT_VARS="$output/vars.fd" "${typed[@]}"
printf 'tpm: Secure Boot on, nothing typed: the TPM2 opens the disk\n'
boot alone "$output/alone.sh" BOOT_VARS="$output/vars.fd"
printf "tpm: Secure Boot's keys gone, PCR 7 changed: the password asked and typed\n"
boot asked "$output/asked.sh" BOOT_VARS="$output/vars-setup-mode.fd" "${typed[@]}"
for name in setup enroll alone asked; do
    tr -d '\r' <"$output/$name/serial.log" | grep -a '^sherlockos-tpm: ' || true
done
printf 'tpm: passed\n'
