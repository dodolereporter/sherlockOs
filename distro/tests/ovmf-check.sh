#!/usr/bin/env bash
# Whether this machine can start OVMF under KVM, the firmware of the boot bench, with each
# processor model QEMU may give it (lot Q-86, docs/boot-tests.md). Runs in the build container,
# from the runner check: an incapable runner shows there before it fails a pull request.
#
# For each model, OVMF starts three times with an empty disk and the memory of the CI's disk boot
# (BOOT_MEMORY, 2048 MiB by default), 30 s each: it passes if it reaches its boot manager (a
# `BdsDxe:` line on the serial port) without an exception every time. Code 1 if the model the
# bench chooses (qemu-cpu.sh) fails, 0 otherwise; code 2 without KVM.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/tests/qemu-cpu.sh
. "$here/qemu-cpu.sh"
ovmf_code=/usr/share/OVMF/OVMF_CODE_4M.fd
ovmf_vars=/usr/share/OVMF/OVMF_VARS_4M.fd

if [[ ! -r /dev/kvm || ! -w /dev/kvm ]]; then
    printf 'ovmf-check: no KVM here\n'
    exit 2
fi
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
truncate -s 64M "$work/disk.img"
chosen="$(qemu_cpu)"
printf 'ovmf-check: hypervisor flag %s, the bench chooses -cpu %s\n' \
    "$(grep -qw hypervisor /proc/cpuinfo && echo yes || echo no)" "$chosen"

result=0
memory="${BOOT_MEMORY:-2048}"
for cpu in "$chosen" host max; do
    [[ -e "$work/done-$cpu" ]] && continue
    : >"$work/done-$cpu"
    verdict=passes
    for attempt in 1 2 3; do
        cp "$ovmf_vars" "$work/vars.fd"
        log="$work/serial-$cpu-$attempt.log"
        : >"$log"
        timeout 30 qemu-system-x86_64 -nodefaults -machine q35 -accel kvm -cpu "$cpu" -smp 2 \
            -m "$memory" -drive "if=pflash,format=raw,unit=0,readonly=on,file=$ovmf_code" \
            -drive "if=pflash,format=raw,unit=1,file=$work/vars.fd" \
            -drive "if=virtio,format=raw,file=$work/disk.img" -snapshot -display none \
            -serial "file:$log" >/dev/null 2>&1 || true
        if grep -aq 'Exception' "$log"; then
            verdict="fails at start $attempt: $(grep -a -m1 'Exception' "$log" | tr -d '\r')"
            break
        elif ! grep -aq 'BdsDxe:' "$log"; then
            verdict="fails at start $attempt: no boot manager in 30 s"
            break
        fi
    done
    printf 'ovmf-check: -cpu %-5s %s MiB: %s\n' "$cpu" "$memory" "$verdict"
    [[ "$cpu" == "$chosen" && "$verdict" != passes ]] && result=1
done
exit "$result"
